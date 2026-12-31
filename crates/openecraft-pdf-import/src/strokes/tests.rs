use super::*;
use crate::page::Stroke;

fn path(points: &[Point]) -> Path {
    Path { segments: points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), ..Path::default() }
}

fn line(z: usize, a: Point, b: Point) -> Path {
    Path { z, ..path(&[a, b]) }
}

#[test]
fn only_a_long_line_a_trace_off_its_axis_is_made_square() {
    let of = |b: Point| {
        let mut page = Page { paths: vec![line(0, [10.0, 10.0], b)], ..Page::default() };
        square_up(&mut page);
        page.paths[0].segments.len()
    };
    assert_eq!([of([10.2, 40.0]), of([10.0, 40.0]), of([10.2, 14.0]), of([12.0, 40.0])], [3, 1, 1, 1]);
}

fn tidied(paths: Vec<Path>) -> Vec<Path> {
    let mut page = Page { paths, width: 420.0, height: 297.0, ..Page::default() };
    tidy(&mut page);
    page.paths
}

/// A half circle to the right from the first point down to the second.
fn hop(a: Point, b: Point) -> Path {
    let r = (b[1] - a[1]) / 2.0;
    Path { segments: vec![Segment::Arc { c: [a[0], a[1] + r], a, b, r, start: -90.0, end: 90.0 }], ..path(&[]) }
}

#[test]
fn rings_around_one_middle_are_a_dot() {
    let ring = |r: f64| Path { segments: vec![Segment::Circle { c: [10.0, 10.0], r }], ..path(&[]) };
    let dot = tidied(vec![ring(0.1), ring(0.3), ring(0.5)]);
    assert_eq!(dot.len(), 1);
    assert!(dot[0].fill.is_some());
    // The circle of a terminal is alone.
    assert!(tidied(vec![ring(0.5)])[0].fill.is_none());
}

#[test]
fn an_arc_over_another_conductor_is_straight() {
    let all = |across: bool| {
        let mut all = vec![line(0, [50.0, 20.0], [50.0, 40.0]), hop([50.0, 40.0], [50.0, 43.0]), line(0, [50.0, 43.0], [50.0, 60.0])];
        if across {
            all.push(line(0, [30.0, 41.5], [80.0, 41.5]));
        }
        tidied(all)
    };
    assert_eq!(all(true)[1].segments, [Segment::Line([50.0, 40.0], [50.0, 43.0])]);
    assert!(matches!(all(false)[1].segments[..], [Segment::Arc { .. }]));
}

#[test]
fn a_path_is_taken_apart_where_it_goes_straight_on() {
    assert_eq!(tidied(vec![path(&[[10.0, 10.0], [10.0, 20.0], [10.0, 40.0]])]).len(), 2);
    assert_eq!(tidied(vec![path(&[[10.0, 10.0], [10.0, 20.0], [30.0, 20.0]])]).len(), 1);
}

#[test]
fn the_element_of_an_overload_release_belongs_to_its_box() {
    let frame = path(&[[45.0, 50.0], [55.0, 50.0], [55.0, 58.0], [45.0, 58.0], [45.0, 50.0]]);
    let through = path(&[[50.0, 40.0], [50.0, 52.0], [52.5, 52.0], [52.5, 56.0], [50.0, 56.0], [50.0, 70.0]]);
    let all = tidied(vec![frame.clone(), through]);
    assert_eq!(all.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [9, 2]);
    // A conductor that only passes stays whole.
    assert_eq!(tidied(vec![frame, line(0, [50.0, 40.0], [50.0, 70.0])])[1].segments.len(), 1);
}

#[test]
fn an_arrow_filled_with_lines_is_a_filled_triangle() {
    // An outline with a notch at its foot and lines across, as many as given.
    let arrow = |n: usize| {
        let outline = path(&[[10.4, 20.0], [10.0, 19.0], [12.0, 20.0], [10.0, 21.0], [10.4, 20.0]]);
        std::iter::once(outline).chain((0..n).map(|k| line(k + 1, [10.4, 19.6 + 0.2 * k as f64], [11.0, 19.6 + 0.2 * k as f64]))).collect::<Vec<_>>()
    };
    let filled = tidied(arrow(5));
    assert_eq!((filled.len(), filled[0].fill.is_some(), filled[0].segments.len()), (1, true, 3));
    assert!(tidied(arrow(2)).iter().all(|p| p.fill.is_none()));
    // Without a notch it is a box or a slanted cell.
    let boxed: Vec<Path> = std::iter::once(path(&[[10.0, 19.0], [12.0, 19.0], [12.0, 21.0], [10.0, 21.0], [10.0, 19.0]])).chain(arrow(5).into_iter().skip(1)).collect();
    assert!(tidied(boxed).iter().all(|p| p.fill.is_none()));
}

/// The corners of `n` chords on a circle of radius `r` around (50, 30), from one angle to the other in degrees.
fn chords(n: usize, r: f64, from: f64, to: f64) -> Vec<Point> {
    (0..=n).map(|k| (from + (to - from) * k as f64 / n as f64).to_radians()).map(|t| [50.0 + r * t.cos(), 30.0 + r * t.sin()]).collect()
}

#[test]
fn chords_on_a_circle_are_round_again() {
    let circle = tidied(vec![path(&chords(12, 1.0, 0.0, 360.0))]);
    assert!(matches!(circle[0].segments[..], [Segment::Circle { c, r }] if dist(c, [50.0, 30.0]) < 0.01 && (r - 1.0).abs() < 0.01), "{circle:?}");
    // The socket of a plug, open to the bottom, each chord a path of its own, drawn either way round, with a line that has no
    // length at its end and its conductor after it.
    for (from, to) in [(180.0, 360.0), (0.0, -180.0)] {
        let q = chords(12, 1.5, from, to);
        let mut all: Vec<Path> = q.windows(2).enumerate().map(|(k, w)| line(k, w[0], w[1])).collect();
        all.extend([line(12, q[12], q[12]), line(13, [50.0, 28.5], [50.0, 10.0])]);
        let all = tidied(all);
        assert_eq!(all.len(), 2, "{all:?}");
        let [Segment::Arc { c, a, b, r, start, end }] = all[0].segments[..] else { panic!("{all:?}") };
        assert!(dist(c, [50.0, 30.0]) < 0.01 && dist(a, [48.5, 30.0]) < 0.01 && dist(b, [51.5, 30.0]) < 0.01 && (r - 1.5).abs() < 0.01);
        assert!((start - 180.0).abs() < 0.1 && (end - 360.0).abs() < 0.1, "{start} {end}");
        assert_eq!(all[1].segments, [Segment::Line([50.0, 28.5], [50.0, 10.0])]);
    }
}

#[test]
fn what_is_no_circle_keeps_its_corners() {
    let stays = |p: Path| tidied(vec![p.clone()])[0].segments == p.segments;
    // A hexagon, an oval, a zigzag, few chords of an arc and one that is dashed or filled.
    let oval: Vec<Point> = chords(12, 2.0, 0.0, 360.0).iter().map(|p| [p[0], 30.0 + (p[1] - 30.0) * 0.8]).collect();
    let zigzag: Vec<Point> = (0..9).map(|k| [10.0 + f64::from(k), 10.0 + f64::from(k % 2)]).collect();
    for q in [chords(6, 2.0, 0.0, 360.0), oval, zigzag, chords(4, 2.0, 0.0, 90.0)] {
        assert!(stays(path(&q)), "{q:?}");
    }
    let mut dashed = path(&chords(12, 1.0, 0.0, 360.0));
    dashed.stroke.as_mut().unwrap().dash = vec![0.5, 0.5];
    assert!(stays(dashed));
    assert!(stays(Path { fill: Some(Default::default()), ..path(&chords(12, 1.0, 0.0, 360.0)) }));
}

#[test]
fn a_bar_filled_with_lines_is_a_filled_one() {
    // 0.6 mm wide and 3 mm long; the pen is 0.25 mm wide.
    let bar = |gap: f64, long: f64| {
        let outline = path(&[[10.0, 10.0], [10.6, 10.0], [10.6, 13.0], [10.0, 13.0], [10.0, 10.0]]);
        let n = (3.0 / gap).round() as usize;
        std::iter::once(outline).chain((0..=n).map(move |k| line(k + 1, [10.0, 10.0 + gap * k as f64], [10.0 + long, 10.0 + gap * k as f64]))).collect::<Vec<_>>()
    };
    let filled = tidied(bar(0.25, 0.6));
    assert_eq!((filled.len(), filled[0].fill.is_some(), filled[0].segments.len()), (1, true, 4));
    // Lines with room between them, as in a table or the winding of a relay, and ones that end within the box.
    for other in [bar(0.5, 0.6), bar(0.25, 0.3)] {
        let n = other.len();
        let all = tidied(other);
        assert!(all.len() == n && all.iter().all(|p| p.fill.is_none()));
    }
}
