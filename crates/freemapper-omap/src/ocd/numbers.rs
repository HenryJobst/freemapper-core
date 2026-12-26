// SPDX-License-Identifier: AGPL-3.0-or-later

//! OCAD symbol numbers to the codes of the embedded symbol sets.
//!
//! Only ISSprOM 2019 and the school map 2019 are known. Forest maps (ISOM) are not read: their
//! numbers are matched against ISSprOM, and what does not fit is reported as unmapped. The
//! writer's forest kind uses the plain decimal rule instead of the exceptions (505.1 becomes
//! 505100), so such a file maps partly wrong; that is for the stage that adds an ISOM set.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::SymbolSet;

/// The codes whose OCAD number differs from the plain `code × 1000` rule: the inverse of the
/// `NUMBERS` table in `freemapper/crates/freemapper/src/ocd/symbols.rs`, checked there against
/// OCAD's official ISSprOM 2019-2 set. 410.1 is 411002 in ISSprOM 2019-2 and 410002 in the school
/// set, which follows the first 2019 edition; see [`code_for_number`].
const EXCEPTIONS: [(&str, i32); 11] = [
    ("501.1", 501_100),
    ("501.5", 501_001),
    ("501.10", 501_020),
    ("505.1", 505_000),
    ("505.2", 505_001),
    ("513.1", 513_100),
    ("513.2", 513_200),
    ("521.1", 521_003),
    ("410.1", 411_002),
    ("301.1", 301_001),
    ("301.6", 301_002),
];

/// The thousands of the numbers the writer hands out to codes it cannot number (`999_000` and up).
const WRITER_FALLBACK: i32 = 999;

/// How far above its own number a moved symbol is still looked for. The writer moves a number by one
/// or two; the variants of a code start 99 above it (301.1 of ISOM is 301100, the ISSprOM number is
/// 301001), and a forest map gives them names that ISSprOM has for another symbol.
const MAX_MOVE: i32 = 9;

/// OCAD number of the hedge in the school set (first 2019 edition). The school set also takes the
/// ISSprOM 2019-2 number 411002 (it has no 411.002 of its own), see [`code_for_number`].
pub(crate) const SCHOOL_HEDGE: i32 = 410_002;

pub(crate) fn issprom() -> &'static SymbolSet {
    static SET: OnceLock<SymbolSet> = OnceLock::new();
    SET.get_or_init(SymbolSet::issprom_2019)
}

pub(crate) fn school() -> &'static SymbolSet {
    static SET: OnceLock<SymbolSet> = OnceLock::new();
    SET.get_or_init(SymbolSet::school_2019)
}

/// The set code of an OCAD symbol number, or `None` when the set does not know the number.
///
/// An exception number maps to its code, any other multiple of 1000 to `number / 1000`, and any
/// other number to the decimal code the writer's plain rule makes of it (501800 is 501.8) unless that
/// code has an exception of its own. The result must exist in the school set
/// (`school`) or in ISSprOM 2019. The hedge is 410002 in the school set and 411002 otherwise;
/// 410002 maps only in the school set, because 410.002 is a different symbol in ISSprOM 2019-2;
/// 411002 maps in both, because the school set has no 411.002 and a school map saved from the
/// ISSprOM 2019-2 template carries it.
pub(crate) fn code_for_number(number: i32, school_set: bool) -> Option<String> {
    if number <= 0 {
        return None;
    }
    if number == SCHOOL_HEDGE && !school_set {
        return None;
    }
    // 999000 and up is the writer's fallback for a code it cannot number; 999 is the OpenOrienteering
    // logo in ISSprOM, which such a symbol must not turn into.
    if number / 1000 == WRITER_FALLBACK {
        return None;
    }
    let code = if number == SCHOOL_HEDGE {
        "410.1".to_string()
    } else if let Some((code, _)) = EXCEPTIONS.iter().find(|(_, n)| *n == number) {
        (*code).to_string()
    } else if number % 1000 == 0 {
        (number / 1000).to_string()
    } else {
        // The writer's decimal rule: `main * 1000 + sub`, `sub` padded on the right to three
        // digits (501.8 is 501800), so the code is `main.` and the digits without trailing zeros.
        let sub = format!("{:03}", number % 1000);
        let code = format!("{}.{}", number / 1000, sub.trim_end_matches('0'));
        // A code with an exception has its number there; the plain number of such a code is
        // another symbol's or none (301100 is not 301.1).
        if EXCEPTIONS.iter().any(|(c, _)| *c == code) {
            return None;
        }
        code
    };
    let set = if school_set { school() } else { issprom() };
    set.id_for_code(&code).is_some().then_some(code)
}

/// The OCAD number freemapper's writer wants for a set code: the exception or the decimal rule. The
/// inverse of [`code_for_number`].
fn writer_number(code: &str) -> Option<i32> {
    if let Some(&(_, number)) = EXCEPTIONS.iter().find(|(c, _)| *c == code) {
        return Some(number);
    }
    let (main, sub) = code.split_once('.').unwrap_or((code, ""));
    let main: i32 = main.parse().ok()?;
    if sub.len() > 3 || !sub.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let sub: i32 = format!("{sub:0<3}").parse().ok()?;
    main.checked_mul(1000)?.checked_add(sub)
}

/// A symbol name as freemapper's writer puts it into the file: trimmed, a dash as `-`, other
/// characters outside ASCII left out, at most 63 characters. The sets have no letters that the
/// writer transliterates.
fn written_name(name: &str) -> String {
    name.trim()
        .chars()
        .map(|c| if matches!(c, '–' | '—') { '-' } else { c })
        .filter(char::is_ascii)
        .take(63)
        .collect()
}

/// The number that the symbol `number` of a freemapper file would have had if it had been free, or
/// `None` when no set symbol of these thousands has this name at or just below the number
/// ([`MAX_MOVE`]).
///
/// The writer moves a taken number to the next free one, and the outline of an area and a second text
/// alignment take numbers too: with 501 in the file its outline is 501001, and 501.5 moves from there
/// to 501002. The name says which symbol it is. The writer only counts up, so among symbols of one
/// name (402 and 402.1) the nearest number at or below is the one. Only for files of freemapper: OCAD
/// itself numbers a duplicated symbol the same way, and that one may look different.
pub(crate) fn number_by_name(number: i32, name: &str) -> Option<i32> {
    static NAMES: OnceLock<HashMap<String, Vec<i32>>> = OnceLock::new();
    // The school set holds every symbol of ISSprOM too.
    let names = NAMES.get_or_init(|| {
        let set = school();
        let mut names: HashMap<String, Vec<i32>> = HashMap::new();
        for (id, name) in set.symbol_names() {
            let Some(code) = set.code_of(id) else {
                continue;
            };
            let numbers = names.entry(written_name(&name)).or_default();
            numbers.extend(writer_number(code).filter(|n| n / 1000 != WRITER_FALLBACK));
            if code == "410.1" {
                numbers.push(SCHOOL_HEDGE);
            }
        }
        names
    });
    names
        .get(name)?
        .iter()
        .copied()
        .filter(|&n| {
            n <= number && n / 1000 == number / 1000 && number.saturating_sub(n) <= MAX_MOVE
        })
        .max()
}

/// Which embedded set a file's numbers belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SetChoice {
    Issprom,
    School,
}

/// The school set when 410002 occurs or when more of the objects' numbers map in it than in
/// ISSprOM 2019; ISSprOM on a tie. The school set knows every ISSprOM code as well, so one object
/// with a school-only number (321, 541 to 545) is enough to choose it. Each distinct number is
/// looked up once and weighted by its objects.
pub(crate) fn choose_set(numbers: &[i32]) -> SetChoice {
    if numbers.contains(&SCHOOL_HEDGE) {
        return SetChoice::School;
    }
    let mut counts: HashMap<i32, usize> = HashMap::new();
    for &n in numbers {
        *counts.entry(n).or_default() += 1;
    }
    let (mut school_matches, mut issprom_matches) = (0usize, 0usize);
    for (&n, &objects) in &counts {
        if code_for_number(n, true).is_some() {
            school_matches += objects;
        }
        if code_for_number(n, false).is_some() {
            issprom_matches += objects;
        }
    }
    if school_matches > issprom_matches {
        SetChoice::School
    } else {
        SetChoice::Issprom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exception_table_holds_the_writers_eleven_pairs() {
        // Copied from the writer's NUMBERS table (freemapper ocd/symbols.rs) and the plan, not
        // derived from EXCEPTIONS, so a typo in either side fails here.
        let expected = [
            ("501.1", 501_100),
            ("501.5", 501_001),
            ("501.10", 501_020),
            ("505.1", 505_000),
            ("505.2", 505_001),
            ("513.1", 513_100),
            ("513.2", 513_200),
            ("521.1", 521_003),
            ("410.1", 411_002),
            ("301.1", 301_001),
            ("301.6", 301_002),
        ];
        assert_eq!(EXCEPTIONS, expected);
        let mut numbers: Vec<i32> = EXCEPTIONS.iter().map(|(_, n)| *n).collect();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), 11, "numbers must be distinct");
        for (code, number) in expected {
            assert_eq!(
                code_for_number(number, false).as_deref(),
                Some(code),
                "{number}"
            );
        }
        // The school set takes the other exceptions as well.
        for (code, number) in expected {
            assert_eq!(
                code_for_number(number, true).as_deref(),
                Some(code),
                "{number}"
            );
        }
        assert_eq!(code_for_number(410_002, true).as_deref(), Some("410.1"));
    }

    #[test]
    fn exceptions_are_codes_of_the_embedded_sets() {
        for (code, _) in EXCEPTIONS {
            assert!(issprom().id_for_code(code).is_some(), "{code}");
            assert!(school().id_for_code(code).is_some(), "{code}");
        }
    }

    #[test]
    fn hedge_has_two_numbers_in_the_school_set_and_one_in_issprom() {
        // The school set has no 411.002, so a school map saved from the ISSprOM 2019-2 template
        // keeps its hedges. 410002 is another symbol in ISSprOM 2019-2 and never maps there.
        assert_eq!(code_for_number(411_002, true).as_deref(), Some("410.1"));
        assert_eq!(code_for_number(410_002, true).as_deref(), Some("410.1"));
        assert_eq!(code_for_number(411_002, false).as_deref(), Some("410.1"));
        assert_eq!(code_for_number(410_002, false), None);
    }

    #[test]
    fn plain_numbers_divide_by_1000() {
        assert_eq!(code_for_number(301_000, false).as_deref(), Some("301"));
        assert_eq!(code_for_number(506_000, false).as_deref(), Some("506"));
        assert_eq!(code_for_number(101_000, true).as_deref(), Some("101"));
    }

    /// The writer's plain rule for a decimal code is `main * 1000 + sub` with `sub` padded on the
    /// right to three digits (501.8 is 501800); every code of the sets that has no exception must
    /// come back from its number. Found by the fixtures of the writer: 501.8 was unmapped.
    #[test]
    fn decimal_codes_map_back_by_the_plain_rule() {
        assert_eq!(code_for_number(501_800, false).as_deref(), Some("501.8"));
        assert_eq!(code_for_number(501_800, true).as_deref(), Some("501.8"));
        for (set, school_set) in [(issprom(), false), (school(), true)] {
            for (code, _) in set.codes() {
                let Some(number) = writer_number(code) else {
                    continue;
                };
                // The logo 999 is left out on purpose (see `WRITER_FALLBACK`).
                if EXCEPTIONS.iter().any(|(c, _)| *c == code) || number / 1000 == WRITER_FALLBACK {
                    continue;
                }
                // A plain number that is another code's exception number would hide that code.
                assert!(
                    EXCEPTIONS.iter().all(|(_, n)| *n != number),
                    "{code}: its plain number {number} is an exception number"
                );
                assert_eq!(
                    code_for_number(number, school_set).as_deref(),
                    Some(code),
                    "{code} is {number}"
                );
            }
        }
    }

    #[test]
    fn a_moved_number_is_named_back() {
        let back = |n, name| number_by_name(n, name);
        assert_eq!(back(501_002, "Paved area, light traffic"), Some(501_001));
        assert_eq!(
            back(301_002, "Uncrossable body of water (full colour), fill"),
            Some(301_001)
        );
        // The number of the code itself.
        assert_eq!(back(501_001, "Paved area, light traffic"), Some(501_001));
        // The names of 402 and 402.1 are the same: the nearest number at or below counts.
        let trees = "Open land with scattered trees";
        assert_eq!(back(402_000, trees), Some(402_000));
        assert_eq!(back(402_001, trees), Some(402_000));
        assert_eq!(back(402_100, trees), Some(402_100));
        assert_eq!(back(402_101, trees), Some(402_100));
        // The hedge has its number in either set; the writer trims the leading space of the name.
        let hedge = "Impassable vegetation, minimum width (hedge)";
        assert_eq!(back(411_003, hedge), Some(411_002));
        assert_eq!(back(410_003, hedge), Some(410_002));
        // The writer turns the dash into ASCII.
        assert_eq!(
            back(530_001, "Prominent man-made feature - ring"),
            Some(530_000)
        );
    }

    #[test]
    fn writer_numbers_follow_the_exceptions_and_the_decimal_rule() {
        for (code, number) in [
            ("506", Some(506_000)),
            ("501.5", Some(501_001)),
            ("501.8", Some(501_800)),
            ("501.123", Some(501_123)),
            ("501.1234", None),
            ("501.+1", None),
            ("x", None),
        ] {
            assert_eq!(writer_number(code), number, "{code}");
        }
    }

    #[test]
    fn a_name_alone_does_not_make_a_number() {
        // The writer only counts up, and within the thousands of the code.
        assert_eq!(number_by_name(501_000, "Paved area, light traffic"), None);
        assert_eq!(number_by_name(502_001, "Paved area, light traffic"), None);
        // ISOM's 301.1 and 601.1 and ISSprOM's 301 and 601 share a name; they are other symbols.
        let water = "Uncrossable body of water (full colour)";
        assert_eq!(number_by_name(301_009, water), Some(301_000));
        assert_eq!(number_by_name(301_010, water), None);
        assert_eq!(number_by_name(301_100, water), None);
        assert_eq!(number_by_name(501_002, "Club area"), None);
        assert_eq!(number_by_name(501_002, ""), None);
        assert_eq!(number_by_name(999_001, "OpenOrienteering Logo"), None);
        assert_eq!(number_by_name(i32::MIN, "Contour"), None);
    }

    /// Every symbol of both sets comes back from its writer number and its written name.
    #[test]
    fn every_code_has_a_written_name() {
        for (set, count) in [(issprom(), 185), (school(), 191)] {
            let names = set.symbol_names();
            assert_eq!(names.len(), count);
            for (id, name) in names {
                let code = set.code_of(id).unwrap();
                let Some(number) = writer_number(code) else {
                    continue;
                };
                if number / 1000 == WRITER_FALLBACK {
                    continue;
                }
                assert_eq!(
                    number_by_name(number, &written_name(&name)),
                    Some(number),
                    "{code} {name}"
                );
            }
        }
    }

    /// The writer's fallback for a code it cannot number is 999000 and up; 999 is also the
    /// OpenOrienteering logo of ISSprOM, which must not appear for such a symbol.
    #[test]
    fn the_writers_fallback_numbers_never_map() {
        for n in [999_000, 999_001, 999_999] {
            assert_eq!(code_for_number(n, false), None, "{n}");
            assert_eq!(code_for_number(n, true), None, "{n}");
        }
    }

    #[test]
    fn one_school_only_number_switches_to_the_school_set() {
        // The school set knows every ISSprOM code too, so one school-only number is enough; the
        // count is by objects, a repeated number counts each time.
        assert_eq!(choose_set(&[542_000, 101_000]), SetChoice::School);
        assert_eq!(
            choose_set(&[101_000, 102_000, 542_000, 542_000]),
            SetChoice::School
        );
        assert_eq!(choose_set(&[101_000, 102_000, 999_000]), SetChoice::Issprom);
    }

    #[test]
    fn school_symbols_map_only_in_the_school_set() {
        assert_eq!(code_for_number(542_000, true).as_deref(), Some("542"));
        assert_eq!(code_for_number(542_000, false), None);
    }

    #[test]
    fn unknown_number_is_none() {
        for n in [
            999_999,
            0,
            -1,
            501_002,
            301_100,
            i32::MIN,
            i32::MAX,
            777_000,
        ] {
            assert_eq!(code_for_number(n, false), None, "{n}");
            assert_eq!(code_for_number(n, true), None, "{n}");
        }
    }

    #[test]
    fn school_set_chosen_by_410002() {
        assert_eq!(choose_set(&[101_000, 410_002]), SetChoice::School);
    }

    #[test]
    fn school_set_chosen_by_majority_and_issprom_on_tie() {
        assert_eq!(choose_set(&[542_000, 543_000, 101_000]), SetChoice::School);
        assert_eq!(choose_set(&[101_000, 102_000]), SetChoice::Issprom);
        assert_eq!(choose_set(&[]), SetChoice::Issprom);
        assert_eq!(choose_set(&[411_002, 101_000]), SetChoice::Issprom);
    }
}
