mod lists;
mod strings;

use std::sync::{Condvar, Mutex};

use crate::command::Command;
use crate::db::{Db, Entry, Value};
use crate::resp::Reply;

use lists::{blpop, llen, lpop, lpush, lrange, rpush};
use strings::{get, set};

pub fn execute_command(command: Command, db: &Mutex<Db>, pushed: &Condvar) -> Reply {
    match command {
        Command::Ping => Reply::Simple("PONG"),
        Command::Echo(word) => Reply::Bulk(word),
        Command::Get(key) => get(db, &key),
        Command::RPush { key, elements } => rpush(db, key, elements, pushed),
        Command::LPush { key, elements } => lpush(db, key, elements, pushed),
        Command::LPop { key, number } => lpop(db, &key, number),
        Command::LRange { key, start, end } => lrange(db, &key, start, end),
        Command::LLen { key } => llen(db, &key),
        Command::BLPop { key, timeout_until } => blpop(db, key, timeout_until, pushed),
        Command::Type { key } => type_of(db, &key),
        Command::Set {
            key,
            value,
            expires_at,
        } => {
            let value = Value::Text(value);
            set(db, key, Entry { value, expires_at })
        }
    }
}

fn type_of(db: &Mutex<Db>, key: &str) -> Reply {
    let db = db.lock().unwrap();
    match db.get(key) {
        Some(Entry {
            value: Value::List(_),
            ..
        }) => Reply::Simple("list"),
        Some(Entry {
            value: Value::Text(_),
            ..
        }) => Reply::Simple("string"),
        None => Reply::Simple("none"),
    }
}
