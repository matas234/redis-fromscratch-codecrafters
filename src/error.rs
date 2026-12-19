use std::{fmt, io};

pub enum CommandError {
    WrongType,
    InvalidStreamId,
    StreamIdZero,
    StreamIdTooSmall,
    StreamUnbalanced,
    // MissingArgument,
    Syntax,
    WrongArgCount,
    NotAnInteger,
    NestedMultiCalls,
    ExecBeforeMulti,
    DiscardBeforeMulti,
    WatchAfterMulti,
    UnknownCommand(String),
    WrongArguments(String),
    Io(io::Error),
}

impl From<io::Error> for CommandError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::WrongType => {
                "WRONGTYPE Operation against a key holding \
                 the wrong kind of value"
            }
            Self::InvalidStreamId => {
                "ERR Invalid stream ID specified as stream command argument"
            }
            Self::StreamIdZero => {
                "ERR The ID specified in XADD must be greater than 0-0"
            }
            Self::StreamIdTooSmall => {
                "ERR The ID specified in XADD is equal or smaller than \
                 the target stream top item"
            }
            Self::StreamUnbalanced => {
                "ERR Unbalanced 'xread' list of streams: for each stream key \
                  an ID or '$' must be specified."
            }
            // Self::MissingArgument => "ERR wrong number of arguments",
            Self::Syntax => "ERR syntax error",
            Self::WrongArgCount => "ERR wrong number of arguments",
            Self::NotAnInteger => "ERR value is not an integer or out of range",
            Self::NestedMultiCalls => "ERR MULTI calls can not be nested",
            Self::DiscardBeforeMulti => "ERR DISCARD without MULTI",
            Self::ExecBeforeMulti => "ERR EXEC without MULTI",
            Self::WatchAfterMulti => "ERR WATCH inside MULTI is not allowed",
            Self::UnknownCommand(unknown_text) => {
                return write!(f, "ERR unknown {unknown_text}");
            }
            Self::WrongArguments(text) => {
                return write!(f, "ERR wrong number of arguments for {text}");
            }
            Self::Io(error) => return write!(f, "ERR {error}"),
        };
        f.write_str(message)
    }
}
