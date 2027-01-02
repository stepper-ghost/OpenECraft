use super::*;
use crate::page::Stroke;

fn path(segments: Vec<Segment>, color: Rgb) -> Path {
    Path { segments, stroke: Some(Stroke { color, width: 0.25, dash: Vec::new() }), ..Path::default() }
}

/// Level lines at y = 10, each from and to, held by a line down from the first and the last end.
fn row(lines: &[(f64, f64)]) -> Vec<Path> {
    let mut all: Vec<Path> = lines.iter().map(|l| path(vec![Segment::Line([l.0, 10.0], [l.1, 10.0])], [0; 3])).collect();
    let ends = [lines[0].0, lines[lines.len() - 1].1];
    all.extend(ends.map(|x| path(vec![Segment::Line([x, 10.0], [x, 40.0])], [0; 3])));
    all
}

fn wiring(all: &[Path]) -> Wiring {
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    recognise(&paths, &[], &BTreeSet::from([250]), &HashSet::new())
}

/// How many level wires there are, how many are dashed, and what is reported as open.
fn level(all: &[Path]) -> (usize, usize, usize) {
    let w = wiring(all);
    let level: Vec<&Wire> = w.wires.iter().filter(|w| w.a[1] == w.b[1]).collect();
    (level.len(), level.iter().filter(|w| w.dashed).count(), w.findings.iter().filter(|f| f.text.starts_with("Pieces of lines")).count())
}

#[test]
fn conductors_in_a_row_with_small_gaps_stay_apart() {
    // As long as each other, a hair apart and as wide apart as dashes are.
    for gap in [0.2, 1.4] {
        let all = row(&[(10.0, 20.0), (20.0 + gap, 30.0 + gap), (30.0 + 2.0 * gap, 40.0 + 2.0 * gap)]);
        assert_eq!(level(&all), (3, 0, 2), "{gap}");
        let w = wiring(&all);
        let net = |x: f64| w.wires.iter().position(|w| w.a[1] == w.b[1] && w.a[0] <= x && x <= w.b[0]).map(|k| w.net_of[k]);
        assert_ne!(net(15.0), net(35.0 + 2.0 * gap));
    }
}

/// An upright conductor to y = 20 and the leg of a contact from `leg` on, both with caps of 0.125 mm.
fn before_a_leg(leg: f64) -> Vec<Path> {
    [([10.0, 5.0], [30.0, 5.0]), ([30.0, 5.0], [30.0, 20.0]), ([30.0, leg], [30.0, 23.0])].map(|(a, b)| Path { cap: 0.125, ..path(vec![Segment::Line(a, b)], [0; 3]) }).into()
}

/// Level conductors at y = 10, 15, … and upright ones at these places that leave each of them out by this much on both sides,
/// from the first of them, where they begin, down to y = 60.
fn with_gaps(rails: usize, uprights: &[f64], room: f64) -> Vec<Path> {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let y = |k: usize| 10.0 + 5.0 * k as f64;
    let mut all: Vec<Path> = (0..rails).map(|k| line([0.0, y(k)], [100.0, y(k)])).collect();
    for &x in uprights {
        all.extend((0..rails).map(|k| line([x, if k == 0 { y(0) } else { y(k) + room }], [x, if k + 1 < rails { y(k + 1) - room } else { 60.0 }])));
    }
    all
}

/// The net of the wire that ends at this place.
fn net_at(w: &Wiring, p: Point) -> Option<usize> {
    w.wires.iter().position(|l| dist(l.a, p) <= TOUCH || dist(l.b, p) <= TOUCH).map(|k| w.net_of[k])
}

#[test]
fn a_conductor_with_gaps_where_others_pass_through_is_one() {
    let w = wiring(&with_gaps(4, &[40.0, 70.0], 0.4));
    let rail = |k: usize| net_at(&w, [0.0, 10.0 + 5.0 * k as f64]);
    for x in [40.0, 70.0] {
        assert!(net_at(&w, [x, 60.0]).is_some() && net_at(&w, [x, 60.0]) == rail(0), "{x}");
    }
    assert!((1..4).all(|k| rail(k).is_some() && rail(k) != rail(0)));
}

#[test]
fn a_part_drawn_up_to_the_conductor_that_passes_goes_on_beyond_it() {
    let mut all = with_gaps(4, &[40.0], 0.4);
    // The last part begins at the last conductor itself.
    let last = all.len() - 1;
    all[last].segments = vec![Segment::Line([40.0, 25.0], [40.0, 60.0])];
    all.extend(with_gaps(4, &[70.0], 0.4).split_off(4));
    let w = wiring(&all);
    assert!(net_at(&w, [40.0, 60.0]) == net_at(&w, [0.0, 10.0]) && net_at(&w, [40.0, 60.0]) != net_at(&w, [0.0, 25.0]));
}

#[test]
fn gaps_are_closed_only_where_the_sheet_shows_what_they_are() {
    let apart = |all: &[Path]| {
        let w = wiring(all);
        net_at(&w, [40.0, 60.0]) != net_at(&w, [0.0, 10.0])
    };
    // One gap alone.
    assert!(apart(&with_gaps(2, &[40.0], 0.4)));
    // A dot in a gap.
    let mut all = with_gaps(4, &[40.0, 70.0], 0.4);
    all.push(Path { segments: vec![Segment::Circle { c: [40.0, 15.0], r: 0.5 }], fill: Some([0; 3]), ..Path::default() });
    assert!(apart(&all));
    // A conductor that ends in the gap.
    let mut all = with_gaps(4, &[40.0, 70.0], 0.4);
    all[1].segments = vec![Segment::Line([0.0, 15.0], [40.0, 15.0])];
    assert!(apart(&all));
}

#[test]
fn lines_in_a_row_whose_caps_touch_are_one_conductor() {
    let w = wiring(&before_a_leg(20.25));
    assert_eq!((w.nets.len(), w.ends.len()), (1, 2));
    // The conductor goes on to the leg.
    assert!(w.wires.iter().any(|l| l.a == [30.0, 5.0] && l.b == [30.0, 20.25]));
}

#[test]
fn lines_in_a_row_that_do_not_touch_in_print_stay_apart() {
    // Wider apart than the caps reach.
    assert_eq!(wiring(&before_a_leg(20.4)).nets.len(), 2);
    // Without caps the drawing shows the gap.
    let mut all = before_a_leg(20.25);
    all.iter_mut().for_each(|p| p.cap = 0.0);
    assert_eq!(wiring(&all).nets.len(), 2);
    // An edge between two devices.
    let mut all = before_a_leg(20.25);
    all.push(Path { stroke: Some(Stroke { color: [0; 3], width: 0.1, dash: Vec::new() }), ..path(vec![Segment::Line([20.0, 20.12], [40.0, 20.12])], [0; 3]) });
    let w = wiring(&all);
    let net = |y: f64| w.wires.iter().position(|l| l.a == [30.0, y]).map(|k| w.net_of[k]);
    assert_ne!(net(5.0), net(20.25));
}

#[test]
fn a_conductor_that_ends_at_a_round_outline_does_not_join_the_leg_inside() {
    let joined = |outline: Vec<Segment>| {
        let mut all = before_a_leg(20.25);
        all.push(Path { stroke: Some(Stroke { color: [0; 3], width: 0.1, dash: Vec::new() }), ..path(outline, [0; 3]) });
        let w = wiring(&all);
        let net = |y: f64| w.wires.iter().position(|l| l.a == [30.0, y]).map(|k| w.net_of[k]);
        assert!(net(5.0).is_some() && net(20.25).is_some());
        net(5.0) == net(20.25)
    };
    let round = |x: f64| vec![Segment::Bezier([[x - 5.0, 26.0], [x - 5.0, 22.7], [x - 2.8, 20.0], [x, 20.0]]), Segment::Bezier([[x, 20.0], [x + 2.8, 20.0], [x + 5.0, 22.7], [x + 5.0, 26.0]])];
    // Where the conductor ends is its uppermost point, or one beside it.
    assert!(!joined(round(30.0)));
    assert!(!joined(round(30.5)));
    assert!(!joined(vec![Segment::Circle { c: [30.0, 26.0], r: 6.0 }]));
    // The reader makes arcs of curves around one middle: both halves of a motor, or its four quarters.
    let arc = |start: f64, end: f64| {
        let at = |turn: f64| [30.0 + 6.0 * turn.to_radians().cos(), 26.0 + 6.0 * turn.to_radians().sin()];
        Segment::Arc { c: [30.0, 26.0], a: at(start), b: at(end), r: 6.0, start, end }
    };
    assert!(!joined(vec![arc(180.0, 360.0)]));
    assert!(!joined(vec![arc(180.0, 270.0), arc(270.0, 360.0)]));
    // One beside the conductor says nothing, nor does the half of the motor on the other side.
    assert!(joined(round(50.0)));
    assert!(joined(vec![arc(0.0, 180.0)]));
}

#[test]
fn short_dashes_do_not_join_the_conductors_at_their_ends() {
    let (count, dashed, open) = level(&row(&[(10.0, 30.0), (31.0, 33.0), (34.0, 36.0), (37.0, 39.0), (40.0, 60.0)]));
    assert_eq!((count, dashed, open), (3, 1, 2));
}

#[test]
fn the_fixed_contacts_of_a_changeover_are_no_dashes() {
    // Two contacts in one row, all their lines as long as each other; each line leads round a corner to a conductor.
    let stubs = [(10.0, 10.8), (11.87, 12.67), (30.0, 30.8), (31.87, 32.67)];
    let mut all = row(&stubs);
    // With a corner at one end only they are dashes, as those from pole to pole.
    assert_eq!(level(&all).1, 2);
    all.extend([12.67, 30.0].map(|x| path(vec![Segment::Line([x, 10.0], [x, 40.0])], [0; 3])));
    assert_eq!(level(&all).1, 0);
    let w = wiring(&all);
    let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]);
    assert!(net(10.0).is_some() && net(12.67).is_some());
    assert_ne!(net(10.0), net(12.67));
}

#[test]
fn a_dashed_line_goes_on_round_corners_with_two_dashes_between_them() {
    // Two narrow outlines in one row: at the top of each only two dashes, with a smaller gap than at its sides.
    let sides = [10.0, 11.6, 30.0, 31.6];
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let top = |gap: f64| sides.chunks(2).flat_map(|s| [(s[0], s[0] + 0.8 - gap / 2.0), (s[0] + 0.8 + gap / 2.0, s[1])]).map(|(a, b)| line([a, 10.0], [b, 10.0])).collect::<Vec<_>>();
    let dashes = |x: f64| (0..6).map(move |k| 10.0 + 1.5 * f64::from(k)).map(move |y| line([x, y], [x, y + 1.0]));
    // How many level lines are one of dashes, and how many gaps are left open.
    let joined = |all: &[Path]| {
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let pieces = paths.iter().filter_map(|(k, p)| match p.segments[..] {
            [Segment::Line(a, b)] if a[0] == b[0] || a[1] == b[1] => Some(Piece::new(a, b, a[1] == b[1], p, *k)),
            _ => None,
        });
        let mut open = Vec::new();
        let out = dashed(pieces.collect(), &Marks::of(&paths, &[]), &mut open);
        (out.iter().filter(|p| p.level && !p.dash.is_empty()).count(), open.len())
    };
    let outlines = |gap: f64| [top(gap), sides.iter().flat_map(|x| dashes(*x)).collect()].concat();
    assert_eq!(joined(&outlines(0.2)), (2, 0));
    // One dash leads from the corner to the next one, where the dashed line goes on: four more level lines.
    let mut steps = [top(0.2), sides.iter().map(|x| line([*x, 10.0], [*x, 12.0])).collect()].concat();
    steps.extend([5.5, 11.6, 25.5, 31.6].iter().flat_map(|from| (0..3).map(move |k| from + 1.75 * f64::from(k))).map(|x| line([x, 12.0], [x + 1.0, 12.0])));
    assert_eq!(joined(&steps), (6, 0));
    // Conductors without dashes lead to an open contact, and so may one on one side alone.
    let solid = |from: usize| [top(0.2), sides[..from].iter().flat_map(|x| dashes(*x)).collect(), sides[from..].iter().map(|x| line([*x, 10.0], [*x, 40.0])).collect()].concat();
    assert_eq!(joined(&solid(0)), (0, 2));
    assert_eq!(joined(&solid(3)), (1, 1));
    // A gap wider than those of the dashed line, and a blade that ends at it, are a contact in a dashed conductor.
    assert_eq!(joined(&outlines(0.9)), (0, 2));
    let mut blade = outlines(0.2);
    blade.push(line([10.9, 10.0], [10.2, 11.5]));
    assert_eq!(joined(&blade), (1, 1));
    // Two boxes, each with a gap in the middle of its top and its bottom.
    let mut boxes: Vec<Path> = Vec::new();
    for x in [10.0, 24.0] {
        boxes.extend([10.0, 14.3].iter().flat_map(|y| [line([x, *y], [x + 1.5, *y]), line([x + 2.9, *y], [x + 4.4, *y])]));
        boxes.extend([x, x + 4.4].map(|x| line([x, 10.0], [x, 14.3])));
    }
    assert_eq!(joined(&boxes), (4, 0));
    // Where a conductor leads to one of them, it may be two contacts side by side.
    boxes.push(line([14.4, 12.0], [20.0, 12.0]));
    assert_eq!(joined(&boxes), (2, 2));
}

#[test]
fn the_legs_of_a_capacitor_are_no_dashes() {
    // Its legs go straight on into pieces of conductor as long as they are.
    let w = wiring(&row(&[(10.0, 11.31), (11.31, 12.62), (13.94, 15.25), (15.25, 16.56)]));
    let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]);
    assert!(net(10.0).is_some() && net(16.56).is_some());
    assert_ne!(net(10.0), net(16.56));
}

#[test]
fn unequal_gaps_make_no_dashed_line() {
    assert_eq!(level(&row(&[(10.0, 13.0), (13.3, 16.3), (17.8, 20.8), (21.1, 24.1)])), (4, 0, 3));
}

#[test]
fn a_box_or_another_color_in_a_row_is_no_gap() {
    let lines = [(10.0, 13.0), (14.2, 17.2), (18.4, 21.4)];
    let mut all = row(&lines);
    // Terminals drawn as squares.
    for x in [13.0, 17.2] {
        let c = [[x, 9.4], [x + 1.2, 9.4], [x + 1.2, 10.6], [x, 10.6], [x, 9.4]];
        all.push(path(c.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]));
    }
    assert_eq!(level(&all).1, 0);
    let mut all = row(&lines);
    all[1] = path(all[1].segments.clone(), [255, 0, 0]);
    assert_eq!(level(&all).1, 0);
}

#[test]
fn a_symbol_in_a_row_is_no_gap_once_it_is_known() {
    let lines = [(10.0, 13.0), (14.2, 17.2), (18.4, 21.4)];
    let dashed = |symbol: &dyn Fn(f64) -> Path| {
        let mut all = row(&lines);
        let first = all.len();
        all.extend([13.0, 17.2].map(symbol));
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let w = recognise(&paths, &[], &BTreeSet::from([250]), &(first..all.len()).collect());
        w.wires.iter().filter(|w| w.dashed).count()
    };
    let through = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    // A square in four lines and in one, a diode, and the plates of a capacitor.
    assert_eq!(dashed(&|x| through(&[[x, 9.4], [x + 1.2, 9.4], [x + 1.2, 10.6], [x, 10.6], [x, 9.4]])), 0);
    assert_eq!(dashed(&|x| path(vec![Segment::Rect([x, 9.4], [x + 1.2, 10.6])], [0; 3])), 0);
    assert_eq!(dashed(&|x| through(&[[x, 9.4], [x + 1.2, 10.0], [x, 10.6], [x, 9.4]])), 0);
    assert_eq!(dashed(&|x| path(vec![Segment::Line([x, 9.0], [x, 11.0]), Segment::Line([x + 1.2, 9.0], [x + 1.2, 11.0])], [0; 3])), 0);
    // Something beside the row says nothing.
    assert_eq!(dashed(&|x| path(vec![Segment::Rect([x, 11.4], [x + 1.2, 12.6])], [0; 3])), 1);
}

#[test]
fn a_gap_filled_by_a_line_a_trace_beside_is_not_reported() {
    let mut all = row(&[(10.0, 20.0), (21.2, 31.2), (32.4, 42.4)]);
    all.extend([20.0, 31.2].map(|x| path(vec![Segment::Line([x, 10.02], [x + 1.2, 10.02])], [0; 3])));
    assert_eq!(level(&all), (5, 0, 0));
    let w = wiring(&all);
    assert!(w.net_of.iter().all(|n| *n == w.net_of[0]));
}

#[test]
fn a_dashed_conductor_is_one() {
    let dashes: Vec<(f64, f64)> = (0..12).map(|k| (10.0 + 3.0 * f64::from(k), 12.0 + 3.0 * f64::from(k))).collect();
    assert_eq!(level(&row(&dashes)), (1, 1, 0));
    // The last dash is cut off, the first is a short solid part.
    let mut cut = dashes.clone();
    cut[0].0 = 7.0;
    cut[11].1 -= 1.2;
    assert_eq!(level(&row(&cut)), (1, 1, 0));
}

#[test]
fn a_protective_conductor_with_dots_between_its_dashes_is_one() {
    // Dashes of 8 mm with a dot of 0.4 mm between them.
    let pieces: Vec<(f64, f64)> = (0..7).map(|k| 10.0 + 5.7 * f64::from(k)).enumerate().map(|(k, x)| if k % 2 == 0 { (x, x + 8.0) } else { (x + 3.8, x + 4.2) }).collect();
    let named = |pieces: &[(f64, f64)], text: &str, y: f64| {
        let all = row(pieces);
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let name = Text { text: text.into(), at: [20.0, y], size: 2.5, width: 4.0, sure: true, ..Text::default() };
        let w = recognise(&paths, &[name], &BTreeSet::from([250]), &HashSet::new());
        let level: Vec<&Wire> = w.wires.iter().filter(|w| w.a[1] == w.b[1]).collect();
        level.len() == 1 && level[0].dashed && w.nets.len() == 1
    };
    assert!(named(&pieces, "PE", 9.0) && named(&pieces, "GN/YE", 9.0));
    // The outline of a device or an axis, without the name or with it farther away.
    assert!(!named(&pieces, "M1", 9.0) && !named(&pieces, "", 9.0) && !named(&pieces, "PE", 2.0));
    // Two dots between the dashes, and once one and once two.
    let two = [(10.0, 18.0), (19.5, 20.0), (21.5, 22.0), (23.5, 31.5), (33.0, 33.5), (35.0, 35.5), (37.0, 45.0)];
    assert!(named(&two, "PE", 9.0));
    let mixed = [(10.0, 18.0), (19.5, 20.0), (21.5, 22.0), (23.5, 31.5), (33.0, 33.5), (35.0, 43.0)];
    assert!(!named(&mixed, "PE", 9.0));
    // Dashes of different lengths.
    let uneven = [(10.0, 18.0), (19.5, 20.0), (21.5, 26.0), (27.5, 28.0), (29.5, 37.5), (39.0, 39.5), (41.0, 49.0)];
    assert!(!named(&uneven, "PE", 9.0));
}

#[test]
fn conductors_drawn_twice_are_no_table() {
    // A rail with a branch down, held at its ends by lines of another width; each line drawn `times` times.
    let sheet = |lines: &[(Point, Point)], times: usize| {
        let mut all: Vec<Path> = lines.iter().flat_map(|l| (0..times).map(|_| path(vec![Segment::Line(l.0, l.1)], [0; 3]))).collect();
        for x in [10.0, 30.0, 50.0] {
            let mut bar = path(vec![Segment::Line([x - 2.0, 40.0], [x + 2.0, 40.0])], [0; 3]);
            bar.stroke = Some(Stroke { color: [0; 3], width: 0.7, dash: Vec::new() });
            all.push(bar);
        }
        wiring(&all)
    };
    let tables = |w: &Wiring| w.findings.iter().filter(|f| f.doubt == Doubt::Table).count();
    let rail = [([10.0, 10.0], [50.0, 10.0]), ([10.0, 10.0], [10.0, 40.0]), ([50.0, 10.0], [50.0, 40.0]), ([30.0, 10.0], [30.0, 40.0])];
    for times in [1, 2, 3] {
        let w = sheet(&rail, times);
        assert_eq!(tables(&w), 0, "{times}");
        assert!(w.wires.iter().any(|l| l.a[0] == 30.0 && l.b[0] == 30.0), "{times}");
    }
    // A strip divided into cells stays a table, drawn once or twice, and so does a ring drawn twice.
    let ring = [([10.0, 10.0], [50.0, 10.0]), ([10.0, 40.0], [50.0, 40.0]), ([10.0, 10.0], [10.0, 40.0]), ([50.0, 10.0], [50.0, 40.0])];
    let strip = [&ring[..], &[([30.0, 10.0], [30.0, 40.0])]].concat();
    assert_eq!([1, 2].map(|n| tables(&sheet(&strip, n))), [1, 1]);
    assert_eq!(tables(&sheet(&ring, 2)), 1);
}

#[test]
fn conductors_joined_by_dots_are_no_table() {
    // Two rails with four lines between them.
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let sheet = |dots: &[Point]| {
        let mut all: Vec<Path> = [10.0, 40.0].map(|y| line([10.0, y], [70.0, y])).into();
        all.extend([10.0, 30.0, 50.0, 70.0].map(|x| line([x, 10.0], [x, 40.0])));
        all.extend(dots.iter().map(|c| Path { segments: vec![Segment::Circle { c: *c, r: 0.5 }], fill: Some([0; 3]), ..Path::default() }));
        wiring(&all)
    };
    let table = |w: &Wiring| w.findings.iter().any(|f| f.doubt == Doubt::Table);
    let joints = [[30.0, 10.0], [50.0, 10.0], [30.0, 40.0], [50.0, 40.0]];
    let w = sheet(&joints);
    assert!(!table(&w) && w.nets.len() == 1);
    // Without a dot, with one alone, with one beside the lines.
    for dots in [&joints[..0], &joints[..1], &joints[..3], &[[40.0, 25.0]]] {
        let w = sheet(dots);
        assert!(table(&w) && w.wires.is_empty(), "{dots:?}");
    }
}

#[test]
fn the_sides_of_a_box_are_found_a_trace_apart() {
    let piece = |a: Point, b: Point, level: bool| Piece::new(a, b, level, &path(Vec::new(), [0; 3]), 0);
    // The lower side begins and ends up to 0.15 mm beside the upper one, wherever on the sheet that is.
    for k in 0..40 {
        let x = 10.0 + 0.017 * f64::from(k);
        for off in [-0.14, 0.0, 0.14] {
            let all = [piece([x, 10.0], [x + 5.0, 10.0], true), piece([x, 10.0], [x, 14.0], false), piece([x + 5.0, 10.0], [x + 5.0, 14.0], false), piece([x + off, 14.0], [x + 5.0 + off, 14.0], true)];
            assert_eq!(rings(&all), [[0, 3, 1, 2]], "{x} {off}");
        }
    }
    // Sides of different length, and two lines closer than any box is high.
    assert!(rings(&[piece([10.0, 10.0], [15.0, 10.0], true), piece([10.0, 14.0], [15.4, 14.0], true), piece([10.0, 10.0], [10.0, 14.0], false), piece([15.0, 10.0], [15.0, 14.0], false)]).is_empty());
}

#[test]
fn the_first_of_a_group_stands_for_it() {
    let n = 60;
    let mut union = Union::new(n);
    // The group of each thing, told by looking at all of them.
    let mut of: Vec<usize> = (0..n).collect();
    let mut k = 7;
    for _ in 0..45 {
        k = (k * 31 + 17) % 3600;
        let (a, b) = (k / 60, k % 60);
        union.join(a, b);
        let (x, y) = (of[a].min(of[b]), of[a].max(of[b]));
        of.iter_mut().filter(|o| **o == y).for_each(|o| *o = x);
        assert_eq!((0..n).map(|k| union.find(k)).collect::<Vec<_>>(), of);
    }
    assert!(of.iter().collect::<HashSet<_>>().len() < n / 2);
}

/// Sheets with rows of conductors from one box to the next; the boxes stand on crosses with free ends.
fn boxed(sheets: usize, conductor: f64, symbol: f64) -> Vec<Page> {
    let line = |width: f64, a: Point, b: Point| Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: [0; 3], width, dash: Vec::new() }), ..Path::default() };
    let sheet = |k: usize| {
        let mut paths = Vec::new();
        for (i, j) in (0..5).flat_map(|i| (0..5).map(move |j| (i, j))) {
            let (x, y) = (20.0 + 40.0 * i as f64 + k as f64, 30.0 + 30.0 * j as f64);
            let sides = [([x, y], [x + 10.0, y]), ([x + 10.0, y], [x + 10.0, y + 10.0]), ([x + 10.0, y + 10.0], [x, y + 10.0]), ([x, y + 10.0], [x, y])];
            paths.extend(sides.map(|(a, b)| line(symbol, a, b)));
            paths.extend([([x + 1.0, y + 5.0], [x + 9.0, y + 5.0]), ([x + 5.0, y + 1.0], [x + 5.0, y + 9.0])].map(|(a, b)| line(symbol, a, b)));
            // From the box to the right and with a corner down to the next one below.
            paths.extend([([x + 10.0, y + 5.0], [x + 25.0, y + 5.0]), ([x + 25.0, y + 5.0], [x + 25.0, y + 20.0]), ([x + 25.0, y + 20.0], [x + 40.0, y + 20.0])].map(|(a, b)| line(conductor, a, b)));
            paths.push(line(conductor, [x + 40.0, y + 20.0], [x + 40.0, y + 10.0]));
        }
        Page { width: 420.0, height: 297.0, paths, ..Page::default() }
    };
    (0..sheets).map(sheet).collect()
}

#[test]
fn symbols_thicker_than_the_conductors_are_no_conductors() {
    let found = |mut pages: Vec<Page>| {
        mark_symbol_widths(&mut pages);
        let paths: Vec<(usize, &Path)> = pages[0].paths.iter().enumerate().collect();
        widths(&paths, &pages[0].symbol_widths)
    };
    assert_eq!(found(boxed(3, 0.25, 0.5)), BTreeSet::from([250]));
    // Thinner symbols and those of one width need no telling apart.
    let mut same = boxed(3, 0.25, 0.25);
    mark_symbol_widths(&mut same);
    assert!(same[0].symbol_widths.is_empty());
    let mut thin = boxed(3, 0.5, 0.25);
    mark_symbol_widths(&mut thin);
    assert!(thin[0].symbol_widths.is_empty());
}

#[test]
fn symbols_thicker_than_the_conductors_are_told_on_sheets_drawn_alike() {
    for sheets in [5, 10, 40] {
        let mut pages = vec![boxed(1, 0.25, 0.5).remove(0); sheets];
        mark_symbol_widths(&mut pages);
        let paths: Vec<(usize, &Path)> = pages[0].paths.iter().enumerate().collect();
        assert_eq!(widths(&paths, &pages[0].symbol_widths), BTreeSet::from([250]), "{sheets}");
    }
}

#[test]
fn lines_that_lead_to_boxes_in_a_wider_pen_and_on_behind_them_are_conductors() {
    let found = |boxes: usize, behind: bool, aside: f64| {
        let line = |width: f64, a: Point, b: Point| Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: [0; 3], width, dash: Vec::new() }), ..Path::default() };
        let mut all = Vec::new();
        for x in (0..boxes).map(|k| 20.0 + 30.0 * k as f64) {
            let c = [[x, 50.0], [x + 10.0, 50.0], [x + 10.0, 55.0], [x, 55.0]];
            all.extend((0..4).map(|k| line(0.5, c[k], c[(k + 1) % 4])));
            all.push(line(0.25, [x + 5.0 + aside, 20.0], [x + 5.0 + aside, 50.0]));
            if behind {
                all.push(line(0.25, [x + 5.0 + aside, 55.0], [x + 5.0 + aside, 90.0]));
            }
        }
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let known = widths(&paths, &[]);
        assert_eq!(known, BTreeSet::from([500]));
        widths_in_line(&paths, &[], &known)
    };
    assert_eq!(found(IN_LINE, true, 0.0), BTreeSet::from([250]));
    // Too few boxes, lines to one side of them only or past them.
    assert!(found(IN_LINE - 1, true, 0.0).is_empty());
    assert!(found(IN_LINE, false, 0.0).is_empty());
    assert!(found(IN_LINE, true, 7.0).is_empty());
}

#[test]
fn conductors_on_top_of_each_other_from_one_end_on_have_one_end() {
    // Both begin at one place; one goes on, the other turns off.
    let line = |p: &[Point]| path(p.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let two = [line(&[[10.0, 10.0], [60.0, 10.0]]), line(&[[10.0, 10.0], [30.0, 10.0], [30.0, 40.0]])];
    let w = wiring(&two);
    assert_eq!(w.nets.len(), 1);
    let mut ends: Vec<[i64; 2]> = w.ends.iter().map(|e| e.at.map(|v| v as i64)).collect();
    ends.sort();
    assert_eq!(ends, [[10, 10], [30, 40], [60, 10]]);
}

#[test]
fn a_conductor_behind_a_crossing_ends_on_the_leg_of_its_symbol() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let all = [line([10.0, 20.0], [50.0, 20.0]), line([30.0, 5.0], [30.0, 20.0]), line([30.0, 20.0], [30.0, 22.0])];
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let widths = BTreeSet::from([250]);
    let of = |w: &Wiring, p: Point| w.wires.iter().position(|w| w.a == p || w.b == p).map(|k| w.net_of[k]).unwrap();
    let w = recognise(&paths, &[], &widths, &HashSet::from([2]));
    assert_eq!(of(&w, [10.0, 20.0]), of(&w, [50.0, 20.0]));
    assert_ne!(of(&w, [10.0, 20.0]), of(&w, [30.0, 5.0]));
    assert!(w.ends.iter().any(|e| e.at == [30.0, 20.8] && e.dir == Dir::Up), "{:?}", w.ends);
    // Also when two conductors lie on top of each other there.
    let twice = [all[0].clone(), all[1].clone(), all[2].clone(), line([30.0, 20.0], [30.0, 5.0])];
    let twice: Vec<(usize, &Path)> = twice.iter().enumerate().collect();
    let w = recognise(&twice, &[], &widths, &HashSet::from([2]));
    let upright: BTreeSet<usize> = w.wires.iter().enumerate().filter(|(_, w)| w.a[0] == w.b[0]).map(|(k, _)| w.net_of[k]).collect();
    assert!(!upright.contains(&of(&w, [10.0, 20.0])) && w.ends.iter().any(|e| e.at == [30.0, 20.8]), "{:?}", w.ends);
    // Without the symbol it is a branch, and a dot joins them in any case.
    let w = recognise(&paths[..2], &[], &widths, &HashSet::new());
    assert_eq!(of(&w, [10.0, 20.0]), of(&w, [30.0, 5.0]));
    let dot = Path { segments: vec![Segment::Circle { c: [30.0, 20.0], r: 0.4 }], fill: Some([0; 3]), ..Path::default() };
    let with: Vec<(usize, &Path)> = paths.iter().copied().chain([(3, &dot)]).collect();
    let w = recognise(&with, &[], &widths, &HashSet::from([2]));
    assert_eq!(of(&w, [10.0, 20.0]), of(&w, [30.0, 5.0]));
}

#[test]
fn a_conductor_that_goes_on_a_little_aslant_behind_a_crossing_is_not_joined_there() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let joined = |behind: &[Path], joints: &[Point]| {
        let all: Vec<Path> = [line([30.0, 5.0], [30.0, 40.0]), line([30.0, 20.0], [50.0, 20.0])].into_iter().chain(behind.iter().cloned()).collect();
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let w = with_joints(&paths, &[], &BTreeSet::from([250]), &HashSet::new(), joints);
        let of = |level: bool| w.wires.iter().position(|w| (w.a[1] == w.b[1]) == level).map(|k| w.net_of[k]).unwrap();
        of(true) == of(false)
    };
    // The pin of a motor.
    let pin = line([30.0, 20.0], [27.4, 20.4]);
    assert!(!joined(std::slice::from_ref(&pin), &[]));
    // Nothing behind it, the blade of a switch, the tip of an arrow, one on the side of the conductor, a dot and a joint on purpose.
    assert!(joined(&[], &[]));
    assert!(joined(&[line([30.0, 20.0], [26.0, 22.0])], &[]));
    assert!(joined(&[pin.clone(), line([30.0, 20.0], [27.4, 19.6])], &[]));
    assert!(joined(&[line([30.0, 20.0], [32.6, 20.4])], &[]));
    let dot = Path { segments: vec![Segment::Circle { c: [30.0, 20.0], r: 0.4 }], fill: Some([0; 3]), ..Path::default() };
    assert!(joined(&[pin.clone(), dot], &[]));
    assert!(joined(&[pin], &[[30.0, 20.0]]));
}

#[test]
fn a_dot_a_little_beside_a_joint_joins_what_it_covers() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let round = |c: Point| Path { segments: vec![Segment::Circle { c, r: 0.7 }], fill: Some([0; 3]), ..Path::default() };
    let joined = |upright: [f64; 2], more: &[Path]| {
        let w = wiring(&[&[line([10.0, 40.0], [70.0, 40.0]), line([30.0, upright[0]], [30.0, upright[1]])][..], more].concat());
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
        of(0) == of(1)
    };
    let (cross, short) = ([10.0, 70.0], [10.0, 39.7]);
    assert!(joined(cross, &[round([30.0, 40.3])]) && joined(cross, &[round([30.3, 40.0])]) && joined(short, &[round([30.0, 39.8])]));
    // Without a dot, with one that only touches the lines, and with one over two lines side by side.
    assert!(!joined(cross, &[]) && !joined(short, &[]) && !joined(cross, &[round([30.0, 40.6])]));
    assert!(!joined(cross, &[round([30.0, 40.2]), line([10.0, 40.3], [70.0, 40.3])]));
    // A dot of two curves, the points of which lie far beside it.
    let half = |way: f64| Segment::Bezier([[30.0 - 0.7 * way, 40.0], [30.0 - 0.7 * way, 40.0 - 0.93 * way], [30.0 + 0.7 * way, 40.0 - 0.93 * way], [30.0 + 0.7 * way, 40.0]]);
    assert!(joined(cross, &[Path { segments: vec![half(1.0), half(-1.0)], fill: Some([0; 3]), ..Path::default() }]));
}

#[test]
fn a_dot_drawn_in_pieces_is_no_crossing() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let lines = [line([10.0, 20.0], [50.0, 20.0]), line([30.0, 5.0], [30.0, 20.0]), line([30.0, 20.0], [30.0, 25.0])];
    let area = |c: [Point; 3]| Path { segments: (0..3).map(|k| Segment::Line(c[k], c[(k + 1) % 3])).collect(), fill: Some([0; 3]), ..Path::default() };
    let corners = [[29.5, 19.5], [30.5, 19.5], [30.5, 20.5], [29.5, 20.5]];
    let pieces: Vec<Path> = (0..4).map(|k| area([[30.0, 20.0], corners[k], corners[(k + 1) % 4]])).collect();
    let hatched = vec![path(vec![Segment::Circle { c: [30.05, 19.95], r: 0.8 }], [0; 3]), line([29.6, 20.4], [30.4, 19.6])];
    // An arrow that only points at the place is no dot.
    let arrow = vec![area([[30.0, 20.0], [29.5, 21.5], [30.5, 21.5]])];
    // Nor is the tick of a dimension.
    let tick = vec![area([[29.6, 19.7], [29.7, 19.6], [30.4, 20.3]]), area([[30.4, 20.3], [30.3, 20.4], [29.6, 19.7]])];
    for (dot, joined) in [(pieces, true), (hatched, true), (arrow, false), (tick, false)] {
        let all: Vec<Path> = lines.iter().cloned().chain(dot).collect();
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        // The dot is a part of the symbol the conductor goes on to.
        let w = recognise(&paths, &[], &BTreeSet::from([250]), &(2..all.len()).collect());
        let of = |p: Point| w.wires.iter().position(|w| w.a == p || w.b == p).map(|k| w.net_of[k]).unwrap();
        assert_eq!(of([10.0, 20.0]) == of([30.0, 5.0]), joined);
    }
}

#[test]
fn a_dashed_line_across_a_device_makes_no_table_of_it() {
    // Conductors that go round at the left of a box, which a line parts.
    let c = [[30.0, 10.0], [60.0, 10.0], [60.0, 40.0], [30.0, 40.0]];
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let found = |dash: Vec<f64>| {
        let mut divider = line([45.0, 10.0], [45.0, 40.0]);
        divider.stroke.as_mut().unwrap().dash = dash;
        let mut all = vec![path((0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), [0; 3]), divider];
        all.extend([15.0, 25.0, 35.0].map(|y| line([10.0, y], [30.0, y])));
        all.push(line([10.0, 15.0], [10.0, 35.0]));
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let w = recognise(&paths, &[], &BTreeSet::from([250]), &HashSet::from([0]));
        (w.findings.iter().filter(|f| f.doubt == Doubt::Table).count(), w.ends.iter().filter(|e| e.at[0] == 30.0).count(), w.wires.iter().any(|w| w.a[0] == 45.0))
    };
    assert_eq!(found(vec![2.0, 1.0]), (0, 3, false));
    assert_eq!(found(Vec::new()), (1, 0, false));
}

#[test]
fn thick_lines_from_terminal_to_terminal_are_conductors() {
    let line = |a: Point, b: Point, width: f64| {
        let mut p = path(vec![Segment::Line(a, b)], [0; 3]);
        p.stroke.as_mut().unwrap().width = width;
        p
    };
    // Three thick lines, each between two circles `beside` them, and thin conductors.
    let found = |beside: f64, filled: bool| {
        let mut all = row(&[(100.0, 160.0)]);
        for y in [50.0, 60.0, 70.0] {
            all.push(line([21.0, y], [59.0, y], 0.7));
            for x in [20.0, 60.0] {
                all.push(Path { fill: filled.then_some([0; 3]), ..path(vec![Segment::Circle { c: [x, y + beside], r: 1.0 }], [0; 3]) });
            }
        }
        widths(&all.iter().enumerate().collect::<Vec<_>>(), &[])
    };
    assert_eq!(found(0.0, false), BTreeSet::from([250, 700]));
    assert_eq!(found(0.5, false), BTreeSet::from([250]));
    assert_eq!(found(0.0, true), BTreeSet::from([250]));
}

/// Upright cores at x from y = 10 to 90, crossed by the lines of cables at these heights from the first to the last one,
/// with a stroke at each of the places.
fn cable(cores: &[f64], heights: &[f64], strokes: &[(f64, f64)]) -> Vec<Path> {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let mut all: Vec<Path> = cores.iter().map(|x| line([*x, 10.0], [*x, 90.0])).collect();
    all.extend(heights.iter().map(|y| line([cores[0], *y], [cores[cores.len() - 1], *y])));
    all.extend(strokes.iter().map(|(x, y)| line([x - 0.4, y - 0.4], [x + 0.4, y + 0.4])));
    all
}

/// The nets of the cores above and below the cables, and how many places are told of.
fn cores(all: &[Path], at: &[f64]) -> (Vec<[usize; 2]>, usize) {
    let w = wiring(all);
    let net = |x: f64, y: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x && l.a[1] <= y && y <= l.b[1]).map(|k| w.net_of[k]).unwrap();
    (at.iter().map(|x| [net(*x, 12.0), net(*x, 88.0)]).collect(), w.findings.iter().filter(|f| f.text == UNCLEAR).count())
}

#[test]
fn the_line_of_a_cable_does_not_join_its_cores() {
    let at = [20.0, 30.0, 40.0];
    let (nets, told) = cores(&cable(&at, &[50.0], &at.map(|x| (x, 50.0))), &at);
    assert!(nets.iter().all(|n| n[0] == n[1]), "{nets:?}");
    assert_eq!((nets.iter().collect::<HashSet<_>>().len(), told), (3, 1));
    // The cores go through two cables: they have as many strokes as these, but lead on.
    let at = [20.0, 30.0];
    let strokes: Vec<(f64, f64)> = at.iter().flat_map(|x| [(*x, 40.0), (*x, 60.0)]).collect();
    let (nets, told) = cores(&cable(&at, &[40.0, 60.0], &strokes), &at);
    assert!(nets[0][0] == nets[0][1] && nets[1][0] == nets[1][1] && nets[0] != nets[1], "{nets:?}");
    assert_eq!(told, 2);
}

#[test]
fn the_line_of_a_cable_goes_on_a_little_beyond_its_strokes() {
    // It ends at the last core and begins this far before the first one.
    let at = [20.0, 30.0, 40.0];
    let joined = |before: f64, strokes: &[(f64, f64)]| {
        let mut all = cable(&at, &[], strokes);
        all.push(path(vec![Segment::Line([20.0 - before, 50.0], [40.0, 50.0])], [0; 3]));
        let w = wiring(&all);
        let net = |p: Point| {
            let on = |l: &Wire| (0..2).all(|k| l.a[k].min(l.b[k]) <= p[k] && p[k] <= l.a[k].max(l.b[k]));
            w.net_of[w.wires.iter().position(on).unwrap()]
        };
        net([35.0, 50.0]) == net([40.0, 12.0])
    };
    let strokes = at.map(|x| (x, 50.0));
    assert!(!joined(4.0, &strokes) && !joined(5.66, &strokes));
    // A conductor that comes from farther away, and one without a stroke at each of the others.
    assert!(joined(7.0, &strokes));
    assert!(joined(5.66, &strokes[1..]) && joined(5.66, &[]));
}

/// Cores at 20, 30 and so on run into a line of this width at y = 40, which leads on at x = 25 to a second one at y = 60 where
/// as many begin. The names stand beside the upper cores.
fn bundle(names: &[&str], width: f64) -> (Vec<Path>, Vec<Text>) {
    let line = |a: Point, b: Point, width: f64| Path { stroke: Some(Stroke { color: [0; 3], width, dash: Vec::new() }), ..path(vec![Segment::Line(a, b)], [0; 3]) };
    let at: Vec<f64> = (0..names.len()).map(|k| 20.0 + 10.0 * k as f64).collect();
    let last = at[at.len() - 1];
    let mut all: Vec<Path> = at.iter().flat_map(|x| [line([*x, 10.0], [*x, 40.0], 0.25), line([*x, 60.0], [*x, 90.0], 0.25)]).collect();
    all.extend([line([20.0, 40.0], [last, 40.0], width), line([25.0, 40.0], [25.0, 60.0], width), line([20.0, 60.0], [last, 60.0], width)]);
    let texts = at.iter().zip(names).map(|(x, s)| Text { text: s.to_string(), at: [x + 0.7, 38.0], width: 2.0, size: 1.5, sure: true, ..Text::default() }).collect();
    (all, texts)
}

/// The line of a cable over what leads on from the upper line, with its tag.
fn tagged((mut all, mut texts): (Vec<Path>, Vec<Text>), tag: &str) -> (Vec<Path>, Vec<Text>) {
    all.push(path(vec![Segment::Line([23.0, 50.0], [27.0, 50.0])], [0; 3]));
    texts.push(Text { text: tag.into(), at: [27.5, 49.5], width: 3.0, size: 1.5, sure: true, ..Text::default() });
    (all, texts)
}

/// How many nets the cores are in, how many of them end at the lines, and how often a bundle is told of.
fn apart(drawn: &(Vec<Path>, Vec<Text>)) -> (usize, usize, usize) {
    apart_but(drawn, &[])
}

/// The same with joints drawn on purpose at these places.
fn apart_but((all, texts): &(Vec<Path>, Vec<Text>), joints: &[Point]) -> (usize, usize, usize) {
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let w = with_joints(&paths, texts, &BTreeSet::from([250, 350]), &HashSet::new(), joints);
    let nets: HashSet<usize> = (0..w.wires.len()).filter(|k| (w.wires[*k].b[1] - w.wires[*k].a[1]).abs() == 30.0).map(|k| w.net_of[k]).collect();
    (nets.len(), w.ends.iter().filter(|e| e.at[1] == 40.0 || e.at[1] == 60.0).count(), w.findings.iter().filter(|f| f.doubt == Doubt::Bundle).count())
}

#[test]
fn a_line_that_stands_for_a_cable_does_not_join_its_cores() {
    let names = ["BN", "BU", "GNYE"];
    assert_eq!(apart(&tagged(bundle(&names, 0.25), "-W1")), (6, 6, 1));
    assert_eq!(apart(&bundle(&["3pk", "3gy", "1wh"], 0.35)), (6, 6, 1));
    assert_eq!(apart(&tagged(bundle(&["BN", "WHOG", "OG"], 0.25), "-W-U1-X6")), (6, 6, 1));
    // As many colours as no potential has, without the tag of a cable: what leads on is not known to be one of its lines.
    assert_eq!(apart(&bundle(&["BN", "BK", "GY", "BU"], 0.25)).2, 1);
    // A core whose name is not written is one as well.
    assert_eq!(apart(&tagged(bundle(&["BN", "BU", ""], 0.25), "-W1")), (6, 6, 1));
}

#[test]
fn cores_on_one_potential_are_joined() {
    let names = ["BN", "BU", "GNYE"];
    // Nothing shows a cable: as wide as the cores and without a tag, or with that of a device.
    assert_eq!(apart(&bundle(&names, 0.25)), (1, 0, 0));
    assert_eq!(apart(&tagged(bundle(&names, 0.25), "-X1")), (1, 0, 0));
    // One colour from several cables, and names that are none of cores.
    assert_eq!(apart(&tagged(bundle(&["BN", "BN", "BU"], 0.25), "-W1")), (1, 0, 0));
    assert_eq!(apart(&bundle(&["L1", "L2", "L3"], 0.35)), (1, 0, 0));
    // Lamps on one potential.
    assert_eq!(apart(&bundle(&["RD", "YE", "GN", "BU", "WH"], 0.25)), (1, 0, 0));
    // A dot joins.
    let mut dotted = tagged(bundle(&names, 0.25), "-W1");
    dotted.0.push(Path { segments: vec![Segment::Circle { c: [30.0, 40.0], r: 0.5 }], fill: Some([0; 3]), ..Path::default() });
    assert_eq!(apart(&dotted), (1, 0, 0));
    // So does a joint drawn with a slant, at either line and whatever else speaks for a cable.
    for at in [[30.0, 40.0], [30.0, 60.0]] {
        assert_eq!(apart_but(&tagged(bundle(&names, 0.25), "-W1"), &[at]), (1, 0, 0));
        assert_eq!(apart_but(&bundle(&names, 0.35), &[at]), (1, 0, 0));
    }
}

#[test]
fn a_line_without_a_stroke_or_with_a_dot_at_a_conductor_stays_one() {
    let at = [20.0, 30.0, 40.0];
    let joined = |all: &[Path]| {
        let (nets, told) = cores(all, &at);
        nets[0] == nets[2] && told == 0
    };
    assert!(joined(&cable(&at, &[50.0], &[])));
    assert!(joined(&cable(&at, &[50.0], &[(20.0, 50.0), (40.0, 50.0)])));
    let mut dotted = cable(&at, &[50.0], &at.map(|x| (x, 50.0)));
    dotted.push(Path { segments: vec![Segment::Circle { c: [30.0, 50.0], r: 0.5 }], fill: Some([0; 3]), ..Path::default() });
    assert!(joined(&dotted));
    // The strokes belong to terminals.
    let mut terminals = cable(&at, &[50.0], &at.map(|x| (x, 50.0)));
    terminals.extend(at.map(|x| path(vec![Segment::Circle { c: [x, 50.0], r: 0.8 }], [0; 3])));
    assert!(joined(&terminals));
}

#[test]
fn two_conductors_that_turn_at_one_place_do_not_cross() {
    // One from above to the right and one from the left down, both with their corner at (30, 30).
    let line = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let nets = |all: &[Path]| {
        let w = wiring(all);
        let at = |p: Point| w.wires.iter().position(|l| dist(l.a, p) <= 0.01 || dist(l.b, p) <= 0.01).map(|k| w.net_of[k]).unwrap();
        ([[30.0, 10.0], [50.0, 30.0], [10.0, 30.0], [30.0, 50.0]].map(at), w)
    };
    let turned = [line(&[[30.0, 10.0], [30.0, 30.0], [50.0, 30.0]]), line(&[[10.0, 30.0], [30.0, 30.0], [30.0, 50.0]])];
    let ([up, right, left, down], w) = nets(&turned);
    assert!(up == right && left == down && up != left);
    // Their wires do not touch in the project, where that would join them.
    for (k, l) in w.wires.iter().enumerate() {
        for (j, o) in w.wires.iter().enumerate().filter(|o| w.net_of[o.0] != w.net_of[k]) {
            assert!([l.a, l.b].iter().all(|p| crate::labels::from_line(*p, o.a, o.b) > 0.5), "{k} {j}");
        }
    }
    // Each line for itself: a crossing.
    let single = [line(&[[30.0, 10.0], [30.0, 30.0]]), line(&[[30.0, 30.0], [50.0, 30.0]]), line(&[[10.0, 30.0], [30.0, 30.0]]), line(&[[30.0, 30.0], [30.0, 50.0]])];
    let ([up, right, left, down], _) = nets(&single);
    assert!(up == down && left == right && up != left);
    // One that turns and two single lines: not told, a crossing as well.
    let ([up, right, left, down], _) = nets(&[turned[0].clone(), single[2].clone(), single[3].clone()]);
    assert!(up == down && left == right && up != left);
    // A dot joins all.
    let mut dotted = turned.to_vec();
    dotted.push(Path { segments: vec![Segment::Circle { c: [30.0, 30.0], r: 0.5 }], fill: Some([0; 3]), ..Path::default() });
    assert_eq!(nets(&dotted).0.iter().collect::<HashSet<_>>().len(), 1);
}

#[test]
fn a_conductor_that_turns_onto_another_one_is_joined_with_it_at_its_end_only() {
    // One from the left turns down at (30, 30) and lies on two others with a gap between them, up to the end at (30, 70).
    let line = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let all = [line(&[[10.0, 30.0], [30.0, 30.0], [30.0, 70.0]]), line(&[[30.0, 30.0], [30.0, 40.0]]), line(&[[30.0, 50.0], [30.0, 70.0]])];
    let w = wiring(&all);
    let net = |path: usize| {
        let nets: BTreeSet<usize> = (0..w.wires.len()).filter(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).collect();
        assert_eq!(nets.len(), 1);
        nets.into_iter().next()
    };
    assert!(net(0) == net(2) && net(0) != net(1));
    assert!(w.findings.iter().any(|f| f.doubt == Doubt::Connection));
    // The bar at which a contact rests begins where the upper one ends: it does not join it with the long one.
    let with_bar = [all.to_vec(), vec![line(&[[30.0, 40.0], [28.0, 40.0]])]].concat();
    let w = wiring(&with_bar);
    let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
    assert!(of(0) == of(2) && of(0) != of(1) && of(3) == of(1));
    // A mark on a straight line, at whose middle that ends together with another one.
    let w = wiring(&[line(&[[30.0, 10.0], [30.0, 40.0]]), line(&[[30.0, 38.0], [30.0, 42.0]]), line(&[[30.0, 40.0], [60.0, 40.0]])]);
    assert!(w.net_of.iter().all(|n| *n == w.net_of[0]));
}

#[test]
fn lines_side_by_side_as_one_thick_line_join_nothing() {
    // Two cores, at 20 and at 40, end on lines from one to the other; a cable goes up from their middle.
    let joined = |lines: &[f64]| {
        let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
        let mut all: Vec<Path> = [20.0, 40.0].map(|x| line([x, 30.0], [x, 60.0])).to_vec();
        all.extend(lines.iter().map(|y| line([20.0, *y], [40.0, *y])));
        let w = wiring(&all);
        let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]).unwrap();
        net(20.0) == net(40.0)
    };
    assert!(!joined(&[29.8, 30.0, 30.2]));
    // One line is a conductor, also when it is drawn twice, and so are lines with room between them.
    assert!(joined(&[30.0]));
    assert!(joined(&[30.0, 30.0, 30.0]));
    assert!(joined(&[28.0, 30.0, 32.0]));
}

#[test]
fn two_lines_that_overlap_at_their_ends_are_one_conductor() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let nets = |more: &[Path]| {
        let w = wiring(&[&[line([30.0, 10.0], [30.0, 40.0]), line([30.0, 38.0], [30.0, 70.0])], more].concat());
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
        (of(0) == of(1), w.findings.len())
    };
    assert_eq!(nets(&[]), (true, 0));
    // A third one ends where they lie on each other: in print a branch, but which of them it belongs to is a question.
    let (joined, findings) = nets(&[line([30.0, 39.0], [60.0, 39.0])]);
    assert!(joined && findings > 0);
    // One that lies wholly on the other, a long way together, and another width.
    let two = |a: [f64; 2], b: [f64; 2], width: f64| {
        let mut all = [line([30.0, a[0]], [30.0, a[1]]), line([30.0, b[0]], [30.0, b[1]])];
        all[1].stroke.as_mut().unwrap().width = width;
        let pieces = candidates(&all.iter().enumerate().collect::<Vec<_>>()).0;
        let by_id = all.iter().enumerate().collect();
        overlaid(&pieces, &by_id, &[]).is_empty()
    };
    assert!(two([10.0, 40.0], [38.0, 70.0], 0.25));
    assert!(!two([10.0, 40.0], [20.0, 23.0], 0.25) && !two([10.0, 40.0], [30.0, 70.0], 0.25) && !two([10.0, 40.0], [38.0, 70.0], 0.5));
}

#[test]
fn a_core_marked_at_the_line_of_its_cable_goes_on_in_a_line_far_over_it() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    // One ends at y = 40, where the line of the cable crosses, the other begins at `from`.
    let joined = |from: f64, more: &[Path]| {
        let w = wiring(&[&[line([30.0, 10.0], [30.0, 40.0]), line([30.0, from], [30.0, 70.0])][..], more].concat());
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
        of(0) == of(1)
    };
    let mark = |y: f64| line([29.0, y - 1.0], [31.0, y + 1.0]);
    let cable = || line([25.0, 40.0], [35.0, 40.0]);
    assert!(joined(31.6, &[cable(), mark(40.0)]));
    // Without the mark, with one somewhere else, and too far over each other.
    assert!(!joined(31.6, &[cable()]) && !joined(31.6, &[cable(), mark(36.0)]) && !joined(20.0, &[cable(), mark(40.0)]));
}

#[test]
fn two_lines_of_different_colors_that_overlap_stay_apart() {
    let nets = |other: Rgb| {
        let w = wiring(&[path(vec![Segment::Line([30.0, 10.0], [30.0, 40.0])], [0; 3]), path(vec![Segment::Line([30.0, 38.0], [30.0, 70.0])], other)]);
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
        (of(0) == of(1), w.findings.len())
    };
    assert_eq!(nets([0; 3]), (true, 0));
    let (joined, findings) = nets([255, 0, 0]);
    assert!(!joined && findings > 0);
}

#[test]
fn a_printed_dot_a_trace_over_two_millimetres_joins() {
    let nets = |r: f64| {
        let dot = Path { segments: vec![Segment::Circle { c: [30.0, 20.0], r }], stroke: None, fill: Some([0; 3]), ..Path::default() };
        wiring(&[path(vec![Segment::Line([10.0, 20.0], [50.0, 20.0])], [0; 3]), path(vec![Segment::Line([30.0, 5.0], [30.0, 40.0])], [0; 3]), dot]).nets.len()
    };
    assert_eq!(nets(1.004), 1);
    // A filled terminal that two lines cross.
    assert_eq!(nets(1.12), 2);
}

/// Upright cores from y = 10 down to a line at y = 40 with a dot at each but the last one, and one line on from there at
/// `on`, with a text along it.
fn fan(at: &[f64], on: &[f64], text: &str) -> (Vec<Path>, Vec<Text>) {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let mut all: Vec<Path> = at.iter().map(|x| line([*x, 10.0], [*x, 40.0])).collect();
    all.push(line([at[0], 40.0], [at[at.len() - 1], 40.0]));
    all.extend(on.iter().map(|x| line([*x, 40.0], [*x, 75.0])));
    all.extend(at[..at.len() - 1].iter().map(|x| Path { segments: vec![Segment::Circle { c: [*x, 40.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() }));
    (all, vec![Text { text: text.into(), at: [on[0] + 2.0, 70.0], width: 8.0, size: 2.0, angle: -90.0, sure: true, ..Text::default() }])
}

#[test]
fn cores_that_run_into_a_line_with_the_type_of_a_cable_stay_apart() {
    let four = [20.0, 25.0, 30.0, 35.0];
    for text in ["4G1.5", "7x0,75mm²", "Cable 4G25 mm2", "Cable type", "4 G1.5", "Cable 12 G1", "4G 1.5"] {
        assert_eq!(apart(&fan(&four, &[25.0], text)), (4, 4, 1), "{text}");
    }
    // The cable leads on below the first core.
    assert_eq!(apart(&fan(&four, &[20.0], "4G1.5")).0, 4);
    // A joint on purpose.
    assert_eq!(apart_but(&fan(&four, &[25.0], "4G1.5"), &[[30.0, 40.0]]), (1, 0, 0));
}

#[test]
fn conductors_on_one_potential_beside_the_type_of_a_cable_are_joined() {
    let four = [20.0, 25.0, 30.0, 35.0];
    // More of them than the cable has cores, a text that is no type of a cable, and none at all.
    for text in ["3G1.5", "3 G1.5", "3G 1.5", "4G", "4 G", "24V", "24 V", "120x40", "120 G40", "Cabled", ""] {
        assert_eq!(apart(&fan(&four, &[25.0], text)), (1, 0, 0), "{text}");
    }
    // Two cores of it lead on, and the type is written across.
    assert_eq!(apart(&fan(&four, &[25.0, 29.0], "4G1.5")), (1, 0, 0));
    let mut level = fan(&four, &[25.0], "4G1.5");
    level.1[0].angle = 0.0;
    assert_eq!(apart(&level), (1, 0, 0));
}

/// Upright conductors down from a line at y = 20 with these numbers beside them and a dot at each, and a line that turns
/// down at its left end with this text along it. How many nets the conductors are, and how often a cable is told of.
fn numbered(numbers: &[&str], text: &str, more: &[Path], joints: &[Point]) -> (usize, usize) {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let at: Vec<f64> = (0..numbers.len()).map(|k| 40.0 + 12.0 * k as f64).collect();
    let mut all: Vec<Path> = at.iter().map(|x| line([*x, 20.0], [*x, 60.0])).collect();
    all.extend([line([15.0, 20.0], [at[at.len() - 1], 20.0]), line([15.0, 20.0], [15.0, 150.0])]);
    all.extend(at.iter().map(|x| Path { segments: vec![Segment::Circle { c: [*x, 20.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() }));
    all.extend(more.iter().cloned());
    let mut texts: Vec<Text> = at.iter().zip(numbers).filter(|n| !n.1.is_empty()).map(|(x, n)| Text { text: n.to_string(), at: [x - 2.5, 28.0], width: 1.2, size: 1.9, sure: true, ..Text::default() }).collect();
    texts.push(Text { text: text.into(), at: [20.0, 140.0], width: 8.0, size: 2.0, angle: -90.0, sure: true, ..Text::default() });
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let w = with_joints(&paths, &texts, &BTreeSet::from([250, 350]), &HashSet::new(), joints);
    let nets: HashSet<usize> = (0..w.wires.len()).filter(|k| w.wires[*k].b[1] == 60.0 || w.wires[*k].a[1] == 60.0).map(|k| w.net_of[k]).collect();
    (nets.len(), w.findings.iter().filter(|f| f.doubt == Doubt::Bundle).count())
}

#[test]
fn numbered_cores_that_run_into_a_cable_that_turns_stay_apart() {
    assert_eq!(numbered(&["1", "2", "3", "4", "5"], "7G 1.5", &[], &[]), (5, 1));
    assert_eq!(numbered(&["1", "2", "3", "4"], "4G1.5", &[], &[]), (4, 1));
    assert_eq!(numbered(&["5", "4", "3", "2", "1"], "7x0,75", &[], &[]), (5, 1));
    // The protective conductor has no number.
    assert_eq!(numbered(&["1", "2", "3", "4", ""], "5G1.5", &[], &[]), (5, 1));
}

#[test]
fn a_rail_beside_the_type_of_a_cable_stays_one_net() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    // Without numbers, with one of them twice, one left out, all the same, too few, and with more than the cable has.
    for numbers in [&["", "", "", "", ""][..], &["1", "2", "3", "3", "4"], &["1", "2", "4", "5", "6"], &["5", "5", "5", "5", "5"], &["1", "2", "3"], &["101", "102", "103", "104"], &["1", "2", "3", "4", "5", "6", "7", "8"], &["1", "2", "3", "4", "", ""]] {
        assert_eq!(numbered(numbers, "7G 1.5", &[], &[]), (1, 0), "{numbers:?}");
    }
    let five = ["1", "2", "3", "4", "5"];
    for text in ["0V", "230 V", "Cable", "3G1.5", ""] {
        assert_eq!(numbered(&five, text, &[], &[]), (1, 0), "{text}");
    }
    // A joint drawn on purpose, and a conductor that goes through the line.
    assert_eq!(numbered(&five, "7G 1.5", &[], &[[52.0, 20.0]]), (1, 0));
    assert_eq!(numbered(&five, "7G 1.5", &[line([40.0, 5.0], [40.0, 20.0])], &[]), (1, 0));
}

/// Cores down from a line at y = 40 with these letters beside them, and one line up from it at `on`, with a dot there or not.
fn lettered_cores(letters: &[&str], on: &[f64], below: f64, dot: bool) -> (Vec<Path>, Vec<Text>) {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let at: Vec<f64> = (0..letters.len()).map(|k| 20.0 + 6.0 * k as f64).collect();
    let mut all: Vec<Path> = at.iter().map(|x| line([*x, 40.0], [*x, 70.0])).collect();
    all.push(line([at[0], 40.0], [at[at.len() - 1], 40.0]));
    all.extend(on.iter().map(|x| line([*x, 15.0], [*x, 40.0])));
    if dot {
        all.push(Path { segments: vec![Segment::Circle { c: [on[0], 40.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() });
    }
    let texts = at.iter().zip(letters).map(|(x, s)| Text { text: s.to_string(), at: [x - 0.6, 40.0 + below], width: 2.0, size: 2.4, angle: -90.0, sure: true, ..Text::default() }).collect();
    (all, texts)
}

#[test]
fn cores_with_the_letters_of_their_colours_that_run_into_one_line_stay_apart() {
    assert_eq!(apart(&lettered_cores(&["M", "B"], &[23.0], 6.0, false)), (2, 2, 1));
    assert_eq!(apart(&lettered_cores(&["M", "B", "J", "V"], &[29.0], 6.0, false)), (4, 4, 1));
}

#[test]
fn conductors_without_the_letters_of_a_cable_are_joined() {
    // A dot, two lines that lead on, letters far below, one letter twice, one missing, and those of potentials and lamps.
    assert_eq!(apart(&lettered_cores(&["M", "B"], &[23.0], 6.0, true)), (1, 0, 0));
    assert_eq!(apart(&lettered_cores(&["M", "B"], &[22.0, 24.0], 6.0, false)), (1, 0, 0));
    assert_eq!(apart(&lettered_cores(&["M", "B"], &[23.0], 20.0, false)), (1, 0, 0));
    for letters in [&["M", "B", "B"][..], &["M", "B", ""], &["L", "N"], &["M", "N"], &["R", "V", "B"]] {
        assert_eq!(apart(&lettered_cores(letters, &[23.0], 6.0, false)), (1, 0, 0), "{letters:?}");
    }
}

/// Whether the conductors above and below lines from (30, 30) to (30, `end`) are on one net, and how much is told of.
fn through(way: &[Point], more: Vec<Path>) -> (bool, usize) {
    let line = |a: Point, b: Point| Path { cap: 0.125, ..path(vec![Segment::Line(a, b)], [0; 3]) };
    let last = way[way.len() - 1];
    let mut all = vec![line([30.0, 5.0], [30.0, 30.0]), line(last, [30.0, 70.0])];
    all.extend(way.windows(2).map(|w| line(w[0], w[1])));
    all.extend(more);
    let w = wiring(&all);
    let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
    (of(0) == of(1), w.findings.iter().filter(|f| f.text.starts_with("A small detour")).count())
}

#[test]
fn the_heater_of_a_relay_is_no_conductor() {
    assert_eq!(through(&[[30.0, 30.0], [31.5, 30.0], [31.5, 33.0], [30.0, 33.0]], Vec::new()), (false, 1));
    // The heating resistor of an oven, to both sides of its row.
    assert_eq!(through(&[[30.0, 30.0], [27.0, 30.0], [27.0, 32.0], [33.0, 32.0], [33.0, 34.0], [27.0, 34.0], [27.0, 36.0], [30.0, 36.0]], Vec::new()), (false, 1));
}

#[test]
fn a_box_with_sides_in_pieces_does_not_join_the_conductors_at_it() {
    // Conductors from above and below end in the middle of its sides, where these are drawn in two pieces. The upper one
    // is drawn in one stroke with half a side.
    let line = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let body = |right: f64| vec![
        line(&[[right, 50.0], [30.0, 50.0], [30.0, 5.0]]),
        line(&[[30.0, 64.0], [30.0, 90.0]]),
        line(&[[30.0, 50.0], [24.0, 50.0], [24.0, 64.0], [30.0, 64.0]]),
        line(&[[30.0, 64.0], [right, 64.0]]),
        line(&[[right, 64.0], [right, 50.0]]),
    ];
    let joined = |all: &[Path]| {
        let w = wiring(all);
        let net = |a: Point, b: Point| w.wires.iter().position(|l| l.a == a && l.b == b).map(|k| w.net_of[k]);
        let (upper, lower) = (net([30.0, 5.0], [30.0, 50.0]), net([30.0, 64.0], [30.0, 90.0]));
        assert!(upper.is_some() && lower.is_some());
        upper == lower
    };
    assert!(!joined(&body(36.0)));
    // With a dot on it, or as large as no device is, they are conductors.
    let dot = Path { segments: vec![Segment::Circle { c: [30.0, 50.0], r: 0.5 }], fill: Some([0; 3]), ..Path::default() };
    assert!(joined(&[body(36.0), vec![dot]].concat()));
    assert!(joined(&body(80.0)));
}

#[test]
fn a_conductor_that_goes_round_something_stays_one() {
    let way = [[30.0, 30.0], [31.5, 30.0], [31.5, 33.0], [30.0, 33.0]];
    // Another one that it goes round, a branch and a dot at a corner of it.
    let round = path(vec![Segment::Line([10.0, 31.5], [30.8, 31.5])], [0; 3]);
    assert_eq!(through(&way, vec![round]), (true, 0));
    assert_eq!(through(&way, vec![path(vec![Segment::Line([31.5, 31.5], [60.0, 31.5])], [0; 3])]), (true, 0));
    let dot = Path { segments: vec![Segment::Circle { c: [30.0, 30.0], r: 0.5 }], fill: Some([0; 3]), ..Path::default() };
    assert_eq!(through(&way, vec![dot]), (true, 0));
    // As large as the way round a device.
    assert_eq!(through(&[[30.0, 30.0], [35.0, 30.0], [35.0, 50.0], [30.0, 50.0]], Vec::new()), (true, 0));
}

#[test]
fn the_dots_of_a_protective_conductor_may_be_shorter_than_any_conductor() {
    // Dashes of 8.25 mm, dots of 0.37 mm between them, gaps of 1.5 mm.
    let pieces = |n: usize| -> Vec<(f64, f64)> { (0..n).flat_map(|k| [10.0 + 11.62 * k as f64, 19.75 + 11.62 * k as f64]).enumerate().map(|(k, x)| if k % 2 == 0 { (x, x + 8.25) } else { (x, x + 0.37) }).take(2 * n - 1).collect() };
    let nets = |pieces: &[(f64, f64)], text: &str| {
        let all = row(pieces);
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let name = Text { text: text.into(), at: [20.0, 9.0], size: 2.5, width: 4.0, sure: true, ..Text::default() };
        let w = recognise(&paths, &[name], &BTreeSet::from([250]), &HashSet::new());
        (w.wires.iter().filter(|w| w.a[1] == w.b[1]).count(), w.nets.len())
    };
    for n in [2, 3, 5] {
        assert_eq!(nets(&pieces(n), "PE"), (1, 1), "{n}");
        // An axis or an outline has no such name.
        assert!(nets(&pieces(n), "M1").1 > 1, "{n}");
    }
    // Two conductors with something short between them that is not in the middle, and two of different lengths.
    assert!(nets(&[(10.0, 18.25), (19.75, 20.12), (20.6, 28.85)], "PE").1 > 1);
    assert!(nets(&[(10.0, 18.25), (19.75, 20.12), (21.62, 50.0)], "PE").1 > 1);
}

#[test]
fn a_protective_conductor_goes_on_round_a_corner_without_its_name() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let dashes = [(0.0, 8.25), (9.75, 10.12), (11.62, 19.87), (21.37, 21.74), (23.24, 31.49)];
    // From (10, 60) to a corner and up from there to `top`, past a conductor on which its last dash seems to end.
    let nets = |text: &str, aside: f64| {
        let mut all: Vec<Path> = dashes.iter().map(|d| line([10.0 + d.0, 60.0], [10.0 + d.1, 60.0])).collect();
        all.extend(dashes.iter().map(|d| line([41.49 + aside, 60.0 - d.0], [41.49 + aside, 60.0 - d.1])));
        all.push(line([20.0, 36.7], [60.0, 36.7]));
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let name = Text { text: text.into(), at: [20.0, 59.0], size: 2.5, width: 4.0, sure: true, ..Text::default() };
        let w = recognise(&paths, &[name], &BTreeSet::from([250]), &HashSet::new());
        let of = |p: Point| w.wires.iter().position(|w| dist(w.a, p) <= TOUCH || dist(w.b, p) <= TOUCH).map(|k| w.net_of[k]);
        (of([10.0, 60.0]) == of([41.49 + aside, 28.51]), of([20.0, 36.7]) == of([41.49 + aside, 28.51]))
    };
    assert_eq!(nets("PE", 0.0), (true, false));
    // Without the name, and beside the corner, nothing tells that it is one.
    assert!(!nets("M1", 0.0).0);
    assert!(!nets("PE", 1.0).0);
}

/// The body of a module 40 mm wide with a wavy edge at its top right and its bottom left, each side a path of its own,
/// and two conductors that end at its left side.
fn wavy_body() -> Vec<Path> {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let curve = |p: [Point; 4]| path(vec![Segment::Bezier(p)], [0; 3]);
    vec![
        curve([[80.0, 20.0], [71.0, 20.0], [64.0, 21.0], [64.0, 22.3]]),
        curve([[40.0, 80.0], [50.0, 80.0], [58.4, 78.0], [58.4, 75.4]]),
        line([40.0, 22.3], [40.0, 80.0]),
        line([80.0, 20.0], [80.0, 75.4]),
        line([40.0, 22.3], [64.0, 22.3]),
        line([58.4, 75.4], [80.0, 75.4]),
        line([20.0, 40.0], [40.0, 40.0]),
        line([20.0, 50.0], [40.0, 50.0]),
    ]
}

#[test]
fn conductors_at_a_body_with_wavy_edges_are_not_joined_by_it() {
    let nets = |all: &[Path]| {
        let w = wiring(all);
        let net = |y: f64| w.wires.iter().position(|l| l.a == [20.0, y] && l.b == [40.0, y]).map(|k| w.net_of[k]);
        (net(40.0), net(50.0), w.wires.len())
    };
    let (one, other, wires) = nets(&wavy_body());
    assert!(one.is_some() && other.is_some() && one != other && wires == 2);
    // A dot on the side, a conductor that ends in a corner, and an outline that does not close: conductors as before.
    let dot = Path { fill: Some([0; 3]), stroke: None, ..path(vec![Segment::Circle { c: [40.0, 40.0], r: 0.5 }], [0; 3]) };
    let corner = path(vec![Segment::Line([80.0, 75.4], [110.0, 75.4])], [0; 3]);
    for more in [dot, corner] {
        let (_, _, wires) = nets(&[wavy_body(), vec![more]].concat());
        assert!(wires > 3);
    }
    let mut open = wavy_body();
    open.remove(5);
    assert!(nets(&open).2 > 2);
}

#[test]
fn a_rounded_corner_may_begin_a_trace_beyond_the_side() {
    // The bottom of a panel with round corners, and two conductors that end at it.
    let wires = |gap: f64| {
        let corner = |x: f64, to: f64| path(vec![Segment::Bezier([[x, 50.0], [x + to * 0.55, 50.0], [x + to, 49.0], [x + to, 47.5]])], [0; 3]);
        let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
        let w = wiring(&[corner(20.0 - gap, -2.5), corner(60.0 + gap, 2.5), line([20.0, 50.0], [60.0, 50.0]), line([30.0, 50.0], [30.0, 70.0]), line([40.0, 50.0], [40.0, 70.0])]);
        (w.wires.len(), w.nets.len())
    };
    assert_eq!([wires(0.0), wires(0.09), wires(0.24)], [(2, 2); 3]);
    // Too far away: it may be a conductor.
    assert_eq!(wires(0.6), (5, 1));
}

#[test]
fn a_stroke_with_a_point_just_before_a_crossing_goes_on_over_it() {
    // An upright conductor in one stroke, taken apart at its points: one of them lies on the level conductor.
    let nets = |points: &[f64], order: [usize; 3]| {
        let mut all: Vec<Path> = points.windows(2).zip(order).map(|(y, z)| Path { z, ..path(vec![Segment::Line([50.0, y[0]], [50.0, y[1]])], [0; 3]) }).collect();
        all.push(Path { z: 9, ..path(vec![Segment::Line([30.0, 40.0], [70.0, 40.0])], [0; 3]) });
        wiring(&all).nets.len()
    };
    assert_eq!(nets(&[20.0, 39.0, 40.0, 60.0], [1; 3]), 2);
    assert_eq!(nets(&[20.0, 39.72, 40.0, 60.0], [1; 3]), 2);
    // Strokes of their own with a short mark between them: the lower one ends on the level conductor.
    assert_eq!(nets(&[20.0, 39.72, 40.0, 60.0], [1, 2, 3]), 2);
    // With a dot on the crossing all are one.
    let dot = Path { fill: Some([0; 3]), stroke: None, ..path(vec![Segment::Circle { c: [50.0, 40.0], r: 0.5 }], [0; 3]) };
    let lines = [[20.0, 39.72], [39.72, 40.0], [40.0, 60.0]].map(|y| Path { z: 1, ..path(vec![Segment::Line([50.0, y[0]], [50.0, y[1]])], [0; 3]) });
    assert_eq!(wiring(&[&lines[..], &[dot, path(vec![Segment::Line([30.0, 40.0], [70.0, 40.0])], [0; 3])]].concat()).nets.len(), 1);
}

#[test]
fn a_dash_drawn_in_many_short_pieces_is_no_conductor() {
    // One stroke along x = 50, taken apart at its points.
    let found = |points: &[f64]| {
        let all: Vec<Path> = points.windows(2).map(|y| Path { z: 1, ..path(vec![Segment::Line([50.0, y[0]], [50.0, y[1]])], [0; 3]) }).collect();
        candidates(&all.iter().enumerate().collect::<Vec<_>>()).0.len()
    };
    let dash: Vec<f64> = (0..10).map(|k| 20.0 + 0.25 * f64::from(k)).collect();
    assert_eq!(found(&dash), 0);
    // The same with one longer piece at its end, and a short piece between two long ones.
    assert_eq!(found(&[&dash[..], &[30.0]].concat()), 1);
    assert_eq!(found(&[20.0, 39.72, 40.0, 60.0]), 3);
    // Two of them, and more than a few.
    assert_eq!(found(&[20.0, 39.76, 40.0, 40.24, 60.0]), 4);
    assert_eq!(found(&[20.0, 39.5, 39.75, 40.0, 40.25, 40.5, 60.0]), 2);
}

#[test]
fn a_heater_with_a_conductor_on_both_sides_is_a_device() {
    let heaters = |first: f64, last: f64, dash: &[f64]| {
        let way = [[30.0, first], [30.0, 30.0], [31.5, 30.0], [31.5, 33.0], [30.0, 33.0], [30.0, last]];
        let mut all: Vec<Path> = way.windows(2).map(|w| path(vec![Segment::Line(w[0], w[1])], [0; 3])).collect();
        all.iter_mut().filter_map(|p| p.stroke.as_mut()).for_each(|s| s.dash = dash.to_vec());
        wiring(&all).heaters
    };
    assert_eq!(heaters(5.0, 70.0, &[]), [vec![1, 2, 3]]);
    // The lever of a contact, and a linkage that goes round something.
    assert!(heaters(28.8, 34.2, &[]).is_empty());
    assert!(heaters(5.0, 70.0, &[2.0, 1.0]).is_empty());
}

#[test]
fn a_dot_belongs_to_the_conductor_that_turns_there_and_not_to_one_on_top_of_it() {
    let way = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let dot = |c: Point| Path { segments: vec![Segment::Circle { c, r: 0.4 }], fill: Some([0; 3]), ..Path::default() };
    // From one device to the dot and down to a terminal, and one more from the terminal on to the right.
    let turns = [way(&[[10.0, 25.0], [20.0, 25.0], [20.0, 20.0], [40.0, 20.0], [40.0, 23.0]]), way(&[[40.0, 23.0], [40.0, 20.0], [60.0, 20.0], [60.0, 23.0]]), dot([40.0, 20.0])];
    let nets = |all: &[Path]| {
        let w = wiring(all);
        let of = |p: Point| w.wires.iter().position(|l| l.a == p || l.b == p).map(|k| w.net_of[k]).unwrap();
        let dots = w.nodes.iter().filter(|n| n.kind == NodeKind::Dot);
        assert!(dots.clone().count() == 1 && dots.clone().all(|n| n.wires.iter().all(|k| w.net_of[*k] == w.net_of[n.wires[0]])), "{:?}", w.nodes);
        (of([10.0, 20.0]) == of([10.0, 25.0]), of([10.0, 20.0]) == of([80.0, 20.0]), of([10.0, 25.0]) == of([60.0, 23.0]))
    };
    let with = |other: &[Path]| nets(&[&turns[..], other].concat());
    // Another conductor lies on both from its one end to the other.
    let over = way(&[[10.0, 20.0], [80.0, 20.0]]);
    assert_eq!(with(std::slice::from_ref(&over)), (false, true, true));
    // One that begins at the terminal as well joins them.
    let third = way(&[[80.0, 20.0], [80.0, 40.0], [50.0, 40.0], [50.0, 30.0], [40.0, 30.0], [40.0, 23.0]]);
    assert_eq!(with(&[over, third]), (true, true, true));
    // A conductor that is not drawn whole: the dot joins its two parts with the others.
    assert_eq!(with(&[way(&[[10.0, 20.0], [40.0, 20.0]]), way(&[[40.0, 20.0], [80.0, 20.0]])]), (true, true, true));
}

/// A rail down from (40, 20) to (40, 80) with a dot in its middle, where a conductor leads off to the right, and two arcs
/// at each of its ends, the second one bent the other way or not, and `more` on the sheet, from 100 on in the drawing order.
fn rail_with(other_way: bool, more: Vec<Path>) -> Vec<Path> {
    let mut paths = vec![stroke(0, [40.0, 20.0], [40.0, 80.0]), stroke(1, [40.0, 50.0], [90.0, 50.0])];
    // Lines that meet show how wide the conductors are.
    paths.push(stroke(3, [90.0, 50.0], [90.0, 90.0]));
    paths.push(Path { segments: vec![Segment::Circle { c: [40.0, 50.0], r: 0.6 }], stroke: None, fill: Some(Default::default()), z: 2, ..Path::default() });
    for (n, y) in [20.0, 80.0].into_iter().enumerate() {
        paths.push(half_wave(10 + 2 * n, 39.2, y, false));
        paths.push(half_wave(11 + 2 * n, 40.8, y, other_way));
    }
    paths.extend(more);
    paths
}

/// An arc over 1.6 with its middle at this place, bent up or down.
fn half_wave(z: usize, x: f64, y: f64, down: bool) -> Path {
    let (c, start) = if down { ([x, y - 0.6], 36.87) } else { ([x, y + 0.6], 216.87) };
    let (from, to) = ([x - 0.8, y], [x + 0.8, y]);
    let (a, b) = if down { (to, from) } else { (from, to) };
    Path { segments: vec![Segment::Arc { c, a, b, r: 1.0, start, end: start + 106.26 }], ..stroke(z, a, b) }
}

/// How many conductors broken off are on the sheet, and the places in the drawing order of all its conductors.
fn broken_and_conductors(paths: &[Path]) -> (usize, BTreeSet<usize>) {
    let all: Vec<(usize, &Path)> = paths.iter().enumerate().collect();
    let w = recognise(&all, &[], &widths(&all, &[]), &HashSet::new());
    (breaks(&all).len(), w.wires.iter().filter(|w| !w.graphic).flat_map(|w| &w.paths).map(|k| paths[*k].z).collect())
}

fn stroke(z: usize, a: Point, b: Point) -> Path {
    Path { segments: vec![Segment::Line(a, b)], stroke: Some(crate::page::Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), z, ..Path::default() }
}

#[test]
fn a_rail_broken_off_at_both_ends_is_a_conductor() {
    assert_eq!(broken_and_conductors(&rail_with(true, Vec::new())), (2, BTreeSet::from([0, 1, 3])));
}

#[test]
fn a_broken_off_rail_stays_a_conductor_beside_and_within_tables_and_boxes() {
    // The lines of a table of so many columns and rows, or of a box, each a path of its own.
    let table = |x: [f64; 2], y: [f64; 2], columns: usize, rows: usize| -> Vec<Path> {
        let at = |v: [f64; 2], k: usize, n: usize| v[0] + (v[1] - v[0]) * k as f64 / n as f64;
        let upright = (0..=columns).map(|k| stroke(100 + k, [at(x, k, columns), y[0]], [at(x, k, columns), y[1]]));
        upright.chain((0..=rows).map(|k| stroke(150 + k, [x[0], at(y, k, rows)], [x[1], at(y, k, rows)]))).collect()
    };
    for (x, y, columns, rows) in [([20.0, 38.0], [30.0, 60.0], 3, 6), ([20.0, 38.0], [15.0, 85.0], 3, 7), ([20.0, 38.0], [30.0, 60.0], 1, 1), ([30.0, 110.0], [10.0, 100.0], 1, 1), ([30.0, 130.0], [5.0, 100.0], 1, 2)] {
        let paths = rail_with(true, table(x, y, columns, rows));
        // Nothing of the table or the box is one.
        assert_eq!(broken_and_conductors(&paths), (2, BTreeSet::from([0, 1, 3])), "{x:?} {y:?} {columns} {rows}");
    }
}

#[test]
fn a_line_within_a_body_with_wavy_edges_is_not_broken_off() {
    // The edges above and below are waves, as the mark of a conductor broken off, but they go on in the sides of the body.
    let body = |inner: bool| {
        let mut paths = vec![stroke(0, [38.4, 20.0], [38.4, 60.0]), stroke(1, [41.6, 20.0], [41.6, 60.0])];
        paths.extend(inner.then(|| stroke(2, [40.0, 20.0], [40.0, 60.0])));
        for (n, y) in [20.0, 60.0].into_iter().enumerate() {
            paths.push(half_wave(10 + 2 * n, 39.2, y, false));
            paths.push(half_wave(11 + 2 * n, 40.8, y, true));
        }
        // Conductors elsewhere.
        paths.extend([stroke(20, [70.0, 50.0], [90.0, 50.0]), stroke(21, [90.0, 50.0], [90.0, 90.0]), stroke(22, [70.0, 50.0], [70.0, 90.0])]);
        broken_and_conductors(&paths)
    };
    assert_eq!(body(false), (0, BTreeSet::from([20, 21, 22])));
    let (broken, conductors) = body(true);
    assert!(broken == 0 && !conductors.contains(&2), "{broken} {conductors:?}");
}

#[test]
fn two_bumps_of_a_winding_are_no_break() {
    // They are no corner of an outline either, which would turn to one side: the line that ends between them is a conductor.
    assert_eq!(broken_and_conductors(&rail_with(false, Vec::new())), (0, BTreeSet::from([0, 1, 3])));
}

#[test]
fn a_conductor_between_two_dots_drawn_with_a_ring_is_one() {
    let bend = |z: usize, y: f64| {
        let k = 0.03;
        let c = [[40.0 + k, y], [40.0, y + k], [40.0 - k, y], [40.0, y - k]];
        let segments = (0..4).map(|i| { let (a, b) = (c[i], c[(i + 1) % 4]); let m = [a[0] + b[0] - 40.0, a[1] + b[1] - y]; Segment::Bezier([a, m, m, b]) }).collect();
        [Path { segments: vec![Segment::Circle { c: [40.0, y], r: 0.6 }], stroke: None, fill: Some(Default::default()), z, ..Path::default() }, Path { segments, ..stroke(z + 1, [0.0; 2], [0.0; 2]) }]
    };
    let mut paths = vec![stroke(0, [40.0, 20.0], [40.0, 80.0]), stroke(1, [40.0, 20.0], [90.0, 20.0]), stroke(2, [40.0, 80.0], [90.0, 80.0])];
    paths.extend(bend(10, 20.0));
    paths.extend(bend(20, 80.0));
    let all: Vec<(usize, &Path)> = paths.iter().enumerate().collect();
    let w = recognise(&all, &[], &widths(&all, &[]), &HashSet::new());
    assert!(w.wires.iter().any(|w| w.paths == [0]));
}

#[test]
fn a_cable_with_its_type_may_begin_a_little_beside_its_cores() {
    let gap = |gap: f64, text: &str| {
        let mut drawn = fan(&[20.0, 25.0, 30.0, 35.0], &[28.0], text);
        drawn.0[5].segments = vec![Segment::Line([28.0, 40.0 + gap], [28.0, 75.0])];
        apart(&drawn)
    };
    assert_eq!(gap(0.35, "12 G1"), (4, 4, 1));
    // Too far away, and nothing that says it is a cable.
    assert_eq!(gap(2.0, "12 G1"), (1, 0, 0));
    assert_eq!(gap(0.35, ""), (1, 0, 0));
}

/// Cores down to a line at y = 40 without dots, lines on from there at `on`, and a slanted stroke across each core at the
/// height given for it.
fn struck_cores(on: &[f64], strokes: &[f64]) -> (Vec<Path>, Vec<Text>) {
    let at = [20.0, 25.0, 30.0, 35.0];
    let mut all = fan(&at, on, "").0;
    all.truncate(at.len() + 1 + on.len());
    all.extend(at.iter().zip(strokes).map(|(x, y)| path(vec![Segment::Line([x - 0.9, y + 0.9], [x + 0.9, y - 0.9])], [0; 3])));
    (all, Vec::new())
}

#[test]
fn cores_with_a_row_of_strokes_that_run_into_one_line_stay_apart() {
    assert_eq!(apart(&struck_cores(&[28.0], &[34.0; 4])), (4, 4, 1));
}

#[test]
fn conductors_without_a_row_of_strokes_are_joined() {
    // One without a stroke, one with it elsewhere, two lines that lead on.
    assert_eq!(apart(&struck_cores(&[28.0], &[34.0; 3])), (1, 0, 0));
    assert_eq!(apart(&struck_cores(&[28.0], &[34.0, 34.0, 34.0, 32.0])), (1, 0, 0));
    assert_eq!(apart(&struck_cores(&[27.0, 32.0], &[34.0; 4])), (1, 0, 0));
    let with = |more: &dyn Fn(f64) -> Path, count: usize| {
        let mut drawn = struck_cores(&[28.0], &[34.0; 4]);
        drawn.0.extend([20.0, 25.0, 30.0, 35.0].iter().take(count).map(|x| more(*x)));
        apart(&drawn)
    };
    // A dot at a branch.
    assert_eq!(with(&|x| Path { segments: vec![Segment::Circle { c: [x + 5.0, 40.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() }, 1), (1, 0, 0));
    // The crosses of lamps, and terminals with a stroke.
    assert_eq!(with(&|x| path(vec![Segment::Line([x - 0.9, 33.1], [x + 0.9, 34.9])], [0; 3]), 4).2, 0);
    assert_eq!(with(&|x| path(vec![Segment::Circle { c: [x, 34.0], r: 0.8 }], [0; 3]), 4).2, 0);
}

/// Conductors from a row of terminals at y = 25 up to y = 20 and to the right to a second row, all on top of each other from
/// there on, each with a dot where it turns, the leg of a device from above, and a line from the leg to the terminal.
fn turning_in_a_row(second: impl Fn(f64) -> Path) -> Vec<Path> {
    let way = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    [10.0, 15.0, 20.0].into_iter().flat_map(|x| {
        let dot = Path { segments: vec![Segment::Circle { c: [x, 20.0], r: 0.4 }], fill: Some([0; 3]), ..Path::default() };
        [way(&[[x, 25.0], [x, 20.0], [x + 40.0, 20.0], [x + 40.0, 25.0]]), way(&[[x, 15.0], [x, 20.0]]), second(x), dot]
    }).collect()
}

/// The nets at the terminals of the first row, and whether each of them has the leg above it.
fn in_a_row(all: &[Path]) -> (usize, bool) {
    let w = wiring(all);
    let of = |p: Point| w.wires.iter().position(|l| l.a == p || l.b == p).map(|k| w.net_of[k]).unwrap();
    let xs = [10.0, 15.0, 20.0];
    (xs.iter().map(|x| of([*x, 25.0])).collect::<BTreeSet<_>>().len(), xs.iter().all(|x| of([*x, 25.0]) == of([*x, 15.0])))
}

#[test]
fn a_conductor_drawn_back_and_forth_on_one_line_has_two_ends() {
    let way = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let forth = way(&[[10.0, 25.0], [10.0, 20.0], [10.0, 25.0], [10.0, 20.0]]);
    assert!(both_ends(&forth).is_some_and(|e| e.contains(&[10.0, 25.0]) && e.contains(&[10.0, 20.0])));
    // One with a branch has none.
    assert!(both_ends(&way(&[[10.0, 25.0], [10.0, 20.0], [10.0, 10.0], [10.0, 20.0], [30.0, 20.0]])).is_none());
    // It keeps the conductors on top of each other apart as one drawn once does.
    assert_eq!(in_a_row(&turning_in_a_row(|x| way(&[[x, 25.0], [x, 20.0]]))), (3, true));
    assert_eq!(in_a_row(&turning_in_a_row(|x| way(&[[x, 25.0], [x, 20.0], [x, 25.0], [x, 20.0]]))), (3, true));
}

#[test]
fn a_conductor_drawn_back_and_forth_joins_the_one_it_ends_on() {
    let way = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    // At the first terminal it goes on to the right, where it ends on all of the others.
    let all = turning_in_a_row(|x| if x == 10.0 { way(&[[10.0, 25.0], [10.0, 20.0], [10.0, 25.0], [10.0, 20.0], [30.0, 20.0]]) } else { way(&[[x, 25.0], [x, 20.0], [x, 25.0], [x, 20.0]]) });
    assert_eq!(in_a_row(&all), (1, true));
}

#[test]
fn conductors_on_top_of_each_other_stay_apart_where_one_in_two_pieces_crosses_them() {
    let way = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let across = [way(&[[30.0, 5.0], [30.0, 20.0]]), way(&[[30.0, 20.0], [30.0, 40.0]])];
    let nets = |level: &[Path], ends: [Point; 3]| {
        let w = wiring(&[level, &across].concat());
        let of = |p: Point| w.wires.iter().position(|l| l.a == p || l.b == p).map(|k| w.net_of[k]).unwrap();
        // The one across goes on and is joined with none.
        assert!(of([30.0, 5.0]) == of([30.0, 40.0]) && ends.iter().all(|e| of(*e) != of([30.0, 5.0])));
        (of(ends[0]) == of(ends[1]), of(ends[0]) == of(ends[2]))
    };
    // From x = 10 to x = 50 and from x = 15 to x = 55, each down to a terminal at both ends.
    let two = [10.0, 15.0].map(|x| way(&[[x, 25.0], [x, 20.0], [x + 40.0, 20.0], [x + 40.0, 25.0]]));
    assert_eq!(nets(&two, [[10.0, 25.0], [50.0, 25.0], [15.0, 25.0]]), (true, false));
    // Two that meet end to end where the other one crosses them are one conductor.
    let row = [way(&[[10.0, 25.0], [10.0, 20.0], [30.0, 20.0]]), way(&[[30.0, 20.0], [50.0, 20.0], [50.0, 25.0]])];
    assert_eq!(nets(&row, [[10.0, 25.0], [50.0, 25.0], [50.0, 25.0]]), (true, true));
}

#[test]
fn a_conductor_goes_on_in_the_leg_of_a_symbol_of_another_colour() {
    let (black, blue) = ([0; 3], [0, 0, 255]);
    let line = |a: Point, b: Point, color: Rgb| path(vec![Segment::Line(a, b)], color);
    let bar = |y: f64, color: Rgb| line([29.0, y], [31.0, y], color);
    // A conductor, a line of the symbol from `leg[0]` to `leg[1]`, and what else is drawn.
    let joined = |leg: [f64; 2], more: &[Path]| {
        let w = wiring(&[&[line([30.0, 10.0], [30.0, 40.0], black), line([30.0, leg[0]], [30.0, leg[1]], blue)], more].concat());
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
        of(0) == of(1)
    };
    let circle = |y: f64| path(vec![Segment::Circle { c: [30.0, y], r: 1.0 }], blue);
    assert!(joined([38.0, 42.0], &[bar(42.0, blue)]) && joined([38.0, 42.0], &[circle(43.0)]));
    assert!(joined([8.0, 12.0], &[bar(8.0, blue)]) && joined([8.0, 12.0], &[circle(7.0)]));
    // No symbol there, a bar of another colour, one that stands to a side, and a line too long for a leg.
    assert!(!joined([38.0, 42.0], &[]) && !joined([38.0, 42.0], &[bar(42.0, black)]));
    assert!(!joined([38.0, 42.0], &[line([30.0, 42.0], [32.0, 42.0], blue)]));
    assert!(!joined([38.0, 48.0], &[bar(48.0, blue)]));
}

#[test]
fn a_line_beside_the_one_that_leads_on_may_be_another_core() {
    let four = [20.0, 25.0, 30.0, 35.0];
    let beside = |x: f64| {
        let mut drawn = fan(&four, &[25.0], "4G1.5");
        drawn.0.push(path(vec![Segment::Line([x, 45.0], [x, 75.0])], [0; 3]));
        let paths: Vec<(usize, &Path)> = drawn.0.iter().enumerate().collect();
        let w = recognise(&paths, &drawn.1, &BTreeSet::from([250, 350]), &HashSet::new());
        w.findings.iter().filter(|f| f.doubt == Doubt::Bundle).count()
    };
    assert_eq!((beside(22.0), beside(45.0)), (0, 1));
}

#[test]
fn letters_at_cores_do_not_make_a_line_beside_them_their_cable() {
    // The type of another cable stands far away.
    let mut drawn = lettered_cores(&["M", "B", "J", "V"], &[29.0], 6.0, false);
    drawn.1.push(Text { text: "7G1.5".into(), at: [150.0, 200.0], width: 8.0, size: 2.0, sure: true, ..Text::default() });
    assert_eq!(apart(&drawn), (4, 4, 1));
    drawn.0[5].segments = vec![Segment::Line([29.0, 15.0], [29.0, 39.5])];
    assert_eq!(apart(&drawn), (1, 0, 0));
}

#[test]
fn a_heater_on_a_layer_of_conductors_is_none() {
    let way = [[30.0, 5.0], [30.0, 30.0], [31.5, 30.0], [31.5, 33.0], [30.0, 33.0], [30.0, 70.0]];
    let mut all: Vec<Path> = way.windows(2).map(|w| path(vec![Segment::Line(w[0], w[1])], [0; 3])).collect();
    assert_eq!(wiring(&all).heaters.len(), 1);
    all[2].role = Role::Conductor;
    assert!(wiring(&all).heaters.is_empty());
}

#[test]
fn a_conductor_that_ends_on_the_one_with_the_dot_is_joined_with_it() {
    let way = |points: &[Point]| path(points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), [0; 3]);
    let dot = Path { segments: vec![Segment::Circle { c: [40.0, 20.0], r: 0.4 }], fill: Some([0; 3]), ..Path::default() };
    let joined = |from: Point| {
        let w = wiring(&[way(&[[10.0, 25.0], [20.0, 25.0], [20.0, 20.0], [40.0, 20.0], [40.0, 23.0]]), dot.clone(), way(&[from, [80.0, 20.0]])]);
        let of = |p: Point| w.wires.iter().position(|l| l.a == p || l.b == p).map(|k| w.net_of[k]).unwrap();
        of([10.0, 25.0]) == of([80.0, 20.0])
    };
    // From the middle of it, and one that lies on it from before its corner on.
    assert_eq!((joined([25.0, 20.0]), joined([10.0, 20.0])), (true, false));
}

#[test]
fn a_conductor_drawn_beyond_its_end_and_back_ends_at_the_last_point() {
    let drawn = |points: &[Point]| runs(&points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect::<Vec<_>>());
    assert_eq!(drawn(&[[10.0, 20.0], [40.0, 20.0], [38.0, 20.0]]), [[[10.0, 20.0], [38.0, 20.0]]]);
    assert_eq!(drawn(&[[12.0, 20.0], [10.0, 20.0], [40.0, 20.0]]), [[[12.0, 20.0], [40.0, 20.0]]]);
}

#[test]
fn a_conductor_from_one_circle_to_another_is_no_side_of_an_outline() {
    // Its curves end at 0°, 90° and so on, those of an arc at the conductor.
    let arc = |c: Point, r: f64, start: f64, end: f64| {
        let at = |turn: f64| [c[0] + r * turn.to_radians().cos(), c[1] + r * turn.to_radians().sin()];
        Segment::Arc { c, a: at(start), b: at(end), r, start, end }
    };
    let conductors = |above: Vec<Segment>, below: Vec<Segment>, look: &dyn Fn(Path) -> Path| {
        let all = vec![path(vec![Segment::Line([30.0, 10.0], [30.0, 40.0])], [0; 3]), look(path(above, [0; 3])), look(path(below, [0; 3]))];
        wiring(&all).wires.iter().filter(|l| l.a[0] == 30.0 && l.b[0] == 30.0).count()
    };
    let round = |y: f64| vec![arc([30.0, y], 0.5, 90.0, 270.0), arc([30.0, y], 0.5, 270.0, 450.0)];
    assert_eq!(conductors(round(9.5), round(40.5), &|p| p), 1);
    // Along both circles, as the sides of a belt.
    let beside = |y: f64| vec![arc([29.5, y], 0.5, 0.0, 180.0), arc([29.5, y], 0.5, 180.0, 360.0)];
    assert_eq!(conductors(beside(10.0), beside(40.0), &|p| p), 0);
    // A letter of filled curves at both ends.
    let (left, right) = (arc([27.0, 10.0], 3.0, -90.0, 0.0), arc([27.0, 40.0], 3.0, 0.0, 90.0));
    assert_eq!(conductors(vec![left.clone()], vec![right.clone()], &|p| Path { fill: Some([0; 3]), stroke: None, ..p }), 1);
    // The same curves drawn as lines are the corners of an outline.
    assert_eq!(conductors(vec![left], vec![right], &|p| p), 0);
}

/// A line in the color `color`, dashed by its pattern or not.
fn colored(a: Point, b: Point, color: Rgb, dash: &[f64]) -> Path {
    Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color, width: 0.25, dash: dash.to_vec() }), ..Path::default() }
}

fn dot_at(c: Point) -> Path {
    Path { segments: vec![Segment::Circle { c, r: 0.5 }], fill: Some([0; 3]), ..Path::default() }
}

#[test]
fn conductors_in_pieces_that_enclose_an_area_with_their_crossings_are_no_table() {
    const BLUE: Rgb = [0, 0, 255];
    const GREEN: Rgb = [0, 160, 0];
    let way = |points: &[Point], color: Rgb, dash: &[f64]| -> Vec<Path> { points.windows(2).map(|p| colored(p[0], p[1], color, dash)).collect() };
    let (none, dashed): (&[f64], &[f64]) = (&[], &[2.0, 1.0]);
    for dash in [none, dashed] {
        for upright in [BLUE, GREEN] {
            // Two level ones, each line cut where another one crosses it, one straight down and one with a step.
            let level = [[10.0, 20.0], [30.0, 20.0], [45.0, 20.0], [60.0, 20.0]];
            let mut all = way(&level, BLUE, dash);
            all.extend(way(&[[10.0, 40.0], [35.0, 40.0], [45.0, 40.0], [60.0, 40.0]], BLUE, dash));
            all.extend(way(&[[45.0, 5.0], [45.0, 20.0], [45.0, 40.0], [45.0, 55.0]], upright, dash));
            all.extend(way(&[[30.0, 5.0], [30.0, 20.0], [30.0, 30.0], [35.0, 30.0], [35.0, 40.0], [35.0, 55.0]], upright, dash));
            // The first is drawn in two colors, one on top of the other.
            all.extend(way(&level, GREEN, &[]));
            let w = wiring(&all);
            assert!(!w.findings.iter().any(|f| f.doubt == Doubt::Table), "{:?}", w.findings);
            assert_eq!((w.wires.len(), w.nets.len()), (17, 4), "{upright:?} {dash:?}");
            // A dot joins two of them, the others cross as before.
            all.push(dot_at([30.0, 20.0]));
            let w = wiring(&all);
            assert_eq!((w.wires.len(), w.nets.len()), (17, 3), "{upright:?} {dash:?}");
        }
    }
}

#[test]
fn what_is_left_around_a_box_is_not_joined_at_its_corners() {
    // Four lines in pieces that cross each other: those between the crossings are drawn like a box.
    let mut all = Vec::new();
    for (k, color) in [[0; 3], [0, 160, 0]].into_iter().enumerate() {
        let (x, y) = ([30.0, 45.0][k], [20.0, 40.0][k]);
        for w in [10.0, 30.0, 45.0, 60.0].windows(2) {
            all.push(colored([w[0], y], [w[1], y], [0; 3], &[]));
        }
        for w in [5.0, 20.0, 40.0, 55.0].windows(2) {
            all.push(colored([x, w[0]], [x, w[1]], color, &[]));
        }
    }
    let w = wiring(&all);
    assert_eq!((w.wires.len(), w.nets.len()), (8, 8));
    all.push(dot_at([30.0, 20.0]));
    assert_eq!(wiring(&all).nets.len(), 7);
}

#[test]
fn a_box_and_a_table_in_pieces_stay_drawing() {
    let line = |a: Point, b: Point| colored(a, b, [0; 3], &[]);
    let ring = [line([10.0, 10.0], [50.0, 10.0]), line([10.0, 50.0], [50.0, 50.0]), line([10.0, 10.0], [10.0, 50.0]), line([50.0, 10.0], [50.0, 50.0])];
    assert!(wiring(&ring).wires.is_empty());
    // Every line cut where another one meets it: the one in the middle has four ways.
    let at = [10.0, 30.0, 50.0];
    let mut table: Vec<Path> = at.iter().flat_map(|v| at.windows(2).flat_map(move |w| [line([w[0], *v], [w[1], *v]), line([*v, w[0]], [*v, w[1]])])).collect();
    let w = wiring(&table);
    assert!(w.wires.is_empty() && w.findings.iter().any(|f| f.doubt == Doubt::Table), "{:?}", w.wires);
    // Conductors end in the line of its middle one: now that one has four ways at both ends too.
    table.extend([line([30.0, 2.0], [30.0, 10.0]), line([30.0, 50.0], [30.0, 58.0])]);
    let w = wiring(&table);
    assert_eq!((w.wires.len(), w.nets.len()), (2, 2), "{:?}", w.wires);
}

#[test]
fn dashes_that_end_right_at_a_crossing_join_nothing() {
    let dashes = |level: Rgb, upright: Rgb| -> Vec<Path> {
        // A level dash ends and an upright one begins at the crossing.
        let from = |v: f64| (0..12).map(move |k| v + 3.0 * f64::from(k));
        from(10.0).map(|x| colored([x, 20.0], [x + 2.0, 20.0], level, &[])).chain(from(5.0).map(|y| colored([30.0, y], [30.0, y + 2.0], upright, &[]))).collect()
    };
    for upright in [[0; 3], [0, 160, 0]] {
        let mut all = dashes([0; 3], upright);
        let w = wiring(&all);
        assert_eq!((w.nets.len(), w.wires.iter().all(|w| w.dashed)), (2, true), "{upright:?}");
        all.push(dot_at([30.0, 20.0]));
        assert_eq!(wiring(&all).nets.len(), 1, "{upright:?}");
    }
}

#[test]
fn two_conductors_that_go_on_as_legs_of_symbols_behind_their_crossing_are_no_corner() {
    let widths = BTreeSet::from([250]);
    let nets = |all: &[Path], symbols: &[usize]| {
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let w = recognise(&paths, &[], &widths, &symbols.iter().copied().collect());
        let of = |p: Point| w.wires.iter().position(|w| w.a == p || w.b == p).map(|k| w.net_of[k]).unwrap();
        (of([10.0, 20.0]) == of([30.0, 5.0]), w.ends.iter().map(|e| (e.at, e.dir)).collect::<Vec<_>>())
    };
    let none: &[f64] = &[];
    let dashed: &[f64] = &[2.0, 1.0];
    for (upright, dash) in [([0; 3], none), ([0, 160, 0], none), ([0; 3], dashed), ([0, 160, 0], dashed)] {
        let mut all = vec![colored([10.0, 20.0], [30.0, 20.0], [0; 3], dash), colored([30.0, 5.0], [30.0, 20.0], upright, dash)];
        // Alone they are a corner.
        assert!(nets(&all, &[]).0);
        all.extend([colored([30.0, 20.0], [32.0, 20.0], [0; 3], &[]), colored([30.0, 20.0], [30.0, 22.0], [0; 3], &[])]);
        let (joined, ends) = nets(&all, &[2, 3]);
        assert!(!joined && ends.contains(&([30.8, 20.0], Dir::Left)) && ends.contains(&([30.0, 20.8], Dir::Up)), "{ends:?}");
        // The outline of a device in another width is no leg, as at the bar that joins two of its connections.
        let mut thin = all.clone();
        thin[3].stroke = Some(Stroke { color: [0; 3], width: 0.1, dash: Vec::new() });
        assert!(nets(&thin, &[2, 3]).0);
        // With one leg alone they turn into it.
        assert!(nets(&all[..3], &[2]).0);
        all.push(dot_at([30.0, 20.0]));
        assert!(nets(&all, &[2, 3]).0);
    }
}

#[test]
fn a_short_leg_behind_a_conductor_of_another_color_is_enough() {
    let nets = |across: Rgb| {
        let all = [colored([50.0, 20.0], [30.0, 20.0], [0; 3], &[]), colored([30.0, 5.0], [30.0, 40.0], across, &[]), colored([30.0, 20.0], [29.1, 20.0], [0; 3], &[])];
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        recognise(&paths, &[], &BTreeSet::from([250]), &HashSet::from([2])).nets.len()
    };
    assert_eq!(nets([0, 160, 0]), 2);
    // In one color it may as well be a part of the line across.
    assert_eq!(nets([0; 3]), 1);
}

#[test]
fn a_line_of_a_path_with_others_goes_on_in_a_line_that_overlaps_it() {
    let way = |lines: &[[Point; 2]]| path(lines.iter().map(|l| Segment::Line(l[0], l[1])).collect(), [0; 3]);
    let joined = |more: &[[Point; 2]], from: f64| {
        let w = wiring(&[way(&[&[[[30.0, 10.0], [30.0, 40.0]]][..], more].concat()), way(&[[[30.0, from], [30.0, 70.0]], [[30.0, 70.0], [50.0, 70.0]]])]);
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path] && w.wires[*k].a[0] == 30.0 && w.wires[*k].b[0] == 30.0).map(|k| w.net_of[k]).unwrap();
        of(0) == of(1)
    };
    let other = [[90.0, 10.0], [90.0, 40.0]];
    assert!(joined(&[other], 38.0) && joined(&[], 38.0));
    // It turns there, and too far over each other.
    assert!(!joined(&[[[30.0, 40.0], [60.0, 40.0]]], 38.0) && !joined(&[other], 30.0));
}

#[test]
fn a_leg_leads_to_what_is_drawn_open_at_its_end() {
    let blue = [0, 0, 255];
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], blue);
    let leads = |other: Path| {
        let all = [line([30.0, 38.0], [30.0, 42.0]), other];
        let by_id = all.iter().enumerate().collect::<HashMap<usize, &Path>>();
        leads_to_symbol(&Piece::new([30.0, 38.0], [30.0, 42.0], false, &all[0], 0), [30.0, 42.0], &by_id)
    };
    let circle = |y: f64| path(vec![Segment::Circle { c: [30.0, y], r: 1.0 }], blue);
    assert!(leads(line([29.0, 42.0], [31.0, 42.0])) && leads(circle(43.0)));
    // A bar that leans, one elsewhere, a long one, a dot of a line, and a circle it does not reach.
    assert!(!leads(line([29.0, 41.9], [31.0, 42.1])) && !leads(line([29.0, 42.5], [31.0, 42.5])));
    assert!(!leads(line([28.0, 42.0], [32.0, 42.0])) && !leads(line([29.95, 42.0], [30.05, 42.0])));
    assert!(!leads(circle(43.5)));
    // Filled ones, and the corner of a box of lines.
    assert!(!leads(Path { fill: Some(blue), ..circle(43.0) }));
    assert!(!leads(path(vec![Segment::Line([30.0, 42.0], [34.0, 42.0]), Segment::Line([34.0, 42.0], [34.0, 46.0])], blue)));
}

#[test]
fn a_conductor_that_turns_close_beside_another_one_is_not_joined_with_it() {
    let way = |points: &[Point]| path(points.windows(2).map(|p| Segment::Line(p[0], p[1])).collect(), [0; 3]);
    let joined = |other: Path| {
        let w = wiring(&[way(&[[10.0, 40.0], [60.0, 40.0], [60.0, 70.0]]), other]);
        let of = |path: usize| (0..w.wires.len()).find(|k| w.wires[*k].paths == [path]).map(|k| w.net_of[k]).unwrap();
        of(0) == of(1)
    };
    // Down to the other one, a little way beside it and on across it.
    assert!(!joined(way(&[[30.0, 10.0], [30.0, 39.9], [33.0, 39.9], [33.0, 70.0]])));
    // One that runs beside it and ends on it.
    assert!(joined(way(&[[30.0, 10.0], [30.0, 39.9], [20.0, 39.9], [20.0, 40.0]])));
    // It ends there, at its corner or without one.
    assert!(joined(way(&[[30.0, 10.0], [30.0, 39.9], [30.1, 39.9]])) && joined(way(&[[30.0, 10.0], [30.0, 39.9]])));
}

#[test]
fn lines_that_overlap_go_on_in_each_other_only_when_both_are_single_and_solid() {
    let bar = || path(vec![Segment::Line([29.0, 42.0], [31.0, 42.0])], [0, 0, 255]);
    let goes_on = |s: [f64; 2], t: [f64; 2], change: fn(&mut Path, &mut Path)| {
        let line = |y: [f64; 2], color: Rgb| path(vec![Segment::Line([30.0, y[0]], [30.0, y[1]])], color);
        let mut all = [line(s, [0; 3]), line(t, [0, 0, 255]), bar()];
        let [a, b, _] = &mut all;
        change(a, b);
        let pieces: Vec<Piece> = [(s, 0), (t, 1)].iter().map(|(y, k)| Piece::new([30.0, y[0]], [30.0, y[1]], false, &all[*k], *k)).collect();
        let by_id = all.iter().enumerate().collect::<HashMap<usize, &Path>>();
        goes_on_in(&pieces[0], &pieces[1], &pieces, &by_id, &Tips::of(all.iter()), &[])
    };
    assert!(goes_on([10.0, 40.0], [38.0, 42.0], |_, _| {}));
    // One in the other at either end.
    assert!(!goes_on([38.0, 40.0], [38.0, 42.0], |_, _| {}) && !goes_on([10.0, 42.0], [38.0, 42.0], |_, _| {}));
    // A path of several lines, and a dashed one.
    assert!(!goes_on([10.0, 40.0], [38.0, 42.0], |a, _| a.segments.push(Segment::Line([30.0, 10.0], [50.0, 10.0]))));
    assert!(!goes_on([10.0, 40.0], [38.0, 42.0], |_, b| b.segments.push(Segment::Line([30.0, 42.0], [50.0, 42.0]))));
    assert!(!goes_on([10.0, 40.0], [38.0, 42.0], |a, _| a.stroke.as_mut().unwrap().dash = vec![1.0, 1.0]));
    assert!(!goes_on([10.0, 40.0], [38.0, 42.0], |_, b| b.stroke.as_mut().unwrap().dash = vec![1.0, 1.0]));
}

#[test]
fn a_conductor_over_the_box_of_a_contact_is_not_joined_with_its_line() {
    // The line of a contact from the side of its box at x = 30 on, and a conductor that passes at `x`.
    let nets = |x: f64, side: f64, dot: bool| {
        let mut all = vec![path(vec![Segment::Line([30.0, 20.0], [45.0, 20.0])], [0; 3]), path(vec![Segment::Line([x, 5.0], [x, 40.0])], [0; 3])];
        let c = [[side - 0.9, 19.85], [side, 19.85], [side, 20.15], [side - 0.9, 20.15]];
        all.push(path((0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), [0; 3]));
        if dot {
            all.push(Path { fill: Some([0; 3]), stroke: None, ..path(vec![Segment::Circle { c: [x, 20.0], r: 0.5 }], [0; 3]) });
        }
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let w = recognise(&paths, &[], &BTreeSet::from([250]), &HashSet::from([2]));
        w.net_of.iter().collect::<HashSet<_>>().len()
    };
    assert_eq!(nets(29.96, 30.0, false), 2);
    // Right at the end of the line, no box there, one farther on, and a dot.
    assert_eq!(nets(30.0, 30.0, false), 1);
    assert_eq!(nets(29.96, 33.0, false), 1);
    assert_eq!(nets(29.96, 30.05, false), 1);
    assert_eq!(nets(29.96, 30.0, true), 1);
}

#[test]
fn two_dashes_go_on_round_a_corner_in_lines_of_their_look_only() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    // Two outlines in one row.
    let top = || [10.0, 30.0].into_iter().flat_map(|x| [line([x, 10.0], [x + 0.7, 10.0]), line([x + 0.9, 10.0], [x + 1.6, 10.0])]).collect::<Vec<_>>();
    let dashes = |x: f64| (0..6).map(move |k| 10.0 + 1.5 * f64::from(k)).map(move |y| line([x, y], [x, y + 1.0]));
    let joined = |change: fn(&mut Path), sides: &[f64], solid: &[f64]| {
        let all: Vec<Path> = top().into_iter().chain(solid.iter().map(|x| line([*x, 10.0], [*x, 40.0]))).chain(sides.iter().flat_map(|x| dashes(*x)).map(|mut p| { change(&mut p); p })).collect();
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let pieces = paths.iter().filter_map(|(k, p)| match p.segments[..] {
            [Segment::Line(a, b)] => Some(Piece::new(a, b, a[1] == b[1], p, *k)),
            _ => None,
        });
        dashed(pieces.collect(), &Marks::of(&paths, &[]), &mut Vec::new()).iter().filter(|p| p.level && !p.dash.is_empty()).count()
    };
    assert_eq!(joined(|_| {}, &[10.0, 11.6, 30.0, 31.6], &[]), 2);
    assert_eq!(joined(|p| p.stroke.as_mut().unwrap().width = 0.7, &[10.0, 11.6, 30.0, 31.6], &[]), 0);
    assert_eq!(joined(|p| p.stroke.as_mut().unwrap().color = [200, 0, 0], &[10.0, 11.6, 30.0, 31.6], &[]), 0);
    // Dashes at one end and a conductor at the other.
    assert_eq!((joined(|_| {}, &[10.0, 30.0], &[11.6, 31.6]), joined(|_| {}, &[11.6, 31.6], &[10.0, 30.0])), (0, 0));
}

#[test]
fn the_lines_of_a_table_that_end_at_the_form_are_no_conductors() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let frame = || {
        let c = [[10.0, 10.0], [110.0, 10.0], [110.0, 90.0], [10.0, 90.0]];
        Path { role: Role::Apart, form: true, ..path((0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), [0; 3]) }
    };
    let mut all = vec![frame()];
    all.extend([30.0, 50.0, 70.0].map(|y| line([10.0, y], [110.0, y])));
    all.extend([40.0, 80.0].map(|x| line([x, 10.0], [x, 90.0])));
    let w = wiring(&all);
    assert!(w.wires.is_empty());
    assert!(w.findings.iter().any(|f| f.doubt == Doubt::Table));
    // Conductors in the drawing stay, with a corner and where one ends at the other.
    let w = wiring(&[frame(), line([30.0, 30.0], [60.0, 30.0]), line([60.0, 30.0], [60.0, 60.0]), line([60.0, 45.0], [90.0, 45.0])]);
    assert_eq!(w.nets.len(), 1);
    assert!(w.findings.iter().all(|f| f.doubt != Doubt::Table));
}

#[test]
fn the_form_alone_is_no_table() {
    let form = |a: Point, b: Point| Path { role: Role::Apart, form: true, ..path(vec![Segment::Line(a, b)], [0; 3]) };
    let c = [[10.0, 10.0], [110.0, 10.0], [110.0, 90.0], [10.0, 90.0]];
    let mut all: Vec<Path> = (0..4).map(|k| form(c[k], c[(k + 1) % 4])).collect();
    all.extend([form([10.0, 70.0], [110.0, 70.0]), form([60.0, 70.0], [60.0, 90.0])]);
    all.push(path(vec![Segment::Line([30.0, 30.0], [60.0, 30.0])], [0; 3]));
    let w = wiring(&all);
    assert_eq!(w.wires.len(), 1);
    assert!(w.findings.iter().all(|f| f.doubt != Doubt::Table));
}

#[test]
fn a_line_from_one_side_of_the_form_to_the_other_is_no_table() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let c = [[10.0, 10.0], [110.0, 10.0], [110.0, 90.0], [10.0, 90.0]];
    let frame = Path { role: Role::Apart, form: true, ..path((0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), [0; 3]) };
    let wires = |dash: Vec<f64>, more: Vec<Path>| {
        let mut across = line([10.0, 30.0], [110.0, 30.0]);
        across.stroke.as_mut().unwrap().dash = dash;
        let all: Vec<Path> = [frame.clone(), path(vec![Segment::Circle { c: [40.0, 20.0], r: 2.0 }], [0; 3]), across].into_iter().chain(more).collect();
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        recognise(&paths, &[], &BTreeSet::from([250]), &HashSet::from([1])).wires.iter().map(|w| w.a[1].min(w.b[1])).collect::<Vec<_>>()
    };
    assert_eq!(wires(Vec::new(), Vec::new()), [30.0]);
    assert_eq!(wires(vec![3.0, 1.5], Vec::new()), [30.0]);
    // Beside a table that ends at the form.
    let table = || vec![line([10.0, 60.0], [110.0, 60.0]), line([10.0, 75.0], [110.0, 75.0]), line([60.0, 60.0], [60.0, 90.0])];
    assert_eq!(wires(Vec::new(), table()), [30.0]);
}

#[test]
fn a_table_within_the_form_is_none_of_the_devices_there() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let c = [[10.0, 10.0], [210.0, 10.0], [210.0, 190.0], [10.0, 190.0]];
    let frame = || Path { role: Role::Apart, form: true, ..path((0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), [0; 3]) };
    // Two lines one above the other that symbols have, three from one to the other, and a conductor; the two lines at the ends.
    let count = |ends: bool| {
        let mut all = vec![frame(), line([30.0, 100.0], [110.0, 100.0]), line([30.0, 140.0], [110.0, 140.0])];
        if ends {
            all.extend([30.0, 110.0].map(|x| line([x, 100.0], [x, 140.0])));
        }
        let without: HashSet<usize> = (1..all.len()).collect();
        all.extend([50.0, 70.0, 90.0].map(|x| line([x, 100.0], [x, 140.0])));
        all.push(line([30.0, 50.0], [110.0, 50.0]));
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        recognise(&paths, &[], &BTreeSet::from([250]), &without).wires.len()
    };
    assert_eq!((count(true), count(false)), (1, 4));
}

#[test]
fn a_corner_drawn_as_a_joint_stays_one_before_the_legs_of_symbols() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let all = [line([10.0, 20.0], [30.0, 20.0]), line([30.0, 5.0], [30.0, 20.0]), line([30.0, 20.0], [32.0, 20.0]), line([30.0, 20.0], [30.0, 22.0])];
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let joined = |joints: &[Point]| {
        let w = with_joints(&paths, &[], &BTreeSet::from([250]), &HashSet::from([2, 3]), joints);
        let of = |p: Point| w.wires.iter().position(|w| w.a == p || w.b == p).map(|k| w.net_of[k]).unwrap();
        of([10.0, 20.0]) == of([30.0, 5.0])
    };
    assert!(joined(&[[30.0, 20.0]]) && !joined(&[]) && !joined(&[[10.0, 20.0]]));
}

#[test]
fn lines_over_each_other_that_end_at_boxes_of_their_own_stay_apart() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let apart = |boxes: &[[f64; 2]]| {
        let mut all = vec![line([30.0, 10.0], [30.0, 40.0]), line([30.0, 37.0], [30.0, 70.0])];
        all.extend(boxes.iter().map(|y| path(vec![Segment::Rect([28.0, y[0]], [32.0, y[1]])], [0; 3])));
        let by_id = all.iter().enumerate().collect::<HashMap<usize, &Path>>();
        let pieces = candidates(&all[..2].iter().enumerate().collect::<Vec<_>>()).0;
        !overlaid(&pieces, &by_id, &[]).is_empty()
    };
    assert!(apart(&[[40.0, 43.0], [34.0, 37.0]]));
    assert!(!apart(&[]) && !apart(&[[40.0, 43.0]]) && !apart(&[[41.0, 43.0], [34.0, 37.0]]));
}

#[test]
fn cells_drawn_a_pen_width_short_of_each_other_are_no_conductors() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    // Cells between two lines, a conductor from each cell on and one beside them. `short`: how far the lines between end before
    // the others.
    let left = |cells: usize, short: f64, closed: bool, dots: bool| {
        let end = 30.0 + 10.0 * cells as f64;
        let mut all = vec![line([30.0, 50.0], [end, 50.0]), line([30.0, 70.0], [end, 70.0])];
        let sides = if closed { 0..=cells } else { 1..=cells - 1 };
        all.extend(sides.map(|k| 30.0 + 10.0 * k as f64).map(|x| line([x, 50.0 + short], [x, 70.0 - short])));
        all.extend((0..cells).map(|k| 35.0 + 10.0 * k as f64).map(|x| line([x, 70.0 + short], [x, 90.0])));
        all.push(line([10.0, 120.0], [150.0, 120.0]));
        if dots {
            let dot = |c: Point| Path { stroke: None, fill: Some([0; 3]), ..path(vec![Segment::Circle { c, r: 0.7 }], [0; 3]) };
            all.extend((1..cells).flat_map(|k| [50.0, 70.0].map(|y| dot([30.0 + 10.0 * k as f64, y]))));
        }
        let w = wiring(&all);
        w.wires.iter().filter(|w| w.a[1].max(w.b[1]) <= 70.0).count()
    };
    assert_eq!((left(4, 0.0, true, false), left(4, 0.2, true, false), left(8, 0.2, true, false)), (0, 0, 0));
    // Conductors between two bars that nothing closes, farther from them, and with a dot at each joint.
    assert!(left(4, 0.2, false, false) > 0 && left(4, 0.6, true, false) > 0 && left(6, 0.0, true, true) > 0);
}

/// Lines between two upright ones, each a pen width short of these, as some programs draw the terminals of a strip.
fn row_of_cells(x: f64, levels: &[f64]) -> Vec<Path> {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let (top, bottom) = (20.0, 80.0);
    let sides = [line([x, top], [x, bottom]), line([x + 30.0, top], [x + 30.0, bottom]), line([x + 0.25, top], [x + 29.75, top]), line([x + 0.25, bottom], [x + 29.75, bottom])];
    sides.into_iter().chain(levels.iter().map(|y| line([x + 0.25, *y], [x + 29.75, *y]))).collect()
}

#[test]
fn rails_between_two_upright_lines_are_no_row_of_cells_when_a_conductor_branches_off() {
    let rows = |more: Option<[Point; 2]>| {
        let mut all = row_of_cells(10.0, &[30.0, 40.0, 50.0]);
        all.extend(more.map(|l| path(vec![Segment::Line(l[0], l[1])], [0; 3])));
        let pieces = candidates(&all.iter().enumerate().collect::<Vec<_>>()).0;
        rows_of_cells(&pieces, |_| true, |_| false).len()
    };
    assert_eq!(rows(None), 1);
    // A line from one side of a cell to another one divides it.
    assert_eq!(rows(Some([[25.0, 30.0], [25.0, 50.0]])), 1);
    assert_eq!(rows(Some([[25.0, 30.0], [25.0, 65.0]])), 0);
}

#[test]
fn the_sides_of_a_strip_may_be_drawn_in_pieces_and_its_body_joins_nothing() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let levels = [20.0, 30.0, 40.0, 50.0, 60.0, 80.0];
    let sides = |ends: &[f64]| -> Vec<Path> { [10.0, 40.0].iter().flat_map(|x| ends.windows(2).map(move |e| line([*x, e[0]], [*x, e[1]]))).collect() };
    // A conductor ends at each side of each cell.
    let strip = |ends: &[f64]| [sides(ends), levels.iter().map(|y| line([10.0, *y], [40.0, *y])).collect(), levels.windows(2).flat_map(|y| [[[1.0, 0.0], [10.0, 0.0]], [[40.0, 0.0], [49.0, 0.0]]].map(|l| line([l[0][0], (y[0] + y[1]) / 2.0], [l[1][0], (y[0] + y[1]) / 2.0]))).collect::<Vec<_>>()].concat();
    let nets = |all: &[Path]| wiring(all).net_of.iter().collect::<HashSet<_>>().len();
    assert_eq!((nets(&strip(&[20.0, 80.0])), nets(&strip(&[20.0, 30.0, 80.0]))), (10, 10));
    // Its body stands out above and below; the two lines that are left there belong to nothing.
    let body = [line([20.0, 12.0], [20.0, 35.0]), line([20.0, 35.0], [20.0, 90.0]), line([30.0, 12.0], [30.0, 90.0]), line([20.0, 12.0], [30.0, 12.0]), line([20.0, 90.0], [30.0, 90.0])];
    let w = wiring(&[strip(&[20.0, 30.0, 80.0]), body.to_vec()].concat());
    assert!(!w.wires.iter().any(|w| w.a[1] != w.b[1]));
    // Two rails with a conductor through a symbol in each rung: the pieces make no line from one to the other.
    let pieces = |rung: &[[f64; 2]]| {
        let all: Vec<Path> = [sides(&[20.0, 80.0]), [20.0, 80.0].map(|y| line([10.0, y], [40.0, y])).to_vec(), [30.0, 40.0, 50.0].iter().flat_map(|y| rung.iter().map(move |x| line([x[0], *y], [x[1], *y]))).collect()].concat();
        rows_of_cells(&candidates(&all.iter().enumerate().collect::<Vec<_>>()).0, |_| true, |_| false).len()
    };
    assert_eq!((pieces(&[[10.0, 40.0]]), pieces(&[[10.0, 20.0], [20.0, 30.0], [30.0, 40.0]])), (1, 0));
}

#[test]
fn many_rows_of_cells_are_one_finding() {
    let all: Vec<Path> = (0..5).flat_map(|k| row_of_cells(10.0 + 40.0 * f64::from(k), &[30.0, 40.0, 50.0])).collect();
    let w = wiring(&all);
    assert!(w.wires.is_empty());
    assert_eq!(w.findings.iter().filter(|f| f.doubt == Doubt::Table).count(), 1);
}

#[test]
fn conductors_a_trace_beside_each_other_turn_each_by_itself_however_they_are_drawn() {
    let way = |lines: &[[Point; 2]]| path(lines.iter().map(|l| Segment::Line(l[0], l[1])).collect(), [0; 3]);
    for gap in [0.05, 0.1, 0.14] {
        // Each down, to the right over the next ones and on down.
        let bundle: Vec<Vec<[Point; 2]>> = (0..3).map(|k| {
            let (x, y) = (30.0 + 15.0 * f64::from(k), 60.0 - gap * f64::from(k));
            vec![[[x, 20.0], [x, y]], [[x, y], [x + 45.0, y]], [[x + 45.0, y], [x + 45.0, 100.0]]]
        }).collect();
        let each: Vec<Path> = bundle.iter().map(|b| way(b)).collect();
        let lines: Vec<Path> = bundle.iter().flatten().map(|l| way(&[*l])).collect();
        for all in [each, lines, vec![way(&bundle.concat())]] {
            let w = wiring(&all);
            let of = |p: Point| w.wires.iter().position(|w| w.a == p || w.b == p).map(|k| w.net_of[k]).unwrap();
            let tops: Vec<usize> = (0..3).map(|k| of([30.0 + 15.0 * f64::from(k), 20.0])).collect();
            let ends: Vec<usize> = (0..3).map(|k| of([75.0 + 15.0 * f64::from(k), 100.0])).collect();
            // One question at a place.
            let asked: Vec<Point> = w.findings.iter().map(|f| f.at).collect();
            assert!(asked.iter().enumerate().all(|(k, p)| !asked[..k].contains(p)), "{asked:?}");
            assert!(tops == ends && tops.iter().collect::<HashSet<_>>().len() == 3, "{gap}: {tops:?} {ends:?}");
        }
    }
}

#[test]
fn ends_that_nearly_meet_a_line_are_joined_with_it() {
    let one = |lines: &[[Point; 2]]| {
        let single: Vec<Path> = lines.iter().map(|l| path(vec![Segment::Line(l[0], l[1])], [0; 3])).collect();
        let whole = [path(lines.iter().map(|l| Segment::Line(l[0], l[1])).collect(), [0; 3])];
        [wiring(&single), wiring(&whole)].iter().all(|w| w.net_of.iter().collect::<HashSet<_>>().len() == 1)
    };
    for off in [-0.14, -0.1, -0.04, 0.0, 0.04, 0.1, 0.14] {
        let branch = [[30.0, 10.0], [30.0, 40.0 + off]];
        // A line through, one in two parts, two branches of it, and a corner.
        assert!(one(&[[[10.0, 40.0], [60.0, 40.0]], branch]), "{off}");
        assert!(one(&[[[10.0, 40.0], [30.0, 40.0]], [[30.0, 40.0], [60.0, 40.0]], branch]), "{off}");
        assert!(one(&[[[10.0, 40.0], [60.0, 40.0]], branch, [[45.0, 40.0 + off], [45.0, 70.0]]]), "{off}");
        assert!(one(&[[[30.0, 40.0], [60.0, 40.0]], branch]), "{off}");
        // The parts of the line do not quite meet either.
        assert!(one(&[[[10.0, 40.0], [30.0, 40.0]], [[30.0 + off, 40.0], [60.0, 40.0]], [[30.0, 10.0], [30.0, 40.0]]]), "{off}");
    }
}

#[test]
fn lines_of_one_path_over_each_other_stay_apart_at_ends_of_their_own() {
    let line = |a: Point, b: Point| Segment::Line(a, b);
    let joined = |by: f64, more: &[Path]| {
        let w = wiring(&[&[path(vec![line([30.0, 10.0], [30.0, 40.0]), line([30.0, 40.0 - by], [30.0, 70.0])], [0; 3])][..], more].concat());
        let of = |p: Point| w.wires.iter().position(|w| w.a == p || w.b == p).map(|k| w.net_of[k]).unwrap();
        of([30.0, 10.0]) == of([30.0, 70.0])
    };
    let tip = |y: f64, back: f64| path(vec![line([30.0, y], [29.1, y + back]), line([30.0, y], [30.9, y + back])], [0; 3]);
    let round = |y: f64| path(vec![Segment::Circle { c: [30.0, y], r: 0.6 }], [0; 3]);
    for by in [1.0, 3.0, 6.0] {
        assert!(!joined(by, &[tip(40.0, -1.6), tip(40.0 - by, 1.6)]) && !joined(by, &[round(40.6), round(39.4 - by)]));
        assert!(joined(by, &[]) && joined(by, &[tip(40.0, -1.6)]));
    }
}

#[test]
fn conductors_between_the_boxes_of_two_symbols_are_no_row_of_cells() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    // Two boxes, four conductors from the one to the other, and lines that close the space between them.
    let rows = |symbols: bool, second: bool| {
        let mut all: Vec<Path> = vec![line([10.0, 30.0], [60.0, 30.0]), line([10.0, 60.0], [60.0, 60.0])];
        all.extend([10.0, 60.0].map(|x| line([x, 30.0], [x, 60.0])));
        for (y, box_there) in [(20.0, true), (70.0, second)] {
            if box_there {
                let (top, bottom) = if y < 30.0 { (y, 30.0) } else { (60.0, y) };
                all.extend([line([10.0, y], [60.0, y]), line([10.0, top], [10.0, bottom]), line([60.0, top], [60.0, bottom])]);
            }
        }
        let own = all.len();
        all.extend([20.0, 30.0, 40.0, 50.0].map(|x| line([x, 30.0], [x, 60.0])));
        let pieces = candidates(&all.iter().enumerate().collect::<Vec<_>>()).0;
        rows_of_cells(&pieces, |p| !symbols || p.paths[0] >= own, |_| false).len()
    };
    assert_eq!((rows(true, true), rows(true, false), rows(false, true)), (0, 1, 1));
}

#[test]
fn rails_closed_by_the_form_alone_are_no_row_of_cells() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let all: Vec<Path> = [[[10.0, 10.0], [10.0, 90.0]], [[90.0, 10.0], [90.0, 90.0]], [[10.0, 30.0], [90.0, 30.0]], [[10.0, 40.0], [90.0, 40.0]]].into_iter().map(|l| line(l[0], l[1])).chain([30.0, 40.0, 50.0, 60.0].map(|x| line([x, 30.0], [x, 40.0]))).collect();
    let pieces = candidates(&all.iter().enumerate().collect::<Vec<_>>()).0;
    let rows = |form: usize| rows_of_cells(&pieces, |_| true, |p| p.paths[0] < form).len();
    assert_eq!((rows(2), rows(1), rows(0)), (0, 1, 1));
}

#[test]
fn the_box_of_a_contact_may_be_drawn_as_one_rectangle() {
    let nets = |boxed: bool| {
        let mut all = vec![path(vec![Segment::Line([30.0, 20.0], [45.0, 20.0])], [0; 3]), path(vec![Segment::Line([29.96, 5.0], [29.96, 40.0])], [0; 3])];
        all.extend(boxed.then(|| path(vec![Segment::Rect([29.1, 19.85], [30.0, 20.15])], [0; 3])));
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        recognise(&paths, &[], &BTreeSet::from([250]), &HashSet::from([2])).net_of.iter().collect::<HashSet<_>>().len()
    };
    assert_eq!((nets(true), nets(false)), (2, 1));
}

#[test]
fn a_protective_conductor_with_fine_dots_goes_on_through_joints_and_short_sections() {
    // Dashes of 2.25 mm, dots of 0.25 mm and gaps of 0.75 mm: a rail with a joint in a longer piece, a branch down with a
    // leg at its end, and a section between two symbols.
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let sheet = |names: &[Point], dot: f64| {
        let mut all = Vec::new();
        let mut rail = |from: f64, n: usize| (0..n).for_each(|k| {
            let x = from + 4.0 * k as f64;
            all.extend([line([x, 10.0], [x + 2.25, 10.0]), line([x + 3.0, 10.0], [x + 3.25, 10.0])]);
        });
        rail(10.0, 5);
        rail(36.5, 5);
        all.push(line([35.5, 10.0], [35.75, 10.0]));
        all.extend([line([30.0, 10.0], [31.25, 10.0]), line([31.25, 10.0], [32.5, 10.0]), line([32.5, 10.0], [34.75, 10.0]), line([32.5, 10.0], [32.5, 11.25]), line([32.5, 11.25], [32.5, 13.5]), line([32.5, 14.25], [32.5, 14.5]), line([32.5, 15.25], [32.5, 17.0])]);
        all.extend([line([32.5, 30.0], [32.5, 34.0]), line([32.5, 34.75], [32.5, 34.75 + dot]), line([32.5, 35.75], [32.5, 38.75])]);
        // What tells the width of conductors.
        all.extend([line([5.0, 60.0], [60.0, 60.0]), line([5.0, 60.0], [5.0, 80.0]), line([60.0, 60.0], [60.0, 80.0])]);
        let texts: Vec<Text> = names.iter().map(|at| Text { text: "PE".into(), at: *at, size: 2.5, width: 4.0, sure: true, ..Text::default() }).collect();
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let w = with_joints(&paths, &texts, &BTreeSet::from([250]), &HashSet::new(), &[[32.5, 10.0]]);
        let of = |p: Point| w.wires.iter().position(|l| crate::labels::from_line(p, l.a, l.b) <= TOUCH).map(|k| w.net_of[k]);
        (of([11.0, 10.0]).is_some() && of([11.0, 10.0]) == of([53.0, 10.0]) && of([11.0, 10.0]) == of([32.5, 16.5]), of([32.5, 31.0]).is_some() && of([32.5, 31.0]) == of([32.5, 38.0]))
    };
    let (rail, section) = ([14.0, 9.0], [33.5, 33.0]);
    assert_eq!(sheet(&[rail, section], 0.25), (true, true));
    // Only what has the name or is joined to it, and only with the same dot.
    assert_eq!(sheet(&[rail], 0.25), (true, false));
    assert_eq!(sheet(&[rail, section], 0.39), (true, false));
    assert_eq!(sheet(&[], 0.25), (false, false));
}

#[test]
fn a_protective_conductor_ends_at_the_leg_behind_its_last_dot() {
    // The last dot, a gap and the leg of a symbol, which is no conductor; or the last dot right at the leg.
    for gap in [0.75, 0.0] {
        let mut lines: Vec<(f64, f64)> = (0..4).flat_map(|k| [10.0 + 4.0 * f64::from(k), 13.0 + 4.0 * f64::from(k)]).enumerate().map(|(k, x)| if k % 2 == 0 { (x, x + 2.25) } else { (x, x + 0.25) }).collect();
        lines.push((25.25 + gap, 27.0 + gap));
        let all = row(&lines);
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        let name = Text { text: "PE".into(), at: [12.0, 9.0], size: 2.5, width: 4.0, sure: true, ..Text::default() };
        let w = recognise(&paths, &[name], &BTreeSet::from([250]), &HashSet::from([8, 10]));
        let level: Vec<(f64, f64)> = w.wires.iter().filter(|w| w.a[1] == w.b[1]).map(|w| (w.a[0], w.b[0])).collect();
        assert_eq!(level, [(10.0, 25.25 + gap)], "{gap}");
    }
}

#[test]
fn a_branch_from_a_dashed_rail_is_joined_where_the_document_draws_a_joint() {
    let mut rail = path(vec![Segment::Line([10.0, 10.0], [60.0, 10.0])], [0; 3]);
    rail.stroke.iter_mut().for_each(|s| s.dash = vec![3.0, 1.0]);
    let all = [rail, path(vec![Segment::Line([30.0, 10.0], [30.0, 40.0])], [0; 3])];
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let nets = |joints: &[Point]| with_joints(&paths, &[], &BTreeSet::from([250]), &HashSet::new(), joints).nets.len();
    assert_eq!(nets(&[]), 2);
    assert_eq!(nets(&[[30.0, 10.0]]), 1);
}

/// Four cores from y = 40 to 58 at a line, the cable right in line with the second one from y = 15, drawn with it as one line or
/// not. How many nets the cores are in, how often a bundle is told of, and whether the second core ends at the cable.
fn in_line(names: [&str; 4], tag: bool, one: bool, width: f64) -> (usize, usize, bool) {
    let line = |a: Point, b: Point, width: f64| Path { stroke: Some(Stroke { color: [0; 3], width, dash: Vec::new() }), ..path(vec![Segment::Line(a, b)], [0; 3]) };
    let text = |s: &str, at: Point| Text { text: s.to_string(), at, width: 2.0, size: 1.5, sure: true, ..Text::default() };
    let at = |k: usize| 20.0 + 10.0 * k as f64;
    let mut all: Vec<Path> = [0, 2, 3].map(|k| line([at(k), 40.0], [at(k), 58.0], 0.25)).to_vec();
    all.push(line([20.0, 40.0], [50.0, 40.0], 0.25));
    if one {
        all.push(line([30.0, 15.0], [30.0, 58.0], 0.25));
    } else {
        all.extend([line([30.0, 15.0], [30.0, 40.0], width), line([30.0, 40.0], [30.0, 58.0], 0.25)]);
    }
    let mut texts: Vec<Text> = names.iter().enumerate().map(|(k, n)| text(n, [at(k) + 0.7, 50.0])).collect();
    if tag {
        all.push(line([28.0, 28.0], [32.0, 28.0], 0.25));
        texts.push(text("-W5", [32.5, 28.0]));
    }
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let w = with_joints(&paths, &texts, &BTreeSet::from([250, 700]), &HashSet::new(), &[]);
    let net = |p: Point| w.wires.iter().position(|l| crate::labels::from_line(p, l.a, l.b) < 0.1).map(|k| w.net_of[k]).unwrap();
    let cores = [0, 1, 2, 3].map(|k| net([at(k), 49.0]));
    let told = w.findings.iter().filter(|f| f.doubt == Doubt::Bundle).count();
    (cores.iter().collect::<HashSet<_>>().len(), told, cores[1] != net([30.0, 20.0]))
}

#[test]
fn a_core_in_line_with_its_cable_is_no_part_of_it() {
    let (colours, lamps) = (["BN", "BK", "GY", "BU"], ["RD", "BU", "WH", "GN"]);
    for one in [false, true] {
        for width in [0.25, 0.7] {
            assert_eq!(in_line(colours, false, one, width), (4, 1, true), "{one} {width}");
            assert_eq!(in_line(lamps, true, one, width), (4, 1, true), "{one} {width}");
        }
        // Nothing shows a cable: two lines that cross without a dot.
        assert_eq!(in_line(lamps, false, one, 0.25), (2, 0, false));
        assert_eq!(in_line(["L1", "L2", "L3", "N"], true, one, 0.25), (2, 0, false));
    }
}

#[test]
fn thousands_of_lines_over_each_other_are_read_in_time() {
    let line = |x: f64, y: f64| Segment::Line([x, y], [x + 2.5, y]);
    // 50 rows of 200 lines, each row a path of its own and each line half a millimetre over the next one, and 40,000 circles.
    let mut all: Vec<Path> = (0..50).map(|r| path((0..200).map(|k| line(10.0 + f64::from(k) * 2.0, 10.0 + f64::from(r) * 3.0)).collect(), [0; 3])).collect();
    all.extend((0..40_000).map(|k| path(vec![Segment::Circle { c: [10.0 + f64::from(k % 200) * 2.0, 200.0 + f64::from(k / 200)], r: 0.3 }], [0; 3])));
    let started = std::time::Instant::now();
    wiring(&all);
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(2)), "{:?}", started.elapsed());
}

#[test]
fn thousands_of_boxes_and_conductors_are_told_apart_in_time() {
    // 80 rows of 75 symbols, each a box, and a conductor beside each.
    let places = || (0..6000).map(|k| [10.0 + f64::from(k % 75) * 5.0, 10.0 + f64::from(k / 75) * 5.0]);
    let side = |a: Point, b: Point| Segment::Line(a, b);
    let mut all: Vec<Path> = places().map(|[x, y]| path(vec![side([x, y], [x + 3.0, y]), side([x + 3.0, y], [x + 3.0, y + 3.0]), side([x + 3.0, y + 3.0], [x, y + 3.0]), side([x, y + 3.0], [x, y])], [0; 3])).collect();
    all.extend(places().map(|[x, y]| path(vec![side([x + 4.0, y], [x + 4.0, y + 3.0])], [0; 3])));
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let started = std::time::Instant::now();
    assert_eq!(recognise(&paths, &[], &BTreeSet::from([250]), &(0..6000).collect()).wires.len(), 6000);
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(4)), "{:?}", started.elapsed());
}

#[test]
fn thousands_of_short_lines_in_a_heap_are_read_in_time() {
    // As a logo is drawn by a plotter: as many level as upright strokes, at places without an order.
    let mut seed = 1_u32;
    let mut at = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        10.0 + f64::from(seed >> 16) / 65_536.0 * 20.0
    };
    let all: Vec<Path> = (0..2500).map(|_| [at(), at()]).flat_map(|[x, y]| [[x + 1.8, y], [x, y + 1.8]].map(|b| path(vec![Segment::Line([x, y], b)], [0; 3]))).collect();
    let started = std::time::Instant::now();
    wiring(&all);
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(8)), "{:?}", started.elapsed());
}

#[test]
fn a_logo_of_thousands_of_strokes_is_read_in_time() {
    // Level and upright strokes of 0.4 to 1 mm in a square of 9 mm, as real plans have them in the title block.
    let mut seed = 1_u32;
    let mut next = |most: f64| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(seed >> 16) / 65_536.0 * most
    };
    let all: Vec<Path> = (0..6000).map(|k| (k % 2 == 0, 10.0 + next(9.0), 10.0 + next(9.0), 0.4 + next(0.6))).map(|(level, x, y, l)| path(vec![Segment::Line([x, y], if level { [x + l, y] } else { [x, y + l] })], [0; 3])).collect();
    let started = std::time::Instant::now();
    wiring(&all);
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_secs(12)), "{:?}", started.elapsed());
}

/// A rectangle with this many level and upright lines from side to side, the sides of which are wider: how many wires are read.
fn ruled(level: usize, upright: usize, more: &[Path]) -> usize {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let wide = Path { stroke: Some(Stroke { color: [0; 3], width: 0.7, dash: Vec::new() }), ..path(vec![Segment::Rect([20.0, 20.0], [120.0, 100.0])], [0; 3]) };
    let head = Path { stroke: None, fill: Some([200; 3]), ..path(vec![Segment::Rect([20.0, 20.0], [120.0, 20.0 + 80.0 / (level + 1) as f64])], [0; 3]) };
    let mut all = vec![wide, head];
    all.extend((1..=level).map(|k| 20.0 + 80.0 * k as f64 / (level + 1) as f64).map(|y| line([20.0, y], [120.0, y])));
    all.extend((1..=upright).map(|k| 20.0 + 100.0 * k as f64 / (upright + 1) as f64).map(|x| line([x, 20.0], [x, 100.0])));
    all.extend(more.iter().cloned());
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    with_joints(&paths, &[], &BTreeSet::from([250, 350]), &HashSet::from([0, 1]), &[]).wires.len()
}

#[test]
fn the_lines_of_a_table_in_one_rectangle_are_no_conductors() {
    assert_eq!((ruled(5, 3, &[]), ruled(2, 4, &[])), (0, 0));
    // Lines one way only, few, a dot on one of them, and a conductor that leads on from the rectangle.
    assert!(ruled(6, 0, &[]) > 0 && ruled(6, 1, &[]) > 0 && ruled(2, 2, &[]) > 0);
    let dot = Path { segments: vec![Segment::Circle { c: [45.0, 60.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() };
    assert!(ruled(3, 3, &[dot]) > 0);
    assert!(ruled(3, 3, &[path(vec![Segment::Line([70.0, 100.0], [70.0, 150.0])], [0; 3])]) > 0);
}

/// Six level conductors with these numbers over them that end at the left side of a box 60 high, drawn in pieces from one to the
/// next. How many nets the conductors are.
fn plug(numbers: &[&str; 6], dot: bool) -> usize {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let at = |k: usize| 30.0 + 10.0 * k as f64;
    let mut all: Vec<Path> = (0..6).map(|k| line([20.0, at(k)], [60.0, at(k)])).collect();
    let edges: Vec<f64> = [25.0].into_iter().chain((0..6).map(at)).chain([85.0]).collect();
    all.extend([60.0, 75.0].iter().flat_map(|x| edges.windows(2).map(|w| line([*x, w[0]], [*x, w[1]]))));
    all.extend([25.0, 85.0].map(|y| line([60.0, y], [75.0, y])));
    if dot {
        all.push(Path { segments: vec![Segment::Circle { c: [60.0, 50.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() });
    }
    // The numbers stand in the box too.
    let texts: Vec<Text> = [40.0, 60.5].iter().flat_map(|x| (0..6).map(|k| Text { text: numbers[k].into(), at: [*x, at(k) - 0.5], width: 1.2, size: 1.9, sure: true, ..Text::default() })).collect();
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let w = with_joints(&paths, &texts, &BTreeSet::from([250, 350]), &HashSet::new(), &[]);
    (0..w.wires.len()).filter(|k| w.wires[*k].a[0] == 20.0).map(|k| w.net_of[k]).collect::<HashSet<_>>().len()
}

#[test]
fn a_long_box_where_numbered_conductors_end_does_not_join_them() {
    assert_eq!(plug(&["1", "2", "3", "4", "5", "6"], false), 6);
    // Conductors that go round without numbers, with the same ones, and with a dot.
    assert_eq!((plug(&["", "", "", "", "", ""], false), plug(&["7", "7", "7", "7", "7", "7"], false), plug(&["1", "2", "3", "4", "5", "6"], true)), (1, 1, 1));
}

/// Two cores down at x = 30 and 34 that change places between y = 30 and 34, with `more`: in how many nets they are, and
/// whether each begins on one side and ends on the other.
fn twist(below: f64, more: Vec<Path>) -> (usize, bool) {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let mut all = vec![line([30.0, 10.0], [30.0, 30.0]), line([34.0, 10.0], [34.0, 30.0]), line([30.0, 34.0], [30.0, below]), line([34.0, 34.0], [34.0, 60.0])];
    all.extend([line([30.0, 30.0], [34.0, 34.0]), line([34.0, 30.0], [30.0, 34.0])]);
    all.extend(more);
    let w = wiring(&all);
    let net = |p: Point| w.wires.iter().position(|l| l.a == p || l.b == p).map(|k| w.net_of[k]);
    let ends = [[30.0, 10.0], [34.0, 10.0], [30.0, below], [34.0, 60.0]].map(|p| net(p).unwrap());
    (w.nets.len(), ends[0] == ends[3] && ends[1] == ends[2] && ends[0] != ends[1])
}

#[test]
fn the_cores_of_a_twisted_pair_go_on_in_each_other() {
    assert_eq!(twist(60.0, Vec::new()), (2, true));
    // The shield of the cable ends beside them.
    assert!(twist(60.0, vec![path(vec![Segment::Line([20.0, 35.0], [32.0, 35.0])], [0; 3])]).1);
    // The lamp: a circle around the cross. A dot on it.
    for r in [2.0 * 2f64.sqrt(), 0.5] {
        assert!(!twist(60.0, vec![path(vec![Segment::Circle { c: [32.0, 32.0], r }], [0; 3])]).1, "{r}");
    }
    // A conductor that comes to one of its ends from the side.
    assert!(!twist(60.0, vec![path(vec![Segment::Line([30.0, 34.0], [20.0, 34.0])], [0; 3])]).1);
    // One that is missing: the strokes end at three conductors.
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let w = wiring(&[line([30.0, 10.0], [30.0, 30.0]), line([34.0, 10.0], [34.0, 30.0]), line([30.0, 34.0], [30.0, 60.0]), line([30.0, 30.0], [34.0, 34.0]), line([34.0, 30.0], [30.0, 34.0])]);
    assert_eq!(w.nets.len(), 3);
}

/// A line from x = 30 to 70 that conductors from below, at x = 30, 50 and 70, run into; the middle one goes on through it
/// to y = 10, with a slant to both sides at the line. `names` beside the three, and with `mark` the sign of a cable across what
/// leads on, `again` the same lines once more at their lower ends. In how many nets the three are, and how often a cable is told of.
fn gathering(names: [&str; 3], trunk: &str, mark: &str, again: bool) -> (usize, usize) {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let text = |s: &str, at: Point| Text { text: s.to_string(), at, width: 2.0, size: 1.5, sure: true, ..Text::default() };
    let at = [30.0, 50.0, 70.0];
    // A terminal in each: the lower parts are conductors of their own.
    let mut all: Vec<Path> = at.iter().map(|x| line([*x, if *x == 50.0 { 10.0 } else { 40.0 }], [*x, 60.0])).collect();
    all.push(line([30.0, 40.0], [70.0, 40.0]));
    let mut joints = vec![[50.0, 40.0]; 2];
    if again {
        all.extend(at.iter().map(|x| line([*x, 64.0], [*x, if *x == 50.0 { 120.0 } else { 84.0 }])));
        all.push(line([30.0, 84.0], [70.0, 84.0]));
        joints.extend([[50.0, 84.0]; 2]);
    }
    let mut texts: Vec<Text> = names.iter().zip(at).filter(|n| !n.0.is_empty()).map(|(n, x)| text(n, [x + 0.7, 50.0])).collect();
    texts.extend((!trunk.is_empty()).then(|| text(trunk, [50.7, 32.0])));
    if !mark.is_empty() {
        all.push(line([47.0, 20.0], [53.0, 20.0]));
        texts.push(text(mark, [53.5, 20.0]));
    }
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let w = with_joints(&paths, &texts, &BTreeSet::from([250]), &HashSet::new(), &joints);
    let net = |p: Point| w.wires.iter().position(|l| l.a == p || l.b == p).map(|k| w.net_of[k]).unwrap();
    let nets: HashSet<usize> = at.iter().map(|x| net([*x, 60.0])).collect();
    (nets.len(), w.findings.iter().filter(|f| f.doubt == Doubt::Bundle).count())
}

#[test]
fn slants_to_both_sides_join_a_conductor_with_its_branches() {
    let joined = (1, 0);
    assert_eq!(gathering(["", "", ""], "", "", false), joined);
    // All of one name, one named alone, and the core of a cable that is named on the cable.
    assert_eq!(gathering(["BK", "BK", "BK"], "", "", false), joined);
    assert_eq!(gathering(["", "BK", ""], "", "", false), joined);
    assert_eq!(gathering(["", "", ""], "BK", "-W5", false), joined);
}

#[test]
fn slants_that_gather_the_cores_of_a_cable_into_one_line_join_none() {
    let apart = (3, 1);
    // By their colours, their numbers, the sign of the cable, and the same cores at the other end.
    assert_eq!(gathering(["WHOG", "OG", "BN"], "", "", false), apart);
    assert_eq!(gathering(["WHOG", "", "BN"], "", "", false), apart);
    assert_eq!(gathering(["1", "2", "3"], "", "", false), apart);
    assert_eq!(gathering(["", "", ""], "", "-W5", false), apart);
    assert_eq!(gathering(["", "", ""], "", "", true), (3, 2));
}

#[test]
fn slants_to_both_sides_of_a_rail_do_not_join_conductors_of_different_names() {
    // The line goes on to both sides with other conductors at it.
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let text = |s: &str, x: f64| Text { text: s.to_string(), at: [x + 0.7, 50.0], width: 2.0, size: 1.5, sure: true, ..Text::default() };
    let all = [line([10.0, 40.0], [90.0, 40.0]), line([30.0, 40.0], [30.0, 60.0]), line([50.0, 10.0], [50.0, 60.0])];
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let nets = |names: [&str; 2]| with_joints(&paths, &[text(names[0], 30.0), text(names[1], 50.0)], &BTreeSet::from([250]), &HashSet::new(), &[[50.0, 40.0]; 2]).nets.len();
    assert_eq!((nets(["BK", "BK"]), nets(["BK", "BU"])), (1, 2));
}

#[test]
fn a_cross_with_four_names_at_its_ends_is_a_switch_and_no_twisted_pair() {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let nets = |names: [&str; 4]| {
        let all = [line([30.0, 10.0], [30.0, 30.0]), line([34.0, 10.0], [34.0, 30.0]), line([30.0, 34.0], [30.0, 60.0]), line([34.0, 34.0], [34.0, 60.0]), line([30.0, 30.0], [34.0, 34.0]), line([34.0, 30.0], [30.0, 34.0])];
        let at = [[30.4, 29.5], [34.4, 29.5], [30.4, 36.5], [34.4, 36.5]];
        let texts: Vec<Text> = names.iter().zip(at).filter(|n| !n.0.is_empty()).map(|(n, at)| Text { text: n.to_string(), at, width: 1.2 * n.len() as f64, size: 2.0, sure: true, ..Text::default() }).collect();
        let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
        recognise(&paths, &texts, &BTreeSet::from([250]), &HashSet::new()).nets.len()
    };
    assert_eq!(nets(["1", "2", "3", "4"]), 4);
    // The cores by their colours, and with fewer names.
    for names in [["WH", "BN", "BN", "WH"], ["1", "2", "", ""], [""; 4]] {
        assert_eq!(nets(names), 2, "{names:?}");
    }
}

#[test]
fn a_dot_of_a_conductor_across_a_cable_joins_this_conductor() {
    // It crosses the cable below its corner, and both its ends come to y = 60 as the cores do, one of them by a way around.
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let dot = Path { segments: vec![Segment::Circle { c: [15.0, 80.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), ..Path::default() };
    let ends = [line([5.0, 80.0], [5.0, 60.0]), line([30.0, 80.0], [30.0, 100.0]), line([30.0, 100.0], [36.0, 100.0]), line([36.0, 100.0], [36.0, 60.0]), dot];
    let crossed = |across: &[Path]| numbered(&["1", "2", "3", "4", "5"], "7G 1.5", &[across, &ends[..]].concat(), &[]);
    assert_eq!(crossed(&[line([5.0, 80.0], [30.0, 80.0])]), (6, 1));
    // Two lines that meet there may be two cores.
    assert_eq!(crossed(&[line([5.0, 80.0], [15.0, 80.0]), line([30.0, 80.0], [15.0, 80.0])]), (7, 1));
}

/// A conductor down x = 30 from y = 10 to `end`, half circles to its left from y = 30 on and a lead to the right at the first
/// and the last end of them. How many nets the conductor and its leads are.
fn transformer(half_circles: usize, end: f64, more: &[Path], joints: &[Point]) -> usize {
    let line = |a: Point, b: Point| path(vec![Segment::Line(a, b)], [0; 3]);
    let to = 30.0 + 2.5 * half_circles as f64;
    let mut all = vec![line([30.0, 10.0], [30.0, end]), line([30.0, 30.0], [60.0, 30.0]), line([30.0, to], [60.0, to])];
    all.extend((0..half_circles).map(|k| 30.0 + 2.5 * k as f64).map(|y| path(vec![Segment::Arc { c: [30.0, y + 1.25], a: [30.0, y + 2.5], b: [30.0, y], r: 1.25, start: 90.0, end: 270.0 }], [0; 3])));
    all.extend(more.iter().cloned());
    let paths: Vec<(usize, &Path)> = all.iter().enumerate().collect();
    let w = with_joints(&paths, &[], &BTreeSet::from([250, 350]), &HashSet::new(), joints);
    (0..w.wires.len()).filter(|k| w.wires[*k].paths.iter().any(|p| *p < 3)).map(|k| w.net_of[k]).collect::<HashSet<_>>().len()
}

#[test]
fn the_leads_of_a_current_transformer_are_apart_from_the_conductor_through_it() {
    assert_eq!((transformer(2, 70.0, &[], &[]), transformer(3, 70.0, &[], &[])), (3, 3));
    // The last half circle as two quarters.
    let quarter = |a: Point, b: Point, start: f64| Segment::Arc { c: [30.0, 33.75], a, b, r: 1.25, start, end: start + 90.0 };
    let two = path(vec![quarter([28.75, 33.75], [30.0, 32.5], 180.0), quarter([30.0, 35.0], [28.75, 33.75], 90.0)], [0; 3]);
    let lead = path(vec![Segment::Line([30.0, 35.0], [60.0, 35.0])], [0; 3]);
    let line = path(vec![Segment::Line([30.0, 10.0], [30.0, 70.0])], [0; 3]);
    let first = path(vec![Segment::Arc { c: [30.0, 31.25], a: [30.0, 32.5], b: [30.0, 30.0], r: 1.25, start: 90.0, end: 270.0 }], [0; 3]);
    assert_eq!(wiring(&[line, lead, first, two]).nets.len(), 2);
}

#[test]
fn conductors_that_branch_beside_half_circles_are_joined() {
    // Half circles to the side of the leads, none, one alone, and a conductor that ends at the winding: its lead.
    let right = |y: f64| path(vec![Segment::Arc { c: [30.0, y + 1.25], a: [30.0, y], b: [30.0, y + 2.5], r: 1.25, start: 270.0, end: 450.0 }], [0; 3]);
    assert_eq!(transformer(0, 70.0, &[right(30.0), right(32.5)], &[]), 1);
    assert_eq!((transformer(0, 70.0, &[], &[]), transformer(1, 70.0, &[], &[]), transformer(2, 35.0, &[], &[])), (1, 1, 1));
    // A joint drawn on purpose at one of both.
    assert_eq!(transformer(2, 70.0, &[], &[[30.0, 30.0]]), 2);
}
