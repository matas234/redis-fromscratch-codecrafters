use std::io::Write;

use super::Client;
use crate::error::CommandError;
use crate::resp::Reply;

impl Client {
    pub(super) fn info(&mut self) -> Result<(), CommandError> {
        self.send_reply(Reply::Bulk(self.server.replication_info()))
    }

    pub(super) fn replconf(&mut self, ack: bool) -> Result<(), CommandError> {
        if ack {
            let reply =
                Reply::Array(vec!["REPLCONF".into(), "ACK".into(), "0".into()]);
            self.stream.write_all(&reply.encode())?;
        }
        self.send_reply(Reply::Simple("OK".to_string()))
    }

    pub(super) fn psync(&mut self) -> Result<(), CommandError> {
        let full_resync =
            Reply::FullResync(self.server.master_replid()).encode();
        self.server
            .add_connected_replica(&self.stream, &full_resync)?;
        Ok(())
    }
}
