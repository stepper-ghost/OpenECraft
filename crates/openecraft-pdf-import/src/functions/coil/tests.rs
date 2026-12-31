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
