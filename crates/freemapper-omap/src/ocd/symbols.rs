// SPDX-License-Identifier: AGPL-3.0-or-later

//! The symbol table of an OCAD file: number and type of every symbol record (reference §3.1).

use crate::OmapError;

/// Offset of `SymNum` in a symbol record.
const NUMBER_AT: usize = 4;
/// Offset of `Otp`, the symbol type.
const TYPE_AT: usize = 8;
/// A record needs its bytes up to and including `Otp`.
const MIN_RECORD: usize = TYPE_AT + 1;

/// Numbers and types of the symbols of a file, in record order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SymbolTable {
    /// `SymNum`: the symbol number times 1000.
    pub numbers: Vec<i32>,
    /// `Otp`: 1 point, 2 line, 3 area, 4 text, 6 line text, 7 rectangle; other values are kept.
    pub types: Vec<u8>,
}

impl SymbolTable {
    pub(crate) fn read(records: &[&[u8]]) -> Result<SymbolTable, OmapError> {
        let mut numbers = Vec::with_capacity(records.len());
        let mut types = Vec::with_capacity(records.len());
        for rec in records {
            let (Some(n), Some(t)) = (
                rec.get(NUMBER_AT..NUMBER_AT + 4),
                rec.get(TYPE_AT).filter(|_| rec.len() >= MIN_RECORD),
            ) else {
                return Err(OmapError::Unsupported(
                    "The OCAD file is damaged: a symbol record is cut off.".into(),
                ));
            };
            numbers.push(i32::from_le_bytes([n[0], n[1], n[2], n[3]]));
            types.push(*t);
        }
        Ok(SymbolTable { numbers, types })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(len: usize, number: i32, otp: u8) -> Vec<u8> {
        let mut r = vec![0u8; len];
        r[NUMBER_AT..NUMBER_AT + 4].copy_from_slice(&number.to_le_bytes());
        r[TYPE_AT] = otp;
        r
    }

    #[test]
    fn reads_number_and_type() {
        let (a, b) = (record(796, 301_000, 3), record(MIN_RECORD, -5, 1));
        let t = SymbolTable::read(&[&a, &b]).unwrap();
        assert_eq!(t.numbers, [301_000, -5]);
        assert_eq!(t.types, [3, 1]);
    }

    #[test]
    fn symbol_record_too_short_is_error() {
        for len in 0..MIN_RECORD {
            let r = vec![0u8; len];
            assert!(SymbolTable::read(&[&r]).is_err(), "{len}");
        }
    }

    #[test]
    fn no_records_is_an_empty_table() {
        let t = SymbolTable::read(&[]).unwrap();
        assert!(t.numbers.is_empty() && t.types.is_empty());
    }
}
