use std::io::{BufRead, BufReader, Write};
#[allow(unused_imports)]
use std::net::TcpListener;
use std::net::TcpStream;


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
    let mut response = "";
    if let Some(request_line) = http_request.get(0) {
        // first line example: GET / HTTP/1.1
        let parts: Vec<&str> = request_line.split(' ').collect();
        if let Some(&path) = parts.get(1) {
            match path {
                "/" => response = "HTTP/1.1 200 OK\r\n\r\n",
                _ => response = "HTTP/1.1 404 Not Found\r\n\r\n"
            }
        }
    }
    return response.to_string();
}

fn handle_connection(mut stream: TcpStream) {
    let http_request: Vec<String> = collect_request(&stream);
    println!("Received request: \n\n{}", http_request.join("\n"));

    let response: String = get_response(&http_request);
    println!("Sending response: {}\n\n", response);
    stream.write_all(response.as_bytes()).unwrap();
}


fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!");

    // Uncomment this block to pass the first stage
    let listener = TcpListener::bind("127.0.0.1:4221").unwrap();

    for stream in listener.incoming() {
        match stream {
            Ok(_stream) => {
                println!("accepted new connection");
                handle_connection(_stream);
            }
            Err(e) => {
                println!("error: {}", e);
            }
        }
    }




}
