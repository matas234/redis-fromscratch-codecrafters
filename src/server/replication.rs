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
struct State {
    // Bytes sent to replicas on a master, bytes processed on a replica.
    offset: u64,
    replicas: Vec<Replica>,
}

impl State {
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
    state: Mutex<State>,
    acked: Condvar,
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
        let mut state = self.state.lock().unwrap();
        stream.write_all(full_resync)?;
        state.replicas.push(Replica {
            address,
            stream,
            acked_offset: 0,
        });
        Ok(())
    }

    pub fn propagate(&self, bytes: &[u8]) {
        self.state.lock().unwrap().send(bytes);
    }

    pub fn record_processed(&self, length: u64) {
        self.state.lock().unwrap().offset += length;
    }

    pub fn record_ack(&self, address: SocketAddr, offset: u64) {
        let mut state = self.state.lock().unwrap();
        for replica in &mut state.replicas {
            if replica.address == address {
                replica.acked_offset = offset;
            }
        }
        self.acked.notify_all();
    }

    pub fn offset(&self) -> u64 {
        self.state.lock().unwrap().offset
    }

    /// Returns how many replicas have everything sent before this call.
    pub fn wait(&self, wanted: u64, timeout: Duration) -> usize {
        let mut state = self.state.lock().unwrap();
        let target = state.offset;
        if target == 0 {
            return state.replicas.len();
        }
        let get_ack =
            Reply::Array(vec!["REPLCONF".into(), "GETACK".into(), "*".into()]);
        state.send(&get_ack.encode());
        let (state, _) = self
            .acked
            .wait_timeout_while(state, timeout, |state| {
                (state.count_acked(target) as u64) < wanted
            })
            .unwrap();
        state.count_acked(target)
    }
}
