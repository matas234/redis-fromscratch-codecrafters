mod execute;
mod general;
mod lists;
mod persistence;
mod replication;
mod streams;
mod strings;
mod transaction;

use std::io;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use crate::Store;
use crate::command::{command_length, parse_command};
use crate::db::Db;
use crate::error::CommandError;
use crate::resp::Reply;
use crate::server::Server;
use transaction::Transaction;

pub struct Client {
    stream: TcpStream,
    store: Arc<Store>,
    server: Arc<Server>,
    buffer: [u8; 512],
    pending: Vec<u8>,
    transaction: Transaction,
    is_master_connection: bool,
}

impl Client {
    pub fn new(
        stream: TcpStream,
        store: Arc<Store>,
        server: Arc<Server>,
        is_master_connection: bool,
    ) -> Self {
        Self {
            stream,
            store,
            server,
            buffer: [0; 512],
            pending: Vec::new(),
            transaction: Transaction::default(),
            is_master_connection,
        }
    }
    pub fn handle_client(&mut self) -> io::Result<()> {
        // EXEC sends several small writes, which Nagle's algorithm would delay.
        self.stream.set_nodelay(true)?;
        loop {
            let bytes_read = self.read_bytes()?;
            if bytes_read == 0 {
                // client disconnected
                return Ok(());
            }
            self.pending.extend_from_slice(&self.buffer[..bytes_read]);
            while let Some(length) = command_length(&self.pending) {
                let input: Vec<u8> = self.pending.drain(..length).collect();
                let result = parse_command(&input)
                    .and_then(|command| self.run_command(command, input));

                if self.is_master_connection && result.is_ok() {
                    self.server.replication.record_processed(length as u64);
                }

                self.report_error(result)?;
            }
        }
    }

    fn read_bytes(&mut self) -> io::Result<usize> {
        self.stream.read(&mut self.buffer)
    }
    fn report_error(
        &mut self,
        result: Result<(), CommandError>,
    ) -> io::Result<()> {
        match result {
            Ok(()) => Ok(()),
            Err(CommandError::Io(error)) => Err(error),
            Err(error) => {
                let reply = Reply::Error(error.to_string());
                self.send_bytes(&reply.encode())
            }
        }
    }

    fn send_reply(&mut self, reply: Reply) -> Result<(), CommandError> {
        self.send_bytes(&reply.encode())?;
        Ok(())
    }

    fn send_bytes(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.is_master_connection {
            return Ok(());
        }
        self.stream.write_all(bytes)
    }
}
