use super::*;
use crate::functions::Devices;
use crate::page::{Path, Stroke, Text};
use crate::symbols::Pin;
use openecraft_import::model::Function;

fn line(a: Point, b: Point) -> Path {
    Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: [0; 3], width: 0.2, dash: Vec::new() }), ..Path::default() }
}

fn pin(at: Point) -> Pin {
    Pin { at, wire: None, dir: None }
}

/// A box of this size at `x` with a conductor from above and below, and a contact right of it.
fn page(x: f64, wide: f64, long: f64) -> (Page, Group, Group) {
    let mut frame = line([0.0; 2], [0.0; 2]);
    frame.segments = vec![Segment::Rect([x - wide / 2.0, 10.0], [x + wide / 2.0, 10.0 + long])];
    let paths = vec![frame, line([x, 6.0], [x, 10.0]), line([x, 10.0 + long], [x, 14.0 + long]), line([50.0, 0.0], [50.0, 3.0]), line([50.0, 7.0], [50.0, 10.0]), line([50.0, 7.0], [48.0, 2.6])];
    let coil = Group { paths: vec![0, 1, 2], pins: vec![pin([x, 6.0]), pin([x, 14.0 + long])], ..Group::default() };
    let contact = Group { paths: vec![3, 4, 5], pins: vec![pin([50.0, 0.0]), pin([50.0, 10.0])], ..Group::default() };
    (Page { paths, ..Page::default() }, coil, contact)
}

fn tagged(tag: &str, names: [&str; 2]) -> Tagged {
    Tagged { tag: tag.into(), names: names.map(String::from).to_vec(), ..Tagged::default() }
}

/// What the box is, beside a contact of the tag `other`.
fn function(p: &(Page, Group, Group), tag: &str, names: [&str; 2], other: &str) -> Function {
    let (own, contact) = (tagged(tag, names), tagged(other, ["", ""]));
    let mut devices = Devices::default();
    devices.add_drawn(&[(&p.0, &p.1, &own), (&p.0, &p.2, &contact)]);
    devices.function(&p.0, &p.1, &own)
}

#[test]
fn a_box_with_the_tag_of_a_relay_and_a_contact_is_a_coil() {
    let p = page(20.0, 6.0, 4.0);
    assert_eq!(function(&p, "-K1", ["", ""], "-K1"), Function::Coil);
    assert_eq!(function(&p, "=A1+S1-KM12", ["", ""], "=A1+S1-KM12"), Function::Coil);
    // One name of a coil instead of the contact.
    assert_eq!(function(&p, "5K4/G", ["", "A2"], "-K9"), Function::Coil);
}

#[test]
fn a_box_without_a_second_evidence_stays_a_device() {
    let p = page(20.0, 6.0, 4.0);
    assert_eq!(function(&p, "-K1", ["", ""], "-K2"), Function::Main);
    assert_eq!(function(&p, "-R1", ["", ""], "-R1"), Function::Main);
    assert_eq!(function(&p, "-K1", ["1", "2"], "-K1"), Function::Main);
    // As long as a fuse, and with something written or drawn in it.
    assert_eq!(function(&page(20.0, 2.0, 6.0), "-K1", ["", ""], "-K1"), Function::Main);
    let mut named = page(20.0, 6.0, 4.0);
    named.0.texts.push(Text { text: "SSR".into(), at: [18.5, 12.8], size: 2.0, width: 3.0, ..Text::default() });
    assert_eq!(function(&named, "-K1", ["", ""], "-K1"), Function::Main);
    let mut crossed = page(20.0, 6.0, 4.0);
    crossed.0.paths.push(line([17.0, 10.0], [23.0, 14.0]));
    crossed.1.paths.push(6);
    assert_eq!(function(&crossed, "-K1", ["", ""], "-K1"), Function::Main);
}

#[test]
fn two_boxes_of_one_tag_stay_open() {
    let (page, coil, contact) = page(20.0, 6.0, 4.0);
    let (own, other) = (tagged("-K1", ["", ""]), tagged("-K1", ["", ""]));
    let mut devices = Devices::default();
    devices.add_drawn(&[(&page, &coil, &own), (&page, &coil, &own), (&page, &contact, &other)]);
    assert_eq!(devices.function(&page, &coil, &own), Function::Main);
}

#[test]
fn a_third_connection_without_a_name_leaves_a_coil_one() {
    let (page, coil, _) = page(20.0, 6.0, 4.0);
    let names = |names: [&str; 3]| Tagged { tag: "-K1".into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    assert_eq!(Devices::default().function(&page, &coil, &names(["A1", "", "A2"])), Function::Coil);
    assert_eq!(Devices::default().function(&page, &coil, &names(["A1", "14", "A2"])), Function::Main);
}

/// A circle around (20, 20) with a conductor at both sides, and a contact of two bars right of it.
fn round(r: f64) -> (Page, Group, Group) {
    let ring = Path { segments: vec![Segment::Circle { c: [20.0, 20.0], r }], ..line([0.0; 2], [0.0; 2]) };
    let paths = vec![ring, line([12.0, 20.0], [20.0 - r, 20.0]), line([20.0 + r, 20.0], [28.0, 20.0]), line([50.0, 18.0], [50.0, 22.0]), line([52.0, 18.0], [52.0, 22.0])];
    let coil = Group { paths: vec![0, 1, 2], pins: vec![pin([12.0, 20.0]), pin([28.0, 20.0])], ..Group::default() };
    let contact = Group { paths: vec![3, 4], pins: vec![pin([50.0, 20.0]), pin([52.0, 20.0])], ..Group::default() };
    (Page { paths, ..Page::default() }, coil, contact)
}

/// The circle with this text in it.
fn written(text: &str) -> (Page, Group, Group) {
    let mut p = round(4.0);
    p.0.texts.push(Text { text: text.into(), at: [18.0, 21.0], size: 2.0, width: 4.0, ..Text::default() });
    p
}

#[test]
fn a_circle_with_the_tag_of_a_relay_and_a_contact_is_a_coil() {
    for tag in ["CR1", "1CR", "-CR1", "M1", "2M", "TR3", "-K1", "=A1+S1-KM12"] {
        assert_eq!(function(&round(4.0), tag, ["", ""], tag), Function::Coil, "{tag}");
        assert_eq!(function(&round(4.0), tag, ["A1", ""], tag), Function::Coil, "{tag}");
    }
    // Its tag in it, conductors right up to it, upright ones, drawn in short lines, and a blade instead of the bars.
    assert_eq!(function(&written("CR1"), "-CR1", ["", ""], "-CR1"), Function::Coil);
    let mut near = round(4.0);
    (near.1.paths, near.1.pins) = (vec![0], vec![pin([16.0, 20.0]), pin([24.0, 20.0])]);
    assert_eq!(function(&near, "CR1", ["", ""], "CR1"), Function::Coil);
    let mut upright = near.clone();
    upright.0.paths.drain(1..3);
    (upright.1.pins, upright.2.paths) = (vec![pin([20.0, 16.0]), pin([20.0, 24.0])], vec![1, 2]);
    assert_eq!(function(&upright, "CR1", ["", ""], "CR1"), Function::Coil);
    let mut lines = round(4.0);
    let on = |k: usize| { let (s, c) = (k as f64 * 15.0).to_radians().sin_cos(); [20.0 + 4.0 * c, 20.0 + 4.0 * s] };
    lines.0.paths[0].segments = (0..24).map(|k| Segment::Line(on(k), on(k + 1))).collect();
    assert_eq!(function(&lines, "CR1", ["", ""], "CR1"), Function::Coil);
    let mut blade = round(4.0);
    blade.0.paths.push(line([50.0, 24.0], [52.0, 16.0]));
    blade.2.paths = vec![5];
    assert_eq!(function(&blade, "CR1", ["", ""], "CR1"), Function::Coil);
}

#[test]
fn a_circle_without_a_contact_of_its_tag_is_no_coil() {
    for (tag, other) in [("CR1", "CR2"), ("M1", "CR1"), ("-K1", "-K2")] {
        assert_eq!(function(&round(4.0), tag, ["", ""], other), Function::Main, "{tag}");
        // One name of a coil is enough for a box only.
        assert_eq!(function(&round(4.0), tag, ["A1", ""], other), Function::Main, "{tag}");
    }
}

#[test]
fn motors_lamps_terminals_and_instruments_are_no_coils() {
    let stays = |p: &(Page, Group, Group), tag: &str| assert_eq!(function(p, tag, ["", ""], tag), Function::Main, "{tag}");
    // Tags of other devices or without a number, and names of other connections.
    for tag in ["H1", "LT1", "PL2", "-P1", "-S1", "X1", "-X1", "M", "CR", "1", ""] {
        stays(&round(4.0), tag);
    }
    assert_eq!(function(&round(4.0), "-M1", ["U", "V"], "-M1"), Function::Main);
    // A letter in it, the tag of another device, a circle of a terminal.
    for text in ["M", "G", "R", "A", "V", "CR2", "SSR"] {
        stays(&written(text), "M1");
    }
    stays(&round(1.2), "K1");
    // A third conductor.
    let mut three = round(4.0);
    three.1.pins.push(pin([20.0, 24.0]));
    assert_eq!(Devices::default().function(&three.0, &three.1, &tagged("M1", ["", ""])), Function::Main);
    stays(&three, "M1");
    // Conductors that do not lead to its middle, or both at one side.
    for pins in [[[16.5, 18.0], [23.5, 18.0]], [[12.0, 20.0], [16.0, 20.0]], [[16.0, 20.0], [20.0, 24.0]]] {
        let mut off = round(4.0);
        (off.1.paths, off.1.pins) = (vec![0], pins.map(pin).to_vec());
        stays(&off, "K1");
    }
    // The cross of a lamp, as a part of the symbol and drawn apart from it, and a second circle in it.
    let cross = || [line([17.2, 17.2], [22.8, 22.8]), line([17.2, 22.8], [22.8, 17.2])];
    for own in [true, false] {
        let mut lamp = round(4.0);
        lamp.0.paths.extend(cross());
        if own {
            lamp.1.paths.extend([5, 6]);
        }
        stays(&lamp, "K1");
    }
    let mut double = round(4.0);
    double.0.paths.push(Path { segments: vec![Segment::Circle { c: [20.0, 20.0], r: 2.0 }], ..line([0.0; 2], [0.0; 2]) });
    stays(&double, "K1");
}

#[test]
fn two_circles_of_one_tag_stay_open() {
    let (page, coil, contact) = round(4.0);
    let own = tagged("CR1", ["", ""]);
    let mut devices = Devices::default();
    devices.add_drawn(&[(&page, &coil, &own), (&page, &coil, &own), (&page, &contact, &own)]);
    assert_eq!(devices.function(&page, &coil, &own), Function::Main);
}

#[test]
fn the_contacts_of_a_round_coil_are_contacts() {
    let (page, coil, contact) = round(4.0);
    let own = tagged("CR1", ["", ""]);
    let mut devices = Devices::default();
    devices.add_drawn(&[(&page, &coil, &own), (&page, &contact, &own)]);
    assert_eq!(devices.function(&page, &contact, &own), Function::Contact(openecraft_core::symbols::ContactKind::No));
}

#[test]
fn a_hidden_text_or_an_empty_one_in_a_circle_says_nothing() {
    let mut p = written("M");
    assert_eq!(function(&p, "M1", ["", ""], "M1"), Function::Main);
    p.0.texts[0].hidden = true;
    assert_eq!(function(&p, "M1", ["", ""], "M1"), Function::Coil);
    assert_eq!(function(&written(" "), "M1", ["", ""], "M1"), Function::Coil);
}

#[test]
fn the_lines_of_a_round_coil_are_its_two_legs() {
    let stays = |p: &(Page, Group, Group)| function(p, "K1", ["", ""], "K1") == Function::Main;
    // The ends of its conductors above the middle or in the circle.
    for pins in [[[12.0, 18.0], [28.0, 18.0]], [[18.0, 20.0], [22.0, 20.0]]] {
        let mut p = round(4.0);
        (p.1.paths, p.1.pins) = (vec![0], pins.map(pin).to_vec());
        assert!(stays(&p), "{pins:?}");
    }
    // A line beside the axis, one that goes on into the circle, and a filled one.
    for (a, b) in [([10.0, 17.0], [15.0, 17.0]), ([12.0, 20.0], [16.6, 20.0])] {
        let mut p = round(4.0);
        p.0.paths[1] = line(a, b);
        assert!(stays(&p), "{a:?} {b:?}");
    }
    let mut p = round(4.0);
    p.0.paths[1].fill = Some([0; 3]);
    assert!(stays(&p));
}

#[test]
fn another_device_of_the_tag_is_no_contact_by_any_drawing() {
    // Lines without a slant and without the two bars.
    for lines in [[line([50.0, 18.0], [50.0, 22.0]), line([56.0, 18.0], [56.0, 22.0])], [line([50.0, 20.0], [55.0, 20.0]), line([55.0, 18.0], [55.0, 22.0])]] {
        let mut p = round(4.0);
        p.0.paths.truncate(3);
        p.0.paths.extend(lines);
        assert_eq!(function(&p, "K1", ["", ""], "K1"), Function::Main);
    }
}
