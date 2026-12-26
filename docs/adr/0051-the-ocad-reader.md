# 0051. The OCAD reader

Date: 2026-12-06
Status: Accepted

freemapper-print and the other apps print maps that people draw in OCAD. OCAD saves `.ocd` files, and until now
`freemapper-omap` read only OpenOrienteering Mapper maps. The module `ocd` in `freemapper-omap` reads OCAD files
of file format 12 and later (OCAD 12 and newer) into the existing `MapDocument`, so every caller of
`read_map_file` takes an `.ocd` wherever it took an `.omap`. This is stage 1: symbols are mapped by number to the
embedded sets, nothing is translated symbol by symbol. The rationale and the print side are in freemapper-print
ADR 0087 and its design spec of 2026-12-05.

## Decision

**One module, no dependency.** The reader is written from freemapper's format description
(`docs/ocad/ocd12-reference.md` there) and from freemapper's own `.ocd` writer, which it inverts. No code of
OpenOrienteering Mapper (GPL 3) is used. Bytes are read by hand with checked offsets; the crate stays free of
`unsafe` and of new dependencies.

**Detection by magic.** `read_map_file` calls `ocd::is_ocd` first (the bytes `0xAD 0x0C`), then the old check for
Mapper's binary `OMAP` format, then XML. The extension is never looked at, so an `.omap` named `.ocd` and the
reverse both read. Bytes that are neither keep the old messages; the container's own "not an OCAD file" text
never reaches a user. A version below 12 is refused with its number.

**Symbols by number, colours from the set.** OCAD stores the symbol number times 1000. The number maps to a set
code by the inverse of freemapper's writer: eleven exceptions copied from the writer's table, the decimal rule
(`main * 1000 + sub`, `sub` padded to three digits, so 501800 is 501.8) and `number / 1000` for whole numbers.
A code that has an exception is not reachable by its plain number. Numbers from 999000 up never map: the writer
hands them to codes it cannot number, and 999 is the OpenOrienteering logo in ISSprOM. The code must exist in
the chosen set, and the set's symbol type must fit the object (a line with an area symbol is unmapped, a
combined symbol fits both). The set is the school map 2019 when 410002 occurs or more objects map in it than in
ISSprOM 2019; one school-only number is enough, because the school set knows every ISSprOM code too. Colours,
symbols and the scale come from that set, never from the file. Below 1:4000 the ISSprOM symbols are enlarged by
4000 / scale (at most 4), as freemapper writes a sprint map at that scale (free map scales, freemapper ADR 0246);
the school set keeps its size, and so does ISSprOM at 1:1000.

**Georeferencing and units.** The scale parameter string (type 1039) gives the scale, the real-world position of
paper (0, 0), the grivation and, through the writer's grid-code table, the CRS. OCAD has no combined scale factor
or declination, so the model gets 1 and 0. Coordinates are OCAD's 0.01 mm with y up; the model's are 0.001 mm
with y down, so x is multiplied by 10 and y by -10 and the paper origin stays put.

**Objects.** Points, lines, areas (rings split at the hole bit, closed, hole flag on the last point), unformatted
texts and formatted texts with four corners (read as a box text) are read. Curves keep their start flag where the
two control points sit between two anchors; corner and dash points become dash points. Angles are normalised to
[0, 360). Text alignment comes from the text symbol. Deleted entries are never read. Hidden objects and objects
of hidden symbols are left out as OCAD leaves them out of its print.

**Import notes instead of silence.** What the reader leaves out goes to `MapDocument::import_notes`, one
aggregated note per code with the raw OCAD symbol numbers (0 and negative numbers occur) and an object count.
Apps word the notes in their languages. The codes are stable:

| Code | Severity | Meaning |
|---|---|---|
| `ocd_symbol_unmapped` | Warning | objects whose number the set does not know, or knows as another kind of symbol |
| `ocd_mostly_unmapped` | Warning | fewer than half of the printable objects mapped |
| `ocd_object_unsupported` | Warning | graphics, images, line texts, rectangles, course-setting objects, objects without coordinates, texts past their record; framed and formatted texts are read and counted too |
| `ocd_template_ignored` | Info | background maps are not printed |
| `ocd_hidden_ignored` | Info | hidden objects and objects of hidden symbols |
| `ocd_objects_cut` | Warning | the object index ends in a dead link, the file is cut off |
| `ocd_sheet_objects_ignored` | Info | objects of freemapper's sheet symbols 990 to 994 |

A file is refused only when no object ends up in the document; the message names the symbol numbers that were
considered and unmapped (the first 20), or says that the file holds nothing the program prints. A file that
holds only freemapper's sheet objects is refused as having no map objects to print.

**freemapper's own sheet symbols.** The writer numbers the walkable-area fill 990, the title, text and small text
991 to 993 and the scale bar 994, and a follow-on number (993001) when it needs a second alignment. The reader
recognises an object as one of these only when the number, the object type and the symbol name (UTF-16 at offset
56 of the symbol record) all match the writer's. Such objects are not counted as unmapped, are not in the share
that `ocd_mostly_unmapped` compares and do not count for the refusal. A club symbol that merely carries a number
from 990 to 994 stays an ordinary symbol. The title, the texts and the scale bar are left out with one Info note.
The walkable area is read as the base area of the `.omap`: symbol 990 on its own colour behind all others, in the
part `base`, with the tag `freemapper:source=base` that the page builder knows it by.

**Moved numbers of freemapper by name.** The writer moves a taken number to the next free one, and the outline of
an area and a second alignment of a text take numbers too. With the whole symbol set in the file, which is how
freemapper writes a map, the outlines of 301 and 501 sit on 301001 and 501001, so 301.1 is 301002, 301.6 is 301003
and 501.5 is 501002. In a file with one of freemapper's sheet symbols the reader therefore looks up the symbol name
first: a symbol of the sets with the same written name and the same thousands, whose own number is the
number in the file or at most nine below it, is the symbol, and the nearest one counts when two share a name (402
and 402.1). The writer moves a number by one or two. The limit keeps forest files out, where ISOM uses a name of
ISSprOM for another symbol (301100 is a fill without a bank line). A name that is
not found leaves the number as it is. Files without a sheet symbol are read by number only, because OCAD gives a
duplicated symbol the next number under the same name, and that symbol may look different.

**Hostile input.** Every offset and length is checked against the buffer. Index chains are capped at 16,384
blocks and checked for cycles, and blocks of one chain must not overlap, so the number of entries follows from
the file size. Records must not overlap. Caps apply to symbols, objects, strings, coordinates per object and per
file, and string length. The record's own length bounds coordinates and text before anything is allocated. No
path panics, and a damaged file is an error with one sentence.

## Consequences

An `.ocd` and the `.omap` it came from do not render byte-equal. The writer rounds the OCAD origin to whole
metres and OCAD has no combined scale factor. The core tests therefore compare grid positions
with a tolerance of 0.012 mm on paper. An app that compares the rendered output of the two compares geometry with
a tolerance too, and does not expect equal bytes.

A moved number still does not map back in a file without a sheet symbol (freemapper's candidate layers, or a map
whose sheet symbols somebody deleted in OCAD) and for a symbol somebody renamed. Its objects drop with
`ocd_symbol_unmapped`; the type check keeps the area 301002 from printing as the line 301.6.

A forest map (ISOM) is not recognised as one. Its numbers are matched against ISSprOM, so objects whose numbers
fit print with sprint symbols, and no note says that the set was a guess. A later stage brings an ISOM set.

The writer writes text objects at angle 0, so a rotated text cannot survive writer to reader. The reader reads
the angle (the hand-built tests cover it), and the round trip tests rotation on a point.

A file whose records have the Purple Pen length quirk (reference 1.3) loses its texts with a note. Rotated area
patterns, double-line gaps and virtual borders and the map notes are not read. Stage 2 would translate symbols.

If the numbering rules are wrong for a file, its objects drop with a note rather than print with wrong symbols;
that is the cost the decisions accept. If print needs more than the notes carry (counts per number, for
example), the note structure grows; both types are `#[non_exhaustive]` for that.

## Rulings

The decisions below were taken while building the reader and are kept in the words of the task reports, in the
order of the tasks. A line marked `[Superseded: ...]` was replaced by a later decision, and the mark says by
which; the later one holds. The final fix wave at the end revises the first versions of Task 5 and some earlier
ones, and the Consequences above state what holds today.

### Task 1: the container

- Ruling: Object-chain `next` at or past EOF ends the chain instead of erroring — the reference (1.2) says OCAD leaves garbage there and Purple Pen guards it; symbol and string chains stay strict — a real OCAD map would be refused otherwise.
- Ruling: A `next` that points inside the file but is garbage is followed; the block must fit entirely or it is an error — cannot tell garbage from a real block — a damaged OCAD map errors instead of reading.
- Ruling: Version is checked before header length (needs only 6 bytes), so an OCAD 8 file gets the version message — more useful than "cut off" — none.
- Ruling: Header index positions of 0 or >= file length are errors — a file without the three chains is not a map (reference 1.5) — none.
- Ruling: FileType (byte 2) is not checked — the brief does not ask; a course-setting project would read as a map — later tasks may refuse it.
- Ruling: Symbol record length is the record's own `Size` field (>= 8); object length is the index entry `Len` (>= 56, reference 1.3 says bytes) — only sources there are — a file whose Len means pair count (old spec) would error.
- Ruling: Objects are not filtered by index `Status` here; the slice list is raw — Task 2 decides on deleted/hidden — none. [Superseded: Task 4 filters deleted entries in the container, hidden ones by status; see the Task 4 rulings.]
- Ruling: Empty entries: symbol/string `pos == 0`; object `pos == 0 && len == 0`; strings with negative type are skipped (deleted) — reference 1.2 — none.
- Ruling: String bytes are cut at the first NUL — Len is reserved bytes, not the text length (2.2) — a string with an embedded NUL loses its tail.
- Ruling: All errors are `OmapError::Unsupported` with "The OCAD file is damaged: …" — brief — message is English only, texts for de/en belong to print.
- Ruling: `#[allow(dead_code)]` on `mod container` until later tasks use it — pub(crate) items are unused now — remove with Task 2. [Superseded: the allow went with Task 4; the final fix wave deleted the unused helpers.]
- Ruling: Object-chain `next` that is below the header or whose block does not fit in the file ends the chain (replaces "at or past EOF") — OCAD garbage inside a small file would otherwise refuse a valid map, and a block that does not fit could never be read anyway — garbage that happens to fit is still followed and then errors or hits the overlap check; damage that looks like the end goes unnoticed.
- Ruling: Overlap rejection is the work cap for aliasing blocks, in place of a new total-records constant — with disjoint records the count is bounded by file size / smallest record (8, 56, 1 byte for strings), and MAX_SYMBOLS/MAX_OBJECTS/MAX_STRINGS still bound each list — a legal file with deliberately shared records (none known) is refused.
- Ruling: MAX_STRING_LEN = 1 MiB — the reference gives no maximum; real strings are hundreds of bytes — a legitimate larger string (e.g. a huge notes text) is refused.
- Ruling: Empty strings (len 0) are exempt from the overlap check — they cover no bytes — none.
- Ruling: Versions above 12 are accepted, documented on `parse` — only version 12 is verified against a reference — a layout change in 13+ errors later as "damaged".
- Ruling: `parse` keeps its own fallback text for non-OCAD bytes; callers gate on `is_ocd` (Task 5 keeps BINARY_FORMAT_MESSAGE) — consistent with the plan — dead text if the gate is always used.
- Ruling: A garbage `next` that fits in the file is followed — it cannot be told from a real block — in a file big enough to hold the garbage value (OCAD example 121 MB) a valid map is refused with a damaged-file error.
- Ruling: A truncated file shows as `object_chain_cut()` (dead link on a full last block) and not as an error — a cut map still prints what it has and Task 5 can warn — a valid file whose last block is exactly full and carries garbage is reported as cut, a false warning; a file cut inside a non-full block or exactly at a block end (next = 0 never written) is not detected.
- Ruling: Overlap is judged on the reserved span (`Len`) of strings, not the text — the work bound needs it (N1) and the reference shows consecutive entries — a file with overlapping reserved spans and disjoint texts is refused.
- Ruling: Overlap check skips objects with Status 0 and 3 — nothing says deleted records keep their space — a hostile file can alias deleted entries up to MAX_OBJECTS; Task 2 must filter by Status before decoding.
- Ruling: A string with a present but unusable `a` (out of range, decimal comma, text) gives the scale only; a missing `a` means 0 — a position with a silently wrong angle would place the map wrongly, the scale alone is still true — a file whose only fault is a bad `a` loses its georeferencing (it cannot be used for the geo-link anyway).
- Ruling: Position known with CRS unknown (`ref_projected` Some, `crs_spec` None) is a legal result, as in `.omap` files — grep shows no consumer in freemapper-print or core that reads `crs_spec` outside tests, so nothing assumes UTM — a future consumer must not default to a zone.
- Ruling: The best scale string is the first with a usable scale and a usable position, else the first with a usable scale — a scale-only duplicate in front must not hide the georeferencing — a file with two full but different strings reads the first one.
- Ruling: `b` and `c` (GPS offsets) are ignored — zero in files freemapper writes and not needed for print — an OCAD-made map with non-zero offsets is shifted in its real-world position; the round-trip task should look at it.
- Ruling: 411002 maps to 410.1 in the school set as well — the school set has no 411.002, so no symbol is shadowed — a school map that really carried another 411.002 symbol would get hedges; it is not in either set.
- Ruling: 410002 stays school-only — in ISSprOM 2019-2 410.002 is another symbol — a school map without any other school marker but with 410002 is read as school (choose_set already does so).
- Ruling: Forest/ISOM files are not read and the doc says so — no ISOM set is embedded — such a file maps partly wrong or is refused as unmapped. [Superseded: the ISOM files are matched against ISSprOM without a note; see the Consequences and the changelog.]

### Task 2: georeferencing and scale

- Ruling: `read_georef` takes the first type-1039 string with a usable `m`; broken ones (no `m`, not a number, not finite, below 1, above 10^7) are skipped, none usable gives `Err(Unsupported)` — a file without scale cannot be printed and the brief says broken strings are skipped — cost if wrong: a file with a scale only in a later duplicate string is read from that one, a file with no scale is refused instead of guessed.
- Ruling: real-world fields (`x`, `y`, `a`, `i`) count only when `r1` and both `x` and `y` are finite and below 10^9 in absolute value — `r0` means OCAD ignores them, so grivation and CRS would be meaningless alone — cost if wrong: a map with `r0` but real coordinates prints without georeferencing.
- Ruling: `ref_projected = (x, y)`, `map_ref_mm = (0, 0)`, `combined_scale_factor = 1`, `declination_deg = 0` — OCAD has no combined factor or declination, x/y are the real-world position of paper (0,0) (reference section 6) — cost if wrong: declination is not shown for OCAD maps.
- Ruling: `grivation_deg = a` as is (CCW degrees), 0 when `a` is missing or beyond 360 — same sign convention as the writer, which writes `grivation_deg()` — cost if wrong: a map drawn with a sign error of the angle would rotate its grid; the round trip test of a later task covers it.
- Ruling: CRS from the grid code `i` through the inverse of the writer's table only (8007/8008/8009 to EPSG 25832/25833/25834, 63002/63003/63004 to 25829/25830/25831), stored as `+init=epsg:N` like the `.omap` reader's tests — nothing else in the format names the CRS, and a guessed CRS is worse than none — cost if wrong: maps from OCAD with other grids have `crs_spec = None`, so no EPSG is shown.
- Ruling: scale is rounded to an integer (`m4000.00` and `m4000` both read) and also returned as f64 — brief signature — cost if wrong: a fractional scale such as 1:7500.5 rounds.
- Ruling: numbers must be finite, so `nan`, `inf`, `1e99` are dropped; fields are found by linear scan, no allocation from the string, length already capped by the container (`MAX_STRING_LEN`) — hostile input rule — cost if wrong: none seen.
- Ruling: `read_colour_count` counts type-9 strings only — brief says cross-check only — cost if wrong: none. [Superseded: `read_colour_count` was deleted in the final fix wave (M8).]
- Ruling: `mod strings` carries `#[allow(dead_code)]` with a comment, and the allow on `mod container` stays — nothing outside tests calls these yet because the joining reader comes in a later task; Task 2 consumes no `Container` API — cost if wrong: the allows must go with Task 3 or later. [Superseded: the module allows are gone; the final fix wave deleted the helpers (M8).]

### Task 3: symbol numbers

- Ruling: EXCEPTIONS is a verbatim copy of freemapper's NUMBERS (diffed, identical) — one table to keep in step with the writer — drift if the writer changes
- Ruling: all 11 codes are asserted to exist in both ISSprOM 2019 and the school set (test) — the plan said never guess — a set update that drops one fails the test
- Ruling: 410.1 maps only from 410002 in the school set and only from 411002 otherwise; the other number in each set gives None — 410.002 is a different symbol (hedge-fight) in ISSprOM 2019-2 — a school map saved with 411002 loses its hedges with an unmapped note
- Ruling: a number with a fraction that is no exception gives None (no 501.002 -> "501.2") — the writer never emits it and the sets lack those codes — OCAD-only variants drop with ocd_symbol_unmapped [Superseded: 501800 now reads as 501.8 by the decimal rule; only codes without a plain decimal form give None.]
- Ruling: the code must exist in the chosen set (looked up via id_for_code in OnceLock-cached sets) — 321/541-545 map only in the school set — cached sets live for the process (small)
- Ruling: choose_set: school when 410002 occurs or strictly more distinct-by-occurrence numbers map in school than in ISSprOM; tie gives ISSprOM — sprint is the default kind — a school map with only shared symbols and no 410002 or 321/54x prints with ISSprOM sizes
- Ruling: number <= 0 is None — 0 is invalid (reference 3.2) — none
- Ruling: SymbolTable::read needs 9 bytes (SymNum and Otp), not the full 796 — the container only guarantees 8, and the task needs only these fields; shorter is Err "symbol record is cut off" — a base-header-short but otherwise readable file is accepted here, later tasks must not read past what they check
- Ruling: SymbolTable keeps types as raw u8 (unknown values kept) — mapping type to model is Task 4's job — none
- Ruling: modules keep #[allow(dead_code)] — nothing outside tests calls them yet — remove when the reader uses them [Superseded: the allows are gone; the final fix wave deleted what stayed unused (M8).]

### Task 4: objects and import notes

- Ruling: `Container::object_records` returns `ObjectRecord { status, bytes }` and `is_deleted()` (0 and 3); the reader drops deleted records before reading even their header — the carry-over says filter before decoding, and only the index holds the status — container tests changed in three lines; a deleted entry with a position outside the file is still an error at container level (Task 1 behaviour)
- Ruling: the cut object index is surfaced as a fifth note code `ocd_objects_cut` (Warning, `count` = live objects read), emitted by `read_ocd` now — `read_ocd` returns only a `MapDocument`, so a note is the only channel, and Task 5 then has nothing left to wire — Task 6 must word a fifth code that the Global Constraints do not list; if the plan wants exactly four, the code must be dropped or renamed
- Ruling: note codes are `pub const`s in `ocd` (`OCD_SYMBOL_UNMAPPED` …) with their meaning and what `count` counts in the doc comment — print matches on them and should not repeat string literals — none
- Ruling: one aggregated note per code: `symbols` = distinct numbers ascending (raw `SymNum`, e.g. 999123, negative for graphic −2/image −3), `count` = objects — matches the struct of the brief (`Vec<i32>` + one `usize`) and keeps a club-numbered file from producing hundreds of notes — print gets no per-number counts
- Ruling: `ocd_mostly_unmapped` carries `count` = objects with a supported kind and a positive number (mapped + unmapped); the percentage Task 6 needs is `(count − unmapped.count) / count`, threshold `mapped * 2 < considered` (exactly half gives no note) — one `count` field cannot carry two numbers — Task 6 must read two notes for the percentage [Superseded: objects that map but cannot print leave `count` since the final fix wave (M6), and sheet objects are in neither count (I1).]
- Ruling: unsupported objects (Sym ≤ 0, Otp not 1–5, course-setting symbols) are not in the mostly-unmapped denominator — they are dropped by kind, not by mapping — a map that is mostly OCAD course setting shows no mostly-unmapped warning, only `ocd_object_unsupported`
- Ruling: refusal when no object ends up in the document; the message names the distinct positive numbers seen, three decimals as OCAD shows them (`888.000, 999.123`), first 20 then "and N more"; when something mapped but nothing is printable (no coordinates), or there are no objects, "The OCAD file has no map objects to print." — the spec says refuse only when nothing maps, and naming numbers that did map would mislead — message wording not yet through the print texts (core has no i18n; the apps word notes, but this error text reaches the user as is)
- Ruling: course-setting objects are recognised by the symbol record's `CsMode` (offset 13) or `CsObjType` (14) being non-zero — the reference names the fields but documents only 0; non-zero as "course setting" is my reading — if OCAD sets these bytes on ordinary symbols, their objects drop with `ocd_object_unsupported`; if it leaves them 0 on course symbols, purple 7xx objects map to the set's course symbols
- Ruling (corrected in fix round 1; the first version accepted any path type for lines and areas): a symbol whose set type does not fit the object counts as unmapped: point objects need set type 1, line objects 2 or 16, area objects 4 or 16, texts 8 — "never guessed"; OCAD itself reports such objects as invalid symbol type; combined symbols (16) fit both because the writer stores their objects as either — an OCAD line drawn with an area symbol (or the reverse) drops with `ocd_symbol_unmapped` instead of printing
- Ruling: set symbol types are cached once per process per embedded set (`OnceLock<HashMap<id, type>>` in objects.rs) — `SymbolSet::symbol_type` scans the XML each call, which made the hostile-input test 19 s — none
- Ruling: `choose_set` gets the numbers of all supported live objects (by occurrence, not distinct) — an object-weighted choice follows what the map draws — hostile cost is proportional to the object count, which the file size bounds
- Ruling: coordinates: model = OCAD × 10 for x and × −10 for y (arithmetic `>> 8` first, so |v| ≤ 2^23 and ×10 fits `i32`); paper origin unchanged, matching Task 2's `map_ref_mm = (0, 0)` and `combined_scale_factor = 1` — inverse of the writer, which re-projects into exactly this frame — none seen
- Ruling: area rings split at y-bit 2 (not on the first point); every ring ends with `FLAG_HOLE | FLAG_CLOSE`; an open ring gets its first point repeated (as `closed_ring`); a closed one keeps its points and only the last gets the flags — what OOM expects and the writer's `parts()` inverts exactly — none
- Ruling: an OCAD line whose last point equals its first (and has ≥ 3 points) gets `FLAG_HOLE | FLAG_CLOSE` on the last point — the writer stores a closed model path that way, so the round trip is exact — an OCAD line that only happens to end at its start is drawn closed (join instead of two caps)
- Ruling: curves: x-bit 1 on point j and x-bit 2 on j+1, with plain anchors at j−1 and j+2, set `FLAG_CURVE_START` on j−1; any other control-point pattern stays a straight polyline with all points — inverse of the writer, which marks only complete curves — a damaged curve prints as a polyline through its control points
- Ruling: OCAD corner (y-bit 1) and dash point (y-bit 8) on an anchor become `FLAG_DASH`; double-line gap bits (x/y 4) and the virtual-gap bit (x 8) are ignored — the reference says OOM's dash points export as corner or dash bits; the model has no gap flags — gaps in double lines and area borders are not drawn
- Ruling: angles read as `rem_euclid(3600) / 10` degrees to radians, so [0, 360°); −1 reads as 359.9°, `i16::MIN` as 323.2° — OOM's importer normalises the same way and no angle can fail — a `.omap` rotation of −10° reads back as 350° (same drawing; a round-trip comparison must compare modulo 360°)
- Ruling: text alignment from the text symbol's `Alignment` (offset 840, record ≥ 842 bytes and `Otp` 4): bits 0–1 left/centre/right (justified → left), bits 2–3 bottom → baseline (0), middle → centre (2), top → top (1); missing or short symbol → left, baseline — the reference says alignment is a symbol property and OOM's importer reads the vertical one too — if OCAD stores the anchor at the first baseline whatever the vertical alignment (as OOM's export does), top/middle texts shift by about one line
- Ruling: framed text = text symbol `FrMode` (offset 990) non-zero: read as plain text and counted in `ocd_object_unsupported` — brief — line-below, shadow and other text styles are not detected
- Ruling: formatted text (`Otp` 5) with exactly four corners is read as a box text (anchor = mean of the corners, `box_size` = BL→BR and BL→TL lengths, rotation from `Ang`) and counted in `ocd_object_unsupported`; other corner counts drop with that note; line text (6) and rectangle (7) drop with it — the spec reads styled texts as plain text with the note, and the model has box texts — box metrics of OCAD and the renderer may differ
- Ruling: an object with zero coordinates is dropped and counted in `ocd_object_unsupported`; a one-point line or two-point area is kept — nothing printable without a coordinate, and dropping more would need a new code — degenerate lines and areas reach the renderer as they are
- Ruling: hostile input: the record's own length bounds coordinates (`56 + 8·nItem ≤ len`, checked arithmetic, before any allocation) and text (`+ 8·nText ≤ len`) → `Err`; caps `MAX_COORDS_PER_OBJECT` = 2^20 and work budget `MAX_COORDS_PER_FILE` = 2^24 (decoded coordinates) → `Err`; every live header is checked in a first pass, so a damaged object refuses the file even when its symbol would drop — Review Focus asks for `Err` on overruns — one bad object in a large map refuses the whole map
- Ruling: `symbol_set` = clone of the chosen embedded set with `scale_denominator` set to the file's scale — in a `.omap` the set's scale is the file's — a caller that read the set's 4000/1000 as "native set scale" now sees the map scale
- Ruling (free map scales, 2026-12-07): below 1:4000 the ISSprOM set is enlarged by `issprom_enlargement(scale)` = 4000 / scale between 1.0 and 4.0 before it takes the file's scale; at 1:4000 and above it is the embedded set unchanged — freemapper writes a sprint `.ocd` with its symbols enlarged by `MapKind::symbol_enlargement`, and freemapper-print divides by that factor at the map scale, so a set at 100 % printed 1:3000 at 75 % — the formula is a copy of the contract's sprint formula, because `freemapper-omap` lies below `freemapper-contract` (ADR 0042); the contract test `the_ocad_reader_enlarges_sprint_symbols_by_this_formula` keeps the two equal. A foreign `.ocd` drawn below 1:4000 with symbols at 100 % now prints them enlarged, as a `.omap` with such symbols would; the school set and forest maps (read against ISSprOM, above 1:4000) are unchanged
- Ruling (free map scales, 2026-12-07): at 1:1000 the ISSprOM set is not enlarged (`SCHOOLYARD_SCALE` in `ocd/objects.rs`) — freemapper writes schoolyard maps at 1:1000, and one without a school-only symbol reads as ISSprOM, so the reader cannot tell it from a sprint map at 1:1000; with the factor 4 freemapper-print drew such a school map with symbols 3.2 times the school size (`render_ocd_and_omap_of_one_map_agree_in_structure`, school: 37 against 73 `m` operators) — a sprint `.ocd` written by freemapper at 1:1000 prints its symbols at 25 % of the standard size, as before free map scales [Amended 2026-12-26: a file with the walkable-area sheet symbol is a sprint map and is enlarged, see the next ruling.]
- Ruling (2026-12-26): at 1:1000 a file whose symbol table holds freemapper's walkable-area symbol (number 990, area, its name) is a sprint map and is enlarged like one — the writer puts that symbol into every sprint map, used or not, and never into a school map, so no new field in the file is needed and files already written read correctly — a sprint `.ocd` whose walkable-area symbol was deleted in OCAD reads as before
- Ruling (2026-12-26, freemapper-print issue 46): the walkable area is imported and moved numbers are found by name, which replaces the parts of I1 and M3 below that left both out — a sprint `.ocd` of freemapper printed on white and without water (301.1, 301.6) and light paved areas (501.5) — of 84 sprint maps in freemapper's examples 80 now hold the same objects per symbol as their `.omap`; the other four are files of one map, where the writer left out a sea area that reaches past OCAD's drawing area — forest files read as before; without the limit of nine, their water fills would get a bank line that the `.omap` does not have
- Ruling (2026-12-26): the colour of the walkable area is a constant copied from freemapper, not read from the file — colours come from the set, and every freemapper release with the area has written this one — if freemapper changes the colour, the reader has to follow
- Ruling: part name "default part"; `notes` empty (the 1061 map-notes string is not read); `templates` empty; `unknown_objects` 0 (unsupported objects go to the notes so print does not report them twice); `tags` and `pattern` empty (area structure angle `Ang` is not read; the writer writes 0) — brief and scope — OCAD map notes and rotated area patterns are lost
- Ruling: `Container::version` and `strings::read_colour_count`/`STRING_COLOUR` keep `#[cfg_attr(not(test), allow(dead_code))]` at item level with a comment; the module-level allows are gone — nothing in stage 1 needs them and their tests stay — none [Superseded: deleted in the final fix wave (M8).]
- Ruling: symbol records are read only through `.get()` at offsets 13, 14, 840–841, 990; nothing assumes more than the 9 bytes `SymbolTable::read` guarantees — carry-over — none
- Ruling: glossary rows for OCAD file, OCAD symbol number and import note — core rule "glossary first" — none

### Task 5: dispatch, fixtures and round trip

- Ruling: `read_map_file` checks `ocd::is_ocd` first, then the existing `OMAP` check, then UTF-8/XML — magic only, never the extension; non-OCAD bytes never reach the container, so its text cannot leak — `read_map(&str)` is untouched (an OCAD file is not text) — none
- Ruling: fixtures come from freemapper's own offline test project (sprint 1:4000, schoolyard 1:1000), generated by a throwaway ignored test in a scratch copy (rsync of the checkout without examples/target, CARGO_TARGET_DIR in the scratchpad) that writes `.omap` and `.ocd` from the same `starter_documents`; freemapper main 1f03531b (2026-12-04) untouched; the command is the test source in the fixtures README — freemapper has no CLI that writes .ocd from an .omap, and only a project yields both from one document — a drift in freemapper changes the next regeneration only
- Ruling: the committed .omap are the fresh pair, not the older contract fixtures — "the matching .omap each came from" — 270 KB each in the repo
- Ruling: the comparison is made in grid metres, not paper units: the writer rounds the OCAD origin to whole metres, rotates by the grivation, and OCAD has no combined scale factor (0.999675 here), so paper coordinates differ by up to ~0.08 mm; the test converts both documents with ref_projected, map_ref_mm, grivation and combined factor and allows 12 units (0.012 mm) — a plain paper comparison fails on the offset; the transform sign was checked by a mutation (flipped sign fails) and tolerance 0.5 fails — a wrong convention would be hidden only if both docs shared it, the mutation shows they do not
- Ruling: excluded objects are the parts "base" and "peripheral information" (sprint 14, school 13): the writer does write them (report: skipped 0, dropped_parts 0) under private numbers 990000 to 994000 that neither set knows, so the READER drops them with ocd_symbol_unmapped; the test asserts the note count equals the excluded count and the numbers lie in 990000..995000 — my first assumption (the writer never gets them) was wrong; the brief's "objects the writer dropped" is in fact "objects the reader leaves out" — none [Superseded: the reader recognises the sheet objects and notes them as `ocd_sheet_objects_ignored` instead of `ocd_symbol_unmapped` (I1).]
- Ruling: `ocd_mostly_unmapped` fires on freemapper's own sprint export (14 of 20 objects are sheet objects) — left as is, noted for print Task 6 — a user printing a freemapper-written .ocd sees a warning about mostly unmapped objects although the map is complete [Superseded: fixed by I1 of the final fix wave: no unmapped warning for sheet objects.]
- Ruling: fixed a Task 3 gap found by the school fixture: `code_for_number` only knew multiples of 1000 and the 11 exceptions, but the writer's plain rule is `main*1000 + sub padded right to 3 digits` (501.8 = 501800), so every decimal code outside the exceptions (501.2, 501.3, 501.6 to 501.9, ...) dropped as unmapped. Now 501800 gives "501.8"; a code that has an exception (301.1 etc.) is not reachable by its plain number (301100 stays unmapped, as the existing test demands). Test `decimal_codes_map_back_by_the_plain_rule` checks every code of both sets against a copy of the writer's rule, failed first (None vs 501.8) — a decimal code whose plain number collides with another code's would map by the first hit only through the existence check; none found in the sets
- Ruling: `local_real_file` prints parts, mapped objects, scale and notes by code only; asserts mapped > 0; returns with a printed line when the env var is unset — brief — the test cannot show object totals including unmapped ones beyond the note counts
- Ruling: `a_file_that_is_neither_keeps_the_old_message` added (OMAP bytes keep BINARY_FORMAT_MESSAGE; junk bytes do not mention OCAD) — brief demanded it
- Ruling: changelog: one Added entry for the reader and one for `import_notes` (all six codes), one Changed entry for the new public field `MapDocument::import_notes` (struct-literal breakage), de and en, after the unslop and humanizer rules (plain, no dashes, no triads) — Tasks 1 to 4 left no entries — none
- Ruling: no core ADR written — the plan puts the OCAD decisions in print's ADR (spec); the Rulings of Tasks 1 to 5 need an ADR before the ledger is deleted (CLAUDE.md of print) — if core wants its own, it is missing [Superseded: ADR 0051 is that ADR (I4).]
- Ruling: `scripts/check.sh tests --fix` once at the end; also `bash scripts/badges.sh` (not executable) since the test count is in the README badges (1015 to 1090) — check.sh failed otherwise

### Final fix wave of the core branch

- Ruling: I1, minimal route — objects of freemapper's sheet symbols (number / 1000 in 990 to 994, object type 3 for 990, 4 for 991 to 993, 2 for 994, and the writer's symbol name at record offset 56: "Walkable area (base fill)", "Map title", "Map text", "Map small text", "Bar scale line") are left out, are not in `considered`, `unmapped`, the mostly-unmapped share or the set choice, and give one Info note `ocd_sheet_objects_ignored` with the count only; a file of nothing else is refused with "has no map objects to print"; a symbol that matches only in part (a club's own 990, a right name on the wrong type) stays an ordinary unmapped symbol — a freemapper-written `.ocd` then raises no false warning, and a native OCAD symbol is never swallowed — the walkable-area fill of a freemapper sprint map is not imported, so a freemapper-written `.ocd` prints without the base colour (cost if wrong: if the name check is too strict for some writer version, the objects fall back to `ocd_symbol_unmapped`, which is the old behaviour) [Amended 2026-12-26: the walkable area is imported.]
- Ruling: I1, follow-on numbers — the thousands decide (993001 is still 993), because the writer gives a second alignment the next free number — a sheet symbol outside 990 to 994999 is not covered — none
- Ruling: I2 — an `.ocd` and the `.omap` it came from are compared with a tolerance (core: grid metres, 12 units = 0.012 mm on paper), never by bytes; print's `render_ocd_equals_render_omap_pdf` must compare rendered geometry with a tolerance and not expect the walkable-area fill, the "Lower brown 30% for walkable area" colour (priority 32) or the sheet objects in the `.ocd` — the origin rounding to whole metres, the missing combined scale factor, the colour tables and I1 each rule out byte equality — a byte-equality test in print is red by design
- Ruling: I3 — a third fixture `shapes` (hand-made objects through freemapper's own `.omap` writer and `.ocd` writer, same commit) holds an area with a hole, a curve, a point rotated 40 degrees and texts of three alignments; the round trip compares hole, close and curve flags, point rotation and text alignment as well. Not carried by the writer and so not compared: corner and dash points (no corner bit is written), text rotation (angle 0 for every text; the reader's text rotation stays covered by the hand-built record tests), and the second and third alignment of a text code (next free number 704001, 704002: unmapped, the test checks the note) — the item "read back equal to the .omap" is met for everything the writer writes — a writer that starts to write corners or text angles needs the test widened
- Ruling: I4 — core ADR 0051 "The OCAD reader" holds the design decisions and every Ruling line of the five task reports and of this wave; freemapper-print ADR 0087 references it — the owner ruling asked for it — none
- Ruling: M1 — index blocks of one chain that overlap are refused when the chain ends (sorted positions, block length), at most 16,384 blocks, so the object entries follow from the file size — the check runs after the walk and before any entry is read; an OCAD file whose blocks legitimately overlap would be refused (none exists by the format)
- Ruling: M2 — `choose_set` counts the numbers once in a map and looks each distinct number up once, weighted by its objects — same result, linear in objects plus distinct numbers — none
- Ruling: M3 — the writer's follow-on numbers (second and third text alignment X001 and X002, a border taking X001, combined 301 shifting 301.1 to 301002, 501 with border shifting 501.5) are not mapped back; the objects drop with `ocd_symbol_unmapped`, none prints with a wrong symbol (the type check catches 301002); documented in the ADR and shown by the shapes fixture — a name-matching fallback (symbol name at offset 56 against the set's names when the number fails and the type fits) would recover them and is left to a later stage — a freemapper map that uses centred texts or 501 with border and 501.5 loses those objects when it goes through `.ocd` [Superseded 2026-12-26: found by name in freemapper's files.]
- Ruling: M4 — numbers from 999000 up never map — the writer's fallback for a code it cannot number is 999000, which would turn a point symbol into the OpenOrienteering logo; a native OCAD map with its own 999 symbol drops it with a note — a genuine ISSprOM 999 object in a native file is reported unmapped
- Ruling: M5 — the decimal-number test asserts that a plain number equal to an exception number belongs to an exception code, instead of skipping the code — the skip hid the collision the test exists for — none
- Ruling: M6 — an object that maps but cannot print (text past its record, no coordinates, a formatted text without four corners) leaves `considered`, so the `ocd_mostly_unmapped` share is not too optimistic; the refusal text still counts them as "considered" for its wording — the share is computed over objects that could print
- Ruling: M7 — the changelog says that a forest map (ISOM) is read against ISSprOM without a note, lists the missing-scale refusal, says "anhand" in German, names the seventh code and the two changes (`non_exhaustive`, the tolerance) — an Info note for "set was a guess above 1:5000" is not added — a forest map that partly fits prints with sprint symbols silently
- Ruling: M8 — `Container::version`, `STRING_COLOUR` and `read_colour_count` are deleted with their tests and allows; stage 2 can bring them back — the plan's cross-check note was never built — none
- Ruling: M9 — `read_ocd` lists the missing-scale refusal, and that refusal reads "The OCAD file has no usable scale parameter." like the other messages — none
- Ruling: M10 — `ImportNote` and `ImportSeverity` are `#[non_exhaustive]` as `VariationError` is; `ImportNote::symbols` says that 0 and negative numbers occur and that `n / 1000` and `n % 1000` give "0.-02" for -2 — apps cannot build an `ImportNote` or match `ImportSeverity` exhaustively (print Task 6 must format raw numbers with care)
- Ruling: M11 — `local_real_file` reads the bytes and asserts `ocd::is_ocd` before reading; the failure text names only the variable — it printed counts for an `.omap` before — none
- Ruling: M12 — the fixtures README no longer calls the base area a sheet object, says what is known to which set, and says the credit lines are the writer's default text over synthetic data — none
- Ruling: M13 — `choose_set` doc says what the code does: one school-only number is enough to choose the school set, because the school set knows every ISSprOM code, counted by objects — a map of mostly ISSprOM symbols with one 321 prints with the school set (same symbols, same colours)

Source: freemapper-print ADR 0087 (planned) and its design spec of 2026-12-05; freemapper's `docs/ocad/ocd12-reference.md`.
