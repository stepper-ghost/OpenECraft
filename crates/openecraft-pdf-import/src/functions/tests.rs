use super::*;

fn of(names: &[&str]) -> Option<Named> {
    named(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
}

#[test]
fn the_numbers_of_the_connections_tell_a_contact() {
    assert_eq!(of(&["A1", "A2"]), Some(Named::Coil));
    assert_eq!(of(&["14", "13"]), Some(Named::Contact(ContactKind::No)));
    assert_eq!(of(&["21", "22"]), Some(Named::Contact(ContactKind::Nc)));
    assert_eq!(of(&["11", "12", "14"]), Some(Named::Contact(ContactKind::Changeover)));
    assert_eq!(of(&["95", "96"]), Some(Named::Contact(ContactKind::Nc)));
    assert_eq!(of(&["1/L1", "2/T1"]), Some(Named::Poles));
}

#[test]
fn what_the_numbers_do_not_say_stays_open() {
    for names in [&["13", "24"][..], &["15", "16"], &["13", ""], &["2", "3"], &["U1", "V1"], &[]] {
        assert_eq!(of(names), None, "{names:?}");
    }
}

#[test]
fn two_bars_are_a_contact_of_the_device_with_the_coil() {
    use crate::page::{Path, Stroke};
    use crate::symbols::Pin;
    let line = |a, b| Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), ..Path::default() };
    let page = |more: Option<Path>| Page { paths: [line([50.0, 28.0], [50.0, 32.0]), line([52.0, 28.0], [52.0, 32.0])].into_iter().chain(more).collect(), ..Page::default() };
    let slash = || Some(line([50.0, 32.0], [52.0, 28.0]));
    let pins = [[50.0, 30.0], [52.0, 30.0]].map(|at| Pin { at, wire: None, dir: None }).to_vec();
    let named = |tag: &str, names: [&str; 2]| Tagged { tag: tag.into(), names: names.map(String::from).to_vec(), ..Tagged::default() };
    let mut devices = Devices::default();
    devices.add(&named("-CR1", ["A1", "A2"]));
    let of = |more: Option<Path>, paths: usize, tag: &str, names: [&str; 2]| devices.function(&page(more), &Group { paths: (0..paths).collect(), pins: pins.clone(), ..Group::default() }, &named(tag, names));
    assert_eq!(of(None, 2, "-CR1", ["", ""]), Function::Contact(ContactKind::No));
    assert_eq!(of(None, 2, "-CR1", ["13", "14"]), Function::Contact(ContactKind::No));
    assert_eq!(of(slash(), 3, "-CR1", ["", ""]), Function::Contact(ContactKind::Nc));
    // The slash drawn apart from the bars says the same, names that say otherwise leave it open.
    assert_eq!(of(slash(), 2, "-CR1", ["", ""]), Function::Contact(ContactKind::Nc));
    assert_eq!(of(slash(), 3, "-CR1", ["13", "14"]), Function::Main);
    // A device without a coil, as a capacitor.
    assert_eq!(of(None, 2, "-C1", ["", ""]), Function::Main);
}
