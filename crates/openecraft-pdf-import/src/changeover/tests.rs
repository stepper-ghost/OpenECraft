use super::*;
use crate::page::{Path, Stroke};
use crate::symbols::Pin;

const COMMON: Point = [0.0, 10.0];
const LEFT: Point = [-3.0, 0.0];
const RIGHT: Point = [3.0, 0.0];

/// A blade from (0, 7) to (2.6, 2), its common leg below, a throw with a corner at each side, and `more`.
fn page(pins: [Point; 3], more: Option<Stretch>) -> (Page, Group) {
    let lines = [(COMMON, [0.0, 7.0]), ([0.0, 7.0], [2.6, 2.0]), (LEFT, [-3.0, 2.5]), ([-3.0, 2.5], [-1.5, 2.5]), (RIGHT, [3.0, 2.5])];
    let paths = lines.into_iter().chain(more).map(|(a, b)| Path {
        segments: vec![Segment::Line(a, b)],
        stroke: Some(Stroke { color: [0; 3], width: 0.2, dash: Vec::new() }),
        ..Path::default()
    }).collect();
    let pins = pins.into_iter().map(|at| Pin { at, wire: None, dir: None }).collect();
    (Page { paths, ..Page::default() }, Group { paths: (0..5).collect(), pins, ..Group::default() })
}

fn names(n: [&str; 3]) -> Vec<String> {
    n.map(String::from).to_vec()
}

#[test]
fn the_common_connection_comes_first_and_then_where_the_blade_rests() {
    for (pins, order) in [([LEFT, RIGHT, COMMON], [2, 1, 0]), ([COMMON, RIGHT, LEFT], [0, 1, 2])] {
        let (page, g) = page(pins, None);
        assert_eq!(drawn(&page, &g, &[]), Some(order));
    }
}

#[test]
fn names_that_say_something_else_leave_it_open() {
    let (page, g) = page([LEFT, RIGHT, COMMON], None);
    assert_eq!(drawn(&page, &g, &names(["14", "12", "11"])), Some([2, 1, 0]));
    assert_eq!(drawn(&page, &g, &names(["", "", "21"])), Some([2, 1, 0]));
    for n in [["12", "14", "11"], ["24", "12", "11"], ["NO", "NC", "C"]] {
        assert_eq!(drawn(&page, &g, &names(n)), None, "{n:?}");
    }
}

#[test]
fn a_blade_that_is_moved_or_rests_nowhere_is_no_contact_of_a_relay() {
    let (coupled, g) = page([LEFT, RIGHT, COMMON], Some(([1.3, 4.5], [9.0, 4.5])));
    assert_eq!(drawn(&coupled, &g, &[]), None);
    let (mut loose, g) = page([LEFT, [7.0, 0.0], COMMON], None);
    loose.paths[4].segments = vec![Segment::Line([7.0, 0.0], [7.0, 2.5])];
    assert_eq!(drawn(&loose, &g, &[]), None);
}

#[test]
fn names_alone_tell_the_order_too() {
    assert_eq!(by_names(&names(["12", "14", "11"])), Some([2, 0, 1]));
    assert_eq!(by_names(&names(["12", "24", "11"])), None);
    assert_eq!(by_names(&names(["13", "14", "11"])), None);
}
