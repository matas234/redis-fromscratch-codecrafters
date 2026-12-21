use super::rdb_error::RdbError;

pub struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes }
    }
}


impl<'a> Reader<'a> {
    pub fn take(&mut self, count: usize) -> Result<&'a [u8], RdbError> {
        let (taken, rest) = self
            .bytes
            .split_at_checked(count)
            .ok_or(RdbError::Corrupt("unexpected end of file"))?;
        self.bytes = rest;
        Ok(taken)
    }
    
    pub fn take_fixed<const N: usize>(&mut self) -> Result<[u8; N], RdbError> {
        let slice = self.take(N)?;
        <[u8; N]>::try_from(slice)
            .map_err(|_| RdbError::Corrupt("unexpected end of file"))
    }

    pub fn peek_byte(&self) -> Option<u8> {
        self.bytes.first().copied()
    }

    pub fn take_byte(&mut self) -> Result<u8, RdbError> {
        Ok(self.take(1)?[0])
    }


    fn take_integer_string(&mut self, marker: u8) -> Result<String, RdbError> {
        match marker {
            0xC0 => Ok(i8::from_le_bytes(self.take_fixed()?).to_string()),
            0xC1 => Ok(i16::from_le_bytes(self.take_fixed()?).to_string()),
            0xC2 => Ok(i32::from_le_bytes(self.take_fixed()?).to_string()),
            _ => Err(RdbError::Corrupt("unsupported string encoding")),
        }
    }

    fn convert_to_size(&mut self, first_byte: u8) -> Result<usize, RdbError> {
        let low_bits = usize::from(first_byte & 0b00111111);
        match first_byte >> 6 {
            0b00 => Ok(low_bits),
            0b01 => Ok((low_bits << 8) | usize::from(self.take_byte()?)),
            0b10 => {
                let next_bytes: [u8; 4] = self.take_fixed()?;
                Ok(u32::from_be_bytes(next_bytes) as usize)
            },
            _ => Err(RdbError::Corrupt("expected a size")),
        }
    }

    pub fn take_string(&mut self) -> Result<String, RdbError> {
        let first_byte = self.take_byte()?;
        // special case
        if first_byte >> 6 == 0b11 {
            return self.take_integer_string(first_byte);
        }

        let length = self.convert_to_size(first_byte)?;
        let bytes = self.take(length)?.to_vec();
        String::from_utf8(bytes).map_err(|_| RdbError::Corrupt("not UTF-8"))
    }

    pub fn take_size(&mut self) -> Result<usize, RdbError> {
        let first_byte = self.take_byte()?;
        let low_bits = usize::from(first_byte & 0b00111111);
        match first_byte >> 6 {
            0b00 => Ok(low_bits),
            0b01 => Ok((low_bits << 8) | usize::from(self.take_byte()?)),
            0b10 => {
                let next_bytes: [u8; 4] = self.take_fixed()?;
                Ok(u32::from_be_bytes(next_bytes) as usize)
            },
            _ => Err(RdbError::Corrupt("expected a size")),
        }
    }

}
