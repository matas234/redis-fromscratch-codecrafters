use std::collections::{HashMap, VecDeque};
use std::time::Instant;

pub type Db = HashMap<String, StoredValue>;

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
    List(VecDeque<String>),
    Stream(Vec<StreamEntry>),
}

pub struct StreamEntry {
    pub id: StreamId,
    pub fields: Vec<(String, String)>,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamId {
    pub ms: u64,
    pub seq: u64,
}
