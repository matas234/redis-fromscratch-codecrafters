use std::net::TcpListener;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

mod client;
mod command;
mod commands;
mod db;
mod error;
mod resp;
mod stream_id;
mod timeout;
mod transaction;

use client::Client;
use db::Db;

#[derive(Default)]
pub struct Store {
    db: Mutex<Db>,
    pushed: Condvar,
}

const DEFAULT_PORT: u16 = 6379;

fn parse_post(
    mut args: impl Iterator<Item = String>,
) -> Result<u16, String> {
    while let Some(arg) = args.next() {
        if arg == "--port" {
            let value = args.next().ok_or("--port needs a value")?;
            return value
                .parse()
                .map_err(|_| format!("Invalid port: {value}"));
        }
    }
    Ok(DEFAULT_PORT)
}

fn main() {
    println!("Logs from your program will appear here!");

    let port = parse_post(std::env::args().skip(1)).unwrap_or_else(
        |message| {
            eprintln!("{message}");
            std::process::exit(1);
        },
    );

    let listener =
        TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let store = Arc::new(Store::default());

    for stream in listener.incoming() {
        let store_clone = Arc::clone(&store);

        thread::spawn(move || match stream {
            Ok(stream) => {
                let mut client = Client::new(stream, store_clone);
                if let Err(conn_err) = client.handle_client() {
                    println!("connection error: {conn_err}");
                }
            }
            Err(e) => println!("error: {e}"),
        });
    }
}
