// SPDX-License-Identifier: AGPL-3.0-or-later

//! The container of an OCAD file: the 60-byte header and the three index chains (symbols, objects,
//! strings). Format reference sections 1.1 to 1.3. Every offset and length is checked against the
//! buffer, and the chains are capped and checked for cycles, so a hostile file ends in an error.

use std::collections::HashSet;

use crate::OmapError;

/// The magic number at the start of every OCAD file, little endian.
const MAGIC: [u8; 2] = [0xAD, 0x0C];
/// The oldest file format version this reader takes.
const MIN_VERSION: u16 = 12;
const HEADER_LEN: usize = 60;
const ENTRIES_PER_BLOCK: usize = 256;
const SYMBOL_BLOCK_LEN: usize = 4 + ENTRIES_PER_BLOCK * 4;
const OBJECT_BLOCK_LEN: usize = 4 + ENTRIES_PER_BLOCK * 40;
const STRING_BLOCK_LEN: usize = 4 + ENTRIES_PER_BLOCK * 16;
/// Smallest object record: the 56-byte header of format 12.
const OBJECT_HEADER_LEN: usize = 56;
/// Smallest symbol record: the `Size` and `SymNum` fields.
const SYMBOL_MIN_LEN: usize = 8;

/// Most blocks one index chain may have. Each block is at least 1028 bytes, so a legal file stays
/// far below it; a longer chain is endless or hostile.
pub(crate) const MAX_BLOCKS: usize = 16_384;
/// Most symbol records one file may list.
pub(crate) const MAX_SYMBOLS: usize = 65_536;
/// Most object records one file may list.
pub(crate) const MAX_OBJECTS: usize = 2_000_000;
/// Longest parameter string, in bytes. The strings of real maps (colours, georeference, templates)
/// are a few hundred bytes; 1 MiB leaves room for long notes.
pub(crate) const MAX_STRING_LEN: usize = 1 << 20;
/// Most parameter strings one file may list.
pub(crate) const MAX_STRINGS: usize = 262_144;

/// Whether the bytes start like an OCAD file. Looks at the magic only, never at a file name.
pub fn is_ocd(bytes: &[u8]) -> bool {
    bytes.starts_with(&MAGIC)
}

fn bad(what: &str) -> OmapError {
    OmapError::Unsupported(format!("The OCAD file is damaged: {what}."))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let end = at.checked_add(4)?;
    Some(u32::from_le_bytes(bytes.get(at..end)?.try_into().ok()?))
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    u32_at(bytes, at).map(|v| v as i32)
}

/// A parsed OCAD container: header fields and borrowed bytes.
#[derive(Debug)]
pub(crate) struct Container<'a> {
    bytes: &'a [u8],
    version: u16,
    first_symbol_block: usize,
    first_object_block: usize,
    first_string_block: usize,
}

/// One slice of the file, checked: `[pos, pos + len)` lies inside `bytes`.
fn slice_at(bytes: &[u8], pos: usize, len: usize) -> Option<&[u8]> {
    bytes.get(pos..pos.checked_add(len)?)
}

/// Refuses records that share bytes. Index blocks may overlap in a hostile file, and without this a
/// few kilobytes could list millions of aliases of one record. It also bounds the work of later
/// steps by the file size. Empty strings occupy no bytes and are not compared.
fn no_overlap(bytes: &[u8], records: &[&[u8]]) -> Result<(), OmapError> {
    let base = bytes.as_ptr() as usize;
    let mut spans: Vec<(usize, usize)> = records
        .iter()
        .filter(|r| !r.is_empty())
        .map(|r| {
            let start = r.as_ptr() as usize - base;
            (start, start + r.len())
        })
        .collect();
    spans.sort_unstable();
    if spans.windows(2).any(|w| w[1].0 < w[0].1) {
        return Err(bad("two records overlap"));
    }
    Ok(())
}

impl<'a> Container<'a> {
    /// Parses the header. Callers gate on [`is_ocd`] first and keep their own message for a file
    /// that is no OCAD file (the `.omap` reader's `BINARY_FORMAT_MESSAGE`); the text returned here
    /// for such bytes is only a fallback. Versions above 12 (OCAD 2018 writes 18) are accepted on
    /// the assumption that the layouts of section 1 stay; only version 12 is checked against a
    /// reference, so a later version may fail in a later step with a damaged-file message.
    pub(crate) fn parse(bytes: &'a [u8]) -> Result<Container<'a>, OmapError> {
        if !is_ocd(bytes) {
            return Err(OmapError::Unsupported("This is not an OCAD file.".into()));
        }
        let version = bytes
            .get(4..6)
            .map(|v| u16::from_le_bytes([v[0], v[1]]))
            .ok_or_else(|| bad("the header is cut off"))?;
        if version < MIN_VERSION {
            return Err(OmapError::Unsupported(format!(
                "OCAD file format version {version} is not supported; save the map in OCAD 12 or later, or as .omap."
            )));
        }
        if bytes.len() < HEADER_LEN {
            return Err(bad("the header is cut off"));
        }
        let at = |off: usize, what: &str| -> Result<usize, OmapError> {
            let pos = u32_at(bytes, off).ok_or_else(|| bad(what))? as usize;
            if pos < HEADER_LEN || pos >= bytes.len() {
                return Err(bad(&format!("the {what} lies outside the file")));
            }
            Ok(pos)
        };
        Ok(Container {
            bytes,
            version,
            first_symbol_block: at(8, "symbol index")?,
            first_object_block: at(12, "object index")?,
            first_string_block: at(32, "string index")?,
        })
    }

    pub(crate) fn version(&self) -> u16 {
        self.version
    }

    /// The block positions of one chain, each block inside the file. A repeated position is a
    /// cycle. `lenient_end`: a `next` outside the file ends the chain; OCAD leaves such garbage in
    /// the last object block.
    fn blocks(
        &self,
        first: usize,
        block_len: usize,
        lenient_end: bool,
    ) -> Result<Vec<usize>, OmapError> {
        let mut seen = HashSet::new();
        let mut blocks = Vec::new();
        let mut pos = first;
        loop {
            if blocks.len() >= MAX_BLOCKS {
                return Err(bad("an index chain is too long"));
            }
            if slice_at(self.bytes, pos, block_len).is_none() {
                return Err(bad("an index block reaches past the end of the file"));
            }
            if !seen.insert(pos) {
                return Err(bad("an index chain runs in a circle"));
            }
            blocks.push(pos);
            let next = u32_at(self.bytes, pos).ok_or_else(|| bad("an index block is cut off"))?;
            if next == 0 {
                return Ok(blocks);
            }
            let next = next as usize;
            if next < HEADER_LEN || slice_at(self.bytes, next, block_len).is_none() {
                if lenient_end {
                    return Ok(blocks);
                }
                return Err(bad("an index chain points past the end of the file"));
            }
            pos = next;
        }
    }

    /// Calls `f` with the bytes of each used entry of a chain.
    fn for_entries(
        &self,
        first: usize,
        entry_len: usize,
        block_len: usize,
        lenient_end: bool,
        mut f: impl FnMut(&'a [u8]) -> Result<(), OmapError>,
    ) -> Result<(), OmapError> {
        for block in self.blocks(first, block_len, lenient_end)? {
            for i in 0..ENTRIES_PER_BLOCK {
                let off = block + 4 + i * entry_len;
                let entry = slice_at(self.bytes, off, entry_len)
                    .ok_or_else(|| bad("an index entry is cut off"))?;
                f(entry)?;
            }
        }
        Ok(())
    }

    /// The symbol records, each checked to lie inside the file, in index order.
    pub(crate) fn symbol_records(&self) -> Result<Vec<&'a [u8]>, OmapError> {
        let mut out = Vec::new();
        self.for_entries(
            self.first_symbol_block,
            4,
            SYMBOL_BLOCK_LEN,
            false,
            |entry| {
                let pos = u32_at(entry, 0).unwrap_or(0) as usize;
                if pos == 0 {
                    return Ok(());
                }
                if out.len() >= MAX_SYMBOLS {
                    return Err(bad("the file lists too many symbols"));
                }
                if pos < HEADER_LEN {
                    return Err(bad("a symbol lies outside the file"));
                }
                let size = self
                    .bytes
                    .get(pos..)
                    .and_then(|rest| i32_at(rest, 0))
                    .ok_or_else(|| bad("a symbol lies outside the file"))?;
                let size =
                    usize::try_from(size).map_err(|_| bad("a symbol has a negative size"))?;
                if size < SYMBOL_MIN_LEN {
                    return Err(bad("a symbol record is too small"));
                }
                let rec = slice_at(self.bytes, pos, size)
                    .ok_or_else(|| bad("a symbol reaches past the end of the file"))?;
                out.push(rec);
                Ok(())
            },
        )?;
        no_overlap(self.bytes, &out)?;
        Ok(out)
    }

    /// The object records, each checked to lie inside the file, in index order. The length comes
    /// from the index entry (reference 1.3); entries without a position are skipped.
    pub(crate) fn object_records(&self) -> Result<Vec<&'a [u8]>, OmapError> {
        let mut out = Vec::new();
        self.for_entries(
            self.first_object_block,
            40,
            OBJECT_BLOCK_LEN,
            true,
            |entry| {
                let pos = i32_at(entry, 16).unwrap_or(0);
                let len = i32_at(entry, 20).unwrap_or(0);
                if pos == 0 && len == 0 {
                    return Ok(());
                }
                if out.len() >= MAX_OBJECTS {
                    return Err(bad("the file lists too many objects"));
                }
                let pos = usize::try_from(pos)
                    .ok()
                    .filter(|&p| p >= HEADER_LEN)
                    .ok_or_else(|| bad("an object lies outside the file"))?;
                let len = usize::try_from(len).map_err(|_| bad("an object has a negative size"))?;
                if len < OBJECT_HEADER_LEN {
                    return Err(bad("an object record is too small"));
                }
                let rec = slice_at(self.bytes, pos, len)
                    .ok_or_else(|| bad("an object reaches past the end of the file"))?;
                out.push(rec);
                Ok(())
            },
        )?;
        no_overlap(self.bytes, &out)?;
        Ok(out)
    }

    /// The parameter strings as (type, bytes up to the first NUL). Deleted entries (negative
    /// type) and entries without a position are skipped.
    pub(crate) fn strings(&self) -> Result<Vec<(i32, &'a [u8])>, OmapError> {
        let mut out = Vec::new();
        self.for_entries(
            self.first_string_block,
            16,
            STRING_BLOCK_LEN,
            false,
            |entry| {
                let pos = u32_at(entry, 0).unwrap_or(0) as usize;
                let len = i32_at(entry, 4).unwrap_or(0);
                let kind = i32_at(entry, 8).unwrap_or(0);
                if pos == 0 || kind < 0 {
                    return Ok(());
                }
                if out.len() >= MAX_STRINGS {
                    return Err(bad("the file lists too many strings"));
                }
                let len = usize::try_from(len).map_err(|_| bad("a string has a negative size"))?;
                if len > MAX_STRING_LEN {
                    return Err(bad("a string is too long"));
                }
                if pos < HEADER_LEN {
                    return Err(bad("a string lies outside the file"));
                }
                let raw = slice_at(self.bytes, pos, len)
                    .ok_or_else(|| bad("a string reaches past the end of the file"))?;
                let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
                out.push((kind, &raw[..end]));
                Ok(())
            },
        )?;
        let spans: Vec<&[u8]> = out.iter().map(|(_, r)| *r).collect();
        no_overlap(self.bytes, &spans)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put_u32(buf: &mut [u8], at: usize, v: u32) {
        buf[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// Header at 0, string block at 60, symbol block at 4164, object block at 5196 (OOM layout,
    /// reference 1.4), then room for entities.
    const STR0: usize = 60;
    const SYM0: usize = 4164;
    const OBJ0: usize = 5196;
    const DATA: usize = OBJ0 + OBJECT_BLOCK_LEN;

    fn empty_file() -> Vec<u8> {
        let mut b = vec![0u8; DATA + 4096];
        b[0..2].copy_from_slice(&MAGIC);
        b[4..6].copy_from_slice(&12u16.to_le_bytes());
        put_u32(&mut b, 8, SYM0 as u32);
        put_u32(&mut b, 12, OBJ0 as u32);
        put_u32(&mut b, 32, STR0 as u32);
        b
    }

    #[test]
    fn is_ocd_checks_magic_not_name() {
        assert!(is_ocd(&[0xAD, 0x0C, 1, 2]));
        assert!(!is_ocd(b"<?xml version"));
        assert!(!is_ocd(&[0xAD]));
        assert!(!is_ocd(&[]));
    }

    #[test]
    fn version_below_12_is_refused_with_the_version() {
        let mut b = empty_file();
        b[4..6].copy_from_slice(&11u16.to_le_bytes());
        let OmapError::Unsupported(m) = Container::parse(&b).unwrap_err() else {
            panic!("wrong error kind");
        };
        assert_eq!(
            m,
            "OCAD file format version 11 is not supported; save the map in OCAD 12 or later, or as .omap."
        );
    }

    #[test]
    fn truncated_header_is_error() {
        let b = empty_file();
        for len in [0, 1, 2, 5, 6, 30, 59] {
            assert!(Container::parse(&b[..len]).is_err(), "len {len}");
        }
    }

    fn msg(e: OmapError) -> String {
        let OmapError::Unsupported(m) = e else {
            panic!("wrong error kind: {e:?}");
        };
        m
    }

    fn damaged(what: &str) -> String {
        format!("The OCAD file is damaged: {what}.")
    }

    #[test]
    fn index_offset_past_end_is_error() {
        for off in [8, 12, 32] {
            let mut b = empty_file();
            let n = b.len();
            put_u32(&mut b, off, n as u32);
            assert!(msg(Container::parse(&b).unwrap_err()).contains("outside the file"));
            put_u32(&mut b, off, u32::MAX);
            assert!(msg(Container::parse(&b).unwrap_err()).contains("outside the file"));
            // Inside the header is as wrong as past the end.
            put_u32(&mut b, off, 59);
            assert!(msg(Container::parse(&b).unwrap_err()).contains("outside the file"));
        }
        // A block that starts inside the file but does not fit.
        let mut b = empty_file();
        let n = b.len();
        put_u32(&mut b, 8, (n - 10) as u32);
        let c = Container::parse(&b).unwrap();
        assert_eq!(
            msg(c.symbol_records().unwrap_err()),
            damaged("an index block reaches past the end of the file")
        );
    }

    #[test]
    fn cyclic_block_chain_is_error() {
        let circle = damaged("an index chain runs in a circle");
        // Self-loop, and A -> B -> A, in each chain.
        for (first, block_len) in [
            (SYM0, SYMBOL_BLOCK_LEN),
            (OBJ0, OBJECT_BLOCK_LEN),
            (STR0, STRING_BLOCK_LEN),
        ] {
            let second = DATA + 4096;
            let mut b = empty_file();
            b.resize(second + block_len, 0);
            let run = |b: &[u8]| {
                let c = Container::parse(b).unwrap();
                match first {
                    SYM0 => c.symbol_records().map(|_| ()),
                    OBJ0 => c.object_records().map(|_| ()),
                    _ => c.strings().map(|_| ()),
                }
            };
            put_u32(&mut b, first, first as u32);
            assert_eq!(msg(run(&b).unwrap_err()), circle, "self-loop {first}");
            put_u32(&mut b, first, second as u32);
            put_u32(&mut b, second, first as u32);
            assert_eq!(msg(run(&b).unwrap_err()), circle, "A-B-A {first}");
        }
    }

    #[test]
    fn symbol_and_string_chain_next_past_end_is_error() {
        let past = damaged("an index chain points past the end of the file");
        let mut b = empty_file();
        let n = b.len() as u32;
        put_u32(&mut b, SYM0, n);
        assert_eq!(
            msg(Container::parse(&b).unwrap().symbol_records().unwrap_err()),
            past
        );
        let mut b = empty_file();
        put_u32(&mut b, STR0, 0x7FFF_FFFF);
        assert_eq!(
            msg(Container::parse(&b).unwrap().strings().unwrap_err()),
            past
        );
    }

    #[test]
    fn object_chain_garbage_next_ends_the_chain() {
        // Past the end, and inside the file but with no room for a block: both are OCAD garbage.
        for next in [121_223_152u32, empty_file().len() as u32 - 10, 3] {
            let mut b = empty_file();
            put_u32(&mut b, OBJ0, next);
            assert!(
                Container::parse(&b)
                    .unwrap()
                    .object_records()
                    .unwrap()
                    .is_empty(),
                "{next}"
            );
        }
    }

    #[test]
    fn two_block_object_chain_is_read() {
        let mut b = empty_file();
        let second = b.len();
        b.resize(second + OBJECT_BLOCK_LEN + 256, 0);
        put_u32(&mut b, OBJ0, second as u32);
        let (o1, o2) = (DATA, DATA + 64);
        put_u32(&mut b, OBJ0 + 4 + 16, o1 as u32);
        put_u32(&mut b, OBJ0 + 4 + 20, 60);
        put_u32(
            &mut b,
            second + 4 + 255 * 40 + 16,
            (second + OBJECT_BLOCK_LEN) as u32,
        );
        put_u32(&mut b, second + 4 + 255 * 40 + 20, 100);
        let _ = o2;
        let objs = Container::parse(&b).unwrap().object_records().unwrap();
        assert_eq!(
            objs.iter().map(|o| o.len()).collect::<Vec<_>>(),
            vec![60, 100]
        );
    }

    #[test]
    fn positions_inside_the_header_are_errors() {
        let mut b = empty_file();
        put_u32(&mut b, OBJ0 + 4 + 16, 0);
        put_u32(&mut b, OBJ0 + 4 + 20, 64);
        assert_eq!(
            msg(Container::parse(&b).unwrap().object_records().unwrap_err()),
            damaged("an object lies outside the file")
        );
        let mut b = empty_file();
        put_u32(&mut b, SYM0 + 4, 20);
        assert_eq!(
            msg(Container::parse(&b).unwrap().symbol_records().unwrap_err()),
            damaged("a symbol lies outside the file")
        );
        let mut b = empty_file();
        put_u32(&mut b, STR0 + 4, 20);
        put_u32(&mut b, STR0 + 8, 8);
        put_u32(&mut b, STR0 + 12, 1039);
        assert_eq!(
            msg(Container::parse(&b).unwrap().strings().unwrap_err()),
            damaged("a string lies outside the file")
        );
    }

    #[test]
    fn overlapping_records_are_errors() {
        // Two index entries for one object: a hostile file can list millions of aliases.
        let mut b = empty_file();
        for i in 0..2 {
            put_u32(&mut b, OBJ0 + 4 + i * 40 + 16, DATA as u32);
            put_u32(&mut b, OBJ0 + 4 + i * 40 + 20, 60);
        }
        assert_eq!(
            msg(Container::parse(&b).unwrap().object_records().unwrap_err()),
            damaged("two records overlap")
        );
        let mut b = empty_file();
        for i in 0..2 {
            put_u32(&mut b, SYM0 + 4 + i * 4, (DATA + i * 8) as u32);
        }
        put_u32(&mut b, DATA, 16);
        put_u32(&mut b, DATA + 8, 16);
        assert_eq!(
            msg(Container::parse(&b).unwrap().symbol_records().unwrap_err()),
            damaged("two records overlap")
        );
    }

    #[test]
    fn overlong_string_is_error() {
        let mut b = empty_file();
        b.resize(DATA + MAX_STRING_LEN + 64, 0);
        put_u32(&mut b, STR0 + 4, DATA as u32);
        put_u32(&mut b, STR0 + 8, (MAX_STRING_LEN + 1) as u32);
        put_u32(&mut b, STR0 + 12, 1039);
        assert_eq!(
            msg(Container::parse(&b).unwrap().strings().unwrap_err()),
            damaged("a string is too long")
        );
        put_u32(&mut b, STR0 + 8, MAX_STRING_LEN as u32);
        assert_eq!(Container::parse(&b).unwrap().strings().unwrap().len(), 1);
    }

    #[test]
    fn endless_chain_hits_the_block_cap() {
        // Overlapping blocks at a stride of 4 bytes, each pointing at the next: all positions
        // differ, so only the cap stops the chain.
        let mut b = empty_file();
        let start = b.len();
        let end = start + STRING_BLOCK_LEN + 4 * (MAX_BLOCKS + 2);
        b.resize(end, 0);
        let mut p = start;
        while p + 4 + STRING_BLOCK_LEN <= end {
            put_u32(&mut b, p, (p + 4) as u32);
            p += 4;
        }
        put_u32(&mut b, STR0, start as u32);
        let err = Container::parse(&b).unwrap().strings().unwrap_err();
        assert!(err.to_string().contains("too long"), "{err}");
    }

    #[test]
    fn huge_count_is_error_without_allocating() {
        let started = std::time::Instant::now();
        // (position, length, message): lengths of 2 GiB, negative lengths and positions past the end.
        let cases = [
            (
                DATA as i32,
                i32::MAX,
                "an object reaches past the end of the file",
            ),
            (i32::MAX, 56, "an object reaches past the end of the file"),
            (-5, 56, "an object lies outside the file"),
            (DATA as i32, -1, "an object has a negative size"),
        ];
        for (pos, len, what) in cases {
            let mut b = empty_file();
            put_u32(&mut b, OBJ0 + 4 + 16, pos as u32);
            put_u32(&mut b, OBJ0 + 4 + 20, len as u32);
            assert_eq!(
                msg(Container::parse(&b).unwrap().object_records().unwrap_err()),
                damaged(what)
            );
        }
        // A symbol of size i32::MAX and a string of length i32::MAX.
        let mut b = empty_file();
        put_u32(&mut b, SYM0 + 4, DATA as u32);
        put_u32(&mut b, DATA, i32::MAX as u32);
        assert_eq!(
            msg(Container::parse(&b).unwrap().symbol_records().unwrap_err()),
            damaged("a symbol reaches past the end of the file")
        );
        let mut b = empty_file();
        put_u32(&mut b, STR0 + 4, DATA as u32);
        put_u32(&mut b, STR0 + 8, i32::MAX as u32);
        put_u32(&mut b, STR0 + 12, 1039);
        assert_eq!(
            msg(Container::parse(&b).unwrap().strings().unwrap_err()),
            damaged("a string is too long")
        );
        // The checks run before any buffer is sized from the field, so this stays instant.
        assert!(started.elapsed().as_secs() < 1);
    }

    #[test]
    fn valid_empty_file_parses() {
        let b = empty_file();
        let c = Container::parse(&b).unwrap();
        assert_eq!(c.version(), 12);
        assert!(c.symbol_records().unwrap().is_empty());
        assert!(c.object_records().unwrap().is_empty());
        assert!(c.strings().unwrap().is_empty());
    }

    #[test]
    fn records_and_two_block_chain_are_read() {
        let mut b = empty_file();
        // A second symbol block after the data area, chained from the first.
        let second = b.len();
        b.resize(second + SYMBOL_BLOCK_LEN, 0);
        put_u32(&mut b, SYM0, second as u32);
        // Symbol in block 1 entry 0, symbol in block 2 entry 3.
        let s1 = DATA;
        put_u32(&mut b, SYM0 + 4, s1 as u32);
        put_u32(&mut b, s1, 16);
        put_u32(&mut b, s1 + 4, 101_000);
        let s2 = DATA + 64;
        put_u32(&mut b, second + 4 + 3 * 4, s2 as u32);
        put_u32(&mut b, s2, 8);
        put_u32(&mut b, s2 + 4, 202_000);
        // Object, with the garbage `next` OCAD leaves in the last block.
        let o = DATA + 128;
        put_u32(&mut b, OBJ0, 121_223_152);
        put_u32(&mut b, OBJ0 + 4 + 16, o as u32);
        put_u32(&mut b, OBJ0 + 4 + 20, 64);
        put_u32(&mut b, OBJ0 + 4 + 24, 101_000);
        // String type 1039 and a deleted one.
        let s = DATA + 256;
        b[s..s + 5].copy_from_slice(b"\tm10\0");
        put_u32(&mut b, STR0 + 4, s as u32);
        put_u32(&mut b, STR0 + 8, 16);
        put_u32(&mut b, STR0 + 12, 1039);
        put_u32(&mut b, STR0 + 4 + 16, s as u32);
        put_u32(&mut b, STR0 + 8 + 16, 16);
        put_u32(&mut b, STR0 + 12 + 16, (-1i32) as u32);

        let c = Container::parse(&b).unwrap();
        let syms = c.symbol_records().unwrap();
        assert_eq!(syms.len(), 2);
        assert_eq!(syms[0].len(), 16);
        assert_eq!(syms[1].len(), 8);
        let objs = c.object_records().unwrap();
        assert_eq!(objs.len(), 1);
        assert_eq!(objs[0].len(), 64);
        assert_eq!(c.strings().unwrap(), vec![(1039, &b"\tm10"[..])]);
    }
}
