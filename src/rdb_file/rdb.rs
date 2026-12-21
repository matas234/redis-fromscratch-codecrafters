use std::io;
use std::net::Shutdown::Read;
use std::path::PathBuf;
use std::fs;

use super::reader::Reader;
use super::rdb_error::RdbError;

use crate::db::{StoredValue, Value};

const MAGIC_STRING: &str = "REDIS0011";
const METADATA_MARKER: u8 = 0xFA;

const DB_MARKER: u8 = 0xFE;
const HASH_SIZE_INFO_MARKER: u8 = 0xFB;

const STRING_TYPE: u8 = 0x00;

const EXPIRY_MILLISECONDS_MARKER: u8 = 0xFC; // followed by 8 bytes
const EXPIRY_SECONDS_MARKER: u8 = 0xFD; // followed by 4 bytes


pub fn read(path: PathBuf) -> Result<Vec<(String, StoredValue)>, RdbError> {
    match fs::read(&path) {
        Ok(bytes) => parse_rdb_file(&bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(RdbError::Io(error)),
    }
}


fn parse_db_section(reader: &mut Reader) -> Result<Vec<(String, StoredValue)>, RdbError> {
    reader.take_byte()?; // 0xFE
    reader.take_byte()?; // database index, ignored
    reader.take_byte()?; // 0xFB
    let db_size = reader.take_size()?;
    let expiry_size = reader.take_size()?;
    
    let mut entries = Vec::new();
    
    for _ in 0..db_size {
        reader.take_byte()?; // STRING_TYPE
        let key = reader.take_string()?;
        let value = reader.take_string()?;
        entries.push((key, StoredValue { value: Value::Text(value), expires_at: None}));
    }
   Ok(entries)
}


fn parse_rdb_file(
    bytes: &[u8],
) -> Result<Vec<(String, StoredValue)>, RdbError> {
    let mut reader = Reader::new(bytes);

    if reader.take(MAGIC_STRING.len())? != MAGIC_STRING.as_bytes() {
        return Err(RdbError::Corrupt("incorrect header"));
    }

    while reader.peek_byte() == Some(METADATA_MARKER) {
        reader.take_byte()?;
        reader.take_string()?;
        reader.take_string()?;
    }

    let mut entries = Vec::new();
    while reader.peek_byte() == Some(DB_MARKER) {
        entries.extend(parse_db_section(&mut reader)?);
    }
    Ok(entries)
}
