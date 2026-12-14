use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::{Db, StoredValue, StreamEntry, StreamId, Value};
use crate::resp::Reply::{self, Error};

const INVALID: &str = "Invalid stream ID specified as stream command argument";
const ZERO: &str = "The ID specified in XADD must be greater than 0-0";
const TOO_SMALL: &str = "The ID specified in XADD is equal or smaller than the \
                        target stream top item";

fn parse_seq(
    seq: &str,
    ms: u64,
    last: Option<StreamId>,
) -> Result<u64, &'static str> {
    if seq != "*" {
        return seq.parse().map_err(|_| INVALID);
    }
    match last {
        // If there are already entries with the same time part,
        // the new sequence number is the last sequence number plus 1.
        Some(last) if ms == last.ms => Ok(last.seq + 1),
        // The only exception is when the time part is 0.
        // In that case, the default sequence number starts at 1
        _ if ms == 0 => Ok(1),
        // If the stream is empty for a given time part, the sequence number starts at 0
        _ => Ok(0),
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before 1970")
        .as_millis() as u64
}

fn next_id(
    requested: &str,
    last: Option<StreamId>,
) -> Result<StreamId, &'static str> {
    let (ms, seq) = if requested == "*" {
        (now_ms(), "*")
    } else {
        let (ms, seq) = requested.split_once('-').ok_or(INVALID)?;
        (ms.parse().map_err(|_| INVALID)?, seq)
    };

    let seq = parse_seq(seq, ms, last)?;
    let id = StreamId { ms, seq };
    if id == StreamId::default() {
        return Err(ZERO);
    }
    if last.is_some_and(|last| id <= last) {
        return Err(TOO_SMALL);
    }
    Ok(id)
}

pub(super) fn xadd(
    db: &Mutex<Db>,
    key: String,
    entry_id: &str,
    fields: Vec<(String, String)>,
) -> Reply {
    let mut db = db.lock().unwrap();

    let stored = db.entry(key).or_insert_with(|| StoredValue {
        value: Value::Stream(Vec::new()),
        expires_at: None,
    });

    let Value::Stream(entries) = &mut stored.value else {
        return Reply::Error(
            "WRONGTYPE",
            "Operation against a key holding the wrong kind of value",
        );
    };
    let last = entries.last().map(|entry| entry.id);
    let id = match next_id(&entry_id, last) {
        Ok(id) => id,
        Err(message) => return Reply::Error("ERR", message),
    };

    entries.push(StreamEntry { id, fields });

    Reply::Bulk(format!("{}-{}", id.ms, id.seq))
}

fn parse_id(id: &str, default_seq: u64) -> Result<StreamId, &'static str> {
    if id == "-" {
        return Ok(StreamId::default());
    }
    if id == "+" {
        return Ok(StreamId { ms: u64::MAX, seq: u64::MAX })
    }
    let (ms, seq): (&str, u64) = match id.split_once('-') {
        Some((ms, seq)) => (ms, seq.parse().map_err(|_| INVALID)?),
        None => (id, default_seq),
    };
    let ms: u64 = ms.parse().map_err(|_| INVALID)?;
    Ok(StreamId { ms, seq })
}

pub(super) fn xrange(
    db: &Mutex<Db>,
    key: &str,
    start_id: &str,
    end_id: &str,
) -> Reply {
    let db = db.lock().unwrap();

    let Some(StoredValue {
        value: Value::Stream(entries),
        ..
    }) = db.get(key)
    else {
        return Reply::Error("WRONGTYPE", "");
    };

    let start = match parse_id(start_id, 0) {
        Ok(start) => start,
        Err(e) => return Reply::Error("ERR", e),
    };

    let end = match parse_id(end_id, u64::MAX) {
        Ok(end) => end,
        Err(e) => return Reply::Error("ERR", e),
    };

    let replies = entries
        .iter()
        .filter(|entry| (start..=end).contains(&entry.id))
        .map(entry_reply)
        .collect();

    Reply::Nested(replies)
}

fn entry_reply(entry: &StreamEntry) -> Reply {
    let id = format!("{}-{}", entry.id.ms, entry.id.seq);
    let fields = entry
        .fields
        .iter()
        .flat_map(|(name, value)| [name.clone(), value.clone()])
        .collect();
    Reply::Nested(vec![Reply::Bulk(id), Reply::Array(fields)])
}

pub(super) fn xread(
    db: &Mutex<Db>,
    key: &str,
    id: &str,
) -> Reply {


    Reply::Nothing
}
