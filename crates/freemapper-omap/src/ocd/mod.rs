// SPDX-License-Identifier: AGPL-3.0-or-later

//! Reader for OCAD files (`.ocd`, file format 12 and later). Written from the format description in
//! freemapper's `docs/ocad/ocd12-reference.md`; no code of other readers is used.

// The container API is taken up by the next steps of the import (symbols, objects, strings).
#[allow(dead_code)]
mod container;

// Taken up by the reader that joins container and strings in a later step.
#[allow(dead_code)]
mod strings;

// Taken up by the reader that maps objects to symbols in a later step.
#[allow(dead_code)]
mod numbers;

// Taken up by the reader that maps objects to symbols in a later step.
#[allow(dead_code)]
mod symbols;

pub use container::is_ocd;
