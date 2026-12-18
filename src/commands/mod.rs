mod lists;
mod streams;
mod strings;

use crate::Store;
use crate::command::Command;
use crate::commands::strings::incr;
use crate::db::{StoredValue, Value};
use crate::error::CommandError;
use crate::resp::Reply;
use crate::server::Server;

use lists::{blpop, llen, lpop, lpush, lrange, rpush};
use streams::{xadd, xrange, xread};
use strings::{get, set};

pub fn execute_command(
    command: Command,
    store: &Store,
    server: &Server,
) -> Result<Reply, CommandError> {
    match command {
        Command::Ping => Ok(Reply::Simple("PONG".to_string())),
        Command::Echo(word) => Ok(Reply::Bulk(word)),
        Command::Get(key) => get(store, &key),
        Command::RPush { key, elements } => rpush(store, key, elements),
        Command::LPush { key, elements } => lpush(store, key, elements),
        Command::LPop { key, number } => lpop(store, &key, number),
        Command::LRange { key, start, end } => lrange(store, &key, start, end),
        Command::LLen { key } => llen(store, &key),
        Command::BLPop { key, timeout_until } => blpop(store, key, timeout_until),
        Command::Type { key } => type_of(store, &key),
        Command::XRead {
            keys,
            ids,
            timeout_until,
        } => xread(store, &keys, &ids, timeout_until),
        Command::XAdd {
            key,
            entry_id,
            fields,
        } => xadd(store, key, &entry_id, fields),
        Command::XRange {
            key,
            start_id,
            end_id,
        } => xrange(store, &key, &start_id, &end_id),
        Command::Set {
            key,
            value,
            expires_at,
        } => {
            let value = Value::Text(value);
            set(store, key, StoredValue { value, expires_at })
        }
        Command::Incr { key } => incr(store, key),
        Command::Info => Ok(Reply::Bulk(server.replication_info())),
        Command::ReplConfig { listening_port } => Ok(Reply::Simple("OK".to_string())),
        Command::PSync {
            replicationid,
            offset,
        } => Ok(Reply::FullResync(server.master_replid())),
        _ => todo!(),
    }
}

fn type_of(store: &Store, key: &str) -> Result<Reply, CommandError> {
    let db = store.db.lock().unwrap();
    let name = match db.value(key) {
        Some(Value::List(_)) => "list",
        Some(Value::Text(_)) => "string",
        Some(Value::Stream(_)) => "stream",
        None => "none",
    };
    Ok(Reply::Simple(name.to_string()))
}
