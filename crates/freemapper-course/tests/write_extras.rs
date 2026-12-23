// SPDX-License-Identifier: AGPL-3.0-or-later

//! `write_ppen_full` and `write_ppen_patch_full`: the event settings, the texts and the punch patterns of a
//! `.ppen` written from scratch and patched into a file (core ADR 0060). The strict check of what Purple Pen
//! loads is in `purple_pen_strict.rs`.

use freemapper_course::extras::{
    Appearance, CustomSymbol, EventExtras, PpenExtras, PunchCard, PurpleBlend, SymbolText,
};
use freemapper_course::{
    DescriptionStandard, ItemScaling, LineEnding, MapStandard, PatchOptions, PpenMap,
    PpenWriteError, RawEvent, ScratchOptions, SpecialStyles, read_ppen, read_ppen_full,
    write_ppen_full, write_ppen_patch_full, write_ppen_patch_styled, write_ppen_styled,
};

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/tests/fixtures/courses/ppen/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    String::from_utf8(std::fs::read(path).unwrap()).unwrap()
}

fn options() -> ScratchOptions {
    ScratchOptions {
        map: PpenMap::None,
        map_standard: MapStandard::Isom2000,
        description_standard: DescriptionStandard::Iof2004,
        description_lang: "en".into(),
        line_ending: LineEnding::Lf,
    }
}

fn own_ids() -> PatchOptions {
    PatchOptions {
        ids_from_base: true,
        ..PatchOptions::default()
    }
}

fn lf(text: &str) -> String {
    text.replace("\r\n", "\n")
}

fn event_with(settings: EventExtras) -> PpenExtras {
    PpenExtras {
        event: settings,
        ..PpenExtras::default()
    }
}

fn full_appearance() -> Appearance {
    Appearance {
        circle_size_ratio: Some(1.2),
        line_width_ratio: Some(0.8),
        center_dot_mm: Some(0.5),
        number_size_ratio: Some(1.1),
        number_bold: Some(true),
        number_font: Some("Roboto".into()),
        number_outline_mm: Some(0.3),
        auto_leg_gap_mm: Some(3.5),
        scale_sizes: Some(ItemScaling::RelativeToMap),
        blend: Some(PurpleBlend::Layer { map_layer: 4 }),
        purple_cmyk: Some([0.1, 1.0, 0.9, 0.0]),
        descriptions_purple: Some(true),
        ocad_overprint: Some(true),
    }
}

fn symbols() -> Vec<CustomSymbol> {
    let text = |lang: &str, plural: bool, text: &str| SymbolText {
        lang: lang.into(),
        plural,
        gender: String::new(),
        case: String::new(),
        modified_case: String::new(),
        text: text.into(),
    };
    vec![
        CustomSymbol {
            iof_ref: "6.2".into(),
            show_key: true,
            texts: vec![
                text("en", false, "garden flamingo"),
                text("en", true, "special items"),
                SymbolText {
                    gender: "n".into(),
                    case: "dative".into(),
                    modified_case: "genitive".into(),
                    ..text("de", false, "Gartenflamingo")
                },
            ],
        },
        CustomSymbol {
            iof_ref: "5.2".into(),
            show_key: false,
            texts: vec![text("en", false, "fence & <post>\nsecond line")],
        },
    ]
}

fn settings() -> EventExtras {
    EventExtras {
        description_standard: Some("2004".into()),
        description_lang: Some("de".into()),
        appearance: Some(full_appearance()),
        punch_card: Some(PunchCard {
            rows: Some(2),
            columns: Some(6),
            left_to_right: Some(false),
            top_to_bottom: Some(true),
        }),
        symbol_texts: Some(symbols()),
    }
}

// --- From scratch ---------------------------------------------------------------------------------------

#[test]
fn scratch_writes_the_event_settings_and_reads_them_back() {
    let ev = read_ppen(fixture("lincoln-park.ppen").as_bytes()).unwrap();
    let w = write_ppen_full(
        &ev,
        &SpecialStyles::default(),
        &event_with(settings()),
        &options(),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let (back, _, extras) = read_ppen_full(w.text.as_bytes()).unwrap();
    assert_eq!(extras.event, settings());
    assert_eq!(back.source.item_scaling, Some(ItemScaling::RelativeToMap));
    let t = &w.text;
    // The order of Purple Pen's writer.
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s}\n{t}"));
    assert!(
        at("<standards") < at("<all-controls")
            && at("<all-controls") < at("<punch-card")
            && at("<punch-card") < at("<course-appearance")
            && at("<course-appearance") < at("<descriptions")
            && at("<descriptions") < at("<ocad")
            && at("<ocad") < at("<custom-symbol-text")
    );
    assert!(t.contains("scale-sizes=\"RelativeToMap\" scale-sizes-circle-gaps=\"true\""));
    assert!(
        t.contains("fence &amp; &lt;post&gt;\nsecond line</text>"),
        "{t}"
    );
    assert!(
        t.contains("<text lang=\"de\" gender=\"n\" case=\"dative\" modified-case=\"genitive\">")
    );
    // The standard and the language of the extras win over the options.
    assert!(
        t.contains("<descriptions lang=\"de\" color=\"purple\" />"),
        "{t}"
    );
}

#[test]
fn scratch_refuses_what_purple_pen_would_not_read() {
    let ev = read_ppen(fixture("lincoln-park.ppen").as_bytes()).unwrap();
    let write = |s: EventExtras| {
        write_ppen_full(&ev, &SpecialStyles::default(), &event_with(s), &options())
    };
    // A standard Purple Pen does not know, and one the descriptions of the controls are not in.
    for standard in ["2017", "2018", ""] {
        let r = write(EventExtras {
            description_standard: Some(standard.into()),
            ..EventExtras::default()
        });
        assert!(
            matches!(r, Err(PpenWriteError::Invalid(_))),
            "{standard}: {r:?}"
        );
    }
    let bad = |a: Appearance| {
        write(EventExtras {
            appearance: Some(a),
            ..EventExtras::default()
        })
    };
    for a in [
        Appearance {
            number_font: Some("Comic Sans".into()),
            ..Appearance::default()
        },
        Appearance {
            circle_size_ratio: Some(f64::NAN),
            ..Appearance::default()
        },
        Appearance {
            purple_cmyk: Some([0.0, 2.0, 0.0, 0.0]),
            ..Appearance::default()
        },
    ] {
        assert!(
            matches!(bad(a.clone()), Err(PpenWriteError::Invalid(_))),
            "{a:?}"
        );
    }
    let mut s = symbols();
    s[0].iof_ref = String::new();
    let r = write(EventExtras {
        symbol_texts: Some(s),
        ..EventExtras::default()
    });
    assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{r:?}");
    let mut s = symbols();
    s[0].texts[0].lang = String::new();
    let r = write(EventExtras {
        symbol_texts: Some(s),
        ..EventExtras::default()
    });
    assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{r:?}");
    let r = write(EventExtras {
        description_lang: Some("  ".into()),
        ..EventExtras::default()
    });
    assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{r:?}");
}

#[test]
fn empty_extras_write_the_same_bytes_as_today() {
    for name in ["lincoln-park.ppen", "sampleevent8.ppen", "extras.ppen"] {
        let base = fixture(name);
        let ev = read_ppen(base.as_bytes()).unwrap();
        let o = ScratchOptions {
            description_standard: if name == "lincoln-park.ppen" {
                DescriptionStandard::Iof2004
            } else {
                DescriptionStandard::Iof2018
            },
            ..options()
        };
        let styles = SpecialStyles::default();
        let none = PpenExtras::default();
        assert_eq!(
            write_ppen_styled(&ev, &styles, &o).unwrap(),
            write_ppen_full(&ev, &styles, &none, &o).unwrap(),
            "{name}"
        );
        let id = own_ids();
        assert_eq!(
            write_ppen_patch_styled(base.as_bytes(), &ev, &styles, &id).unwrap(),
            write_ppen_patch_full(base.as_bytes(), &ev, &styles, &none, &id).unwrap(),
            "{name}"
        );
        // A patch with extras that say nothing new keeps every byte.
        let (_, _, same) = read_ppen_full(base.as_bytes()).unwrap();
        let w = write_ppen_patch_full(
            base.as_bytes(),
            &ev,
            &styles,
            &PpenExtras {
                event: same.event,
                ..none
            },
            &id,
        )
        .unwrap();
        assert_eq!(w.text, base, "{name}");
    }
}

// --- Patch ------------------------------------------------------------------------------------------------

fn patch(base: &str, ev: &RawEvent, extras: &PpenExtras) -> String {
    write_ppen_patch_full(
        base.as_bytes(),
        ev,
        &SpecialStyles::default(),
        extras,
        &own_ids(),
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .text
}

/// The lines of `a` and `b` that differ, as (line of `a`, line of `b`).
fn changed_lines(a: &str, b: &str) -> Vec<(String, String)> {
    let (la, lb): (Vec<&str>, Vec<&str>) = (a.lines().collect(), b.lines().collect());
    assert_eq!(la.len(), lb.len(), "line count\n{a}\n---\n{b}");
    la.into_iter()
        .zip(lb)
        .filter(|(x, y)| x != y)
        .map(|(x, y)| (x.trim().to_string(), y.trim().to_string()))
        .collect()
}

#[test]
fn patch_keeps_unknown_appearance_attributes() {
    let base = fixture("extras.ppen").replace(
        "<course-appearance ",
        "<course-appearance future-flag=\"x\" ",
    );
    let ev = read_ppen(base.as_bytes()).unwrap();
    let extras = event_with(EventExtras {
        appearance: Some(Appearance {
            circle_size_ratio: Some(1.5),
            ..Appearance::default()
        }),
        ..EventExtras::default()
    });
    let out = patch(&base, &ev, &extras);
    let changed = changed_lines(&base, &out);
    assert_eq!(changed.len(), 1, "{changed:?}");
    let new = &changed[0].1;
    assert!(
        new.contains("future-flag=\"x\"") && new.contains("control-circle-size-ratio=\"1.5\""),
        "{new}"
    );
    assert!(!new.contains("1.2"), "{new}");
    // The rest of the attributes are where they were.
    assert_eq!(
        changed[0].0.replace(
            "control-circle-size-ratio=\"1.2\"",
            "control-circle-size-ratio=\"1.5\""
        ),
        *new
    );
}

#[test]
fn patch_replaces_only_the_changed_symbol_text() {
    let base = fixture("extras.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let (_, _, mut extras) = read_ppen_full(base.as_bytes()).unwrap();
    let mut list = extras.event.symbol_texts.take().unwrap();
    list[1].texts[0].text = "fence".into();
    extras.event.symbol_texts = Some(list.clone());
    let out = patch(
        &base,
        &ev,
        &PpenExtras {
            event: extras.event.clone(),
            ..PpenExtras::default()
        },
    );
    let changed = changed_lines(&base, &out);
    assert_eq!(
        changed,
        [(
            "<text lang=\"en\">fence &amp; &lt;post&gt;</text>".to_string(),
            "<text lang=\"en\">fence</text>".to_string()
        )]
    );
    let (_, _, back) = read_ppen_full(out.as_bytes()).unwrap();
    assert_eq!(back.event.symbol_texts, Some(list));
    // An empty list removes every symbol text; no list keeps them.
    let none = event_with(EventExtras {
        symbol_texts: Some(Vec::new()),
        ..EventExtras::default()
    });
    let out = patch(&base, &ev, &none);
    assert!(!out.contains("custom-symbol-text"), "{out}");
    let (_, _, back) = read_ppen_full(out.as_bytes()).unwrap();
    assert_eq!(back.event.symbol_texts, None);
    let kept = patch(&base, &ev, &PpenExtras::default());
    assert_eq!(kept, base);
}

#[test]
fn patch_adds_the_elements_the_file_lacks_in_purple_pens_order() {
    let base = fixture("lincoln-park.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let extras = event_with(EventExtras {
        appearance: Some(Appearance {
            descriptions_purple: Some(true),
            ocad_overprint: Some(false),
            ..Appearance::default()
        }),
        symbol_texts: Some(symbols()),
        ..EventExtras::default()
    });
    let out = patch(&base, &ev, &extras);
    let t = lf(&out);
    assert!(
        t.contains("<descriptions lang=\"en\" color=\"purple\" />"),
        "{t}"
    );
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s}\n{t}"));
    assert!(at("<descriptions") < at("<ocad overprint-colors=\"false\" />"));
    assert!(at("<ocad") < at("<custom-symbol-text iof-2004-ref=\"6.2\""));
    assert!(at("<custom-symbol-text iof-2004-ref=\"5.2\"") < at("</event>"));
    let (_, _, back) = read_ppen_full(out.as_bytes()).unwrap();
    assert_eq!(back.event.symbol_texts, Some(symbols()));
    assert_eq!(back.event.appearance.unwrap().ocad_overprint, Some(false));
}

#[test]
fn patch_with_new_item_scaling_rewrites_circle_gaps() {
    // The course draws at 1:4000 and the map is 1:5000: without scaling the gaps are keyed 4000, relative to
    // the map they are keyed 5000.
    let base = fixture("lincoln-park.ppen")
        .replace("<gaps scale=\"5000\">", "<gaps scale=\"4000\">")
        .replace(
            "<circle-gaps scale=\"5000\">",
            "<circle-gaps scale=\"4000\">",
        )
        .replace(
            "<options print-scale=\"5000\"",
            "<options print-scale=\"4000\"",
        );
    let ev = read_ppen(base.as_bytes()).unwrap();
    let has_gaps = ev.courses[0]
        .stops
        .iter()
        .any(|s| !s.circle_gaps.is_empty());
    assert!(has_gaps);
    let extras = event_with(EventExtras {
        appearance: Some(Appearance {
            scale_sizes: Some(ItemScaling::RelativeToMap),
            ..Appearance::default()
        }),
        ..EventExtras::default()
    });
    let out = patch(&base, &ev, &extras);
    assert!(out.contains("scale-sizes=\"RelativeToMap\""));
    assert!(out.contains("scale-sizes-circle-gaps=\"true\""));
    let back = read_ppen(out.as_bytes()).unwrap();
    assert_eq!(back.source.item_scaling, Some(ItemScaling::RelativeToMap));
    for (a, b) in ev.courses[0].stops.iter().zip(&back.courses[0].stops) {
        let f32s = |g: &[(f64, f64)]| -> Vec<(f32, f32)> {
            g.iter().map(|(x, y)| (*x as f32, *y as f32)).collect()
        };
        assert_eq!(f32s(&a.circle_gaps), f32s(&b.circle_gaps), "{}", a.control);
    }
    assert!(out.contains("<circle-gaps scale=\"5000\">"), "{out}");
    // Changing nothing leaves the gaps where they were.
    let same = patch(&base, &ev, &PpenExtras::default());
    assert_eq!(same, base);
}

#[test]
fn patch_with_the_same_item_scaling_does_not_add_the_gap_flag() {
    // An old file: scaling named, gaps keyed by the print scale, no `scale-sizes-circle-gaps`. Giving the
    // scaling back unchanged must not claim that the gaps are keyed by it.
    let base = fixture("lincoln-park.ppen").replace(
        "<course-appearance />",
        "<course-appearance scale-sizes=\"RelativeToMap\" />",
    );
    let ev = read_ppen(base.as_bytes()).unwrap();
    let extras = event_with(EventExtras {
        appearance: Some(Appearance {
            scale_sizes: Some(ItemScaling::RelativeToMap),
            ..Appearance::default()
        }),
        ..EventExtras::default()
    });
    let out = patch(&base, &ev, &extras);
    assert!(!out.contains("scale-sizes-circle-gaps"), "{out}");
    assert!(out.contains("scale-sizes=\"RelativeToMap\""));
}

#[test]
fn patch_refuses_a_new_item_scaling_that_would_lose_the_gaps_of_a_kept_course() {
    let base = fixture("lincoln-park.ppen")
        .replace("<gaps scale=\"5000\">", "<gaps scale=\"4000\">")
        .replace(
            "<circle-gaps scale=\"5000\">",
            "<circle-gaps scale=\"4000\">",
        )
        .replace(
            "<options print-scale=\"5000\"",
            "<options print-scale=\"4000\"",
        );
    let mut ev = read_ppen(base.as_bytes()).unwrap();
    // The event does not mention the course any more: the patch keeps it, with its gaps at the old key.
    ev.courses.clear();
    let extras = event_with(EventExtras {
        appearance: Some(Appearance {
            scale_sizes: Some(ItemScaling::RelativeToMap),
            ..Appearance::default()
        }),
        ..EventExtras::default()
    });
    let r = write_ppen_patch_full(
        base.as_bytes(),
        &ev,
        &SpecialStyles::default(),
        &extras,
        &own_ids(),
    );
    assert!(matches!(r, Err(PpenWriteError::Unsupported(_))), "{r:?}");
}

// --- Control and stop extras (A5) ------------------------------------------------------------------------

use freemapper_course::extras::{ControlExtras, MAX_EXTRA_TEXT_CHARS, PunchPattern, StopExtras};

fn pattern(rows: &[&str]) -> PunchPattern {
    PunchPattern {
        size: rows.len() as u8,
        dots: rows
            .iter()
            .flat_map(|r| r.chars().map(|c| c == '1'))
            .collect(),
    }
}

fn five() -> PunchPattern {
    pattern(&["10001", "01010", "00100", "01010", "10001"])
}

/// The control with `code`, from its `<control` to its `</control>`, in a file text.
fn element_of(text: &str, code: &str) -> String {
    let key = format!("<code>{code}</code>");
    let at = text.find(&key).unwrap_or_else(|| panic!("{key}\n{text}"));
    let start = text[..at].rfind("<control ").unwrap();
    let end = at + text[at..].find("</control>").unwrap() + "</control>".len();
    text[start..end].to_string()
}

fn lincoln() -> (String, RawEvent, usize, usize) {
    let base = fixture("lincoln-park.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let a = ev.controls.iter().position(|c| c.code == "31").unwrap();
    let b = ev.controls.iter().position(|c| c.code == "32").unwrap();
    (base, ev, a, b)
}

fn controls(list: Vec<(usize, ControlExtras)>) -> PpenExtras {
    PpenExtras {
        controls: list.into_iter().collect(),
        ..PpenExtras::default()
    }
}

#[test]
fn scratch_writes_punch_texts_and_lines() {
    let (_, ev, a, _) = lincoln();
    let x = PpenExtras {
        controls: [(
            a,
            ControlExtras {
                punch: Some(five()),
                description_text: Some("Look for the flamingo".into()),
                text_before: Some("Above".into()),
                text_after: Some("Below".into()),
                map_issue: None,
            },
        )]
        .into(),
        stops: [(
            (0, 1),
            StopExtras {
                text_before: Some("Take care".into()),
                text_after: None,
            },
        )]
        .into(),
        ..PpenExtras::default()
    };
    let w = write_ppen_full(&ev, &SpecialStyles::default(), &x, &options())
        .unwrap_or_else(|e| panic!("{e}"));
    let el = element_of(&w.text, "31");
    let order = [
        "<code>",
        "<location",
        "<description",
        "<punch-pattern size=\"5\">",
        "<description-text>",
        "<description-text-line location=\"before\">",
        "<description-text-line location=\"after\">",
    ];
    let mut last = 0;
    for key in order {
        let at = el.find(key).unwrap_or_else(|| panic!("{key}\n{el}"));
        assert!(at >= last, "{key} is out of order\n{el}");
        last = at;
    }
    // The rows each on a line of their own, the end tag at the start of its line.
    assert!(
        el.contains(
            "<punch-pattern size=\"5\">\n10001\n01010\n00100\n01010\n10001\n</punch-pattern>"
        ),
        "{el}"
    );
    let (_, _, back) = read_ppen_full(w.text.as_bytes()).unwrap();
    assert_eq!(back.controls, x.controls);
    assert_eq!(back.stops, x.stops);
    // With CRLF line ends the rows follow suit.
    let crlf = ScratchOptions {
        line_ending: LineEnding::Crlf,
        ..options()
    };
    let w = write_ppen_full(&ev, &SpecialStyles::default(), &x, &crlf).unwrap();
    assert!(
        w.text
            .contains("<punch-pattern size=\"5\">\r\n10001\r\n01010"),
        "{}",
        w.text
    );
    // The course-control: the line comes after `next`.
    let cc = &w.text[w.text.find("<course-control id=\"2\"").unwrap()..];
    let cc = &cc[..cc.find("</course-control>").unwrap()];
    assert!(
        cc.find("<next").unwrap()
            < cc.find("<description-text-line location=\"before\">Take care")
                .unwrap(),
        "{cc}"
    );
}

#[test]
fn patch_removes_a_text_line_named_by_an_entry() {
    let base = fixture("extras.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let start = ev.controls.iter().position(|c| c.code == "STA1").unwrap();
    let thirty_one = ev.controls.iter().position(|c| c.code == "31").unwrap();
    let (_, _, mut x) = read_ppen_full(base.as_bytes()).unwrap();
    x.event = EventExtras::default();
    // The start keeps its line before and loses the one after; the control loses its punch pattern; the
    // visit keeps the line after and loses the one before.
    x.controls.get_mut(&start).unwrap().text_after = None;
    x.controls.get_mut(&thirty_one).unwrap().punch = None;
    x.stops.get_mut(&(0, 2)).unwrap().text_before = None;
    let out = patch(&base, &ev, &x);
    assert!(out.contains("Start in the yard") && !out.contains("Follow the tape"));
    assert!(!out.contains("<punch-pattern"));
    assert!(out.contains("Two lines|apart") && !out.contains("Take care"));
    // Everything else is as it was.
    assert!(out.contains("Look for the flamingo") && out.contains("Run to the hall"));
    let (_, _, back) = read_ppen_full(out.as_bytes()).unwrap();
    assert_eq!(back.controls, x.controls);
    assert_eq!(back.stops, x.stops);
}

#[test]
fn patch_without_entry_keeps_the_lines() {
    let base = fixture("extras.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let other = ev.controls.iter().position(|c| c.code == "32").unwrap();
    // An entry for another control, and the event settings: the file's lines, texts and patterns stay.
    let mut x = controls(vec![(
        other,
        ControlExtras {
            punch: Some(pattern(&["010", "101", "010"])),
            ..ControlExtras::default()
        },
    )]);
    x.event.punch_card = Some(PunchCard {
        rows: Some(5),
        ..PunchCard::default()
    });
    let out = patch(&base, &ev, &x);
    for kept in [
        "Start in the yard",
        "Follow the tape",
        "Look for the flamingo",
        "Above",
        "Take care",
        "Two lines|apart",
        "Run to the hall",
        "10001\r\n01010",
    ] {
        assert!(out.contains(kept), "{kept}");
    }
    let (_, _, back) = read_ppen_full(out.as_bytes()).unwrap();
    let (_, _, was) = read_ppen_full(base.as_bytes()).unwrap();
    assert_eq!(back.stops, was.stops);
    for (i, c) in &was.controls {
        assert_eq!(&back.controls[i], c);
    }
    assert_eq!(back.controls[&other].punch, x.controls[&other].punch);
    // The new pattern has the style of the file: CRLF.
    assert!(
        out.contains("<punch-pattern size=\"3\">\r\n010\r\n101\r\n010\r\n</punch-pattern>"),
        "{out}"
    );
}

#[test]
fn patch_changes_one_dot_of_a_punch_pattern_only() {
    let base = fixture("sampleevent8.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let (_, _, mut x) = read_ppen_full(base.as_bytes()).unwrap();
    x.event = EventExtras::default();
    let i = ev.controls.iter().position(|c| c.code == "38").unwrap();
    x.controls.get_mut(&i).unwrap().punch.as_mut().unwrap().dots[0] = true;
    let out = patch(&base, &ev, &x);
    let changed = changed_lines(&base, &out);
    assert_eq!(changed, [("0100010".to_string(), "1100010".to_string())]);
    // The untouched extras keep the file byte for byte.
    let (_, _, same) = read_ppen_full(base.as_bytes()).unwrap();
    let kept = patch(
        &base,
        &ev,
        &PpenExtras {
            event: EventExtras::default(),
            ..same
        },
    );
    assert_eq!(kept, base);
}

#[test]
fn markup_characters_and_line_breaks_round_trip() {
    let (base, ev, a, _) = lincoln();
    let tricky = "a < b & c > d \"q\" ]]> <![CDATA[x]]>\nsecond line\r\nthird\ttab ü€";
    let long = "x".repeat(MAX_EXTRA_TEXT_CHARS);
    let x = PpenExtras {
        controls: [(
            a,
            ControlExtras {
                description_text: Some(tricky.into()),
                text_before: Some(long.clone()),
                text_after: Some("  padded  ".into()),
                ..ControlExtras::default()
            },
        )]
        .into(),
        stops: [(
            (0, 1),
            StopExtras {
                text_before: Some(tricky.into()),
                text_after: Some(long),
            },
        )]
        .into(),
        ..PpenExtras::default()
    };
    // The reader gives the line break the way XML reads it: a carriage return only through a reference.
    let w = write_ppen_full(&ev, &SpecialStyles::default(), &x, &options()).unwrap();
    let (_, _, back) = read_ppen_full(w.text.as_bytes()).unwrap();
    assert_eq!(back.controls, x.controls);
    assert_eq!(back.stops, x.stops);
    let patched = patch(&base, &ev, &x);
    let (_, _, back) = read_ppen_full(patched.as_bytes()).unwrap();
    assert_eq!(back.controls, x.controls);
    assert_eq!(back.stops, x.stops);
}

#[test]
fn an_over_long_text_is_refused() {
    let (base, ev, a, _) = lincoln();
    let long = "x".repeat(MAX_EXTRA_TEXT_CHARS + 1);
    let cases = [
        PpenExtras {
            controls: [(
                a,
                ControlExtras {
                    description_text: Some(long.clone()),
                    ..ControlExtras::default()
                },
            )]
            .into(),
            ..PpenExtras::default()
        },
        PpenExtras {
            controls: [(
                a,
                ControlExtras {
                    text_after: Some(long.clone()),
                    ..ControlExtras::default()
                },
            )]
            .into(),
            ..PpenExtras::default()
        },
        PpenExtras {
            stops: [(
                (0, 1),
                StopExtras {
                    text_before: Some(long.clone()),
                    text_after: None,
                },
            )]
            .into(),
            ..PpenExtras::default()
        },
        event_with(EventExtras {
            symbol_texts: Some(vec![CustomSymbol {
                iof_ref: "6.2".into(),
                show_key: false,
                texts: vec![SymbolText {
                    lang: "en".into(),
                    plural: false,
                    gender: String::new(),
                    case: String::new(),
                    modified_case: String::new(),
                    text: long.clone(),
                }],
            }]),
            ..EventExtras::default()
        }),
    ];
    for x in &cases {
        let r = write_ppen_full(&ev, &SpecialStyles::default(), x, &options());
        assert!(
            matches!(r, Err(PpenWriteError::Limit(_))),
            "{:?}",
            r.map(|_| ())
        );
        let r = write_ppen_patch_full(
            base.as_bytes(),
            &ev,
            &SpecialStyles::default(),
            x,
            &own_ids(),
        );
        assert!(
            matches!(r, Err(PpenWriteError::Limit(_))),
            "{:?}",
            r.map(|_| ())
        );
    }
}

#[test]
fn a_punch_pattern_with_wrong_length_is_refused() {
    let (base, ev, a, _) = lincoln();
    let bad = [
        PunchPattern {
            size: 5,
            dots: vec![true; 24],
        },
        PunchPattern {
            size: 5,
            dots: vec![true; 26],
        },
        PunchPattern {
            size: 0,
            dots: Vec::new(),
        },
        PunchPattern {
            size: 33,
            dots: vec![false; 33 * 33],
        },
    ];
    for p in bad {
        let x = controls(vec![(
            a,
            ControlExtras {
                punch: Some(p.clone()),
                ..ControlExtras::default()
            },
        )]);
        let r = write_ppen_full(&ev, &SpecialStyles::default(), &x, &options());
        assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{p:?}");
        let r = write_ppen_patch_full(
            base.as_bytes(),
            &ev,
            &SpecialStyles::default(),
            &x,
            &own_ids(),
        );
        assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{p:?}");
    }
    // The largest pattern is fine.
    let p = PunchPattern {
        size: 32,
        dots: vec![true; 32 * 32],
    };
    let x = controls(vec![(
        a,
        ControlExtras {
            punch: Some(p),
            ..ControlExtras::default()
        },
    )]);
    write_ppen_full(&ev, &SpecialStyles::default(), &x, &options()).unwrap();
}

#[test]
fn extras_for_objects_the_event_lacks_are_refused() {
    let (_, ev, _, _) = lincoln();
    for x in [
        controls(vec![(ev.controls.len(), ControlExtras::default())]),
        PpenExtras {
            stops: [((0, 99), StopExtras::default())].into(),
            ..PpenExtras::default()
        },
        PpenExtras {
            stops: [((5, 0), StopExtras::default())].into(),
            ..PpenExtras::default()
        },
    ] {
        let r = write_ppen_full(&ev, &SpecialStyles::default(), &x, &options());
        assert!(matches!(r, Err(PpenWriteError::Invalid(_))), "{x:?}");
    }
}

#[test]
fn a_new_control_and_a_new_course_take_their_extras() {
    // Patching an event with a control and a course the file lacks: their entries are written with them.
    let base = fixture("lincoln-park.ppen");
    let mut ev = read_ppen(base.as_bytes()).unwrap();
    let mut c = ev.controls[1].clone();
    c.id = None;
    c.code = "99".into();
    ev.controls.push(c);
    let mut course = ev.courses[0].clone();
    course.id = None;
    course.name = "Copy".into();
    ev.courses.push(course);
    let new_control = ev.controls.len() - 1;
    let x = PpenExtras {
        controls: [(
            new_control,
            ControlExtras {
                punch: Some(five()),
                text_after: Some("New".into()),
                ..ControlExtras::default()
            },
        )]
        .into(),
        stops: [(
            (1, 0),
            StopExtras {
                text_before: None,
                text_after: Some("Copy start".into()),
            },
        )]
        .into(),
        ..PpenExtras::default()
    };
    let out = patch(&base, &ev, &x);
    let (back, _, got) = read_ppen_full(out.as_bytes()).unwrap();
    let i = back.controls.iter().position(|c| c.code == "99").unwrap();
    assert_eq!(got.controls[&i].punch, Some(five()));
    assert_eq!(got.controls[&i].text_after.as_deref(), Some("New"));
    let ci = back.courses.iter().position(|c| c.name == "Copy").unwrap();
    assert_eq!(
        got.stops[&(ci, 0)].text_after.as_deref(),
        Some("Copy start")
    );
}

// --- The map issue point (A6) ----------------------------------------------------------------------------

use freemapper_course::ControlKind;
use freemapper_course::extras::MapIssueAt;

#[test]
fn scratch_writes_a_map_issue_before_the_start() {
    let base = fixture("extras.ppen");
    let (ev, styles, extras) = read_ppen_full(base.as_bytes()).unwrap();
    let issue = ev.controls.iter().position(|c| c.code == "ISSUE1").unwrap();
    assert_eq!(
        extras.controls[&issue].map_issue,
        Some(MapIssueAt::Beginning)
    );
    let w = write_ppen_full(&ev, &styles, &extras, &options()).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        w.text
            .contains("<control id=\"2\" kind=\"map-issue\" map-issue-location=\"beginning\">"),
        "{}",
        w.text
    );
    // One description symbol, 13.6, as Purple Pen has it.
    let el = {
        let at = w.text.find("kind=\"map-issue\"").unwrap();
        &w.text[at..at + w.text[at..].find("</control>").unwrap()]
    };
    assert!(el.contains("iof-2004-ref=\"13.6\""), "{el}");
    let (back, _, got) = read_ppen_full(w.text.as_bytes()).unwrap();
    let i = back
        .controls
        .iter()
        .position(|c| c.code == "ISSUE1")
        .unwrap();
    assert_eq!(got.controls[&i].map_issue, Some(MapIssueAt::Beginning));
    assert_eq!(back.courses[0].stops.len(), ev.courses[0].stops.len());
    // The other places.
    for (at, name) in [(MapIssueAt::Middle, "middle"), (MapIssueAt::End, "end")] {
        let mut x = extras.clone();
        x.controls.get_mut(&issue).unwrap().map_issue = Some(at);
        let w = write_ppen_full(&ev, &styles, &x, &options()).unwrap();
        assert!(w.text.contains(&format!("map-issue-location=\"{name}\"")));
    }
}

#[test]
fn the_leg_from_a_map_issue_is_noted_as_flagged() {
    let base = fixture("extras.ppen");
    let (mut ev, styles, extras) = read_ppen_full(base.as_bytes()).unwrap();
    // As read, the leg is a marked route and is written as one, with no note.
    assert!(ev.courses[0].legs[0].marked_route);
    let w = write_ppen_full(&ev, &styles, &extras, &options()).unwrap();
    assert!(w.notes.is_empty(), "{:?}", w.notes);
    let (back, _, _) = read_ppen_full(w.text.as_bytes()).unwrap();
    assert!(back.courses[0].legs[0].marked_route);
    // Without the mark Purple Pen flags the leg on its own, and the writer says so.
    ev.courses[0].legs[0].marked_route = false;
    let w = write_ppen_full(&ev, &styles, &extras, &options()).unwrap();
    assert!(
        w.notes.iter().any(|n| matches!(
            n,
            freemapper_course::WriteNote::FlaggingImplied { from, .. } if from == "ISSUE1"
        )),
        "{:?}",
        w.notes
    );
}

#[test]
fn patch_adds_a_map_issue_to_a_course() {
    // A start of a file becomes a map issue point; the others stay as they are.
    let base = fixture("lincoln-park.ppen");
    let ev = read_ppen(base.as_bytes()).unwrap();
    let start = ev
        .controls
        .iter()
        .position(|c| c.kind == ControlKind::Start)
        .unwrap();
    let x = controls(vec![(
        start,
        ControlExtras {
            map_issue: Some(MapIssueAt::Middle),
            ..ControlExtras::default()
        },
    )]);
    let out = patch(&base, &ev, &x);
    assert!(
        out.contains("kind=\"map-issue\" map-issue-location=\"middle\""),
        "{out}"
    );
    let (back, _, got) = read_ppen_full(out.as_bytes()).unwrap();
    let i = back
        .controls
        .iter()
        .position(|c| c.kind == ControlKind::Start)
        .unwrap();
    assert_eq!(got.controls[&i].map_issue, Some(MapIssueAt::Middle));
    // The same extras again change nothing.
    let (ev2, _) = (read_ppen(out.as_bytes()).unwrap(), ());
    assert_eq!(patch(&out, &ev2, &x), out);
    // Moving the place rewrites the attribute only.
    let mut y = x.clone();
    y.controls.get_mut(&start).unwrap().map_issue = Some(MapIssueAt::End);
    let again = patch(&out, &ev2, &y);
    assert_eq!(changed_lines(&out, &again).len(), 1, "{}", again);
    assert!(again.contains("map-issue-location=\"end\""));
}

#[test]
fn map_issue_on_a_normal_control_is_refused() {
    let (base, ev, a, _) = lincoln();
    let x = controls(vec![(
        a,
        ControlExtras {
            map_issue: Some(MapIssueAt::Beginning),
            ..ControlExtras::default()
        },
    )]);
    let r = write_ppen_full(&ev, &SpecialStyles::default(), &x, &options());
    assert!(
        matches!(r, Err(PpenWriteError::Invalid(_))),
        "{:?}",
        r.map(|_| ())
    );
    let r = write_ppen_patch_full(
        base.as_bytes(),
        &ev,
        &SpecialStyles::default(),
        &x,
        &own_ids(),
    );
    assert!(
        matches!(r, Err(PpenWriteError::Invalid(_))),
        "{:?}",
        r.map(|_| ())
    );
}

/// `extras.ppen` with a bend on the leg from the map issue point, where the point is drawn.
fn middle_issue() -> String {
    let base = fixture("extras.ppen").replace(
        "map-issue-location=\"beginning\"",
        "map-issue-location=\"middle\"",
    );
    let (ev, styles, extras) = read_ppen_full(base.as_bytes()).unwrap();
    let mut ev = ev;
    let a = ev.controls.iter().find(|c| c.code == "ISSUE1").unwrap();
    let mut at = a.position.unwrap();
    at.x_mm += 5.0;
    ev.courses.truncate(1);
    let leg = &mut ev.courses[0].legs[0];
    leg.bends = vec![at];
    leg.flag_part = Some(freemapper_course::LegFlagPart {
        kind: freemapper_course::LegFlagKind::IssuePointMiddle,
        at,
    });
    write_ppen_full(&ev, &styles, &extras, &options())
        .unwrap()
        .text
}

#[test]
fn the_middle_point_of_a_map_issue_leg_is_read_and_written() {
    let text = middle_issue();
    assert!(
        text.contains("<flagging kind=\"map-issue-middle\""),
        "{text}"
    );
    let ev = freemapper_course::ppen::read_ppen(text.as_bytes()).unwrap();
    let issue = ev.controls.iter().find(|c| c.code == "ISSUE1").unwrap();
    assert_eq!(issue.map_issue, Some(MapIssueAt::Middle));
    assert!(issue.is_map_issue());
    let start = ev.controls.iter().find(|c| c.code == "STA1").unwrap();
    assert!(!start.is_map_issue());
    let leg = &ev.courses[0].legs[0];
    assert!(leg.marked_route, "the leg is a marked route all the same");
    let part = leg.flag_part.expect("the middle point");
    assert_eq!(part.kind, freemapper_course::LegFlagKind::IssuePointMiddle);
    assert_eq!(part.at, leg.bends[0]);
}

#[test]
fn a_patch_keeps_the_middle_point_of_a_map_issue_leg() {
    let text = middle_issue();
    let (mut ev, styles, extras) = read_ppen_full(text.as_bytes()).unwrap();
    let w = write_ppen_patch_full(text.as_bytes(), &ev, &styles, &extras, &own_ids()).unwrap();
    assert_eq!(w.text, text, "nothing changed");
    // An app that does not know the point leaves it out; the file keeps it.
    ev.courses[0].legs[0].flag_part = None;
    let w = write_ppen_patch_full(text.as_bytes(), &ev, &styles, &extras, &own_ids()).unwrap();
    assert_eq!(w.text, text, "the file's point stays");
}
