use std::collections::HashMap;

use super::Client;
use crate::Store;
use crate::command::Command;
use crate::error::CommandError;
use crate::resp::Reply;

// Keeps the raw input so EXEC can propagate it.
struct QueuedCommand {
    command: Command,
    input: Vec<u8>,
}

#[derive(Default)]
pub(super) struct Transaction {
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

    pub(super) fn is_in_multi(&self) -> bool {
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

    // returns owned queue  (.take resets the original to None)
    fn reset_client(&mut self) -> Vec<QueuedCommand> {
        self.watched.clear();
        self.queue.take().unwrap()
    }

    fn try_take_commands(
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

    fn enqueue(&mut self, command: Command, input: Vec<u8>) {
        let queued = QueuedCommand { command, input };
        self.queue.as_mut().unwrap().push(queued);
    }
}

impl Client {
    pub(super) fn multi(&mut self) -> Result<(), CommandError> {
        // todo: check redis handling of this
        if self.transaction.is_in_multi() {
            return Err(CommandError::NestedMultiCalls);
        }
        self.transaction.queue = Some(Vec::new());
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    pub(super) fn exec(&mut self) -> Result<(), CommandError> {
        let queued_commands =
            self.transaction.try_take_commands(&self.store)?;
        let Some(queued_commands) = queued_commands else {
            return self.send_reply(Reply::NullArray);
        };
        let header = format!("*{}\r\n", queued_commands.len());
        let mut outcome = self.send_bytes(header.as_bytes());
        // A failed reply must not stop the rest of the transaction.
        for queued in queued_commands {
            let result = self.run_command(queued.command, queued.input);
            outcome = outcome.and(self.report_error(result));
        }
        Ok(outcome?)
    }

    pub(super) fn discard(&mut self) -> Result<(), CommandError> {
        if !self.transaction.is_in_multi() {
            return Err(CommandError::DiscardBeforeMulti);
        }
        self.transaction.reset_client();
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    pub(super) fn watch(
        &mut self,
        keys: &[String],
    ) -> Result<(), CommandError> {
        if self.transaction.is_in_multi() {
            return Err(CommandError::WatchAfterMulti);
        }
        for key in keys {
            let db_version = self.transaction.get_db_version(&self.store, key);
            self.transaction.set_version(key, db_version);
        }
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    pub(super) fn unwatch(&mut self) -> Result<(), CommandError> {
        self.transaction.watched.clear();
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    pub(super) fn enqueue(
        &mut self,
        command: Command,
        input: Vec<u8>,
    ) -> Result<(), CommandError> {
        self.transaction.enqueue(command, input);
        self.send_reply(Reply::Simple("QUEUED".to_string()))
    }
}
