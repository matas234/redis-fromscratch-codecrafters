use std::collections::HashMap;
use std::io;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use crate::Store;
use crate::command::{Command, parse_command};
use crate::commands::execute_command;
use crate::error::CommandError;
use crate::resp::Reply;
use crate::transaction::Transaction;

pub struct Client {
    stream: TcpStream,
    store: Arc<Store>,
    buffer: [u8; 512],
    transaction: Transaction,
}

impl Client {
    pub fn new(stream: TcpStream, store: Arc<Store>) -> Self {
        Self {
            stream,
            store,
            buffer: [0; 512],
            transaction: Transaction::default(),
        }
    }

    fn read_bytes(&mut self) -> io::Result<usize> {
        self.stream.read(&mut self.buffer)
    }

    fn write_response(&mut self, response: String) -> io::Result<()> {
        self.stream.write_all(response.as_bytes())
    }

    fn respond(&mut self, bytes_read: usize) -> String {
        let input = &self.buffer[..bytes_read];

        let result = parse_command(input)
            .and_then(|command| self.run_command(command));
        match result {
            Ok(reply) => reply.encode(),
            Err(error) => format!("-{error}\r\n"),
        }
    }

    pub fn handle_client(&mut self) -> io::Result<()> {
        loop {
            let bytes_read = self.read_bytes()?;
            if bytes_read == 0 {
                // client disconnected
                return Ok(());
            }
            let response = self.respond(bytes_read);
            self.write_response(response)?;
        }
    }
}

impl Client {
    fn run_command(
        &mut self,
        command: Command,
    ) -> Result<Reply, CommandError> {
        match command {
            Command::Multi => self.transaction.start_transaction(),
            Command::Exec => self.run_exec(),
            Command::Discard => {
                self.transaction.discard_transaction()
            }
            Command::Watch { keys } => {
                self.transaction.watch_transaction(&self.store, &keys)
            }
            Command::UnWatch { keys } => {
                self.transaction.unwatch_transaction(&keys)
            }
            _ if self.transaction.is_in_multi() => {
                self.transaction.enqueue(command);
                Ok(Reply::Simple("QUEUED"))
            }
            _ => execute_command(command, &self.store),
        }
    }

    fn run_exec(&mut self) -> Result<Reply, CommandError> {
        let queued_commands =
            self.transaction.try_take_commands(&self.store)?;
        let Some(queued_commands) = queued_commands else {
            return Ok(Reply::NullArray);
        };
        let mut replies: Vec<Reply> = Vec::new();
        for command in queued_commands {
            let reply = match execute_command(command, &self.store) {
                Ok(reply) => reply,
                Err(error) => Reply::Error(error.to_string()),
            };
            replies.push(reply);
        }
        Ok(Reply::Nested(replies))
    }
}
