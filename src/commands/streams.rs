use std::net::TcpStream;
use std::time::Instant;

use crate::Store;
use crate::db::{Db, StreamEntry};
use crate::error::CommandError;
use crate::resp::Reply;
use crate::stream_id::StreamId;
use crate::timeout::Timeout;

pub(super) fn xadd(
    store: &Store,
    key: String,
    entry_id: &str,
    fields: Vec<(String, String)>,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let mut db = store.db.lock().unwrap();
    let id = db.append_entry(key.clone(), entry_id, fields)?;
    db.incr_version(&key);
    drop(db);
    store.pushed.notify_all();
    Reply::Bulk(id.to_string()).write_to(stream)
}

pub(super) fn xrange(
    store: &Store,
    key: &str,
    start_id: &str,
    end_id: &str,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let db = store.db.lock().unwrap();

    let entries = db.stream(key)?;

    let start = StreamId::parse_range_bound(start_id, 0)?;
    let end = StreamId::parse_range_bound(end_id, u64::MAX)?;

    let replies = entries
        .iter()
        .filter(|entry| (start..=end).contains(&entry.id))
        .map(entry_to_reply)
        .collect();

    drop(db);
    Reply::Nested(replies).write_to(stream)
}

fn entry_to_reply(entry: &StreamEntry) -> Reply {
    let fields = entry
        .fields
        .iter()
        .flat_map(|(name, value)| [name.clone(), value.clone()])
        .collect();
    Reply::Nested(vec![
        Reply::Bulk(entry.id.to_string()),
        Reply::Array(fields),
    ])
}

pub(super) fn xread(
    store: &Store,
    keys: &Vec<String>,
    ids: &Vec<String>,
    timeout_until: Timeout,
    stream: &mut TcpStream,
) -> Result<(), CommandError> {
    let mut db = store.db.lock().unwrap();
    // resolved before the loop so `$` stays put while we block
    let parsed_ids = keys
        .iter()
        .zip(ids)
        .map(|(key, id)| parse_xread_id(&db, key, id))
        .collect::<Result<Vec<_>, _>>()?;

    loop {
        let streams = read_streams(&db, keys, &parsed_ids)?;

        // if any read is succesful then return and dont wait
        if !streams.is_empty() {
            drop(db);
            return Reply::Nested(streams).write_to(stream);
        }
        db = match timeout_until {
            Timeout::NoBlock => {
                drop(db);
                return Reply::NullArray.write_to(stream);
            }
            Timeout::Indefinite => store.pushed.wait(db).unwrap(),
            Timeout::Until(deadline) => {
                let Some(remaining) = deadline.checked_duration_since(Instant::now())
                else {
                    drop(db);
                    return Reply::NullArray.write_to(stream);
                };
                store.pushed.wait_timeout(db, remaining).unwrap().0
            }
        }
    }
}

/// `$` is the stream's last ID, or `0-0` if the key is missing.
fn parse_xread_id(db: &Db, key: &str, id: &str) -> Result<StreamId, CommandError> {
    if id != "$" {
        return id.parse();
    }
    let entries = db.stream(key)?;
    match entries.last() {
        Some(entry) => Ok(entry.id),
        None => Ok(StreamId::default()),
    }
}

fn read_streams(
    db: &Db,
    keys: &[String],
    ids: &[StreamId],
) -> Result<Vec<Reply>, CommandError> {
    let mut streams = Vec::new();

    for (key, id) in keys.iter().zip(ids) {
        let replies: Vec<Reply> = db
            .stream_entries_after(key, *id)?
            .iter()
            .map(entry_to_reply)
            .collect();

        if !replies.is_empty() {
            streams.push(Reply::Nested(vec![
                Reply::Bulk(key.to_string()),
                Reply::Nested(replies),
            ]));
        }
    }
    Ok(streams)
}
