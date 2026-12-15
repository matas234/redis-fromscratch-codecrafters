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
) -> Result<Reply, CommandError> {
    let reply = push(store, key, |list| list.extend(elements));
    store.pushed.notify_all();
    reply
}

pub(super) fn lpush(
    store: &Store,
    key: String,
    elements: Vec<String>,
) -> Result<Reply, CommandError> {
    let reply = push(store, key, |list| {
        for element in elements {
            list.push_front(element);
        }
    });
    store.pushed.notify_all();
    reply
}

fn push(
    store: &Store,
    key: String,
    add: impl FnOnce(&mut Array),
) -> Result<Reply, CommandError> {
    let mut db = store.db.lock().unwrap();

    let list = db.list_or_create(key.clone())?;
    add(list);
    let length = list.len();
    db.incr_version(&key);
    Ok(Reply::Integer(length as i64))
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
) -> Result<Reply, CommandError> {
    let db = store.db.lock().unwrap();
    let Some(list) = db.get::<Array>(key)? else {
        return Ok(Reply::Array(Vec::new()));
    };
    let length = list.len();
    let start = to_position(start, length).clamp(0, length - 1);
    let end = to_position(end, length).clamp(0, length - 1);

    if start > length || start > end {
        return Ok(Reply::Array(Vec::new()));
    }
    Ok(Reply::Array(list.range(start..=end).cloned().collect()))
}

pub(super) fn llen(
    store: &Store,
    key: &str,
) -> Result<Reply, CommandError> {
    let db = store.db.lock().unwrap();

    let length = match db.get::<Array>(key)? {
        Some(list) => list.len(),
        None => 0,
    };
    Ok(Reply::Integer(length as i64))
}

pub(super) fn lpop(
    store: &Store,
    key: &str,
    number: Option<usize>,
) -> Result<Reply, CommandError> {
    let mut db = store.db.lock().unwrap();

    let Some(list) = db.list_mut(key)? else {
        return Ok(Reply::Bulk(String::new()));
    };

    let Some(number) = number else {
        let popped = list.pop_front();
        if popped.is_some() {
            db.incr_version(key);
        }
        return Ok(Reply::Bulk(popped.unwrap_or_default()));
    };
    let count = number.min(list.len());
    let popped: Vec<String> = list.drain(0..count).collect();
    if count > 0 {
        db.incr_version(key);
    }
    Ok(Reply::Array(popped))
}

fn pop_first(
    db: &mut Db,
    key: &str,
) -> Result<Option<String>, CommandError> {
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
) -> Result<Reply, CommandError> {
    let mut guard = store.db.lock().unwrap();
    loop {
        if let Some(item) = pop_first(&mut guard, &key)? {
            return Ok(Reply::Array(vec![key, item]));
        }
        guard = match timeout_until {
            Timeout::NoBlock => return Ok(Reply::NullArray),
            Timeout::Indefinite => store.pushed.wait(guard).unwrap(),
            Timeout::Until(deadline) => {
                let Some(remaining) =
                    deadline.checked_duration_since(Instant::now())
                else {
                    return Ok(Reply::NullArray);
                };
                store.pushed.wait_timeout(guard, remaining).unwrap().0
            }
        };
    }
}
