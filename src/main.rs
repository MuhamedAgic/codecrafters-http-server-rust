use std::env;
#[allow(unused_imports)]
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::net::TcpStream;
use std::path::Path;



#[derive(Debug)]
struct HttpRequest {
    method: String,
    path: String,
    protocol: String,
    protocol_version: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl HttpRequest {
    fn new(method: String,
           path: String,
           protocol: String,
           protocol_version: String,
           headers: Vec<(String, String)>,
           body: String) -> Self {
        Self { method, path, protocol, protocol_version, headers, body }
    }

    fn from_stream(stream: &TcpStream) -> std::io::Result<Self> {
        let buf_reader = BufReader::new(stream);
        let http_request_lines: Vec<String> = buf_reader
            .lines()
            .filter_map(|line| line.ok())
            .take_while(|line| !line.is_empty())
            .collect();

        if http_request_lines.is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::Other, "Empty http request"));
        }

        let http_request_line_parts: Vec<String> = http_request_lines
            .iter()
            .next()
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::Other, "Missing HTTP request line"))?
            .split_whitespace()
            .map(|s| s.to_string())
            .collect();

        let method = http_request_line_parts.first().unwrap().to_string();
        let path = http_request_line_parts[1].to_string();
        let protocol_and_version = http_request_line_parts[2].to_string();
        let (protocol, version) = protocol_and_version
            .split_once('/')
            .unwrap();

        // todo body niet meenemen
        let headers_line: Vec<String> = http_request_lines[1..http_request_lines.len()]
            .iter()
            .map(|s| s.to_string())
            .collect();

        let mut collected_headers: Vec<(String, String)> = Vec::new();
        collected_headers = headers_line
            .iter()
            .filter_map(|header| {
                if header.is_empty() {
                    return None;
                }
                let (first_part, second_part) = header.split_once(':').unwrap();
                Some((first_part.trim().to_string(), second_part.trim().to_string()))
            })
            .collect();

        Ok(Self {
            method: method,
            path: path,
            protocol: protocol.to_string(),
            protocol_version: version.to_string(),
            headers: collected_headers,
            body: "".to_string()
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
        write!(f, "Body \r\n")?;
        write!(f, "{} \r\n", self.body)?;
        Ok(())
    }
}

#[derive(Debug)]
struct HttpResponse {
    protocol: String,
    protocol_version: String,
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl HttpResponse {
    fn new(protocol: String,
           protocol_version: String,
           status: u16,
           headers: Vec<(String, String)>,
           body: String) -> Self {
        Self {protocol, protocol_version, status, headers, body}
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
        String::from(status_line + &headers + &self.body + &String::from("\r\n"))
    }

    fn status_to_str(&self) -> String {
        match self.status {
            200 => String::from("OK"),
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
        write!(f, "{} \r\n", self.body)?;
        Ok(())
    }
}


fn get_response(http_request: &std::io::Result<HttpRequest>) -> std::io::Result<HttpResponse> {
    if !http_request.is_ok() {
        return Err(std::io::Error::new(std::io::ErrorKind::Other, "HTTP request was not ok!"));
    }

    let mut response = HttpResponse::new(
        "HTTP".to_string(),
        "1.1".to_string(),
        200,
        Vec::new(),
        "".to_string()
    );

    // first line example: GET / HTTP/1.1
    let path_sections = http_request.as_ref().unwrap().path.split('/').collect::<Vec<&str>>();
    if http_request.as_ref().unwrap().path == "/" {}
    else if path_sections.len() >= 3 && path_sections[1] == "echo" {
            response.headers.push((String::from("Content-Type"), String::from("text/plain")));
            response.headers.push((String::from("Content-Length"), path_sections.get(2).unwrap().len().to_string()));
            response.body = path_sections.get(2).unwrap().to_string();
    // } else if http_request.as_ref().unwrap().headers.iter().any(|(key, _)| key.eq_ignore_ascii_case("User-Agent")) {
    //     response.headers.push((String::from("Content-Type"), String::from("text/plain")));
    //     let user_agent_val =  http_request.as_ref().unwrap().headers.iter().find(|(k, v)| k.eq_ignore_ascii_case("User-Agent"));
    //     response.headers.push((String::from("Content-Length"), user_agent_val.unwrap().1.len().to_string()));
    //     response.body = user_agent_val.unwrap().1.to_string();
    } else if path_sections[1] == "files" {
        let args: Vec<String> = env::args().collect();
        if !Path::join(args[1].as_ref(), path_sections[2]).exists() {
            response.status = 404;
        } else {
            let file_contents = std::fs::read_to_string(Path::join(args[1].as_ref(), path_sections[2]))?;
            response.headers.push((String::from("Content-Type"), String::from("application/octet-stream")));
            response.headers.push((String::from("Content-Length"), file_contents.len().to_string()));
            response.body = file_contents;
        }
    } else {
        response.status = 404;
    }

    Ok(response)
}

fn handle_connection(stream: &mut TcpStream) {
    let http_request = HttpRequest::from_stream(stream);
    println!("Received request: \n\n {:?}", http_request);

    let response = get_response(&http_request);
    println!("Sending response: \n\n {:?}", response);
    stream.write_all(response.unwrap().str().as_bytes()).unwrap();
}


fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!!");

    // Uncomment this block to pass the first stage
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(mut _stream) => {
                println!("accepted new connection");
                std::thread::spawn(move || handle_connection(&mut _stream));
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }




}
