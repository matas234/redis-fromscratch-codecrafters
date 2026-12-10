use std::collections::{HashMap, VecDeque};
use std::time::Instant;

pub type Db = HashMap<String, Entry>;

pub enum Value {
    Text(String),
    List(VecDeque<String>),
}

pub struct Entry {
    pub value: Value,
    pub expires_at: Option<Instant>,
}

impl Entry {
    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|deadline| Instant::now() >= deadline)
    }
}
