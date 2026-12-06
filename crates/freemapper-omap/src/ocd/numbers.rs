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
                let Some(number) = plain_number(code) else {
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

    /// The writer's decimal rule (freemapper `ocad_number` after the table).
    fn plain_number(code: &str) -> Option<i32> {
        let (main, sub) = code.split_once('.').unwrap_or((code, ""));
        let main: i32 = main.parse().ok()?;
        if sub.len() > 3 || !sub.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let sub: i32 = if sub.is_empty() {
            0
        } else {
            format!("{sub:0<3}").parse().ok()?
        };
        Some(main * 1000 + sub)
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
