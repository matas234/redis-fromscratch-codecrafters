use std::time::{SystemTime, UNIX_EPOCH};
use std::{fmt, str::FromStr};

use crate::error::CommandError;

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct StreamId {
    pub ms: u64,
    pub seq: u64,
}

impl StreamId {
    pub const MAX: Self = Self {
        ms: u64::MAX,
        seq: u64::MAX,
    };

    /// Takes `*`, `5-*` or `5-3` and rejects IDs not above `last`.
    pub fn for_xadd(
        requested: &str,
        last: Option<Self>,
    ) -> Result<Self, CommandError> {
        let id = Self::from_request(requested, last)?;
        if id == Self::default() {
            return Err(CommandError::StreamIdZero);
        }
        if last.is_some_and(|last| id <= last) {
            return Err(CommandError::StreamIdTooSmall);
        }
        Ok(id)
    }

    fn from_request(
        requested: &str,
        last: Option<Self>,
    ) -> Result<Self, CommandError> {
        if requested == "*" {
            let ms = now_ms();
            return Ok(Self {
                ms,
                seq: next_seq(ms, last),
            });
        }
        let (ms, seq) = requested
            .split_once('-')
            .ok_or(CommandError::InvalidStreamId)?;
        let ms = parse_id_part(ms)?;
        let seq = match seq {
            "*" => next_seq(ms, last),
            _ => parse_id_part(seq)?,
        };
        Ok(Self { ms, seq })
    }

    /// Like `parse`, but also takes `-` and `+`.
    pub fn parse_range_bound(
        id: &str,
        default_seq: u64,
    ) -> Result<Self, CommandError> {
        match id {
            "-" => Ok(Self::default()),
            "+" => Ok(Self::MAX),
            _ => Self::parse_with_default(id, default_seq),
        }
    }

    fn parse_with_default(
        id: &str,
        default_seq: u64,
    ) -> Result<Self, CommandError> {
        let (ms, seq) = match id.split_once('-') {
            Some((ms, seq)) => (ms, parse_id_part(seq)?),
            None => (id, default_seq),
        };
        let ms = parse_id_part(ms)?;
        Ok(Self { ms, seq })
    }
}

/// Parses `5-3`, or `5` as `5-0`.
impl FromStr for StreamId {
    type Err = CommandError;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Self::parse_with_default(id, 0)
    }
}

fn parse_id_part(text: &str) -> Result<u64, CommandError> {
    text.parse().map_err(|_| CommandError::InvalidStreamId)
}

const fn next_seq(ms: u64, last: Option<StreamId>) -> u64 {
    match last {
        Some(last) if ms == last.ms => last.seq + 1,
        // 0-0 is not a valid ID, so time 0 starts at 1.
        _ if ms == 0 => 1,
        _ => 0,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before 1970")
        .as_millis() as u64
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ms = self.ms;
        let seq = self.seq;
        write!(f, "{ms}-{seq}")
    }
}
