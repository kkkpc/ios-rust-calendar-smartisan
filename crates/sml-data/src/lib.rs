#![deny(unsafe_op_in_unsafe_fn)]

//! Static table container: four magic bytes, one format byte, a little-endian
//! u32 payload length, then the UTF-8 payload.

const MAGIC: [u8; 4] = *b"SML1";
pub const HEADER_LEN: usize = 9;

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv = 1,
    Json = 2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableError {
    InvalidHeader,
    UnknownFormat,
    InvalidLength,
    InvalidUtf8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Table<'a> {
    pub format: Format,
    pub payload: &'a str,
}

/// Packs text into a fixed-size array eligible for static storage.
/// Example: `static TABLE: &[u8] = &sml_data::pack::<12>(sml_data::Format::Csv, "a,b");`
pub const fn pack<const N: usize>(format: Format, payload: &str) -> [u8; N] {
    let bytes = payload.as_bytes();
    assert!(N >= HEADER_LEN && N - HEADER_LEN == bytes.len());
    assert!(bytes.len() <= u32::MAX as usize);

    let mut output = [0; N];
    output[0] = MAGIC[0];
    output[1] = MAGIC[1];
    output[2] = MAGIC[2];
    output[3] = MAGIC[3];
    output[4] = format as u8;
    let length = (bytes.len() as u32).to_le_bytes();
    output[5] = length[0];
    output[6] = length[1];
    output[7] = length[2];
    output[8] = length[3];
    let mut index = 0;
    while index < bytes.len() {
        output[HEADER_LEN + index] = bytes[index];
        index += 1;
    }
    output
}

impl<'a> Table<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self, TableError> {
        let [m0, m1, m2, m3, format, l0, l1, l2, l3, payload @ ..] = bytes else {
            return Err(TableError::InvalidHeader);
        };
        if [*m0, *m1, *m2, *m3] != MAGIC {
            return Err(TableError::InvalidHeader);
        }
        let format = match format {
            1 => Format::Csv,
            2 => Format::Json,
            _ => return Err(TableError::UnknownFormat),
        };
        if u32::from_le_bytes([*l0, *l1, *l2, *l3]) as usize != payload.len() {
            return Err(TableError::InvalidLength);
        }
        let payload = std::str::from_utf8(payload).map_err(|_| TableError::InvalidUtf8)?;
        Ok(Self { format, payload })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_const_csv_and_json_payloads() {
        const CSV: &str = "date,type,name\n2024-02-10,holiday,春节\n";
        static CSV_TABLE: &[u8] = &pack::<{ HEADER_LEN + CSV.len() }>(Format::Csv, CSV);
        static JSON_TABLE: &[u8] = &pack::<11>(Format::Json, "[]");
        assert_eq!(Table::open(CSV_TABLE), Ok(Table { format: Format::Csv, payload: CSV }));
        assert_eq!(Table::open(JSON_TABLE), Ok(Table { format: Format::Json, payload: "[]" }));
    }

    #[test]
    fn rejects_bad_headers_lengths_formats_and_utf8() {
        let mut bytes = pack::<10>(Format::Csv, "a");
        assert_eq!(Table::open(&bytes[..8]), Err(TableError::InvalidHeader));
        assert_eq!(Table::open(&bytes[..9]), Err(TableError::InvalidLength));
        bytes[9] = 0xff;
        assert_eq!(Table::open(&bytes), Err(TableError::InvalidUtf8));
        bytes[4] = 3;
        assert_eq!(Table::open(&bytes), Err(TableError::UnknownFormat));
    }
}
