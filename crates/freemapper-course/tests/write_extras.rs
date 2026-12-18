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
