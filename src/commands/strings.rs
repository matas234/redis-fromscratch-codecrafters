use std::sync::Mutex;

use crate::db::{Db, StoredValue, Value};
use crate::resp::Reply;

pub(super) fn get(db: &Mutex<Db>, key: &str) -> Reply {
    let db = db.lock().unwrap();
    match db.get(key) {
        Some(entry) if !entry.is_expired() => send_value(&entry.value),
        _ => Reply::NullBulk,
    }
}

fn send_value(value: &Value) -> Reply {
    match value {
        Value::Text(text) => Reply::Bulk(text.clone()),
        Value::List(list) => Reply::Array(list.iter().cloned().collect()),
        Value::Stream(_) => Reply::Nothing,
    }
}

pub(super) fn set(db: &Mutex<Db>, key: String, entry: StoredValue) -> Reply {
    db.lock().unwrap().insert(key, entry);
    Reply::Simple("OK")
}
