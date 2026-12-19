use std::time::Instant;

use super::Client;
use crate::db::{StoredValue, Value};
use crate::error::CommandError;
use crate::resp::Reply;

impl Client {
    pub(super) fn get(&mut self, key: &str) -> Result<(), CommandError> {
        let db = self.store.db.lock().unwrap();
        let reply = match db.value(key) {
            Some(value) => to_reply(value)?,
            None => Reply::NullBulk,
        };
        drop(db);
        self.send_reply(reply)
    }

    pub(super) fn set(
        &mut self,
        key: String,
        value: String,
        expires_at: Option<Instant>,
    ) -> Result<(), CommandError> {
        let mut db = self.store.db.lock().unwrap();
        db.incr_version(&key);
        let value = Value::Text(value);
        db.insert(key, StoredValue { value, expires_at });
        drop(db);
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    pub(super) fn incr(&mut self, key: String) -> Result<(), CommandError> {
        let mut db = self.store.db.lock().unwrap();
        let value: i64 = match db.get::<String>(&key)? {
            Some(text) => {
                text.parse().map_err(|_| CommandError::NotAnInteger)?
            }
            None => 0,
        };
        let incr_to_store = StoredValue {
            value: Value::Text((value + 1).to_string()),
            expires_at: db.expires_at(&key),
        };
        db.incr_version(&key);
        db.insert(key, incr_to_store);
        drop(db);
        self.send_reply(Reply::Integer(value + 1))
    }
}

fn to_reply(value: &Value) -> Result<Reply, CommandError> {
    match value {
        Value::Text(text) => Ok(Reply::Bulk(text.clone())),
        Value::List(list) => Ok(Reply::Array(list.iter().cloned().collect())),
        Value::Stream(_) => Err(CommandError::WrongType),
    }
}
