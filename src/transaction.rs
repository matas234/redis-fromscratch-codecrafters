use std::collections::HashMap;
use std::default;

use crate::Store;
use crate::command::Command;
use crate::error::CommandError;
use crate::resp::Reply;

#[derive(Default)]
pub struct Transaction {
    queue: Option<Vec<Command>>,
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
    ) -> Result<Reply, CommandError> {
        // todo: check redis handling of this
        if self.is_in_multi() {
            return Err(CommandError::NestedMultiCalls);
        }
        self.queue = Some(Vec::new());
        Ok(Reply::Simple("OK"))
    }

    pub fn discard_transaction(
        &mut self,
    ) -> Result<Reply, CommandError> {
        if !self.is_in_multi() {
            return Err(CommandError::DiscardBeforeMulti);
        }
        self.reset_client();
        Ok(Reply::Simple("OK"))
    }

    pub fn watch_transaction(
        &mut self,
        store: &Store,
        keys: &Vec<String>,
    ) -> Result<Reply, CommandError> {
        if self.is_in_multi() {
            return Err(CommandError::WatchAfterMulti);
        }
        for key in keys {
            let db_version = self.get_db_version(store, key);
            self.set_version(key, db_version);
        }
        Ok(Reply::Simple("OK"))
    }

    pub fn unwatch_transaction(
        &mut self,
        keys: &Vec<String>,
    ) -> Result<Reply, CommandError> {
        self.watched.clear();
        Ok(Reply::Simple("OK"))

        // for key in keys {
        //     self.watched.remove(key);
        // }
        // Ok(Reply::Simple("OK"))
    }

    // returns owned queue  (.take resets the original to None)
    pub fn reset_client(&mut self) -> Vec<Command> {
        self.watched.clear();
        self.queue.take().unwrap()
    }

    pub fn try_take_commands(
        &mut self,
        store: &Store,
    ) -> Result<Option<Vec<Command>>, CommandError> {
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

    pub fn enqueue(&mut self, command: Command) {
        self.queue.as_mut().unwrap().push(command);
    }
}
