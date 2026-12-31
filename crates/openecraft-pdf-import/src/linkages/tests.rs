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
