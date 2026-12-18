use std::net::TcpListener;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

mod client;
mod command;
mod commands;
mod db;
mod error;
mod resp;
mod server;
mod stream_id;
mod timeout;
mod transaction;

use client::Client;
use db::Db;
use server::Server;

#[derive(Default)]
pub struct Store {
    db: Mutex<Db>,
    pushed: Condvar,
}

fn main() {
    println!("Logs from your program will appear here!");

    let server = Server::from_args(std::env::args().skip(1)).unwrap_or_else(|message| {
        eprintln!("{message}");
        std::process::exit(1);
    });
    let server = Arc::new(server);

    let listener = TcpListener::bind(format!("127.0.0.1:{}", server.port())).unwrap();

    if let Err(error) = server.handshake() {
        eprintln!("{error}");
        std::process::exit(1);
    }

    let store = Arc::new(Store::default());

    for stream in listener.incoming() {
        let store_clone = Arc::clone(&store);
        let server = Arc::clone(&server);
        thread::spawn(move || match stream {
            Ok(stream) => {
                let mut client = Client::new(stream, store_clone, server);
                if let Err(conn_err) = client.handle_client() {
                    println!("connection error: {conn_err}");
                }
            }
            Err(e) => println!("error: {e}"),
        });
    }
}
