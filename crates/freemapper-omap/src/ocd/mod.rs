// SPDX-License-Identifier: AGPL-3.0-or-later

//! Reader for OCAD files (`.ocd`, file format 12 and later). Written from the format description in
//! freemapper's `docs/ocad/ocd12-reference.md`; no code of other readers is used.
//!
//! The symbols are mapped by number to the embedded sets (ISSprOM 2019 or school map 2019). Below
//! 1:4000 the ISSprOM symbols are enlarged as freemapper writes them
//! ([`crate::symbol_set::issprom_enlargement`]). In a file that freemapper wrote, a symbol
//! whose number was taken is found by its name, and the walkable area is read as the base area.
//! What the reader leaves out goes to [`MapDocument::import_notes`] with one of the codes below.

mod container;
mod numbers;
mod objects;
mod strings;
mod symbols;

pub use container::is_ocd;

use crate::{MapDocument, OmapError};

/// Objects whose symbol number the chosen set does not know, or knows as another kind of
/// symbol, are left out. Warning; `symbols` are the numbers, `count` the objects left out.
pub const OCD_SYMBOL_UNMAPPED: &str = "ocd_symbol_unmapped";
/// Fewer than half of the objects with a symbol number mapped. Warning; `count` is the number of
/// objects that have a symbol number and could print, mapped or not (an object that maps but has no
/// coordinates, or whose text lies past its record, is in [`OCD_OBJECT_UNSUPPORTED`] and not in
/// this count), so the share mapped is `(count - unmapped) / count` with `unmapped` the count of
/// [`OCD_SYMBOL_UNMAPPED`]. Sheet objects ([`OCD_SHEET_OBJECTS_IGNORED`]) are in neither.
pub const OCD_MOSTLY_UNMAPPED: &str = "ocd_mostly_unmapped";
/// Objects of a kind the reader does not print: graphic, image and layout objects, line texts,
/// rectangles, objects of OCAD's course setting, objects without coordinates and texts whose
/// characters lie past their record. Framed texts and formatted (box) texts are read as plain
/// texts and counted here too. Warning; `symbols` are the numbers, `count` the objects.
pub const OCD_OBJECT_UNSUPPORTED: &str = "ocd_object_unsupported";
/// Background maps (templates) of the file are not printed. Info; `count` is their number.
pub const OCD_TEMPLATE_IGNORED: &str = "ocd_template_ignored";
/// Hidden objects, and objects of hidden symbols, are left out as OCAD leaves them out of its
/// print. Info; `symbols` are the numbers, `count` the objects.
pub const OCD_HIDDEN_IGNORED: &str = "ocd_hidden_ignored";
/// Objects of freemapper's own sheet symbols (the title, the texts and the scale bar, numbers 991 to
/// 994, recognised by number, object type and symbol name) are left out without counting as unmapped. Info; `count` is the number of objects, `symbols` is empty.
pub const OCD_SHEET_OBJECTS_IGNORED: &str = "ocd_sheet_objects_ignored";
/// The object index ends at a full block whose link leads outside the file: the file is cut off
/// and objects after that point are missing. Warning; `count` is the number of objects read.
pub const OCD_OBJECTS_CUT: &str = "ocd_objects_cut";

/// Reads an OCAD file (format 12 or later) into the map model. Detection is by the first bytes
/// ([`is_ocd`]); the caller keeps its own message for bytes that are no OCAD file.
///
/// Errors on a version below 12, a damaged file, a file without a usable scale parameter, and a
/// file in which no object maps to a symbol of the embedded sets (the message names the symbol
/// numbers seen, the first 20).
pub fn read_ocd(bytes: &[u8]) -> Result<MapDocument, OmapError> {
    objects::read_document(bytes)
}
