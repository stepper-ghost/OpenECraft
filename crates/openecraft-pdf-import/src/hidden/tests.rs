use super::*;
use crate::page::{Point, Stroke};

fn drawn(z: usize, segments: Vec<Segment>, fill: Option<[u8; 3]>) -> Path {
    Path { segments, fill, z, stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), ..Path::default() }
}

/// What is left of a line from (10, 5) to (10, 40), and of one beside it, with a box from (5, 20) to (15, 26).
fn left(order: usize, fill: Option<[u8; 3]>, lines: bool) -> Vec<(Point, Point)> {
    let (a, b) = ([5.0, 20.0], [15.0, 26.0]);
    let corners = [a, [b[0], a[1]], b, [a[0], b[1]], a];
    let shape = if lines { corners.windows(2).map(|w| Segment::Line(w[0], w[1])).collect() } else { vec![Segment::Rect(a, b)] };
    let line = |x: f64| drawn(1, vec![Segment::Line([x, 5.0], [x, 40.0])], None);
    let mut page = Page { paths: vec![line(10.0), line(15.0), drawn(order, shape, fill)], ..Page::default() };
    uncover(&mut page);
    page.paths.iter().filter(|p| p.fill.is_none() && p.z == 1).flat_map(|p| &p.segments).filter_map(|s| if let Segment::Line(a, b) = s { Some((*a, *b)) } else { None }).collect()
}

#[test]
fn a_line_below_the_body_of_a_device_ends_at_it() {
    let beside = ([15.0, 5.0], [15.0, 40.0]);
    let parted = [([10.0, 5.0], [10.0, 20.0]), ([10.0, 26.0], [10.0, 40.0]), beside];
    let whole = [([10.0, 5.0], [10.0, 40.0]), beside];
    let white = Some([255; 3]);
    assert_eq!(left(2, white, false), parted);
    assert_eq!(left(2, white, true), parted);
    // Drawn over the box, as in a fuse, below one without a fill, or below a dark one.
    assert_eq!(left(0, white, false), whole);
    assert_eq!(left(2, None, false), whole);
    assert_eq!(left(2, Some([0; 3]), false), whole);
}

#[test]
fn the_ways_of_a_bent_conductor_stay_in_order() {
    let bent = vec![Segment::Line([30.0, 23.0], [10.0, 23.0]), Segment::Line([10.0, 23.0], [10.0, 40.0])];
    let mut page = Page { paths: vec![drawn(1, bent, None), drawn(2, vec![Segment::Rect([5.0, 20.0], [15.0, 26.0])], Some([255; 3]))], ..Page::default() };
    uncover(&mut page);
    assert_eq!(page.paths[0].segments, [Segment::Line([30.0, 23.0], [15.0, 23.0]), Segment::Line([10.0, 26.0], [10.0, 40.0])]);
}
