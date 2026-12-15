use crate::Store;
use crate::db::{StoredValue, Value};
use crate::error::CommandError;
use crate::resp::Reply;

pub(super) fn get(
    store: &Store,
    key: &str,
) -> Result<Reply, CommandError> {
    let db = store.db.lock().unwrap();
    match db.value(key) {
        Some(value) => to_reply(value),
        None => Ok(Reply::NullBulk),
    }
}

fn to_reply(value: &Value) -> Result<Reply, CommandError> {
    match value {
        Value::Text(text) => Ok(Reply::Bulk(text.clone())),
        Value::List(list) => {
            Ok(Reply::Array(list.iter().cloned().collect()))
        }
        Value::Stream(_) => Err(CommandError::WrongType),
    }
}

pub(super) fn set(
    store: &Store,
    key: String,
    entry: StoredValue,
) -> Result<Reply, CommandError> {
    let mut db = store.db.lock().unwrap();
    db.incr_version(&key);
    db.insert(key, entry);
    Ok(Reply::Simple("OK"))
}

pub(super) fn incr(
    store: &Store,
    key: String,
) -> Result<Reply, CommandError> {
    let mut db = store.db.lock().unwrap();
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
    Ok(Reply::Integer(value + 1))
}
