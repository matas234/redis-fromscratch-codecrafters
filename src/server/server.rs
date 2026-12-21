use super::replication::Replication;
use crate::resp::Reply;
use crate::server::config;

use super::config::ServerConfig;
use super::handshake_error::HandshakeError;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);

pub struct Server {
    port: u16,
    replica_of: Option<String>,
    master_replid: String,
    pub replication: Replication,
    config: ServerConfig,
}

const DEFAULT_PORT: u16 = 6379;

impl Default for Server {
    fn default() -> Self {
        Self {
            port: DEFAULT_PORT,
            replica_of: None,
            master_replid: String::from(
                "8371b4fb1155b71f4a04d3e1bc3e18c4a990aeeb",
            ),
            replication: Replication::default(),
            config: ServerConfig::default(),
        }
    }
}

impl Server {
    // A replica runs the master's writes too, but has nobody to send them to.
    pub fn propagate(&self, bytes: &[u8]) {
        if self.is_master() {
            self.replication.propagate(bytes);
        }
    }

    pub fn is_master(&self) -> bool {
        self.replica_of.is_none()
    }

    pub fn config_dir(&self) -> &Path {
        &self.config.dir
    }

    pub fn config_db_file_name(&self) -> &str {
        &self.config.db_file_name
    }

    pub fn config_append_only(&self) -> bool {
        self.config.append_only
    }

    pub fn config_append_dir_name(&self) -> &Path {
        &self.config.append_dir_name
    }

    pub fn config_append_file_name(&self) -> &Path {
        &self.config.append_file_name
    }

    pub fn config_append_fsync(&self) -> &str {
        &self.config.append_fsync
    }

    /// handshakes with master and returns the stream
    /// if server is master itself then returns None
    pub fn handshake(&self) -> Result<Option<TcpStream>, HandshakeError> {
        let Some(master_address) = &self.replica_of else {
            return Ok(None);
        };
        let mut master_stream = TcpStream::connect(master_address)?;
        master_stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;

        self.handshake_with_master(&mut master_stream)?;
        // A master can stay quiet for longer than the handshake timeout.
        master_stream.set_read_timeout(None)?;

        Ok(Some(master_stream))
    }

    fn handshake_with_master(
        &self,
        master_stream: &mut TcpStream,
    ) -> Result<(), HandshakeError> {
        let to_send = Reply::Array(vec!["PING".into()]).encode();
        let to_receive = Reply::Simple("PONG".to_string()).encode();
        self.send_and_receive(master_stream, &to_send, &to_receive)?;

        let to_send = Reply::Array(vec![
            "REPLCONF".into(),
            "listening-port".into(),
            self.port.to_string(),
        ])
        .encode();
        let to_receive = Reply::Simple("OK".to_string()).encode();
        self.send_and_receive(master_stream, &to_send, &to_receive)?;

        let to_send = Reply::Array(vec![
            "REPLCONF".into(),
            "capa".into(),
            "psync2".into(),
        ])
        .encode();
        let to_receive = Reply::Simple("OK".to_string()).encode();
        self.send_and_receive(master_stream, &to_send, &to_receive)?;

        let to_send =
            Reply::Array(vec!["PSYNC".into(), "?".into(), "-1".into()])
                .encode();
        master_stream.write_all(&to_send)?;

        self.skip_full_resync(master_stream)
    }

    fn skip_full_resync(
        &self,
        master_stream: &mut TcpStream,
    ) -> Result<(), HandshakeError> {
        // One byte at a time, so it can't swallow the commands that follow.
        let mut reader = BufReader::with_capacity(1, master_stream);
        let mut line = String::new();
        reader.read_line(&mut line)?;
        line.clear();
        reader.read_line(&mut line)?;

        let digits = line.trim_start_matches('$').trim_end();
        let Ok(length) = digits.parse::<usize>() else {
            return Err(HandshakeError::UnexpectedReply {
                step: "rdb",
                got: line,
            });
        };
        let mut rdb = vec![0; length];
        reader.read_exact(&mut rdb)?;
        Ok(())
    }

    fn send_and_receive(
        &self,
        master_stream: &mut TcpStream,
        to_send: &[u8],
        to_receive: &[u8],
    ) -> Result<(), HandshakeError> {
        master_stream.write_all(to_send)?;

        let mut master_reader = BufReader::new(master_stream);
        let mut reader_output: String = String::new();
        master_reader.read_line(&mut reader_output)?;

        ///////////////////////////////
        if reader_output.as_bytes() != to_receive {
            return Err(HandshakeError::UnexpectedReply {
                step: "filler",
                got: reader_output,
            });
        }
        Ok(())
    }
}

fn parse_yes_no(text: &str) -> Result<bool, &'static str> {
    match text.to_ascii_lowercase().as_str() {
        "yes" => Ok(true),
        "no" => Ok(false),
        _ => Err("argument must be 'yes' or 'no'"),
    }
}

impl Server {
    pub fn replication_info(&self) -> String {
        [
            format!("role:{}", self.role()),
            format!("master_repl_offset:{}", self.replication.offset()),
            format!("master_replid:{}", self.master_replid),
        ]
        .join("\r\n")
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    pub fn master_replid(&self) -> String {
        self.master_replid.clone()
    }

    pub const fn role(&self) -> &str {
        match self.replica_of {
            Some(_) => "slave",
            None => "master",
        }
    }

    pub fn from_args(
        mut args: impl Iterator<Item = String>,
    ) -> Result<Self, String> {
        let mut server = Self::default();
        while let Some(arg) = args.next() {
            match arg.to_ascii_lowercase().as_str() {
                "--port" => {
                    let value = args.next().ok_or("--port needs a value")?;
                    server.port = value
                        .parse()
                        .map_err(|_| format!("invalid port: {value}"))?;
                }
                "--replicaof" => {
                    let value =
                        args.next().ok_or("--replicaof needs a value")?;
                    server.replica_of = Some(Self::parse_replicaof(&value)?);
                }
                "--dbfilename" => {
                    server.config.db_file_name =
                        args.next().ok_or("--dbfilename needs a value")?;
                }
                "--dir" => {
                    server.config.dir =
                        args.next().ok_or("--dir needs a value")?.into();
                }
                "--appendonly" => {
                    let value =
                        args.next().ok_or("--appendonly needs a value")?;
                    server.config.append_only = parse_yes_no(&value)?;
                }
                "--appenddirname" => {
                    server.config.append_dir_name = args
                        .next()
                        .ok_or("--appenddirname needs a value")?
                        .into();
                }
                "--appendfilename" => {
                    server.config.append_file_name = args
                        .next()
                        .ok_or("--appendfilename needs a value")?
                        .into();
                }
                "--appendfsync" => {
                    server.config.append_fsync =
                        args.next().ok_or("--appendfsync needs a value")?;
                }
                _ => return Err(format!("unknown argument: {arg}")),
            }
        }
        Ok(server)
    }

    fn parse_replicaof(text: &str) -> Result<String, String> {
        let (host, port) = text
            .split_once(' ')
            .ok_or_else(|| format!("expected '<host> <port>', got: {text}"))?;
        let port = port
            .parse::<u16>()
            .map_err(|_| format!("invalid port: {port}"))?;
        Ok(format!("{host}:{port}"))
    }
}
