use std::io;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;

use crate::Store;
use crate::command::{Command, parse_command};
use crate::commands::execute_command;
use crate::error::CommandError;
use crate::resp::Reply;
use crate::server::Server;
use crate::transaction::Transaction;

pub struct Client {
    stream: TcpStream,
    store: Arc<Store>,
    server: Arc<Server>,
    buffer: [u8; 512],
    transaction: Transaction,
}

impl Client {
    pub fn new(stream: TcpStream, store: Arc<Store>, server: Arc<Server>) -> Self {
        Self {
            stream,
            store,
            server,
            buffer: [0; 512],
            transaction: Transaction::default(),
        }
    }

    fn read_bytes(&mut self) -> io::Result<usize> {
        self.stream.read(&mut self.buffer)
    }

    fn respond(&mut self, bytes_read: usize) -> io::Result<()> {
        let input = self.buffer[..bytes_read].to_vec();
        let result = parse_command(&input)
            .and_then(|command| self.run_command(command, input));
        self.report_error(result)
    }

    fn report_error(&mut self, result: Result<(), CommandError>) -> io::Result<()> {
        match result {
            Ok(()) => Ok(()),
            Err(CommandError::Io(error)) => Err(error),
            Err(error) => {
                let reply = Reply::Error(error.to_string());
                self.stream.write_all(&reply.encode())
            }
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
            self.respond(bytes_read)?;
        }
    }
}

impl Client {
    fn run_command(
        &mut self,
        command: Command,
        input: Vec<u8>,
    ) -> Result<(), CommandError> {
        let stream = &mut self.stream;
        match command {
            Command::Multi => self.transaction.start_transaction(stream),
            Command::Exec => self.run_exec(),
            Command::Discard => self.transaction.discard_transaction(stream),
            Command::Watch { keys } => {
                self.transaction.watch_transaction(&self.store, &keys, stream)
            }
            Command::UnWatch => self.transaction.unwatch_transaction(stream),
            _ if self.transaction.is_in_multi() => {
                self.transaction.enqueue(command, input);
                Reply::Simple("QUEUED".to_string()).write_to(stream)
            }
            _ => self.execute_and_propogate(command, &input),
        }
    }

    fn execute_and_propogate(
        &mut self,
        command: Command,
        input: &[u8],
    ) -> Result<(), CommandError> {
        let command_is_write = command.is_write();
        let result =
            execute_command(command, &self.store, &self.server, &mut self.stream);
        // An Io error means only the reply failed: the write itself was applied.
        let was_applied = matches!(result, Ok(()) | Err(CommandError::Io(_)));
        if command_is_write && was_applied {
            self.server.propogate(input);
        }
        result
    }

    fn run_exec(&mut self) -> Result<(), CommandError> {
        let queued_commands = self.transaction.try_take_commands(&self.store)?;
        let Some(queued_commands) = queued_commands else {
            return Reply::NullArray.write_to(&mut self.stream);
        };
        let header = format!("*{}\r\n", queued_commands.len());
        let mut outcome = self.stream.write_all(header.as_bytes());
        // A failed reply must not stop the rest of the transaction.
        for queued in queued_commands {
            let result = self.execute_and_propogate(queued.command, &queued.input);
            outcome = outcome.and(self.report_error(result));
        }
        Ok(outcome?)
    }
}
