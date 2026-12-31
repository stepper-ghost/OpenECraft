use super::*;
use crate::page::{Path, Stroke};

fn path(lines: &[Stretch], dash: &[f64]) -> Path {
    Path { segments: lines.iter().map(|(a, b)| Segment::Line(*a, *b)).collect(), stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: dash.to_vec() }), ..Path::default() }
}

/// An open contact in a vertical conductor: its blade from (x, 34) to the left, its fixed contact above it.
fn contact(x: f64) -> Path {
    path(&[([x - 3.0, 26.0], [x, 34.0]), ([x, 34.0], [x, 36.0]), ([x, 26.0], [x, 24.0])], &[])
}

/// Whether a line across two contacts at 30 and 40 is a linkage.
fn linked(pieces: &[Stretch], dash: &[f64]) -> bool {
    let mut paths = vec![contact(30.0), contact(40.0)];
    let ids: Vec<usize> = (2..2 + pieces.len()).collect();
    paths.extend(pieces.iter().map(|l| path(&[*l], dash)));
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let run = Run { net: 0, lines: pieces.to_vec(), ends: Vec::new() };
    !linkages(&page, &ids.iter().copied().collect(), &[run], |_| ids.clone()).is_empty()
}

#[test]
fn a_line_from_blade_to_blade_is_a_linkage() {
    // The blades are at 28.5 and 38.5 there.
    assert!(linked(&[([25.0, 30.0], [40.0, 30.0])], &[]));
    assert!(linked(&[([29.0, 30.0], [38.0, 30.0])], &[]));
    // One dash of it, over a blade; several from a knob to a blade.
    assert!(linked(&[([27.0, 30.0], [30.0, 30.0])], &[]));
    assert!(linked(&[([20.0, 30.0], [28.0, 30.0])], &[1.0, 1.0]));
}

#[test]
fn a_conductor_beside_or_over_a_contact_is_no_linkage() {
    // Solid from a contact to the left, over one blade, above the blades, and along the way of the contact.
    assert!(!linked(&[([10.0, 30.0], [28.0, 30.0])], &[]));
    assert!(!linked(&[([10.0, 30.0], [33.0, 30.0])], &[]));
    assert!(!linked(&[([10.0, 24.0], [60.0, 24.0])], &[1.0, 1.0]));
    assert!(!linked(&[([28.5, 5.0], [28.5, 60.0])], &[1.0, 1.0]));
    // A corner.
    assert!(!linked(&[([25.0, 30.0], [45.0, 30.0]), ([45.0, 30.0], [45.0, 60.0])], &[]));
}

#[test]
fn slanted_lines_without_a_fixed_contact_are_no_blades() {
    // The bevel of a conductor, a line across several conductors that counts them.
    let page = |lines: &[Stretch]| Page { paths: lines.iter().map(|l| path(&[*l], &[])).collect(), ..Page::default() };
    let count = |lines: &[Stretch]| blades(&page(lines), &HashSet::new()).len();
    let (blade, leg, fixed) = (([27.0, 26.0], [30.0, 34.0]), ([30.0, 34.0], [30.0, 50.0]), ([30.0, 26.0], [30.0, 10.0]));
    assert_eq!(count(&[blade, leg, fixed]), 1);
    assert_eq!((count(&[blade, leg]), count(&[blade, fixed])), (0, 0));
    assert_eq!(count(&[([28.0, 32.0], [32.0, 28.0]), ([30.0, 10.0], [30.0, 50.0])]), 0);
}

#[test]
fn a_line_over_the_blades_of_a_large_switch_is_a_linkage() {
    // Three blades 14.3 mm long and a line over all of them: it must not join the poles.
    let pole = |x: f64| [([x, 40.0], [x, 30.0]), ([x, 30.0], [x + 3.9, 16.2]), ([x, 15.7], [x, 5.0])];
    let mut all: Vec<Path> = [10.0, 20.0, 30.0].iter().flat_map(|x| pole(*x)).map(|l| path(&[l], &[])).collect();
    all.push(path(&[([5.0, 24.0], [40.0, 24.0])], &[]));
    let page = Page { width: 200.0, height: 100.0, paths: all, ..Page::default() };
    let run = Run { net: 0, lines: vec![([5.0, 24.0], [40.0, 24.0])], ..Run::default() };
    assert!(linkages(&page, &HashSet::new(), &[run], |_| vec![9]).contains(&0));
}

/// Whether dashes from `from` to `to` at y = 50 link two open arcs of radius 2.5 around (30, 50) and (40, 50) that span
/// these angles.
fn from_arc_to_arc(first: [f64; 2], second: [f64; 2], from: f64, to: f64, pieces: usize) -> bool {
    let arc = |x: f64, [start, end]: [f64; 2]| {
        let on = |angle: f64| [x + 2.5 * angle.to_radians().cos(), 50.0 + 2.5 * angle.to_radians().sin()];
        Path { segments: vec![Segment::Arc { c: [x, 50.0], a: on(start), b: on(end), r: 2.5, start, end }], ..path(&[], &[]) }
    };
    let mut paths = vec![arc(30.0, first), arc(40.0, second)];
    let step = (to - from) / pieces as f64;
    paths.extend((0..pieces).map(|k| path(&[([from + step * k as f64, 50.0], [from + step * (k as f64 + 0.7), 50.0])], &[])));
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let run = Run { net: 0, lines: vec![([from, 50.0], [to, 50.0])], ends: Vec::new() };
    !linkages(&page, &HashSet::new(), &[run], |_| (2..2 + pieces).collect()).is_empty()
}

#[test]
fn dashes_from_the_arc_of_one_pole_to_that_of_the_next_are_a_linkage() {
    let (left, right) = ([90.0, 270.0], [-90.0, 90.0]);
    assert!(from_arc_to_arc(left, left, 27.5, 37.0, 5));
    assert!(from_arc_to_arc(right, right, 32.5, 42.5, 5));
    // A solid line, one that ends elsewhere, and a dashed conductor from plug to plug.
    assert!(!from_arc_to_arc(left, left, 27.5, 37.0, 1));
    assert!(!from_arc_to_arc(left, left, 27.5, 35.0, 5));
    assert!(!from_arc_to_arc(right, left, 32.5, 37.5, 3));
}
