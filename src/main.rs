use std::net::TcpListener;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

mod client;
mod clock;
mod command;
mod db;
mod error;
mod rdb_file;
mod resp;
mod server;
mod stream_id;
mod timeout;

use client::Client;
use db::Db;
use server::Server;

#[derive(Default)]
pub struct Store {
    db: Mutex<Db>,
    pushed: Condvar,
}

fn load_database(store: &Store, server: &Server) {
    let path = server.config_dir().join(server.config_db_file_name());
    let entries = rdb_file::read(path).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });
    let mut db = store.db.lock().unwrap();
    for (key, stored) in entries {
        db.insert(key, stored);
    }
}

fn main() {
    println!("Logs from your program will appear here!");

    let server =
        Server::from_args(std::env::args().skip(1)).unwrap_or_else(|message| {
            eprintln!("{message}");
            std::process::exit(1);
        });
    let server = Arc::new(server);

    let listener =
        TcpListener::bind(format!("127.0.0.1:{}", server.port())).unwrap();

    let master_stream = server.handshake().unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(1);
    });

    let store = Arc::new(Store::default());
    load_database(&store, &server);

    if let Some(stream) = master_stream {
        let store = Arc::clone(&store);
        let server = Arc::clone(&server);
        thread::spawn(move || {
            let mut master = Client::new(stream, store, server, true);
            if let Err(error) = master.handle_client() {
                println!("master connection error: {error}");
            }
        });
    }

    for stream in listener.incoming() {
        let store_clone = Arc::clone(&store);
        let server = Arc::clone(&server);
        thread::spawn(move || match stream {
            Ok(stream) => {
                let mut client =
                    Client::new(stream, store_clone, server, false);
                if let Err(conn_err) = client.handle_client() {
                    println!("connection error: {conn_err}");
                }
            }
            Err(e) => println!("error: {e}"),
        });
    }
}
