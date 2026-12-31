use super::*;
use crate::page::Stroke;

fn line(z: usize, a: Point, b: Point) -> Path {
    Path { segments: vec![Segment::Line(a, b)], stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), z, ..Path::default() }
}

fn ring(apart: usize) -> Page {
    let c = [[10.0, 10.0], [40.0, 10.0], [40.0, 30.0], [10.0, 30.0]];
    Page { paths: (0..4).map(|k| line(k * apart, c[k], c[(k + 1) % 4])).collect(), ..Page::default() }
}

#[test]
fn four_lines_around_make_a_box() {
    for apart in [1, 50] {
        let mut page = ring(apart);
        join_boxes(&mut page);
        assert_eq!((page.paths.len(), page.paths[0].segments.len()), (1, 4));
    }
}

#[test]
fn a_ring_of_conductors_is_no_box() {
    let mut page = ring(50);
    page.paths.push(Path { segments: vec![Segment::Circle { c: [20.0, 10.0], r: 0.5 }], fill: Some(Default::default()), z: 300, ..Path::default() });
    join_boxes(&mut page);
    assert_eq!(page.paths.len(), 5);
}

#[test]
fn a_slant_at_a_joint_becomes_its_corner() {
    // A conductor down from a rail, its first piece drawn a second time beside the slant.
    let mut page = Page { paths: vec![line(0, [10.0, 10.0], [60.0, 10.0]), line(1, [30.0, 11.4], [30.0, 40.0]), line(2, [30.0, 11.4], [31.4, 10.0])], ..Page::default() };
    join_nodes(&mut page);
    let lines: Vec<Stretch> = page.paths.iter().flat_map(all_stretches).collect();
    assert!(lines.iter().all(|(a, b)| (a[0] - b[0]).abs() < 0.01 || (a[1] - b[1]).abs() < 0.01), "{lines:?}");
    assert!(lines.iter().any(|(a, b)| dist(*a, [30.0, 10.0]).min(dist(*b, [30.0, 10.0])) < 0.01), "{lines:?}");
}

#[test]
fn a_conductor_that_goes_on_from_the_leg_of_a_contact_is_no_part_of_it() {
    let contact = Path { segments: vec![Segment::Line([50.0, 55.0], [47.5, 50.0]), Segment::Line([50.0, 55.0], [50.0, 58.0]), Segment::Line([50.0, 50.5], [50.0, 48.0])], ..line(0, [0.0; 2], [0.0; 2]) };
    assert!(goes_on(&contact, &line(1, [50.0, 48.0], [50.0, 44.0])));
    assert!(!goes_on(&contact, &line(1, [50.0, 48.0], [56.0, 48.0])));
    assert!(!goes_on(&contact, &line(1, [47.5, 50.0], [47.5, 44.0])));
}

#[test]
fn a_conductor_ends_at_the_slanted_line_of_a_motor() {
    let motor = Path { segments: vec![Segment::Circle { c: [50.0, 50.0], r: 5.0 }, Segment::Line([46.5, 46.5], [44.0, 44.0])], ..line(0, [0.0; 2], [0.0; 2]) };
    assert!(meets_slant([44.0, 44.0], Dir::Up, &motor));
    assert!(!meets_slant([44.0, 44.0], Dir::Down, &motor));
    assert!(!meets_slant([46.5, 46.5], Dir::Up, &motor));
}

#[test]
fn a_slanted_line_is_looked_up_along_itself_alone() {
    let (a, b) = ([0.0, 0.0], [400.0, 300.0]);
    let cells = Cells::new([(a, b)].into_iter());
    // Not the 30 000 squares of its extent.
    assert!((200..2000).contains(&cells.by.len()), "{}", cells.by.len());
    for k in 0..=1000 {
        let t = f64::from(k) / 1000.0;
        assert_eq!(cells.at([a[0] + t * b[0], a[1] + t * b[1]]).collect::<Vec<_>>(), [0]);
    }
    assert_eq!(cells.at([300.0, 50.0]).count(), 0);
}

#[test]
fn a_line_of_any_length_takes_no_room() {
    let cells = Cells::new([([0.0, 0.0], [4e7, 3e7]), ([0.0, 0.0], [1e300, 1e299]), ([5.0, 5.0], [9.0, 8.0])].into_iter());
    assert!(cells.by.len() < 100);
    // It is still found, at both ends and everywhere between.
    assert_eq!(cells.at([4e7, 3e7]).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(cells.at([7.0, 6.5]).collect::<Vec<_>>(), [2, 0, 1]);
}

#[test]
fn a_line_through_a_long_fuse_does_not_bridge_it() {
    // The body and the line of the fuse, conductors on both sides and as many others as make a width of conductors.
    let c = [[28.9, 27.3], [31.1, 27.3], [31.1, 32.7], [28.9, 32.7]];
    let mut paths = vec![line(0, [30.0, 24.7], [30.0, 35.3]), Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(1, c[0], c[1]) }];
    paths.extend([line(20, [30.0, 5.0], [30.0, 24.7]), line(40, [30.0, 35.3], [30.0, 60.0])]);
    paths.extend((0..4).map(|k| line(60 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let net = |y: f64| d.wiring.wires.iter().position(|l| l.a[0] == 30.0 && l.a[1].min(l.b[1]) <= y && y <= l.a[1].max(l.b[1])).map(|k| d.wiring.net_of[k]).unwrap();
    assert_ne!(net(10.0), net(50.0));
    assert!(d.groups.iter().any(|g| g.pins.len() == 2));
}

#[test]
fn a_fuse_right_at_a_terminal_is_connected_with_it() {
    // The terminal takes the place of the conductor below the fuse.
    let c = [[28.9, 27.3], [31.1, 27.3], [31.1, 32.7], [28.9, 32.7]];
    let mut paths = vec![line(0, [30.0, 24.7], [30.0, 35.3]), Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(1, c[0], c[1]) }];
    paths.push(Path { segments: vec![Segment::Circle { c: [30.0, 36.0], r: 0.6 }], ..line(200, c[0], c[0]) });
    paths.extend([line(20, [30.0, 5.0], [30.0, 24.7]), line(40, [30.0, 36.6], [30.0, 60.0])]);
    paths.extend((0..4).map(|k| line(60 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    part_fuses(&mut page);
    let d = recognise(&page);
    let nets = |at: Point| d.groups.iter().find(|g| holds(g.frame, at, 0.1)).unwrap().pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect::<BTreeSet<_>>();
    let (fuse, terminal) = (nets([30.0, 30.0]), nets([30.0, 36.0]));
    assert_eq!((fuse.len(), terminal.len(), fuse.intersection(&terminal).count()), (2, 2, 1));
}

/// A body from 27.3 to 32.7 with a line through it.
fn fuse(half: f64, from: f64, to: f64) -> Vec<Path> {
    let c = [[30.0 - half, 27.3], [30.0 + half, 27.3], [30.0 + half, 32.7], [30.0 - half, 32.7]];
    vec![Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) }, line(1, [30.0, from], [30.0, to])]
}

#[test]
fn a_short_leg_right_at_a_terminal_becomes_a_conductor() {
    // Half of the leg would be too short for a net.
    let circle = |y: f64, z: usize| Path { segments: vec![Segment::Circle { c: [30.0, y], r: 0.6 }], ..line(z, [30.0, y], [30.0, y]) };
    let mut paths = fuse(1.1, 25.1, 34.9);
    paths.extend([circle(24.4, 100), circle(35.6, 200)]);
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    part_fuses(&mut page);
    let lines: Vec<Stretch> = page.paths.iter().filter_map(only_line).collect();
    assert_eq!(lines, [([30.0, 27.3], [30.0, 32.7]), ([30.0, 27.3], [30.0, 25.1]), ([30.0, 32.7], [30.0, 34.9])]);
}

#[test]
fn a_leg_with_a_conductor_a_little_after_it_stays_whole() {
    let mut paths = fuse(1.1, 25.1, 34.9);
    paths.extend([line(100, [30.0, 22.8], [30.0, 24.87]), line(200, [30.0, 35.13], [30.0, 37.2])]);
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    part_fuses(&mut page);
    assert_eq!((page.paths.len(), only_line(&page.paths[1])), (4, Some(([30.0, 25.1], [30.0, 34.9]))));
}

#[test]
fn a_line_through_a_nearly_square_knob_makes_no_conductor() {
    let mut paths = fuse(2.0, 25.1, 34.9);
    paths.push(line(100, [29.0, 25.1], [31.0, 25.1]));
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    part_fuses(&mut page);
    assert_eq!(page.paths.len(), 3);
}

#[test]
fn the_ground_of_a_number_on_a_conductor_is_no_fuse() {
    // The number of a conductor stands on an area without an outline, as long as the body of a fuse.
    let c = [[28.9, 27.3], [31.1, 27.3], [31.1, 32.7], [28.9, 32.7]];
    let ground = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), stroke: None, fill: Some([255; 3]), ..line(1, c[0], c[1]) };
    let mut paths = vec![line(0, [30.0, 24.7], [30.0, 35.3]), ground];
    // Something to connect at both ends, and as many others as make a width of conductors.
    paths.extend([24.7, 35.3].map(|y| Path { segments: vec![Segment::Circle { c: [30.0, y + if y < 30.0 { -0.6 } else { 0.6 }], r: 0.6 }], ..line(200 + y as usize * 10, c[0], c[0]) }));
    paths.extend((0..4).map(|k| line(60 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    // Conductors have corners.
    paths.push(line(160, [60.0, 5.0], [90.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    assert!(d.wiring.wires.iter().any(|w| w.paths.contains(&0)));
    assert!(d.groups.iter().all(|g| !g.paths.contains(&0)));
}

/// A filled winding from 27.3 to 32.7 with a leg at both ends, and one path of a conductor over it.
fn winding(half: f64, legs: bool, over: &[Point]) -> Page {
    let mut paths = vec![Path { fill: Some([0; 3]), ..fuse(half, 0.0, 0.0).remove(0) }];
    if legs {
        paths.extend([line(1, [30.0, 27.3], [30.0, 24.7]), line(2, [30.0, 32.7], [30.0, 35.3])]);
    }
    paths.push(Path { segments: over.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), ..line(100, over[0], over[1]) });
    paths.extend((0..4).map(|k| line(200 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    Page { width: 200.0, height: 100.0, paths, ..Page::default() }
}

#[test]
fn a_conductor_drawn_on_through_a_winding_does_not_bridge_it() {
    let over = [[10.0, 20.0], [30.0, 20.0], [30.0, 40.0], [50.0, 40.0]];
    for back in [false, true] {
        let mut way = over;
        if back {
            way.reverse();
        }
        let mut page = winding(1.1, true, &way);
        part_bridges(&mut page);
        let d = recognise(&page);
        let pins = &d.groups.iter().find(|g| holds(g.frame, [30.0, 30.0], 0.1)).unwrap().pins;
        let nets: BTreeSet<usize> = pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
        assert_eq!((pins.len(), nets.len()), (2, 2));
    }
}

#[test]
fn a_parted_conductor_is_not_joined_with_one_that_crosses_the_tip_of_the_leg() {
    // One more conductor ends at the lower leg, and another crosses right there.
    let mut page = winding(1.1, true, &[[10.0, 20.0], [30.0, 20.0], [30.0, 40.0], [50.0, 40.0]]);
    page.paths.push(Path { segments: vec![Segment::Line([30.0, 35.3], [30.0, 40.0]), Segment::Line([30.0, 40.0], [40.0, 40.0])], ..line(110, [30.0, 35.3], [30.0, 40.0]) });
    page.paths.push(line(120, [5.0, 35.3], [55.0, 35.3]));
    part_bridges(&mut page);
    let d = recognise(&page);
    assert_eq!(d.groups.iter().find(|g| holds(g.frame, [30.0, 30.0], 0.1)).unwrap().pins.len(), 2);
    let w = d.wiring;
    let nets = |inside: &dyn Fn(Point, Point) -> bool| w.wires.iter().enumerate().filter(|(_, l)| inside(l.a, l.b)).map(|(k, _)| w.net_of[k]).collect::<BTreeSet<_>>();
    let (across, above, below) = (nets(&|a, b| a[1] == 35.3 && b[1] == 35.3), nets(&|a, b| a[1].max(b[1]) < 26.0 && a[0].max(b[0]) < 31.0), nets(&|a, b| a[1].max(b[1]) == 40.0 && a[0].min(b[0]) == 30.0));
    assert_eq!((across.len(), above.len(), below.len()), (1, 1, 1));
    assert!(across != above && across != below && above != below);
}

#[test]
fn only_a_line_through_a_long_body_with_legs_is_parted() {
    let lines = |mut page: Page| {
        part_bridges(&mut page);
        page.paths.iter().find(|p| p.z == 100).unwrap().segments.iter().filter_map(is_line).collect::<Vec<_>>()
    };
    let through = ([30.0, 20.0], [30.0, 40.0]);
    assert_eq!(lines(winding(1.1, true, &[through.0, through.1])), [([30.0, 20.0], [30.0, 24.7]), ([30.0, 35.3], [30.0, 40.0])]);
    // No legs, as the ground of a number; a square terminal; a line beside the axis; one from tip to tip.
    for (half, legs, a, b) in [(1.1, false, through.0, through.1), (2.7, true, through.0, through.1), (1.1, true, [30.5, 20.0], [30.5, 40.0]), (1.1, true, [30.0, 24.7], [30.0, 35.3])] {
        assert_eq!(lines(winding(half, legs, &[a, b])), [(a, b)]);
    }
}

/// A line of dashes of 2 mm; one CAD program begins and ends it with a short one.
fn dashes(z: usize, k: usize, at: f64, from: f64, to: f64) -> Vec<Path> {
    let on = |v: f64| if k == 0 { [v, at] } else { [at, v] };
    let mut ends = vec![(from, from + 0.4)];
    while ends[ends.len() - 1].1 + 1.0 < to {
        let start = ends[ends.len() - 1].1 + 1.0;
        ends.push((start, (start + 2.0).min(to)));
    }
    ends.into_iter().enumerate().map(|(n, (a, b))| line(z + n, on(a), on(b))).collect()
}

const DASHED: Rect = [20.0, 20.0, 60.8, 51.8];

/// A box drawn dash by dash, what else there is and conductors away from it that tell their width.
fn dashed_box(others: Vec<Path>) -> Page {
    let [x0, y0, x1, y1] = DASHED;
    let mut paths: Vec<Path> = [dashes(0, 0, y0, x0, x1), dashes(20, 1, x1, y0, y1), dashes(40, 0, y1, x0, x1), dashes(60, 1, x0, y0, y1)].concat();
    paths.extend(others);
    paths.extend((0..5).map(|k| line(600 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(800, [100.0, 5.0], [140.0, 5.0]));
    Page { width: 200.0, height: 100.0, paths, ..Page::default() }
}

/// The number of paths the box is made of afterwards.
fn left_of_box(others: Vec<Path>) -> usize {
    let mut page = dashed_box(others);
    join_dashed_boxes(&mut page);
    page.paths.iter().filter(|p| p.z < 100).count()
}

/// A conductor up from the box, dash by dash, the first of them at its edge.
fn dashed_up(z: usize, x: f64) -> Vec<Path> {
    (0..5).map(|n| (20.0 - 3.0 * n as f64, n)).map(|(y, n)| line(z + n, [x, y], [x, y - 2.0])).collect()
}

#[test]
fn a_device_drawn_dash_by_dash_does_not_join_its_conductors() {
    let ends = [dashed_up(200, 30.0), dashed_up(300, 50.0), vec![line(400, [40.0, 51.8], [40.0, 70.0])]].concat();
    let mut page = dashed_box(ends);
    join_dashed_boxes(&mut page);
    let own: Vec<&Path> = page.paths.iter().filter(|p| p.z < 100).collect();
    assert_eq!((own.len(), own[0].segments.len(), own[0].stroke.as_ref().map(|s| s.dash.len())), (1, 4, Some(2)));
    let d = recognise(&page);
    let device = d.groups.iter().find(|g| within(DASHED, g.frame, 0.1) && within(g.frame, DASHED, 0.1)).unwrap();
    let nets: BTreeSet<usize> = device.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    assert_eq!((device.pins.len(), nets.len()), (3, 3));
}

#[test]
fn an_enclosure_conductors_lead_through_stays_as_it_is() {
    let sides = left_of_box(Vec::new());
    assert!(sides > 40);
    let ends = || vec![line(200, [30.0, 5.0], [30.0, 20.0]), line(300, [50.0, 5.0], [50.0, 20.0])];
    assert_eq!(left_of_box(ends()), 1);
    // One across the whole box, one to a part in it, and a dashed one with its gap at the edge.
    let through = [vec![line(400, [40.0, 5.0], [40.0, 70.0])], vec![line(400, [40.0, 5.0], [40.0, 30.0])], vec![line(400, [30.0, 20.8], [30.0, 22.8])]];
    for more in through {
        assert_eq!(left_of_box([ends(), more].concat()), sides);
    }
}

#[test]
fn a_dashed_ring_with_a_dot_or_open_is_no_device() {
    let sides = left_of_box(Vec::new());
    let ends = || vec![line(200, [30.0, 5.0], [30.0, 20.0]), line(300, [50.0, 5.0], [50.0, 20.0])];
    let dot = Path { segments: vec![Segment::Circle { c: [30.0, 20.0], r: 0.5 }], stroke: None, fill: Some(Default::default()), z: 500, ..Path::default() };
    assert_eq!(left_of_box([ends(), vec![dot]].concat()), sides);
    // The left side ends before the corner.
    let mut open = dashed_box(ends());
    open.paths.retain(|p| !(65..70).contains(&p.z));
    let count = open.paths.len();
    join_dashed_boxes(&mut open);
    assert_eq!(open.paths.len(), count);
}

#[test]
fn a_dashed_outline_has_connections_only_where_conductors_end() {
    // One path with a pattern of dashes. The conductor at the right leads through.
    let c = [[20.0, 20.0], [60.8, 20.0], [60.8, 51.8], [20.0, 51.8]];
    let mut page = dashed_box(vec![line(200, [30.0, 5.0], [30.0, 20.0]), line(300, [50.0, 5.0], [50.0, 70.0]), line(400, [40.0, 51.8], [40.0, 70.0])]);
    page.paths.retain(|p| p.z >= 100);
    let stroke = Some(Stroke { color: Default::default(), width: 0.25, dash: vec![2.0, 1.0] });
    page.paths.insert(0, Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), stroke, ..line(0, c[0], c[1]) });
    let d = recognise(&page);
    let device = d.groups.iter().find(|g| within(DASHED, g.frame, 0.1) && within(g.frame, DASHED, 0.1)).unwrap();
    let mut at: Vec<Point> = device.pins.iter().map(|p| p.at).collect();
    at.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(at, [[30.0, 20.0], [40.0, 51.8]]);
}
