use std::{io::Write, net::TcpStream};

pub fn send_bulk_string(stream: &mut TcpStream, word: &str) {
    stream
        .write_all(format!("${}\r\n{}\r\n", word.len(), word).as_bytes())
        .unwrap();
}

pub fn send_simple_string(stream: &mut TcpStream, word: &str) {
    stream
        .write_all(format!("+{}\r\n", word).as_bytes())
        .unwrap();
}

pub fn send_list(stream: &mut TcpStream, list: &[String]) {
    let mut reply = format!("*{}\r\n", list.len());

    for item in list {
        reply.push_str(&format!("${}\r\n{}\r\n",item.len(), item));
    }
    stream.write_all(reply.as_bytes()).unwrap();
}

pub fn send_null_list(stream: &mut TcpStream) {
    stream.write_all("*-1\r\n".as_bytes()).unwrap();
}

pub fn send_integer(stream: &mut TcpStream, number: i64) {
    stream
        .write_all(format!(":{:+}\r\n", number).as_bytes())
        .unwrap();
}

pub fn send_null_bulk_string(stream: &mut TcpStream) {
    stream.write_all(b"$-1\r\n").unwrap();
}
