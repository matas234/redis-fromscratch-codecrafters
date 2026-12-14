use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::db::{Db, StoredValue, Value};
use crate::resp::Reply;

pub(super) fn rpush(
    db: &Mutex<Db>,
    key: String,
    elements: Vec<String>,
    pushed: &Condvar,
) -> Reply {
    let reply = push(db, key, |list| list.extend(elements));
    pushed.notify_all();
    reply
}

pub(super) fn lpush(
    db: &Mutex<Db>,
    key: String,
    elements: Vec<String>,
    pushed: &Condvar,
) -> Reply {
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
    add: impl FnOnce(&mut VecDeque<String>),
) -> Reply {
    let mut db = db.lock().unwrap();

    let entry = db.entry(key).or_insert_with(|| StoredValue {
        value: Value::List(VecDeque::new()),
        expires_at: None,
    });

    let Value::List(list) = &mut entry.value else {
        return Reply::Error(
            "WRONGTYPE",
            "Operation against a key holding the wrong kind of value",
        );
    };
    add(list);
    Reply::Integer(list.len() as i64)
}

fn to_position(index: i64, length: usize) -> usize {
    if index < 0 {
        return (index + length as i64).max(0) as usize;
    }
    index as usize
}

pub(super) fn lrange(db: &Mutex<Db>, key: &str, start: i64, end: i64) -> Reply {
    let db = db.lock().unwrap();
    match db.get(key) {
        Some(StoredValue {
            value: Value::List(list),
            ..
        }) => {
            let length = list.len();
            let start = to_position(start, length).clamp(0, length - 1);
            let end = to_position(end, length).clamp(0, length - 1);

            if start > length || start > end {
                return Reply::Array(Vec::new());
            }
            Reply::Array(list.range(start..=end).cloned().collect())
        }
        Some(_) => Reply::Error(
            "WRONGTYPE",
            "Operation against a key holding the wrong kind of value",
        ),
        None => Reply::Array(Vec::new()),
    }
}

pub(super) fn llen(db: &Mutex<Db>, key: &str) -> Reply {
    let db = db.lock().unwrap();
    match db.get(key) {
        Some(StoredValue {
            value: Value::List(list),
            ..
        }) => Reply::Integer(list.len() as i64),
        Some(_) => Reply::Error(
            "WRONGTYPE",
            "Operation against a key holding the wrong kind of value",
        ),
        None => Reply::Integer(0),
    }
}

pub(super) fn lpop(db: &Mutex<Db>, key: &str, number: Option<usize>) -> Reply {
    let mut db = db.lock().unwrap();

    let list = match db.get_mut(key) {
        Some(StoredValue {
            value: Value::List(list),
            ..
        }) => list,
        Some(_) => {
            return Reply::Error(
                "WRONGTYPE",
                "Operation against a key holding the wrong kind of value",
            );
        }
        None => return Reply::Bulk(String::new()),
    };

    let Some(number) = number else {
        return Reply::Bulk(list.pop_front().unwrap_or_default());
    };
    let count = number.min(list.len());
    Reply::Array(list.drain(0..count).collect())
}

fn pop_first(db: &mut Db, key: &str) -> Option<String> {
    let Some(StoredValue {
        value: Value::List(list),
        ..
    }) = db.get_mut(key)
    else {
        return None;
    };
    list.pop_front()
}

pub(super) fn blpop(
    db: &Mutex<Db>,
    key: String,
    timeout_until: Option<Instant>,
    pushed: &Condvar,
) -> Reply {
    let mut guard = db.lock().unwrap();
    loop {
        if let Some(item) = pop_first(&mut guard, &key) {
            return Reply::Array(vec![key, item]);
        }
        if timeout_until.is_some_and(|deadline| Instant::now() >= deadline) {
            return Reply::NullArray;
        }
        guard = pushed
            .wait_timeout(guard, Duration::from_millis(10))
            .unwrap()
            .0;
    }
}
