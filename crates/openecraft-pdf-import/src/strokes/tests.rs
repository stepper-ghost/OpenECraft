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
    // Two rings with a hair of white between them are a dot, the thin ones of a terminal are not.
    let two = |width: f64| tidied([0.3, 0.6].map(|r| Path { stroke: Some(Stroke { color: Default::default(), width, dash: Vec::new() }), ..ring(r) }).into());
    assert!(two(0.25).len() == 1 && two(0.25)[0].fill.is_some());
    assert!(two(0.13).len() == 2 && two(0.13).iter().all(|p| p.fill.is_none()));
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

/// How many of the first `n` paths are solid after tidying.
fn solid(paths: Vec<Path>, n: usize) -> usize {
    tidied(paths)[..n].iter().filter(|p| p.stroke.as_ref().is_some_and(|s| s.dash.is_empty())).count()
}

/// Lines in dashes and dots, each a path of its own.
fn dotted(lines: &[(Point, Point)]) -> Vec<Path> {
    let mut all: Vec<Path> = lines.iter().enumerate().map(|(z, l)| line(z, l.0, l.1)).collect();
    all.iter_mut().filter_map(|p| p.stroke.as_mut()).for_each(|s| s.dash = vec![3.0, 0.5, 0.25, 0.5, 0.25, 0.5]);
    all
}

#[test]
fn a_conductor_of_dashes_and_dots_from_symbol_to_symbol_is_solid() {
    // Down, round a corner, and a branch that leaves it over a slant.
    let run = dotted(&[([50.0, 20.0], [50.0, 60.0]), ([50.0, 60.0], [90.0, 60.0]), ([50.0, 38.0], [52.0, 40.0]), ([52.0, 40.0], [70.0, 40.0])]);
    let stub = line(4, [50.0, 16.0], [50.0, 20.0]);
    let terminal = Path { segments: vec![Segment::Circle { c: [70.75, 40.0], r: 0.75 }], z: 5, ..path(&[]) };
    let arrow = Path { fill: Some([255, 0, 0]), z: 6, ..path(&[[89.0, 59.0], [92.0, 60.0], [89.0, 61.0], [89.0, 59.0]]) };
    let all = [run, vec![stub, terminal, arrow]].concat();
    assert_eq!(solid(all.clone(), 4), 4);
    // Without the symbol at one of its ends it is not clear what it is.
    for k in 4..7 {
        let mut less = all.clone();
        less.remove(k);
        assert_eq!(solid(less, 4), 0, "{k}");
    }
}

#[test]
fn boxes_and_other_lines_of_dashes_and_dots_stay_as_they_are() {
    // A line across the sheet over two conductors.
    let mut across = dotted(&[([20.0, 50.0], [400.0, 50.0])]);
    across.extend([line(1, [60.0, 20.0], [60.0, 80.0]), line(2, [90.0, 20.0], [90.0, 80.0])]);
    assert_eq!(solid(across, 1), 0);
    // The sides of a box, with conductors that end on it from both sides.
    let mut sides = dotted(&[([20.0, 20.0], [80.0, 20.0]), ([80.0, 20.0], [80.0, 60.0]), ([80.0, 60.0], [20.0, 60.0]), ([20.0, 60.0], [20.0, 20.0])]);
    sides.extend([line(4, [10.0, 40.0], [20.0, 40.0]), line(5, [80.0, 40.0], [99.0, 40.0])]);
    assert_eq!(solid(sides, 4), 0);
    // A linkage from blade to blade.
    let mut linkage = dotted(&[([31.0, 40.0], [51.0, 40.0])]);
    linkage.extend([line(1, [30.0, 38.0], [32.0, 42.0]), line(2, [50.0, 38.0], [52.0, 42.0])]);
    assert_eq!(solid(linkage, 1), 0);
    // Two lines of one kind that only cross are not one run.
    let mut crossing = dotted(&[([40.0, 20.0], [40.0, 60.0]), ([20.0, 40.0], [60.0, 40.0])]);
    crossing.extend([line(2, [40.0, 16.0], [40.0, 20.0]), line(3, [40.0, 60.0], [40.0, 64.0])]);
    assert_eq!(solid(crossing, 2), 1);
}

#[test]
fn a_body_drawn_in_one_stroke_with_its_leg_is_a_path_of_its_own() {
    // A conductor that ends in the middle of the short side of a resistor and goes on round it.
    let way = [[80.0, 60.0], [103.0, 60.0], [103.0, 58.0], [109.0, 58.0], [109.0, 62.0], [103.0, 62.0], [103.0, 60.0]];
    let parts = tidied(vec![path(&way)]);
    assert_eq!(parts.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [1, 5]);
    assert_eq!(parts[0].segments, [Segment::Line([80.0, 60.0], [103.0, 60.0])]);
    // The body first.
    let back: Vec<Point> = way.iter().rev().copied().collect();
    assert_eq!(tidied(vec![path(&back)]).iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [5, 1]);
    // One that does not come back to where it began, and one round something large.
    assert_eq!(tidied(vec![path(&way[..6])]).len(), 1);
    let large = way.map(|p| [p[0] * 4.0 - 320.0, p[1] * 4.0 - 200.0]);
    assert_eq!(tidied(vec![path(&large)]).len(), 1);
}

#[test]
fn arcs_and_curves_all_the_way_round_are_a_circle() {
    let r = 4.2;
    let arc = |start: f64, end: f64| {
        let at = |w: f64| [50.0 + r * w.to_radians().cos(), 50.0 + r * w.to_radians().sin()];
        Segment::Arc { c: [50.0, 50.0], a: at(start), b: at(end), r, start, end }
    };
    // The upper half as two curves whose points have one decimal place too few.
    let k = 0.5523 * r;
    let upper = |off: f64| [
        Segment::Bezier([[50.0 - r, 50.0], [50.0 - r, 50.0 - k], [50.0 - k, 50.0 - r + off], [50.0, 50.0 - r + off]]),
        Segment::Bezier([[50.0, 50.0 - r + off], [50.0 + k, 50.0 - r + off], [50.0 + r, 50.0 - k], [50.0 + r, 50.0]]),
    ];
    let of = |segments: Vec<Segment>| tidied(vec![Path { segments, ..path(&[]) }])[0].segments.clone();
    let half = arc(0.0, 180.0);
    let whole = of([vec![half.clone()], upper(0.03).to_vec()].concat());
    let [Segment::Circle { c, r: found }] = whole[..] else { panic!("{whole:?}") };
    assert!(dist(c, [50.0, 50.0]) < 0.05 && (found - r).abs() < 0.05);
    // An oval, a ring with a gap, and a half circle.
    assert_eq!(of([vec![half.clone()], upper(0.8).to_vec()].concat()).len(), 3);
    assert_eq!(of(vec![half.clone(), upper(0.0)[0].clone()]).len(), 2);
    assert!(matches!(of(vec![half.clone()])[..], [Segment::Arc { .. }]));
    // The conductor ends at the edge of a motor and goes on into the circle around an earth.
    let round = || Path { segments: vec![half.clone(), arc(180.0, 270.0), arc(270.0, 360.0)], ..path(&[]) };
    let parts = |end: f64| tidied(vec![round(), path(&[[50.0, 30.0], [50.0, end]])])[0].segments.len();
    assert_eq!((parts(50.0 - r), parts(50.0)), (1, 3));
}

#[test]
fn a_circle_filled_with_the_colour_of_the_paper_is_no_dot() {
    let filled = |fill: [u8; 3], line: [u8; 3], width: f64| {
        let stroke = Some(Stroke { color: line, width, dash: Vec::new() });
        tidied(vec![Path { segments: vec![Segment::Circle { c: [50.0, 50.0], r: 0.7 }], fill: Some(fill), stroke, ..Path::default() }])[0].fill.is_some()
    };
    assert!(!filled([255; 3], [0; 3], 0.25));
    // A dot, one in a light colour with nothing around it, and one whose outline fills it.
    assert!(filled([0; 3], [0; 3], 0.25));
    assert!(filled([255; 3], [255; 3], 0.25));
    assert!(filled([255; 3], [0; 3], 0.8));
}

#[test]
fn a_dotted_conductor_with_its_corners_in_one_path_is_solid() {
    let run = |points: &[Point]| {
        let mut p = path(points);
        p.stroke.iter_mut().for_each(|s| s.dash = vec![3.0, 0.5, 0.25, 0.5]);
        p
    };
    // From the leg of a symbol, that begins a trace farther on, round two corners to a terminal.
    let conductor = || run(&[[50.0, 20.0], [50.0, 60.0], [90.0, 60.0], [90.0, 80.0]]);
    let stub = |x: f64, y: f64| line(4, [x, y - 4.0], [x, y]);
    let terminal = Path { segments: vec![Segment::Circle { c: [90.0, 80.75], r: 0.75 }], z: 5, ..path(&[]) };
    assert_eq!(solid(vec![conductor(), stub(50.0, 19.7), terminal.clone()], 1), 1);
    // The line is too far off, beside it, or there is none.
    for less in [vec![stub(50.0, 19.0)], vec![stub(50.3, 19.7)], Vec::new()] {
        assert_eq!(solid([vec![conductor(), terminal.clone()], less].concat(), 1), 0);
    }
    // An outline in one path, with a conductor that ends at its corner.
    let around = run(&[[50.0, 20.0], [90.0, 20.0], [90.0, 60.0], [50.0, 60.0], [50.0, 20.0]]);
    assert_eq!(solid(vec![around, stub(50.0, 20.0), terminal], 1), 0);
}

#[test]
fn an_outline_that_repeats_its_first_line_goes_round_once() {
    let c = [[10.0, 10.0], [20.0, 10.0], [20.0, 30.0], [10.0, 30.0]];
    let of = |more: &[Point]| tidied(vec![path(&[&c[..], more].concat())])[0].segments.len();
    assert_eq!([of(&[c[0]]), of(&[c[0], c[1]])], [4, 4]);
    // A line of another length is no repetition.
    assert_eq!(of(&[c[0], [15.0, 10.0]]), 5);
}

#[test]
fn a_polygon_with_corners_off_the_circle_keeps_them() {
    // Its sides are as equal as chords may be, its corners up to 0.2 mm off the circle through three of them.
    let flat: Vec<Point> = chords(12, 2.0, 0.0, 360.0).iter().map(|p| [p[0], 30.0 + (p[1] - 30.0) * 0.9]).collect();
    assert_eq!(tidied(vec![path(&flat)])[0].segments, path(&flat).segments);
}

/// Conductors with gaps for contacts and corners cut off, all in one path, and what else the same pen drew.
fn pen(more: &[(Point, Point)]) -> Path {
    let conductors = [([32.0, 140.0], [148.0, 140.0]), ([149.4, 103.0], [149.4, 118.4]), ([43.4, 78.0], [43.4, 101.6]), ([43.4, 101.6], [148.0, 101.6]), ([149.4, 124.0], [149.4, 139.0])];
    Path { segments: conductors.iter().chain(more).map(|l| Segment::Line(l.0, l.1)).collect(), ..path(&[]) }
}

/// The point of an arrow to the right with its foot here, and the short line through it.
fn point_right(x: f64, y: f64) -> [(Point, Point); 4] {
    [([x, y - 0.4], [x + 1.0, y]), ([x, y + 0.4], [x + 1.0, y]), ([x, y - 0.4], [x, y + 0.4]), ([x - 0.4, y], [x + 0.9, y])]
}

#[test]
fn the_point_of_an_arrow_among_conductors_in_one_path_is_a_path_of_its_own() {
    let counts = |p: Path| tidied(vec![p]).iter().map(|p| p.segments.len()).collect::<Vec<_>>();
    let all = tidied(vec![pen(&point_right(31.6, 140.0))]);
    assert_eq!(all.iter().map(|p| p.segments.len()).collect::<Vec<_>>(), [5, 4]);
    assert!(crate::wires::upright(&all[0].segments));
    // One at the end of a conductor that points away from it, and two of them.
    assert_eq!(counts(pen(&point_right(147.5, 140.0))), [5, 4]);
    assert_eq!(counts(pen(&[point_right(31.6, 140.0), point_right(147.5, 140.0)].concat())), [5, 4, 4]);
}

#[test]
fn a_path_with_more_than_conductors_and_points_of_arrows_stays_whole() {
    let whole = |more: &[(Point, Point)]| tidied(vec![pen(more)]).len() == 1;
    let arrow = point_right(31.6, 140.0);
    // The bar of a diode at the tip, a point amid a line, and one without a conductor.
    assert!(whole(&[&arrow[..], &[([32.6, 139.6], [32.6, 140.4])]].concat()));
    assert!(whole(&point_right(80.0, 140.0)));
    assert!(whole(&point_right(80.0, 20.0)));
    // Another slant, and a point that is open or leans to one side.
    assert!(whole(&[&arrow[..], &[([100.0, 20.0], [104.0, 30.0])]].concat()));
    assert!(whole(&arrow[..2]));
    assert!(whole(&[([31.6, 139.2], [32.6, 140.0]), ([31.6, 140.4], [32.6, 140.0]), ([31.6, 139.2], [31.6, 140.4])]));
    // The box of a device with its arrow, though the same lines make a box.
    let sides = [([200.0, 50.0], [220.0, 50.0]), ([220.0, 50.0], [220.0, 60.0]), ([220.0, 60.0], [200.0, 60.0]), ([200.0, 60.0], [200.0, 50.0])];
    assert!(whole(&[&arrow[..], &sides].concat()));
    // The dashes of a housing beside one line with an arrow.
    let dashes: Vec<(Point, Point)> = (0..12).map(|n| ([20.0, 50.0 + 5.0 * f64::from(n)], [20.0, 53.0 + 5.0 * f64::from(n)])).collect();
    let all = [&[([32.0, 140.0], [45.0, 140.0])][..], &point_right(31.6, 140.0), &dashes].concat();
    assert_eq!(tidied(vec![Path { segments: all.iter().map(|l| Segment::Line(l.0, l.1)).collect(), ..path(&[]) }]).len(), 1);
    // A small symbol alone.
    let small = Path { segments: point_right(31.6, 140.0).iter().chain(&[([32.0, 140.0], [35.0, 140.0])]).map(|l| Segment::Line(l.0, l.1)).collect(), ..path(&[]) };
    assert_eq!(tidied(vec![small]).len(), 1);
}

/// Dashes of 2.5 mm along y = 20 with a dot in each gap of 1.5 mm, six of them.
fn beaded() -> Vec<Path> {
    let dot = |k: usize| Path { z: 2 * k + 1, segments: vec![Segment::Circle { c: [13.25 + 4.0 * k as f64, 20.0], r: 0.775 }], stroke: None, fill: Some(Default::default()), ..path(&[]) };
    (0..7).map(|k| line(2 * k, [10.0 + 4.0 * k as f64, 20.0], [12.5 + 4.0 * k as f64, 20.0])).chain((0..6).map(dot)).collect()
}

fn dots(paths: &[Path]) -> usize {
    paths.iter().filter(|p| p.fill.is_some()).count()
}

#[test]
fn the_dots_in_the_gaps_of_a_dashed_line_belong_to_it() {
    // A conductor passes it at a dot.
    let mut paths = beaded();
    paths.push(line(40, [21.25, 5.0], [21.25, 40.0]));
    // Conductors have corners.
    paths.extend((0..4).map(|k| line(200 + 20 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(320, [100.0, 5.0], [130.0, 5.0]));
    let page = Page { paths: tidied(paths), width: 420.0, height: 297.0, ..Page::default() };
    assert_eq!(page.paths.len(), 7);
    assert_eq!(only_line(&page.paths[0]), Some(([10.0, 20.0], [36.5, 20.0])));
    let w = crate::symbols::recognise(&page).wiring;
    let net = |p: Point| w.wires.iter().position(|l| from_line(p, l.a, l.b) <= TOUCH).map(|k| w.net_of[k]).unwrap();
    assert_eq!(net([11.0, 20.0]), net([36.0, 20.0]));
    assert_ne!(net([11.0, 20.0]), net([21.25, 10.0]));
}

#[test]
fn joints_in_a_row_stay_dots() {
    // All dots but one in another colour, and two dots alone.
    let mut red = beaded();
    red.iter_mut().filter(|p| p.fill.is_some()).for_each(|p| p.fill = Some([200, 0, 0]));
    assert_eq!(dots(&tidied(red)), 6);
    let mut two = beaded();
    two.truncate(9);
    assert_eq!(dots(&tidied(two)), 2);
    // On a line that goes on below them.
    let mut below = beaded().split_off(7);
    below.push(line(40, [10.0, 20.0], [36.5, 20.0]));
    assert_eq!(dots(&tidied(below)), 6);
    // A third line ends at each of them.
    let mut branches = beaded();
    branches.extend((0..6).map(|k| line(40 + k, [13.25 + 4.0 * k as f64, 20.0], [13.25 + 4.0 * k as f64, 30.0])));
    assert_eq!(dots(&tidied(branches)), 6);
    // Unequal steps: the dashes between them grow.
    let at = |k: usize| 10.0 + 4.0 * k as f64 + (k * k) as f64;
    let mut uneven: Vec<Path> = (0..6).map(|k| line(2 * k, [at(k) + 0.775, 20.0], [at(k + 1) - 0.775, 20.0])).collect();
    uneven.extend((1..6).map(|k| Path { segments: vec![Segment::Circle { c: [at(k), 20.0], r: 0.775 }], ..beaded()[7].clone() }));
    assert_eq!(dots(&tidied(uneven)), 5);
}

#[test]
fn only_an_open_path_of_the_drawing_is_taken_apart() {
    let parts = |change: fn(&mut Path)| {
        let mut p = pen(&point_right(31.6, 140.0));
        change(&mut p);
        tidied(vec![p]).len()
    };
    assert_eq!(parts(|_| {}), 2);
    assert_eq!((parts(|p| p.fill = Some([0; 3])), parts(|p| p.stroke = None), parts(|p| p.role = Role::Apart)), (1, 1, 1));
}

#[test]
fn a_large_triangle_or_one_with_another_line_at_it_is_no_arrow() {
    let whole = |more: &[(Point, Point)]| tidied(vec![pen(more)]).len() == 1;
    let point = |long: f64| [([31.6, 139.6], [31.6 + long, 140.0]), ([31.6, 140.4], [31.6 + long, 140.0]), ([31.6, 139.6], [31.6, 140.4])];
    assert!(!whole(&point(3.0)) && whole(&point(5.5)));
    // A line crosswise behind its foot, and one along it but off its middle.
    let arrow = point_right(31.6, 140.0);
    assert!(whole(&[&arrow[..], &[([31.8, 137.0], [31.8, 139.7])]].concat()));
    assert!(whole(&[&arrow[..], &[([25.0, 140.3], [31.6, 140.3])]].concat()));
    // Two conductors are too few to tell.
    let few = |n: usize| {
        let lines = [([32.0, 140.0], [148.0, 140.0]), ([149.4, 103.0], [149.4, 118.4]), ([43.4, 78.0], [43.4, 101.6])];
        tidied(vec![Path { segments: lines[..n].iter().chain(&arrow).map(|l| Segment::Line(l.0, l.1)).collect(), ..path(&[]) }]).len()
    };
    assert_eq!((few(2), few(3)), (1, 2));
}

#[test]
fn dots_are_beads_only_at_the_ends_of_equal_dashes_in_their_row() {
    let left = |change: &dyn Fn(usize, &mut Path)| {
        let mut paths = beaded();
        paths.iter_mut().enumerate().for_each(|(k, p)| change(k, p));
        dots(&tidied(paths))
    };
    assert_eq!(left(&|_, _| {}), 0);
    // Every other dash in another width, dots that do not reach the dashes or lie over them, and dashes beside their middle.
    assert_eq!(left(&|k, p| if k < 7 && k % 2 == 0 { p.stroke.as_mut().unwrap().width = 0.7 }), 6);
    let round = |r: f64| move |k: usize, p: &mut Path| if k >= 7 { p.segments = vec![Segment::Circle { c: [13.25 + 4.0 * (k - 7) as f64, 20.0], r }] };
    assert_eq!((left(&round(0.5)), left(&round(1.0))), (6, 6));
    assert_eq!(left(&|k, p| if k < 7 { let x = 10.0 + 4.0 * k as f64; p.segments = vec![Segment::Line([x, 20.2], [x + 2.5, 20.2])] }), 6);
    // Farther apart than dashes are long.
    let far = (0..7).map(|k| line(2 * k, [10.775 + 15.0 * k as f64, 20.0], [24.225 + 15.0 * k as f64, 20.0]));
    let between = (0..6).map(|k| Path { segments: vec![Segment::Circle { c: [25.0 + 15.0 * k as f64, 20.0], r: 0.775 }], ..beaded()[7].clone() });
    assert_eq!(dots(&tidied(far.chain(between).collect())), 6);
    // Two lines down from the sides of each.
    let down = (0..6).flat_map(|k| [-0.75, 0.75].map(|d| 13.25 + 4.0 * k as f64 + d)).enumerate().map(|(n, x)| line(40 + n, [x, 20.0], [x, 30.0]));
    assert_eq!(dots(&tidied(beaded().split_off(7).into_iter().chain(down).collect())), 6);
}

#[test]
fn only_the_dashes_of_a_row_with_beads_become_one_line() {
    // What is drawn beside the one line.
    let more = |lines: Vec<Path>| {
        let n = lines.len();
        let out = tidied(beaded().into_iter().chain(lines).collect());
        assert!(out.iter().filter_map(only_line).any(|l| l == ([10.0, 20.0], [36.5, 20.0])), "{out:?}");
        (out.len() - 1, n)
    };
    let stays = |lines: Vec<Path>| { let (left, n) = more(lines); left == n };
    // A dash in another row, one across it, a wider line and a conductor that begin at its end, and dashes without dots.
    assert!(stays(vec![line(40, [14.0, 25.0], [16.5, 25.0])]));
    assert!(stays(vec![line(40, [23.0, 20.0], [23.0, 25.0])]));
    assert!(stays(vec![Path { stroke: Some(crate::page::Stroke { color: [0; 3], width: 0.7, dash: Vec::new() }), ..line(40, [36.5, 20.0], [40.0, 20.0]) }]));
    assert!(stays(vec![line(40, [36.5, 20.0], [60.0, 20.0])]));
    assert!(stays(vec![line(40, [45.0, 20.0], [47.5, 20.0]), line(41, [47.5, 20.0], [50.0, 20.0])]));
}

/// So many conductors down from a rail, each through the blade of a contact, all drawn with one pen.
fn contacts_of_one_pen(count: usize) -> Path {
    let drop = |x: f64| [Segment::Line([x, 20.0], [x, 50.0]), Segment::Line([x, 55.0], [x - 3.0, 49.0]), Segment::Line([x, 55.0], [x, 80.0])];
    let rail = Segment::Line([20.0, 20.0], [180.0, 20.0]);
    Path { segments: std::iter::once(rail).chain((0..count).flat_map(|k| drop(30.0 + 15.0 * k as f64))).collect(), ..path(&[]) }
}

#[test]
fn a_pen_that_draws_conductors_and_symbols_in_one_path_is_lifted_between_them() {
    let all = tidied(vec![contacts_of_one_pen(6)]);
    assert!(all.len() > 6 && all.iter().filter(|p| crate::wires::upright(&p.segments)).map(|p| p.segments.len()).sum::<usize>() == 13);
    // Few long lines, or a filled shape.
    assert_eq!(tidied(vec![contacts_of_one_pen(5)]).len(), 1);
    assert_eq!(tidied(vec![Path { fill: Some([0; 3]), ..contacts_of_one_pen(6) }]).len(), 1);
    // Among many short lines, as in the picture of a housing.
    let mut housing = contacts_of_one_pen(6);
    housing.segments.extend((0..30).map(|k| Segment::Line([20.0 + 5.0 * f64::from(k), 85.0], [20.0 + 5.0 * f64::from(k), 88.0])));
    assert_eq!(tidied(vec![housing]).len(), 1);
    // A drawing no larger than a symbol.
    let mut flat = contacts_of_one_pen(6);
    flat.segments.retain(|s| s.ends().is_some_and(|e| e.0[1] < 50.0 && e.1[1] < 50.5));
    flat.segments.push(Segment::Line([30.0, 30.0], [33.0, 35.0]));
    flat.segments.extend((0..6).map(|k| Segment::Line([40.0 + 15.0 * f64::from(k), 30.0], [40.0 + 15.0 * f64::from(k), 38.0])));
    assert_eq!(tidied(vec![flat]).len(), 1);
}

#[test]
fn a_ring_filled_with_triangles_is_a_dot() {
    let c = [50.0, 50.0];
    let corner = |k: usize| (45.0 * k as f64).to_radians().sin_cos();
    // Eight triangles around the middle, without some of them, in paths of up to three, and the ring a little beside it.
    let fan = |r: f64, count: usize, fill: [u8; 3]| -> Vec<Path> {
        let at = |k: usize| [c[0] + r * corner(k).1, c[1] + r * corner(k).0];
        let sides = |k: usize| [Segment::Line(at(k), at(k + 1)), Segment::Line(at(k + 1), c), Segment::Line(c, at(k))];
        let all: Vec<usize> = (0..count).collect();
        all.chunks(3).enumerate().map(|(n, k)| Path { z: 11 + n, segments: k.iter().flat_map(|k| sides(*k)).collect(), fill: Some(fill), ..Path::default() }).collect()
    };
    let ring = |z: usize, r: f64| Path { z, segments: vec![Segment::Circle { c: [50.02, 49.98], r }], ..path(&[]) };
    let dots = |paths: Vec<Path>| {
        let all = tidied(paths);
        (all.len(), all.iter().filter(|p| crate::wires::is_dot(p)).count())
    };
    let after = |r: f64, count: usize, fill: [u8; 3]| [vec![ring(10, r)], fan(r, count, fill)].concat();
    assert_eq!(dots(after(0.3, 8, [0; 3])), (1, 1));
    assert_eq!(dots([fan(0.3, 8, [0; 3]), vec![ring(14, 0.3)]].concat()), (1, 1));
    // Half of it filled, the paper's colour, a large circle, and a ring with nothing in it.
    assert_eq!([dots(after(0.3, 4, [0; 3])), dots(after(0.3, 8, [255; 3])), dots(after(2.0, 8, [0; 3])), dots(after(0.3, 0, [0; 3]))], [(3, 0), (4, 0), (4, 0), (1, 0)]);
}
