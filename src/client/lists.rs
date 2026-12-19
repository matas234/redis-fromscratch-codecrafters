use std::time::Instant;

use super::Client;
use crate::db::{Array, Db};
use crate::error::CommandError;
use crate::resp::Reply;
use crate::timeout::Timeout;

impl Client {
    pub(super) fn rpush(
        &mut self,
        key: String,
        elements: Vec<String>,
    ) -> Result<(), CommandError> {
        self.push(key, |list| list.extend(elements))
    }

    pub(super) fn lpush(
        &mut self,
        key: String,
        elements: Vec<String>,
    ) -> Result<(), CommandError> {
        self.push(key, |list| {
            for element in elements {
                list.push_front(element);
            }
        })
    }

    fn push(
        &mut self,
        key: String,
        add: impl FnOnce(&mut Array),
    ) -> Result<(), CommandError> {
        let mut db = self.store.db.lock().unwrap();

        let list = db.list_or_create(key.clone())?;
        add(list);
        let length = list.len();
        db.incr_version(&key);
        drop(db);
        self.store.pushed.notify_all();
        self.send_reply(Reply::Integer(length as i64))
    }

    pub(super) fn lrange(
        &mut self,
        key: &str,
        start: i64,
        end: i64,
    ) -> Result<(), CommandError> {
        let db = self.store.db.lock().unwrap();
        let Some(list) = db.get::<Array>(key)? else {
            drop(db);
            return self.send_reply(Reply::Array(Vec::new()));
        };
        let length = list.len();
        let start = to_position(start, length).clamp(0, length - 1);
        let end = to_position(end, length).clamp(0, length - 1);

        if start > length || start > end {
            drop(db);
            return self.send_reply(Reply::Array(Vec::new()));
        }
        let items = list.range(start..=end).cloned().collect();
        drop(db);
        self.send_reply(Reply::Array(items))
    }

    pub(super) fn llen(&mut self, key: &str) -> Result<(), CommandError> {
        let db = self.store.db.lock().unwrap();

        let length = match db.get::<Array>(key)? {
            Some(list) => list.len(),
            None => 0,
        };
        drop(db);
        self.send_reply(Reply::Integer(length as i64))
    }

    pub(super) fn lpop(
        &mut self,
        key: &str,
        number: Option<usize>,
    ) -> Result<(), CommandError> {
        let mut db = self.store.db.lock().unwrap();

        let Some(list) = db.list_mut(key)? else {
            drop(db);
            return self.send_reply(Reply::Bulk(String::new()));
        };

        let Some(number) = number else {
            let popped = list.pop_front();
            if popped.is_some() {
                db.incr_version(key);
            }
            drop(db);
            return self.send_reply(Reply::Bulk(popped.unwrap_or_default()));
        };
        let count = number.min(list.len());
        let popped: Vec<String> = list.drain(0..count).collect();
        if count > 0 {
            db.incr_version(key);
        }
        drop(db);
        self.send_reply(Reply::Array(popped))
    }

    pub(super) fn blpop(
        &mut self,
        key: String,
        timeout_until: Timeout,
    ) -> Result<(), CommandError> {
        let mut guard = self.store.db.lock().unwrap();
        loop {
            if let Some(item) = pop_first(&mut guard, &key)? {
                drop(guard);
                return self.send_reply(Reply::Array(vec![key, item]));
            }
            guard = match timeout_until {
                Timeout::NoBlock => {
                    drop(guard);
                    return self.send_reply(Reply::NullArray);
                }
                Timeout::Indefinite => self.store.pushed.wait(guard).unwrap(),
                Timeout::Until(deadline) => {
                    let Some(remaining) =
                        deadline.checked_duration_since(Instant::now())
                    else {
                        drop(guard);
                        return self.send_reply(Reply::NullArray);
                    };
                    self.store.pushed.wait_timeout(guard, remaining).unwrap().0
                }
            };
        }
    }
}

fn to_position(index: i64, length: usize) -> usize {
    if index < 0 {
        return (index + length as i64).max(0) as usize;
    }
    index as usize
}

fn pop_first(db: &mut Db, key: &str) -> Result<Option<String>, CommandError> {
    let popped = db.list_mut(key)?.and_then(Array::pop_front);
    if popped.is_some() {
        db.incr_version(key);
    }
    Ok(popped)
}
