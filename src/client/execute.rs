use super::Client;
use crate::command::Command;
use crate::error::CommandError;

impl Client {
    pub(super) fn run_command(
        &mut self,
        command: Command,
        input: Vec<u8>,
    ) -> Result<(), CommandError> {
        if self.transaction.is_in_multi() && !command.controls_transaction() {
            return self.enqueue(command, input);
        }
        let is_write = command.is_write();
        let result = self.execute_command(command);
        // Io means the data changed but the reply failed, so still propagate.
        let was_applied = matches!(result, Ok(()) | Err(CommandError::Io(_)));
        if is_write && was_applied {
            self.server.propagate(&input);
        }
        result
    }

    #[rustfmt::skip]
    fn execute_command(
        &mut self,
        command: Command,
    ) -> Result<(), CommandError> {
        match command {
            Command::Ping =>                               self.ping(),
            Command::Echo(word) =>                         self.echo(word),
            Command::Type { key } =>                       self.type_of(&key),
            Command::Get(key) =>                           self.get(&key),
            Command::Set {key, value, expires_at} =>       self.set(key, value, expires_at),
            Command::Incr { key } =>                       self.incr(key),
            Command::RPush { key, elements } =>            self.rpush(key, elements),
            Command::LPush { key, elements } =>            self.lpush(key, elements),
            Command::LPop { key, number } =>               self.lpop(&key, number),
            Command::LRange { key, start, end } =>         self.lrange(&key, start, end),
            Command::LLen { key } =>                       self.llen(&key),
            Command::BLPop { key, timeout_until } =>       self.blpop(key, timeout_until),
            Command::XRead { keys, ids, timeout_until } => self.xread(&keys, &ids, timeout_until),
            Command::XAdd { key, entry_id, fields } =>     self.xadd(key, &entry_id, fields),
            Command::XRange { key, start_id, end_id,} =>   self.xrange(&key, &start_id, &end_id),
            Command::Multi =>                              self.multi(),
            Command::Exec =>                               self.exec(),
            Command::Discard =>                            self.discard(),
            Command::Watch { keys } =>                     self.watch(&keys),
            Command::UnWatch =>                            self.unwatch(),
            Command::Info =>                               self.info(),
            Command::PSync { replicationid, offset } =>    self.psync(),
            Command::ReplConfig =>                         self.replconf(),
            Command::ReplConfigGetAck =>                   self.get_ack(),
            Command::ReplConfigAck { offset } =>           self.record_ack(offset),
            Command::Wait { num_replicas, timeout } =>     self.wait(num_replicas, timeout),
            Command::ConfigGet { config_keys } =>          self.config_get(config_keys),
            Command::Keys { pattern } =>                   self.keys(&pattern),
        }
    }
}
