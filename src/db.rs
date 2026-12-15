use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use crate::error::CommandError;
use crate::stream_id::StreamId;

pub type Array = VecDeque<String>;
pub type Stream = Vec<StreamEntry>;

pub trait FromValue {
    fn from_value(value: &Value) -> Option<&Self>;
}

impl FromValue for Array {
    fn from_value(value: &Value) -> Option<&Self> {
        match value {
            Value::List(list) => Some(list),
            _ => None,
        }
    }
}

impl FromValue for Stream {
    fn from_value(value: &Value) -> Option<&Self> {
        match value {
            Value::Stream(entries) => Some(entries),
            _ => None,
        }
    }
}

impl FromValue for String {
    fn from_value(value: &Value) -> Option<&Self> {
        match value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct Db {
    entries: HashMap<String, StoredValue>,
    versions: HashMap<String, u64>,
}

impl Db {
    pub fn value(&self, key: &str) -> Option<&Value> {
        let stored = self.entries.get(key)?;
        if stored.is_expired() {
            return None;
        }
        Some(&stored.value)
    }

    pub fn expires_at(&self, key: &str) -> Option<Instant> {
        self.entries.get(key)?.expires_at
    }

    pub fn version_of(&self, key: &str) -> u64 {
        self.versions.get(key).copied().unwrap_or(0)
    }

    pub fn incr_version(&mut self, key: &str) {
        *self.versions.entry(key.to_string()).or_insert(0) += 1;
    }

    /// A missing key is `None`; a key holding another type is an error.
    pub fn get<T: FromValue>(
        &self,
        key: &str,
    ) -> Result<Option<&T>, CommandError> {
        let Some(value) = self.value(key) else {
            return Ok(None);
        };
        match T::from_value(value) {
            Some(typed) => Ok(Some(typed)),
            None => Err(CommandError::WrongType),
        }
    }

    /// A missing key reads as an empty stream.
    pub fn stream(
        &self,
        key: &str,
    ) -> Result<&[StreamEntry], CommandError> {
        Ok(self.get::<Stream>(key)?.map_or(&[], Vec::as_slice))
    }

    pub fn stream_entries_after(
        &self,
        key: &str,
        after: StreamId,
    ) -> Result<&[StreamEntry], CommandError> {
        let entries = self.stream(key)?;
        let start =
            entries.partition_point(|entry| entry.id <= after);
        Ok(&entries[start..])
    }

    pub fn insert(&mut self, key: String, stored: StoredValue) {
        self.entries.insert(key, stored);
    }

    pub fn append_entry(
        &mut self,
        key: String,
        entry_id: &str,
        fields: Vec<(String, String)>,
    ) -> Result<StreamId, CommandError> {
        let last_entry = self.stream(&key)?.last();
        let last_id = last_entry.map(|entry| entry.id);

        let id = StreamId::for_xadd(entry_id, last_id)?;
        let stored =
            self.entries.entry(key).or_insert_with(|| StoredValue {
                value: Value::Stream(Stream::new()),
                expires_at: None,
            });
        let Value::Stream(entries) = &mut stored.value else {
            return Err(CommandError::WrongType);
        };
        entries.push(StreamEntry { id, fields });
        Ok(id)
    }

    pub fn list_mut(
        &mut self,
        key: &str,
    ) -> Result<Option<&mut Array>, CommandError> {
        match self
            .entries
            .get_mut(key)
            .map(|stored| &mut stored.value)
        {
            Some(Value::List(list)) => Ok(Some(list)),
            Some(_) => Err(CommandError::WrongType),
            None => Ok(None),
        }
    }

    pub fn list_or_create(
        &mut self,
        key: String,
    ) -> Result<&mut Array, CommandError> {
        let stored =
            self.entries.entry(key).or_insert_with(|| StoredValue {
                value: Value::List(Array::new()),
                expires_at: None,
            });
        match &mut stored.value {
            Value::List(list) => Ok(list),
            _ => Err(CommandError::WrongType),
        }
    }
}

// HashMap: key → StoredValue
//                  ├── expires_at
//                  └── value: Value
//                               ├── Text(one string)
//                               ├── List(many strings)
//                               └── Stream(many StreamEntry)
//                                             ├── id
//                                             └── fields
pub struct StoredValue {
    pub value: Value,
    pub expires_at: Option<Instant>,
}

impl StoredValue {
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|deadline| Instant::now() >= deadline)
    }
}
pub enum Value {
    Text(String),
    List(Array),
    Stream(Stream),
}

pub struct StreamEntry {
    pub id: StreamId,
    pub fields: Vec<(String, String)>,
}
