use std::sync::{Condvar, Mutex};
use std::time::Instant;

use crate::db::{Array, Db};
use crate::error::CommandError;
use crate::resp::Reply;
use crate::timeout::Timeout;

pub(super) fn rpush(
    db: &Mutex<Db>,
    key: String,
    elements: Vec<String>,
    pushed: &Condvar,
) -> Result<Reply, CommandError> {
    let reply = push(db, key, |list| list.extend(elements));
    pushed.notify_all();
    reply
}

pub(super) fn lpush(
    db: &Mutex<Db>,
    key: String,
    elements: Vec<String>,
    pushed: &Condvar,
) -> Result<Reply, CommandError> {
    let reply = push(db, key, |list| {
        for element in elements {
            list.push_front(element);
        }
    });
    pushed.notify_all();
    reply
}

fn push(
    db: &Mutex<Db>,
    key: String,
    add: impl FnOnce(&mut Array),
) -> Result<Reply, CommandError> {
    let mut db = db.lock().unwrap();

    let list = db.list_or_create(key)?;
    add(list);
    Ok(Reply::Integer(list.len() as i64))
}

fn to_position(index: i64, length: usize) -> usize {
    if index < 0 {
        return (index + length as i64).max(0) as usize;
    }
    index as usize
}

pub(super) fn lrange(
    db: &Mutex<Db>,
    key: &str,
    start: i64,
    end: i64,
) -> Result<Reply, CommandError> {
    let db = db.lock().unwrap();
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
    db: &Mutex<Db>,
    key: &str,
) -> Result<Reply, CommandError> {
    let db = db.lock().unwrap();

    let length = match db.get::<Array>(key)? {
        Some(list) => list.len(),
        None => 0,
    };
    Ok(Reply::Integer(length as i64))
}

pub(super) fn lpop(
    db: &Mutex<Db>,
    key: &str,
    number: Option<usize>,
) -> Result<Reply, CommandError> {
    let mut db = db.lock().unwrap();

    let Some(list) = db.list_mut(key)? else {
        return Ok(Reply::Bulk(String::new()));
    };

    let Some(number) = number else {
        return Ok(Reply::Bulk(list.pop_front().unwrap_or_default()));
    };
    let count = number.min(list.len());
    Ok(Reply::Array(list.drain(0..count).collect()))
}

fn pop_first(
    db: &mut Db,
    key: &str,
) -> Result<Option<String>, CommandError> {
    Ok(db.list_mut(key)?.and_then(Array::pop_front))
}

pub(super) fn blpop(
    db: &Mutex<Db>,
    key: String,
    timeout_until: Timeout,
    pushed: &Condvar,
) -> Result<Reply, CommandError> {
    let mut guard = db.lock().unwrap();
    loop {
        if let Some(item) = pop_first(&mut guard, &key)? {
            return Ok(Reply::Array(vec![key, item]));
        }
        guard = match timeout_until {
            Timeout::NoBlock => return Ok(Reply::NullArray),
            Timeout::Indefinite => pushed.wait(guard).unwrap(),
            Timeout::Until(deadline) => {
                let Some(remaining) =
                    deadline.checked_duration_since(Instant::now())
                else {
                    return Ok(Reply::NullArray);
                };
                pushed.wait_timeout(guard, remaining).unwrap().0
            }
        };
    }
}
