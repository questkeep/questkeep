//! Minimal protobuf reading for the stores' launcher files (Battle.net's `product.db`, Ubisoft's
//! `configurations`): varint and length-delimited fields, other wire types skipped.

/// Reads the wire format field by field.
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Whether all data has been read.
    pub fn done(&self) -> bool {
        self.pos >= self.data.len()
    }

    pub fn varint(&mut self) -> Result<u64, String> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let byte = *self.data.get(self.pos).ok_or("truncated protobuf data")?;
            self.pos += 1;
            value |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err("invalid protobuf varint".into())
    }

    /// The next field's number and wire type.
    pub fn tag(&mut self) -> Result<(u64, u8), String> {
        let tag = self.varint()?;
        Ok((tag >> 3, (tag & 7) as u8))
    }

    /// A length-delimited field's bytes.
    pub fn bytes(&mut self) -> Result<&'a [u8], String> {
        let len = usize::try_from(self.varint()?).map_err(|_| "invalid protobuf length")?;
        let end = self
            .pos
            .checked_add(len)
            .filter(|&end| end <= self.data.len())
            .ok_or("truncated protobuf data")?;
        let slice = &self.data[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    /// Skips a field's value of the given wire type.
    pub fn skip(&mut self, wire: u8) -> Result<(), String> {
        match wire {
            0 => self.varint().map(drop),
            1 => self.advance(8),
            2 => self.bytes().map(drop),
            5 => self.advance(4),
            _ => Err(format!("unsupported protobuf wire type {wire}")),
        }
    }

    fn advance(&mut self, n: usize) -> Result<(), String> {
        self.pos = self
            .pos
            .checked_add(n)
            .filter(|&end| end <= self.data.len())
            .ok_or("truncated protobuf data")?;
        Ok(())
    }
}

/// A field's value: varint or length-delimited (fixed-width fields are skipped).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field<'a> {
    Varint(u64),
    Bytes(&'a [u8]),
}

/// The varint and length-delimited fields of one message as (number, value); `None` when the
/// data is not a valid message.
pub fn fields(data: &[u8]) -> Option<Vec<(u64, Field<'_>)>> {
    let mut reader = Reader::new(data);
    let mut out = Vec::new();
    while !reader.done() {
        let (number, wire) = reader.tag().ok()?;
        match wire {
            0 => out.push((number, Field::Varint(reader.varint().ok()?))),
            2 => out.push((number, Field::Bytes(reader.bytes().ok()?))),
            other => reader.skip(other).ok()?,
        }
    }
    Some(out)
}

/// The first length-delimited field `number`.
pub fn bytes_field<'a>(fields: &[(u64, Field<'a>)], number: u64) -> Option<&'a [u8]> {
    fields.iter().find_map(|(n, f)| match f {
        Field::Bytes(b) if *n == number => Some(*b),
        _ => None,
    })
}

/// The first varint field `number`.
pub fn varint_field(fields: &[(u64, Field<'_>)], number: u64) -> Option<u64> {
    fields.iter().find_map(|(n, f)| match f {
        Field::Varint(v) if *n == number => Some(*v),
        _ => None,
    })
}

/// The first length-delimited field `number` as trimmed text; empty text counts as missing.
pub fn string_field(fields: &[(u64, Field<'_>)], number: u64) -> Option<String> {
    let text = std::str::from_utf8(bytes_field(fields, number)?)
        .ok()?
        .trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// Appends `value` as a varint (for tests that build launcher files).
pub fn write_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message() -> Vec<u8> {
        let mut out = Vec::new();
        // 1: varint 300
        write_varint(1 << 3, &mut out);
        write_varint(300, &mut out);
        // 2: fixed64 (skipped)
        write_varint((2 << 3) | 1, &mut out);
        out.extend_from_slice(&[0; 8]);
        // 3: bytes " hi "
        write_varint((3 << 3) | 2, &mut out);
        write_varint(4, &mut out);
        out.extend_from_slice(b" hi ");
        out
    }

    #[test]
    fn reads_fields() {
        let data = message();
        let fields = fields(&data).unwrap();
        assert_eq!(varint_field(&fields, 1), Some(300));
        assert_eq!(string_field(&fields, 3).as_deref(), Some("hi"));
        assert_eq!(bytes_field(&fields, 2), None);
    }

    #[test]
    fn rejects_truncated_and_unknown_data() {
        let data = message();
        for end in 1..data.len() {
            if end == 3 || end == 12 {
                // Ends right after a complete field.
                continue;
            }
            assert!(fields(&data[..end]).is_none(), "{end}");
        }
        assert!(fields(&[(1 << 3) | 3]).is_none());
        // A huge length or a fixed field past the end never panics.
        assert!(fields(&[(1 << 3) | 2, 0xff, 0xff, 0xff, 0xff, 0x0f]).is_none());
        assert!(fields(&[(1 << 3) | 1, 0]).is_none());
        let mut reader = Reader::new(&[0xff; 11]);
        assert!(reader.varint().is_err());
    }
}
