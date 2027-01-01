use super::*;
use crate::page::{Point, Text};
use crate::symbols::Group;

/// A symbol with its tag and the place of it.
type Told<'a> = (Rect, &'a str, Option<(Rect, Side)>);

/// Whether the tag of the first symbol stays its own beside the others and these texts.
fn own(all: &[Told], texts: &[(&str, Point)]) -> bool {
    let texts = texts.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 4.0, size: 2.5, ..Text::default() }).collect();
    let d = Drawing { groups: all.iter().map(|s| Group { frame: s.0, ..Group::default() }).collect(), ..Drawing::default() };
    let tagged = all.iter().enumerate().filter(|s| !s.1 .1.is_empty()).map(|(g, s)| (g, Tagged { tag: s.1.into(), block: s.2, ..Tagged::default() })).collect();
    is_own(&Page { width: 420.0, height: 297.0, texts, ..Page::default() }, &d, &(0..all.len()).collect::<Vec<_>>(), &tagged, 0)
}

/// The tag above all of these symbols, and the same one below them.
const ABOVE: Option<(Rect, Side)> = Some(([98.0, 47.5, 104.0, 50.0], Side::Above));

#[test]
fn a_tag_far_away_counts_when_it_stands_at_the_symbol_again() {
    let far = ([100.0, 80.0, 104.0, 86.0], "=A+B-K1", ABOVE);
    assert!(!own(&[far], &[]));
    assert!(own(&[far], &[("K1", [106.0, 84.0])]));
    // Another one, and too far from the symbol.
    assert!(!own(&[far], &[("K2", [106.0, 84.0])]));
    assert!(!own(&[far], &[("K1", [120.0, 84.0])]));
}

#[test]
fn a_tag_right_above_a_box_is_that_of_what_is_in_it_or_at_its_edge() {
    let of = |symbol: Rect, frame: Rect| own(&[(symbol, "-A1", ABOVE), (frame, "", None)], &[]);
    let (inside, edge) = ([100.0, 90.0, 102.0, 93.0], [100.0, 99.9, 102.0, 103.0]);
    let device = [95.0, 53.0, 130.0, 100.0];
    assert!(of(inside, device) && of(edge, device));
    // Too low for the box of a device, farther below the tag, wide as a sheet, and beside the tag.
    assert!(!of([100.0, 79.9, 102.0, 83.0], [95.0, 73.0, 130.0, 80.0]));
    assert!(!of(inside, [95.0, 75.0, 130.0, 100.0]));
    assert!(!of(inside, [10.0, 53.0, 400.0, 100.0]));
    assert!(!of([112.0, 90.0, 114.0, 93.0], [110.0, 53.0, 130.0, 100.0]));
}

#[test]
fn the_contacts_listed_below_a_coil_have_its_tag() {
    let beside = Some(([85.0, 63.0, 91.0, 65.5], Side::Left));
    let of = |listed: Rect, coil: Rect| own(&[(listed, "-K1", ABOVE), (coil, "-K1", beside)], &[]);
    let coil = [97.0, 62.0, 105.0, 67.0];
    assert!(of([96.0, 80.0, 106.0, 82.0], coil));
    // Higher, and wider than such a contact, and a coil in another column.
    assert!(!of([96.0, 80.0, 106.0, 88.0], coil));
    assert!(!of([92.0, 80.0, 108.0, 82.0], coil));
    assert!(!of([96.0, 80.0, 106.0, 82.0], [120.0, 62.0, 128.0, 67.0]));
}

#[test]
fn the_poles_below_each_other_have_the_tag_above_them() {
    let pole = |y: f64| ([100.0, y, 104.0, y + 6.0], "-K1", ABOVE);
    assert!(own(&[pole(72.0), pole(52.0), pole(62.0)], &[]));
    // One is missing between them, and one of another device that has no tag.
    assert!(!own(&[pole(82.0), pole(52.0), pole(62.0)], &[]));
    assert!(!own(&[pole(72.0), pole(52.0), (pole(62.0).0, "", None)], &[]));
}

#[test]
fn a_device_between_a_tag_and_a_symbol_keeps_them_apart_by_its_own_tag_only() {
    let near = |tag: &'static str, block: Option<(Rect, Side)>, frame: Rect| own(&[([100.0, 64.0, 104.0, 69.0], "-K1", ABOVE), (frame, tag, block)], &[]);
    let between = [100.0, 54.0, 104.0, 59.0];
    let left = Some(([85.0, 55.0, 91.0, 57.5], Side::Left));
    assert!(!near("-K2", left, between));
    // One in another column, one without a tag, and one whose tag stands farther away than this one.
    assert!(near("-K2", left, [110.0, 54.0, 114.0, 59.0]) && near("-K2", left, [90.0, 54.0, 94.0, 59.0]));
    assert!(near("", None, between));
    assert!(near("-K2", Some(([98.0, 90.0, 104.0, 92.5], Side::Below)), between));
}

#[test]
fn a_tag_below_counts_as_one_above() {
    let below = Some(([98.0, 90.0, 104.0, 92.5], Side::Below));
    let between = ([100.0, 82.0, 104.0, 87.0], "-K2", Some(([85.0, 83.0, 91.0, 85.5], Side::Left)));
    assert!(own(&[([100.0, 73.0, 104.0, 78.0], "-K1", below)], &[]));
    assert!(!own(&[([100.0, 73.0, 104.0, 78.0], "-K1", below), between], &[]));
    assert!(!own(&[([100.0, 60.0, 104.0, 65.0], "-K1", below)], &[]));
}
