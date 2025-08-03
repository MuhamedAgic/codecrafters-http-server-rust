use std::collections::HashMap;
use std::env;
use std::fs::File;
#[allow(unused_imports)]
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::net::TcpStream;
use std::path::Path;
use std::sync::Arc;
use flate2::write::{GzEncoder, GzDecoder};
use flate2::Compression;

#[derive(Debug)]
struct HttpRequest {
    method: String,
    path: String,
    protocol: String,
    protocol_version: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
    close_connection: bool,
}

impl HttpRequest {
    fn new(method: String,
           path: String,
           protocol: String,
           protocol_version: String,
           headers: HashMap<String, String>,
           body: Vec<u8>,
           close_connection: bool) -> Self {
        Self { method, path, protocol, protocol_version, headers, body, close_connection }
    }

    fn from_stream(mut stream: &TcpStream) -> std::io::Result<Self> {
        let mut buf_reader = BufReader::new(stream);

        // Step 1: Read headers until empty line (\r\n)
        let mut headers_raw = Vec::new();

        loop {
            let mut line = String::new();
            let bytes_read = buf_reader.read_line(&mut line)?;
            if bytes_read == 0 {
                // connection closed / EOF
                break;
            }
            // Line endings might be "\r\n" or "\n"
            if line == "\r\n" || line == "\n" {
                break;
            }
            headers_raw.push(line);
        }

        if headers_raw.is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::Other, "No HTTP request received"));
        }

        // Parse request line: METHOD PATH HTTP/VERSION
        let request_line = &headers_raw[0];
        let mut parts = request_line.trim_end().splitn(3, ' ');
        let method = parts.next().unwrap_or("").to_string();
        let path = parts.next().unwrap_or("").to_string();
        let proto_version = parts.next().unwrap_or("").to_string();
        let (protocol, protocol_version) = proto_version.split_once('/').unwrap_or(("", ""));

        // Parse headers
        let mut headers = HashMap::new();
        for line in &headers_raw[1..] {
            if let Some((k, v)) = line.split_once(':') {
                headers.insert(k.trim().to_string(), v.trim().to_string());
            }
        }

        // Step 2: Read body if Content-Length present
        let content_length = headers.get("Content-Length")
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or(0);

        let mut body = vec![0u8; content_length];
        if content_length > 0 {
            buf_reader.read_exact(&mut body)?;
        }
        
        let close_connection = headers
            .iter()
            .find(|(k, v)| k == &"Connection" && v == &"close" )
            .is_some();

        Ok(Self {
            method: method,
            path: path,
            protocol: protocol.to_string(),
            protocol_version: protocol_version.to_string(),
            headers: headers,
            body: body,
            close_connection: close_connection
        })
    }
}


impl std::fmt::Display for HttpRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {} {}/{}\r\n", self.method, self.path, self.protocol, self.protocol_version)?;
        write!(f, "Headers:\r\n")?;
        for h in self.headers.iter() {
            write!(f, "    {}: {}\r\n", h.0, h.1)?;
        }
        write!(f, "Body: \r\n")?;
        write!(f, "{:?} \r\n", self.body)?;
        Ok(())
    }
}

#[derive(Debug)]
struct HttpResponse {
    protocol: String,
    protocol_version: String,
    status: u16,
    headers: HashMap<String, String>,
    body: Vec<u8>,
    close_connection: bool,
}

impl HttpResponse {
    fn new(protocol: String,
           protocol_version: String,
           status: u16,
           headers: HashMap<String, String>,
           body: Vec<u8>,
           close_connection: bool) -> Self {
        Self {protocol, protocol_version, status, headers, body, close_connection}
    }
    fn str(&self) -> String {
        let status_line = String::from(
            format!("{}/{} {} {}\r\n",
               self.protocol,
               self.protocol_version,
               self.status,
               self.status_to_str())
        );
        let mut headers = String::new();
        for (key, value) in self.headers.iter() {
            headers.push_str(&format!("{}: {}\r\n", key, value));
        }
        headers.push_str("\r\n");
        String::from(status_line + &headers + &String::from_utf8(self.body.clone()).unwrap_or(String::from("")) + &String::from("\r\n"))
    }

    fn status_to_str(&self) -> String {
        match self.status {
            200 => String::from("OK"),
            201 => String::from("Created"),
            400 => String::from("Bad Request"),
            401 => String::from("Unauthorized"),
            403 => String::from("Forbidden"),
            404 => String::from("Not Found"),
            500 => String::from("Internal Server Error"),
            501 => String::from("Not Implemented"),
            502 => String::from("Bad Gateway"),
            503 => String::from("Service Unavailable"),
            504 => String::from("Gateway Timeout"),
            505 => String::from("HTTP version not supported"),
            _ => String::from("Unknown Error"),
        }
    }
}


impl std::fmt::Display for HttpResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} {} {}/{}\r\n", self.protocol, self.protocol_version, self.status, self.status_to_str())?;
        write!(f, "Headers:\r\n")?;
        for h in self.headers.iter() {
            write!(f, "    {}: {}\r\n", h.0, h.1)?;
        }
        write!(f, "Body \r\n")?;
        write!(f, "{} \r\n", String::from_utf8(self.body.clone()).unwrap_or(String::from("Could not unwrap body")))?;
        Ok(())
    }
}


fn compress(input: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(input)?;
    encoder.finish()
}


fn handle_get(http_request: &std::io::Result<HttpRequest>) -> std::io::Result<HttpResponse> {
    
    let mut response = HttpResponse::new(
        "HTTP".to_string(),
        "1.1".to_string(),
        200,
        HashMap::new(),
        Vec::new(),
        http_request.as_ref().unwrap().close_connection
    );
    
    if (http_request.as_ref().unwrap().close_connection) {
        response.headers.insert(String::from("Connection"), String::from("close"));
    }
    
    let path_sections = http_request.as_ref().unwrap().path.split('/').collect::<Vec<&str>>();
    if http_request.as_ref().unwrap().path == "/" {}
    else if path_sections.len() >= 3 && path_sections[1] == "echo" {
        response.headers.insert(String::from("Content-Type"), String::from("text/plain"));
        response.headers.insert(String::from("Content-Length"), path_sections.get(2).unwrap().len().to_string());
        response.body = path_sections.get(2).unwrap().as_bytes().to_vec();
        response.status = 200;
    } else if path_sections[1] == "files" {
        let args: Vec<String> = env::args().collect();
        if !Path::join(args[2].as_ref(), path_sections[2]).exists() {
            response.status = 404;
        } else {
            let file_contents = std::fs::read_to_string(Path::join(args[2].as_ref(), path_sections[2]))?;
            response.headers.insert(String::from("Content-Type"), String::from("application/octet-stream"));
            response.headers.insert(String::from("Content-Length"), file_contents.len().to_string());
            response.body = file_contents.as_bytes().to_vec();
            response.status = 200;
        }
    } else {
        if http_request.as_ref().unwrap().headers.iter().any(|(key, _)| key.eq_ignore_ascii_case("User-Agent")) {
            response.headers.insert(String::from("Content-Type"), String::from("text/plain"));
            let user_agent_val = http_request.as_ref().unwrap().headers.iter().find(|(k, v)| k.eq_ignore_ascii_case("User-Agent"));
            response.headers.insert(String::from("Content-Length"), user_agent_val.unwrap().1.len().to_string());
            response.body = user_agent_val.unwrap().1.as_bytes().to_vec();
            response.status = 200;
        }
        else {
            response.status = 404;
        }
    }

    if let Some(accept_encoding) = http_request.as_ref().unwrap()
        .headers.iter()
        .find_map(|(k, v)| if k.eq_ignore_ascii_case("Accept-Encoding") { Some(v) } else { None })
    {
        let encodings: Vec<_> = accept_encoding.split(',').map(|s| s.trim()).collect();
        
        if encodings.iter().any(|&e| e.eq_ignore_ascii_case("gzip")) {
            let uncompressed_body = response.body.clone();
            let compressed_body = compress(&*uncompressed_body)?;
            response.body = compressed_body;
            response.headers.insert("Content-Encoding".to_string(), "gzip".to_string());
            response.headers.insert("Content-Length".to_string(), response.body.len().to_string());
        }
        response.headers.entry("Content-Type".to_string()).or_insert("text/plain".to_string());
        response.status = 200;
    }
    Ok(response)
}


fn handle_post(http_request: &std::io::Result<HttpRequest>) -> std::io::Result<HttpResponse> {
    let mut response = HttpResponse::new(
        "HTTP".to_string(),
        "1.1".to_string(),
        200,
        HashMap::new(),
        Vec::new(),
        http_request.as_ref().unwrap().close_connection
    );

    let path_sections = http_request.as_ref().unwrap().path.split('/').collect::<Vec<&str>>();
    
    if path_sections[1] == "files" {
        let args: Vec<String> = env::args().collect();
        println!("Args: {:?}", args.clone());
        if !Path::new(&args[2]).exists() { // misschien maken als die niet bestaat
            std::fs::create_dir_all(&args[2])?;
            println!("Created directory: {}", args[2]);
        }
        let file_contents = http_request.as_ref().unwrap().body.clone();
        let target_file = Path::join(args[2].as_ref(), path_sections[2]).as_path().display().to_string();
        println!("Writing file contents {:?} to file {}", file_contents.clone(), target_file);
        let mut file = File::create(target_file)?;
        file.write_all(file_contents.as_ref())?;
        response.status = 201;
    }
    Ok(response)
}


fn get_response(http_request: &std::io::Result<HttpRequest>) -> std::io::Result<HttpResponse> {
    if !http_request.is_ok() {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "HTTP request was not ok!"));
    }

    // first line example: GET / HTTP/1.1
    match http_request.as_ref().unwrap().method.as_str() {
        "GET" => handle_get(&http_request),
        "POST" => handle_post(&http_request),
        _ => Err(std::io::Error::new(std::io::ErrorKind::Other, "Unsupported HTTP method")),
    }
}


fn handle_connection(stream: &mut TcpStream) -> std::io::Result<HttpResponse> {
    let http_request = HttpRequest::from_stream(stream);
    println!("Received request: \n\n {:?}", http_request);

    let response = get_response(&http_request);
    println!("Sending response: \n\n {:?}", response);
    
    if response.is_err() {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "HTTP Error"));
    }
    
    let response = response.unwrap();

    // Build status line and headers string
    let mut header_str = format!("{}/{} {} {}\r\n",
                                 response.protocol,
                                 response.protocol_version,
                                 response.status,
                                 response.status_to_str(),
    );

    for (key, value) in &response.headers {
        header_str.push_str(&format!("{}: {}\r\n", key, value));
    }
    header_str.push_str("\r\n"); // end headers

    // Write headers
    if let Err(e) = stream.write_all(header_str.as_bytes()) {
        eprintln!("Failed to write headers: {}", e);
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "Failed to write headers"));
    }

    // Write raw body bytes (no conversion to String)
    if let Err(e) = stream.write_all(&response.body) {
        eprintln!("Failed to write body: {}", e);
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "Failed to write body"));
    }
    
    Ok(response)
}


fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!!!");

    // Uncomment this block to pass the first stage
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(mut _stream) => {
                println!("accepted new connection");
                std::thread::spawn(move || {
                    let mut thread_local_keep_alive = true;
                    while thread_local_keep_alive { 
                        let response = handle_connection(&mut _stream);
                        if response.is_err() || response.unwrap().close_connection == true {
                           thread_local_keep_alive = false;
                       } 
                    }
                });
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }




}
