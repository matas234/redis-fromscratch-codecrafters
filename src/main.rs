use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

mod command;
mod commands;
mod db;
mod error;
mod resp;
mod stream_id;
mod timeout;

use command::parse_command;
use commands::execute_command;
use db::Db;

#[derive(Default)]
struct Store {
    db: Mutex<Db>,
    pushed: Condvar,
}

fn respond(input: &[u8], store: &Store) -> String {
    let result = parse_command(input).and_then(|command| {
        execute_command(command, &store.db, &store.pushed)
    });
    match result {
        Ok(reply) => reply.encode(),
        Err(error) => format!("-{error}\r\n"),
    }
}

fn handle_client(stream: &mut TcpStream, store: &Store) {
    let mut buffer = [0u8; 512];
    loop {
        let bytes_read = stream.read(&mut buffer).unwrap();
        if bytes_read == 0 {
            break;
        }
        let response = respond(&buffer[..bytes_read], store);
        stream.write_all(response.as_bytes()).unwrap();
    }
}

fn main() {
    println!("Logs from your program will appear here!");

    let listener = TcpListener::bind("127.0.0.1:6379").unwrap();
    let db = Arc::new(Store::default());
    for stream in listener.incoming() {
        let db = Arc::clone(&db);
        thread::spawn(move || match stream {
            Ok(mut stream) => handle_client(&mut stream, &db),
            Err(e) => println!("error: {e}"),
        });
    }
}
