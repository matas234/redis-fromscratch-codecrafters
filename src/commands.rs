
use std::collections::VecDeque;
use std::net::TcpStream;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::db::{Db, Entry, Value};
use crate::resp;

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
    LLEN {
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
        },
        "RPUSH" => {
            let key = parts.next()?.into();
            let elements = parts
                .map(String::from)
                .collect();
            Some(Command::RPush {
                key,
                elements,
            })
        },
        "LPUSH" => {
            let key = parts.next()?.into();
            let elements = parts
                .map(String::from)
                .collect();
            Some(Command::LPush {
                key,
                elements 
            })
        },
        "LPOP" => {
            let key = parts.next()?.into();
            let number = match parts.next() {
                Some(part) => Some(part.parse().ok()?),
                None => None,
            };
            Some(Command::LPop { key, number })
        },
        "LRANGE" => {
            let key = parts.next()?.into();
            let start = parts.next()?.parse().ok()?;
            let end = parts.next()?.parse().ok()?;
            Some(Command::LRange {
                key,
                start,
                end,
            })
        },
        "LLEN" => {
            let key = parts.next()?.into();
            Some(Command::LLEN { key })
        },
        "BLPOP" => {
            let key = parts.next()?.into();
            let seconds: f64 = parts.next()?.parse().ok()?;
            
            let timeout_until = (seconds > 0.0)
                    .then(|| Instant::now() + Duration::from_secs_f64(seconds));

            Some(Command::BLPop { key, timeout_until })
        },
        "TYPE" => {
            let key = parts.next()?.into();
            Some(Command::Type { key })
        }
        _ => None,
    }
}

fn get(stream: &mut TcpStream, db: &Mutex<Db>, key: &str) {
    let db = db.lock().unwrap();
    match db.get(key) {
        Some(entry) if !entry.is_expired() => send_value(stream, &entry.value),
        _ => resp::send_null_bulk_string(stream),
    }
}

fn send_value(stream: &mut TcpStream, value: &Value) {
    match value {
        Value::Text(text) => resp::send_bulk_string(stream, text),
        Value::List(list) =>{ 
            let items: Vec<String> = list.iter().cloned().collect();
            resp::send_list(stream, &items); 
        }
    }
}

fn set(stream: &mut TcpStream, db: &Mutex<Db>, key: String, entry: Entry) {
    db.lock().unwrap().insert(key, entry);
    resp::send_simple_string(stream, "OK");
}

fn rpush(
    stream: &mut TcpStream,
    db: &Mutex<Db>,
    key: String,
    elements: Vec<String>,
    pushed: &Condvar
) {
    push(stream, db, key, |list| list.extend(elements));
    pushed.notify_all();
}

fn lpush(
    stream: &mut TcpStream,
    db: &Mutex<Db>,
    key: String,
    elements: Vec<String>,
    pushed: &Condvar,
) {
    push(stream, db, key, |list| {
        for element in elements {
            list.push_front(element);
        }
    });
    pushed.notify_all();
}

fn push(
    stream: &mut TcpStream,
    db: &Mutex<Db>,
    key: String,
    add: impl FnOnce(&mut VecDeque<String>),
) {
    let mut db = db.lock().unwrap();

    let entry = db.entry(key).or_insert_with(|| Entry {
        value: Value::List(VecDeque::new()),
        expires_at: None,
    });

    let Value::List(list) = &mut entry.value else {
        println!("WRONGTYPE");
        return;
    };
    add(list);
    resp::send_integer(stream, list.len() as i64);
}


fn to_position(index: i64, length: usize) -> usize {
    if index < 0 {
        return (index + length as i64).max(0) as usize;
    }
    return index as usize;
}

fn lrange(stream: &mut TcpStream, db: &Mutex<Db>, key: String, start: i64, end: i64) {
    let db = db.lock().unwrap();
    match db.get(&key) {
        Some(Entry { value: Value::List(list), .. }) => {
            let length: usize = list.len();

            let start = to_position(start, length).clamp(0, length-1);
            let end = to_position(end, length).clamp(0, length-1);
            
            if start > length || start > end {
                resp::send_list(stream, &[]);
                return;
            } 

            let items: Vec<String> = 
                list.range(start..=end).cloned().collect();

            resp::send_list(stream, &items);

        }
        Some(_) => println!("cannot perform lrange"),
        None => { resp::send_list(stream, &[]); }
    } 
}

fn llen(stream: &mut TcpStream, db: &Mutex<Db>, key: String) {
    let db = db.lock().unwrap();
    match db.get(&key) {
        Some(Entry {value: Value::List(list), ..}) => {
            resp::send_integer(stream, list.len() as i64);    
        },
        Some(_) => println!("cannot perform llen on non list"),
        None => { resp::send_integer(stream, 0); }
    }
}

fn lpop(stream: &mut TcpStream, db: &Mutex<Db>, key: String, number: Option<usize>) {
    let mut db = db.lock().unwrap();

    let list = match db.get_mut(&key) {
        Some(Entry {value: Value::List(list), ..}) => list,
        Some(_) => return println!("WRONGTYPE"),
        _ => return resp::send_bulk_string(stream, ""),
    };

    let Some(number) = number else {
        match list.pop_front() {
            Some(popped) => resp::send_bulk_string(stream, &popped),
            None => resp::send_bulk_string(stream, ""),
        };
        return;
    };
    let count = number.min(list.len());
    let popped: Vec<String> = list.drain(0..count).collect();
    resp::send_list(stream, &popped);

}

fn pop_first(db: &mut Db, key: &str) -> Option<String> {
    let Some(Entry { value: Value::List(list), .. }) = db.get_mut(key) else {
        return None;
    };
    list.pop_front()
}


fn blpop(
    stream: &mut TcpStream,
    db: &Mutex<Db>,
    key: String,
    timeout_until: Option<Instant>, 
    pushed: &Condvar,
) {
    let mut guard = db.lock().unwrap();
    loop {
        if let Some(item) = pop_first(&mut guard, &key) {
            return resp::send_list(stream, &[key, item]);
        }
        if timeout_until.is_some_and(|deadline| Instant::now() >= deadline) {
            return resp::send_null_list(stream);
        }
        guard = pushed.wait_timeout(guard, Duration::from_millis(10)).unwrap().0;
    }
}

pub fn type_cd(
    stream: &mut TcpStream,
    db: &Mutex<Db>,
    key: String,
) {
    let db = db.lock().unwrap();
    match db.get(&key) {
        Some(Entry {value: Value::List(_), ..}) => {
            resp::send_simple_string(stream, "list");
        },
        Some(Entry {value: Value::Text(_), ..}) => {
            resp::send_simple_string(stream, "string");
        },
        None => {
            resp::send_simple_string(stream, "none");
        },
    }
}


pub fn execute_command(
    command: Command,
    db: &Mutex<Db>,
    stream: &mut TcpStream,
    pushed: &Condvar
) {
    match command {
        Command::Ping => resp::send_simple_string(stream, "PONG"),
        Command::Echo(word) => resp::send_bulk_string(stream, &word),
        Command::Get(key) => get(stream, db, &key),
        Command::RPush { key, elements } => rpush(stream, db, key, elements, pushed),
        Command::LPush { key, elements } => lpush(stream, db, key, elements, pushed),
        Command::LPop { key, number } => lpop(stream, db, key, number),
        Command::LRange { key, start, end } => lrange(stream, db, key, start, end),
        Command::LLEN { key } => llen(stream, db, key),
        Command::BLPop { key, timeout_until } => blpop(stream, db, key, timeout_until, pushed),
        Command::Type { key } => type_cd(stream, db, key),
        Command::Set {
            key,
            value,
            expires_at,
        } => {
            let value = Value::Text(value);
            set(stream, db, key, Entry { value, expires_at });
        }
    }
}
