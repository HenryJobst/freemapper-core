// SPDX-License-Identifier: AGPL-3.0-or-later

//! OCAD symbol numbers to the codes of the embedded symbol sets.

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

/// OCAD number of the hedge in the school set (first 2019 edition).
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
/// An exception number maps to its code, any other multiple of 1000 to `number / 1000`; a number
/// with a fraction that is no exception has no code. The result must exist in the school set
/// (`school`) or in ISSprOM 2019. The hedge is 410002 in the school set and 411002 otherwise;
/// each number maps only in its own set, because 410.002 is a different symbol in ISSprOM 2019-2.
pub(crate) fn code_for_number(number: i32, school_set: bool) -> Option<String> {
    if number <= 0 {
        return None;
    }
    let code = if school_set && number == SCHOOL_HEDGE {
        "410.1".to_string()
    } else if let Some((code, _)) = EXCEPTIONS.iter().find(|(_, n)| *n == number) {
        if school_set && *code == "410.1" {
            return None;
        }
        (*code).to_string()
    } else if number % 1000 == 0 {
        (number / 1000).to_string()
    } else {
        return None;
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

/// The school set when 410002 occurs or more of the numbers map in it than in ISSprOM 2019;
/// ISSprOM on a tie.
pub(crate) fn choose_set(numbers: &[i32]) -> SetChoice {
    if numbers.contains(&SCHOOL_HEDGE) {
        return SetChoice::School;
    }
    let matches = |school_set| {
        numbers
            .iter()
            .filter(|n| code_for_number(**n, school_set).is_some())
            .count()
    };
    if matches(true) > matches(false) {
        SetChoice::School
    } else {
        SetChoice::Issprom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_exception_round_trips() {
        for (code, number) in EXCEPTIONS {
            assert_eq!(
                code_for_number(number, false).as_deref(),
                Some(code),
                "{number}"
            );
        }
        assert_eq!(code_for_number(410_002, true).as_deref(), Some("410.1"));
        // The school set takes the other exceptions as well.
        assert_eq!(code_for_number(501_100, true).as_deref(), Some("501.1"));
    }

    #[test]
    fn exceptions_are_codes_of_the_embedded_sets() {
        for (code, _) in EXCEPTIONS {
            assert!(issprom().id_for_code(code).is_some(), "{code}");
            assert!(school().id_for_code(code).is_some(), "{code}");
        }
    }

    #[test]
    fn hedge_number_belongs_to_its_own_set() {
        assert_eq!(code_for_number(411_002, true), None);
        assert_eq!(code_for_number(410_002, false), None);
    }

    #[test]
    fn plain_numbers_divide_by_1000() {
        assert_eq!(code_for_number(301_000, false).as_deref(), Some("301"));
        assert_eq!(code_for_number(506_000, false).as_deref(), Some("506"));
        assert_eq!(code_for_number(101_000, true).as_deref(), Some("101"));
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
