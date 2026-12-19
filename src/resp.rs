use std::io::Write;
use std::net::TcpStream;

use crate::error::CommandError;

pub enum Reply {
    Simple(String),
    Bulk(String),
    Integer(i64),
    Array(Vec<String>),
    Nested(Vec<Self>),
    NullBulk,
    NullArray,
    Error(String),
    FullResync(String),
}

const EMPTY_RDB: &[u8] = &[
    0x52, 0x45, 0x44, 0x49, 0x53, 0x30, 0x30, 0x31, 0x31, 0xFA, 0x09, 0x72, 0x65, 0x64,
    0x69, 0x73, 0x2D, 0x76, 0x65, 0x72, 0x05, 0x37, 0x2E, 0x32, 0x2E, 0x30, 0xFA, 0x0A,
    0x72, 0x65, 0x64, 0x69, 0x73, 0x2D, 0x62, 0x69, 0x74, 0x73, 0xC0, 0x40, 0xFA, 0x05,
    0x63, 0x74, 0x69, 0x6D, 0x65, 0xC2, 0x6D, 0x08, 0xBC, 0x65, 0xFA, 0x08, 0x75, 0x73,
    0x65, 0x64, 0x2D, 0x6D, 0x65, 0x6D, 0xC2, 0xB0, 0xC4, 0x10, 0x00, 0xFA, 0x08, 0x61,
    0x6F, 0x66, 0x2D, 0x62, 0x61, 0x73, 0x65, 0xC0, 0x00, 0xFF, 0xF0, 0x6E, 0x3B, 0xFE,
    0xC0, 0xFF, 0x5A, 0xA2,
];

impl Reply {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Simple(text) => format!("+{text}\r\n").into(),
            Self::Bulk(text) => encode_bulk(text),
            Self::Integer(number) => format!(":{number:+}\r\n").into(),
            Self::Array(items) => encode_array(items),
            Self::Nested(replies) => encode_nested(replies),
            Self::NullBulk => "$-1\r\n".into(),
            Self::NullArray => "*-1\r\n".into(),
            Self::Error(message) => format!("-{message}\r\n").into(),
            Self::FullResync(replid) => encode_fullresync(replid),
            //  Self::Nothing => String::new(),
        }
    }

    pub fn write_to(
        &self,
        stream: &mut TcpStream,
    ) -> Result<(), CommandError> {
        stream.write_all(&self.encode())?;
        Ok(())
    }
}

fn encode_fullresync(replid: &str) -> Vec<u8> {
    let mut bytes = Reply::Simple(format!("FULLRESYNC {} 0", replid)).encode();
    bytes.extend(format!("${}\r\n", EMPTY_RDB.len()).into_bytes());
    bytes.extend_from_slice(EMPTY_RDB);
    bytes
}

fn encode_bulk(text: &str) -> Vec<u8> {
    format!("${}\r\n{text}\r\n", text.len()).into()
}

fn encode_array(items: &[String]) -> Vec<u8> {
    let mut bytes = format!("*{}\r\n", items.len()).into_bytes();
    bytes.extend(items.iter().flat_map(|item| encode_bulk(item)));
    bytes
}

fn encode_nested(replies: &[Reply]) -> Vec<u8> {
    let mut bytes = format!("*{}\r\n", replies.len()).into_bytes();
    bytes.extend(replies.iter().flat_map(Reply::encode));
    bytes
}
