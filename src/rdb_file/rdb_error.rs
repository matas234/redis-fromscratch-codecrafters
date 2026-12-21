use std::fmt;
use std::io;

#[derive(Debug)]
pub enum RdbError {
    Io(io::Error),
    Corrupt(&'static str),
}

impl From<io::Error> for RdbError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for RdbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "cannot read RDB file: {error}"),
            Self::Corrupt(reason) => write!(f, "corrupt RDB file: {reason}"),
        }
    }
}
