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
fn the_name_of_a_conductor_that_goes_on_is_no_tag() {
    let read = |tag: &str, goes_on: bool| {
        let groups = vec![Group { frame: [60.0, 40.0, 70.0, 70.0], pins: vec![Pin { at: [65.0, 70.0], wire: None, dir: None }], ..Group::default() }];
        let page = Page { width: 420.0, height: 297.0, texts: vec![Text { text: tag.into(), at: [52.0, 50.0], width: 6.0, size: 2.5, ..Text::default() }], ..Page::default() };
        let arrow = crate::symbols::Interruption { at: [45.0, 52.0], target: "/5.5".into(), more: Vec::new(), name: Some(tag.into()), net: 0, leaves: true, path: 0, texts: vec![0] };
        let d = Drawing { groups, interruptions: if goes_on { vec![arrow] } else { Vec::new() }, ..Drawing::default() };
        super::read(&page, &d, Style::Signed).get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    assert_eq!(read("-Up", true), "");
    assert_eq!(read("-Up", false), "-Up");
    // With a number it may name a device as well.
    assert_eq!(read("-K1", true), "-K1");
}

#[test]
fn names_of_connections_that_look_like_tags_are_no_other_devices() {
    let group = |frame: Rect, pins: &[Point]| Group { frame, pins: pins.iter().map(|at| Pin { at: *at, wire: None, dir: None }).collect(), ..Group::default() };
    let tags = |page: &Page, groups: Vec<Group>| {
        let found = read(page, &Drawing { groups: groups.clone(), ..Drawing::default() }, Style::Signed);
        (0..groups.len()).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    // A coil with B1 and B2 at its connections, nearer to it than its tag.
    let coil = |names: &[(&str, Point)]| {
        let mut texts = vec![("-K7", [53.0, 44.0])];
        texts.extend(names);
        let texts = texts.into_iter().map(|(s, at)| Text { text: s.into(), at, width: 4.0, size: 2.0, ..Text::default() }).collect();
        let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
        tags(&page, vec![group([60.0, 40.0, 71.0, 46.0], &[[62.0, 40.0], [62.0, 46.0]])])
    };
    assert_eq!(coil(&[("B2", [63.0, 39.5]), ("B1", [63.0, 48.5])]), ["-K7"]);
    // One alone, or another letter, may be the tag of a device.
    assert_eq!(coil(&[("B2", [63.0, 39.5])]), [""]);
    assert_eq!(coil(&[("B2", [63.0, 39.5]), ("K1", [63.0, 48.5])]), [""]);
    // The box of a device with a part whose connections are T1 and T2, and a pin.
    let page = drawn_page(&sides([60.0, 50.0, 120.0, 140.0]), &[("-K1", [61.0, 48.0]), ("T1", [71.0, 115.0]), ("T2", [91.0, 115.0])]);
    let parts = |second: f64| vec![group([70.0, 100.0, 90.0, 110.0], &[[70.0, 110.0], [second, 110.0]]), group([100.0, 130.0, 102.0, 135.0], &[[101.0, 135.0]])];
    assert_eq!(tags(&page, parts(90.0)), ["-K1", "-K1"]);
    assert_eq!(tags(&page, parts(70.0)), ["", ""]);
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

#[test]
fn a_few_types_of_parts_do_not_hide_the_bare_tags() {
    let of = |bare: usize| {
        let tags = (1..=bare).map(|k| format!("K{k}")).chain(["3AB1", "3AC13", "5CD2"].map(String::from));
        let page = Page { width: 420.0, height: 297.0, texts: tags.map(|text| Text { text, at: [50.0, 50.0], ..Text::default() }).collect(), ..Page::default() };
        style([&page].into_iter())
    };
    assert_eq!(of(20), Style::Bare);
    assert_eq!(of(6), Style::BySheet);
}

fn tag(text: &str, x: f64, y: f64) -> Block {
    Block { text: text.into(), frame: [x, y, x + 8.0, y + 2.4], terminal: false }
}

fn strip(text: &str, frame: Rect, level: bool) -> Strip {
    let (tag, number) = strip_and_number(text).unwrap();
    Strip { tag, number, frame, level, at: [frame[0], frame[3]], angle: if level { 0.0 } else { 90.0 } }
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
    // A strip in a device has its sign already.
    assert_eq!((of("-A1-X1:3").as_deref(), of("=S1+P1-A1-X1:3").as_deref(), of("A1-X1:3").as_deref()), (Some("-A1-X1 3"), Some("=S1+P1-A1-X1 3"), Some("-A1-X1 3")));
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
fn a_row_behind_a_symbol_of_another_height_has_its_tags_at_the_right_as_well() {
    // A button with its drive is taller than the contacts beside it.
    let contacts = in_a_row(&[56.0, 72.0]);
    let button = (2, [36.0, 43.0, contacts[0].1[2] - 16.0, 66.0]);
    let (row, tags) = ([&contacts[..], &[button]].concat(), [tag("-S1", 47.0, 54.0), tag("-K2", 63.0, 54.0), tag("-K3", 79.0, 54.0)]);
    assert_eq!(tags_at_right(&row, &tags), BTreeMap::from([(0, 1), (1, 2)]));
    let below = tag("-X7", 36.0, 68.0);
    assert_eq!(tags_at_right(&row, &[&tags[..], &[below]].concat()).len(), 2);
    assert!(tags_at_right(&row, &[&tags[..], &[tag("-F1", 36.0, 68.0)]].concat()).is_empty());
    // A tag at the left of the button, its tag at another place, and no button there.
    assert!(tags_at_right(&row, &[&tags[..], &[tag("-F1", 28.0, 54.0)]].concat()).is_empty());
    assert!(tags_at_right(&row, &[tag("-S1", 48.0, 54.0), tags[1].clone(), tags[2].clone()]).is_empty());
    assert!(tags_at_right(&contacts, &tags).is_empty());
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
fn a_last_symbol_far_behind_the_tags_leaves_them_to_the_symbols_before() {
    // The last one has its tag elsewhere. Each tag is 3 mm from its symbol and 15 mm from the next one, then 8 mm.
    let of = |x: [f64; 3]| tags_at_right(&in_a_row(&x), &[tag("-K1", x[0] + 7.0, 54.0), tag("-K2", x[1] + 7.0, 54.0)]);
    assert_eq!(of([40.0, 70.0, 100.0]), BTreeMap::from([(0, 0), (1, 1)]));
    assert!(of([40.0, 63.0, 86.0]).is_empty());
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

/// The names of four connections at the right side of a device, whose texts end `inside` of it.
fn at_the_right(texts: [&str; 4], inside: [f64; 4]) -> Vec<String> {
    let pins = (0..4).map(|k| Pin { at: [100.0, 45.0 + 5.0 * f64::from(k)], wire: None, dir: Some(Dir::Right) }).collect();
    let d = Drawing { groups: vec![Group { frame: [60.0, 40.0, 100.0, 70.0], pins, ..Group::default() }], ..Drawing::default() };
    let text = |s: &str, x: f64, y: f64| Text { text: s.into(), at: [x, y], width: 1.5 * s.len() as f64, size: 2.5, ..Text::default() };
    let mut all: Vec<Text> = (0..4).map(|k| text(texts[k], 100.0 - inside[k] - 1.5 * texts[k].len() as f64, 45.8 + 5.0 * k as f64)).collect();
    all.push(text("-A1", 50.0, 50.0));
    let page = Page { width: 420.0, height: 297.0, texts: all, ..Page::default() };
    read(&page, &d, Style::Signed).remove(&0).map_or(Vec::new(), |t| t.names)
}

#[test]
fn texts_at_one_place_beside_the_connections_of_a_side_are_their_names() {
    assert_eq!(at_the_right(["X1:3", "GND", "+24V", "X53:1  k"], [2.0; 4]), ["X1:3", "GND", "+24V", "X53:1 k"]);
    // A word that stands there twice names none.
    assert_eq!(at_the_right(["X1:3", "GND", "+24V", "GND"], [2.0; 4]), ["X1:3", "", "+24V", ""]);
    // Not at one place, and no names.
    assert!(at_the_right(["X1:3", "GND", "+24V", "IN+"], [2.0, 2.0, 3.0, 4.0]).iter().all(String::is_empty));
    assert!(at_the_right(["-K1", "-K2", "24V/3.4", "GND"], [2.0; 4]).iter().all(String::is_empty));
}

#[test]
fn a_name_of_any_form_is_a_short_word() {
    for s in ["X1:3", "GND", "+24V", "IN+", "L+", "UART1_TX", "X53:1 k", "13"] {
        assert!(free_name(s), "{s}");
    }
    for s in ["-K1", "=A1+S1-K1", "24V/3.4", "1/2.3", "Conveyor left", "K1:5 a", "Temperature", ""] {
        assert!(!free_name(s), "{s}");
    }
}

#[test]
fn the_texts_of_terminals_stand_at_the_same_place_beside_each() {
    // Two alone show the place; of the two close together each text is near to both.
    let symbols: Vec<(usize, Rect)> = [40.0, 60.0, 80.0, 84.0].into_iter().enumerate().map(|(k, x)| (k, [x, 50.0, x + 2.0, 53.0])).collect();
    let text = |x: f64, k: usize| strip(&format!("-X1:{k}"), [x + 2.5, 47.4, x + 6.0, 49.4], true);
    let all = [text(40.0, 1), text(60.0, 2), text(80.0, 3), text(84.0, 4)];
    let whole = BTreeMap::from([(0, 0), (1, 1), (2, 2), (3, 3)]);
    assert_eq!(own(&symbols, &[], &all).1, whole);
    // One place alone shows nothing, and at another place it is not told.
    assert!(at_the_same_place(&symbols, &all, &BTreeMap::from([(0, 0)])).is_empty());
    let other = [text(40.0, 1), text(60.0, 2), text(80.5, 3), text(84.5, 4)];
    assert_eq!(own(&symbols, &[], &other).1, BTreeMap::from([(0, 0), (1, 1)]));
    // The text is nearer to a symbol without a number: it may be the one of that.
    assert_eq!(own(&symbols, &[], &all[..3]).1, BTreeMap::from([(0, 0), (1, 1)]));
}

#[test]
fn a_tag_far_away_in_the_row_is_not_that_of_a_symbol() {
    let of = |tag: &str, x: f64| {
        let group = |x: f64| Group { frame: [x, 50.0, x + 10.0, 60.0], pins: vec![Pin { at: [x + 5.0, 50.0], wire: None, dir: None }], ..Group::default() };
        let page = Page { width: 420.0, height: 297.0, texts: vec![Text { text: tag.into(), at: [50.0, 56.0], width: 8.0, size: 2.5, ..Text::default() }], ..Page::default() };
        let found = read(&page, &Drawing { groups: vec![group(70.0), group(x)], ..Drawing::default() }, Style::Signed);
        [0, 1].map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone()))
    };
    assert_eq!(of("-K5", 110.0), ["-K5", "-K5"]);
    assert_eq!(of("-K5", 250.0), ["-K5", ""]);
    // The terminals of a strip may be anywhere in the row.
    assert_eq!(of("-X5", 250.0), ["-X5", "-X5"]);
}

#[test]
fn the_text_of_a_plug_between_two_symbols_leaves_the_farther_tag_of_a_device_open() {
    let of = |text: &str| {
        let group = |frame: Rect| Group { frame, pins: vec![Pin { at: [frame[0], frame[1]], wire: None, dir: None }], ..Group::default() };
        let words = |s: &str, at: Point| Text { text: s.into(), at, width: 8.0, size: 2.5, ..Text::default() };
        let page = Page { width: 420.0, height: 297.0, texts: vec![words("-V1", [58.0, 52.5]), words(text, [77.0, 55.0])], ..Page::default() };
        let groups = vec![group([70.0, 50.0, 76.0, 53.0]), group([70.0, 55.0, 76.0, 58.0])];
        read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed).get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    assert_eq!(of("Note"), "-V1");
    assert_eq!(of("-K9:3"), "-V1");
    assert_eq!(of("-X1:3"), "");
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
fn names_by_custom_stand_beside_the_one_that_goes_with_them() {
    let of = |name: &str, own: &[&str]| customary(name, &own.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let known: [(&str, &[&str]); 6] = [("A1", &["A1", "A2"]), ("x2", &["X1", "X2"]), ("14", &["11", "12", "14"]), ("2", &["1", "2"]), ("1/L1", &["1/L1", "2/T1"]), ("V1", &["U1", "V1", "W1", "PE"])];
    for (name, own) in known {
        assert!(of(name, own), "{name}");
    }
    let alone: [(&str, &[&str]); 7] = [("A1", &["A1"]), ("13", &["13", "24"]), ("001", &["001", "002"]), ("101", &["101", "102"]), ("PE", &["PE", "N"]), ("U1", &["U1", "V1"]), ("9", &["9", "10"])];
    for (name, own) in alone {
        assert!(!of(name, own), "{name}");
    }
}

#[test]
fn the_text_of_a_tag_is_no_name_of_a_connection() {
    // `K2` at the left of a contact, near its upper connection; the plan has the sign elsewhere.
    let names = |tag: &str| {
        let page = drawn_page(&[], &[("-K1", [300.0, 50.0]), ("-K2", [300.0, 100.0]), (tag, [87.0, 104.0]), ("14", [103.0, 111.5])]);
        let group = Group { frame: [100.0, 100.0, 104.0, 108.0], pins: [[102.0, 100.0], [102.0, 108.0]].map(|at| Pin { at, wire: None, dir: None }).into(), ..Group::default() };
        let found = read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed);
        found.get(&0).map(|t| (t.tag.clone(), t.names.clone())).unwrap_or_default()
    };
    assert_eq!(names("K2"), ("-K2".to_string(), vec![String::new(), "14".to_string()]));
    // One that is no tag stays the name of the connection.
    assert_eq!(names("13").1, ["13", "14"]);
}

#[test]
fn a_rating_is_no_connection() {
    for s in ["250mA", "2.5A", "4.0A", "10AT", "1.5kW", "50Hz", "50uF", "100nF"] {
        assert!(!connection_name(s), "{s}");
    }
    for s in ["13", "A1", "1.2", "Q1.0", "5A", "0V", "PE", "X1A"] {
        assert!(connection_name(s), "{s}");
    }
}

/// The names at a box with these connections, 10 mm wide, with these texts and arcs beside them.
fn names_at(pins: &[Point], texts: &[(&str, Point)], arcs: &[(Point, f64, f64, f64)]) -> Vec<String> {
    let text = |(s, at): &(&str, Point)| Text { text: s.to_string(), at: *at, width: 1.2 * s.len() as f64, size: 2.0, ..Text::default() };
    let at = |c: Point, r: f64, a: f64| [c[0] + r * a.to_radians().cos(), c[1] + r * a.to_radians().sin()];
    let paths = arcs.iter().map(|&(c, r, start, end)| crate::page::Path { segments: vec![Segment::Arc { c, a: at(c, r, start), b: at(c, r, end), r, start, end }], ..Default::default() }).collect();
    let texts = [("-B1", [80.0, 105.0])].iter().chain(texts).map(text).collect();
    let page = Page { width: 420.0, height: 297.0, texts, paths, ..Page::default() };
    let group = Group { frame: [100.0, 100.0, 110.0, 110.0], pins: pins.iter().map(|at| Pin { at: *at, wire: None, dir: None }).collect(), ..Group::default() };
    read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed).remove(&0).map_or(Vec::new(), |t| t.names)
}

#[test]
fn a_number_before_its_unit_names_no_connection() {
    let pins = [[102.0, 100.0], [108.0, 100.0], [108.0, 110.0]];
    let named = |more: &[(&str, Point)]| names_at(&pins, &[&[("1", [102.5, 99.5]), ("3", [108.5, 99.5]), ("0.40", [102.0, 109.0])], more].concat(), &[]);
    assert_eq!(named(&[("A", [107.2, 109.0])]), ["1", "3", ""]);
    // Nothing behind it, another line, and a letter that is no unit.
    assert_eq!(named(&[]), ["1", "3", "0.40"]);
    assert_eq!(named(&[("A", [107.2, 106.0])]), ["1", "3", "0.40"]);
    assert_eq!(named(&[("X", [107.2, 109.0])]), ["1", "3", "0.40"]);
}

#[test]
fn the_number_of_phases_names_no_connection() {
    let pins = [[102.0, 100.0], [108.0, 100.0], [110.0, 105.0]];
    let named = |arcs: &[(Point, f64, f64, f64)]| names_at(&pins, &[("U", [102.5, 99.5]), ("V", [108.5, 99.5]), ("3", [105.5, 106.0])], arcs);
    // `3~` in the circle of a motor.
    assert_eq!(named(&[([107.3, 105.2], 0.4, 180.0, 360.0), ([108.1, 105.2], 0.4, 0.0, 180.0)]), ["U", "V", ""]);
    // No wave, or the half circle of a main contact.
    assert_eq!(named(&[]), ["U", "V", "3"]);
    assert_eq!(named(&[([107.3, 105.2], 0.6, 90.0, 270.0)]), ["U", "V", "3"]);
}

#[test]
fn the_rating_of_a_symbol_with_two_connections_is_no_name() {
    let pins = [[105.0, 100.0], [105.0, 110.0]];
    let named = |texts: &[(&str, Point)]| names_at(&pins, texts, &[]);
    for rating in ["1A", "220V"] {
        assert!(named(&[(rating, [106.0, 111.5])]).iter().all(String::is_empty), "{rating}");
    }
    assert_eq!(named(&[("0V", [106.0, 111.5])]), ["", "0V"]);
    // Both connections have such names, or there are more.
    assert_eq!(named(&[("1A", [106.0, 99.0]), ("2A", [106.0, 111.5])]), ["1A", "2A"]);
    assert_eq!(names_at(&[[105.0, 100.0], [105.0, 110.0], [110.0, 105.0]], &[("5V", [106.0, 111.5])], &[]), ["", "5V", ""]);
}

#[test]
fn the_value_below_the_tag_of_a_resistor_names_no_connection() {
    // The tag at the right of a part with a connection above and one below, the value below the tag.
    let named = |tag: &str, value: &str, at: Point| {
        let pin = |y: f64| Pin { at: [102.0, y], wire: None, dir: None };
        let group = Group { frame: [100.0, 100.0, 104.0, 110.0], pins: vec![pin(100.0), pin(110.0)], ..Group::default() };
        let text = |s: &str, at: Point, size: f64| Text { text: s.into(), at, width: 1.2 * s.len() as f64, size, ..Text::default() };
        let page = Page { width: 420.0, height: 297.0, texts: vec![text(tag, [104.5, 107.5], 2.4), text(value, at, 1.9)], ..Page::default() };
        let found = read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed).remove(&0).unwrap();
        assert!(tag.ends_with(&found.tag), "{}", found.tag);
        found.names
    };
    let below = [104.5, 109.9];
    for (tag, value) in [("-R3", "560E"), ("=1A+S1-R3", "10K"), ("-RV1", "1M"), ("-C1", "100n")] {
        assert!(named(tag, value, below).iter().all(String::is_empty), "{tag} {value}");
    }
    // Neither does a tag without a sign above it.
    let text = |s: &str, y: f64| Text { text: s.into(), at: [50.0, y], width: 5.0, size: 2.0, ..Text::default() };
    let found = |tag: &str| part_values(&[text(tag, 50.0), text("10K", 52.5), text("7", 60.0)]).iter().map(|t| t.text.clone()).collect::<Vec<_>>();
    assert_eq!(found("R12"), ["R12", "10K"]);
    assert!(found("K12").is_empty());
    // A connection of a card, no value of this kind of part, a bare number, and a text that is not below the tag.
    for (tag, value, at) in [("-K3", "1M", below), ("-C1", "1M", below), ("-R3", "2", below), ("-R3", "1M", [103.0, 112.5])] {
        assert_eq!(named(tag, value, at), ["", value], "{tag} {value}");
    }
}

#[test]
fn main_contacts_are_named_with_their_number_and_their_conductor() {
    let of = |texts: [&str; 2]| {
        let pin = |y: f64, dir: Dir| Pin { at: [102.0, y], wire: None, dir: Some(dir) };
        let group = Group { frame: [100.0, 100.0, 102.0, 108.0], pins: vec![pin(100.0, Dir::Up), pin(108.0, Dir::Down)], ..Group::default() };
        let page = drawn_page(&[], &[("-K1", [87.0, 105.0]), (texts[0], [102.5, 100.5]), (texts[1], [102.5, 111.0])]);
        read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed).remove(&0).map_or(Vec::new(), |t| t.names)
    };
    assert_eq!(of(["1/L1", "2/T1"]), ["1/L1", "2/T1"]);
    assert_eq!(of(["5/L3", "6/T3"]), ["5/L3", "6/T3"]);
    // Numbers that do not go with the conductor, the sheet and the column of a reference.
    assert!(of(["1/L2", "3/T1"]).is_empty() && of(["1/4", "2/7"]).is_empty());
    assert_eq!(terminal_number("1/L1"), None);
}

/// A page with these lines and tags, the tags as large as those of devices.
fn drawn_page(lines: &[(Point, Point)], tags: &[(&str, Point)]) -> Page {
    let paths = lines.iter().map(|(a, b)| crate::page::Path { segments: vec![Segment::Line(*a, *b)], ..Default::default() }).collect();
    let texts = tags.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 12.0, size: 4.0, ..Text::default() }).collect();
    Page { width: 420.0, height: 297.0, paths, texts, ..Page::default() }
}

fn sides(r: Rect) -> Vec<(Point, Point)> {
    vec![([r[0], r[1]], [r[2], r[1]]), ([r[2], r[1]], [r[2], r[3]]), ([r[2], r[3]], [r[0], r[3]]), ([r[0], r[3]], [r[0], r[1]])]
}

fn boxes(lines: &[(Point, Point)], tags: &[(&str, Point)]) -> Vec<Rect> {
    let page = drawn_page(lines, tags);
    device_boxes(&page, &blocks(&page, Style::Signed)).into_iter().map(|b| b.frame).collect()
}

#[test]
fn a_tag_above_the_corner_of_a_box_is_that_of_the_box() {
    let one = [60.0, 50.0, 120.0, 140.0];
    assert_eq!(boxes(&sides(one), &[("-K1", [61.0, 48.0])]), [one]);
    // Too high, above the middle, another device in it.
    assert!(boxes(&sides(one), &[("-K1", [61.0, 43.0])]).is_empty());
    assert!(boxes(&sides(one), &[("-K1", [85.0, 48.0])]).is_empty());
    assert!(boxes(&sides(one), &[("-K1", [61.0, 48.0]), ("-K2", [80.0, 90.0])]).is_empty());
    // Cards side by side with one upper line.
    assert!(boxes(&sides(one), &[("-K1", [61.0, 48.0]), ("-K2", [95.0, 46.0])]).is_empty());
    // Right below another box it may be the tag of that one.
    assert!(boxes(&[sides(one), sides([60.0, 10.0, 120.0, 43.0])].concat(), &[("-K1", [61.0, 48.0])]).is_empty());
}

#[test]
fn a_tag_below_the_left_corner_of_a_card_is_that_of_the_card() {
    // Texts 4 mm high: a tag at y = 48 begins about 5 mm below a box that ends at 40.
    let (one, two) = ([60.0, 10.0, 100.0, 40.0], [100.0, 10.0, 140.0, 40.0]);
    assert_eq!(boxes(&sides(one), &[("-K1", [60.0, 48.0])]), [one]);
    // Side by side with a line in common, of one device and of two.
    let both = [sides(one), sides(two)].concat();
    for second in ["-K1", "-K2"] {
        assert_eq!(boxes(&both, &[("-K1", [60.0, 48.0]), (second, [100.0, 48.0])]), [one, two], "{second}");
    }
    // Too low, not even with the side, and another device in the box.
    for tags in [vec![("-K1", [60.0, 54.0])], vec![("-K1", [64.0, 48.0])], vec![("-K1", [60.0, 48.0]), ("-K2", [75.0, 25.0])]] {
        assert!(boxes(&sides(one), &tags).is_empty(), "{tags:?}");
    }
    // With another tag at its upper corner it is the box of that one, and not of both.
    assert_eq!(boxes(&sides(one), &[("-K1", [60.0, 48.0]), ("-K2", [60.0, 8.0])]).len(), 1);
    // Between two boxes it may be the tag of the lower one, and an open frame is no box.
    assert!(!boxes(&[sides(one), sides([60.0, 52.0, 100.0, 80.0])].concat(), &[("-K1", [60.0, 48.0])]).contains(&one));
    assert!(boxes(&sides(one)[1..], &[("-K1", [60.0, 48.0])]).is_empty());
}

#[test]
fn what_else_stands_below_a_box_is_no_tag_of_it() {
    let one = [60.0, 10.0, 100.0, 40.0];
    assert_eq!(boxes(&sides(one), &[("-K1", [60.0, 48.0])]), [one]);
    // A cable that leaves it, the strip below it and what it is for.
    for text in ["-W1", "-X1", "Valve 1"] {
        assert!(boxes(&sides(one), &[(text, [60.0, 48.0])]).is_empty(), "{text}");
    }
    // A cable at its own tag says nothing.
    assert_eq!(boxes(&sides(one), &[("-K1", [60.0, 48.0]), ("-W1", [85.0, 48.0])]), [one]);
}

/// The boxes at the tag `-K1` below a card, with these parts drawn on the sheet as well.
fn with_parts(parts: Vec<Segment>) -> Vec<Rect> {
    let mut page = drawn_page(&sides([60.0, 10.0, 100.0, 40.0]), &[("-K1", [60.0, 48.0])]);
    page.paths.extend(parts.into_iter().map(|s| crate::page::Path { segments: vec![s], ..Default::default() }));
    device_boxes(&page, &blocks(&page, Style::Signed)).into_iter().map(|b| b.frame).collect()
}

#[test]
fn a_tag_below_a_card_is_not_its_own_where_a_symbol_may_have_it() {
    let card = [60.0, 10.0, 100.0, 40.0];
    let lines = |l: Vec<(Point, Point)>| l.into_iter().map(|(a, b)| Segment::Line(a, b)).collect::<Vec<_>>();
    // A coil with the tag above it and at its left.
    for coil in [[60.0, 51.0, 66.0, 61.0], [62.0, 57.0, 68.0, 67.0], [76.0, 42.0, 82.0, 52.0], [88.0, 42.0, 94.0, 52.0]] {
        assert!(!with_parts(lines(sides(coil))).contains(&card), "{coil:?}");
        assert!(!with_parts(vec![Segment::Rect([coil[0], coil[1]], [coil[2], coil[3]])]).contains(&card), "{coil:?}");
    }
    // A contact, its blade alone is no upright line.
    assert!(!with_parts(lines(vec![([78.0, 40.0], [78.0, 44.0]), ([75.0, 45.0], [78.0, 50.0]), ([78.0, 50.0], [78.0, 60.0])])).contains(&card));
    // In the corner of the next box, its side a little beside that of the card.
    for (x, gap) in [(59.5, 0.05), (59.5, 0.2), (59.5, 1.0), (59.5, 2.5), (50.0, 0.2), (60.0, 0.2)] {
        assert!(!with_parts(lines(sides([x, 40.0 + gap, 120.0, 90.0]))).contains(&card), "{x} {gap}");
    }
    // Conductors that leave the card, a connection at its side and a terminal far below.
    let conductors = lines(vec![([75.0, 40.0], [75.0, 90.0]), ([95.0, 30.0], [95.0, 90.0])]);
    let circles = [[75.0, 41.0], [75.0, 91.0]].map(|c| Segment::Circle { c, r: 1.0 });
    assert_eq!(with_parts([conductors, circles.to_vec()].concat()), [card]);
}

#[test]
fn a_text_with_a_sign_below_a_card_is_a_tag_with_a_number_only() {
    let one = [60.0, 10.0, 100.0, 40.0];
    for text in ["-Heizung", "-SPS", "-PE", "-L1", "-1L1", "-24V"] {
        assert!(boxes(&sides(one), &[(text, [60.0, 48.0])]).is_empty(), "{text}");
    }
    assert_eq!(boxes(&sides(one), &[("-1K1", [60.0, 48.0])]), [one]);
}

#[test]
fn cards_on_each_other_have_the_tag_below_each() {
    let (upper, lower) = ([60.0, 10.0, 100.0, 40.0], [60.0, 52.0, 100.0, 82.0]);
    let both = [sides(upper), sides(lower)].concat();
    let found = |tags: &[(&str, Point)]| {
        let mut all = boxes(&both, tags);
        all.sort_by(|a, b| a[1].total_cmp(&b[1]));
        all
    };
    for second in ["-K1", "-K2"] {
        assert_eq!(found(&[("-K1", [60.0, 48.0]), (second, [60.0, 90.0])]), [upper, lower], "{second}");
    }
    // Without a tag of its own it may be the lower one.
    assert!(!found(&[("-K1", [60.0, 48.0])]).contains(&upper));
}

#[test]
fn a_card_drawn_as_a_rectangle_has_the_tag_below_it() {
    let mut page = drawn_page(&[], &[("-K1", [60.0, 48.0]), ("-K2", [100.0, 48.0])]);
    for x in [60.0, 100.0] {
        page.paths.push(crate::page::Path { segments: vec![Segment::Rect([x, 10.0], [x + 40.0, 40.0])], ..Default::default() });
    }
    let found: Vec<Rect> = device_boxes(&page, &blocks(&page, Style::Signed)).into_iter().map(|b| b.frame).collect();
    assert_eq!(found, [[60.0, 10.0, 100.0, 40.0], [100.0, 10.0, 140.0, 40.0]]);
}

#[test]
fn a_socket_in_a_card_is_named_with_its_plug() {
    let name = |texts: &[(&str, Point)]| {
        let mut page = drawn_page(&sides([60.0, 10.0, 100.0, 40.0]), &[("-K1", [60.0, 48.0])]);
        page.texts.extend(texts.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 1.5 * s.len() as f64, size: 2.5, ..Text::default() }));
        page.paths.push(crate::page::Path { segments: vec![Segment::Arc { c: [80.0, 15.0], a: [79.0, 15.0], b: [81.0, 15.0], r: 1.0, start: 180.0, end: 360.0 }], ..Default::default() });
        let group = Group { frame: [79.0, 14.0, 81.0, 15.0], paths: vec![4], pins: vec![Pin { at: [80.0, 14.0], wire: None, dir: Some(Dir::Up) }], ..Group::default() };
        let t = read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed).remove(&0).unwrap_or_default();
        (t.tag, t.names.concat())
    };
    let (plug, number, signal) = (("-X7", [73.5, 18.5]), ("2", [82.0, 18.5]), ("M", [82.0, 15.5]));
    assert_eq!(name(&[plug, number, signal]), ("-K1".to_string(), "X7:2".to_string()));
    // The plug is not named there, or has no number on its line.
    assert_eq!(name(&[number]), ("-K1".to_string(), String::new()));
    assert_eq!(name(&[plug, signal]), ("-K1".to_string(), String::new()));
}

#[test]
fn the_connections_of_a_card_have_the_tag_below_it() {
    let cards = [sides([60.0, 10.0, 100.0, 40.0]), sides([100.0, 10.0, 140.0, 40.0])].concat();
    // The tag of the second one as near to the first one as its own, or nearer.
    let page = drawn_page(&cards, &[("-K1", [60.0, 48.0]), ("-K1", [99.5, 47.9])]);
    // The ring of each stands in it, its short line begins at the upper side.
    let ring = |x: f64| Group { frame: [x - 1.0, 10.0, x + 1.0, 15.0], pins: vec![Pin { at: [x, 11.0], wire: None, dir: None }], ..Group::default() };
    let groups = vec![ring(80.0), ring(120.0), ring(170.0)];
    let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
    assert_eq!((0..3).map(|g| found.get(&g).map_or("", |t| t.tag.as_str())).collect::<Vec<_>>(), ["-K1", "-K1", ""]);
}

#[test]
fn the_pins_in_a_box_have_the_tag_above_it() {
    let page = drawn_page(&sides([60.0, 50.0, 120.0, 140.0]), &[("-K1", [61.0, 48.0])]);
    let group = |frame: Rect, at: Point| Group { frame, pins: vec![Pin { at, wire: None, dir: None }], ..Group::default() };
    let groups = vec![group([62.0, 100.0, 67.0, 102.0], [62.0, 101.0]), group([113.0, 130.0, 118.0, 132.0], [118.0, 131.0])];
    let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
    assert_eq!((0..2).map(|g| found.get(&g).map_or("", |t| t.tag.as_str())).collect::<Vec<_>>(), ["-K1", "-K1"]);
}

#[test]
fn boxes_on_each_other_have_a_tag_each() {
    // One line at the left of both, and a level one between them.
    let (whole, between) = (sides([60.0, 50.0, 120.0, 140.0]), [([60.0, 100.0], [120.0, 100.0])]);
    let two = [("-A1", [47.0, 54.0]), ("-A2", [47.0, 104.0])];
    let lines = [&whole[..], &between[..]].concat();
    assert_eq!(boxes(&lines, &two), [[60.0, 50.0, 120.0, 100.0], [60.0, 100.0, 120.0, 140.0]]);
    // A line in the box of one device ends nothing.
    assert_eq!(boxes(&lines, &two[..1]), [[60.0, 50.0, 120.0, 140.0]]);
    assert!(boxes(&lines, &two[1..]).is_empty());
    // Two tags and no line between them.
    assert!(boxes(&whole, &two).is_empty());
}

/// Terminals 1 mm wide with a conductor on both sides, their middles at `at`.
fn terminal_row(at: &[Point], texts: &[(&str, Point)]) -> (Page, Vec<Group>) {
    let paths = at.iter().map(|c| crate::page::Path { segments: vec![Segment::Circle { c: *c, r: 0.5 }], ..Default::default() }).collect();
    let texts = texts.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 4.0, size: 3.0, ..Text::default() }).collect();
    let pin = |x: f64, y: f64| Pin { at: [x, y], wire: None, dir: None };
    let groups = at.iter().enumerate().map(|(k, c)| Group { frame: [c[0] - 0.5, c[1] - 0.5, c[0] + 0.5, c[1] + 0.5], paths: vec![k], pins: vec![pin(c[0] - 0.5, c[1]), pin(c[0] + 0.5, c[1])], ..Group::default() }).collect();
    (Page { width: 420.0, height: 297.0, paths, texts, ..Page::default() }, groups)
}

#[test]
fn a_terminal_block_of_class_tb_is_a_strip() {
    for s in ["-TB1", "=A1+S1-TB24V", "TB3", "-X1"] {
        assert!(is_strip(s), "{s}");
    }
    for s in ["-TB", "-T1", "-B1", "-ATB1", "-K1"] {
        assert!(!is_strip(s), "{s}");
    }
    let (page, groups) = terminal_row(&[[50.0, 50.0]], &[]);
    assert_eq!(["-TB1", "-X1", "-T1", ""].map(|tag| terminals::is_terminal(&page, &groups[0], tag)), [true, true, false, false]);
}

#[test]
fn the_letter_behind_the_number_of_a_terminal_names_its_connection() {
    let of = |tag: &str, number: &str| {
        let (page, groups) = terminal_row(&[[50.0, 50.0], [80.0, 50.0]], &[(number, [51.5, 54.0]), ("8", [81.5, 54.0])]);
        let tagged = BTreeMap::from([(0, Tagged { tag: tag.into(), ..Tagged::default() })]);
        terminal_numbers(&page, &Drawing { groups, ..Drawing::default() }, &[0, 1], &tagged)
    };
    assert_eq!(of("-TB1", "7 a"), [(0, "7".to_string())]);
    assert_eq!(of("-X1", "7"), [(0, "7".to_string())]);
    for (tag, number) in [("-K1", "7 a"), ("-TB1", "7 A"), ("-TB1", "7 ab"), ("-TB1", "a b"), ("-TB1", "1000 a")] {
        assert!(of(tag, number).is_empty(), "{tag} {number}");
    }
}

#[test]
fn a_ground_strip_without_a_sign_is_not_the_strip_above_it() {
    let of = |texts: &[(&str, Point)]| {
        let (page, groups) = terminal_row(&[[50.0, 50.0], [50.0, 66.0]], texts);
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
        (0..2).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    assert_eq!(of(&[("-TB1", [47.0, 48.0]), ("GND2", [47.0, 64.0])]), ["-TB1", ""]);
    assert_eq!(of(&[("-TB1", [47.0, 48.0]), ("Spare", [47.0, 64.0])]), ["-TB1", "-TB1"]);
    assert_eq!(of(&[("-TB1", [47.0, 48.0]), ("GND", [47.0, 64.0])]), ["-TB1", "-TB1"]);
}

#[test]
fn a_cable_may_have_a_reference_between_its_tag_and_its_line() {
    // The line begins 4 mm below the tag and crosses a level conductor.
    let of = |below: &str, conductor: (Point, Point)| {
        let mut page = drawn_page(&[([70.0, 55.0], [70.0, 80.0])], &[("-W1", [60.0, 50.0])]);
        page.texts.push(Text { text: below.into(), at: [62.0, 52.8], width: 9.0, size: 2.4, ..Text::default() });
        let wire = crate::wires::Wire { a: conductor.0, b: conductor.1, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
        let w = Wiring { wires: vec![wire], nets: vec![crate::wires::Net { wires: vec![0], ends: Vec::new(), real: true }], net_of: vec![0], ..Wiring::default() };
        cable_tags(&page, &w, &blocks(&page, Style::Signed)).len()
    };
    let across = ([40.0, 70.0], [100.0, 70.0]);
    assert_eq!([of("/12.4", across), of("3x1.5", across)], [1, 1]);
    // Any other text, and a line that crosses nothing.
    assert_eq!([of("Pump", across), of("/12.4", ([80.0, 70.0], [100.0, 70.0]))], [0, 0]);
}

#[test]
fn a_tag_above_a_contact_is_not_that_of_the_strip_at_its_right() {
    let group = |frame: Rect, at: Point| Group { frame, pins: vec![Pin { at, wire: None, dir: None }], ..Group::default() };
    let read = |second: Rect| {
        let d = Drawing { groups: vec![group([50.0, 60.0, 56.0, 64.0], [50.0, 62.0]), group(second, [second[0], 62.0])], ..Drawing::default() };
        let page = Page { width: 420.0, height: 297.0, texts: vec![Text { text: "-K5".into(), at: [49.0, 58.0], width: 8.0, size: 2.5, ..Text::default() }], ..Page::default() };
        let found = super::read(&page, &d, Style::Signed);
        [0, 1].map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone()))
    };
    assert_eq!(read([68.0, 20.0, 74.0, 120.0]), ["-K5", ""]);
    // A second pole of the same size.
    assert_eq!(read([68.0, 57.0, 74.0, 61.0]), ["-K5", "-K5"]);
    // The tag is nearer to the large one than to the small one below it.
    assert_eq!(read([58.0, 20.0, 64.0, 120.0])[1], "-K5");
}

/// A contact with the tag `tag` and `below` in the line under it, and the coil of the device on another page.
fn contact(tag: &str, below: &str, coil: &str) -> String {
    let text = |s: &str, at: Point| Text { text: s.into(), at, width: 1.2 * s.len() as f64, size: 2.5, ..Text::default() };
    let sheet = |texts: Vec<Text>| Page { width: 420.0, height: 297.0, texts, ..Page::default() };
    let pages = [sheet(vec![text(tag, [50.0, 53.0]), text(below, [50.0, 56.0])]), sheet(vec![text(coil, [100.0, 100.0])])];
    let group = Group { frame: [60.0, 50.0, 64.0, 58.0], pins: vec![Pin { at: [64.0, 50.0], wire: None, dir: None }], ..Group::default() };
    let known = signed_names(&pages);
    let signed = with_signs(&pages[0], &known);
    let d = Drawing { groups: vec![group], ..Drawing::default() };
    read(signed.as_ref().unwrap_or(&pages[0]), &d, Style::Signed).remove(&0).map_or(String::new(), |t| t.tag)
}

#[test]
fn a_tag_without_its_sign_above_the_place_of_its_device_is_that_of_the_plan() {
    assert_eq!(contact("K5", "/27.4", "-K5"), "-K5");
    assert_eq!(contact("150K1", "/150.4", "=A1+S1-150K1:13"), "-150K1");
    // The device is nowhere named, another one is, or no place stands below.
    for (tag, below, coil) in [("K5", "/27.4", "K5"), ("K5", "/27.4", "-K6"), ("K5", "Pump", "-K5"), ("X5", "/27.4", "-X5")] {
        assert_eq!(contact(tag, below, coil), "", "{tag} {below} {coil}");
    }
}

#[test]
fn a_tag_at_the_upper_left_corner_is_that_of_the_symbol() {
    let read = |tag: &str, at: Point, frames: &[Rect], more: &[(&str, Point)]| {
        let groups: Vec<Group> = frames.iter().map(|r| Group { frame: *r, pins: vec![Pin { at: [r[0], r[1]], wire: None, dir: None }], ..Group::default() }).collect();
        let texts = [&[(tag, at)][..], more].concat().into_iter().map(|(s, at)| Text { text: s.into(), at, width: 6.0, size: 2.5, ..Text::default() }).collect();
        let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
        let found = super::read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
        (0..frames.len()).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    let (device, plug) = ([60.0, 50.0, 85.0, 62.0], [60.0, 50.0, 62.0, 55.0]);
    // Ends 1 mm before the symbol and 1 mm above it.
    let at = [53.0, 48.4];
    assert_eq!(read("-P1", at, &[device], &[]), ["-P1"]);
    assert_eq!(read("-X4", at, &[plug], &[]), ["-X4"]);
    // The tag of a plug at a large symbol, one too far away, a second symbol and a second tag as near.
    assert_eq!(read("-X4", at, &[device], &[]), [""]);
    assert_eq!(read("-P1", [50.0, 45.0], &[device], &[]), [""]);
    assert_eq!(read("-P1", at, &[device, [48.0, 35.0, 51.5, 45.0]], &[]), ["", ""]);
    assert_eq!(read("-P1", at, &[device], &[("-P2", [53.0, 65.0])]), [""]);
}

#[test]
fn the_type_in_smaller_letters_below_a_tag_is_no_tag() {
    // Even at the right with the tag above it.
    let of = |tag: &str, x: f64, y: f64, size: f64| {
        let text = |s: &str, at: Point, width: f64, size: f64| Text { text: s.into(), at, width, size, ..Text::default() };
        let texts = vec![text(tag, [50.0, 50.0], 4.0, 2.5), text("KTP16", [x, y], 6.0, size)];
        blocks(&Page { width: 420.0, height: 297.0, texts, ..Page::default() }, Style::Bare).into_iter().map(|b| b.text).collect::<Vec<_>>()
    };
    assert_eq!(of("Q1", 48.0, 52.5, 2.0), ["-Q1"]);
    // What the part is in the line between, and the same distance without one.
    let lines = |between: &str, x: f64| {
        let text = |s: &str, at: Point, width: f64, size: f64| Text { text: s.into(), at, width, size, ..Text::default() };
        let texts = vec![text("Q1", [50.0, 50.0], 4.0, 3.0), text(between, [x, 53.0], 12.0, 2.2), text("KTP16", [49.0, 55.5], 6.0, 2.0)];
        blocks(&Page { width: 420.0, height: 297.0, texts, ..Page::default() }, Style::Bare).into_iter().map(|b| b.text).collect::<Vec<_>>()
    };
    assert_eq!(lines("Main control", 46.0), ["-Q1"]);
    assert_eq!(lines("Main control", 80.0), ["-Q1", "-KTP16"]);
    // The tag of a device without a class for tags alone.
    assert!(of("U1", 48.0, 52.5, 2.0).is_empty());
    // As large, farther below or beside it, and below another text.
    assert_eq!(of("Q1", 48.0, 53.0, 2.5), ["-Q1", "-KTP16"]);
    assert_eq!(of("Q1", 48.0, 57.0, 2.0), ["-Q1", "-KTP16"]);
    assert_eq!(of("Q1", 56.0, 52.5, 2.0), ["-Q1", "-KTP16"]);
    assert_eq!(of("400V", 48.0, 52.5, 2.0), ["-KTP16"]);
}

#[test]
fn a_potential_is_no_place() {
    for s in ["+24V", "+5V", "+12.5V", "+24VDC", "+24vcc"] {
        assert!(!is_place(s), "{s}");
    }
    for s in ["+S1", "+1", "+V1", "+2V1", "+24"] {
        assert!(is_place(s), "{s}");
    }
    // A contact with its tag at the left; the text stands low on the sheet, right above the tag or at the corner of a box.
    let of = |text: &str, at: Point| {
        let page = drawn_page(&sides([40.0, 60.0, 160.0, 160.0]), &[("-K1", [88.0, 104.0]), (text, at)]);
        let group = Group { frame: [100.0, 100.0, 104.0, 108.0], pins: vec![Pin { at: [102.0, 100.0], wire: None, dir: None }, Pin { at: [102.0, 108.0], wire: None, dir: None }], ..Group::default() };
        let found = read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed);
        found.get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    let (low, corner) = ([200.0, 285.0], [28.0, 60.0]);
    assert_eq!([of("+S1", low), of("+5V", low), of("+S2", corner), of("+24V", corner)], ["+S1-K1", "-K1", "+S2-K1", "-K1"]);
}

#[test]
fn a_voltage_with_a_number_is_no_place_but_in_a_whole_tag() {
    assert!(["+24V1", "+24V31", "+12V2"].iter().all(|s| !is_place(s)) && ["+2V1", "+V24", "+24V1A"].iter().all(|s| is_place(s)));
    let of = |tag: &str, text: &str, at: Point| {
        let page = drawn_page(&sides([40.0, 60.0, 160.0, 160.0]), &[(tag, [88.0, 104.0]), (text, at)]);
        let group = Group { frame: [100.0, 100.0, 104.0, 108.0], pins: vec![Pin { at: [102.0, 100.0], wire: None, dir: None }, Pin { at: [102.0, 108.0], wire: None, dir: None }], ..Group::default() };
        read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed).get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    // Low on the sheet, as the one at a conductor right above the title block, and at the corner of a box.
    assert_eq!([of("-K1", "+24V1", [200.0, 285.0]), of("-K1", "+24V1", [28.0, 60.0])], ["-K1", "-K1"]);
    assert_eq!(of("+24V1-K1", "+24V1", [200.0, 285.0]), "+24V1-K1");
}

/// The tag of the symbol in the middle of a sheet with a frame from 40, 60 to 160, 160 and a text with its box.
fn in_frame(dash: &[f64], place: &str, angle: f64, left: f64, top: f64) -> String {
    beside_others(dash, &[(place, angle, left, top)], &[], &[])
}

/// The same with several texts, other frames as the first one, and lines drawn through.
fn beside_others(dash: &[f64], places: &[(&str, f64, f64, f64)], frames: &[Rect], lines: &[(Point, Point)]) -> String {
    let stroke = |dash: &[f64]| Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: dash.to_vec() });
    let line = |(a, b): (Point, Point), dash: &[f64]| Path { segments: vec![Segment::Line(a, b)], stroke: stroke(dash), ..Path::default() };
    let mut page = drawn_page(&[], &[("-K1", [88.0, 104.0])]);
    page.paths = [[40.0, 60.0, 160.0, 160.0]].iter().chain(frames).flat_map(|f| sides(*f)).map(|l| line(l, dash)).collect();
    page.paths.extend(lines.iter().map(|l| line(*l, &[])));
    for (place, angle, left, top) in places {
        let mut text = Text { text: place.to_string(), at: [100.0, 100.0], width: 17.0, size: 2.5, angle: *angle, ..Text::default() };
        let r = text.bounds();
        text.at = [100.0 + left - r[0], 100.0 + top - r[1]];
        page.texts.push(text);
    }
    let group = Group { frame: [100.0, 100.0, 104.0, 108.0], pins: vec![Pin { at: [102.0, 100.0], wire: None, dir: None }, Pin { at: [102.0, 108.0], wire: None, dir: None }], ..Group::default() };
    read(&page, &Drawing { groups: vec![group], ..Drawing::default() }, Style::Signed).get(&0).map_or(String::new(), |t| t.tag.clone())
}

#[test]
fn the_name_of_a_place_above_or_upright_beside_a_frame_of_dashes_holds_in_it() {
    let dash = [4.0, 1.0, 1.0, 1.0];
    assert_eq!(in_frame(&dash, "+DOOR", 0.0, 40.0, 55.0), "+DOOR-K1");
    for angle in [90.0, -90.0] {
        assert_eq!(in_frame(&dash, "+DOOR", angle, 35.0, 60.0), "+DOOR-K1", "{angle}");
    }
    // At a frame drawn through only the text left of the corner counts.
    assert_eq!([in_frame(&[], "+DOOR", 0.0, 40.0, 55.0), in_frame(&[], "+DOOR", -90.0, 35.0, 60.0)], ["-K1", "-K1"]);
    // Farther along the sides, farther away, in the frame, and a voltage.
    for (place, angle, left, top) in [("+DOOR", 0.0, 70.0, 55.0), ("+DOOR", 0.0, 40.0, 48.0), ("+DOOR", 0.0, 41.0, 61.5), ("+DOOR", -90.0, 35.0, 90.0), ("+DOOR", -90.0, 28.0, 60.0), ("+DOOR", -90.0, 41.5, 60.0), ("+24V1", 0.0, 40.0, 55.0)] {
        assert_eq!(in_frame(&dash, place, angle, left, top), "-K1", "{place} {angle} {left} {top}");
    }
}

#[test]
fn a_place_near_a_frame_of_dashes_that_is_of_something_else_does_not_hold_in_it() {
    let dash = [4.0, 1.0, 1.0, 1.0];
    let with = |places: &[(&str, f64, f64, f64)], frames: &[Rect], lines: &[(Point, Point)]| beside_others(&dash, places, frames, lines);
    let above = [("+FIELD", 0.0, 40.0, 56.0)];
    assert_eq!(with(&above, &[], &[]), "+FIELD-K1");
    // Another frame above: with the text in it, and with the text at its foot.
    assert_eq!(with(&[("+FIELD", 0.0, 40.0, 54.5)], &[[40.0, 20.0, 110.0, 58.5]], &[]), "-K1");
    assert_eq!(with(&above, &[[40.0, 20.0, 110.0, 55.0]], &[]), "-K1");
    assert_eq!(with(&above, &[[40.0, 20.0, 110.0, 50.0]], &[]), "+FIELD-K1");
    // One at the left, the text upright between both, nearer to that one; and one far enough away.
    let upright = [("+FIELD", -90.0, 36.5, 60.0)];
    assert_eq!(with(&upright, &[[5.0, 60.0, 36.0, 120.0]], &[]), "-K1");
    assert_eq!(with(&upright, &[[5.0, 60.0, 30.0, 120.0]], &[]), "+FIELD-K1");
    // A conductor that ends above the text, and one between the text and the frame.
    assert_eq!(with(&above, &[], &[([45.0, 20.0], [45.0, 55.5])]), "-K1");
    assert_eq!(with(&above, &[], &[([20.0, 59.7], [90.0, 59.7])]), "-K1");
    // A frame around both changes nothing.
    assert_eq!(with(&above, &[[10.0, 10.0, 300.0, 250.0]], &[]), "+FIELD-K1");
    for potential in ["+PE", "+UB", "+L1", "+V", "+10", "+N"] {
        assert_eq!([with(&[(potential, 0.0, 40.0, 56.0)], &[], &[]), with(&[(potential, -90.0, 36.0, 60.0)], &[], &[])], ["-K1", "-K1"], "{potential}");
    }
    assert_eq!(with(&[("+Pump", 0.0, 40.0, 56.0)], &[], &[]), "+Pump-K1");
}

#[test]
fn the_place_at_the_corner_itself_counts_before_one_above_it() {
    let dash = [4.0, 1.0, 1.0, 1.0];
    let corner = ("+DOOR", 0.0, 22.0, 60.0);
    for dash in [&dash[..], &[]] {
        assert_eq!(beside_others(dash, &[corner], &[], &[]), "+DOOR-K1");
        assert_eq!(beside_others(dash, &[corner, ("+FIELD", 0.0, 40.0, 56.0)], &[], &[]), "+DOOR-K1");
    }
    // Without one there two that differ leave it open.
    assert_eq!(beside_others(&dash, &[("+DOOR", 0.0, 40.0, 56.0), ("+FIELD", -90.0, 36.0, 60.0)], &[], &[]), "-K1");
}

/// Coils 10 mm wide with a conductor above and below, and their tags 8 mm at the right as in the middle between two.
fn coils(at: &[f64], tags: &[(&str, f64)], style: Style) -> Vec<String> {
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y], wire: None, dir: Some(dir) };
    let groups = at.iter().map(|x| Group { frame: [*x, 60.0, x + 10.0, 66.0], pins: vec![pin(x + 5.0, 60.0, Dir::Up), pin(x + 5.0, 66.0, Dir::Down)], ..Group::default() }).collect::<Vec<_>>();
    let texts = tags.iter().map(|(s, x)| Text { text: s.to_string(), at: [*x, 64.0], width: 6.0, size: 3.0, ..Text::default() }).collect();
    let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
    let count = groups.len();
    let found = read(&page, &Drawing { groups, ..Drawing::default() }, style);
    (0..count).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect()
}

#[test]
fn a_row_of_coils_with_their_tags_far_at_the_right_does_not_have_those_of_the_ones_before() {
    // The third one stands a little farther away.
    let at = [50.0, 82.0, 115.0];
    let tags = |names: [&'static str; 3]| [(names[0], 68.0), (names[1], 100.0), (names[2], 133.0)];
    assert_eq!(coils(&at, &tags(["-K1", "-K2", "-K3"]), Style::Signed), ["-K1", "-K2", "-K3"]);
    assert_eq!(coils(&at, &tags(["KM1", "KM2", "KM3"]), Style::Bare), ["-KM1", "-KM2", "-KM3"]);
    assert_eq!(coils(&at, &tags(["4K1", "4K2", "4K3"]), Style::BySheet), ["4K1", "4K2", "4K3"]);
    // The same row with its tags at the left.
    assert_eq!(coils(&at, &[("-K1", 36.0), ("-K2", 68.0), ("-K3", 101.0)], Style::Signed), ["-K1", "-K2", "-K3"]);
}

#[test]
fn cables_and_the_names_of_conductors_are_at_no_place_of_tags() {
    let block = |s: &str, x: f64| Block { text: s.into(), frame: [x, 61.0, x + 6.0, 64.0], terminal: false };
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y], wire: None, dir: Some(dir) };
    let of = |names: [&str; 3], pins: &dyn Fn(f64) -> Vec<Pin>| {
        let groups = [50.0, 82.0, 115.0].map(|x| Group { frame: [x, 60.0, x + 10.0, 66.0], pins: pins(x), ..Group::default() }).to_vec();
        let blocks = [block(names[0], 68.0), block(names[1], 100.0), block(names[2], 133.0)];
        crate::places::assign(&Drawing { groups, ..Drawing::default() }, &[0, 1, 2], &blocks, 3).len()
    };
    let upright = |x: f64| vec![pin(x + 5.0, 60.0, Dir::Up), pin(x + 5.0, 66.0, Dir::Down)];
    assert_eq!(of(["-K1", "-K2", "-K3"], &upright), 3);
    assert_eq!(of(["-W1", "-W2", "-W3"], &upright), 0);
    assert_eq!(of(["-PE1", "-PE2", "-PE3"], &upright), 0);
    // One tag for all of them, and numbers above the conductors that go on to the right.
    assert_eq!(of(["-K1", "-K1", "-K1"], &upright), 0);
    assert_eq!(of(["-K1", "-K2", "-K3"], &|x| vec![pin(x + 10.0, 63.0, Dir::Right)]), 0);
}

#[test]
fn tags_beside_their_own_conductors_are_not_those_of_the_symbols_before() {
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y], wire: None, dir: Some(dir) };
    let columns = [50.0, 70.0, 90.0, 110.0];
    let of = |y: f64| {
        let groups = columns.map(|x| Group { frame: [x, 60.0, x + 8.0, 68.0], pins: vec![pin(x + 4.0, 60.0, Dir::Up), pin(x + 4.0, 68.0, Dir::Down)], ..Group::default() }).to_vec();
        // Each below its symbol, at the left of the conductor that goes on there.
        let blocks = [0, 1, 2, 3].map(|k| Block { text: format!("-K{k}"), frame: [columns[k] - 6.3, y, columns[k] + 2.1, y + 3.0], terminal: false });
        crate::places::assign(&Drawing { groups, ..Drawing::default() }, &[0, 1, 2, 3], &blocks, 4)
    };
    assert!(of(72.0).iter().all(|(g, k)| g == k), "{:?}", of(72.0));
}

#[test]
fn a_terminal_with_its_own_text_is_read_in_plans_without_signs() {
    let of = |texts: [&str; 2], style: Style| {
        let (page, groups) = terminal_row(&[[50.0, 50.0], [80.0, 50.0]], &[(texts[0], [51.5, 49.0]), (texts[1], [81.5, 49.0])]);
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, style);
        [0, 1].map(|g| found.get(&g).map_or(Default::default(), |t| (t.tag.clone(), t.number.clone())))
    };
    let is = |a: [&str; 2], b: [&str; 2]| [a, b].map(|t| (t[0].to_string(), t[1].to_string()));
    assert_eq!(of(["X1:7", "X1:8"], Style::Bare), is(["-X1", "7"], ["-X1", "8"]));
    assert_eq!(of(["2X8:2", "2X8:3"], Style::BySheet), is(["2X8", "2"], ["2X8", "3"]));
    // The connection of a device, a ratio and addresses.
    for s in ["K1:7", "1:7", "I0.2", "X0.2"] {
        assert_eq!(of([s, "X1:8"], Style::Bare)[0], Default::default(), "{s}");
    }
}

#[test]
fn a_text_of_any_class_is_a_tag_where_three_of_a_kind_have_theirs() {
    let at = [50.0, 82.0, 115.0];
    let tags = |names: [&'static str; 3]| [(names[0], 68.0), (names[1], 100.0), (names[2], 133.0)];
    assert_eq!(coils(&at, &tags(["YV1", "YV2", "YV3"]), Style::Bare), ["-YV1", "-YV2", "-YV3"]);
    assert_eq!(coils(&at, &tags(["RQX701", "RQX702", "RQX703"]), Style::BySheet), ["RQX701", "RQX702", "RQX703"]);
    // Two only, one text for all, inputs, and a plan with signs.
    assert_eq!(coils(&at[..2], &tags(["YV1", "YV2", "YV3"])[..2], Style::Bare), ["", ""]);
    assert_eq!(coils(&at, &tags(["YV1", "YV1", "YV1"]), Style::Bare), ["", "", ""]);
    assert_eq!(coils(&at, &tags(["DI1", "DI2", "DI3"]), Style::Bare), ["", "", ""]);
    assert_eq!(coils(&at, &tags(["YV1", "YV2", "YV3"]), Style::Signed), ["", "", ""]);
}

#[test]
fn names_in_the_box_of_a_device_are_a_row_of_its_connections() {
    let page = drawn_page(&[], &[("T1", [62.0, 90.0]), ("T2", [72.0, 90.0]), ("PE", [82.0, 90.0]), ("Q32", [130.0, 90.0])]);
    let names: BTreeMap<(usize, usize), String> = ["T1", "T2", "PE", "Q22", "Q32"].iter().enumerate().map(|(k, s)| ((0, k), s.to_string())).chain([((1, 0), "PE1".to_string())]).collect();
    let row = |name: &str| one_of_a_row(&page, &names, 0, [60.0, 50.0, 120.0, 100.0], name);
    assert!(row("T1") && row("T2"));
    // Alone with its letters, and beside the box, where the next device has its tag.
    assert!(!row("PE") && !row("Q32"));
}

#[test]
fn a_relay_below_a_contactor_does_not_have_its_tag() {
    let of = |text: &str| {
        let texts = [("K3", 70.0, 45.0, 6.0), (text, 44.0, 66.0, 20.0)].map(|(s, x, y, width)| Text { text: s.into(), at: [x, y], width, size: 3.0, ..Text::default() }).to_vec();
        let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
        // A contact and the frame of the contactor, a contact and the frame of the relay.
        let frames = [[44.0, 50.0, 47.0, 59.0], [40.0, 40.0, 80.0, 60.0], [44.0, 70.0, 47.0, 78.0], [40.0, 61.0, 80.0, 80.0]];
        let groups = frames.map(|frame| Group { frame, ..Group::default() }).to_vec();
        let tagged = (0..4).map(|g| (g, Tagged { tag: "-K3".into(), block: Some((page.texts[0].bounds(), Side::Left)), ..Tagged::default() })).collect();
        of_neighbours(&page, &Drawing { groups, ..Drawing::default() }, &BTreeSet::new(), &tagged)
    };
    assert_eq!(of("OL3"), [2, 3]);
    assert_eq!(of("OL3 · 18 A"), [2, 3]);
    // The name of a potential, words, and a tag of the form this plan has.
    for text in ["GND3", "OL3 trips", "KM4"] {
        assert!(of(text).is_empty(), "{text}");
    }
}

#[test]
fn a_numbered_output_is_no_tag() {
    let page = Page { width: 420.0, height: 297.0, texts: ["K1", "COM1", "OUT3", "PE1", "YAG2"].iter().enumerate().map(|(k, s)| Text { text: s.to_string(), at: [50.0, 20.0 * (k + 1) as f64], width: 8.0, size: 3.0, ..Text::default() }).collect(), ..Page::default() };
    assert_eq!(blocks(&page, Style::Bare).iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["-K1", "-PE1", "-YAG2"]);
}

#[test]
fn contacts_on_other_pages_prove_the_tags_beside_the_conductors_of_coils() {
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y], wire: None, dir: Some(dir) };
    let columns = [50.0, 70.0, 90.0, 110.0];
    let groups = columns.map(|x| Group { frame: [x, 60.0, x + 8.0, 68.0], pins: vec![pin(x + 4.0, 60.0, Dir::Up), pin(x + 4.0, 68.0, Dir::Down)], ..Group::default() }).to_vec();
    let d = Drawing { groups, ..Drawing::default() };
    let of = |names: &[&str], elsewhere: &[&str]| {
        // Each below its coil, at the left of the conductor that goes on there, and nearly as close to the coil before.
        let texts = names.iter().enumerate().map(|(k, s)| Text { text: s.to_string(), at: [43.7 + 20.0 * k as f64, 74.4], width: 8.4, size: 3.0, ..Text::default() }).collect();
        let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
        let mut tagged: BTreeMap<usize, Tagged> = (0..4).map(|g| (g, Tagged { names: vec!["A1".into(), "A2".into()], ..Tagged::default() })).collect();
        coils_of_contacts(&page, &d, Style::Signed, &|n| elsewhere.contains(&n), &mut tagged);
        tagged.into_values().map(|t| t.tag).collect::<Vec<_>>()
    };
    let names = ["RQ0.0", "RQ0.1", "RQ0.2", "RQ0.3"];
    assert_eq!(of(&names, &names), ["-RQ0.0", "-RQ0.1", "-RQ0.2", "-RQ0.3"]);
    // The numbers of conductors at the same place: no contact has them, or one that happens to be called so.
    assert_eq!(of(&names, &[]), [""; 4]);
    assert_eq!(of(&names, &names[..2]), [""; 4]);
    // A coil without a text, and one text more than there are coils.
    assert_eq!(of(&names[..3], &names), [""; 4]);
    assert_eq!(of(&["RQ0.0", "RQ0.1", "RQ0.2", "RQ0.3", "RQ0.4"], &names), [""; 4]);
}

#[test]
fn a_coil_shows_no_contact_of_its_device() {
    let group = |pins: usize| Group { pins: vec![Pin { at: [0.0; 2], wire: None, dir: None }; pins], ..Group::default() };
    let d = Drawing { groups: vec![group(2), group(2), group(1)], ..Drawing::default() };
    let tagged = |tag: &str, names: [&str; 2]| Tagged { tag: tag.into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    let all = BTreeMap::from([(0, tagged("=A-K1", ["13", "14"])), (1, tagged("-K2", ["A1", "A2"])), (2, tagged("-K3", ["", ""]))]);
    assert_eq!(contact_names(&d, &all), BTreeSet::from(["K1".to_string()]));
}

#[test]
fn two_contacts_with_a_tag_at_each_side_do_not_take_those_of_the_next_devices() {
    let wire = |a: Point, b: Point| crate::wires::Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    // Two contacts of overload relays with a line to their drive at the left, `long` from the contact.
    let of = |long: f64| {
        let xs = [100.0, 190.0];
        let wires: Vec<_> = xs.iter().map(|x| wire([x - long, 53.0], [*x, 53.0])).collect();
        let pin = |at: Point, wire: Option<usize>, dir: Dir| Pin { at, wire, dir: Some(dir) };
        let groups = xs.iter().enumerate().map(|(k, x)| Group { frame: [*x, 50.0, x + 3.0, 60.0], pins: vec![pin([x + 1.0, 50.0], None, Dir::Up), pin([x + 1.0, 60.0], None, Dir::Down), pin([*x, 53.0], Some(k), Dir::Left)], ..Group::default() }).collect();
        let wiring = Wiring { wires, nets: vec![crate::wires::Net { wires: vec![0], ends: Vec::new(), real: true }, crate::wires::Net { wires: vec![1], ends: Vec::new(), real: true }], net_of: vec![0, 1], ..Wiring::default() };
        // The own tag at the left behind the drive, that of the next device nearer at the right.
        let block = |s: &str, x: f64, y: f64| Block { text: s.into(), frame: [x, y, x + 9.0, y + 3.8], terminal: false };
        let blocks = [block("-F1", 83.0, 49.5), block("-S1", 105.0, 46.0), block("-F2", 173.0, 49.5), block("-S2", 195.0, 46.0)];
        crate::places::assign(&Drawing { groups, wiring, ..Drawing::default() }, &[0, 1], &blocks, 4)
    };
    // Which of the two places is that of the tags is not told.
    assert!(of(3.0).is_empty());
    // Beside a conductor that goes on they may be its number.
    assert_eq!(of(30.0), BTreeMap::from([(0, 1), (1, 3)]));
}

/// The tags of symbols with these frames, each with a connection at its upper and its lower side.
fn in_a_column(frames: &[Rect], texts: &[(&str, Point)], style: Style) -> Vec<String> {
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y], wire: None, dir: Some(dir) };
    let groups = frames.iter().map(|r| Group { frame: *r, pins: vec![pin(r[0] + 1.0, r[1], Dir::Up), pin(r[0] + 1.0, r[3], Dir::Down)], ..Group::default() }).collect();
    let texts = texts.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 6.0, size: 2.5, ..Text::default() }).collect();
    let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
    let found = read(&page, &Drawing { groups, ..Drawing::default() }, style);
    (0..frames.len()).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect()
}

#[test]
fn a_tag_far_above_is_not_that_of_a_symbol() {
    let at = |y: f64| [100.0, y, 104.0, y + 6.0];
    // Right above its symbol, and that of a device whose drawing is not read.
    assert_eq!(in_a_column(&[at(52.0)], &[("-K1", [98.0, 50.0])], Style::Signed), ["-K1"]);
    assert_eq!(in_a_column(&[at(80.0)], &[("-K1", [98.0, 50.0])], Style::Signed), [""]);
    assert_eq!(in_a_column(&[at(80.0)], &[("12K1", [98.0, 50.0])], Style::BySheet), [""]);
    // The next device below the first one, and the poles of one.
    assert_eq!(in_a_column(&[at(52.0), at(85.0)], &[("-K1", [98.0, 50.0])], Style::Signed), ["-K1", ""]);
    assert_eq!(in_a_column(&[at(52.0), at(62.0), at(72.0)], &[("-K1", [98.0, 50.0])], Style::Signed), ["-K1"; 3]);
}

#[test]
fn a_tag_of_several_devices_leaves_the_others_theirs() {
    let (upper, lower) = ([100.0, 40.0, 104.0, 46.0], [110.0, 56.0, 114.0, 60.0]);
    let of = |below: &str| in_a_column(&[upper, lower], &[("-T1", [107.0, 46.0]), (below, [109.0, 63.5])], Style::Signed);
    assert_eq!(of("-C1/C2/C3")[1], "");
    assert_eq!(of("-C1")[1], "-C1");
    for s in ["-C1/C2", "=A1+S1-C1/C2/C3"] {
        assert!(of_several(s));
    }
    // A reference, a connection and parts of another kind.
    for s in ["-C1/2", "-K1/A1", "C1/C2", "-C1/", "-C1", "-C/C", "1/-C2"] {
        assert!(!of_several(s), "{s}");
    }
}

#[test]
fn of_two_tags_below_a_column_none_is_taken_by_the_last_symbol() {
    let at = |y: f64| [100.0, y, 110.0, y + 4.5];
    let column = [at(50.0), at(55.3), at(60.6)];
    let of = |frames: &[Rect], texts: &[(&str, Point)]| in_a_column(frames, texts, Style::Signed);
    let (one, two, three) = (("-C1", [101.0, 48.5]), ("-C2", [101.0, 68.0]), ("-C3", [102.5, 71.1]));
    assert_eq!(of(&column, &[one, two, three])[2], "");
    // With one tag below, or one of another kind under it, and a symbol alone.
    assert_eq!(of(&column, &[one, two])[2], "-C2");
    assert_eq!(of(&column, &[one, two, ("-R3", [102.5, 71.1])])[2], "-C2");
    assert_eq!(of(&column[2..], &[two, three])[0], "-C2");
}

#[test]
fn a_tag_above_a_box_is_that_of_the_connections_at_its_lower_edge() {
    let (device, pin) = ([95.0, 53.0, 130.0, 80.0], [100.0, 79.9, 102.0, 83.0]);
    assert_eq!(in_a_column(&[device, pin], &[("-A1", [97.0, 50.0])], Style::Signed), ["-A1", "-A1"]);
    // A symbol below the box that does not touch it.
    assert_eq!(in_a_column(&[device, [100.0, 95.0, 102.0, 98.0]], &[("-A1", [97.0, 50.0])], Style::Signed), ["-A1", ""]);
}

#[test]
fn a_device_between_a_symbol_and_a_tag_keeps_them_apart() {
    // A coil with its tag beside it below a contact, and the contacts of the coil listed below that.
    let (contact, coil, listed) = ([100.0, 50.0, 102.0, 56.0], [97.0, 62.0, 105.0, 67.0], [96.0, 71.0, 106.0, 73.0]);
    let tags = [("-K2", [101.0, 46.0]), ("-K1", [88.0, 65.0])];
    let found = in_a_column(&[contact, coil, listed], &tags, Style::Signed);
    assert_eq!(found[..2], ["-K2", "-K1"]);
    assert_ne!(found[2], "-K2");
}

#[test]
fn a_tag_named_by_its_sheet_right_behind_a_symbol_is_its_own() {
    // Contacts of different kinds in a row, each with its tag 1.5 mm at its right and nearer to it than the one before.
    let frames = [[50.0, 60.0, 52.0, 70.0], [70.0, 60.0, 76.0, 71.0], [96.0, 60.0, 107.0, 70.5]];
    let row = |names: [&'static str; 3]| [(names[0], [53.5, 66.0]), (names[1], [77.5, 66.0]), (names[2], [108.5, 66.0])];
    assert_eq!(in_a_column(&frames, &row(["13K2", "12S1", "12S3"]), Style::BySheet), ["13K2", "12S1", "12S3"]);
    // As near to the next one: not told.
    let found = in_a_column(&[frames[0], [61.0, 60.0, 67.0, 71.0]], &[("13K2", [53.5, 66.0])], Style::BySheet);
    assert_ne!(found[0], "13K2");
}

#[test]
fn a_connection_on_the_edge_of_a_box_is_that_of_its_device() {
    // The box of a device, a circle with a line from there to `end`, and another tag nearer to these.
    let tag = |near: &[(&str, Point)], c: Point, end: Point| {
        let mut page = drawn_page(&sides([60.0, 50.0, 120.0, 90.0]), &[&[("-U1", [47.0, 54.0])][..], near].concat());
        let n = page.paths.len();
        let from = [c[0], c[1] + 0.5 * (end[1] - c[1]).signum()];
        page.paths.push(crate::page::Path { segments: vec![Segment::Circle { c, r: 0.5 }], ..Default::default() });
        page.paths.push(crate::page::Path { segments: vec![Segment::Line(from, end)], ..Default::default() });
        let frame = [c[0] - 0.5, (c[1] - 0.5).min(end[1]), c[0] + 0.5, (c[1] + 0.5).max(end[1])];
        let groups = vec![Group { frame, paths: vec![n, n + 1], pins: vec![Pin { at: end, wire: None, dir: None }], ..Group::default() }];
        read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed).get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    assert_eq!(tag(&[("-K1", [78.0, 38.0])], [80.0, 50.0], [80.0, 43.0]), "-U1");
    // At the lower edge, with the tag of the cable there.
    assert_eq!(tag(&[("-W1", [58.0, 94.5])], [80.0, 90.0], [80.0, 97.0]), "-U1");
    // A terminal of a strip, and a circle off the edge.
    assert_ne!(tag(&[("-X1", [78.0, 38.0])], [80.0, 50.0], [80.0, 43.0]), "-U1");
    assert_ne!(tag(&[("-K1", [78.0, 38.0])], [80.0, 46.0], [80.0, 43.0]), "-U1");
}

#[test]
fn a_name_in_a_row_stays_when_a_circle_in_the_box_took_it_for_its_tag() {
    let group = |frame: Rect, pins: &[Point]| Group { frame, pins: pins.iter().map(|at| Pin { at: *at, wire: None, dir: None }).collect(), ..Group::default() };
    let names = |texts: &[(&str, f64)]| {
        let texts = texts.iter().map(|(s, x)| Text { text: s.to_string(), at: [*x, 98.0], width: 3.0, size: 2.0, ..Text::default() }).collect();
        let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
        let groups = vec![group([60.0, 50.0, 120.0, 100.0], &[[71.0, 100.0], [91.0, 100.0], [111.0, 100.0]]), group([74.0, 95.0, 75.5, 96.5], &[[74.7, 96.5]])];
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Bare);
        (found[&1].tag.clone(), found[&0].names.clone())
    };
    assert_eq!(names(&[("T1", 70.0), ("T2", 90.0), ("T3", 110.0)]), ("-T1".to_string(), ["T1", "T2", "T3"].map(String::from).to_vec()));
}

/// The strips and numbers of terminals 2 mm wide at `xs`, 50 to 55 mm from the top, from upright texts right of them.
fn upright_strips(xs: &[f64], texts: &[(&str, f64, f64)], style: Style) -> Vec<String> {
    let pin = |x: f64, y: f64, dir: Dir| Pin { at: [x, y], wire: None, dir: Some(dir) };
    let groups = xs.iter().map(|x| Group { frame: [*x, 50.0, x + 2.0, 55.0], pins: vec![pin(x + 1.0, 50.0, Dir::Up), pin(x + 1.0, 55.0, Dir::Down)], ..Group::default() }).collect();
    let texts = texts.iter().map(|(s, x, y)| Text { text: s.to_string(), at: [*x, *y], width: 8.0, size: 2.0, angle: 270.0, ..Text::default() }).collect();
    let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
    let found = read(&page, &Drawing { groups, ..Drawing::default() }, style);
    (0..xs.len()).map(|g| found.get(&g).map_or(String::new(), |t| format!("{} {}", t.tag, t.number))).collect()
}

#[test]
fn an_upright_text_at_the_middle_of_a_terminal_is_its_own_though_longer() {
    for style in [Style::Signed, Style::Bare] {
        assert_eq!(upright_strips(&[50.0, 70.0], &[("X3:5", 55.0, 56.5), ("X3:25", 75.0, 56.5)], style), ["-X3 5", "-X3 25"]);
    }
    // It runs past the terminal to something below it.
    assert_eq!(upright_strips(&[50.0], &[("X3:5", 55.0, 57.8)], Style::Bare), [""]);
}

#[test]
fn a_hyphen_between_strip_and_number_is_read_where_no_number_stands_beside() {
    let of = |s: &str| strip_hyphen_number(s).map(|(a, b)| format!("{a} {b}"));
    assert_eq!((of("X1-7").as_deref(), of("X12-3.1").as_deref()), (Some("-X1 7"), Some("-X12 3.1")));
    for s in ["-X24-2", "X-2", "X1-A", "X1-1234", "X1-3.", "K1-7", "X1-2-3"] {
        assert_eq!(of(s), None, "{s}");
    }
    assert_eq!(upright_strips(&[50.0, 70.0], &[("X1-7", 55.0, 56.5), ("X2-3.1", 75.0, 56.5)], Style::Bare), ["-X1 7", "-X2 3.1"]);
    // Two strips called `X24-1` and `X24-2`, and the numbers of their terminals.
    let found = upright_strips(&[50.0, 70.0], &[("X24-1", 55.0, 56.5), ("3", 49.5, 53.0), ("X24-2", 75.0, 56.5), ("4", 69.5, 53.0)], Style::Bare);
    assert!(found.iter().all(|t| !t.starts_with("-X24 ")), "{found:?}");
}

#[test]
fn a_row_of_terminals_has_the_tag_before_the_first_one() {
    let at = |xs: &[f64]| xs.iter().map(|x| [*x, 50.0]).collect::<Vec<_>>();
    let tags = |xs: &[f64], texts: &[(&str, Point)], others: &[(usize, &str)]| {
        let (page, groups) = terminal_row(&at(xs), texts);
        let all: Vec<usize> = (0..groups.len()).collect();
        let tagged = others.iter().map(|(g, s)| (*g, Tagged { tag: s.to_string(), ..Tagged::default() })).collect();
        let found = crate::rows::find(&page, &Drawing { groups, ..Drawing::default() }, &all, &blocks(&page, Style::Signed), &BTreeSet::from([9]), &tagged);
        found.into_iter().flat_map(|r| r.new).collect::<Vec<_>>()
    };
    let xs = [60.0, 90.0, 120.0];
    let row = [("-X3", [50.0, 51.0]), ("2", [61.0, 53.0]), ("4", [91.0, 53.0]), ("6", [121.0, 53.0])];
    assert_eq!(tags(&xs, &row, &[]), [0, 1, 2]);
    assert_eq!(tags(&xs, &row, &[(0, "=A+B-X3"), (2, "-S6")]), [1, 2]);
    // The first one is that of something else.
    assert!(tags(&xs, &row, &[(0, "-A1")]).is_empty());
    // One without a number ends the row, one number twice makes none.
    assert_eq!(tags(&[60.0, 90.0, 105.0, 120.0], &row, &[]), [0, 1]);
    assert!(tags(&xs, &[row[0], row[1], ("2", [91.0, 53.0]), row[3]], &[]).is_empty());
    // Another strip in the row, and a tag too far before it.
    assert_eq!(tags(&xs, &[&row[..], &[("-X4", [112.0, 51.0])]].concat(), &[]), [0, 1]);
    assert!(tags(&xs, &[("-X3", [35.0, 51.0]), row[1], row[2], row[3]], &[]).is_empty());
    // In the box of a device the circles are its connections.
    let (page, mut groups) = terminal_row(&at(&xs), &row);
    groups.push(Group { frame: [40.0, 40.0, 130.0, 60.0], ..Group::default() });
    let found = crate::rows::find(&page, &Drawing { groups, ..Drawing::default() }, &[0, 1, 2, 3], &blocks(&page, Style::Signed), &BTreeSet::new(), &BTreeMap::new());
    assert!(found.is_empty());
}

#[test]
fn long_numbers_in_a_narrow_row_are_read_by_their_place() {
    // Each begins at its terminal and ends just before the next one.
    let of = |texts: &[(&str, Point)]| {
        let (page, groups) = terminal_row(&[[60.0, 50.0], [65.0, 50.0], [70.0, 50.0]], texts);
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
        (0..3).map(|g| found.get(&g).map_or(String::new(), |t| format!("{} {}", t.tag, t.number))).collect::<Vec<_>>()
    };
    let row = [("-X1", [50.0, 51.0]), ("100", [60.3, 48.5]), ("101", [65.3, 48.5]), ("N12", [70.3, 48.5])];
    assert_eq!(of(&row), ["-X1 100", "-X1 101", "-X1 N12"]);
    // A second row of numbers below: which one is theirs is not told.
    let below = [("7", [60.3, 53.9]), ("8", [65.3, 53.9]), ("9", [70.3, 53.9])];
    assert!(!of(&[&row[..], &below[..]].concat()).contains(&"-X1 100".to_string()));
}

#[test]
fn a_minus_before_the_name_of_a_potential_makes_no_tag() {
    let found = |texts: &[(&str, Point)], style: Style| blocks(&drawn_page(&[], texts), style).into_iter().map(|b| b.text).collect::<Vec<_>>();
    let poles = [("+UP", [60.0, 50.0]), ("-UP", [60.0, 80.0])];
    assert_eq!(found(&poles, Style::Signed), [""]);
    assert!(found(&poles, Style::Bare).is_empty());
    // Without its other pole, far from it, and with a number.
    assert_eq!(found(&poles[1..], Style::Signed), ["-UP"]);
    assert_eq!(found(&[poles[0], ("-UP", [60.0, 110.0])], Style::Signed), ["-UP"]);
    assert_eq!(found(&[("+A1", [60.0, 50.0]), ("-A1", [60.0, 80.0])], Style::Signed), ["-A1"]);
}

#[test]
fn in_the_box_of_a_drive_only_its_control_unit_has_another_tag() {
    // The box of a drive with a smaller one at its right, and connections at the upper left, far below the tag, at the lower
    // edge and in the smaller box.
    let whole = [40.0, 50.0, 300.0, 120.0];
    let tags = |inner: Option<Rect>| {
        let page = drawn_page(&sides(whole), &[("-U1", [41.0, 48.0]), ("-U2", [200.0, 80.0])]);
        let group = |x: f64, y: f64| Group { frame: [x, y, x + 1.5, y + 3.5], pins: vec![Pin { at: [x, y], wire: None, dir: None }], ..Group::default() };
        let mut groups = vec![group(50.0, 50.0), group(50.0, 116.5), group(100.0, 116.5), group(210.0, 116.5)];
        groups.extend(inner.map(|frame| Group { frame, ..Group::default() }));
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
        (0..4).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    let found = tags(Some([150.0, 50.0, 290.0, 120.0]));
    assert_eq!(found[..3], ["-U1", "-U1", "-U1"]);
    assert_ne!(found[3], "-U1");
    // Without a box of its own around the other tag, or with one nearly as large, it is not clear what is whose.
    for inner in [None, Some([45.0, 50.0, 300.0, 120.0])] {
        assert_eq!(tags(inner)[2], "");
    }
}

#[test]
fn a_motor_with_a_brake_in_its_box_has_its_own_connections() {
    let (whole, brake) = ([60.0, 50.0, 300.0, 90.0], [240.0, 60.0, 290.0, 76.0]);
    let tags = |lines: Vec<(Point, Point)>, inner: &str| {
        let page = drawn_page(&[sides(whole), lines].concat(), &[("-M1", [46.0, 55.0]), (inner, [226.0, 66.0])]);
        let group = |x: f64, y: f64| Group { frame: [x, y, x + 6.0, y + 6.0], pins: vec![Pin { at: [x, y], wire: None, dir: None }], ..Group::default() };
        let groups = vec![group(90.0, 60.0), group(160.0, 78.0), group(260.0, 62.0)];
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed);
        (0..3).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    assert_eq!(tags(sides(brake), "-Y2"), ["-M1", "-M1", "-Y2"]);
    // No box beside the other tag, an open one, and one that goes on beyond that of the motor.
    for lines in [vec![], sides(brake)[1..].to_vec(), sides([240.0, 60.0, 290.0, 100.0])] {
        assert_eq!(tags(lines, "-Y2")[1], "");
    }
}

#[test]
fn the_power_of_a_lamp_is_no_connection() {
    assert!(["36W", "100W"].iter().all(|s| !connection_name(s)));
    assert!(["1W", "2W", "W1", "24V"].iter().all(|s| connection_name(s)));
}

#[test]
fn only_a_number_with_its_unit_behind_it_is_a_value() {
    let text = |s: &str, at: Point, size: f64| Text { text: s.to_string(), at, width: 1.2 * s.len() as f64, size, ..Text::default() };
    let value = |s: &str, unit: Text| Units::of(&Page { width: 420.0, height: 297.0, texts: vec![unit], ..Page::default() }).is_value(&text(s, [50.0, 50.0], 2.0));
    let amps = |x: f64, size: f64| text("A", [x, 50.0], size);
    assert!(value("0.40", amps(55.3, 2.0)));
    // The unit before it, too far behind it, in another size and upright.
    assert!(!value("0.40", amps(48.0, 2.0)) && !value("0.40", amps(57.5, 2.0)) && !value("0.40", amps(55.3, 3.5)));
    assert!(!value("0.40", Text { angle: 90.0, ..amps(55.3, 2.0) }));
    // Names with a point in them.
    assert!(!value("A1.2", amps(55.3, 2.0)) && !value("12.A", amps(55.3, 2.0)));
    // An upright one.
    let page = Page { width: 420.0, height: 297.0, texts: vec![amps(55.3, 2.0)], ..Page::default() };
    assert!(!Units::of(&page).is_value(&Text { angle: 90.0, ..text("0.40", [50.0, 50.0], 2.0) }));
}

#[test]
fn a_wave_is_made_of_curves_right_behind_its_number() {
    let arc = |x: f64| Segment::Arc { c: [x, 49.3], a: [x - 0.4, 49.3], b: [x + 0.4, 49.3], r: 0.4, start: 180.0, end: 360.0 };
    let phases = |s: &str, segments: Vec<Segment>| {
        let t = Text { text: s.into(), at: [50.0, 50.0], width: 1.2, size: 2.0, ..Text::default() };
        let paths = segments.into_iter().map(|s| crate::page::Path { segments: vec![s], ..Default::default() }).collect();
        Units::of(&Page { width: 420.0, height: 297.0, paths, ..Page::default() }).is_value(&t)
    };
    assert!(phases("3", vec![arc(51.9), arc(52.7)]) && phases("1", vec![arc(51.9), arc(52.7)]));
    // Another number, lines instead of curves, farther behind, and below the number.
    assert!(!phases("5", vec![arc(51.9), arc(52.7)]));
    assert!(!phases("3", vec![Segment::Line([51.5, 49.3], [52.3, 49.0]), Segment::Line([52.3, 49.0], [53.1, 49.3])]));
    assert!(!phases("3", vec![arc(53.5), arc(54.3)]));
    assert!(!phases("3", vec![Segment::Arc { c: [51.9, 60.0], a: [51.5, 60.0], b: [53.1, 60.0], r: 0.4, start: 180.0, end: 360.0 }]));
}

#[test]
fn a_rating_is_digits_before_its_unit() {
    assert!(["1A", "2.5A", "220V"].iter().all(|s| is_rating(s)));
    assert!(["0V", "1E3A", "A", "X1A", "12", "1W"].iter().all(|s| !is_rating(s)));
}

#[test]
fn the_box_of_another_device_lies_within_that_of_the_first_and_is_no_sign() {
    let whole = [40.0, 50.0, 300.0, 120.0];
    let tag = |inner: Rect| {
        let page = drawn_page(&sides(whole), &[("-U1", [41.0, 48.0]), ("-U2", [200.0, 80.0])]);
        let at = Group { frame: [100.0, 116.5, 101.5, 120.0], pins: vec![Pin { at: [100.0, 116.5], wire: None, dir: None }], ..Group::default() };
        let groups = vec![at, Group { frame: inner, ..Group::default() }];
        read(&page, &Drawing { groups, ..Drawing::default() }, Style::Signed).get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    assert_eq!(tag([150.0, 55.0, 290.0, 115.0]), "-U1");
    // One that goes on beyond it, and a frame around the text alone.
    assert_eq!(tag([150.0, 40.0, 290.0, 115.0]), "");
    assert_eq!(tag([198.0, 75.0, 214.0, 81.5]), "");
}

#[test]
fn what_would_be_a_rating_is_a_number_in_a_plug() {
    let text = Text { text: "1A".into(), at: [111.0, 104.0], width: 2.4, size: 2.0, ..Text::default() };
    let page = Page { width: 420.0, height: 297.0, texts: vec![text], ..Page::default() };
    let pins = [[100.0, 105.0], [110.0, 105.0]].map(|at| Pin { at, wire: None, dir: None }).to_vec();
    let d = Drawing { groups: vec![Group { frame: [100.0, 100.0, 110.0, 110.0], pins, ..Group::default() }], ..Drawing::default() };
    let names = |plugs: &[(usize, String)]| {
        let mut naming = Naming { page: &page, drawing: &d, unclear: Vec::new(), second: Vec::new() };
        naming.names(&[0], &plugs.iter().cloned().collect()).into_values().collect::<Vec<_>>()
    };
    assert!(names(&[]).is_empty());
    assert_eq!(names(&[(0, "X1".to_string())]), ["1A"]);
}

#[test]
fn a_terminal_at_two_poles_is_no_part_of_the_device() {
    let found = |circles: &[Point], others: &[Rect], tag: &str, tagged: &[usize]| {
        let (page, mut groups) = terminal_row(circles, &[]);
        groups.extend(others.iter().map(|r| Group { frame: *r, ..Group::default() }));
        let all: Vec<usize> = (0..groups.len()).collect();
        let out = tagged.iter().map(|g| (*g, Tagged { tag: tag.into(), ..Tagged::default() })).collect();
        poles(&page, &Drawing { groups, ..Drawing::default() }, &all, &out).into_iter().map(|p| p.0).collect::<Vec<_>>()
    };
    // Two poles, a terminal and the release below both of them.
    let device = [[10.0, 10.0, 20.0, 20.0], [18.0, 10.0, 28.0, 20.0], [12.0, 20.0, 26.0, 25.0]];
    assert_eq!(found(&[[19.0, 20.5]], &device, "-F1", &[1, 2]), [3]);
    // Two terminals of a strip at something else, and two connections of a device at its box.
    let row = [[19.0, 20.5], [24.0, 20.5]];
    assert!(found(&row, &device[2..], "-X1", &[0, 1]).is_empty());
    assert_eq!(found(&row, &device[2..], "-K1", &[0, 1]), [2]);
}

#[test]
fn a_strip_named_by_its_sheet_is_that_of_the_terminals_nearest_to_its_tag() {
    let tags = |at: &[Point], texts: &[(&str, Point)], device: Option<Rect>| {
        let (page, mut groups) = terminal_row(at, texts);
        groups.extend(device.map(|r| Group { frame: r, pins: vec![Pin { at: [r[0], r[1]], wire: None, dir: None }], ..Group::default() }));
        let found = read(&page, &Drawing { groups, ..Drawing::default() }, Style::BySheet);
        (0..at.len()).map(|g| found.get(&g).map_or(String::new(), |t| t.tag.clone())).collect::<Vec<_>>()
    };
    // A row behind its tag up to the next one; the last terminal is too far away.
    let row = [[50.0, 50.0], [57.0, 50.0], [64.0, 50.0], [94.0, 50.0], [101.0, 50.0], [125.0, 50.0]];
    assert_eq!(tags(&row, &[("1A107", [43.0, 51.0]), ("2A107", [87.0, 51.0])], None), ["1A107", "1A107", "1A107", "2A107", "2A107", ""]);
    // Each tag at the right of its terminal.
    assert_eq!(tags(&[[50.0, 50.0], [70.0, 50.0]], &[("3A1", [53.0, 51.0]), ("1A1", [73.0, 51.0])], None), ["3A1", "1A1"]);
    // In the middle between two, and right at a device.
    assert_eq!(tags(&[[50.0, 50.0], [60.0, 50.0]], &[("3A1", [53.0, 51.0])], None), ["", ""]);
    assert_eq!(tags(&[[50.0, 50.0]], &[("3S1", [43.0, 51.0])], Some([30.0, 45.0, 42.8, 55.0])), [""]);
}

#[test]
fn thousands_of_tags_are_read_in_time() {
    let text = |k: u32| Text { text: format!("-K{}", k % 3000), at: [10.0 + f64::from(k % 200) * 2.0, 10.0 + f64::from(k / 200) * 2.0], width: 6.0, size: 1.5, ..Text::default() };
    let page = Page { width: 420.0, height: 297.0, texts: (0..10_000).map(text).collect(), ..Page::default() };
    let started = std::time::Instant::now();
    let blocks = blocks(&page, Style::Signed);
    assert_eq!((blocks.len(), cable_tags(&page, &Wiring::default(), &blocks).len()), (10_000, 0));
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(3)), "{:?}", started.elapsed());
}

#[test]
fn thousands_of_symbols_with_a_tag_each_find_their_place_in_time() {
    // Two sizes of symbols by turns, each with its tag at the left.
    let frames = (0..3000).map(|k| [50.0 + f64::from(k % 50) * 30.0, 50.0 + f64::from(k / 50) * 30.0, 8.0 + f64::from(k % 2) * 4.0]);
    let groups: Vec<Group> = frames.clone().map(|[x, y, w]| Group { frame: [x, y, x + w, y + 8.0], ..Group::default() }).collect();
    let blocks: Vec<Block> = frames.enumerate().map(|(k, [x, y, _])| Block { text: format!("-K{k}"), frame: [x - 8.0, y + 2.0, x - 2.0, y + 5.0], terminal: false }).collect();
    let started = std::time::Instant::now();
    let found = crate::places::assign(&Drawing { groups, ..Drawing::default() }, &(0..3000).collect::<Vec<_>>(), &blocks, 3000);
    assert!(found.len() == 3000 && found.iter().all(|(g, k)| g == k), "{} tags", found.len());
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(4)), "{:?}", started.elapsed());
}

#[test]
fn a_text_beside_thousands_of_connections_is_the_name_of_none() {
    let text = Text { text: "13".into(), at: [111.0, 104.0], width: 2.4, size: 2.0, ..Text::default() };
    let page = Page { width: 420.0, height: 297.0, texts: vec![text], ..Page::default() };
    let pin = |k: u32| Pin { at: [109.0 + f64::from(k % 100) * 0.015, 103.0 + f64::from(k / 100) * 0.015], wire: None, dir: None };
    let d = Drawing { groups: (0..10_000).map(|k| Group { frame: [100.0, 100.0, 110.0, 110.0], pins: vec![pin(k)], ..Group::default() }).collect(), ..Drawing::default() };
    let mut naming = Naming { page: &page, drawing: &d, unclear: Vec::new(), second: Vec::new() };
    let started = std::time::Instant::now();
    assert!(naming.names(&(0..10_000).collect::<Vec<_>>(), &(0..10_000).map(|g| (g, "X1".to_string())).collect()).is_empty());
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(1)), "{:?}", started.elapsed());
}

#[test]
fn symbols_right_above_each_other_have_the_tags_on_their_level() {
    let symbols = [(0, [100.0, 50.0, 101.4, 54.7]), (1, [100.0, 54.7, 101.4, 59.4])];
    let block = |text: &str, x: f64, y: f64| Block { text: text.into(), frame: [x, y, x + 6.0, y + 2.5], terminal: false };
    let of = |blocks: &[Block], strips: &[Strip]| own(&symbols, blocks, strips).0.into_iter().collect::<Vec<_>>();
    let both = [block("2P1", 103.0, 51.2), block("2A1", 104.0, 56.5)];
    assert_eq!(of(&both, &[]), [(0, 0), (1, 1)]);
    // Too far away, another tag at the left, the text of a strip there, and one symbol more beside the tag.
    assert_eq!(of(&[block("2P1", 105.0, 51.2), both[1].clone()], &[]), [(1, 1)]);
    assert_eq!(of(&[both[0].clone(), both[1].clone(), block("4P1", 92.0, 51.2)], &[]), [(1, 1)]);
    assert_eq!(of(&both, &[strip("-X1:7", [92.0, 51.2, 98.0, 53.6], true)]), [(1, 1)]);
    let beside = [symbols[0], symbols[1], (2, [110.0, 50.0, 111.4, 54.7])];
    assert!(!own(&beside, &both, &[]).0.contains_key(&0));
    // A fuse below its tag, nearer than the bend of a conductor on the level of the text.
    let fuse = [(0, [100.0, 50.0, 101.4, 54.7]), (1, [103.0, 55.0, 109.0, 58.0])];
    assert!(!own(&fuse, &[block("F2", 103.2, 51.2)], &[]).0.contains_key(&0));
}

#[test]
fn a_dot_between_strip_and_number_is_read_at_terminals_alone() {
    let of = |s: &str| strip_dot_number(s).map(|(a, b)| format!("{a} {b}"));
    assert_eq!((of("X0.2").as_deref(), of("X1.10").as_deref()), (Some("-X0 2"), Some("-X1 10")));
    assert!(["X.2", "X1.", "I0.2", "X1.2.3", "X1.A", "-X1.2"].iter().all(|s| of(s).is_none()));
    // Small circles in a row with a text at the upper left of each, and with one or two conductors.
    let read = |names: &[&str], pins: usize| {
        let (mut page, mut d) = (Page { width: 420.0, height: 297.0, ..Page::default() }, Drawing::default());
        for (k, s) in names.iter().enumerate() {
            let x = 50.0 + 20.0 * k as f64;
            page.paths.push(crate::page::Path { segments: vec![Segment::Circle { c: [x, 50.0], r: 0.9 }], stroke: Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: Vec::new() }), ..Default::default() });
            page.texts.push(Text { text: s.to_string(), at: [x - 7.0, 48.0], width: 4.9, size: 2.4, ..Text::default() });
            let all = [Pin { at: [x, 49.1], wire: None, dir: Some(Dir::Up) }, Pin { at: [x, 50.9], wire: None, dir: Some(Dir::Down) }];
            d.groups.push(Group { frame: [x - 0.9, 49.1, x + 0.9, 50.9], paths: vec![k], pins: all.into_iter().take(pins).collect(), ..Group::default() });
        }
        let found = super::read(&page, &d, Style::Bare);
        (0..names.len()).map(|g| found.get(&g).map_or(String::new(), |t| format!("{} {}", t.tag, t.number))).collect::<Vec<_>>()
    };
    assert_eq!(read(&["X0.1", "X0.2", "X1.10"], 2), ["-X0 1", "-X0 2", "-X1 10"]);
    assert!(read(&["X0.1", "X0.2", "X1.10"], 1).iter().all(|s| !s.contains("-X")));
    assert!(read(&["X0.1", "X0.2"], 2).iter().all(|s| !s.contains("-X")));
}

#[test]
fn a_tag_with_what_the_device_is_behind_it_is_that_of_the_symbol_beside_it() {
    let pin = |x: f64, y: f64| Pin { at: [x, y], wire: None, dir: None };
    let of = |texts: &[(&str, Point)]| {
        let at = |x: f64| Group { frame: [x, 60.0, x + 4.0, 76.0], pins: vec![pin(x + 2.0, 60.0), pin(x + 2.0, 76.0)], ..Group::default() };
        let texts = [texts, &[("K9", [155.0, 69.0])]].concat().iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 1.5 * s.chars().count() as f64, size: 2.5, ..Text::default() }).collect();
        let page = Page { width: 420.0, height: 297.0, texts, ..Page::default() };
        let found = read(&page, &Drawing { groups: vec![at(50.0), at(150.0)], ..Drawing::default() }, Style::Bare);
        found.get(&0).map_or(String::new(), |t| t.tag.clone())
    };
    for (s, tag) in [("F4 · thermostat", "-F4"), ("KT1: delay", "-KT1"), ("B2 - door", "-B2")] {
        assert_eq!(of(&[(s, [57.0, 69.0])]), tag);
    }
    // A rating, a strip, a number, a word, and a class that may be a connection.
    for s in ["F4 10A", "X1 - door", "K1 - 24", "Door: open", "U1 - motor"] {
        assert_eq!(of(&[(s, [57.0, 69.0])]), "", "{s}");
    }
    // Too far, the heading of several parts, the tag at its own place, twice, and a symbol with a tag.
    assert_eq!(of(&[("F4 · thermostat", [62.0, 69.0])]), "");
    for other in ["F4.1", "F4", "F4 · spare"] {
        assert_eq!(of(&[("F4 · fuses", [57.0, 69.0]), (other, [200.0, 69.0])]), "", "{other}");
    }
    assert_eq!(of(&[("F4 · fuse", [57.0, 69.0]), ("K1", [46.0, 69.0])]), "-K1");
    // The lines of a list.
    assert_eq!(of(&[("K1 - coil", [57.0, 69.0]), ("K2 - coil", [57.0, 73.0])]), "");
}
