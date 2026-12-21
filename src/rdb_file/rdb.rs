use std::fs;
use std::io;
use std::net::Shutdown::Read;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use super::rdb_error::RdbError;
use super::reader::Reader;

use crate::clock;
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

fn parse_db_entry(
    reader: &mut Reader,
) -> Result<(String, StoredValue), RdbError> {
    let expires_at = match reader.take_byte()? {
        STRING_TYPE => None,
        EXPIRY_MILLISECONDS_MARKER => {
            let expiry_ms_bytes: [u8; 8] = reader.take_fixed()?;
            let expiry_ms: u64 = u64::from_le_bytes(expiry_ms_bytes);
            reader.take_byte()?; // 0 marker for the  entry
            Some(clock::instant_from_unix_ms(expiry_ms))
        }
        EXPIRY_SECONDS_MARKER => {
            let expiry_sec_bytes: [u8; 4] = reader.take_fixed()?;
            let expiry_sec = u32::from_le_bytes(expiry_sec_bytes) as u64;
            reader.take_byte()?; // 0 marker for the entry
            Some(clock::instant_from_unix_sec(expiry_sec))
        }
        _ => return Err(RdbError::Corrupt("error")),
    };
    let key = reader.take_string()?;
    let value = reader.take_string()?;
    Ok((
        key,
        StoredValue {
            value: Value::Text(value),
            expires_at,
        },
    ))
}

fn parse_db_section(
    reader: &mut Reader,
) -> Result<Vec<(String, StoredValue)>, RdbError> {
    reader.take_byte()?; // 0xFE
    reader.take_byte()?; // database index, ignored
    reader.take_byte()?; // 0xFB

    let db_size = reader.take_size()?;

    reader.take_size()?; // size of expires. ignored

    let mut entries = Vec::with_capacity(db_size);
    for _ in 0..db_size {
        entries.push(parse_db_entry(reader)?);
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
