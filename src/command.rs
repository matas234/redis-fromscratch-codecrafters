use std::time::{Duration, Instant};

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
        timeout_until: Option<Instant>,
    },
    Type {
        key: String,
    },
}

pub fn parse_command(content: &[u8]) -> Option<Command> {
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
                }
                Some(option) if option.eq_ignore_ascii_case("EX") => {
                    Some(Duration::from_secs(parts.next()?.parse().ok()?))
                }
                Some(_) => return None,
                None => None,
            };
            let expires_at = expiry.map(|duration| Instant::now() + duration);
            Some(Command::Set {
                key,
                value,
                expires_at,
            })
        }
        "RPUSH" => {
            let key = parts.next()?.into();
            let elements = parts.map(String::from).collect();
            Some(Command::RPush { key, elements })
        }
        "LPUSH" => {
            let key = parts.next()?.into();
            let elements = parts.map(String::from).collect();
            Some(Command::LPush { key, elements })
        }
        "LPOP" => {
            let key = parts.next()?.into();
            let number = match parts.next() {
                Some(part) => Some(part.parse().ok()?),
                None => None,
            };
            Some(Command::LPop { key, number })
        }
        "LRANGE" => {
            let key = parts.next()?.into();
            let start = parts.next()?.parse().ok()?;
            let end = parts.next()?.parse().ok()?;
            Some(Command::LRange { key, start, end })
        }
        "LLEN" => {
            let key = parts.next()?.into();
            Some(Command::LLen { key })
        }
        "BLPOP" => {
            let key = parts.next()?.into();
            let seconds: f64 = parts.next()?.parse().ok()?;

            let timeout_until = (seconds > 0.0)
                .then(|| Instant::now() + Duration::from_secs_f64(seconds));

            Some(Command::BLPop { key, timeout_until })
        }
        "TYPE" => {
            let key = parts.next()?.into();
            Some(Command::Type { key })
        }
        _ => None,
    }
}
