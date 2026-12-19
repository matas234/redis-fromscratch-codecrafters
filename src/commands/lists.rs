use std::net::TcpStream;
use std::time::Instant;

use crate::Store;
use crate::db::{Array, Db};
use crate::error::CommandError;
use crate::resp::Reply;
use crate::timeout::Timeout;

pub(super) fn rpush(
    store: &Store,
    key: String,
    elements: Vec<String>,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    push(store, key, stream, |list| list.extend(elements))
}

pub(super) fn lpush(
    store: &Store,
    key: String,
    elements: Vec<String>,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    push(store, key, stream, |list| {
        for element in elements {
            list.push_front(element);
        }
    })
}

fn push(
    store: &Store,
    key: String,
    stream: &mut TcpStream,
    add: impl FnOnce(&mut Array),
) -> Result<(), CommandError> {
    let mut db = store.db.lock().unwrap();

    let list = db.list_or_create(key.clone())?;
    add(list);
    let length = list.len();
    db.incr_version(&key);
    drop(db);
    store.pushed.notify_all();
    Reply::Integer(length as i64).write_to(stream)
}

fn to_position(index: i64, length: usize) -> usize {
    if index < 0 {
        return (index + length as i64).max(0) as usize;
    }
    index as usize
}

pub(super) fn lrange(
    store: &Store,
    key: &str,
    start: i64,
    end: i64,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let db = store.db.lock().unwrap();
    let Some(list) = db.get::<Array>(key)? else {
        drop(db);
        return Reply::Array(Vec::new()).write_to(stream);
    };
    let length = list.len();
    let start = to_position(start, length).clamp(0, length - 1);
    let end = to_position(end, length).clamp(0, length - 1);

    if start > length || start > end {
        drop(db);
        return Reply::Array(Vec::new()).write_to(stream);
    }
    let items = list.range(start..=end).cloned().collect();
    drop(db);
    Reply::Array(items).write_to(stream)
}

pub(super) fn llen(
    store: &Store,
    key: &str,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let db = store.db.lock().unwrap();

    let length = match db.get::<Array>(key)? {
        Some(list) => list.len(),
        None => 0,
    };
    drop(db);
    Reply::Integer(length as i64).write_to(stream)
}

pub(super) fn lpop(
    store: &Store,
    key: &str,
    number: Option<usize>,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let mut db = store.db.lock().unwrap();

    let Some(list) = db.list_mut(key)? else {
        drop(db);
        return Reply::Bulk(String::new()).write_to(stream);
    };

    let Some(number) = number else {
        let popped = list.pop_front();
        if popped.is_some() {
            db.incr_version(key);
        }
        drop(db);
        return Reply::Bulk(popped.unwrap_or_default()).write_to(stream);
    };
    let count = number.min(list.len());
    let popped: Vec<String> = list.drain(0..count).collect();
    if count > 0 {
        db.incr_version(key);
    }
    drop(db);
    Reply::Array(popped).write_to(stream)
}

fn pop_first(db: &mut Db, key: &str) -> Result<Option<String>, CommandError> {
    let popped = db.list_mut(key)?.and_then(Array::pop_front);
    if popped.is_some() {
        db.incr_version(key);
    }
    Ok(popped)
}

pub(super) fn blpop(
    store: &Store,
    key: String,
    timeout_until: Timeout,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let mut guard = store.db.lock().unwrap();
    loop {
        if let Some(item) = pop_first(&mut guard, &key)? {
            drop(guard);
            return Reply::Array(vec![key, item]).write_to(stream);
        }
        guard = match timeout_until {
            Timeout::NoBlock => {
                drop(guard);
                return Reply::NullArray.write_to(stream);
            }
            Timeout::Indefinite => store.pushed.wait(guard).unwrap(),
            Timeout::Until(deadline) => {
                let Some(remaining) = deadline.checked_duration_since(Instant::now())
                else {
                    drop(guard);
                    return Reply::NullArray.write_to(stream);
                };
                store.pushed.wait_timeout(guard, remaining).unwrap().0
            }
        };
    }
}
