use std::io::{BufRead, BufReader, Write};
#[allow(unused_imports)]
use std::net::TcpListener;
use std::net::TcpStream;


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

fn collect_request(stream: &TcpStream) -> Vec<String>{
    let buf_reader = BufReader::new(stream);
    let http_request: Vec<String> = buf_reader
        .lines()
        .map(|result| result.unwrap())
        .take_while(|line| !line.is_empty())
        .collect();
    return http_request;
}

fn get_response(http_request: &Vec<String>) -> String {
    let mut response = HttpResponse::new(
        "HTTP".to_string(),
        "1.1".to_string(),
        200,
        Vec::new(),
        "".to_string()
    );
    
    if let Some(request_line) = http_request.get(0) {
        // first line example: GET / HTTP/1.1
        let parts: Vec<&str> = request_line.split(' ').collect();
        if let Some(&path) = parts.get(1) {
            let path_sections = path.split('/').collect::<Vec<&str>>();
            if path == "/" {}
            else if path_sections.len() >= 3 && path_sections[1] == "echo" {
                    response.headers.push((String::from("Content-Type"), String::from("text/plain")));
                    response.headers.push((String::from("Content-Length"), path_sections.get(2).unwrap().len().to_string()));
                    response.body = path_sections.get(2).unwrap().to_string();
            } else {
                response.status = 404;
            }
        }
    }
    response.str()
}

fn handle_connection(mut stream: &TcpStream) {
    let http_request: Vec<String> = collect_request(&stream);
    println!("Received request: \n\n{}", http_request.join("\n"));

    let response = get_response(&http_request);
    println!("Sending response: {}\n\n", response);
    stream.write_all(response.as_bytes()).unwrap();
}


fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!!!!");

    // Uncomment this block to pass the first stage
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(_stream) => {
                println!("accepted new connection");
                handle_connection(&_stream);
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }




}
