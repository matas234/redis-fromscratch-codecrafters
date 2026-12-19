use std::io::{self, Write};
use std::net::TcpStream;
use std::sync::Mutex;

#[derive(Default)]
pub struct ConnectedReplicas {
    streams: Mutex<Vec<TcpStream>>,
}

impl ConnectedReplicas {
    // Sends under the lock so no propagated write is missed or sent too early.
    pub fn register(
        &self,
        stream: &TcpStream,
        full_resync: &[u8],
    ) -> io::Result<()> {
        let mut replica = stream.try_clone()?;
        let mut streams = self.streams.lock().unwrap();
        replica.write_all(full_resync)?;
        streams.push(replica);
        Ok(())
    }

    pub fn propogate(&self, bytes: &[u8]) {
        let mut streams = self.streams.lock().unwrap();
        streams.retain_mut(|replica| replica.write_all(bytes).is_ok());
    }
}
