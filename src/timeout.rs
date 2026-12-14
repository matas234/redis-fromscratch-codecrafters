use std::time::{Duration, Instant};
pub enum Timeout {
    NoBlock,
    Indefinite,
    Until(Instant),
}

impl Timeout {
    pub fn to_timeout(duration: Duration) -> Self {
        if duration.is_zero() {
            return Self::Indefinite;
        }
        Self::Until(Instant::now() + duration)
    }
}
