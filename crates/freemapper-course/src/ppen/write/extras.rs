// SPDX-License-Identifier: AGPL-3.0-or-later

//! The elements of a `.ppen` that [`PpenExtras`](crate::extras::PpenExtras) describes, built the way Purple Pen
//! writes them (`EventDB.cs`), for the scratch writer and the patch alike. The builders refuse what Purple
//! Pen reads differently from what was asked: a value outside the ones it knows, text it cannot hold.

use super::out::{Body, Element, num, text_ok};
use super::{PpenWriteError, children, el};
use crate::extras::{
    Appearance, CustomSymbol, EventExtras, MAX_EXTRA_TEXT_CHARS, MAX_SYMBOL_TEXTS, PpenExtras,
    PunchCard, PurpleBlend, SymbolText,
};
use crate::model::ItemScaling;

/// The attributes of one element, in Purple Pen's write order.
pub(super) type Attrs = Vec<(&'static str, String)>;

fn invalid<T>(m: impl Into<String>) -> Result<T, PpenWriteError> {
    Err(PpenWriteError::Invalid(m.into()))
}

fn flag(v: bool) -> String {
    v.to_string()
}

/// A non-negative finite number as `f32` text.
fn size(v: f64, what: &str) -> Result<String, PpenWriteError> {
    if v < 0.0 {
        return invalid(format!("{what} is negative: {v}"));
    }
    num(v, what)
}

/// The name Purple Pen stores for an item scaling (`course-appearance/@scale-sizes`).
pub(super) fn scaling_name(s: ItemScaling) -> &'static str {
    match s {
        ItemScaling::None => "None",
        ItemScaling::RelativeToMap => "RelativeToMap",
        ItemScaling::RelativeTo15000 => "RelativeTo15000",
    }
}

/// The attributes of `course-appearance` that `a` sets, and the attributes of the same element that a patch
/// takes out because `a` makes them meaningless (the style and layer of a blend that is off).
pub(super) fn appearance_attrs(
    a: &Appearance,
) -> Result<(Attrs, &'static [&'static str]), PpenWriteError> {
    let mut v: Attrs = Vec::new();
    let mut put = |name: &'static str, value: Option<String>| {
        if let Some(value) = value {
            v.push((name, value));
        }
    };
    let opt = |x: Option<f64>, what: &str| x.map(|x| size(x, what)).transpose();
    put(
        "control-circle-size-ratio",
        opt(a.circle_size_ratio, "the circle size ratio")?,
    );
    put(
        "line-width-ratio",
        opt(a.line_width_ratio, "the line width ratio")?,
    );
    put(
        "center-dot-diameter",
        opt(a.center_dot_mm, "the centre dot diameter")?,
    );
    put(
        "number-size-ratio",
        opt(a.number_size_ratio, "the number size ratio")?,
    );
    if let Some(s) = a.scale_sizes {
        put("scale-sizes", Some(scaling_name(s).into()));
        // Purple Pen writes it with every file: the gaps are keyed by the scale of the scaling.
        put("scale-sizes-circle-gaps", Some("true".into()));
    }
    put("number-bold", a.number_bold.map(flag));
    if let Some(f) = &a.number_font {
        if !matches!(f.as_str(), "Roboto" | "Arial") {
            return invalid(format!(
                "the number font {f:?} is none of Roboto and Arial, the two Purple Pen knows"
            ));
        }
        put("number-font", Some(f.clone()));
    }
    put(
        "number-outline-width",
        opt(a.number_outline_mm, "the number outline width")?,
    );
    put(
        "auto-leg-gap-size",
        opt(a.auto_leg_gap_mm, "the automatic leg gap size")?,
    );
    let mut drops: &'static [&'static str] = &[];
    match a.blend {
        None => {}
        Some(PurpleBlend::Off) => {
            put("blend-purple", Some("false".into()));
            drops = &["blend-style", "lower-purple-layer"];
        }
        Some(PurpleBlend::Blend) => {
            put("blend-purple", Some("true".into()));
            put("blend-style", Some("blend".into()));
            drops = &["lower-purple-layer"];
        }
        Some(PurpleBlend::Layer { map_layer }) => {
            put("blend-purple", Some("true".into()));
            put("blend-style", Some("layer".into()));
            put("lower-purple-layer", Some(map_layer.to_string()));
        }
    }
    if let Some(c) = a.purple_cmyk {
        if !c.iter().all(|v| (0.0..=1.0).contains(v)) {
            return invalid("the purple of the overprint has a CMYK value outside 0 to 1");
        }
        for (name, value) in [
            "purple-cyan",
            "purple-magenta",
            "purple-yellow",
            "purple-black",
        ]
        .into_iter()
        .zip(c)
        {
            put(name, Some(num(value, "the purple of the overprint")?));
        }
    }
    Ok((v, drops))
}

/// The attributes of `descriptions`: the language (`lang`, required by Purple Pen) and the colour.
pub(super) fn descriptions_attrs(
    lang: Option<&str>,
    purple: Option<bool>,
) -> Result<Attrs, PpenWriteError> {
    let mut v: Attrs = Vec::new();
    if let Some(l) = lang {
        // Purple Pen reads an empty `lang` as a missing one and refuses the file.
        if l.trim().is_empty() {
            return invalid("the description language is empty");
        }
        text_ok(l, "description language")?;
        v.push(("lang", l.to_string()));
    }
    if let Some(p) = purple {
        v.push(("color", if p { "purple" } else { "black" }.into()));
    }
    Ok(v)
}

/// The attributes of `punch-card` that `c` sets.
pub(super) fn punch_card_attrs(c: &PunchCard) -> Attrs {
    let mut v: Attrs = Vec::new();
    if let Some(r) = c.rows {
        v.push(("rows", r.to_string()));
    }
    if let Some(r) = c.columns {
        v.push(("columns", r.to_string()));
    }
    if let Some(b) = c.left_to_right {
        v.push(("left-to-right", flag(b)));
    }
    if let Some(b) = c.top_to_bottom {
        v.push(("top-to-bottom", flag(b)));
    }
    v
}

/// `<custom-symbol-text>` with its `<text>` children.
pub(super) fn symbol_element(s: &CustomSymbol) -> Result<Element, PpenWriteError> {
    if s.iof_ref.trim().is_empty() {
        return invalid("a custom symbol text names no symbol");
    }
    text_ok(&s.iof_ref, "custom symbol")?;
    let kids = s
        .texts
        .iter()
        .map(|t| symbol_text_element(&s.iof_ref, t))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(el(
        "custom-symbol-text",
        vec![
            ("iof-2004-ref", s.iof_ref.clone()),
            ("show-key", flag(s.show_key)),
        ],
        if kids.is_empty() {
            Body::Empty
        } else {
            children(kids)
        },
    ))
}

/// One `<text>` of the custom symbol `iof_ref`.
pub(super) fn symbol_text_element(
    iof_ref: &str,
    t: &SymbolText,
) -> Result<Element, PpenWriteError> {
    if t.lang.trim().is_empty() {
        return invalid(format!(
            "a text of the symbol {iof_ref} has no language; Purple Pen refuses it"
        ));
    }
    for (v, what) in [
        (&t.lang, "symbol text language"),
        (&t.gender, "symbol text gender"),
        (&t.case, "symbol text case"),
        (&t.modified_case, "symbol text modified case"),
    ] {
        text_ok(v, what)?;
    }
    let mut attrs = vec![("lang", t.lang.clone())];
    if t.plural {
        attrs.push(("plural", "true".into()));
    }
    for (name, v) in [
        ("gender", &t.gender),
        ("case", &t.case),
        ("modified-case", &t.modified_case),
    ] {
        if !v.is_empty() {
            attrs.push((name, v.clone()));
        }
    }
    owned_text_el(
        "text",
        attrs,
        &t.text,
        &format!("a text of the symbol {iof_ref}"),
    )
}

/// A text element with attributes, its text checked against the limits of the reader.
fn owned_text_el(
    name: &'static str,
    attrs: Attrs,
    text: &str,
    what: &str,
) -> Result<Element, PpenWriteError> {
    limit_text(text, what)?;
    text_ok(text, what)?;
    Ok(el(name, attrs, Body::Text(text.to_string())))
}

/// Refuses a text the reader would refuse.
pub(super) fn limit_text(text: &str, what: &str) -> Result<(), PpenWriteError> {
    if text.chars().count() > MAX_EXTRA_TEXT_CHARS {
        return Err(PpenWriteError::Limit(format!(
            "{what} is longer than {MAX_EXTRA_TEXT_CHARS} characters"
        )));
    }
    Ok(())
}

/// What the writer needs to know about the event-level extras before it builds anything: limits and values
/// that Purple Pen would refuse.
pub(super) fn check_event_extras(e: &EventExtras) -> Result<(), PpenWriteError> {
    if let Some(a) = &e.appearance {
        appearance_attrs(a)?;
    }
    if let Some(l) = &e.description_lang {
        descriptions_attrs(Some(l), None)?;
    }
    if let Some(s) = &e.description_standard
        && !matches!(s.as_str(), "2004" | "2018")
    {
        return invalid(format!(
            "the description standard {s:?} is none of 2004 and 2018, the two Purple Pen knows"
        ));
    }
    if let Some(list) = &e.symbol_texts {
        let n = list.len() + list.iter().map(|s| s.texts.len()).sum::<usize>();
        if n > MAX_SYMBOL_TEXTS {
            return Err(PpenWriteError::Limit(format!(
                "more than {MAX_SYMBOL_TEXTS} custom symbol texts"
            )));
        }
        for s in list {
            symbol_element(s)?;
        }
    }
    Ok(())
}

/// Checks the extras against the event they belong to: the event settings, and that every key names an object
/// of the event.
pub(super) fn check_extras(
    x: &PpenExtras,
    ev: &crate::model::RawEvent,
) -> Result<(), PpenWriteError> {
    check_event_extras(&x.event)?;
    if let Some(&i) = x.controls.keys().find(|i| **i >= ev.controls.len()) {
        return invalid(format!(
            "the extras name control {i}, the event has {}",
            ev.controls.len()
        ));
    }
    for &(c, s) in x.stops.keys() {
        if ev
            .courses
            .get(c)
            .is_none_or(|course| s >= course.stops.len())
        {
            return invalid(format!(
                "the extras name stop {s} of course {c}, which the event does not have"
            ));
        }
    }
    Ok(())
}
