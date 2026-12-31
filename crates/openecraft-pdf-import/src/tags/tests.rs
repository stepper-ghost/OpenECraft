use super::*;

#[test]
fn pins_in_a_tagged_symbol_are_parts_of_its_device() {
    // A card with its tag at the left and two pins at its lower edge; a relay beside it without a tag.
    let read = |tag: &str, inner: &str| {
        let group = |frame: Rect, at: Point| Group { frame, pins: vec![Pin { at, wire: None, dir: None }], ..Group::default() };
        let groups = vec![group([60.0, 40.0, 140.0, 70.0], [60.0, 55.0]), group([80.0, 65.0, 82.0, 70.0], [81.0, 70.0]), group([100.0, 65.0, 102.0, 70.0], [101.0, 70.0]), group([300.0, 150.0, 302.0, 155.0], [301.0, 155.0])];
        let text = |s: &str, at: Point| Text { text: s.into(), at, width: 6.0, size: 2.5, ..Text::default() };
        let page = Page { width: 420.0, height: 297.0, texts: vec![text(tag, [50.0, 50.0]), text(inner, [115.0, 50.0])], ..Page::default() };
        let found = super::read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
        (1..4).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    assert_eq!(read("-A1", "Outputs"), ["-A1", "-A1", ""]);
    // A device of its own in it, a connector and a cable tell nothing.
    for (tag, inner) in [("-A1", "-K7"), ("-W1", "Outputs"), ("-X1", "Outputs")] {
        assert_eq!(read(tag, inner), ["", "", ""], "{tag} {inner}");
    }
}

#[test]
fn a_device_named_by_its_sheet_is_no_connection() {
    for s in ["2Q1", "2Q1/B", "7H2/C.1", "1XF3/F"] {
        assert!(numbered(s), "{s}");
    }
    for s in ["1L1", "2T1", "A1", "24V", "13", "2.0/A", "Q1/B", "2Q1/B1", "3G1.5"] {
        assert!(!numbered(s), "{s}");
    }
}

#[test]
fn a_remark_in_brackets_right_behind_a_tag_is_a_part_of_it() {
    for s in ["-K1(Fan_1)", "-?K1(L\u{fc}fter_1)", "=A1+S1-Q2(Pump)", "-?K1"] {
        assert!(whole_tag(s), "{s}");
    }
    for s in ["-A1 (master)", "-A1 (master), -A2 (server)", "-A1()", "-A1(two words)", "-A1(a)(b)", "-A1(a", "K1(Fan_1)", "RJ-45 (Data)", "STOP(S3)", "-?", "-?1"] {
        assert!(!whole_tag(s), "{s}");
    }
    assert!(is_connector("-X1(Field)") && !is_connector("-K1(X1)"));
}

#[test]
fn a_tag_without_its_sign_counts_only_with_one_that_has_it() {
    let page = |tags: &[&str]| Page { height: 200.0, texts: tags.iter().enumerate().map(|(k, s)| Text { text: s.to_string(), at: [20.0, 20.0 + 20.0 * k as f64], width: 4.0, size: 2.5, ..Text::default() }).collect(), ..Page::default() };
    let of = |tags: &[&str]| blocks(&page(tags), Style::Signed).into_iter().map(|b| b.text).collect::<Vec<_>>();
    assert_eq!(of(&["-K1", "K1", "K7", "A1", "A2"]), ["-K1", "-K1", ""]);
    assert!(of(&["K1"]).is_empty());
}

#[test]
fn the_frame_of_a_sheet_is_no_plug_box() {
    let boxed = |r: Rect| {
        let sides = [([r[0], r[1]], [r[2], r[1]]), ([r[2], r[1]], [r[2], r[3]]), ([r[2], r[3]], [r[0], r[3]]), ([r[0], r[3]], [r[0], r[1]])];
        let paths = sides.into_iter().map(|(a, b)| crate::page::Path { segments: vec![Segment::Line(a, b)], ..Default::default() }).collect();
        let texts = vec![Text { text: "-X1".into(), at: [60.0, 60.0], width: 4.0, size: 2.5, ..Text::default() }];
        plug_boxes(&Page { width: 420.0, height: 297.0, paths, texts, ..Page::default() }, &Wiring::default()).len()
    };
    assert_eq!([boxed([50.0, 50.0, 90.0, 70.0]), boxed([5.0, 5.0, 415.0, 280.0])], [1, 0]);
}

#[test]
fn the_tags_tell_how_a_plan_writes_them() {
    let of = |tags: &[&str]| {
        let page = Page { width: 420.0, height: 297.0, texts: tags.iter().map(|t| Text { text: t.to_string(), at: [50.0, 50.0], ..Text::default() }).collect(), ..Page::default() };
        style([&page].into_iter())
    };
    assert_eq!(of(&["Q101", "KM101", "F101", "LSL101", "K201", "X10"]), Style::Bare);
    assert_eq!(of(&["-K1", "-K2", "Q101", "KM101", "F101", "LSL101", "K201", "X10"]), Style::Signed);
    assert_eq!(of(&["R12", "C3", "U1", "L1", "A1"]), Style::Signed);
}

fn tag(text: &str, x: f64, y: f64) -> Block {
    Block { text: text.into(), frame: [x, y, x + 8.0, y + 2.4], terminal: false }
}

fn strip(text: &str, frame: Rect, level: bool) -> Strip {
    let (tag, number) = strip_and_number(text).unwrap();
    Strip { tag, number, frame, level }
}

#[test]
fn a_row_of_contacts_has_its_tags_at_the_right() {
    let row: Vec<(usize, Rect)> = (0..3).map(|k| (k, [40.0 + 20.0 * k as f64, 50.0, 44.0 + 20.0 * k as f64, 60.0])).collect();
    let tags: Vec<Block> = (0..3).map(|k| tag(&format!("-S{k}"), 45.5 + 20.0 * k as f64, 54.0)).collect();
    assert_eq!(own(&row, &tags, &[]).0, BTreeMap::from([(0, 0), (1, 1), (2, 2)]));
}

#[test]
fn a_tag_between_two_symbols_is_not_taken_for_the_left_one() {
    // 2 mm from the one at its left, 1 mm from the one at its right.
    let two = [(0, [40.0, 50.0, 44.0, 60.0]), (1, [55.0, 50.0, 59.0, 60.0])];
    assert!(own(&two, &[tag("-K1", 46.0, 54.0)], &[]).0.is_empty());
}

#[test]
fn a_tag_in_a_box_is_that_of_the_box_and_not_of_one_with_several() {
    let b = [(0, [40.0, 50.0, 80.0, 70.0])];
    assert_eq!(own(&b, &[tag("-A1", 42.0, 52.0), tag("-X1", 50.0, 20.0)], &[]).0, BTreeMap::from([(0, 0)]));
    assert!(own(&b, &[tag("-A1", 42.0, 52.0), tag("-A2", 60.0, 52.0)], &[]).0.is_empty());
}

#[test]
fn a_terminal_has_its_strip_and_number_in_one_text() {
    let of = |s: &str| strip_and_number(s).map(|(a, b)| format!("{a} {b}"));
    assert_eq!(of("=A1+S1-X1:7").as_deref(), Some("=A1+S1-X1 7"));
    assert_eq!((of("X24:PE").as_deref(), of("-X1:0V").as_deref()), (Some("-X24 PE"), Some("-X1 0V")));
    for s in ["K1:5", "12:30", "X:1", "-X1:", "-X1:7?", "Note:7"] {
        assert_eq!(of(s), None, "{s}");
    }
    let two = [(0, [40.0, 50.0, 42.0, 55.0]), (1, [60.0, 50.0, 62.0, 55.0]), (2, [50.0, 80.0, 90.0, 99.0])];
    let texts = [strip("-X1:7", [43.5, 52.0, 50.0, 54.4], true), strip("-X1:8", [63.5, 30.0, 65.9, 51.0], false)];
    assert_eq!(own(&two, &[], &texts).1, BTreeMap::from([(0, 0), (1, 1)]));
}

#[test]
fn an_upright_text_that_runs_past_a_terminal_is_not_its_name() {
    let one = [(0, [40.0, 50.0, 42.0, 55.0])];
    assert!(own(&one, &[], &[strip("-X1:7", [43.0, 45.0, 45.4, 75.0], false)]).1.is_empty());
}

/// Symbols 4 mm wide at `xs`, 50 to 60 mm from the top.
fn in_a_row(xs: &[f64]) -> Vec<(usize, Rect)> {
    xs.iter().enumerate().map(|(k, x)| (k, [*x, 50.0, *x + 4.0, 60.0])).collect()
}

#[test]
fn a_row_with_tags_at_the_right_is_told_by_its_ends() {
    // Each tag is 3 mm from its own symbol and 1 mm from the next one.
    let (row, tags) = (in_a_row(&[40.0, 56.0, 72.0]), [tag("-F2", 47.0, 54.0), tag("-F3", 63.0, 54.0), tag("-F4", 79.0, 54.0)]);
    assert_eq!(tags_at_right(&row, &tags), BTreeMap::from([(0, 0), (1, 1), (2, 2)]));
    // The tag of a symbol farther left says nothing against it.
    let more = [&row[..], &[(3, [8.0, 52.0, 24.0, 58.0])]].concat();
    assert_eq!(tags_at_right(&more, &[&tags[..], &[tag("-S1", 25.0, 54.0)]].concat()).len(), 3);
}

#[test]
fn a_row_that_may_have_its_tags_at_the_left_is_left_alone() {
    let (row, tags) = (in_a_row(&[40.0, 56.0, 72.0]), [tag("-F2", 47.0, 54.0), tag("-F3", 63.0, 54.0), tag("-F4", 79.0, 54.0)]);
    // A tag at the left of the first one, a symbol behind the last tag, a last symbol without one.
    assert!(tags_at_right(&row, &[&tags[..], &[tag("-F1", 31.0, 54.0)]].concat()).is_empty());
    assert!(tags_at_right(&[&row[..], &[(3, [88.0, 45.0, 96.0, 65.0])]].concat(), &tags).is_empty());
    assert!(tags_at_right(&row[..2], &tags[..1]).is_empty());
    // One tag for two, and tags at different places.
    assert!(tags_at_right(&row[..2], &[tag("-F2", 47.0, 54.0), tag("-F2", 63.0, 54.0)]).is_empty());
    assert!(tags_at_right(&row[..2], &[tag("-F2", 44.5, 54.0), tag("-F3", 63.0, 54.0)]).is_empty());
}

#[test]
fn a_target_beside_a_terminal_is_not_its_tag() {
    let named = |tag: &str, name: &str| Tagged { tag: tag.into(), names: vec![name.into(), String::new()], ..Tagged::default() };
    let at_terminal = |tag: &str| BTreeMap::from([(0, (tag.to_string(), "X1".to_string()))]);
    let with = |o: Tagged| BTreeMap::from([(0, Tagged { tag: o.tag.clone(), ..Tagged::default() }), (1, o)]);
    assert_eq!(target_notes(&at_terminal("-P1"), &with(named("-P1", "X1"))), [0]);
    // The device has no such connection, and a strip has its terminals on several places.
    assert!(target_notes(&at_terminal("-P1"), &with(named("-P1", "X2"))).is_empty());
    assert!(target_notes(&at_terminal("-X5"), &with(named("-X5", "X1"))).is_empty());
}

#[test]
fn the_frame_of_a_sheet_is_no_device() {
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    assert!(frames_sheet(&page, [10.0, 10.0, 410.0, 287.0]));
    // A large device, and a rail over the whole width.
    assert!(!frames_sheet(&page, [10.0, 30.0, 405.0, 260.0]));
    assert!(!frames_sheet(&page, [10.0, 10.0, 410.0, 20.0]));
}

#[test]
fn a_rating_is_no_connection() {
    for s in ["250mA", "2.5A", "4.0A", "10AT", "1.5kW", "50Hz"] {
        assert!(!connection_name(s), "{s}");
    }
    for s in ["13", "A1", "1.2", "Q1.0", "5A", "0V", "PE", "X1A"] {
        assert!(connection_name(s), "{s}");
    }
}
