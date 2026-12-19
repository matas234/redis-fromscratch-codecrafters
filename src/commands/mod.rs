mod lists;
mod streams;
mod strings;

use std::net::TcpStream;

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
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    match command {
        Command::Ping => Reply::Simple("PONG".to_string()).write_to(stream),
        Command::Echo(word) => Reply::Bulk(word).write_to(stream),
        Command::Get(key) => get(store, &key, stream),
        Command::RPush { key, elements } => rpush(store, key, elements, stream),
        Command::LPush { key, elements } => lpush(store, key, elements, stream),
        Command::LPop { key, number } => lpop(store, &key, number, stream),
        Command::LRange { key, start, end } => {
            lrange(store, &key, start, end, stream)
        }
        Command::LLen { key } => llen(store, &key, stream),
        Command::BLPop { key, timeout_until } => {
            blpop(store, key, timeout_until, stream)
        }
        Command::Type { key } => type_of(store, &key, stream),
        Command::XRead {
            keys,
            ids,
            timeout_until,
        } => xread(store, &keys, &ids, timeout_until, stream),
        Command::XAdd {
            key,
            entry_id,
            fields,
        } => xadd(store, key, &entry_id, fields, stream),
        Command::XRange {
            key,
            start_id,
            end_id,
        } => xrange(store, &key, &start_id, &end_id, stream),
        Command::Set {
            key,
            value,
            expires_at,
        } => {
            let value = Value::Text(value);
            set(store, key, StoredValue { value, expires_at }, stream)
        }
        Command::Incr { key } => incr(store, key, stream),
        Command::Info => {
            Reply::Bulk(server.replication_info()).write_to(stream)
        }
        Command::ReplConfig { .. } => {
            Reply::Simple("OK".to_string()).write_to(stream)
        }
        Command::PSync { .. } => psync(server, stream),
        _ => todo!(),
    }
}

fn psync(server: &Server, stream: &TcpStream) -> Result<(), CommandError> {
    let full_resync = Reply::FullResync(server.master_replid()).encode();
    server.add_connected_replica(stream, &full_resync)?;
    Ok(())
}

fn type_of(
    store: &Store,
    key: &str,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let db = store.db.lock().unwrap();
    let name = match db.value(key) {
        Some(Value::List(_)) => "list",
        Some(Value::Text(_)) => "string",
        Some(Value::Stream(_)) => "stream",
        None => "none",
    };
    drop(db);
    Reply::Simple(name.to_string()).write_to(stream)
}
