use crate::error::CommandError;
use crate::timeout::Timeout;

use std::time::{Duration, Instant};

pub enum ConfigKey {
    Dir,
    DbFileName,
    AppendOnly,
    AppendDirName,
    AppendFileName,
    AppendFSync,
}

impl ConfigKey {
    const ALL: [Self; 6] = [
        Self::Dir,
        Self::DbFileName,
        Self::AppendOnly,
        Self::AppendDirName,
        Self::AppendFileName,
        Self::AppendFSync,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::Dir => "dir",
            Self::DbFileName => "dbfilename",
            Self::AppendOnly => "appendonly",
            Self::AppendDirName => "appenddirname",
            Self::AppendFileName => "appendfilename",
            Self::AppendFSync => "appendfsync",
        }
    }

    fn from_name(name: &str) -> Result<Self, CommandError> {
        Self::ALL
            .into_iter()
            .find(|key| key.name().eq_ignore_ascii_case(name))
            .ok_or(CommandError::Syntax)
    }
}

pub enum Command {
    Ping,
    Echo(String),
    Get(String),
    Set {
        key: String,
        value: String,
        expires_at: Option<Instant>,
    },
    RPush {
        key: String,
        elements: Vec<String>,
    },
    LPush {
        key: String,
        elements: Vec<String>,
    },
    LPop {
        key: String,
        number: Option<usize>,
    },
    LRange {
        key: String,
        start: i64,
        end: i64,
    },
    LLen {
        key: String,
    },
    BLPop {
        key: String,
        timeout_until: Timeout,
    },
    Type {
        key: String,
    },
    XAdd {
        key: String,
        entry_id: String,
        fields: Vec<(String, String)>,
    },
    XRange {
        key: String,
        start_id: String,
        end_id: String,
    },
    XRead {
        keys: Vec<String>,
        ids: Vec<String>,
        timeout_until: Timeout,
    },
    Incr {
        key: String,
    },
    Multi,
    Exec,
    Discard,
    Watch {
        keys: Vec<String>,
    },
    UnWatch,
    Info,
    ReplConfig,
    ReplConfigGetAck,
    ReplConfigAck {
        offset: u64,
    },
    PSync {
        replicationid: String,
        offset: i64,
    },
    Wait {
        num_replicas: u64,
        timeout: Duration,
    },
    ConfigGet {
        config_key: ConfigKey,
    },
    Keys {
        pattern: String,
    },
}

impl Command {
    // BLPop is left out: a replica that replays it could block.
    pub fn is_write(&self) -> bool {
        matches!(
            self,
            Self::Set { .. }
                | Self::RPush { .. }
                | Self::LPush { .. }
                | Self::LPop { .. }
                | Self::XAdd { .. }
                | Self::Incr { .. }
        )
    }

    // These run immediately inside MULTI instead of being queued.
    pub fn controls_transaction(&self) -> bool {
        matches!(
            self,
            Self::Multi
                | Self::Exec
                | Self::Discard
                | Self::Watch { .. }
                | Self::UnWatch
        )
    }
}

struct Args<I> {
    parts: I,
    command: String,
}

impl<'a, I: Iterator<Item = &'a str>> Args<I> {
    fn next_arg(&mut self) -> Result<&'a str, CommandError> {
        self.parts
            .next()
            .ok_or_else(|| CommandError::WrongArguments(self.command.clone()))
    }
}

fn next_number<'a, T: std::str::FromStr>(
    parts: &mut impl Iterator<Item = &'a str>,
) -> Result<T, CommandError> {
    let text = parts.next().ok_or(CommandError::WrongArgCount)?;
    text.parse().map_err(|_| CommandError::NotAnInteger)
}

fn parse_expiry<'a>(
    parts: &mut impl Iterator<Item = &'a str>,
) -> Result<Option<Duration>, CommandError> {
    let Some(option) = parts.next() else {
        return Ok(None);
    };
    if option.eq_ignore_ascii_case("PX") {
        let expiry: u64 = next_number(parts)?;
        return Ok(Some(Duration::from_millis(expiry)));
    }
    if option.eq_ignore_ascii_case("EX") {
        let expiry: u64 = next_number(parts)?;
        return Ok(Some(Duration::from_secs(expiry)));
    }
    Err(CommandError::Syntax)
}

/// For `$3\r\nSET\r\n`, returns 3 and the position of the `S`.
fn read_header(bytes: &[u8], start: usize) -> Option<(usize, usize)> {
    let rest = bytes.get(start..)?;
    let line_end = rest.windows(2).position(|pair| pair == b"\r\n")?;
    let digits = std::str::from_utf8(rest.get(1..line_end)?).ok()?;
    Some((digits.parse().ok()?, start + line_end + 2))
}

/// Size of the first command in bytes, or `None` if it hasn't fully arrived.
pub fn command_length(bytes: &[u8]) -> Option<usize> {
    let (argument_count, mut end) = read_header(bytes, 0)?;
    for _ in 0..argument_count {
        let (length, start) = read_header(bytes, end)?;
        end = start + length + 2;
    }
    (end <= bytes.len()).then_some(end)
}

pub fn parse_command(content: &[u8]) -> Result<Command, CommandError> {
    let text = String::from_utf8_lossy(content);

    let mut parts = text.split("\r\n").skip(2).step_by(2);
    let command_name = parts.next().ok_or(CommandError::Syntax)?;

    let mut args = Args {
        parts,
        command: command_name.to_lowercase(),
    };

    match command_name {
        "PING" => Ok(Command::Ping),
        "ECHO" => Ok(Command::Echo(args.next_arg()?.into())),
        "GET" => Ok(Command::Get(args.next_arg()?.into())),
        "SET" => {
            let key = args.next_arg()?.into();
            let value = args.next_arg()?.into();
            let expiry = parse_expiry(&mut args.parts)?;
            let expires_at = expiry.map(|duration| Instant::now() + duration);
            Ok(Command::Set {
                key,
                value,
                expires_at,
            })
        }
        "RPUSH" => {
            let key = args.next_arg()?.into();
            let elements = args.parts.map(String::from).collect();
            Ok(Command::RPush { key, elements })
        }
        "LPUSH" => {
            let key = args.next_arg()?.into();
            let elements = args.parts.map(String::from).collect();
            Ok(Command::LPush { key, elements })
        }
        "LPOP" => {
            let key = args.next_arg()?.into();
            let number = match args.parts.next() {
                Some(text) => {
                    Some(text.parse().map_err(|_| CommandError::NotAnInteger)?)
                }
                None => None,
            };
            Ok(Command::LPop { key, number })
        }
        "LRANGE" => {
            let key = args.next_arg()?.into();
            let start: i64 = next_number(&mut args.parts)?;
            let end: i64 = next_number(&mut args.parts)?;
            Ok(Command::LRange { key, start, end })
        }
        "LLEN" => {
            let key = args.next_arg()?.into();
            Ok(Command::LLen { key })
        }
        "BLPOP" => {
            let key = args.next_arg()?.into();
            let seconds: f64 = next_number(&mut args.parts)?;

            let duration = Duration::try_from_secs_f64(seconds)
                .map_err(|_| CommandError::Syntax)?;
            let timeout_until = Timeout::to_timeout(duration);
            Ok(Command::BLPop { key, timeout_until })
        }
        "TYPE" => {
            let key = args.next_arg()?.into();
            Ok(Command::Type { key })
        }
        "XADD" => {
            let key = args.next_arg()?.into();
            let entry_id = args.next_arg()?.into();

            let mut fields: Vec<(String, String)> = Vec::new();

            // bad input accepted (odd)
            while let Some(field_key) = args.parts.next()
                && let Some(field_entry) = args.parts.next()
            {
                fields.push((field_key.to_string(), field_entry.to_string()));
            }
            Ok(Command::XAdd {
                key,
                entry_id,
                fields,
            })
        }
        "XRANGE" => {
            let key = args.next_arg()?.into();
            let start_id = args.next_arg()?.into();
            let end_id = args.next_arg()?.into();

            Ok(Command::XRange {
                key,
                start_id,
                end_id,
            })
        }
        "XREAD" => {
            let timeout_until =
                match args.next_arg()?.to_ascii_lowercase().as_str() {
                    "streams" => Timeout::NoBlock,
                    "block" => {
                        let value = args.next_arg()?;
                        let duration_to_timeout = value
                            .parse::<u64>()
                            .map_err(|_| CommandError::Syntax)?;
                        if !args.next_arg()?.eq_ignore_ascii_case("streams") {
                            return Err(CommandError::Syntax);
                        }
                        Timeout::to_timeout(Duration::from_millis(
                            duration_to_timeout,
                        ))
                    }
                    _ => {
                        return Err(CommandError::WrongArguments(
                            "XREAD".into(),
                        ));
                    }
                };

            let mut keys_ids: Vec<String> = Vec::new();

            for value in args.parts {
                keys_ids.push(value.to_string());
            }

            if !keys_ids.len().is_multiple_of(2) {
                return Err(CommandError::StreamUnbalanced);
            }

            let mid = keys_ids.len() / 2;

            let (keys, ids) = keys_ids.split_at(mid);

            Ok(Command::XRead {
                keys: Vec::from(keys),
                ids: Vec::from(ids),
                timeout_until,
            })
        }
        "INCR" => {
            let key = args.next_arg()?.into();
            Ok(Command::Incr { key })
        }
        "MULTI" => Ok(Command::Multi),
        "EXEC" => Ok(Command::Exec),
        "DISCARD" => Ok(Command::Discard),
        "WATCH" => {
            let mut keys: Vec<String> = Vec::new();

            while let Ok(key) = args.next_arg() {
                keys.push(key.to_string());
            }
            match keys.len() {
                0 => Err(CommandError::WrongArguments("WATCH".into())),
                _ => Ok(Command::Watch { keys }),
            }
        }
        "UNWATCH" => {
            if args.next_arg().is_ok() {
                return Err(CommandError::WrongArguments(
                    "UNWATCH".to_string(),
                ));
            }
            Ok(Command::UnWatch)
        }
        "INFO" => Ok(Command::Info),
        "REPLCONF" => {
            let option = args.next_arg()?;
            if option.eq_ignore_ascii_case("GETACK") {
                return Ok(Command::ReplConfigGetAck);
            }
            if option.eq_ignore_ascii_case("ACK") {
                let offset = next_number(&mut args.parts)?;
                return Ok(Command::ReplConfigAck { offset });
            }
            Ok(Command::ReplConfig)
        }
        "PSYNC" => Ok(Command::PSync {
            replicationid: "?".into(),
            offset: -1,
        }),
        "WAIT" => {
            let num_replicas = next_number(&mut args.parts)?;
            let timeout = next_number(&mut args.parts)?;

            Ok(Command::Wait {
                num_replicas,
                timeout: Duration::from_millis(timeout),
            })
        }
        "CONFIG" => {
            if !args.next_arg()?.eq_ignore_ascii_case("GET") {
                return Err(CommandError::Syntax);
            }
            let config_key = ConfigKey::from_name(args.next_arg()?)?;
            Ok(Command::ConfigGet { config_key })
        }
        "KEYS" => {
            let pattern = args.next_arg()?.to_string();
            Ok(Command::Keys { pattern })
        }
        unknown_command => {
            Err(CommandError::UnknownCommand(unknown_command.into()))
        }
    }
}
