use std::io::Write;
use std::time::Duration;

use super::Client;
use crate::error::CommandError;
use crate::resp::Reply;

impl Client {
    pub(super) fn info(&mut self) -> Result<(), CommandError> {
        self.send_reply(Reply::Bulk(self.server.replication_info()))
    }

    pub(super) fn replconf(&mut self) -> Result<(), CommandError> {
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    // The one command a replica answers, so it skips send_reply's silencing.
    pub(super) fn get_ack(&mut self) -> Result<(), CommandError> {
        let reply = Reply::Array(vec![
            "REPLCONF".into(),
            "ACK".into(),
            self.server.replication.offset().to_string(),
        ]);
        self.stream.write_all(&reply.encode())?;
        Ok(())
    }

    // A replica expects no reply to its ACK.
    pub(super) fn record_ack(
        &mut self,
        offset: u64,
    ) -> Result<(), CommandError> {
        let address = self.stream.peer_addr()?;
        self.server.replication.record_ack(address, offset);
        Ok(())
    }

    pub(super) fn psync(&mut self) -> Result<(), CommandError> {
        let full_resync =
            Reply::FullResync(self.server.master_replid()).encode();
        self.server
            .replication
            .register(&self.stream, &full_resync)?;
        Ok(())
    }

    pub(super) fn wait(
        &mut self,
        num_replicas: u64,
        timeout: Duration,
    ) -> Result<(), CommandError> {
        let count = self.server.replication.wait(num_replicas, timeout);
        self.send_reply(Reply::Integer(count as i64))
    }
}
