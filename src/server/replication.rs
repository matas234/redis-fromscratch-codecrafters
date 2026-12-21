use std::io::{self, Write};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::resp::Reply;

struct Replica {
    address: SocketAddr,
    stream: TcpStream,
    acked_offset: u64,
}

#[derive(Default)]
struct ReplicaProgress {
    // Bytes sent to replicas on a master, bytes processed on a replica.
    offset: u64,
    replicas: Vec<Replica>,
}

impl ReplicaProgress {
    fn send(&mut self, bytes: &[u8]) {
        self.offset += bytes.len() as u64;
        self.replicas
            .retain_mut(|replica| replica.stream.write_all(bytes).is_ok());
    }

    fn count_acked(&self, target: u64) -> usize {
        self.replicas
            .iter()
            .filter(|replica| replica.acked_offset >= target)
            .count()
    }
}

#[derive(Default)]
pub struct Replication {
    progress: Mutex<ReplicaProgress>,
    ack_received: Condvar,
}

impl Replication {
    // Sends under the lock so no propagated write is missed or sent too early.
    pub fn register(
        &self,
        stream: &TcpStream,
        full_resync: &[u8],
    ) -> io::Result<()> {
        let address = stream.peer_addr()?;
        let mut stream = stream.try_clone()?;
        let mut progress = self.progress.lock().unwrap();
        stream.write_all(full_resync)?;
        progress.replicas.push(Replica {
            address,
            stream,
            acked_offset: 0,
        });
        Ok(())
    }

    pub fn propagate(&self, bytes: &[u8]) {
        self.progress.lock().unwrap().send(bytes);
    }

    pub fn record_processed(&self, length: u64) {
        self.progress.lock().unwrap().offset += length;
    }

    pub fn record_ack(&self, address: SocketAddr, offset: u64) {
        let mut progress = self.progress.lock().unwrap();
        for replica in &mut progress.replicas {
            if replica.address == address {
                replica.acked_offset = offset;
            }
        }
        self.ack_received.notify_all();
    }

    pub fn offset(&self) -> u64 {
        self.progress.lock().unwrap().offset
    }

    /// Returns how many replicas have everything sent before this call.
    pub fn wait(&self, wanted: u64, timeout: Duration) -> usize {
        let mut progress = self.progress.lock().unwrap();
        let target = progress.offset;
        if target == 0 {
            return progress.replicas.len();
        }
        let get_ack_bytes =
            Reply::Array(vec!["REPLCONF".into(), "GETACK".into(), "*".into()])
                .encode();
        progress.send(&get_ack_bytes);
        let (progress, _) = self
            .ack_received
            .wait_timeout_while(progress, timeout, |progress| {
                (progress.count_acked(target) as u64) < wanted
            })
            .unwrap();
        progress.count_acked(target)
    }
}
