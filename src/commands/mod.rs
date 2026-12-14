mod lists;
mod streams;
mod strings;

use std::sync::{Condvar, Mutex};

use crate::command::Command;
use crate::db::{Db, StoredValue, Value};
use crate::error::CommandError;
use crate::resp::Reply;

use lists::{blpop, llen, lpop, lpush, lrange, rpush};
use streams::{xadd, xrange, xread};
use strings::{get, set};

pub fn execute_command(
    command: Command,
    db: &Mutex<Db>,
    pushed: &Condvar,
) -> Result<Reply, CommandError> {
    match command {
        Command::Ping => Ok(Reply::Simple("PONG")),
        Command::Echo(word) => Ok(Reply::Bulk(word)),
        Command::Get(key) => get(db, &key),
        Command::RPush { key, elements } => {
            rpush(db, key, elements, pushed)
        }
        Command::LPush { key, elements } => {
            lpush(db, key, elements, pushed)
        }
        Command::LPop { key, number } => lpop(db, &key, number),
        Command::LRange { key, start, end } => {
            lrange(db, &key, start, end)
        }
        Command::LLen { key } => llen(db, &key),
        Command::BLPop { key, timeout_until } => {
            blpop(db, key, timeout_until, pushed)
        }
        Command::Type { key } => type_of(db, &key),
        Command::XRead {
            keys,
            ids,
            timeout_until,
        } => xread(db, pushed, &keys, &ids, timeout_until),
        Command::XAdd {
            key,
            entry_id,
            fields,
        } => xadd(db, pushed, key, &entry_id, fields),
        Command::XRange {
            key,
            start_id,
            end_id,
        } => xrange(db, &key, &start_id, &end_id),
        Command::Set {
            key,
            value,
            expires_at,
        } => {
            let value = Value::Text(value);
            set(db, key, StoredValue { value, expires_at })
        }
    }
}

fn type_of(db: &Mutex<Db>, key: &str) -> Result<Reply, CommandError> {
    let db = db.lock().unwrap();
    let name = match db.value(key) {
        Some(Value::List(_)) => "list",
        Some(Value::Text(_)) => "string",
        Some(Value::Stream(_)) => "stream",
        None => "none",
    };
    Ok(Reply::Simple(name))
}
