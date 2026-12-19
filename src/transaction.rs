use std::collections::HashMap;
use std::net::TcpStream;

use crate::Store;
use crate::command::Command;
use crate::error::CommandError;
use crate::resp::Reply;

// Keeps the raw input so EXEC can propagate it.
pub struct QueuedCommand {
    pub command: Command,
    pub input: Vec<u8>,
}

#[derive(Default)]
pub struct Transaction {
    queue: Option<Vec<QueuedCommand>>,
    watched: HashMap<String, u64>,
}
impl Transaction {
    fn get_db_version(&self, store: &Store, key: &str) -> u64 {
        store.db.lock().unwrap().version_of(key)
    }

    fn set_version(&mut self, key: &str, version: u64) {
        self.watched.insert(key.into(), version);
    }

    pub fn is_in_multi(&self) -> bool {
        self.queue.is_some()
    }

    fn versions_differ(&self, store: &Store, key: &str) -> bool {
        let db_version = self.get_db_version(store, key);
        let Some(watched_version) = self.watched.get(key) else {
            return false;
        };
        db_version != *watched_version
    }

    fn is_watched_keys_changed(&self, store: &Store) -> bool {
        self.watched
            .keys()
            .any(|key| self.versions_differ(store, key))
    }

    pub fn start_transaction(
        &mut self,
        stream: &mut TcpStream,
    ) -> Result<(), CommandError> {
        // todo: check redis handling of this
        if self.is_in_multi() {
            return Err(CommandError::NestedMultiCalls);
        }
        self.queue = Some(Vec::new());
        Reply::Simple("OK".to_string()).write_to(stream)
    }

    pub fn discard_transaction(
        &mut self,
        stream: &mut TcpStream,
    ) -> Result<(), CommandError> {
        if !self.is_in_multi() {
            return Err(CommandError::DiscardBeforeMulti);
        }
        self.reset_client();
        Reply::Simple("OK".to_string()).write_to(stream)
    }

    pub fn watch_transaction(
        &mut self,
        store: &Store,
        keys: &Vec<String>,
        stream: &mut TcpStream,
    ) -> Result<(), CommandError> {
        if self.is_in_multi() {
            return Err(CommandError::WatchAfterMulti);
        }
        for key in keys {
            let db_version = self.get_db_version(store, key);
            self.set_version(key, db_version);
        }
        Reply::Simple("OK".to_string()).write_to(stream)
    }

    pub fn unwatch_transaction(
        &mut self,
        stream: &mut TcpStream,
    ) -> Result<(), CommandError> {
        self.watched.clear();
        Reply::Simple("OK".to_string()).write_to(stream)
    }

    // returns owned queue  (.take resets the original to None)
    pub fn reset_client(&mut self) -> Vec<QueuedCommand> {
        self.watched.clear();
        self.queue.take().unwrap()
    }

    pub fn try_take_commands(
        &mut self,
        store: &Store,
    ) -> Result<Option<Vec<QueuedCommand>>, CommandError> {
        if !self.is_in_multi() {
            return Err(CommandError::ExecBeforeMulti);
        }
        let should_abort = self.is_watched_keys_changed(store);
        let queued_commands = self.reset_client();

        if should_abort {
            return Ok(None);
        }
        Ok(Some(queued_commands))
    }

    pub fn enqueue(&mut self, command: Command, input: Vec<u8>) {
        let queued = QueuedCommand { command, input };
        self.queue.as_mut().unwrap().push(queued);
    }
}
