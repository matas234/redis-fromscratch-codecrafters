use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

mod command;
mod commands;
mod db;
mod resp;

use command::parse_command;
use commands::execute_command;
use db::Db;

#[derive(Default)]
struct Store {
    db: Mutex<Db>,
    pushed: Condvar,
}

fn handle_client(stream: &mut TcpStream, store: &Store) {
    let mut buffer = [0u8; 512];
    loop {
        let bytes_read = stream.read(&mut buffer).unwrap();
        if bytes_read == 0 {
            break;
        }
        match parse_command(&buffer[..bytes_read]) {
            Some(command) => {
                let reply = execute_command(command, &store.db, &store.pushed);
                stream.write_all(reply.encode().as_bytes()).unwrap();
            }
            None => println!("invalid message"),
        }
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
