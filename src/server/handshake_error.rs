use std::{fmt, io};


pub enum HandshakeError {
    Io(io::Error),
    Timeout(&'static str),
    UnexpectedReply { step: &'static str, got: String },
}

impl fmt::Display for HandshakeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => {
                write!(f, "handshake io error: {error}")
            }
            Self::Timeout(step) => {
                write!(f, "handshake timed out at {step}")
            }
            Self::UnexpectedReply { step, got } => {
                write!(f, "handshake {step}: unexpected reply {got:?}")
            }
        }
    }
}

impl From<io::Error> for HandshakeError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
