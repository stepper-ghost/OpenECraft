use super::*;
use crate::functions::Devices;
use crate::page::Stroke;
use crate::symbols::Pin;
use crate::tags::Tagged;
use openecraft_import::model::Function;

/// A page of these lines, dashed or not; the symbol is the first `own` of them, connected at (0, 0) and (0, 10).
fn drawn(lines: &[(Point, Point, bool)], own: usize) -> (Page, Group) {
    let paths = lines.iter().map(|(a, b, dashed)| Path {
        segments: vec![Segment::Line(*a, *b)],
        stroke: Some(Stroke { color: [0; 3], width: 0.2, dash: if *dashed { vec![1.0, 1.0] } else { Vec::new() } }),
        ..Path::default()
    }).collect();
    let pin = |y: f64| Pin { at: [0.0, y], wire: None, dir: None };
    (Page { paths, ..Page::default() }, Group { paths: (0..own).collect(), pins: vec![pin(0.0), pin(10.0)], ..Group::default() })
}

const UPPER: (Point, Point, bool) = ([0.0, 0.0], [0.0, 3.0], false);
const LOWER: (Point, Point, bool) = ([0.0, 7.0], [0.0, 10.0], false);
const BLADE: (Point, Point, bool) = ([0.0, 7.0], [-2.0, 2.6], false);
const BAR: (Point, Point, bool) = ([0.0, 3.0], [-2.2, 3.0], false);

fn kind(lines: &[(Point, Point, bool)], own: usize) -> Option<(ContactKind, bool)> {
    let (page, g) = drawn(lines, own);
    contact(&page, &g).map(|c| (c.kind, c.alone))
}

#[test]
fn the_end_of_the_blade_tells_what_a_contact_does() {
    assert_eq!(kind(&[UPPER, LOWER, BLADE], 3), Some((ContactKind::No, true)));
    assert_eq!(kind(&[UPPER, LOWER, BLADE, BAR], 4), Some((ContactKind::Nc, true)));
    // A bar at the other side of the leg, one that does not reach the blade, and a line through the gap.
    assert_eq!(kind(&[UPPER, LOWER, BLADE, ([0.0, 3.0], [2.2, 3.0], false)], 4), None);
    assert_eq!(kind(&[UPPER, LOWER, BLADE, ([0.0, 3.0], [-0.8, 3.0], false)], 4), None);
    assert_eq!(kind(&[([0.0, 0.0], [0.0, 10.0], false), LOWER, BLADE], 3), None);
}

#[test]
fn a_bar_drawn_apart_never_makes_a_contact_that_closes() {
    assert_eq!(kind(&[UPPER, LOWER, BLADE, BAR], 3), None);
    // The second throw of a changeover contact at the end of the blade.
    assert_eq!(kind(&[UPPER, LOWER, BLADE, ([-2.0, 2.6], [-3.0, 2.6], false)], 3), None);
}

#[test]
fn what_moves_the_blade_is_seen() {
    assert_eq!(kind(&[UPPER, LOWER, BLADE, ([-1.1, 4.6], [9.0, 4.6], true)], 3), Some((ContactKind::No, false)));
    assert_eq!(kind(&[UPPER, LOWER, BLADE, ([4.0, 0.0], [4.0, 10.0], false)], 3), Some((ContactKind::No, true)));
}

#[test]
fn names_say_the_same_or_not() {
    let agree = |names: [&str; 2], kind| names_agree(&names.map(String::from), kind);
    assert_eq!(agree(["13", "14"], ContactKind::No), Some(true));
    assert_eq!(agree(["", "24"], ContactKind::No), Some(true));
    assert_eq!(agree(["11", "14"], ContactKind::No), Some(true));
    assert_eq!(agree(["97", "98"], ContactKind::No), Some(true));
    assert_eq!(agree(["21", "22"], ContactKind::Nc), Some(true));
    assert_eq!(agree(["95", "96"], ContactKind::Nc), Some(true));
    assert_eq!(agree(["", ""], ContactKind::No), None);
    for (names, kind) in [(["21", "22"], ContactKind::No), (["13", "14"], ContactKind::Nc), (["13", "24"], ContactKind::No), (["1", "2"], ContactKind::No), (["11", ""], ContactKind::No), (["11", ""], ContactKind::Nc)] {
        assert_eq!(agree(names, kind), Some(false), "{names:?}");
    }
}

#[test]
fn a_contact_needs_a_coil_and_nothing_that_says_otherwise() {
    let mut devices = Devices::default();
    let tagged = |tag: &str, names: [&str; 2]| Tagged { tag: tag.into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    devices.add(&tagged("-K1", ["A1", "A2"]));
    let function = |lines: &[(Point, Point, bool)], own, tag, names| {
        let (page, g) = drawn(lines, own);
        devices.function(&page, &g, &tagged(tag, names))
    };
    let (closes, opens) = ([UPPER, LOWER, BLADE], [UPPER, LOWER, BLADE, BAR]);
    assert_eq!(function(&closes, 3, "-K1", ["", ""]), Function::Contact(ContactKind::No));
    assert_eq!(function(&opens, 4, "-K1", ["", ""]), Function::Contact(ContactKind::Nc));
    assert_eq!(function(&closes, 3, "-K1", ["11", "14"]), Function::Contact(ContactKind::No));
    assert_eq!(function(&closes, 3, "-S1", ["", ""]), Function::Main);
    // The names and the drawing disagree.
    assert_eq!(function(&closes, 3, "-K1", ["21", "22"]), Function::Main);
    assert_eq!(function(&opens, 4, "-K1", ["13", "14"]), Function::Main);
    // Its bar is a path of its own: the names alone say that it opens.
    assert_eq!(function(&opens, 3, "-K1", ["21", "22"]), Function::Contact(ContactKind::Nc));
    // Coupled with others: a main contact or one of a switch.
    assert_eq!(function(&[UPPER, LOWER, BLADE, ([-1.1, 4.6], [9.0, 4.6], true)], 3, "-K1", ["", ""]), Function::Main);
}

#[test]
fn a_half_circle_at_the_fixed_leg_tells_a_main_contact() {
    let mut devices = Devices::default();
    let tagged = |tag: &str, names: [&str; 2]| Tagged { tag: tag.into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    devices.add(&tagged("-K1", ["A1", "A2"]));
    // The half circle from (0, `end`) up along the leg, at the side of the blade or the other one.
    let function = |lines: &[(Point, Point, bool)], end: f64, left: bool, tag| {
        let (mut page, mut g) = drawn(lines, lines.len());
        let (r, c) = (0.7, [0.0, end - 0.7]);
        let (start, stop) = if left { (90.0, 270.0) } else { (-90.0, 90.0) };
        let ends = ([0.0, end], [0.0, end - 1.4]);
        let (a, b) = if left { ends } else { (ends.1, ends.0) };
        page.paths.push(Path { segments: vec![Segment::Arc { c, a, b, r, start, end: stop }], stroke: Some(Stroke { color: [0; 3], width: 0.2, dash: Vec::new() }), ..Path::default() });
        g.paths.push(lines.len());
        devices.function(&page, &g, &tagged(tag, ["", ""]))
    };
    let main = Function::Contact(ContactKind::MainNo);
    assert_eq!(function(&[UPPER, LOWER, BLADE], 3.0, true, "-K1"), main);
    // With the end of the linkage at its blade.
    assert_eq!(function(&[UPPER, LOWER, BLADE, ([-1.1, 4.6], [0.5, 4.6], false)], 3.0, true, "-K1"), main);
    // At the other side or away from the end of the leg, with the bar of a contact that opens, and without a coil.
    assert_eq!(function(&[UPPER, LOWER, BLADE], 3.0, false, "-K1"), Function::Main);
    assert_eq!(function(&[UPPER, LOWER, BLADE], 2.0, true, "-K1"), Function::Main);
    assert_eq!(function(&[UPPER, LOWER, BLADE, BAR], 3.0, true, "-K1"), Function::Main);
    assert_eq!(function(&[UPPER, LOWER, BLADE], 3.0, true, "-Q1"), Function::Main);
}

#[test]
fn a_contact_that_opens_is_no_main_contact_whatever_its_numbers() {
    let mut devices = Devices::default();
    let tagged = |names: [&str; 2]| Tagged { tag: "-K1".into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    devices.add(&tagged(["A1", "A2"]));
    let function = |lines: &[(Point, Point, bool)]| {
        let (page, g) = drawn(lines, lines.len());
        devices.function(&page, &g, &tagged(["1", "2"]))
    };
    assert_eq!(function(&[UPPER, LOWER, BLADE]), Function::Contact(ContactKind::MainNo));
    assert_eq!(function(&[UPPER, LOWER, BLADE, BAR]), Function::Main);
}

#[test]
fn a_breaker_is_a_device_of_its_own_and_no_contact() {
    let mut devices = Devices::default();
    let tagged = |tag: &str, names: [&str; 2]| Tagged { tag: tag.into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    devices.add(&tagged("-K1", ["A1", "A2"]));
    let (a, b) = (([-0.7, 2.3], [0.7, 3.7], false), ([0.7, 2.3], [-0.7, 3.7], false));
    let function = |lines: &[(Point, Point, bool)], tag, names| {
        let (page, g) = drawn(lines, lines.len());
        devices.function(&page, &g, &tagged(tag, names))
    };
    assert_eq!(kind(&[UPPER, LOWER, BLADE, a, b], 5), None);
    assert_eq!(function(&[UPPER, LOWER, BLADE, a, b], "-Q1", ["1", "2"]), Function::Main);
    // Its cross tells it from a contact of the relay it stands beside.
    assert_eq!(function(&[UPPER, LOWER, BLADE, a, b], "-K1", ["", ""]), Function::Main);
    assert_eq!(function(&[UPPER, LOWER, BLADE], "-K1", ["", ""]), Function::Contact(ContactKind::No));
}
