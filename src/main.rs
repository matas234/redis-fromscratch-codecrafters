#![allow(unused_imports)]
use std::mem::discriminant;
use std::net::{TcpListener, TcpStream};
use std::io::{Write, Read};
use std::{option, thread};
use std::collections::HashMap;
use std::time::{Duration, Instant};

use std::sync::{Arc, Mutex};

use bytes::buf;


enum Command {
    Ping,
    Echo(String),
    Get(String),
    Set {
        key: String,
        value: String,
        expires_at: Option<Instant>,
    },
}

struct Entry {
    value: String,
    expires_at: Option<Instant>,
}

fn parse_command(content: &[u8]) -> Option<Command> {
    let text = String::from_utf8_lossy(content);
    let mut parts = text
        .split("\r\n")
        .filter(|line| !line.is_empty() && !line.starts_with(['*', '$']));

    match parts.next()? {
        "PING" => Some(Command::Ping),
        "ECHO" => Some(Command::Echo(parts.next()?.into())),
        "GET" => Some(Command::Get(parts.next()?.into())),
        "SET" => {
            let key = parts.next()?.into();
            let value = parts.next()?.into();

            let expiry = match parts.next() {
                Some(option) if option.eq_ignore_ascii_case("PX") => {
                    Some(Duration::from_millis(parts.next()?.parse().ok()?))
                },
                Some(option) if option.eq_ignore_ascii_case("EX") => {
                    Some(Duration::from_secs(parts.next()?.parse().ok()?))
                }
                Some(_) => return None,
                None => None,
            };
            let expires_at = expiry.map(|duration| Instant::now() + duration );
            Some(Command::Set { key, value, expires_at })
        }
        _ => None,
    }
}

fn send_bulk_string(stream: &mut TcpStream, word: &str) {
    stream.write_all(
        format!("${}\r\n{}\r\n", word.len(), word)
        .as_bytes()
    ).unwrap();
}


fn send_simple_string(stream: &mut TcpStream, word: &str) {
    stream.write_all(
        format!("+{}\r\n", word)
        .as_bytes()
    ).unwrap();   
}


fn execute_command(
    command: Command,
    db: &mut Arc<Mutex<HashMap<String, Entry>>>,
    stream: &mut TcpStream,
) {
    match command {
        Command::Ping => {
            send_simple_string(stream, "PONG");
        }
        Command::Echo(word) => {
            send_bulk_string(stream, &word);
        }
        Command::Get(key) => {
            let db = db.lock().unwrap();
            match db.get(&key) {
                Some(Entry {value, expires_at}) 
                    if expires_at.is_none_or(|duration| Instant::now() < duration) => 
                {
                    send_bulk_string(stream, &value);
                }
                None => {
                    stream.write_all(b"$-1\r\n").unwrap();
                }
                _ => {
                    stream.write_all(b"$-1\r\n").unwrap();                  
                }
            }
        }
        Command::Set { key, value, expires_at } => {
            let mut db = db.lock().unwrap();

            let entry = Entry {value, expires_at};
            db.insert(key, entry);          

            send_simple_string(stream, "OK");     
        }
    }
}


fn handle_client(
    stream: &mut TcpStream,
    db: &mut Arc<Mutex<HashMap<String, Entry>>>
) {
    let mut buffer = [0u8; 512];
    loop {
        let bytes_read = stream.read(&mut buffer).unwrap();
        
        if bytes_read == 0 { break; }

        let message: &[u8] = &buffer[..bytes_read];
        let command = parse_command(message);

        match command {
            Some(command) => execute_command(command, db, stream),
            None => println!("invalid message"),
        }

    }

}


fn main() {
    // You can use print statements as follows for debugging, they'll be visible when running tests.
    println!("Logs from your program will appear here!");

    let listener = TcpListener::bind("127.0.0.1:6379").unwrap();
    let db: Arc<Mutex<HashMap<String, Entry>>>
        = Arc::new(Mutex::new(HashMap::<String, Entry>::new()));

    for stream in listener.incoming() {
        let mut db = db.clone();
        thread::spawn(move || {
            match stream {
                Ok(mut stream) => {
                    handle_client(&mut stream, &mut db);
                }
                Err(e) => {
                    println!("error: {}", e);
                }
            }
        });
    }
    
    
}
