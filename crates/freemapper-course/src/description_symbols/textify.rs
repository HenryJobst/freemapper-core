// SPDX-License-Identifier: AGPL-3.0-or-later

//! The sentence a control description makes of its symbols, as Purple Pen's `Textifier.cs` builds it (GitHub
//! `petergolde/PurplePen`, commit `201417f97bb69302e3e0db123f428870e0914515`), in German and English.
//!
//! The texts of `symbols.xml` are patterns: `{0}` stands for what the symbol modifies. A sentence grows from the
//! inside out: the feature (D) with its look (E), a crossing or junction (F), "between" (G), the size (F as text),
//! which of several (C), the place of the flag (G), and other information (H) in brackets. A look agrees in
//! gender with the feature, and "between" and a crossing of two like features take its plural. An event can
//! replace the texts of a symbol ([`CustomSymbol`]); then its gender and case count too.
//!
//! Differences from Purple Pen: sizes have the decimal separator of the text's language, not of the computer;
//! an unknown symbol id adds nothing; a placeholder a pattern may not have stays as written, where .NET would throw,
//! and so does a doubled brace; "between" works in its form for two like features; 15.6 (map flip) has a German text,
//! which the embedded file lacks (5.26, railroad tracks, stays English); and sizes and sentences have limits
//! (`MAX_SIZES`, `MAX_NUMBER_LEN`, `MAX_SENTENCE_LEN`).

use super::db::{Standard, SymbolWords, TextLang, words};
use crate::extras::CustomSymbol;
use crate::model::{ControlKind, Description};

/// Most sizes in one column F text (`2x3|5x7` has four); a text with more stays as written.
const MAX_SIZES: usize = 8;
/// Longest number of a size, in characters; a longer one stays as written.
const MAX_NUMBER_LEN: usize = 12;
/// Longest filled pattern in bytes; the rest is cut. The own texts of an event may repeat `{0}` and nest, so without
/// a limit a small file could ask for any amount of memory.
const MAX_SENTENCE_LEN: usize = 40_000;

/// The sentence for a control's row. `own` is the control's own text (`description-text`), which replaces it; an
/// empty one counts as none. A start and a map exchange begin with "Start: ". A finish and a crossing point have
/// [`directive_text`] instead, and give an empty text here. So has a map issue point, but the reader delivers it as a
/// start (`Control::map_issue`), so the caller must tell the two apart.
pub fn control_text(
    kind: ControlKind,
    description: Option<&Description>,
    own: Option<&str>,
    symbols: &[CustomSymbol],
    lang: TextLang,
) -> String {
    if let Some(own) = own.filter(|t| !t.is_empty()) {
        return own.to_string();
    }
    let t = Textifier { symbols, lang };
    let text = match kind {
        ControlKind::Control => t.feature(description),
        ControlKind::Start | ControlKind::MapExchange => {
            let start = words("start", None).map(|w| t.text(w, "", ""));
            format!("{}: {}", start.unwrap_or_default(), t.feature(description))
        }
        _ => String::new(),
    };
    capitalized(&text)
}

/// The sentence for an instruction row: `symbol_id` as the row shows it, `distance` as printed ("160 m"), empty for
/// none. `None` for an unknown symbol. The texts of these symbols cannot be replaced by the event.
pub fn directive_text(symbol_id: &str, distance: &str, lang: TextLang) -> Option<String> {
    if symbol_id == "15.6" && lang == TextLang::De {
        return Some("Karte wenden".to_string());
    }
    let w = words(symbol_id, None)?;
    let distance = if distance.is_empty() {
        String::new()
    } else {
        format!("{distance} ")
    };
    Some(capitalized(&fill(
        w.best(lang, false, "", "").text,
        &[&distance],
    )))
}

/// The event's own text of symbol `id` in `lang` (singular), as the key of the sheet shows it; `None` when the event
/// has none in that language.
pub fn custom_symbol_text<'a>(
    symbols: &'a [CustomSymbol],
    id: &str,
    lang: TextLang,
) -> Option<&'a str> {
    custom(symbols, id, lang).map(|c| best(own_words(c), lang.code(), false, "", "").text)
}

/// One text of a symbol with its grammar, from the embedded file or from the event.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Word<'a> {
    pub lang: &'a str,
    pub plural: bool,
    pub gender: &'a str,
    pub case: &'a str,
    pub modified_case: &'a str,
    pub text: &'a str,
}

/// Purple Pen's `FindBestText`: the first word with the least mismatch in language (English is the best other
/// one), number, gender and case. An empty gender or case asks for none in particular.
pub(super) fn best<'a>(
    all: impl Iterator<Item = Word<'a>>,
    lang: &str,
    plural: bool,
    gender: &str,
    case: &str,
) -> Word<'a> {
    all.min_by_key(|w| {
        let lang = match w.lang {
            l if l == lang => 0,
            "en" => 50,
            _ => 100,
        };
        let case = match case {
            "" => u32::from(!w.case.is_empty()),
            c if c != w.case => 3,
            _ => 0,
        };
        lang + if w.plural == plural { 0 } else { 10 }
            + if gender.is_empty() || w.gender == gender {
                0
            } else {
                5
            }
            + case
    })
    .unwrap_or_default()
}

/// The event's texts of symbol `id`, if one is in `lang`. The last entry of an id counts, as in Purple Pen.
fn custom<'a>(symbols: &'a [CustomSymbol], id: &str, lang: TextLang) -> Option<&'a CustomSymbol> {
    symbols
        .iter()
        .rev()
        .find(|c| c.iof_ref == id)
        .filter(|c| c.texts.iter().any(|t| t.lang == lang.code()))
}

fn own_words(c: &CustomSymbol) -> impl Iterator<Item = Word<'_>> {
    c.texts.iter().map(|t| Word {
        lang: &t.lang,
        plural: t.plural,
        gender: &t.gender,
        case: &t.case,
        modified_case: &t.modified_case,
        text: &t.text,
    })
}

/// `pattern` with `{0}`, `{1}` … replaced by `args`, once and from left to right, so that a brace in an argument stays
/// text. Any other brace stays as written. The result ends after [`MAX_SENTENCE_LEN`] bytes.
fn fill(pattern: &str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = pattern;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        // An index has few digits, so a text full of open braces is not searched to its end for each.
        let arg = rest
            .bytes()
            .take(8)
            .position(|b| b == b'}')
            .and_then(|end| Some((end, args.get(rest[1..end].parse::<usize>().ok()?)?)));
        match arg {
            Some((end, arg)) => {
                out.push_str(arg);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
        if out.len() > MAX_SENTENCE_LEN {
            break;
        }
    }
    out.push_str(rest);
    if out.len() > MAX_SENTENCE_LEN {
        let end = (0..=MAX_SENTENCE_LEN).rfind(|&i| out.is_char_boundary(i));
        out.truncate(end.unwrap_or(0));
    }
    out
}

fn capitalized(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The symbols of the columns C to H the standard knows.
struct Columns {
    c: Option<&'static SymbolWords>,
    d: Option<&'static SymbolWords>,
    e: Option<&'static SymbolWords>,
    f: Option<&'static SymbolWords>,
    g: Option<&'static SymbolWords>,
    h: Option<&'static SymbolWords>,
}

impl Columns {
    fn new(d: &Description) -> Columns {
        let standard = Standard::from_description(&d.standard).unwrap_or(Standard::Iof2018);
        let at = |i: usize| {
            d.columns[i]
                .as_deref()
                .and_then(|id| words(id, Some(standard)))
        };
        Columns {
            c: at(0),
            d: at(1),
            e: at(2),
            f: at(3),
            g: at(4),
            h: at(5),
        }
    }

    /// Column E holds a second feature (a column D symbol), not a look.
    fn second(&self) -> Option<&'static SymbolWords> {
        self.e.filter(|e| e.kind == 'D')
    }

    fn look(&self) -> Option<&'static SymbolWords> {
        self.e.filter(|e| e.kind == 'E')
    }

    fn between(&self) -> Option<&'static SymbolWords> {
        self.g.filter(|g| is_between(g))
    }

    /// Column G without "between", which is part of the feature.
    fn place(&self) -> Option<&'static SymbolWords> {
        self.g.filter(|g| !is_between(g))
    }

    /// The form of a combination: for two features, or for two of a kind.
    fn combination(&self, symbol: &'static SymbolWords) -> &'static SymbolWords {
        let two = matches!((self.d, self.second()), (Some(d), Some(e)) if d.id != e.id);
        if two { symbol } else { single(symbol) }
    }
}

/// "Between", also when the file has its form for two features of a kind (Purple Pen itself cannot print that one).
fn is_between(g: &SymbolWords) -> bool {
    matches!(g.id.as_str(), "11.15" | "11.15single")
}

/// The form of a combination for two features of a kind.
fn single(symbol: &'static SymbolWords) -> &'static SymbolWords {
    match symbol.id.as_str() {
        "10.1" | "10.2" | "11.15" => words(&format!("{}single", symbol.id), None).unwrap_or(symbol),
        _ => symbol,
    }
}

/// A feature as the sentence has it so far.
struct Feature {
    one: String,
    many: String,
    gender: String,
}

struct Textifier<'a> {
    symbols: &'a [CustomSymbol],
    lang: TextLang,
}

impl Textifier<'_> {
    /// The best word for a symbol: the event's own, else the built-in one.
    fn word(&self, w: &'static SymbolWords, plural: bool, gender: &str, case: &str) -> Word<'_> {
        match custom(self.symbols, &w.id, self.lang) {
            Some(c) => best(own_words(c), self.lang.code(), plural, gender, case),
            None => w.best(self.lang, plural, gender, case),
        }
    }

    fn text(&self, w: &'static SymbolWords, gender: &str, case: &str) -> &str {
        self.word(w, false, gender, case).text
    }

    /// `CreateTextForNormalControl`.
    fn feature(&self, description: Option<&Description>) -> String {
        let Some(description) = description else {
            return String::new();
        };
        let col = Columns::new(description);
        let size = description
            .column_f_text
            .as_deref()
            .filter(|t| !t.is_empty())
            .map(|t| self.size(t, &col));
        let case = self.case(&col, size.as_ref().and_then(|s| s.1));
        let (mut text, gender) = self.main(&col, &case);
        if let Some((size, _)) = size {
            text = format!("{text}, {size}");
        }
        for w in [col.c, col.place()].into_iter().flatten() {
            text = fill(self.text(w, &gender, ""), &[&text]);
        }
        if let Some(h) = col.h {
            text = format!("{text} ({})", self.text(h, "", ""));
        }
        text
    }

    /// `GetMainFeatureText`: the feature with its look and its combinations, and its gender.
    fn main(&self, col: &Columns, case: &str) -> (String, String) {
        let Some(d) = col.d else {
            return Default::default();
        };
        let mut main = Feature {
            one: self.text(d, "", case).to_string(),
            many: self.word(d, true, "", case).text.to_string(),
            gender: self.word(d, false, "", "").gender.to_string(),
        };
        let mut second = col
            .second()
            .map(|e| self.text(e, "", case).to_string())
            .filter(|t| *t != main.one);
        if let Some(e) = col.look() {
            main.one = fill(self.text(e, &main.gender, ""), &[&main.one]);
            main.many = fill(self.word(e, true, &main.gender, "").text, &[&main.many]);
        }
        let mut combined = false;
        for w in [col.f, col.between()].into_iter().flatten() {
            main = self.combine(w, &main, second.take().as_deref());
            combined = true;
        }
        if !combined
            && let Some(second) = second
            && let Some(and) = words("basic_combo", None)
        {
            main = self.combine(and, &main, Some(&second));
        }
        (main.one, main.gender)
    }

    /// `CombineSymbols`: a crossing, junction or "between" of `main` and `second`, or of two of `main`. The event cannot
    /// replace the texts of these symbols.
    fn combine(&self, w: &'static SymbolWords, main: &Feature, second: Option<&str>) -> Feature {
        let (w, other) = match second {
            Some(second) => (w, second),
            None => (single(w), main.many.as_str()),
        };
        let args = [main.one.as_str(), other];
        Feature {
            one: fill(w.best(self.lang, false, "", "").text, &args),
            many: fill(w.best(self.lang, true, "", "").text, &args),
            gender: w.best(self.lang, false, "", "").gender.to_string(),
        }
    }

    /// `GetNounCase`: the grammatical case the modifiers ask of the feature; the innermost one that asks wins.
    fn case(&self, col: &Columns, size: Option<&'static SymbolWords>) -> String {
        let combination = |w: &'static SymbolWords| col.combination(w);
        let crossing = col.f.filter(|f| matches!(f.id.as_str(), "10.1" | "10.2"));
        [
            col.look(),
            crossing.map(combination),
            col.between().map(combination),
            size,
            col.c,
            col.place(),
            col.h,
        ]
        .into_iter()
        .flatten()
        .map(|w| self.word(w, false, "", "").modified_case)
        .find(|c| !c.is_empty())
        .unwrap_or_default()
        .to_string()
    }

    /// `GetTextFromColumnF`: the size in words, and the symbol whose text it uses.
    fn size(&self, text: &str, col: &Columns) -> (String, Option<&'static SymbolWords>) {
        if text.matches(['|', '/', 'x']).count() >= MAX_SIZES {
            return (text.to_string(), None);
        }
        let gender = |w: Option<&'static SymbolWords>| {
            w.map_or("", |w| self.word(w, false, "", "").gender)
                .to_string()
        };
        let first = Sized {
            deep: col.d.is_some_and(|d| d.size_is_depth),
            gender: gender(col.d),
        };
        let second = Sized {
            deep: col.second().map_or(first.deep, |e| e.size_is_depth),
            gender: gender(col.second()),
        };
        self.size_text(text, true, &first, &second)
    }

    /// `GetTextFromSize`: "2x4" is "2m by 4m", "5.0m" is "5m high". `|` binds loosest, then `/`, then `x`. A text in
    /// another form stays as written, but for an `m` at its end, which goes as in Purple Pen ("Baum" gives "Bau").
    fn size_text(
        &self,
        size: &str,
        high: bool,
        first: &Sized,
        second: &Sized,
    ) -> (String, Option<&'static SymbolWords>) {
        let parts = [
            ('|', "9.4"),
            ('/', if first.deep { "9.3deep" } else { "9.3high" }),
            ('x', "9.2"),
        ]
        .into_iter()
        .find_map(|(c, id)| Some((c, id, size.split_once(c)?)));
        let Some((separator, id, (a, b))) = parts else {
            return self.length(size, high, first);
        };
        let loose = separator == '|';
        let (a, by) = self.size_text(a, high && loose, first, first);
        let (b, _) = self.size_text(b, high && loose, second, second);
        let Some(w) = words(id, None).filter(|_| !a.is_empty() && !b.is_empty()) else {
            return (size.to_string(), None);
        };
        let text = fill(w.best(self.lang, false, &first.gender, "").text, &[&a, &b]);
        (text, if loose { by } else { Some(w) })
    }

    /// One length, with "high" or "deep" when asked for.
    fn length(&self, size: &str, high: bool, of: &Sized) -> (String, Option<&'static SymbolWords>) {
        let number = size.trim();
        let number = number.strip_suffix('m').unwrap_or(number).trim();
        let is_number = number.len() <= MAX_NUMBER_LEN
            && number.bytes().any(|b| b.is_ascii_digit())
            && number
                .bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b','));
        let value = is_number
            .then(|| number.replace(',', ".").parse::<f64>().ok())
            .flatten();
        let Some(value) = value else {
            return (number.to_string(), None);
        };
        let text = match self.lang {
            TextLang::De => format!("{value}m").replace('.', ","),
            TextLang::En => format!("{value}m"),
        };
        let symbol = words(if of.deep { "9.1deep" } else { "9.1high" }, None).filter(|_| high);
        match symbol {
            Some(w) => {
                let pattern = w.best(self.lang, false, &of.gender, "").text;
                (fill(pattern, &[&text]), Some(w))
            }
            None => (text, None),
        }
    }
}

/// What a size is said of: a pit is deep, a boulder high.
struct Sized {
    deep: bool,
    gender: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extras::SymbolText;

    /// Columns C to H with `-` for an empty one, and the text of column F.
    fn d(columns: &str, f: &str) -> Description {
        let mut c = columns
            .split(' ')
            .map(|s| (s != "-").then(|| s.to_string()));
        Description {
            columns: std::array::from_fn(|_| c.next().flatten()),
            standard: "2004".into(),
            column_f_text: (!f.is_empty()).then(|| f.to_string()),
        }
    }

    fn own(id: &str, texts: &[(&str, bool, &str)]) -> CustomSymbol {
        CustomSymbol {
            iof_ref: id.into(),
            show_key: false,
            texts: texts
                .iter()
                .map(|(lang, plural, text)| SymbolText {
                    lang: (*lang).into(),
                    plural: *plural,
                    gender: String::new(),
                    case: String::new(),
                    modified_case: String::new(),
                    text: (*text).into(),
                })
                .collect(),
        }
    }

    /// The own symbol texts of Purple Pen's test event `sampleevent1`, without its invented language.
    fn sample() -> Vec<CustomSymbol> {
        vec![
            own("6.1", &[("en", false, "man-made object")]),
            own("6.2", &[("en", false, "slide"), ("en", true, "slides")]),
            own("5.6", &[("en", false, "light pole")]),
            own("12.1", &[("en", false, "medical")]),
            own("8.7", &[("en", false, "wet {0}")]),
            own("1.10", &[("xx", false, "itty-bitty hill")]),
        ]
    }

    fn en(columns: &str, f: &str) -> String {
        let d = d(columns, f);
        control_text(
            ControlKind::Control,
            Some(&d),
            None,
            &sample(),
            TextLang::En,
        )
    }

    fn de(columns: &str, f: &str) -> String {
        let d = d(columns, f);
        control_text(ControlKind::Control, Some(&d), None, &[], TextLang::De)
    }

    /// Own texts that repeat their placeholder and nest: the sentence stays small, and a cut keeps whole letters.
    #[test]
    fn nested_placeholders_cannot_grow_without_limit() {
        let many = "ü{0}".repeat(2_500);
        let symbols = ["5.2", "8.4", "0.1N", "11.1N"].map(|id| own(id, &[("en", false, &many)]));
        let d = d("0.1N 5.2 8.4 - 11.1N -", "");
        let t = control_text(ControlKind::Control, Some(&d), None, &symbols, TextLang::En);
        assert!(
            t.len() > 1_000 && t.len() <= MAX_SENTENCE_LEN,
            "{}",
            t.len()
        );
        assert_eq!(fill(&"{".repeat(9), &["x"]), "{".repeat(9));
    }

    /// The expectations of Purple Pen's `TextifierTests.cs` at the commit above, for the controls of its event.
    #[test]
    fn english_sentences_match_purple_pens_tests() {
        for (columns, f, text) in [
            ("0.3 2.4 - - - -", "2m", "Upper boulder, 2m high"),
            ("- 1.14 8.4 - - -", "3.0", "Overgrown pit, 3m deep"),
            ("- 1.14 - - 11.1S -", "", "S side of pit"),
            ("- 1.3 - - - -", "4", "Reentrant, 4m deep"),
            ("0.2SE 3.2 8.4 - 11.2E -", "", "E edge of SE overgrown pond"),
            ("- 2.7 - - - 12.4", "6x7", "Stony ground, 6m by 7m (manned)"),
            ("0.1S - 8.5 - - -", "", "S "),
            ("- - - - - -", "", ""),
            ("- 5.11 5.20 - 11.15 -", "", "Between building and statue"),
            (
                "- 3.7 3.7 - 11.15 -",
                "4x4|5x6",
                "Between marshes, 4m by 4m and 5m by 6m",
            ),
            ("- 5.2 5.2 10.1 11.15 -", "", "Between path crossings"),
            (
                "- 2.4 - - 11.15 -",
                "0.5/2.5",
                "Between boulders, 0.5m to 2.5m high",
            ),
            (
                "0.1N 5.5 5.2 10.1 11.1N 12.3",
                "",
                "N side of N power line and path crossing (radio)",
            ),
            ("- 1.8 1.8 10.2 - -", "", "Small gully junction"),
            (
                "- 5.1 5.5 10.1 11.1N -",
                "",
                "N side of road and power line crossing",
            ),
            ("0.1N 5.2 - 10.2 - -", "", "N path junction"),
            ("- 1.10 2.4 - - -", "", "Knoll and boulder"),
            ("- 6.1 8.7 - - -", "", "Wet man-made object"),
            ("- 6.2 - - - 12.1", "", "Slide (medical)"),
            ("- 5.6 - - 11.1S -", "", "S side of light pole"),
            ("- 6.2 - - 11.15 -", "", "Between slides"),
        ] {
            assert_eq!(en(columns, f), text, "{columns} {f}");
        }
    }

    #[test]
    fn german_sentences_agree_in_gender_and_number() {
        for (columns, f, text) in [
            // Stein is masculine, Kuppe feminine, Loch neuter.
            ("0.3 2.4 - - - -", "", "Oberer Stein"),
            ("0.3 1.10 - - - -", "", "Obere Kuppe"),
            ("0.3 1.14 - - - -", "", "Oberes Loch"),
            ("- 2.4 - - 11.1N -", "", "Stein, N-Seite"),
            ("- 2.4 - - 11.15 -", "", "Zwischen den Steinen"),
            ("- 2.4 1.10 - 11.15 -", "", "Zwischen Stein und Kuppe"),
            ("- 2.4 - - - -", "1.5", "Stein, 1,5m Höhe"),
            ("- 1.14 - - - -", "0,5", "Loch, 0,5m Tiefe"),
            ("- 2.4 - - - -", "2x3", "Stein, 2m mal 3m"),
        ] {
            assert_eq!(de(columns, f), text, "{columns} {f}");
        }
    }

    #[test]
    fn sizes_are_read_as_purple_pen_reads_them() {
        let t = Textifier {
            symbols: &[],
            lang: TextLang::En,
        };
        let of = |deep| Sized {
            deep,
            gender: String::new(),
        };
        for (size, first, second, text) in [
            ("5 m", true, true, "5m deep"),
            ("5.0m ", false, false, "5m high"),
            (".6 ", false, false, "0.6m high"),
            ("4.0x3.0", false, false, "4m by 3m"),
            ("0.5m/3m", true, true, "0.5m to 3m deep"),
            ("0.5|3", true, false, "0.5m deep and 3m high"),
            ("0,5|3.2", true, true, "0.5m deep and 3.2m deep"),
            ("2x3|5x7", false, false, "2m by 3m and 5m by 7m"),
            ("small", false, false, "small"),
            ("2x", false, false, "2x"),
            ("1.2.3", false, false, "1.2.3"),
            (
                "999999999999999999999",
                false,
                false,
                "999999999999999999999",
            ),
        ] {
            assert_eq!(t.size_text(size, true, &of(first), &of(second)).0, text);
        }
        assert_eq!(en("- 2.4 - - - -", &"1x".repeat(5000)).len(), 10_009);
    }

    #[test]
    fn an_own_text_replaces_the_sentence_and_a_start_says_so() {
        let bare = d("- 2.8 8.5 - - -", "");
        let text = |kind, own| control_text(kind, Some(&bare), own, &[], TextLang::En);
        assert_eq!(
            text(ControlKind::Control, Some("very marshy spot")),
            "very marshy spot"
        );
        assert_eq!(text(ControlKind::Control, Some("")), "Open bare rock");
        assert_eq!(text(ControlKind::Start, None), "Start: open bare rock");
        assert_eq!(
            text(ControlKind::MapExchange, None),
            "Start: open bare rock"
        );
        assert_eq!(text(ControlKind::Finish, None), "");
        assert_eq!(
            control_text(ControlKind::Control, None, None, &[], TextLang::En),
            ""
        );
    }

    #[test]
    fn directives_carry_their_distance() {
        let en = |id, m| directive_text(id, m, TextLang::En);
        let is = |t: &str| Some(t.to_string());
        assert_eq!(en("14.2", "160 m"), is("Navigate 160 m to finish funnel"));
        assert_eq!(en("14.2", ""), is("Navigate to finish funnel"));
        assert_eq!(en("13.3", "160 m"), is("Mandatory crossing point"));
        assert_eq!(
            en("13.2", "230 m"),
            is("Follow tapes 230 m between controls")
        );
        assert_eq!(en("99.9", ""), None);
        assert_eq!(directive_text("14.3", "", TextLang::De), is("Zum Ziel"));
        assert_eq!(directive_text("15.6", "", TextLang::De), is("Karte wenden"));
        assert_eq!(en("15.6", ""), is("Flip map over"));
    }

    #[test]
    fn braces_in_own_texts_are_text() {
        for (pattern, text) in [
            ("{7}", "{7}"),
            ("{", "{"),
            ("{0", "{0"),
            ("}{x}", "}{x}"),
            ("a {0} b {0}", "A path b path"),
        ] {
            let symbols = [own("8.4", &[("en", false, pattern)])];
            let d = d("- 5.2 8.4 - - -", "");
            let s = control_text(ControlKind::Control, Some(&d), None, &symbols, TextLang::En);
            assert_eq!(s, text);
        }
        // The placeholder of one text is not filled by the next pattern.
        let symbols = [own("5.2", &[("en", false, "{0} {1}")])];
        let d = d("0.1N 5.2 - - - -", "");
        let s = control_text(ControlKind::Control, Some(&d), None, &symbols, TextLang::En);
        assert_eq!(s, "N {0} {1}");
    }

    #[test]
    fn an_own_text_counts_only_in_the_language_of_the_sheet() {
        let symbols = [own("5.2", &[("en", false, "trail")])];
        let text = |lang| custom_symbol_text(&symbols, "5.2", lang);
        assert_eq!(text(TextLang::En), Some("trail"));
        assert_eq!(text(TextLang::De), None);
        assert_eq!(custom_symbol_text(&symbols, "5.3", TextLang::En), None);
        // Case and gender of an own text rule the words around it.
        let mut dative = own("11.1N", &[("de", false, "am {0}")]);
        dative.texts[0].modified_case = "dativ".into();
        let mut path = own("5.2", &[("de", false, "Pfad"), ("de", false, "Pfade")]);
        path.texts[1].case = "dativ".into();
        path.texts[0].gender = "neutrum".into();
        let d = d("0.3 5.2 - - 11.1N -", "");
        let s = control_text(
            ControlKind::Control,
            Some(&d),
            None,
            &[dative, path],
            TextLang::De,
        );
        assert_eq!(s, "Am oberes Pfade");
    }

    /// No combination of symbols panics or gives an empty text for a feature.
    #[test]
    fn every_feature_has_a_sentence_in_both_languages() {
        for standard in [Standard::Iof2004, Standard::Iof2018] {
            let of = |kind| {
                super::super::ids(standard)
                    .filter(move |id| super::super::symbol_kind(id, standard) == Some(kind))
            };
            for id in of('D') {
                for g in std::iter::once("-").chain(of('G')) {
                    let mut d = d(&format!("0.3 {id} 8.4 - {g} 12.1"), "1");
                    d.standard = if standard == Standard::Iof2004 {
                        "2004"
                    } else {
                        "2018"
                    }
                    .into();
                    for lang in [TextLang::De, TextLang::En] {
                        let s = control_text(ControlKind::Control, Some(&d), None, &[], lang);
                        assert!(s.len() > 5 && !s.contains('{'), "{id} {g}: {s}");
                    }
                }
            }
        }
    }
}
