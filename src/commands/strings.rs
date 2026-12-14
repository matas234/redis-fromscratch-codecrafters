use std::sync::Mutex;

use crate::db::{Db, StoredValue, Value};
use crate::error::CommandError;
use crate::resp::Reply;

pub(super) fn get(
    db: &Mutex<Db>,
    key: &str,
) -> Result<Reply, CommandError> {
    let db = db.lock().unwrap();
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
    db: &Mutex<Db>,
    key: String,
    entry: StoredValue,
) -> Result<Reply, CommandError> {
    db.lock().unwrap().insert(key, entry);
    Ok(Reply::Simple("OK"))
}
