use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, Condvar};
use std::thread;

mod commands;
mod db;
mod resp;

use commands::{parse_command, execute_command};
use db::Db;

struct Store {
    db: Mutex<Db>,
    pushed: Condvar,
}

fn handle_client(stream: &mut TcpStream, db: &(Mutex<Db>, Condvar)) {
    let mut buffer = [0u8; 512];
    let (db, pushed) = db;
    loop {
        let bytes_read = stream.read(&mut buffer).unwrap();
        if bytes_read == 0 {
            break;
        }
        match parse_command(&buffer[..bytes_read]) {
            Some(command) => execute_command(command, db, stream, pushed),
            None => println!("invalid message"),
        }
    }
}

fn main() {
    println!("Logs from your program will appear here!");

    let listener = TcpListener::bind("127.0.0.1:6379").unwrap();
    let db = Arc::new((Mutex::new(Db::new()), Condvar::new()));
    for stream in listener.incoming() {
        let db = Arc::clone(&db);
        thread::spawn(move || match stream {
            Ok(mut stream) => handle_client(&mut stream, &db),
            Err(e) => println!("error: {}", e),
        });
    }
}
