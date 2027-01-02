use super::*;
use crate::page::{Stroke, Text};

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
fn a_box_open_at_a_corner_by_the_width_of_its_line_does_not_join_the_conductors_at_it() {
    // The side on the left begins below the corner; two conductors end at the upper side.
    let sheet = |open: f64, dot: bool| {
        let (a, b, c, d) = ([40.0, 40.0], [150.0, 40.0], [150.0, 60.0], [40.0, 60.0]);
        let mut paths = vec![line(1, [40.0, 40.0 + open], d), line(2, d, c), line(3, a, b), line(4, b, c), line(100, [60.0, 20.0], [60.0, 40.0]), line(150, [80.0, 20.0], [80.0, 40.0])];
        // Conductors have corners.
        paths.extend((0..4).map(|k| line(200 + 20 * k, [200.0 + 10.0 * k as f64, 5.0], [200.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(320, [200.0, 5.0], [230.0, 5.0]));
        if dot {
            paths.push(Path { segments: vec![Segment::Circle { c: [60.0, 40.0], r: 0.5 }], fill: Some(Default::default()), z: 400, ..Path::default() });
        }
        let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
        join_open_boxes(&mut page);
        page
    };
    let page = sheet(0.27, false);
    let corners: Vec<Point> = page.paths[0].segments.iter().filter_map(is_line).map(|l| l.0).collect();
    assert_eq!((page.paths.len(), corners), (8, vec![[40.0, 40.0], [40.0, 60.0], [150.0, 60.0], [150.0, 40.0]]));
    let w = recognise(&page).wiring;
    let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]).unwrap();
    assert_ne!(net(60.0), net(80.0));
    // A gap anyone sees, and a ring with a dot on it.
    assert_eq!((sheet(0.6, false).paths.len(), sheet(0.27, true).paths.len()), (11, 12));
}

#[test]
fn the_edge_of_a_device_between_broken_sides_in_lines_of_their_own_joins_nothing() {
    // Long sides at 40 and 90, at both ends three dashed slants in a row; two conductors end at the upper side.
    let sheet = |dot: bool| {
        let way = |x: f64| [[x, 40.0], [x + 4.0, 52.0], [x - 4.0, 76.0], [x, 90.0]];
        let mut paths: Vec<Path> = [way(20.0), way(150.0)].iter().flat_map(|w| [0, 1, 2].map(|k| line(k, w[k], w[k + 1]))).collect();
        for p in &mut paths {
            p.stroke.as_mut().unwrap().dash = vec![2.0, 2.0];
        }
        paths.extend([line(10, [20.0, 40.0], [150.0, 40.0]), line(11, [20.0, 90.0], [150.0, 90.0]), line(100, [60.0, 20.0], [60.0, 40.0]), line(150, [80.0, 20.0], [80.0, 40.0])]);
        // Conductors have corners.
        paths.extend((0..4).map(|k| line(200 + 20 * k, [200.0 + 10.0 * k as f64, 5.0], [200.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(320, [200.0, 5.0], [230.0, 5.0]));
        if dot {
            paths.push(Path { segments: vec![Segment::Circle { c: [60.0, 40.0], r: 0.5 }], fill: Some(Default::default()), z: 400, ..Path::default() });
        }
        let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
        join_broken_rings(&mut page);
        page
    };
    let page = sheet(false);
    assert_eq!(page.paths.iter().map(|p| p.segments.len()).max(), Some(8));
    let w = recognise(&page).wiring;
    let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]).unwrap();
    assert_ne!(net(60.0), net(80.0));
    // With a dot it is a ring of conductors.
    assert_eq!(sheet(true).paths.len(), 16);
}

#[test]
fn a_side_of_a_box_drawn_again_does_not_join_the_conductors_at_it() {
    // A box with two partitions in one stroke, and a line on its left side where two conductors end.
    let sheet = |x: f64, to: f64, dot: bool| {
        let corners = [[40.0, 40.0], [40.0, 61.0], [49.0, 61.0], [49.0, 40.0], [40.0, 40.0], [40.0, 47.0], [49.0, 47.0], [49.0, 54.0], [40.0, 54.0]];
        let mut paths = vec![Path { segments: corners.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(0, corners[0], corners[1]) }, line(1, [x, 43.5], [x, to]), line(100, [15.0, 43.5], [40.0, 43.5]), line(150, [15.0, 50.5], [40.0, 50.5])];
        // Conductors have corners.
        paths.extend((0..4).map(|k| line(200 + 20 * k, [200.0 + 10.0 * k as f64, 5.0], [200.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(320, [200.0, 5.0], [230.0, 5.0]));
        if dot {
            paths.push(Path { segments: vec![Segment::Circle { c: [40.0, 50.5], r: 0.5 }], fill: Some(Default::default()), z: 400, ..Path::default() });
        }
        let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
        drop_sides_drawn_again(&mut page);
        page
    };
    let page = sheet(40.0, 57.5, false);
    assert_eq!(page.paths.len(), 8);
    let d = recognise(&page);
    let pins = &d.groups.iter().find(|g| holds(g.frame, [44.5, 50.5], 0.1)).unwrap().pins;
    let nets: BTreeSet<usize> = pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    assert_eq!((pins.len(), nets.len()), (2, 2));
    // A line beside the box, one that goes on beyond it, one with a single conductor and one with a dot.
    for (x, to, dot) in [(39.0, 57.5, false), (40.0, 75.0, false), (40.0, 46.0, false), (40.0, 57.5, true)] {
        assert_eq!(sheet(x, to, dot).paths.len(), 9 + usize::from(dot));
    }
}

#[test]
fn a_device_with_a_broken_edge_does_not_join_the_conductors_at_it() {
    let path = |z: usize, c: &[Point]| Path { segments: c.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(z, c[0], c[1]) };
    // Three sides, `edge` between their ends, and a conductor above and below.
    let sheet = |edge: &[Point]| {
        let mut paths = vec![path(0, &[[150.0, 40.0], [40.0, 40.0], [40.0, 60.0], [152.0, 60.0]]), path(50, edge), line(100, [60.0, 20.0], [60.0, 40.0]), line(150, [80.0, 60.0], [80.0, 85.0])];
        // Conductors have corners.
        paths.extend((0..4).map(|k| line(200 + 20 * k, [200.0 + 10.0 * k as f64, 5.0], [200.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(320, [200.0, 5.0], [230.0, 5.0]));
        Page { width: 297.0, height: 210.0, paths, ..Page::default() }
    };
    let broken = [[152.0, 60.0], [150.0, 48.0], [148.0, 45.0], [150.0, 40.0]];
    let back: Vec<Point> = broken.iter().rev().copied().collect();
    for edge in [&broken[..], &back[..]] {
        let mut page = sheet(edge);
        join_broken_boxes(&mut page);
        assert!(page.paths.len() == 8 && closed(&page.paths[0]));
        let w = recognise(&page).wiring;
        let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]).unwrap();
        assert_ne!(net(60.0), net(80.0));
    }
    // A dot on it, a conductor with a bevelled corner, and an edge that ends somewhere else.
    let mut with_dot = sheet(&broken);
    with_dot.paths.push(Path { segments: vec![Segment::Circle { c: [60.0, 40.0], r: 0.5 }], fill: Some(Default::default()), z: 400, ..Path::default() });
    let bevelled = sheet(&[[152.0, 60.0], [154.0, 58.0], [154.0, 42.0], [150.0, 40.0]]);
    let apart = sheet(&[[152.0, 60.0], [150.0, 48.0], [148.0, 45.0], [150.0, 42.0]]);
    for mut page in [with_dot, bevelled, apart] {
        let before = page.paths.len();
        join_broken_boxes(&mut page);
        assert_eq!(page.paths.len(), before);
    }
}

/// Three sides of a box in a heavier stroke, open below, and the line from (30, 30) to `end`, with two conductors that go
/// down from it: whether these are connected.
fn below_an_open_box(end: Point) -> bool {
    let c = [[30.0, 30.0], [30.0, 20.0], [50.0, 20.0], [50.0, 30.0]];
    let mut body = Path { segments: c.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(0, c[0], c[1]) };
    body.stroke.iter_mut().for_each(|s| s.width = 0.5);
    let mut paths = vec![body, line(50, [30.0, 30.0], end), line(100, [35.0, 30.0], [35.0, 60.0]), line(150, [45.0, 30.0], [45.0, 60.0])];
    paths.extend((0..4).map(|k| line(200 + 20 * k, [80.0 + 10.0 * k as f64, 5.0], [80.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(320, [80.0, 5.0], [110.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let net = |path: usize| d.wiring.wires.iter().position(|w| w.paths.contains(&path)).map(|k| d.wiring.net_of[k]).unwrap();
    net(2) == net(3)
}

#[test]
fn the_last_side_of_a_box_does_not_join_the_conductors_at_it() {
    assert!(!below_an_open_box([50.0, 30.0]));
}

#[test]
fn a_line_that_goes_on_beyond_the_box_stays_a_conductor() {
    assert!(below_an_open_box([70.0, 30.0]));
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
fn a_short_line_over_the_corner_of_a_slant_goes() {
    // The leg of a contact ends at (30, 10), its conductor goes on down, another one branches off to the right.
    let sheet = |leg: bool| {
        let mut paths = vec![line(50, [30.0, 10.0], [30.0, 40.0]), line(60, [31.4, 10.0], [60.0, 10.0]), line(70, [30.0, 11.4], [31.4, 10.0]), line(71, [30.0, 8.6], [30.0, 11.4])];
        if leg {
            paths.push(line(10, [30.0, 6.0], [30.0, 10.0]));
        }
        let mut page = Page { paths, ..Page::default() };
        join_nodes(&mut page);
        page.paths.iter().flat_map(all_stretches).collect::<Vec<Stretch>>()
    };
    let over = |lines: &[Stretch]| lines.iter().any(|(a, b)| dist(*a, [30.0, 8.6]).min(dist(*b, [30.0, 8.6])) <= SKEW);
    let lines = sheet(true);
    assert!(!over(&lines), "{lines:?}");
    assert!(lines.iter().any(|(a, b)| dist(*a, [31.4, 10.0]) + dist(*b, [30.0, 10.0]) <= SKEW || dist(*b, [31.4, 10.0]) + dist(*a, [30.0, 10.0]) <= SKEW), "{lines:?}");
    // Nothing else is drawn where its upper half is: it stays.
    assert!(over(&sheet(false)));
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
fn a_line_through_a_filled_fuse_drawn_a_little_earlier_does_not_bridge_it() {
    // A body of 8.4 mm between two lines with corners, and other parts of the page drawn between it and its line.
    let nets = |order: usize| {
        let c = [[28.6, 25.8], [31.4, 25.8], [31.4, 34.2], [28.6, 34.2]];
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), fill: Some([0, 190, 255]), ..line(100, c[0], c[1]) };
        let side = |z: usize, y: f64, to: f64| Path { segments: vec![Segment::Line([26.0, to], [26.0, y]), Segment::Line([26.0, y], [34.0, y]), Segment::Line([34.0, y], [34.0, to])], ..line(z, c[0], c[1]) };
        let mut paths = vec![body, line(100 + order, [30.0, 24.4], [30.0, 35.6]), side(140, 24.4, 5.0), side(180, 35.6, 60.0)];
        paths.extend((0..4).map(|k| line(220 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        let net = |y: f64| d.wiring.wires.iter().position(|l| l.a[0] == 26.0 && l.b[0] == 26.0 && l.a[1].min(l.b[1]) <= y && y <= l.a[1].max(l.b[1])).map(|k| d.wiring.net_of[k]).unwrap();
        net(10.0) != net(50.0)
    };
    assert!(nets(1) && nets(7));
    // A line drawn elsewhere on the page may be a conductor that passes.
    assert!(!nets(30));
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

#[test]
fn a_conductor_from_the_foot_of_a_blade_to_a_terminal_is_one() {
    // The conductor goes down from (30, 30); the leg of the switch lies over its first piece.
    let foot = [30.0, 30.0];
    let real = |blade: Point, frame: Rect, terminal: bool| {
        let switch = Path { segments: vec![Segment::Line(blade, foot), Segment::Line(foot, [30.0, 30.7])], ..line(0, foot, foot) };
        let circle = Path { segments: vec![Segment::Circle { c: [30.0, 60.7], r: 0.7 }], ..line(200, foot, foot) };
        let page = Page { width: 200.0, height: 100.0, paths: vec![switch, line(100, foot, [30.0, 60.0]), circle], ..Page::default() };
        let wiring = wires::recognise(&[(1, &page.paths[1])], &[], &BTreeSet::from([250]), &HashSet::new());
        let pin = |at: Point, dir: Dir| vec![Pin { at, wire: Some(0), dir: Some(dir) }];
        let mut groups = vec![Group { frame, paths: vec![0], pins: pin(foot, Dir::Down), mark: false }];
        if terminal {
            groups.push(Group { frame: [29.3, 60.0, 30.7, 61.4], paths: vec![2], pins: pin([30.0, 60.0], Dir::Up), mark: false });
        }
        let mut d = Drawing { groups, wiring, ..Drawing::default() };
        take_over(&mut d, &page, &HashSet::new(), &HashSet::new());
        assert_eq!(d.wiring.nets.len(), 1);
        d.wiring.nets[0].real && !d.wiring.wires[0].graphic
    };
    let up = ([28.3, 24.0], [28.3, 24.0, 30.0, 30.7]);
    assert!(real(up.0, up.1, true));
    // It leads to nothing else, or runs along the drawing it belongs to.
    assert!(!real(up.0, up.1, false));
    assert!(!real([28.3, 36.0], [28.3, 30.0, 30.0, 36.0], true));
}

#[test]
fn a_conductor_from_a_blade_without_a_connection_to_a_terminal_is_one() {
    let foot = [30.0, 30.0];
    let real = |blade: Point, frame: Rect, own: bool, terminal: bool| {
        let circle = Path { segments: vec![Segment::Circle { c: [30.0, 60.7], r: 0.7 }], ..line(200, foot, foot) };
        let page = Page { width: 200.0, height: 100.0, paths: vec![line(0, blade, foot), line(100, foot, [30.0, 60.0]), circle], ..Page::default() };
        let wiring = wires::recognise(&[(1, &page.paths[1])], &[], &BTreeSet::from([250]), &HashSet::new());
        let mut groups = vec![Group { frame, paths: if own { vec![0] } else { Vec::new() }, ..Group::default() }];
        if terminal {
            groups.push(Group { frame: [29.3, 60.0, 30.7, 61.4], paths: vec![2], pins: vec![Pin { at: [30.0, 60.0], wire: Some(0), dir: Some(Dir::Up) }], mark: false });
        }
        let mut d = Drawing { groups, wiring, ..Drawing::default() };
        take_over(&mut d, &page, &HashSet::new(), &HashSet::new());
        assert_eq!(d.wiring.nets.len(), 1);
        d.wiring.nets[0].real
    };
    let up = ([28.3, 24.0], [28.3, 24.0, 30.0, 30.0]);
    assert!(real(up.0, up.1, true, true));
    // The slanted line belongs to no symbol, the conductor leads to nothing else or runs along the symbol.
    assert!(!real(up.0, up.1, false, true));
    assert!(!real(up.0, up.1, true, false));
    assert!(!real([28.3, 36.0], [28.3, 30.0, 30.0, 36.0], true, true));
}

#[test]
fn a_line_between_slanted_lines_alone_is_no_conductor() {
    // As a bus between the lines that lead into it.
    let (from, to) = ([30.0, 30.0], [30.0, 60.0]);
    let page = Page { width: 200.0, height: 100.0, paths: vec![line(0, [28.3, 24.0], from), line(100, from, to), line(200, to, [28.3, 66.0])], ..Page::default() };
    let wiring = wires::recognise(&[(1, &page.paths[1])], &[], &BTreeSet::from([250]), &HashSet::new());
    let groups = vec![Group { frame: [28.3, 24.0, 30.0, 30.0], paths: vec![0], ..Group::default() }, Group { frame: [28.3, 60.0, 30.0, 66.0], paths: vec![2], ..Group::default() }];
    let mut d = Drawing { groups, wiring, ..Drawing::default() };
    take_over(&mut d, &page, &HashSet::new(), &HashSet::new());
    assert!(!d.wiring.nets[0].real);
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

/// A fuse from (55, 78) to (65, 82) in a dashed holder from x = 46 to 74, with a circle at both sides if `round`, the line
/// through it in `pieces` and with conductors from both sides. The nets at the connections of its body, those at each end,
/// and the connections of the outline.
fn held_fuse(pieces: &[[f64; 2]], round: bool, change: impl Fn(&mut Page)) -> (Vec<usize>, [usize; 2], Vec<Point>) {
    let frame = |z: usize, [x0, y0, x1, y1]: Rect| {
        let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(z, c[0], c[1]) }
    };
    let mut paths = vec![frame(114, [55.0, 78.0, 65.0, 82.0]), dashed_line(frame(118, [46.0, 75.0, 74.0, 85.0]))];
    paths.extend(pieces.iter().enumerate().map(|(k, x)| line(112 + k, [x[0], 80.0], [x[1], 80.0])));
    let right = if round { 75.15 } else { 74.0 };
    paths.extend([line(100, [16.0, 80.0], [46.0, 80.0]), line(130, [right, 80.0], [120.0, 80.0])]);
    if round {
        paths.extend([46.0, 74.0].into_iter().zip([122, 125]).map(|(x, z)| Path { segments: vec![Segment::Circle { c: [x, 80.0], r: 1.15 }], ..line(z, [x, 80.0], [x, 80.0]) }));
    }
    paths.extend((0..4).map(|k| line(400 + 60 * k, [140.0 + 10.0 * k as f64, 5.0], [140.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(700, [140.0, 5.0], [170.0, 5.0]));
    let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
    change(&mut page);
    part_fuses(&mut page);
    let d = recognise(&page);
    let w = &d.wiring;
    let net = |p: Point| w.wires.iter().position(|l| dist(l.a, p) <= 0.1 || dist(l.b, p) <= 0.1).map(|k| w.net_of[k]).unwrap();
    let pins = d.groups.iter().filter(|g| g.paths.contains(&0)).flat_map(|g| &g.pins).filter_map(|p| p.wire).map(|k| w.net_of[k]).collect();
    let outline = d.groups.iter().filter(|g| g.paths == [1]).flat_map(|g| &g.pins).map(|p| p.at).collect();
    (pins, [net([16.0, 80.0]), net([120.0, 80.0])], outline)
}

#[test]
fn a_fuse_in_a_dashed_holder_is_not_bridged() {
    for round in [true, false] {
        for pieces in [&[[46.0, 74.0]][..], &[[46.0, 55.0], [65.0, 74.0]]] {
            let (pins, [left, right], outline) = held_fuse(pieces, round, |_| {});
            assert!(!round || outline.is_empty(), "{pieces:?} {outline:?}");
            assert!(pins.len() == 2 && pins[0] != pins[1] && left != right, "{round} {pieces:?} {pins:?}");
            assert!(pins.contains(&left) && (round || pins.contains(&right)), "{round} {pieces:?} {pins:?} {left} {right}");
        }
    }
}

#[test]
fn a_terminal_of_a_holder_that_leads_to_no_fuse_is_one_of_the_holder() {
    // A third terminal in the middle of the upper side, with a conductor from above.
    let (pins, [left, right], outline) = held_fuse(&[[46.0, 74.0]], true, |page| {
        page.paths.push(Path { segments: vec![Segment::Circle { c: [60.0, 75.0], r: 1.15 }], ..line(200, [60.0, 75.0], [60.0, 75.0]) });
        page.paths.push(line(300, [60.0, 20.0], [60.0, 75.0]));
    });
    assert!(pins.len() == 2 && pins[0] != pins[1] && left != right, "{pins:?}");
    assert_eq!(outline, [[60.0, 75.0]]);
}

#[test]
fn a_number_on_a_conductor_in_a_dashed_outline_is_no_fuse() {
    // The number of the conductor in the box, and a line that goes on beyond the outline.
    let number = |page: &mut Page| page.texts.push(crate::page::Text { text: "12".into(), at: [58.0, 81.0], size: 2.5, width: 3.0, ..Default::default() });
    assert!(held_fuse(&[[46.0, 74.0]], true, number).0.is_empty());
    assert!(held_fuse(&[[46.0, 90.0]], true, |_| {}).0.is_empty());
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
fn a_line_drawn_through_a_diode_does_not_bridge_it() {
    // The bar at (30, 30), the triangle below it, one line through both with conductors at its ends.
    let sheet = |bar: f64, foot: bool| {
        let (tip, left, right) = ([30.0, 30.0], [28.5, 33.0], [31.5, 33.0]);
        let mut sides = vec![Segment::Line(left, tip), Segment::Line(tip, right)];
        if foot {
            sides.push(Segment::Line(right, left));
        }
        let mut paths = vec![line(0, [30.0 - bar, 30.0], [30.0 + bar, 30.0]), Path { segments: sides, ..line(1, tip, left) }, line(100, [30.0, 10.0], [30.0, 60.0])];
        paths.extend((0..4).map(|k| line(200 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        // Conductors have corners.
        paths.push(line(300, [60.0, 5.0], [90.0, 5.0]));
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        part_diodes(&mut page);
        page
    };
    // Each piece is a path of its own, or the line would be the drawing of a symbol.
    let lines = |page: &Page| page.paths.iter().filter_map(only_line).filter(|l| l.0[0] == 30.0 && l.1[0] == 30.0).collect::<Vec<Stretch>>();
    let page = sheet(1.5, true);
    assert_eq!(lines(&page), [([30.0, 10.0], [30.0, 30.0]), ([30.0, 33.0], [30.0, 60.0])]);
    let w = recognise(&page).wiring;
    let net = |y: f64| w.wires.iter().position(|l| l.a[0] == 30.0 && l.b[0] == 30.0 && (l.a[1] == y || l.b[1] == y)).map(|k| w.net_of[k]).unwrap();
    assert_ne!(net(10.0), net(60.0));
    // The head of an arrow without a foot, and one at a line that is longer than any bar.
    assert_eq!((lines(&sheet(1.5, false)).len(), lines(&sheet(6.0, true)).len()), (1, 1));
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

#[test]
fn a_conductor_along_the_side_of_a_coil_with_open_legs_ends_at_both_sides_of_it() {
    // A coil at (30, 50) with a leg above and below, and a conductor along its left side.
    let drawn = |more: Vec<Path>, x: f64, to: f64| {
        let c = [[30.0, 48.5], [36.0, 48.5], [36.0, 51.5], [30.0, 51.5]];
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
        let paths = [vec![body, line(1, [33.0, 48.5], [33.0, 47.0]), line(2, [33.0, 51.5], [33.0, 53.0]), line(100, [x, 20.0], [x, to])], more].concat();
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        part_beside(&mut page);
        page.paths[3].segments.iter().filter_map(is_line).collect::<Vec<_>>()
    };
    assert_eq!(drawn(Vec::new(), 30.0, 80.0), [([30.0, 20.0], [30.0, 47.0]), ([30.0, 53.0], [30.0, 80.0])]);
    assert_eq!(drawn(Vec::new(), 36.0, 80.0).len(), 2);
    // A conductor at a leg of the coil, one that runs farther away, and one that ends at the coil.
    assert_eq!(drawn(vec![line(200, [33.0, 20.0], [33.0, 47.0])], 30.0, 80.0).len(), 1);
    assert_eq!(drawn(Vec::new(), 29.0, 80.0).len(), 1);
    assert_eq!(drawn(Vec::new(), 30.0, 51.5).len(), 1);
}

/// Whether the net of the first of the lines is a drawing, with a pin at these places.
fn drawing(lines: &[Stretch], others: Vec<Path>, pins: &[Point], open: usize) -> bool {
    let paths: Vec<Path> = lines.iter().map(|l| line(0, l.0, l.1)).collect();
    let all: Vec<(usize, &Path)> = paths.iter().enumerate().collect();
    let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::new());
    let pin = |p: &Point| Pin { at: *p, wire: w.wires.iter().position(|l| dist(l.a, *p).min(dist(l.b, *p)) <= TOUCH), dir: None };
    let groups: Vec<Group> = pins.iter().map(|p| Group { frame: [p[0], p[1], p[0], p[1]], paths: Vec::new(), pins: vec![pin(p)], mark: false }).collect();
    let page = Page { width: 200.0, height: 150.0, paths: [paths, others].concat(), ..Page::default() };
    let first = w.wires.iter().position(|l| dist(l.a, lines[0].0) <= TOUCH).unwrap();
    is_drawing(&w, &groups, w.net_of[first], open, &details(&page, &w), &knobs(&page))
}

#[test]
fn lines_in_a_detail_drawn_larger_are_no_conductors() {
    let circle = |r: f64| vec![Path { segments: vec![Segment::Circle { c: [60.0, 60.0], r }], ..line(300, [0.0; 2], [0.0; 2]) }];
    let inner = ([50.0, 60.0], [70.0, 60.0]);
    let pins = [inner.0, inner.1];
    assert!(drawing(&[inner], circle(40.0), &pins, 0));
    // A motor, a circle elsewhere on the line, and one that another conductor leads into.
    assert!(!drawing(&[inner], circle(12.0), &pins, 0));
    assert!(!drawing(&[([50.0, 60.0], [110.0, 60.0])], circle(40.0), &[inner.0], 0));
    assert!(!drawing(&[inner, ([60.0, 80.0], [60.0, 120.0])], circle(40.0), &pins, 0));
}

#[test]
fn the_knob_and_the_handle_of_a_switch_are_no_conductors() {
    let c = [[28.5, 28.5], [31.5, 28.5], [31.5, 31.5], [28.5, 31.5]];
    let square = || vec![Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(300, c[0], c[1]) }];
    let (axis, linkage) = (([24.0, 30.0], [34.0, 30.0]), ([30.0, 27.0], [30.0, 38.0]));
    let across = || [square(), vec![line(301, axis.0, axis.1)]].concat();
    assert!(drawing(&[linkage], across(), &[linkage.1], 1) && drawing(&[linkage], across(), &[], 2));
    // The cross from side to side alone, and the axis in two dashes that end at the far side.
    let cross = || [square(), vec![line(301, [28.5, 30.0], [31.5, 30.0]), line(302, [30.0, 28.5], [30.0, 31.5])]].concat();
    let axis_up = |to: f64| [([27.0, 30.0], [28.5, 30.0]), ([28.5, 30.0], [to, 30.0])];
    assert!(drawing(&axis_up(31.5), cross(), &[[31.5, 30.0]], 1));
    // A conductor that ends at the near side.
    assert!(!drawing(&[([20.0, 30.0], [28.5, 30.0])], cross(), &[[28.5, 30.0]], 1));
    // Between two symbols it may be one, and without the axis the square is none of a switch.
    assert!(!drawing(&[linkage], across(), &[linkage.0, linkage.1], 0));
    assert!(!drawing(&[linkage], square(), &[linkage.1], 1));
    // A handle, the same one as large as a branch, and a short conductor between two symbols.
    let handle = |by: f64| [([30.0 - by, 20.0], [30.0 + by, 20.0]), ([30.0, 20.0], [30.0, 20.0 + 2.0 * by])];
    assert!(drawing(&handle(0.7), Vec::new(), &[[30.0, 21.4]], 2) && drawing(&handle(0.7), Vec::new(), &[[30.0, 21.4]], 1));
    assert!(!drawing(&handle(0.7), Vec::new(), &[[30.0, 21.4], [29.3, 20.0]], 1));
    assert!(!drawing(&handle(5.0), Vec::new(), &[[30.0, 30.0]], 2));
    let short = ([30.0, 20.0], [30.0, 22.0]);
    assert!(!drawing(&[short], Vec::new(), &[short.0, short.1], 0) && !drawing(&[short], Vec::new(), &[short.0], 1));
    assert!(drawing(&[short], Vec::new(), &[], 2));
    assert!(!drawing(&[([30.0, 20.0], [30.0, 30.0])], Vec::new(), &[], 2));
}

#[test]
fn a_slanted_mark_with_a_name_ends_a_conductor() {
    // A conductor from the mark at (20, 30) to a box at (50, 30).
    let found = |tip: Point, more: Vec<Path>, name: &[(&str, Point)]| {
        let c = [[50.0, 27.0], [58.0, 27.0], [58.0, 33.0], [50.0, 33.0]];
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
        let d = beside_conductors([vec![body, line(100, [20.0, 30.0], [50.0, 30.0]), line(200, [20.0, 30.0], tip)], more].concat(), name);
        let names: Vec<Option<String>> = d.interruptions.iter().map(|i| i.name.clone()).collect();
        (names, d.wiring.wires.iter().zip(&d.wiring.net_of).any(|(l, n)| l.paths.contains(&1) && d.wiring.nets[*n].real))
    };
    let name = [("L1", [17.5, 28.6])];
    assert_eq!(found([18.7, 28.7], Vec::new(), &name), (vec![Some("L1".to_string())], true));
    // Without a name, with one far away, with a line at the tip, and with the slope of a blade.
    for (names, other) in [(found([18.7, 28.7], Vec::new(), &[]).0, 1), (found([18.7, 28.7], Vec::new(), &[("L1", [5.0, 20.0])]).0, 2), (found([18.7, 28.7], vec![line(300, [18.7, 28.7], [18.7, 20.0])], &name).0, 3), (found([17.5, 29.0], Vec::new(), &name).0, 4)] {
        assert!(names.is_empty(), "{other}: {names:?}");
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

/// The contact of a plug, 0.2 before its socket, or another way off, a conductor on each side and others that tell their width.
fn plugged(gap: f64, order: usize) -> Page {
    let r = [50.2 - gap, 29.5, 52.0 - gap, 30.5];
    let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
    let sides: Vec<Segment> = (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect();
    let arc = Segment::Arc { c: [52.0, 30.0], a: [52.0, 29.0], b: [52.0, 31.0], r: 1.0, start: -90.0, end: 90.0 };
    let mut paths = vec![
        Path { stroke: None, fill: Some(Default::default()), segments: sides.clone(), ..line(300, c[0], c[0]) },
        Path { segments: sides, ..line(301, c[0], c[0]) },
        line(302, [r[0] - 1.0, 30.0], [r[0], 30.0]),
        Path { segments: vec![arc], ..line(302 + order, c[0], c[0]) },
        line(303 + order, [53.0, 30.0], [54.0, 30.0]),
    ];
    paths.extend([line(0, [10.0, 30.0], [r[0] - 1.0, 30.0]), line(30, [54.0, 30.0], [90.0, 30.0])]);
    paths.extend((0..4).flat_map(|k| [line(60 + 60 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0]), line(90 + 60 * k, [100.0, 5.0 + 10.0 * k as f64], [130.0, 5.0 + 10.0 * k as f64])]));
    Page { width: 200.0, height: 100.0, paths, ..Page::default() }
}

#[test]
fn a_conductor_goes_on_at_a_reference_without_an_arrow() {
    let sheet = |at: Point| {
        let mut paths = vec![line(0, [20.0, 50.0], [60.0, 50.0]), line(20, [60.0, 50.0], [60.0, 80.0])];
        paths.extend((0..4).map(|k| line(400 + 20 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(520, [100.0, 5.0], [130.0, 5.0]));
        let text = |s: &str, at: Point| crate::page::Text { text: s.into(), at, width: 6.0, size: 2.5, sure: true, ..Default::default() };
        recognise(&Page { width: 200.0, height: 100.0, paths, texts: vec![text("/1.8", at), text("L41", [21.0, 49.2])], ..Page::default() })
    };
    let d = sheet([12.6, 51.25]);
    let [i] = &d.interruptions[..] else { panic!("{:?}", d.interruptions) };
    assert_eq!((i.at, i.target.as_str(), i.name.as_deref()), ([20.0, 50.0], "/1.8", Some("L41")));
    assert!(d.wiring.nets[i.net].real);
    // Above the line of the conductor it is a remark.
    assert!(sheet([12.6, 47.0]).interruptions.is_empty());
}

#[test]
fn a_plug_and_its_socket_are_one_symbol() {
    let pins = |page: Page| {
        let mut n: Vec<usize> = recognise(&page).groups.iter().filter(|g| holds([48.0, 28.0, 55.0, 32.0], [g.frame[0], g.frame[1]], 0.0)).map(|g| g.pins.len()).collect();
        n.sort();
        n
    };
    assert_eq!(pins(plugged(0.2, 3)), [2]);
    // Farther apart than a contact in its socket, and drawn far from it.
    assert_eq!(pins(plugged(0.8, 3)).len(), 2);
    assert_eq!(pins(plugged(0.2, 200)).len(), 2);
}

#[test]
fn a_conductor_drawn_over_the_leg_of_a_symbol_ends_at_it() {
    // The leg goes up from the edge of a box.
    let body = [([25.0, 30.0], [35.0, 30.0]), ([35.0, 30.0], [35.0, 35.0]), ([35.0, 35.0], [25.0, 35.0]), ([25.0, 35.0], [25.0, 30.0])];
    let with = |leg: Stretch| [&body[..], &[leg]].concat();
    let leg = with(([30.0, 30.0], [30.0, 27.0]));
    for y in [28.0, 29.0] {
        assert!(over_leg([30.0, y], Dir::Up, &leg), "{y}");
        assert!(!over_leg([30.0, y], Dir::Down, &leg), "{y}");
    }
    // A line beside it, one longer than a leg, one across.
    assert!(!over_leg([30.3, 28.5], Dir::Up, &leg));
    assert!(!over_leg([30.0, 28.5], Dir::Up, &with(([30.0, 30.0], [30.0, 22.0]))));
    assert!(!over_leg([30.0, 28.5], Dir::Up, &with(([29.0, 28.0], [31.0, 28.0]))));
}

#[test]
fn a_conductor_drawn_through_a_contact_does_not_end_at_its_far_leg() {
    let contact = [([30.0, 20.0], [30.0, 22.0]), ([30.0, 26.0], [30.0, 28.0]), ([30.0, 26.0], [27.6, 21.8])];
    // From below to its middle it is over the lower leg; from above it comes through the gap.
    assert!(over_leg([30.0, 27.0], Dir::Down, &contact));
    assert!(!over_leg([30.0, 27.0], Dir::Up, &contact));
}

/// Where `at_blades` connects the conductors with a contact held at (30, 34): its blade from (30, 30) to `tip`.
fn at_the_blade(tip: Point, conductors: &[Stretch]) -> Vec<Point> {
    let contact = [line(100, [30.0, 30.0], tip), line(101, [30.0, 30.0], [30.0, 34.0])];
    let paths: Vec<Path> = contact.into_iter().chain(conductors.iter().enumerate().map(|(k, l)| line(k, l.0, l.1))).collect();
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::from([0, 1]));
    let below = Pin { at: [30.0, 34.0], wire: None, dir: Some(Dir::Down) };
    let frame = [tip[0].min(30.0), tip[1], tip[0].max(30.0), 34.0];
    let mut groups = vec![Group { frame, paths: vec![0, 1], pins: vec![below], mark: false }];
    at_blades(&w, &ends_with_doubles(&w), &page, &mut groups);
    groups[0].pins[1..].iter().map(|p| p.at).collect()
}

#[test]
fn a_conductor_ends_at_the_open_gap_of_a_contact() {
    let down = |x: f64, y: f64| ([x, 5.0], [x, y]);
    assert_eq!(at_the_blade([27.5, 25.0], &[down(30.0, 25.2)]), [[30.0, 25.2]]);
    // Drawn twice, and with a bar across its end.
    assert_eq!(at_the_blade([27.5, 25.0], &[down(30.0, 25.2), down(30.0, 25.2)]), [[30.0, 25.2]]);
    assert_eq!(at_the_blade([27.5, 25.0], &[down(30.0, 25.0), ([29.2, 25.0], [30.0, 25.0]), ([30.0, 25.0], [30.8, 25.0])]), [[30.0, 25.0]]);
    // Beside the gap, long before it, and past it.
    for other in [down(31.0, 25.2), down(30.0, 22.0), ([20.0, 22.0], [40.0, 22.0])] {
        assert!(at_the_blade([27.5, 25.0], &[other]).is_empty(), "{other:?}");
    }
}

#[test]
fn a_conductor_that_turns_to_the_blade_ends_at_it() {
    // A closed contact: the last piece goes across under the tip of the blade. It comes from above, not from below.
    let hook = |far: f64| [([30.0, far], [30.0, 25.0]), ([30.0, 25.0], [32.0, 25.0])];
    assert_eq!(at_the_blade([32.2, 24.0], &hook(5.0)), [[32.0, 25.0]]);
    assert!(at_the_blade([32.2, 24.0], &hook(29.0)).is_empty());
    // A changeover contact: at the tip on one side, and turned towards it on the other.
    let other = [([36.0, 5.0], [36.0, 25.0]), ([36.0, 25.0], [34.0, 25.0])];
    let both = at_the_blade([32.0, 25.0], &[&other[..], &[([31.7, 5.0], [31.7, 24.6])]].concat());
    assert_eq!(both.len(), 2, "{both:?}");
    // Longer than such a turn.
    assert!(at_the_blade([32.0, 25.0], &[([39.0, 5.0], [39.0, 25.0]), ([39.0, 25.0], [34.0, 25.0])]).is_empty());
}

/// The nets at the connections of the symbol that is only a blade from (30, 30) to `tip` with `others`, and whether the
/// conductors at them are taken over.
fn at_a_blade_alone(tip: Point, others: &[Stretch]) -> Vec<(usize, bool)> {
    let mut paths = vec![line(300, [30.0, 30.0], tip)];
    paths.extend(others.iter().enumerate().map(|(k, l)| line(30 * k, l.0, l.1)));
    paths.extend((0..4).map(|k| line(400 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    // Conductors have corners.
    paths.push(line(520, [100.0, 5.0], [130.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let w = &d.wiring;
    d.groups.iter().filter(|g| g.paths.contains(&0)).flat_map(|g| &g.pins).filter_map(|p| p.wire).map(|k| (w.net_of[k], w.nets[w.net_of[k]].real)).collect()
}

#[test]
fn a_blade_alone_between_two_conductors_is_a_contact() {
    let (below, above) = (([30.0, 30.0], [30.0, 60.0]), ([30.0, 5.0], [30.0, 25.0]));
    let two = |tip: Point, others: &[Stretch]| {
        let pins = at_a_blade_alone(tip, others);
        pins.len() == 2 && pins[0].0 != pins[1].0 && pins.iter().all(|p| p.1)
    };
    assert!(two([28.0, 24.5], &[below, above]));
    // Closed: the conductor from above turns under the tip.
    assert!(two([31.5, 24.5], &[below, above, ([30.0, 25.0], [32.0, 25.0])]));
    // One conductor alone, the other beside the line of the first or long before the tip, and both sides joined.
    let round = [([30.0, 60.0], [50.0, 60.0]), ([50.0, 60.0], [50.0, 5.0]), ([50.0, 5.0], [30.0, 5.0])];
    for others in [vec![below], vec![above], vec![below, ([31.0, 5.0], [31.0, 25.0])], vec![below, ([30.0, 5.0], [30.0, 22.0])], [&[below, above][..], &round].concat()] {
        assert!(at_a_blade_alone([28.0, 24.5], &others).is_empty(), "{others:?}");
    }
    // The conductor at the root turns off: it does not go on in line.
    assert!(at_a_blade_alone([28.0, 24.5], &[([30.0, 30.0], [60.0, 30.0]), above]).is_empty());
}

#[test]
fn the_point_of_an_arrow_is_no_contact() {
    let page = Page { width: 200.0, height: 100.0, paths: vec![line(100, [30.0, 30.0], [28.0, 25.0]), line(101, [30.0, 30.0], [32.0, 25.0]), line(0, [30.0, 30.0], [30.0, 60.0]), line(1, [30.0, 5.0], [30.0, 25.0])], ..Page::default() };
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::from([0, 1]));
    let mut groups = vec![Group { frame: [28.0, 25.0, 32.0, 30.0], paths: vec![0, 1], pins: Vec::new(), mark: false }];
    assert!(at_blades(&w, &ends_with_doubles(&w), &page, &mut groups).is_empty() && groups[0].pins.is_empty());
}

#[test]
fn a_joint_drawn_as_three_short_lines_is_no_symbol() {
    let sheet = |tips: &[Point], led: usize, dot: bool| {
        let corner = [50.0, 30.0];
        let mut paths: Vec<Path> = tips.iter().enumerate().map(|(k, t)| line(200 + k, corner, *t)).collect();
        // Conductors from the ends of the short lines away from the corner.
        paths.extend(tips.iter().take(led).enumerate().map(|(k, t)| line(30 * k, *t, [0, 1].map(|i| t[i] + (t[i] - corner[i]) * 14.0))));
        if dot {
            paths.push(Path { fill: Some([0; 3]), ..line(199, corner, corner) });
        }
        paths.extend((0..4).map(|k| line(400 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(600, [100.0, 5.0], [130.0, 5.0]));
        recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() })
    };
    let symbol = |d: &Drawing| d.groups.iter().any(|g| g.paths.contains(&0));
    let tips = [[48.6, 30.0], [51.4, 30.0], [50.0, 31.4], [50.0, 28.6]];
    for dot in [false, true] {
        let d = sheet(&tips[..3], 3, dot);
        assert!(!symbol(&d));
        let net = |p: Point| d.wiring.wires.iter().position(|w| from_line(p, w.a, w.b) <= TOUCH).map(|k| d.wiring.net_of[k]);
        let nets = [[40.0, 30.0], [60.0, 30.0], [50.0, 45.0]].map(net);
        assert!(nets[0].is_some() && nets.iter().all(|n| *n == nets[0]), "{nets:?}");
    }
    // Nothing leads on from one of them, or from any, as from a letter; four ways may be a crossing.
    assert!(symbol(&sheet(&tips[..3], 2, false)) && symbol(&sheet(&tips[..3], 0, false)) && symbol(&sheet(&tips, 4, false)));
}

#[test]
fn a_dot_shows_a_joint_of_longer_lines_too() {
    // Three lines of 2.6 from one point, a conductor on from each of the first `led`, and a dot drawn long before them.
    let sheet = |tips: &[Point], led: usize, dot: Option<Point>| {
        let corner = [50.0, 30.0];
        let mut paths: Vec<Path> = tips.iter().enumerate().map(|(k, t)| line(200 + k, corner, *t)).collect();
        paths.extend(tips.iter().take(led).enumerate().map(|(k, t)| line(250 + 30 * k, *t, [0, 1].map(|i| t[i] + (t[i] - corner[i]) * 7.0))));
        paths.extend(dot.map(|c| Path { segments: vec![Segment::Circle { c, r: 0.53 }], fill: Some([0; 3]), ..line(0, c, c) }));
        paths.extend((0..4).map(|k| line(400 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(600, [100.0, 5.0], [130.0, 5.0]));
        recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() })
    };
    let symbol = |d: &Drawing| d.groups.iter().any(|g| g.paths.contains(&0));
    let tips = [[47.4, 30.0], [50.0, 32.6], [50.0, 27.4]];
    let d = sheet(&tips, 3, Some([50.0, 30.0]));
    assert!(!symbol(&d));
    let net = |p: Point| d.wiring.wires.iter().position(|w| from_line(p, w.a, w.b) <= TOUCH).map(|k| d.wiring.net_of[k]);
    let nets = [[40.0, 30.0], [50.0, 45.0], [50.0, 15.0]].map(net);
    assert!(nets[0].is_some() && nets.iter().all(|n| *n == nets[0]), "{nets:?}");
    // Without a dot, with one beside the point, and where nothing leads on from one of them they are a symbol as before.
    assert!(symbol(&sheet(&tips, 3, None)) && symbol(&sheet(&tips, 3, Some([54.0, 34.0]))) && symbol(&sheet(&tips, 2, Some([50.0, 30.0]))));
}

#[test]
fn a_terminal_with_a_conductor_over_its_line_is_connected() {
    let circle = Path { segments: vec![Segment::Circle { c: [30.0, 30.0], r: 1.0 }], ..line(200, [0.0; 2], [0.0; 2]) };
    let mut paths = vec![circle, line(201, [30.0, 29.0], [30.0, 28.0]), line(202, [30.0, 31.0], [30.0, 32.0])];
    paths.extend([line(0, [30.0, 5.0], [30.0, 28.6]), line(30, [30.0, 32.0], [30.0, 60.0])]);
    paths.extend((0..4).map(|k| line(60 + 30 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(180, [60.0, 5.0], [90.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let mut at: Vec<f64> = d.groups.iter().find(|g| holds(g.frame, [30.0, 30.0], 0.0)).unwrap().pins.iter().map(|p| p.at[1]).collect();
    at.sort_by(f64::total_cmp);
    assert_eq!(at, [28.6, 32.0]);
}

/// The connections of a circle at (30, 30) over the conductor from (30, 5) down to a box, with other lines there.
fn over_conductor(r: f64, others: &[(usize, Stretch)]) -> Vec<(Point, Option<Dir>)> {
    let c = [[27.0, 60.0], [33.0, 60.0], [33.0, 66.0], [27.0, 66.0]];
    let mut paths = vec![line(0, [30.0, 5.0], [30.0, 60.0])];
    paths.extend((0..4).map(|k| line(60 + k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(80, [60.0, 5.0], [90.0, 5.0]));
    paths.push(Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(100, c[0], c[1]) });
    paths.push(Path { segments: vec![Segment::Circle { c: [30.0, 30.0], r }], ..line(150, [0.0; 2], [0.0; 2]) });
    paths.extend(others.iter().map(|(z, l)| line(*z, l.0, l.1)));
    paths.sort_by_key(|p| p.z);
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let Some(g) = d.groups.iter().find(|g| holds(g.frame, [30.0, 30.0], 0.0) && g.frame[3] < 40.0) else { return Vec::new() };
    let nets: BTreeSet<usize> = g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    assert!(nets.len() <= 1);
    let mut out: Vec<_> = g.pins.iter().map(|p| (p.at, p.dir)).collect();
    out.sort_by(|a, b| a.0[1].total_cmp(&b.0[1]));
    out
}

#[test]
fn a_conductor_drawn_on_over_a_terminal_is_connected_on_both_sides() {
    let (up, down) = (Some(Dir::Up), Some(Dir::Down));
    assert_eq!(over_conductor(0.9, &[]), [([30.0, 29.1], up), ([30.0, 30.9], down)]);
    // A terminal with lines of its own under the conductor, and one where another conductor ends.
    assert_eq!(over_conductor(0.9, &[(151, ([30.0, 29.1], [30.0, 27.0])), (152, ([30.0, 30.9], [30.0, 33.0]))]), [([30.0, 27.0], up), ([30.0, 33.0], down)]);
    assert_eq!(over_conductor(0.9, &[(20, ([30.0, 30.0], [50.0, 30.0]))]), [([30.0, 29.1], up), ([30.9, 30.0], Some(Dir::Right)), ([30.0, 30.9], down)]);
}

#[test]
fn a_circle_where_lines_cross_or_meet_is_no_terminal_of_the_conductor() {
    // A line across, one beside the middle, a slanted one, and the ring that draws a dot.
    assert!(over_conductor(0.9, &[(20, ([10.0, 30.0], [50.0, 30.0]))]).is_empty());
    assert!(over_conductor(0.9, &[(20, ([10.0, 30.8], [50.0, 30.8]))]).is_empty());
    assert!(over_conductor(0.9, &[(20, ([25.0, 25.0], [35.0, 35.0]))]).is_empty());
    assert!(over_conductor(0.2, &[]).is_empty());
}

#[test]
fn a_leg_that_ends_at_a_dot_is_connected() {
    // A capacitor at y = 30 with its legs from 26 to 34, a conductor along the end of the upper one.
    let pins = |dot: bool, others: &[Stretch]| {
        let mut paths = vec![line(100, [28.0, 29.0], [32.0, 29.0]), line(101, [28.0, 31.0], [32.0, 31.0]), line(102, [30.0, 29.0], [30.0, 26.0]), line(103, [30.0, 31.0], [30.0, 34.0])];
        paths.extend(others.iter().enumerate().map(|(k, l)| line(k, l.0, l.1)));
        if dot {
            paths.push(Path { segments: vec![Segment::Circle { c: [30.0, 26.0], r: 0.5 }], fill: Some(Default::default()), ..Path::default() });
        }
        let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
        let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::from([0, 1, 2, 3]));
        at_joints(&w, &page, &[0, 1, 2, 3], [28.0, 26.0, 32.0, 34.0], &[]).into_iter().map(|p| (p.at, p.dir)).collect::<Vec<_>>()
    };
    let (left, right, up) = (([10.0, 26.0], [30.0, 26.0]), ([30.0, 26.0], [50.0, 26.0]), ([30.0, 5.0], [30.0, 26.0]));
    assert_eq!(pins(true, &[left, right]), [([30.0, 26.0], None)]);
    // Its own conductor goes on from it and another one branches off.
    assert_eq!(pins(false, &[up, right]), [([30.0, 26.0], None)]);
    // Without a dot a conductor passes the end of the leg.
    assert!(pins(false, &[left, right]).is_empty());
    // A conductor that runs into the symbol, over the leg.
    assert!(pins(true, &[left, right, ([30.0, 26.0], [30.0, 28.0])]).is_empty());
}

#[test]
fn a_conductor_that_begins_at_a_leg_and_lies_over_it_is_connected() {
    // A capacitor at y = 30 with its legs from 26 to 34.
    let pins = |others: &[&[Point]]| {
        let mut paths = vec![line(100, [28.0, 29.0], [32.0, 29.0]), line(101, [28.0, 31.0], [32.0, 31.0]), line(102, [30.0, 29.0], [30.0, 26.0]), line(103, [30.0, 31.0], [30.0, 34.0])];
        paths.extend(others.iter().enumerate().map(|(k, l)| Path { segments: l.windows(2).map(|p| Segment::Line(p[0], p[1])).collect(), ..line(k, l[0], l[1]) }));
        let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
        let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::from([0, 1, 2, 3]));
        at_joints(&w, &page, &[0, 1, 2, 3], [28.0, 26.0, 32.0, 34.0], &[]).into_iter().map(|p| p.at).collect::<Vec<_>>()
    };
    let above: &[Point] = &[[30.0, 5.0], [30.0, 26.0]];
    assert_eq!(pins(&[above, &[[30.0, 26.0], [30.0, 60.0]]]), [[30.0, 26.0]]);
    // One conductor passes, in one line or in two; the place where two meet is before the leg or within it.
    assert!(pins(&[&[[30.0, 5.0], [30.0, 60.0]]]).is_empty());
    assert!(pins(&[&[[30.0, 5.0], [30.0, 26.0], [30.0, 60.0]]]).is_empty());
    for y in [25.0, 27.0] {
        assert!(pins(&[&[[30.0, 5.0], [30.0, y]], &[[30.0, y], [30.0, 60.0]]]).is_empty(), "{y}");
    }
}

#[test]
fn a_bar_across_a_blade_longer_than_itself_belongs_to_the_contact() {
    // A contact opened by actuation: the bar goes from the conductor above over the blade, which is 5.7 mm long.
    let with = |blade: Point| {
        let mut paths = vec![line(300, [30.0, 25.0], [32.0, 25.0]), line(301, blade, [30.0, 30.0]), line(0, [30.0, 5.0], [30.0, 25.0]), line(20, [30.0, 30.0], [30.0, 60.0])];
        paths.extend((0..4).map(|k| line(400 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(520, [60.0, 5.0], [90.0, 5.0]));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        let g = d.groups.iter().find(|g| g.paths.contains(&1)).unwrap();
        let nets: BTreeSet<usize> = g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
        (g.paths.contains(&0), g.pins.len(), nets.len())
    };
    assert_eq!(with([31.5, 24.5]), (true, 2, 2));
    // The bar beside the blade and not across it.
    assert!(!with([29.0, 24.5]).0);
}

#[test]
fn the_blade_of_a_large_switch_is_a_contact() {
    // 14.3 mm long, as sheets drawn at a larger scale have it.
    let nets: BTreeSet<usize> = at_a_blade_alone([26.13, 16.23], &[([30.0, 30.0], [30.0, 60.0]), ([30.0, 5.0], [30.0, 16.76])]).iter().map(|p| p.0).collect();
    assert_eq!(nets.len(), 2);
    // Longer than any.
    assert!(at_a_blade_alone([25.0, 10.0], &[([30.0, 30.0], [30.0, 60.0]), ([30.0, 5.0], [30.0, 10.5])]).is_empty());
}

#[test]
fn two_bars_with_leads_are_a_contact() {
    // Between two conductors: the bars, the second of another length, and their leads.
    let pins = |second: f64| {
        let mut paths = vec![line(300, [50.0, 28.0], [50.0, 32.0]), line(301, [52.0, 30.0 - second], [52.0, 30.0 + second]), line(302, [52.0, 30.0], [55.0, 30.0]), line(303, [47.0, 30.0], [50.0, 30.0])];
        paths.extend([line(0, [10.0, 30.0], [47.0, 30.0]), line(30, [55.0, 30.0], [90.0, 30.0])]);
        paths.extend((0..4).map(|k| line(60 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(200, [100.0, 5.0], [130.0, 5.0]));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        let nets = |g: &Group| g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect::<BTreeSet<_>>().len();
        d.groups.iter().filter(|g| holds(g.frame, [51.0, 30.0], 0.0)).map(nets).collect::<Vec<_>>()
    };
    assert_eq!(pins(2.0), [2]);
    // The plates of a battery have a symbol of their own.
    assert!(pins(1.0).is_empty());
}

#[test]
fn bars_that_are_held_elsewhere_are_no_contact() {
    let bars = (([50.0, 28.0], [50.0, 32.0]), ([52.0, 28.0], [52.0, 32.0]));
    let (left, right) = ((3, ([47.0, 30.0], [50.0, 30.0])), (4, ([52.0, 30.0], [55.0, 30.0])));
    assert_eq!(plates(bars.0, bars.1), Some(1));
    assert_eq!(leads(bars.0, bars.1, 1, &[left, right]), Some([3, 4]));
    // A line at their ends, one lead alone, one off the middle, one into the gap, one longer than a leg.
    let top = (5, ([50.0, 28.0], [52.0, 28.0]));
    for near in [vec![left, right, top], vec![left], vec![left, (4, ([52.0, 31.0], [55.0, 31.0]))], vec![left, (4, ([52.0, 30.0], [51.0, 30.0]))], vec![left, (4, ([52.0, 30.0], [60.0, 30.0]))]] {
        assert_eq!(leads(bars.0, bars.1, 1, &near), None);
    }
    // Too close, too far apart, moved along each other.
    for other in [([50.4, 28.0], [50.4, 32.0]), ([54.5, 28.0], [54.5, 32.0]), ([52.0, 29.0], [52.0, 33.0])] {
        assert_eq!(plates(bars.0, other), None);
    }
}

#[test]
fn a_line_of_the_form_ends_at_the_frame_of_the_sheet() {
    let boxed = |z: usize, [x0, y0, x1, y1]: Rect| {
        let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(z, c[0], c[1]) }
    };
    let paths = vec![boxed(0, [0.0, 0.0, 200.0, 100.0]), line(50, [150.0, 80.0], [200.0, 80.0]), boxed(100, [40.0, 40.0, 50.0, 45.0]), line(150, [50.0, 42.0], [80.0, 42.0])];
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let real = |y: f64| d.wiring.wires.iter().position(|l| l.a[1] == y && l.b[1] == y).map(|k| d.wiring.nets[d.wiring.net_of[k]].real);
    assert_eq!((real(80.0), real(42.0)), (Some(false), Some(true)));
}

#[test]
fn a_title_block_at_a_smaller_frame_is_no_conductor() {
    // The frame leaves a margin of more than a tenth of the page. A title block hangs on it, a box between two
    // conductors stands in it, one of them ends at the frame.
    let boxed = |z: usize, [x0, y0, x1, y1]: Rect| {
        let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(z, c[0], c[1]) }
    };
    let mut paths = vec![boxed(0, [20.0, 10.0, 180.0, 90.0]), line(50, [100.0, 75.0], [180.0, 75.0]), line(100, [100.0, 75.0], [100.0, 90.0])];
    paths.extend([boxed(200, [60.0, 40.0, 70.0, 45.0]), line(250, [20.0, 42.0], [60.0, 42.0]), line(300, [70.0, 43.0], [110.0, 43.0])]);
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let real = |y: f64| d.wiring.wires.iter().position(|l| l.a[1] == y && l.b[1] == y).map(|k| d.wiring.nets[d.wiring.net_of[k]].real);
    assert_eq!((real(75.0), real(42.0), real(43.0)), (Some(false), Some(true), Some(true)));
}

#[test]
fn lines_drawn_to_and_fro_make_the_same_symbols() {
    // Slanted strokes beside each other, a cross of two of them that touch, and each line drawn `times` times.
    let sheet = |times: usize| {
        let stroke = |z: usize, a: Point, b: Point| {
            let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
            let once = [Segment::Line(a, m), Segment::Line(m, b), Segment::Line(b, m), Segment::Line(m, a)];
            Path { segments: once.iter().cloned().cycle().take(4 * times).collect(), ..line(z, a, b) }
        };
        let mut paths: Vec<Path> = (0..6).map(|k| stroke(k, [10.0 + 3.0 * k as f64, 20.0], [18.0 + 3.0 * k as f64, 12.0])).collect();
        paths.extend([stroke(40, [60.0, 20.0], [64.0, 16.0]), stroke(41, [64.0, 16.0], [68.0, 20.0])]);
        recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() }).groups.into_iter().map(|g| (g.frame, g.paths)).collect::<Vec<_>>()
    };
    let once = sheet(1);
    assert!(once.iter().any(|g| g.1 == [6, 7]) && once.len() == 7);
    assert_eq!(sheet(20), once);
    let l = ([1.0, 2.0], [3.0, 4.0]);
    assert_eq!(each_once(vec![l, (l.1, l.0), (l.0, [3.0, 5.0]), l]), [l, (l.0, [3.0, 5.0])]);
}

#[test]
fn a_dash_between_the_poles_of_a_device_is_no_conductor() {
    // Two contacts with a conductor above and below each, and three dashes from blade to blade, drawn one by one: the
    // outer ones are part of the contacts, the one between them stands free.
    let blade = |z: usize, x: f64| Path { segments: vec![Segment::Line([x - 3.0, 26.0], [x, 34.0]), Segment::Line([x, 34.0], [x, 36.0]), Segment::Line([x, 26.0], [x, 24.0])], ..line(z, [0.0; 2], [0.0; 2]) };
    // The middle one may lie a trace beside the row of the others.
    for y in [29.97, 30.0, 30.03] {
        let mut paths = vec![blade(0, 30.0), line(1, [28.5, 30.0], [30.0, 30.0]), line(100, [30.75, y], [32.25, y]), line(200, [33.0, 30.0], [34.5, 30.0]), blade(201, 36.0)];
        for (z, x) in [(300, 30.0), (340, 36.0)] {
            paths.extend([line(z, [x, 5.0], [x, 24.0]), line(z + 20, [x, 36.0], [x, 60.0])]);
        }
        paths.extend((0..4).map(|k| line(500 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
        // Conductors have corners.
        paths.push(line(620, [100.0, 5.0], [130.0, 5.0]));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        let real = |on: &dyn Fn(&wires::Wire) -> bool| d.wiring.wires.iter().enumerate().filter(|(_, l)| on(l)).map(|(k, _)| d.wiring.nets[d.wiring.net_of[k]].real).collect::<Vec<_>>();
        assert_eq!(real(&|l| l.a[0] == 30.75), [false], "{y}");
        // The conductors of the poles stay.
        assert_eq!(real(&|l| l.a[0] == 36.0 && l.b[0] == 36.0), [true, true]);
    }
}

#[test]
fn a_solid_line_over_the_poles_of_a_switch_joins_no_conductors() {
    // Three contacts in conductors, a linkage from the knob on the left to right of the last one, a rail above.
    let blade = |z: usize, x: f64| Path { segments: vec![Segment::Line([x - 3.0, 26.0], [x, 34.0]), Segment::Line([x, 34.0], [x, 36.0]), Segment::Line([x, 26.0], [x, 24.0])], ..line(z, [0.0; 2], [0.0; 2]) };
    let mut paths = vec![line(0, [20.0, 30.0], [55.0, 30.0]), line(30, [10.0, 5.0], [80.0, 5.0])];
    let c = [[14.0, 27.0], [20.0, 27.0], [20.0, 33.0], [14.0, 33.0]];
    paths.push(Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(400, c[0], c[1]) });
    for (z, x) in [(100, 30.0), (200, 40.0), (300, 50.0)] {
        paths.extend([blade(z, x), line(z + 30, [x, 5.0], [x, 24.0]), line(z + 60, [x, 36.0], [x, 60.0])]);
    }
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let real = |on: &dyn Fn(&wires::Wire) -> bool| d.wiring.wires.iter().enumerate().filter(|(_, l)| on(l)).map(|(k, _)| d.wiring.nets[d.wiring.net_of[k]].real).collect::<Vec<_>>();
    assert_eq!(real(&|l| l.a[1] == 30.0 && l.b[1] == 30.0), [false]);
    assert_eq!(real(&|l| l.a[1].min(l.b[1]) == 36.0), [true; 3]);
}

#[test]
fn a_rail_between_arrows_as_large_as_the_grid_is_a_conductor() {
    // Arrows at both ends, each arm a path of its own, and a conductor from the rail to a device.
    let sheet = |long: f64| {
        let (x, y) = (0.874 * long, 0.486 * long);
        let mut paths: Vec<Path> = [30.0, 90.0].into_iter().enumerate().flat_map(|(k, tip)| [-1.0, 1.0].into_iter().enumerate().map(move |(n, side)| line(10 * k + n, [tip, 20.0], [tip - x, 20.0 + side * y]))).collect();
        let c = [[45.0, 40.0], [55.0, 40.0], [55.0, 50.0], [45.0, 50.0]];
        paths.push(Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(100, c[0], c[1]) });
        paths.extend([line(200, [30.0, 20.0], [90.0, 20.0]), line(201, [50.0, 20.0], [50.0, 40.0])]);
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        join_arrows(&mut page);
        page
    };
    let page = sheet(2.56);
    assert_eq!(page.paths.iter().filter(|p| arrow(p).is_some()).count(), 2);
    let w = recognise(&page).wiring;
    let rail: Vec<usize> = (0..w.wires.len()).filter(|k| w.wires[*k].a[1] == 20.0 && w.wires[*k].b[1] == 20.0).collect();
    assert!(!rail.is_empty() && rail.iter().all(|k| w.nets[w.net_of[*k]].real));
    // Two sides of a triangle, longer than the arms of an arrow.
    assert_eq!(sheet(2.85).paths.iter().filter(|p| arrow(p).is_some()).count(), 0);
}

#[test]
fn conductors_beside_the_middle_of_a_motor_end_at_its_circle() {
    let motor = Path { segments: vec![Segment::Circle { c: [50.0, 50.0], r: 7.5 }], ..line(500, [0.0; 2], [0.0; 2]) };
    let y = 50.0 - (7.5f64 * 7.5 - 25.0).sqrt();
    assert!(meets_rim([45.0, y], Dir::Up, &motor) && meets_rim([55.0, y], Dir::Up, &motor));
    // From inside, past the side of the circle, before it, and at the dashed line around something.
    assert!(!meets_rim([45.0, y], Dir::Down, &motor) && !meets_rim([57.5, 50.0], Dir::Up, &motor) && !meets_rim([45.0, y - 0.5], Dir::Up, &motor));
    let mut dashed = motor.clone();
    dashed.stroke.iter_mut().for_each(|s| s.dash = vec![2.0, 1.0]);
    assert!(!meets_rim([45.0, y], Dir::Up, &dashed));
    // Three conductors down to it, and others that make a width of conductors.
    let mut paths = vec![motor, line(0, [45.0, 5.0], [45.0, y]), line(1, [50.0, 5.0], [50.0, 42.5]), line(2, [55.0, 5.0], [55.0, y])];
    paths.extend((0..4).map(|k| line(100 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(300, [100.0, 5.0], [130.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let mut at: Vec<f64> = d.groups.iter().find(|g| holds(g.frame, [50.0, 50.0], 0.0)).unwrap().pins.iter().map(|p| p.at[0]).collect();
    at.sort_by(f64::total_cmp);
    assert_eq!(at, [45.0, 50.0, 55.0]);
}

#[test]
fn a_box_with_legs_stays_a_symbol_beside_the_dashes_of_its_handle() {
    // The box of a motor protection switch, each line alone, its sides apart in the drawing order, three conductors through it.
    let pins = |links: &[Stretch]| {
        let mut lines: Vec<Stretch> = links.to_vec();
        lines.extend([([20.0, 30.0], [20.0, 40.0]), ([40.0, 30.0], [20.0, 30.0])]);
        for x in [25.0, 30.0, 35.0] {
            let c = [[x, 30.0], [x, 31.2], [x + 2.5, 31.2], [x + 2.5, 33.8], [x, 33.8], [x, 35.0]];
            lines.extend(c.windows(2).map(|p| (p[0], p[1])));
        }
        lines.extend([([40.0, 30.0], [40.0, 40.0]), ([40.0, 35.0], [20.0, 35.0]), ([20.0, 40.0], [40.0, 40.0])]);
        lines.extend([25.0, 30.0, 35.0].map(|x| ([x, 40.0], [x, 44.8])));
        let mut paths: Vec<Path> = lines.iter().enumerate().map(|(k, l)| line(k, l.0, l.1)).collect();
        paths.extend([25.0, 30.0, 35.0].iter().enumerate().flat_map(|(k, x)| [line(100 + k, [*x, 44.8], [*x, 70.0]), line(200 + k, [*x, 10.0], [*x, 30.0])]));
        paths.extend((0..4).map(|k| line(300 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(500, [100.0, 5.0], [130.0, 5.0]));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        d.groups.iter().find(|g| holds(g.frame, [30.0, 35.0], 0.0)).map_or(0, |g| g.pins.iter().filter(|p| [25.0, 30.0, 35.0].contains(&p.at[0])).count())
    };
    let link: [Stretch; 3] = [([15.0, 31.0], [15.0, 32.9]), ([15.0, 32.9], [17.0, 32.9]), ([18.0, 32.9], [20.0, 32.9])];
    assert_eq!((pins(&[]), pins(&link)), (6, 6));
    // A line that holds on to one of the legs is no dash beside the box.
    assert_eq!(pins(&[link[2], ([18.0, 31.0], [18.0, 32.9])]), 0);
}

/// The body of a fuse and the line through it in one stroke, from the middle of its lower end up and around, with conductors
/// on both sides.
fn in_one_stroke(q: &[Point]) -> Page {
    let segments: Vec<Segment> = q.windows(2).map(|w| Segment::Line(w[0], w[1])).collect();
    let mut paths = vec![Path { segments, ..line(300, q[0], q[0]) }, line(0, [30.0, 5.0], [30.0, 26.0]), line(20, [30.0, 33.5], [30.0, 60.0])];
    paths.extend((0..4).map(|k| line(400 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    // Conductors have corners.
    paths.push(line(520, [60.0, 5.0], [90.0, 5.0]));
    Page { width: 200.0, height: 100.0, paths, ..Page::default() }
}

#[test]
fn a_fuse_drawn_in_one_stroke_with_its_line_parts_the_conductor() {
    let fuse = [[30.0, 33.5], [30.0, 26.0], [28.5, 26.0], [28.5, 33.5], [31.5, 33.5], [31.5, 26.0], [30.0, 26.0]];
    let page = in_one_stroke(&fuse);
    let d = recognise(&page);
    let g = d.groups.iter().find(|g| g.paths.contains(&0)).unwrap();
    let mut at: Vec<Point> = g.pins.iter().map(|p| p.at).collect();
    at.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert_eq!(at, [[30.0, 26.0], [30.0, 33.5]]);
    let nets: BTreeSet<usize> = g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    assert_eq!(nets.len(), 2);
    assert!(nets.iter().all(|n| d.wiring.nets[*n].real));
}

#[test]
fn only_a_whole_body_with_one_line_through_it_is_a_fuse() {
    let of = |q: &[Point]| drawn_through(&in_one_stroke(q).paths[0]);
    // The line last, and a body that lies.
    assert!(of(&[[30.0, 26.0], [31.5, 26.0], [31.5, 33.5], [28.5, 33.5], [28.5, 26.0], [30.0, 26.0], [30.0, 33.5]]));
    assert!(of(&[[33.5, 30.0], [26.0, 30.0], [26.0, 28.5], [33.5, 28.5], [33.5, 31.5], [26.0, 31.5], [26.0, 30.0]]));
    // A side is missing, the line is beside the middle, it goes on beyond the body, the body is a square or as large as a device.
    assert!(!of(&[[30.0, 33.5], [30.0, 26.0], [28.5, 26.0], [28.5, 33.5], [31.5, 33.5], [31.5, 28.0]]));
    assert!(!of(&[[29.4, 33.5], [29.4, 26.0], [28.5, 26.0], [28.5, 33.5], [31.5, 33.5], [31.5, 26.0], [29.4, 26.0]]));
    assert!(!of(&[[30.0, 37.0], [30.0, 26.0], [28.5, 26.0], [28.5, 33.5], [31.5, 33.5], [31.5, 26.0], [30.0, 26.0]]));
    assert!(!of(&[[30.0, 33.5], [30.0, 26.0], [26.2, 26.0], [26.2, 33.5], [33.8, 33.5], [33.8, 26.0], [30.0, 26.0]]));
    assert!(!of(&[[30.0, 46.0], [30.0, 26.0], [26.0, 26.0], [26.0, 46.0], [34.0, 46.0], [34.0, 26.0], [30.0, 26.0]]));
    // A box alone is an outline as before, a conductor with corners is none.
    assert!(!is_outline(&in_one_stroke(&[[30.0, 33.5], [30.0, 26.0], [40.0, 26.0]]).paths[0]));
}

#[test]
fn a_small_circle_in_a_box_of_single_lines_does_not_make_the_box_conductors() {
    // A coil with a knob near its right side, one conductor from above and one from below, and others for the width.
    let boxed = [([30.0, 30.0], [35.0, 30.0]), ([35.0, 30.0], [35.0, 32.0]), ([35.0, 32.0], [30.0, 32.0]), ([30.0, 32.0], [30.0, 30.0])];
    let mut paths: Vec<Path> = boxed.iter().enumerate().map(|(k, l)| line(k, l.0, l.1)).collect();
    paths.push(Path { segments: vec![Segment::Circle { c: [34.2, 31.0], r: 0.6 }], ..line(4, [0.0; 2], [0.0; 2]) });
    paths.extend([line(100, [31.5, 5.0], [31.5, 30.0]), line(150, [31.5, 32.0], [31.5, 60.0])]);
    paths.extend((0..4).map(|k| line(200 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(320, [60.0, 5.0], [90.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let net = |path: usize| d.wiring.wires.iter().position(|w| w.paths.contains(&path)).map(|k| d.wiring.net_of[k]).unwrap();
    assert_ne!(net(5), net(6));
    assert!(d.wiring.wires.iter().all(|w| w.graphic || w.paths.iter().all(|i| *i > 4)));
}

#[test]
fn only_lines_past_all_sides_of_a_circle_go_around_it() {
    let around = |lines: &[Stretch]| {
        let page = Page { paths: lines.iter().enumerate().map(|(k, l)| line(k, l.0, l.1)).collect(), ..Page::default() };
        let widths = BTreeSet::new();
        let sheet = Sheet { page: &page, frames: page.paths.iter().map(Path::bounds).collect(), paths: page.paths.iter().enumerate().collect(), widths: &widths };
        sheet.goes_around(&(0..lines.len()).collect::<Vec<_>>(), [10.0, 10.0])
    };
    let sides = [([5.0, 8.0], [15.0, 8.0]), ([5.0, 12.0], [15.0, 12.0]), ([5.0, 8.0], [5.0, 12.0]), ([15.0, 8.0], [15.0, 12.0])];
    assert!(around(&sides));
    assert!(!around(&sides[..3]));
    // The four legs of a terminal lead to it.
    assert!(!around(&[([5.0, 10.0], [9.0, 10.0]), ([11.0, 10.0], [15.0, 10.0]), ([10.0, 5.0], [10.0, 9.0]), ([10.0, 11.0], [10.0, 15.0])]));
}

#[test]
fn a_conductor_that_ends_in_the_middle_of_a_small_square_is_connected_with_it() {
    let pins = |side: f64, end: f64| {
        let (a, b) = (30.0 - side / 2.0, 30.0 + side / 2.0);
        let c = [[a, 60.0 - side / 2.0], [b, 60.0 - side / 2.0], [b, 60.0 + side / 2.0], [a, 60.0 + side / 2.0]];
        let square = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
        let mut paths = vec![square, line(50, [30.0, 10.0], [30.0, end])];
        paths.extend((0..4).map(|k| line(100 + 50 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        d.groups.iter().filter(|g| holds(g.frame, [30.0, 60.0], 0.0)).flat_map(|g| &g.pins).filter(|p| p.wire.is_some()).count()
    };
    assert_eq!(pins(1.6, 60.0), 1);
    // One that ends anywhere else in it, or in the middle of a device.
    assert_eq!(pins(2.4, 59.4), 0);
    assert_eq!(pins(6.0, 60.0), 0);
}

#[test]
fn a_conductor_ends_at_an_earth_drawn_as_wide_as_itself() {
    let mut paths = vec![line(100, [30.0, 10.0], [30.0, 60.0])];
    paths.extend([5.0, 3.0, 1.0].iter().enumerate().map(|(k, l)| line(k, [30.0 - l / 2.0, 60.0 + k as f64], [30.0 + l / 2.0, 60.0 + k as f64])));
    paths.extend((0..4).map(|k| line(200 + 50 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    // Lines that meet show how wide the conductors are.
    paths.push(line(400, [60.0, 5.0], [90.0, 5.0]));
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    crate::contacts::join(&mut page);
    let d = recognise(&page);
    let pins: Vec<&Pin> = d.groups.iter().filter(|g| holds(g.frame, [30.0, 61.0], 0.1)).flat_map(|g| &g.pins).collect();
    let [pin] = pins[..] else { panic!("{pins:?}") };
    assert!(dist(pin.at, [30.0, 60.0]) <= TOUCH && pin.wire.is_some());
    // No conductor of its own is left among the bars.
    assert!(d.wiring.wires.iter().all(|w| w.a[0].min(w.b[0]) > 40.0 || w.a[0] == w.b[0]));
}

#[test]
fn the_bars_of_an_earth_are_one_symbol_however_they_are_drawn() {
    // The place of each bar in the drawing order, how long they are and how far apart.
    let far = [([0, 40, 80], [5.0, 3.0, 1.0], 1.0), ([0, 4, 8], [5.0, 3.0, 1.0], 1.0), ([0, 1, 2], [6.0, 4.0, 2.0], 1.5), ([0, 1, 2], [8.0, 6.0, 4.0], 1.0)];
    for (order, long, gap) in far {
        let bar = |k: usize| line(order[k], [30.0 - long[k] / 2.0, 60.0 + gap * k as f64], [30.0 + long[k] / 2.0, 60.0 + gap * k as f64]);
        let mut paths: Vec<Path> = (0..3).map(bar).collect();
        // Lines elsewhere on the sheet, drawn between the bars of the second one.
        paths.extend((0..4).map(|k| line(1 + 2 * k, [110.0 + 8.0 * k as f64, 70.0], [110.0 + 8.0 * k as f64, 90.0])));
        paths.push(line(200, [30.0, 10.0], [30.0, 60.0]));
        paths.extend((0..4).map(|k| line(300 + 50 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        // Lines that meet show how wide the conductors are.
        paths.push(line(500, [60.0, 5.0], [90.0, 5.0]));
        paths.sort_by_key(|p| p.z);
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        crate::contacts::join(&mut page);
        let d = recognise(&page);
        let earth: Vec<&Group> = d.groups.iter().filter(|g| holds(g.frame, [30.0, 60.0], 0.1)).collect();
        let [Group { frame, pins, .. }] = earth[..] else { panic!("{order:?} {gap}: {earth:?}") };
        assert!((frame[3] - 60.0 - 2.0 * gap).abs() <= TOUCH, "all three bars: {frame:?}");
        assert!(matches!(&pins[..], [p] if p.wire.is_some_and(|k| !d.wiring.wires[k].graphic) && dist(p.at, [30.0, 60.0]) <= TOUCH), "{order:?} {gap}: {pins:?}");
    }
}

#[test]
fn the_heater_of_an_overload_relay_connects_two_conductors_and_joins_them_not() {
    let way = [[30.0, 5.0], [30.0, 30.0], [31.5, 30.0], [31.5, 33.0], [30.0, 33.0], [30.0, 60.0]];
    let mut paths: Vec<Path> = way.windows(2).enumerate().map(|(k, w)| line(50 * k, w[0], w[1])).collect();
    paths.extend((0..4).map(|k| line(300 + 50 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let g = d.groups.iter().find(|g| g.paths == [1, 2, 3]).unwrap();
    let nets: BTreeSet<usize> = g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    assert_eq!((g.pins.len(), nets.len()), (2, 2));
}

fn small_circle(z: usize, c: Point) -> Path {
    Path { segments: vec![Segment::Circle { c, r: 0.6 }], z, ..line(z, c, c) }
}

/// The body of a device between two circles at (30, 30) and (39, 30), these at `order` in the drawing, and conductors that
/// lead to it from the left and, with `both`, from the right: the connections of the devices there, and how many of them
/// have a conductor.
fn between_two_circles(body: Vec<Path>, order: [usize; 2], both: bool) -> Vec<(usize, usize)> {
    let mut paths = vec![small_circle(order[0], [30.0, 30.0]), small_circle(order[1], [39.0, 30.0])];
    paths.extend(body);
    paths.push(line(100, [10.0, 30.0], [29.4, 30.0]));
    if both {
        paths.push(line(150, [39.6, 30.0], [60.0, 30.0]));
    }
    paths.extend((0..4).map(|k| line(200 + 50 * k, [70.0 + 10.0 * k as f64, 5.0], [70.0 + 10.0 * k as f64, 60.0])));
    // Lines that meet show how wide the conductors are.
    paths.push(line(400, [70.0, 5.0], [100.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    d.groups.iter().filter(|g| !g.pins.is_empty() && holds(g.frame, [34.5, 30.0], 5.0)).map(|g| (g.pins.len(), g.pins.iter().filter(|p| p.wire.is_some()).count())).collect()
}

/// The slanted box of a fuse: it touches the left circle and ends before the right one.
fn slanted_box(z: usize) -> Vec<Path> {
    let c = [[30.5, 29.7], [37.6, 26.5], [38.1, 28.3], [31.0, 30.9], [30.5, 29.7]];
    vec![Path { segments: c.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(z, c[0], c[1]) }]
}

#[test]
fn a_fuse_has_the_circle_its_body_does_not_touch() {
    assert_eq!(between_two_circles(slanted_box(12), [10, 11], true), [(2, 2)]);
    // Nothing is connected there: the device has the connection all the same.
    assert_eq!(between_two_circles(slanted_box(12), [10, 11], false), [(2, 1)]);
}

#[test]
fn a_breaker_is_the_arc_over_its_two_circles() {
    let arc = Path { segments: vec![Segment::Bezier([[30.4, 28.6], [32.0, 26.5], [37.0, 26.5], [38.6, 28.6]])], ..line(12, [0.0; 2], [0.0; 2]) };
    assert_eq!(between_two_circles(vec![arc], [10, 11], true), [(2, 2)]);
}

#[test]
fn a_circle_drawn_elsewhere_is_no_side_of_the_device_before_it() {
    assert!(!between_two_circles(slanted_box(12), [10, 60], true).contains(&(2, 2)));
}

/// The fixed contact of a breaker, a leg down to (30, 27) with a cross at its end, and the paths of `other`, with conductors
/// that end at (30, 24) from above and at (30, 34) from below: how many connections with a conductor each device there has.
fn below_a_cross(other: Vec<Path>) -> Vec<usize> {
    let mut paths = vec![line(50, [30.0, 24.0], [30.0, 27.0]), line(51, [29.3, 26.3], [30.7, 27.7]), line(52, [30.7, 26.3], [29.3, 27.7])];
    paths.extend(other);
    paths.push(line(100, [30.0, 5.0], [30.0, 24.0]));
    paths.push(line(150, [30.0, 34.0], [30.0, 60.0]));
    paths.extend((0..4).map(|k| line(200 + 50 * k, [70.0 + 10.0 * k as f64, 5.0], [70.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(400, [70.0, 5.0], [100.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    d.groups.iter().filter(|g| holds(g.frame, [30.0, 29.0], 6.0) && size(g.frame) < 15.0).map(|g| g.pins.iter().filter(|p| p.wire.is_some()).count()).collect()
}

/// A blade from its foot at (`x`, 32) up to the left, with the leg below it in one stroke.
fn open_blade(z: usize, x: f64) -> Path {
    Path { segments: vec![Segment::Line([x - 2.0, 27.5], [x, 32.0]), Segment::Line([x, 32.0], [x, 34.0])], ..line(z, [x, 32.0], [x, 34.0]) }
}

#[test]
fn a_breaker_is_its_cross_and_its_blade() {
    assert_eq!(below_a_cross(vec![open_blade(54, 30.0)]), [2]);
}

#[test]
fn a_cross_without_a_blade_on_its_line_stays_alone() {
    // The blade stands beside the line of the leg, or was drawn elsewhere, or there is none.
    assert_ne!(below_a_cross(vec![open_blade(54, 34.0)]), [2]);
    assert_ne!(below_a_cross(vec![open_blade(500, 30.0)]), [2]);
    assert_ne!(below_a_cross(Vec::new()), [2]);
}

#[test]
fn a_cross_is_two_lines_that_halve_each_other_on_a_leg() {
    let leg = ([30.0, 24.0], [30.0, 27.0]);
    let (a, b) = (([29.3, 26.3], [30.7, 27.7]), ([30.7, 26.3], [29.3, 27.7]));
    assert_eq!(crosses(&[leg, a, b]).len(), 1);
    // No leg, a leg beside it, and the point of an arrow.
    assert!(crosses(&[a, b]).is_empty());
    assert!(crosses(&[([31.0, 24.0], [31.0, 27.0]), a, b]).is_empty());
    assert!(crosses(&[leg, ([29.3, 26.3], [30.0, 27.0]), ([30.7, 26.3], [30.0, 27.0])]).is_empty());
}

/// Two ovals above each other, their middles `apart`, each with two legs and conductors that go on from them: how many
/// connections each device there has.
fn two_ovals(apart: f64) -> Vec<usize> {
    let oval = |z: usize, y: f64| {
        let (x, rx, ry) = (30.0, 4.2, 3.2);
        let (cx, cy) = (0.5523 * rx, 0.5523 * ry);
        let quarters = [
            [[x + rx, y], [x + rx, y + cy], [x + cx, y + ry], [x, y + ry]],
            [[x, y + ry], [x - cx, y + ry], [x - rx, y + cy], [x - rx, y]],
            [[x - rx, y], [x - rx, y - cy], [x - cx, y - ry], [x, y - ry]],
            [[x, y - ry], [x + cx, y - ry], [x + rx, y - cy], [x + rx, y]],
        ];
        Path { segments: quarters.into_iter().map(Segment::Bezier).collect(), ..line(z, [x, y], [x, y]) }
    };
    let low = 30.0 + apart;
    let mut paths = vec![oval(50, low), oval(51, 30.0)];
    for (n, x) in [27.2, 32.8].into_iter().enumerate() {
        paths.push(line(52 + n, [x, 24.3], [x, 27.2]));
        paths.push(line(54 + n, [x, low + 2.8], [x, low + 5.7]));
        paths.push(line(100 + 50 * n, [x, 5.0], [x, 24.3]));
        paths.push(line(200 + 50 * n, [x, low + 5.7], [x, 70.0]));
    }
    paths.extend((0..4).map(|k| line(300 + 50 * k, [70.0 + 10.0 * k as f64, 5.0], [70.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(500, [70.0, 5.0], [100.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    d.groups.iter().filter(|g| holds(g.frame, [30.0, 30.0 + apart / 2.0], 10.0)).map(|g| g.pins.len()).collect()
}

#[test]
fn two_rings_that_overlap_are_one_transformer() {
    assert_eq!(two_ovals(5.3), [4]);
}

#[test]
fn two_rings_apart_are_two_devices() {
    assert_eq!(two_ovals(8.0), [2, 2]);
}

#[test]
fn windings_are_as_large_as_each_other_and_overlap() {
    let ring = |x: f64, y: f64, r: f64| [x - r, y - r, x + r, y + r];
    assert!(are_windings(ring(30.0, 30.0, 4.0), ring(30.0, 36.0, 4.0)));
    // One in the other, one that only touches, one beside the line, another size.
    for other in [ring(30.0, 30.5, 4.0), ring(30.0, 38.0, 4.0), ring(33.0, 36.0, 4.0), ring(30.0, 36.0, 3.0)] {
        assert!(!are_windings(ring(30.0, 30.0, 4.0), other));
    }
}

/// A fuse of several pieces between circles at `left` and at (39, 30). The conductor from the right was drawn before it and
/// is so long that the body is no symbol with it and its circle at first: whether one device has both conductors.
fn after_its_conductor(left: Point) -> bool {
    let c = [[31.0, 29.7], [37.4, 26.5], [37.9, 28.3], [31.5, 31.5], [31.0, 29.7]];
    let mut paths = vec![line(5, [39.6, 30.0], [75.0, 30.0]), small_circle(10, left), small_circle(11, [39.0, 30.0])];
    paths.push(Path { segments: vec![Segment::Line(c[0], c[1]), Segment::Line(c[1], c[2])], ..line(12, c[0], c[1]) });
    paths.push(Path { segments: vec![Segment::Line(c[2], c[3]), Segment::Line(c[3], c[4])], ..line(13, c[2], c[3]) });
    paths.push(line(14, c[2], [38.4, 29.7]));
    paths.push(line(100, [5.0, left[1]], [left[0] - 0.6, left[1]]));
    paths.extend((0..4).map(|k| line(200 + 50 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(400, [100.0, 5.0], [130.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    d.groups.iter().any(|g| size(g.frame) < 15.0 && g.pins.iter().filter(|p| p.wire.is_some()).count() == 2)
}

#[test]
fn a_fuse_drawn_after_its_conductor_has_both_circles() {
    assert!(after_its_conductor([30.0, 30.0]));
}

#[test]
fn a_circle_too_far_from_such_a_fuse_is_not_its_side() {
    // Farther away on its line, and beside it.
    assert!(!after_its_conductor([27.0, 30.0]));
    assert!(!after_its_conductor([30.0, 31.0]));
}

/// The circle of a motor around (30, 40) in short lines, with an upright leg and a slanted one from (24, 32) to `end`, and a
/// conductor down to each: how many connections the motor has.
fn motor_with_a_slanted_leg(end: Point) -> usize {
    let on = |k: usize| (k as f64 * 15.0).to_radians().sin_cos();
    let rim: Vec<Point> = (0..=24).map(|k| [30.0 + 5.0 * on(k).1, 40.0 + 5.0 * on(k).0]).collect();
    let ring = Path { segments: rim.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(50, rim[0], rim[1]) };
    let mut paths = vec![ring, line(51, [30.0, 35.0], [30.0, 32.0]), line(52, [24.0, 32.0], end)];
    paths.push(line(100, [30.0, 5.0], [30.0, 32.0]));
    paths.push(line(150, [24.0, 5.0], [24.0, 32.0]));
    paths.extend((0..4).map(|k| line(200 + 50 * k, [70.0 + 10.0 * k as f64, 5.0], [70.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(400, [70.0, 5.0], [100.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    d.groups.iter().filter(|g| holds(g.frame, [30.0, 40.0], 0.0)).map(|g| g.pins.len()).sum()
}

#[test]
fn a_motor_has_the_conductor_at_its_slanted_leg() {
    assert_eq!(motor_with_a_slanted_leg([27.0, 36.0]), 2);
}

#[test]
fn a_slant_past_the_middle_of_a_circle_is_no_leg() {
    assert_eq!(motor_with_a_slanted_leg([25.0, 40.0]), 1);
}

#[test]
fn the_arms_of_an_arrow_and_a_blade_are_no_slanted_legs() {
    let ring = Path { segments: vec![Segment::Circle { c: [30.0, 40.0], r: 5.0 }], ..line(0, [0.0; 2], [0.0; 2]) };
    let leg = line(1, [24.0, 32.0], [27.0, 36.0]);
    let meets = |paths: Vec<Path>| {
        let ids: Vec<usize> = (0..paths.len()).collect();
        meets_slanted_leg([24.0, 32.0], Dir::Up, &Page { paths, ..Page::default() }, &ids)
    };
    // A second arm at the same point, and no circle at the other end.
    assert!(!meets(vec![ring, leg.clone(), line(2, [24.0, 32.0], [21.0, 36.0])]));
    assert!(!meets(vec![leg, line(2, [27.0, 36.0], [27.0, 45.0])]));
}

/// One path that fills dashes from `x` to `x` + 2 between the heights `y` for each of them.
fn filled(z: usize, dashes: &[(f64, [f64; 2])]) -> Path {
    let areas = dashes.iter().flat_map(|(x, y)| {
        let c = [[*x, y[0]], [x + 2.0, y[0]], [x + 2.0, y[1]], [*x, y[1]]];
        (0..4).map(move |k| Segment::Line(c[k], c[(k + 1) % 4]))
    });
    Path { segments: areas.collect(), fill: Some(Default::default()), z, ..Path::default() }
}

#[test]
fn conductors_go_on_through_a_housing_of_filled_dashes() {
    let row: Vec<(f64, [f64; 2])> = (0..10).map(|k| (25.0 + 3.0 * k as f64, [24.8, 25.1])).collect();
    let body = |z: usize, y: f64| Path { segments: vec![Segment::Rect([25.0, y], [55.0, y + 6.0])], ..line(z, [0.0; 2], [0.0; 2]) };
    let mut paths: Vec<Path> = (0..3).map(|k| line(10 + k, [30.0 + 10.0 * k as f64, 10.0], [30.0 + 10.0 * k as f64, 45.0])).collect();
    paths.extend([filled(20, &row), body(100, 4.0), body(150, 45.0)]);
    paths.extend((0..4).map(|k| line(200 + 50 * k, [70.0 + 10.0 * k as f64, 5.0], [70.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(400, [70.0, 5.0], [100.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let w = &d.wiring;
    // Each in one piece, taken over, and none joined with another one.
    let nets: Vec<usize> = (0..3).filter_map(|p| w.wires.iter().position(|l| l.paths == [p] && (l.a[1] - l.b[1]).abs() > 34.9)).map(|k| w.net_of[k]).collect();
    assert_eq!(nets.iter().collect::<BTreeSet<_>>().len(), 3);
    assert!(nets.iter().all(|n| w.nets[*n].real));
    // The housing is no device.
    assert!(d.groups.iter().all(|g| !g.paths.contains(&3)));
}

#[test]
fn a_row_of_filled_dashes_is_thin_even_and_has_gaps() {
    let row = |n: usize, step: f64, high: f64| -> Vec<(f64, [f64; 2])> { (0..n).map(|k| (10.0 + step * k as f64, [20.0, 20.0 + high])).collect() };
    assert!(is_filled_row(&filled(0, &row(5, 3.0, 0.3))));
    // A bar, a few dashes, thick ones, some far apart, one of them higher.
    assert!(!is_filled_row(&filled(0, &row(5, 2.0, 0.3))));
    assert!(!is_filled_row(&filled(0, &row(3, 4.0, 0.3))));
    assert!(!is_filled_row(&filled(0, &row(5, 3.0, 1.5))));
    assert!(!is_filled_row(&filled(0, &row(5, 8.0, 0.3))));
    assert!(!is_filled_row(&filled(0, &[row(5, 3.0, 0.3), vec![(25.0, [20.0, 20.7])]].concat())));
    // Lines around dashes fill nothing.
    assert!(!is_filled_row(&Path { fill: None, ..filled(0, &row(5, 3.0, 0.3)) }));
}

#[test]
fn filled_dashes_across_the_blades_of_contacts_hold_them_together() {
    let row: Vec<(f64, [f64; 2])> = (0..7).map(|k| (20.0 + 3.0 * k as f64, [24.8, 25.1])).collect();
    let together = |blades: [Stretch; 2]| {
        let mut paths = vec![line(10, blades[0].0, blades[0].1), line(11, blades[1].0, blades[1].1), filled(12, &row)];
        paths.extend((0..4).map(|k| line(200 + 50 * k, [70.0 + 10.0 * k as f64, 5.0], [70.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(400, [70.0, 5.0], [100.0, 5.0]));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        d.groups.iter().any(|g| g.paths.contains(&0) && g.paths.contains(&1) && g.paths.contains(&2))
    };
    assert!(together([([24.5, 27.5], [22.5, 22.5]), ([33.5, 27.5], [31.5, 22.5])]));
    // Slanted lines beside it are moved by nothing.
    assert!(!together([([24.5, 34.5], [22.5, 29.5]), ([33.5, 34.5], [31.5, 29.5])]));
    // The row ends before the second one.
    assert!(!together([([24.5, 27.5], [22.5, 22.5]), ([43.5, 27.5], [41.5, 22.5])]));
}

/// A pole that is only a blade from (30, 30) to (28.5, 25.2) with a dash of its linkage over it, drawn as one symbol, and the
/// line from `from` to (27.4, 27.25) that goes on with it at the left; one conductor ends at the root and one at the gap, if
/// `above`. For each connection whether its conductor is upright.
fn at_a_linked_blade(from: f64, above: bool) -> Vec<bool> {
    let mut paths = vec![line(300, [30.0, 30.0], [28.5, 25.2]), line(301, [28.5, 27.25], [29.6, 27.25])];
    paths.extend([line(302, [from, 27.25], [27.4, 27.25]), line(303, [30.7, 27.25], [31.8, 27.25])]);
    paths.push(line(30, [30.0, 30.0], [30.0, 60.0]));
    if above {
        paths.push(line(60, [30.0, 5.0], [30.0, 25.2]));
    }
    paths.extend((0..4).map(|k| line(400 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(520, [100.0, 5.0], [130.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let upright = |p: &Pin| p.dir.is_some_and(|d| d.vector()[0] == 0.0);
    d.groups.iter().filter(|g| g.paths.contains(&0)).flat_map(|g| &g.pins).map(upright).collect()
}

#[test]
fn a_pole_with_a_dash_of_its_linkage_has_the_conductors_at_its_ends_alone() {
    assert_eq!(at_a_linked_blade(26.3, true), [true, true]);
}

#[test]
fn a_blade_with_one_conductor_or_a_line_that_is_no_dash_at_its_side_is_no_such_pole() {
    assert!(!at_a_linked_blade(26.3, false).contains(&true));
    // A line of 22 mm may be a conductor.
    assert!(!at_a_linked_blade(5.4, true).contains(&true));
}

#[test]
fn a_linkage_meets_the_blade_from_the_side_between_its_ends() {
    let wire = |a: Point, b: Point, dashed: bool| wires::Wire { a, b, width: 0, color: Default::default(), dashed, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let wires = vec![wire([26.3, 27.0], [27.4, 27.0], false), wire([5.0, 27.0], [27.4, 27.0], true), wire([5.0, 27.0], [27.4, 27.0], false), wire([26.3, 27.0], [27.4, 27.0], false), wire([26.3, 27.0], [26.3, 60.0], false)];
    let w = Wiring { wires, net_of: vec![0, 1, 2, 3, 3], ..Wiring::default() };
    let meets = |wire: usize, y: f64, dir: Dir| is_linkage(&w, &Pin { at: [27.4, y], wire: Some(wire), dir: Some(dir) }, [30.0, 30.0], [28.5, 25.2], 1);
    assert!(meets(0, 27.0, Dir::Left) && meets(1, 27.0, Dir::Left));
    // Too long for a dash, the end of a conductor that turned off, along the contact, and at its root.
    assert!(!meets(2, 27.0, Dir::Left) && !meets(3, 27.0, Dir::Left));
    assert!(!meets(0, 27.0, Dir::Up) && !meets(0, 30.0, Dir::Left));
}

#[test]
fn a_circle_at_the_side_of_a_box_of_single_lines_does_not_join_what_ends_at_the_box() {
    // The circle is as large as that of a terminal and at the side: without the box around it, it would be one.
    let c = [[30.0, 30.0], [38.0, 30.0], [38.0, 34.0], [30.0, 34.0], [30.0, 30.0]];
    let mut paths: Vec<Path> = c.windows(2).enumerate().map(|(k, q)| line(k, q[0], q[1])).collect();
    paths.push(Path { segments: vec![Segment::Circle { c: [36.8, 32.0], r: 1.2 }], ..line(4, [0.0; 2], [0.0; 2]) });
    paths.extend([line(100, [35.6, 34.0], [35.6, 70.0]), line(150, [32.4, 34.0], [32.4, 70.0])]);
    paths.extend((0..4).map(|k| line(200 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(320, [60.0, 5.0], [90.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let net = |path: usize| d.wiring.wires.iter().position(|w| w.paths.contains(&path)).map(|k| d.wiring.net_of[k]).unwrap();
    assert_ne!(net(5), net(6));
}

#[test]
fn the_last_side_of_a_symbol_of_three_lines_does_not_join_the_conductors_at_it() {
    // Three sides are a symbol; the line from (30, 24) to `end` comes much later in the file. Two conductors go down from it.
    let joined = |end: Point| {
        let c = [[30.0, 24.0], [30.0, 20.0], [35.0, 20.0], [35.0, 24.0]];
        let mut paths: Vec<Path> = c.windows(2).enumerate().map(|(k, q)| line(k, q[0], q[1])).collect();
        paths.extend([line(50, [30.0, 24.0], end), line(300, [31.25, 24.0], [31.25, 90.0]), line(350, [33.75, 24.0], [33.75, 90.0])]);
        paths.extend((0..4).map(|k| line(1200 + 20 * k, [140.0 + 10.0 * k as f64, 5.0], [140.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(1320, [140.0, 5.0], [170.0, 5.0]));
        let d = recognise(&Page { width: 420.0, height: 297.0, paths, ..Page::default() });
        let net = |path: usize| d.wiring.wires.iter().position(|w| w.paths.contains(&path)).map(|k| d.wiring.net_of[k]).unwrap();
        net(4) == net(5)
    };
    assert!(!joined([35.0, 24.0]));
    // It goes on beyond the corner: a conductor.
    assert!(joined([45.0, 24.0]));
}

#[test]
fn a_circle_away_from_the_body_is_no_side_of_it() {
    // The box touches the left circle and ends in the middle between both.
    let c = [[30.5, 29.7], [33.6, 28.3], [34.0, 29.6], [31.0, 30.9], [30.5, 29.7]];
    let body = vec![Path { segments: c.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(12, c[0], c[1]) }];
    assert!(!between_two_circles(body, [10, 11], true).contains(&(2, 2)));
}

#[test]
fn a_line_drawn_elsewhere_over_a_box_is_no_leg_of_a_fuse() {
    let paths = |z: usize| {
        let mut all = fuse(1.1, 25.1, 34.9);
        all[1].z = z;
        all.extend([24.4, 35.6].map(|y| Path { segments: vec![Segment::Circle { c: [30.0, y], r: 0.6 }], ..line(100, [30.0, y], [30.0, y]) }));
        let mut page = Page { width: 200.0, height: 100.0, paths: all, ..Page::default() };
        part_fuses(&mut page);
        page.paths.len()
    };
    assert_eq!((paths(1), paths(50)), (6, 4));
}

#[test]
fn a_line_through_a_square_drawn_a_little_earlier_may_be_a_conductor() {
    // As long as wide it is no fuse for sure.
    let joined = |half: f64| {
        let c = [[28.6, 30.0 - half], [31.4, 30.0 - half], [31.4, 30.0 + half], [28.6, 30.0 + half]];
        let (top, low) = (28.6 - half, 31.4 + half);
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), fill: Some([0, 190, 255]), ..line(100, c[0], c[1]) };
        let side = |z: usize, y: f64, to: f64| Path { segments: vec![Segment::Line([26.0, to], [26.0, y]), Segment::Line([26.0, y], [34.0, y]), Segment::Line([34.0, y], [34.0, to])], ..line(z, c[0], c[1]) };
        let mut paths = vec![body, line(107, [30.0, top], [30.0, low]), side(140, top, 5.0), side(180, low, 60.0)];
        paths.extend((0..4).map(|k| line(220 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
        let net = |y: f64| d.wiring.wires.iter().position(|l| l.a[0] == 26.0 && l.b[0] == 26.0 && l.a[1].min(l.b[1]) <= y && y <= l.a[1].max(l.b[1])).map(|k| d.wiring.net_of[k]).unwrap();
        net(10.0) == net(50.0)
    };
    assert_eq!((joined(4.2), joined(1.4)), (false, true));
}

/// What is recognised with lines of the width of conductors beside it.
fn beside_conductors(mut paths: Vec<Path>, texts: &[(&str, Point)]) -> Drawing {
    paths.extend((0..4).map(|k| line(400 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(500, [60.0, 5.0], [90.0, 5.0]));
    let texts = texts.iter().map(|(s, at)| crate::page::Text { text: s.to_string(), at: *at, width: 1.2 * s.len() as f64, size: 2.0, sure: true, ..Default::default() }).collect();
    recognise(&Page { width: 200.0, height: 150.0, paths, texts, ..Page::default() })
}

#[test]
fn a_bridge_above_a_device_stays_a_conductor() {
    let run = |z: usize, points: &[Point]| Path { segments: points.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(z, points[0], points[1]) };
    let body = run(0, &[[20.0, 40.0], [40.0, 40.0], [40.0, 50.0], [20.0, 50.0], [20.0, 40.0]]);
    let bridge = run(100, &[[25.0, 37.5], [25.0, 32.5], [35.0, 32.5], [35.0, 37.5]]);
    let d = beside_conductors(vec![body, line(1, [25.0, 40.0], [25.0, 37.5]), line(2, [35.0, 40.0], [35.0, 37.5]), bridge], &[]);
    assert!(d.wiring.wires.iter().zip(&d.wiring.net_of).any(|(w, n)| w.paths.contains(&3) && d.wiring.nets[*n].real));
}

#[test]
fn a_line_of_a_ladder_stands_at_a_free_end_only() {
    let targets = |more: Vec<Path>| {
        let paths = [more, vec![line(100, [30.0, 17.5], [30.0, 37.5]), line(150, [30.0, 17.5], [50.0, 17.5])]].concat();
        beside_conductors(paths, &[("to 1201", [31.0, 38.0]), ("from 1105", [120.0, 80.0])]).interruptions.into_iter().map(|i| i.target).collect::<Vec<_>>()
    };
    assert_eq!(targets(Vec::new()), ["to 1201"]);
    let coil = Path { segments: vec![Segment::Rect([25.0, 40.0], [35.0, 45.0])], ..line(1, [0.0; 2], [0.0; 2]) };
    assert!(targets(vec![coil, line(2, [30.0, 40.0], [30.0, 37.5])]).is_empty());
}

#[test]
fn a_line_of_a_ladder_may_stand_farther_from_a_wave() {
    let half = |z: usize, x: f64, down: bool| {
        let (c, start) = if down { ([x, 39.4], 36.87) } else { ([x, 40.6], 216.87) };
        let (from, to) = ([x - 0.8, 40.0], [x + 0.8, 40.0]);
        let (a, b) = if down { (to, from) } else { (from, to) };
        Path { segments: vec![Segment::Arc { c, a, b, r: 1.0, start, end: start + 106.26 }], ..line(z, a, b) }
    };
    let targets = |more: Vec<Path>| {
        let paths = [more, vec![line(100, [30.0, 20.0], [30.0, 40.0]), line(150, [30.0, 20.0], [50.0, 20.0])]].concat();
        beside_conductors(paths, &[("to 1201", [33.0, 42.0]), ("from 1105", [120.0, 80.0])]).interruptions.into_iter().map(|i| i.target).collect::<Vec<_>>()
    };
    assert_eq!(targets(vec![half(101, 29.2, false), half(102, 30.8, true)]), ["to 1201"]);
    assert!(targets(Vec::new()).is_empty());
}

/// A device and a linkage of single lines left of it, as wide as conductors: `piece` ends at (21, 24), and the next dash,
/// which belongs to the device, begins `gap` further right. Conductors above and below.
/// Whether the piece is one too.
fn beside_a_body(piece: &[Stretch], gap: f64) -> bool {
    let mut paths: Vec<Path> = piece.iter().enumerate().map(|(k, l)| line(200 + k, l.0, l.1)).collect();
    let c = [[24.0, 21.0], [30.0, 21.0], [30.0, 27.0], [24.0, 27.0]];
    paths.push(Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(310, c[0], c[1]) });
    paths.push(line(311, [21.0 + gap, 24.0], [24.0, 24.0]));
    paths.extend([line(0, [27.0, 5.0], [27.0, 21.0]), line(20, [27.0, 27.0], [27.0, 60.0])]);
    paths.extend((0..4).map(|k| line(600 + 30 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(800, [100.0, 5.0], [130.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let real = |p: Point| d.wiring.wires.iter().enumerate().any(|(k, l)| from_line(p, l.a, l.b) <= TOUCH && d.wiring.nets[d.wiring.net_of[k]].real);
    // The conductors of the body stay in any case.
    assert!(real([27.0, 10.0]) && real([27.0, 50.0]));
    real([20.5, 24.0])
}

#[test]
fn a_bent_piece_of_a_linkage_is_no_conductor() {
    let hook: [Stretch; 2] = [([20.0, 21.0], [20.0, 24.0]), ([20.0, 24.0], [21.0, 24.0])];
    assert!(!beside_a_body(&hook, 0.7));
    // The dash goes on below.
    assert!(!beside_a_body(&[([20.0, 22.0], [20.0, 26.0]), hook[1]], 0.7));
    // Right at the leg of the body it is a conductor, whatever is at its other end.
    assert!(beside_a_body(&hook, 0.0));
    // So is one longer than a dash.
    assert!(beside_a_body(&[([20.0, 5.0], [20.0, 24.0]), hook[1]], 0.7));
}

/// A switch with a fuse in its blade, drawn line by line after its conductors: bar and leg above, the slanted body, the
/// leg below and the blade up to `tip`. In how many nets it has connections.
fn knife_fuse(tip: Point) -> usize {
    let c = [[27.4, 21.9], [29.4, 21.3], [30.7, 26.1], [28.8, 26.7]];
    let mut paths = vec![line(0, [30.0, 5.0], [30.0, 20.0]), line(20, [30.0, 28.0], [30.0, 60.0]), line(300, [29.0, 20.0], [31.0, 20.0]), line(301, [30.0, 28.0], [30.0, 29.0])];
    paths.extend((0..4).map(|k| line(302 + k, c[k], c[(k + 1) % 4])));
    paths.extend([line(306, [30.0, 19.0], [30.0, 20.0]), line(307, tip, [30.0, 28.0])]);
    paths.extend((0..4).map(|k| line(400 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(520, [60.0, 5.0], [90.0, 5.0]));
    let d = recognise(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    // The blade, which the body of the fuse lies over as a symbol of its own.
    let g = d.groups.iter().find(|g| g.paths.contains(&9)).unwrap();
    let nets: BTreeSet<usize> = g.pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    nets.len()
}

#[test]
fn a_switch_with_a_fuse_has_the_conductor_at_its_bar() {
    assert_eq!(knife_fuse([27.5, 19.5]), 2);
    // The tip of the blade is not beside the bar.
    assert!(knife_fuse([27.5, 22.5]) < 2);
}

#[test]
fn a_conductor_at_the_other_throw_of_a_changeover_contact_is_connected() {
    // The blade from (30, 30) rests on the hook at the left, which is drawn with its leg up; the conductor ends in the one
    // at the right.
    let tip = [27.9, 26.8];
    let hook = [([27.2, 27.2], [28.6, 27.2]), ([27.2, 27.2], [27.2, 25.8])];
    let with = |x: f64, y: f64, far: f64| [&hook[..], &[([x, y], [x + 1.4, y]), ([x + 1.4, y], [x + 1.4, far])]].concat();
    assert_eq!(at_the_blade(tip, &with(31.4, 27.2, 5.0)), [[31.4, 27.2]]);
    // Too far away, not at the same height, turned to the other side, and a hook that leads nowhere.
    for (x, y, far) in [(33.4, 27.2, 5.0), (31.4, 26.2, 5.0), (31.4, 27.2, 60.0), (31.4, 27.2, 25.8)] {
        assert!(at_the_blade(tip, &with(x, y, far)).is_empty(), "{x} {y} {far}");
    }
    // Without the hook at the left.
    assert!(at_the_blade(tip, &with(31.4, 27.2, 5.0)[2..]).is_empty());
}

/// Whether a terminal at (50, 30) with a leg down to a conductor is connected with the one from (5, 30) to (`to`, 30).
/// `along`: its own line on that one.
fn on_a_bar(to: f64, r: f64, along: bool) -> bool {
    let ring = Path { segments: vec![Segment::Circle { c: [50.0, 30.0], r }], ..line(200, [0.0; 2], [0.0; 2]) };
    let mut paths = vec![ring, line(201, [50.0, 30.0 + r], [50.0, 33.0])];
    if along {
        paths.push(line(202, [49.0, 30.0], [51.0, 30.0]));
    }
    let n = paths.len();
    paths.extend([line(0, [5.0, 30.0], [to, 30.0]), line(1, [50.0, 33.0], [50.0, 60.0])]);
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let mut w = wires::recognise(&all, &[], &BTreeSet::from([250]), &(0..n).collect());
    w.nets.iter_mut().for_each(|n| n.real = true);
    let own = w.ends.iter().find(|e| dist(e.at, [50.0, 33.0]) <= TOUCH).map(|e| e.wire);
    assert!(own.is_some());
    let pins = vec![Pin { at: [50.0, 33.0], wire: own, dir: Some(Dir::Down) }];
    let groups = vec![Group { frame: [49.0, 30.0 - r, 51.0, 33.0], paths: (0..n).collect(), pins, mark: false }];
    let d = Drawing { groups, wiring: w, interruptions: Vec::new(), findings: Vec::new(), dropped: 0, repeated: 0, ruled: Vec::new(), drawn: Vec::new(), maybe: Vec::new() };
    let found = on_bars(&page, &d);
    assert!(found.iter().all(|(g, p)| *g == 0 && p.at == [50.0, 30.0] && p.wire.map(|k| d.wiring.net_of[k]) != own.map(|k| d.wiring.net_of[k])));
    !found.is_empty()
}

#[test]
fn a_terminal_on_a_busbar_is_connected_with_it() {
    assert!(on_a_bar(95.0, 0.7, true));
    // The conductor ends at the terminal, a larger circle as that of a transformer, and one without a line of its own.
    assert!(!on_a_bar(50.0, 0.7, true) && !on_a_bar(95.0, 2.0, true) && !on_a_bar(95.0, 0.7, false));
}

/// How many connections a blade from (30, 30) to (27.5, 25) and the body of a switch around it have with a conductor that ends
/// at the gap. `heater`: the line from the blade into the body; `pin`: the connection at the foot of the body; `top`: where the
/// frame of the body begins.
fn at_a_switch(heater: f64, pin: Point, top: f64) -> [usize; 2] {
    let paths = vec![line(100, [30.0, 30.0], [27.5, 25.0]), line(101, [30.0, 30.0], [30.0, 30.0 + heater]), line(102, [22.0, 31.0], [38.0, 31.0]), line(0, [30.0, 5.0], [30.0, 25.2])];
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::from([0, 1, 2]));
    let blade = Group { frame: [27.5, 25.0, 30.0, 30.0], paths: vec![0], ..Group::default() };
    let body = Group { frame: [22.0, top, 38.0, 37.0], paths: vec![1, 2], pins: vec![Pin { at: pin, wire: None, dir: Some(Dir::Down) }], mark: false };
    let mut groups = vec![blade, body];
    at_blades(&w, &ends_with_doubles(&w), &page, &mut groups);
    [0, 1].map(|k| groups[k].pins.len())
}

#[test]
fn a_blade_held_by_the_body_of_a_switch_connects_the_conductor_above_it() {
    assert_eq!(at_a_switch(1.0, [30.0, 37.0], 25.0), [0, 2]);
    // The cross of a breaker is as far from its connection; what is farther off holds no blade.
    assert_eq!(at_a_switch(1.0, [30.0, 42.5], 25.0), [0, 2]);
    assert_eq!(at_a_switch(1.0, [30.0, 43.5], 25.0), [0, 1]);
    // Nothing leads on from the blade, the connection is of another pole, and the body is only below the blade.
    assert_eq!(at_a_switch(-1.0, [30.0, 37.0], 25.0), [0, 1]);
    assert_eq!(at_a_switch(1.0, [34.0, 37.0], 25.0), [0, 1]);
    assert_eq!(at_a_switch(1.0, [30.0, 37.0], 30.0), [0, 1]);
}

/// The dashed outline of a device from (20, 20) to (50, 44) with a terminal on its upper side and one `off` its lower side,
/// each with two legs, a conductor from one to the other, and one to each from outside.
fn through_a_housing(off: f64, dashed: bool) -> Drawing {
    let c = [[20.0, 20.0], [50.0, 20.0], [50.0, 44.0], [20.0, 44.0]];
    let outline = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
    let mut paths = vec![if dashed { dashed_line(outline) } else { outline }];
    for (k, y) in [20.0, 44.0 - off].into_iter().enumerate() {
        let z = 1 + 3 * k;
        paths.extend([line(z, [30.0, y - 2.6], [30.0, y - 0.8]), line(z + 1, [30.0, y + 0.8], [30.0, y + 2.6]), Path { segments: vec![Segment::Circle { c: [30.0, y], r: 0.8 }], ..line(z + 2, c[0], c[0]) }]);
    }
    let along = |z: usize, q: &[Point]| Path { segments: q.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(z, q[0], q[1]) };
    paths.push(along(100, &[[30.0, 22.6], [30.0, 28.0], [40.0, 28.0], [40.0, 34.0], [30.0, 34.0], [30.0, 41.4 - off]]));
    paths.extend([line(150, [30.0, 5.0], [30.0, 17.4]), line(200, [30.0, 46.6 - off], [30.0, 60.0])]);
    paths.extend((0..4).map(|k| line(400 + 20 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(520, [100.0, 5.0], [130.0, 5.0]));
    recognise(&Page { width: 297.0, height: 210.0, paths, ..Page::default() })
}

#[test]
fn a_conductor_between_the_terminals_of_a_dashed_outline_is_none_of_its_lines() {
    let inside = |d: &Drawing| {
        let net = d.wiring.wires.iter().position(|l| l.a[0] == 40.0 && l.b[0] == 40.0).map(|k| d.wiring.net_of[k])?;
        Some(d.groups.iter().flat_map(|g| &g.pins).filter(|p| p.wire.is_some_and(|k| d.wiring.net_of[k] == net)).count())
    };
    let d = through_a_housing(0.0, true);
    assert_eq!(inside(&d), Some(2));
    assert!(d.groups.iter().filter(|g| g.paths.contains(&0)).all(|g| g.paths == [0] && g.pins.is_empty()));
    // One terminal within it, and the body of a symbol in a solid line.
    assert_eq!(inside(&through_a_housing(6.0, true)), None);
    assert_eq!(inside(&through_a_housing(0.0, false)), None);
}

#[test]
fn a_conductor_over_the_leg_of_a_dashed_outline_is_connected_with_it() {
    // A device with four legs at its upper side from y = 40 to 38; the conductor over the leg at x = 60 goes on into it to
    // a symbol.
    let of = |long: f64, order: usize, dashed: bool| {
        let c = [[30.0, 40.0], [90.0, 40.0], [90.0, 80.0], [30.0, 80.0]];
        let outline = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(1, c[0], c[1]) };
        let mut paths = vec![if dashed { dashed_line(outline) } else { outline }];
        paths.extend([40.0, 50.0, 70.0].iter().enumerate().map(|(k, x)| line(2 + k, [*x, 38.0], [*x, 40.0])));
        paths.push(line(order, [60.0, 40.0 - long], [60.0, 40.0]));
        paths.extend([40.0, 50.0, 70.0].iter().enumerate().map(|(k, x)| line(300 + 10 * k, [*x, 38.0], [*x, 10.0])));
        let along = |z: usize, q: &[Point]| Path { segments: q.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(z, q[0], q[1]) };
        paths.push(line(400, [60.0, 38.0], [60.0, 10.0]));
        paths.push(along(410, &[[60.0, 38.0], [60.0, 60.0], [65.0, 60.0]]));
        paths.push(along(500, &[[65.0, 57.0], [72.0, 57.0], [72.0, 63.0], [65.0, 63.0], [65.0, 57.0]]));
        let d = recognise(&Page { width: 297.0, height: 210.0, paths, ..Page::default() });
        d.groups.iter().filter(|g| g.paths.contains(&0)).flat_map(|g| &g.pins).filter(|p| p.at[0] == 60.0).map(|p| (p.at, p.wire.is_some())).collect::<Vec<_>>()
    };
    assert_eq!(of(2.0, 5, true), [([60.0, 38.0], true)]);
    // A line of another length, one drawn long after the legs, and a solid outline.
    assert!(of(3.0, 5, true).is_empty() && of(2.0, 200, true).is_empty() && of(2.0, 5, false).is_empty());
}

/// A contact between two level legs from x = 20 to 24 and from 28 to 32 with the reference of a page before it, as it is
/// shown again beside a coil, and what else there is. The interruptions of the page.
fn shown_again(change: impl Fn(&mut Vec<Path>, &mut Vec<crate::page::Text>)) -> usize {
    let mut paths = vec![line(0, [24.0, 50.0], [20.0, 50.0]), line(1, [28.0, 50.0], [32.0, 50.0]), line(2, [23.5, 51.5], [28.0, 50.0])];
    paths.extend((0..4).map(|k| line(400 + 20 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(520, [100.0, 5.0], [130.0, 5.0]));
    let mut texts = vec![crate::page::Text { text: "/2.2".into(), at: [14.1, 51.25], width: 4.9, size: 2.5, sure: true, ..Default::default() }];
    change(&mut paths, &mut texts);
    recognise(&Page { width: 200.0, height: 100.0, paths, texts, ..Page::default() }).interruptions.len()
}

#[test]
fn the_page_of_a_contact_shown_again_beside_a_coil_is_no_interruption() {
    assert_eq!(shown_again(|_, _| {}), 0);
    // The fixed side of an opener has a hook.
    assert_eq!(shown_again(|p, _| p.push(line(3, [24.0, 50.0], [24.0, 52.0]))), 0);
}

#[test]
fn a_bar_across_the_end_of_a_conductor_with_a_reference_is_an_arrow() {
    let text = |s: &str, x: f64, y: f64| crate::page::Text { text: s.into(), at: [x, y], width: 20.0, size: 2.5, sure: true, ..Default::default() };
    // A conductor from the left that ends at a bar of this length, a text and another line.
    let of = |long: f64, t: crate::page::Text, more: Option<Stretch>| {
        let mut paths = vec![line(0, [20.0, 50.0], [60.0, 50.0]), line(1, [60.0, 50.0 - long / 2.0], [60.0, 50.0 + long / 2.0])];
        paths.extend(more.map(|(a, b)| line(50, a, b)));
        paths.extend((0..4).map(|k| line(400 + 20 * k, [100.0 + 10.0 * k as f64, 5.0], [100.0 + 10.0 * k as f64, 45.0])));
        paths.push(line(520, [100.0, 5.0], [130.0, 5.0]));
        let d = recognise(&Page { width: 200.0, height: 100.0, paths, texts: vec![t], ..Page::default() });
        let bar = d.wiring.wires.iter().any(|w| w.paths.contains(&1));
        (d.interruptions.iter().map(|i| (i.at, i.target.clone(), i.path)).collect::<Vec<_>>(), bar)
    };
    for s in ["24V/=.E1/1.2", "N/3.2", "/3.2"] {
        assert_eq!(of(2.6, text(s, 61.5, 51.2), None), (vec![([60.0, 50.0], s.to_string(), 1)], false));
    }
    // A sheet without a column is taken off the name already here.
    assert_eq!(of(2.6, text("OUT 1/=A1.E1/4", 61.5, 51.2), None), (vec![([60.0, 50.0], "=A1.E1/4".to_string(), 1)], false));
    // No reference, one in another line, a longer bar, and a conductor that goes on from it.
    for (long, t, more) in [
        (2.6, text("24V", 61.5, 51.2), None),
        (2.6, text("24V/=.E1/1.2", 61.5, 56.0), None),
        (8.0, text("24V/=.E1/1.2", 61.5, 51.2), None),
        (2.6, text("24V/=.E1/1.2", 61.5, 51.2), Some(([60.0, 51.3], [60.0, 80.0]))),
    ] {
        assert!(of(long, t, more).1);
    }
}

#[test]
fn a_contact_in_a_circuit_keeps_its_interruption() {
    // A conductor leads on from the other leg, or starts far before the contact.
    assert_eq!(shown_again(|p, _| p.push(line(40, [32.0, 50.0], [32.0, 80.0]))), 1);
    assert_eq!(shown_again(|p, t| {
        p[0].segments = vec![Segment::Line([24.0, 50.0], [12.0, 50.0])];
        t[0].at[0] = 6.1;
    }), 1);
    // A reference at the other leg as well.
    assert_ne!(shown_again(|_, t| {
        let other = crate::page::Text { text: "/3.4".into(), at: [33.0, 51.25], ..t[0].clone() };
        t.push(other);
    }), 0);
}

/// A device from the row of dashes at x = 30 to the line at x = 150, with a row of terminals above and below, and a
/// conductor to one of each.
fn goes_on_beyond_dashes() -> Vec<Path> {
    let mut paths: Vec<Path> = [40.0, 45.0, 75.0, 80.0].iter().enumerate().map(|(k, y)| line(k, [30.0, *y], [150.0, *y])).collect();
    paths.push(line(4, [150.0, 40.0], [150.0, 80.0]));
    paths.extend((0..12).map(|k| line(5 + k, [30.0, 36.0 + 4.0 * k as f64], [30.0, 39.0 + 4.0 * k as f64])));
    for (k, x) in [60.0, 65.0, 100.0, 105.0].iter().enumerate() {
        paths.extend([line(50 + 50 * k, [*x, 40.0], [*x, 45.0]), line(70 + 50 * k, [*x, 75.0], [*x, 80.0])]);
    }
    paths.extend([line(300, [62.5, 15.0], [62.5, 40.0]), line(350, [102.5, 80.0], [102.5, 105.0])]);
    // Conductors have corners.
    paths.extend((0..4).map(|k| line(400 + 20 * k, [200.0 + 10.0 * k as f64, 5.0], [200.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(520, [200.0, 5.0], [230.0, 5.0]));
    paths
}

#[test]
fn a_device_that_goes_on_beyond_dashes_does_not_join_the_conductors_at_it() {
    let joined = |paths: Vec<Path>| {
        let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
        join_boxes_that_go_on(&mut page);
        let w = recognise(&page).wiring;
        let net = |x: f64| w.wires.iter().position(|l| l.a[0] == x && l.b[0] == x).map(|k| w.net_of[k]).unwrap();
        (page.paths.iter().filter(|p| closed(p)).count(), net(62.5) == net(102.5))
    };
    assert_eq!(joined(goes_on_beyond_dashes()), (1, false));
    // Dashes at the other edge as well.
    let mut middle = goes_on_beyond_dashes();
    middle.splice(4..5, (0..12).map(|k| line(600 + k, [150.0, 36.0 + 4.0 * k as f64], [150.0, 39.0 + 4.0 * k as f64])));
    assert_eq!(joined(middle), (1, false));
}

#[test]
fn conductors_from_a_dashed_edge_stay_conductors() {
    let unchanged = |change: &dyn Fn(&mut Vec<Path>)| {
        let mut paths = goes_on_beyond_dashes();
        change(&mut paths);
        let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
        let before: Vec<_> = page.paths.iter().map(|p| p.segments.clone()).collect();
        join_boxes_that_go_on(&mut page);
        page.paths.iter().zip(&before).all(|(p, s)| p.role == Role::Open && p.segments == *s)
    };
    // Without the fields, with a dot at a corner, and with a line that goes on beyond the dashes.
    assert!(unchanged(&|p| p.retain(|p| !(50..300).contains(&p.z))));
    assert!(unchanged(&|p| p.push(Path { segments: vec![Segment::Circle { c: [150.0, 40.0], r: 0.5 }], fill: Some(Default::default()), z: 700, ..Path::default() })));
    assert!(unchanged(&|p| p[1].segments = vec![Segment::Line([10.0, 45.0], [150.0, 45.0])]));
    // Nothing at the other end.
    assert!(unchanged(&|p| p[4].segments = vec![Segment::Line([150.0, 40.0], [150.0, 60.0])]));
}

#[test]
fn a_row_of_filled_dashes_is_longer_than_a_sign() {
    // Dashes of half a millimetre: with four of them 5 mm long, with seven 9.5 mm.
    let row = |n: usize| {
        let c = |x: f64| [[x, 20.0], [x + 0.5, 20.0], [x + 0.5, 20.3], [x, 20.3]];
        Path { segments: (0..n).flat_map(|k| { let c = c(10.0 + 1.5 * k as f64); (0..4).map(move |i| Segment::Line(c[i], c[(i + 1) % 4])) }).collect(), fill: Some(Default::default()), ..Path::default() }
    };
    assert!(is_filled_row(&row(7)) && !is_filled_row(&row(4)));
}

#[test]
fn a_blade_crosses_its_linkage_steeply() {
    let row = filled(0, &(0..7).map(|k| (20.0 + 3.0 * k as f64, [24.8, 25.1])).collect::<Vec<_>>());
    let moved = |a: Point, b: Point| is_moved_by(&line(1, a, b), &row, 0.15);
    assert!(moved([24.5, 27.5], [22.5, 22.5]) && moved([22.5, 22.5], [24.5, 27.5]));
    // An upright conductor, a short and a long line, one that ends above the row, a flat one, and one past each end.
    assert!(!moved([24.5, 27.5], [24.5, 22.5]));
    assert!(!moved([24.5, 25.7], [24.0, 24.3]) && !moved([27.0, 33.0], [22.0, 17.0]));
    assert!(!moved([24.5, 24.5], [22.5, 19.5]));
    assert!(!moved([27.0, 26.0], [22.0, 23.0]));
    assert!(!moved([18.0, 27.5], [16.0, 22.5]) && !moved([44.0, 27.5], [42.0, 22.5]));
    // A filled area is no blade.
    assert!(!is_moved_by(&Path { fill: Some(Default::default()), ..line(1, [24.5, 27.5], [22.5, 22.5]) }, &row, 0.15));
}

#[test]
fn a_blade_drawn_after_its_linkage_is_held_by_it_too() {
    let row: Vec<(f64, [f64; 2])> = (0..7).map(|k| (20.0 + 3.0 * k as f64, [24.8, 25.1])).collect();
    let d = beside_conductors(vec![filled(10, &row), line(11, [24.5, 27.5], [22.5, 22.5]), line(12, [33.5, 27.5], [31.5, 22.5])], &[]);
    assert!(d.groups.iter().any(|g| g.paths.contains(&0) && g.paths.contains(&1) && g.paths.contains(&2)));
}

/// Short lines on a circle around (30, 40) of this radius, `n` of 24.
fn rim(n: usize, r: f64) -> Path {
    let on = |k: usize| { let (s, c) = (k as f64 * 15.0).to_radians().sin_cos(); [30.0 + r * c, 40.0 + r * s] };
    Path { segments: (0..n).map(|k| Segment::Line(on(k), on(k + 1))).collect(), ..line(0, on(0), on(1)) }
}

/// Four curves around (30, 40) with these half axes, the last ones left out but for `n`.
fn curves(rx: f64, ry: f64, n: usize) -> Path {
    let (x, y, cx, cy) = (30.0, 40.0, 0.5523 * rx, 0.5523 * ry);
    let quarters = [
        [[x + rx, y], [x + rx, y + cy], [x + cx, y + ry], [x, y + ry]],
        [[x, y + ry], [x - cx, y + ry], [x - rx, y + cy], [x - rx, y]],
        [[x - rx, y], [x - rx, y - cy], [x - cx, y - ry], [x, y - ry]],
        [[x, y - ry], [x + cx, y - ry], [x + rx, y - cy], [x + rx, y]],
    ];
    Path { segments: quarters[..n].iter().map(|q| Segment::Bezier(*q)).collect(), ..line(0, [x, y], [x, y]) }
}

fn dashed_line(p: Path) -> Path {
    Path { stroke: p.stroke.map(|s| Stroke { dash: vec![1.0, 1.0], ..s }), ..p }
}

fn filled_area(p: Path) -> Path {
    Path { fill: Some(Default::default()), ..p }
}

#[test]
fn a_whole_circle_is_open_solid_and_closed() {
    let near = |f: Option<(Point, f64)>| f.is_some_and(|(c, r)| dist(c, [30.0, 40.0]) < 0.05 && (r - 4.0).abs() < 0.05);
    assert!(near(whole_circle(&rim(24, 4.0))) && near(whole_circle(&curves(4.0, 4.0, 4))));
    // A part of one is round but no whole circle.
    for part in [rim(20, 4.0), curves(4.0, 4.0, 3)] {
        assert!(near(round_body(&part)) && whole_circle(&part).is_none());
    }
    for p in [dashed_line(rim(24, 4.0)), filled_area(rim(24, 4.0))] {
        assert!(whole_circle(&p).is_none());
    }
    // One curve, lines in a row, and a star.
    assert!(round_body(&curves(4.0, 4.0, 1)).is_none());
    let row = (0..8).map(|k| Segment::Line([k as f64, 0.0], [k as f64 + 1.0, 0.0])).collect();
    assert!(round_body(&Path { segments: row, ..line(0, [0.0; 2], [0.0; 2]) }).is_none());
    let mut star = rim(24, 4.0);
    star.segments[3] = Segment::Line(if let Segment::Line(a, _) = star.segments[3] { a } else { unreachable!() }, [30.0, 41.0]);
    assert!(round_body(&star).is_none());
}

#[test]
fn a_winding_is_a_whole_open_ring_larger_than_a_terminal() {
    assert!(oval(&curves(4.2, 3.2, 4)).is_some() && oval(&Path { segments: vec![Segment::Circle { c: [30.0, 40.0], r: 4.0 }], ..line(0, [0.0; 2], [0.0; 2]) }).is_some());
    // Filled, dashed, not closed, as small as a terminal, too long, and a box.
    assert!(oval(&filled_area(curves(4.2, 3.2, 4))).is_none() && oval(&dashed_line(curves(4.2, 3.2, 4))).is_none());
    assert!(oval(&curves(4.2, 3.2, 3)).is_none() && oval(&curves(1.2, 1.0, 4)).is_none() && oval(&curves(6.0, 3.0, 4)).is_none());
    assert!(oval(&rim(24, 4.0)).is_none());
}

#[test]
fn a_slanted_leg_leads_on_to_the_circle_of_a_motor() {
    let leg = || line(1, [24.0, 32.0], [27.0, 36.0]);
    let meets = |paths: Vec<Path>, dir: Dir| {
        let ids: Vec<usize> = (0..paths.len()).collect();
        meets_slanted_leg([24.0, 32.0], dir, &Page { paths, ..Page::default() }, &ids)
    };
    assert!(meets(vec![rim(24, 5.0), leg()], Dir::Up));
    // The conductor comes from where the leg goes, another line begins there, and the leg starts elsewhere or is upright.
    assert!(!meets(vec![rim(24, 5.0), leg()], Dir::Down));
    assert!(!meets(vec![rim(24, 5.0), leg(), line(2, [24.0, 32.0], [21.0, 36.0])], Dir::Up));
    assert!(!meets(vec![rim(24, 5.0), line(1, [24.0, 32.5], [27.0, 36.0])], Dir::Up));
    let above = |p: Point| Path { segments: vec![Segment::Circle { c: [24.0, 41.0], r: 5.0 }], ..line(0, p, p) };
    assert!(!meets(vec![above([0.0; 2]), line(1, [24.0, 32.0], [24.0, 36.0])], Dir::Up));
    // The circle of a terminal, one it ends before, and a part of a circle that is open where the leg ends.
    let small = Path { segments: vec![Segment::Circle { c: [27.6, 36.8], r: 1.0 }], ..line(0, [0.0; 2], [0.0; 2]) };
    assert!(!meets(vec![small, leg()], Dir::Up));
    assert!(!meets(vec![rim(24, 4.0), leg()], Dir::Up));
    assert!(!meets(vec![rim(12, 5.0), leg()], Dir::Up));
}

#[test]
fn a_cross_is_small_even_square_and_on_its_leg() {
    let cross = |c: Point, u: Point, v: Point| [([c[0] - u[0], c[1] - u[1]], [c[0] + u[0], c[1] + u[1]]), ([c[0] - v[0], c[1] - v[1]], [c[0] + v[0], c[1] + v[1]])];
    let leg: Stretch = ([30.0, 24.0], [30.0, 27.0]);
    let count = |leg: Stretch, x: [Stretch; 2]| crosses(&[leg, x[0], x[1]]).len();
    let at = [30.0, 27.0];
    assert_eq!(count(leg, cross(at, [0.7, 0.7], [0.7, -0.7])), 1);
    // Too small, too large, one line longer, not square to each other, and side by side.
    assert_eq!(count(leg, cross(at, [0.2, 0.2], [0.2, -0.2])), 0);
    assert_eq!(count(leg, cross(at, [1.6, 1.6], [1.6, -1.6])), 0);
    assert_eq!(count(leg, cross(at, [0.7, 0.7], [1.0, -1.0])), 0);
    assert_eq!(count(leg, cross(at, [0.9, 0.4], [0.9, -0.4])), 0);
    let [a, _] = cross(at, [0.7, 0.7], [0.7, -0.7]);
    let [_, b] = cross([30.4, 27.0], [0.7, 0.7], [0.7, -0.7]);
    assert_eq!(count(leg, [a, b]), 0);
    // The leg ends before the cross, begins behind it, or is as short as a dot.
    let x = cross(at, [0.7, 0.7], [0.7, -0.7]);
    assert_eq!(count(([30.0, 20.0], [30.0, 26.0]), x) + count(([30.0, 28.0], [30.0, 32.0]), x) + count(([30.0, 26.5], [30.0, 27.0]), x), 0);
    // So many slants are a pattern.
    let many: Vec<Stretch> = [leg].into_iter().chain((0..7).flat_map(|k| cross([30.0, 27.0 + 3.0 * k as f64], [0.7, 0.7], [0.7, -0.7]))).collect();
    assert!(crosses(&many).is_empty());
}

#[test]
fn only_the_lines_of_a_cross_are_taken_out() {
    let leg: Stretch = ([30.0, 24.0], [30.0, 30.0]);
    let (a, b) = (([29.3, 26.3], [30.7, 27.7]), ([30.7, 26.3], [29.3, 27.7]));
    let blade: Stretch = ([27.0, 23.0], [33.0, 31.0]);
    assert_eq!(without_crosses(&[leg, a, b, blade]), [leg, blade]);
    // A leg with its middle in the cross.
    let leg: Stretch = ([30.0, 25.5], [30.0, 28.5]);
    assert_eq!(without_crosses(&[leg, a, b]), [leg]);
}

#[test]
fn a_blade_before_a_cross_stands_on_its_leg_with_its_tip_beside_it() {
    let before = |foot: Point, tip: Point| stands_before((foot, tip), [30.0, 27.0], 1);
    assert!(before([30.0, 32.0], [28.0, 27.5]) && before([30.0, 20.0], [32.0, 26.5]));
    // Its foot beside the leg, its tip on the leg, too far beside it or far below the cross, lying across, and too long.
    assert!(!before([30.5, 32.0], [28.0, 27.5]) && !before([30.0, 32.0], [30.03, 27.5]));
    assert!(!before([30.0, 32.0], [24.0, 27.5]) && !before([30.0, 34.0], [28.0, 29.5]));
    assert!(!before([30.0, 28.0], [26.5, 26.5]) && !before([30.0, 43.0], [26.0, 27.5]));
}

#[test]
fn a_cross_between_two_blades_belongs_to_none() {
    let other = |foot: Point| line(70, [32.0, 27.5], foot);
    assert!(below_a_cross(vec![open_blade(54, 30.0), other([34.0, 36.0])]).contains(&2));
    assert!(!below_a_cross(vec![open_blade(54, 30.0), other([30.0, 36.0])]).contains(&2));
    // A filled area is no blade.
    assert_ne!(below_a_cross(vec![filled_area(open_blade(54, 30.0))]), [2]);
}

#[test]
fn a_dash_meets_a_blade_well_before_its_ends() {
    let wire = |a: Point, b: Point| wires::Wire { a, b, width: 0, color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let meets = |y: f64| {
        let w = Wiring { wires: vec![wire([26.3, y], [27.4, y])], net_of: vec![0], ..Wiring::default() };
        is_linkage(&w, &Pin { at: [27.4, y], wire: Some(0), dir: Some(Dir::Left) }, [30.0, 30.0], [28.5, 25.2], 1)
    };
    assert!(meets(27.0) && !meets(25.4) && !meets(29.8) && !meets(24.0) && !meets(31.0));
}

#[test]
fn rings_are_windings_by_twos_and_with_legs() {
    let ring = |z: usize, y: f64| {
        let moved = |s: &Segment| if let Segment::Bezier(q) = s { Segment::Bezier(q.map(|p| [p[0], p[1] - 40.0 + y])) } else { s.clone() };
        let p = curves(4.2, 3.2, 4);
        Path { segments: p.segments.iter().map(moved).collect(), z, ..p }
    };
    // Of each ring how many symbols there are at it.
    let symbols = |ys: &[f64], legs: bool| {
        let mut paths: Vec<Path> = ys.iter().enumerate().map(|(n, y)| ring(50 + n, *y)).collect();
        if legs {
            paths.extend(ys.iter().enumerate().map(|(n, y)| line(53 + n, [34.2, *y], [37.2, *y])));
        }
        paths.extend(ys.iter().enumerate().map(|(n, y)| line(100 + 40 * n, [if legs { 37.2 } else { 34.2 }, *y], [50.0, *y])));
        beside_conductors(paths, &[]).groups.iter().filter(|g| (0..ys.len()).any(|p| g.paths.contains(&p))).count()
    };
    assert_eq!(symbols(&[30.0, 35.3], true), 1);
    assert_eq!(symbols(&[30.0, 35.3, 40.6], true), 3);
    assert_eq!(symbols(&[30.0, 35.3], false), 2);
}

/// A dashed side as a printer writes it: a filled area for each dash of 2 and a gap of 1, all in one path.
fn filled_side(a: Point, b: Point) -> Path {
    let k = usize::from((b[1] - a[1]).abs() > (b[0] - a[0]).abs());
    let mut segments = Vec::new();
    let mut from = a[k];
    while from + 2.0 <= b[k] + 1e-9 {
        let (mut p, mut q) = (a, a);
        (p[k], p[1 - k], q[k], q[1 - k]) = (from, a[1 - k] - 0.1, from + 2.0, a[1 - k] + 0.1);
        segments.push(Segment::Rect(p, q));
        from += 3.0;
    }
    Path { segments, stroke: None, fill: Some([0; 3]), ..line(0, a, b) }
}

#[test]
fn an_outline_is_found_in_strokes_and_in_filled_dashes() {
    let (c, r) = ([[30.0, 20.0], [70.0, 20.0], [70.0, 50.0], [30.0, 50.0]], [30.0, 20.0, 70.0, 50.0]);
    let sides = [(c[0], c[1]), (c[3], c[2]), (c[0], c[3]), (c[1], c[2])];
    let found = |paths: Vec<Path>| dashed_outlines(&Page { width: 200.0, height: 100.0, paths, ..Page::default() });
    let stroke = |l: &Stretch| {
        let mut p = line(0, l.0, l.1);
        p.stroke.as_mut().unwrap().dash = vec![2.0, 1.0];
        p
    };
    assert_eq!(found(sides.iter().map(stroke).collect()), [r]);
    let filled = found(sides.iter().map(|l| filled_side(l.0, l.1)).collect());
    assert!(filled.len() == 1 && (0..4).all(|k| (filled[0][k] - r[k]).abs() <= TOUCH), "{filled:?}");
    // Three sides, and solid ones.
    assert!(found(sides[..3].iter().map(stroke).collect()).is_empty());
    assert!(found(sides.iter().map(|l| line(0, l.0, l.1)).collect()).is_empty());
}

#[test]
fn a_line_between_the_terminals_of_a_device_within_its_outline_is_no_conductor() {
    // Two terminals at (50, 24) and (50, 46) with lines to y = 20 and y = 50, and the line between them.
    let ring = |y: f64| Path { segments: vec![Segment::Circle { c: [50.0, y], r: 0.7 }], ..line(200, [0.0; 2], [0.0; 2]) };
    let paths = vec![ring(24.0), line(201, [50.0, 20.0], [50.0, 23.3]), ring(46.0), line(203, [50.0, 46.7], [50.0, 50.0]), line(0, [50.0, 24.7], [50.0, 45.3])];
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &(0..4).collect());
    let pin = |y: f64, dir: Dir| Pin { at: [50.0, y], wire: Some(0), dir: Some(dir) };
    let mut groups = vec![
        Group { frame: [49.3, 20.0, 50.7, 24.7], paths: vec![0, 1], pins: vec![pin(24.7, Dir::Down)], mark: false },
        Group { frame: [49.3, 45.3, 50.7, 50.0], paths: vec![2, 3], pins: vec![pin(45.3, Dir::Up)], mark: false },
    ];
    let net = w.net_of[0];
    assert!(is_inside_device(&page, &groups, &w, net, &[[30.0, 20.0, 70.0, 50.0]]));
    // The outline of a cabinet, farther out than the terminals, and one that ends between them.
    assert!(!is_inside_device(&page, &groups, &w, net, &[[30.0, 10.0, 70.0, 60.0]]));
    assert!(!is_inside_device(&page, &groups, &w, net, &[[30.0, 20.0, 70.0, 40.0]]));
    assert!(!is_inside_device(&page, &groups, &w, net, &[]));
    // It leads to something else in the device as well.
    groups[1].paths = vec![2];
    assert!(!is_inside_device(&page, &groups, &w, net, &[[30.0, 20.0, 70.0, 50.0]]));
}

/// Two bodies above each other, connected at (50, 20) and (50, 45), with leads from (50, 26) to (50, 30) and from there to
/// (50, 34). The places where they are connected with each other when that is changed.
fn lead_at_lead(change: impl Fn(&mut Page, &mut Drawing)) -> Vec<(usize, Point)> {
    let body = |z: usize, y: f64| Path { segments: vec![Segment::Rect([48.0, y], [52.0, y + 5.0])], ..line(z, [0.0; 2], [0.0; 2]) };
    let paths = vec![body(0, 21.0), line(1, [50.0, 26.0], [50.0, 30.0]), line(2, [50.0, 30.0], [50.0, 34.0]), body(3, 34.0)];
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let pin = |at: Point| Pin { at, wire: None, dir: None };
    let groups = vec![
        Group { frame: [48.0, 20.0, 52.0, 30.0], paths: vec![0, 1], pins: vec![pin([50.0, 20.0])], mark: false },
        Group { frame: [48.0, 30.0, 52.0, 45.0], paths: vec![2, 3], pins: vec![pin([50.0, 45.0])], mark: false },
    ];
    let mut d = Drawing { groups, ..Drawing::default() };
    change(&mut page, &mut d);
    lead_to_lead(&page, &d).into_iter().map(|(g, p)| (g, p.at)).collect()
}

#[test]
fn symbols_right_at_each_other_are_connected_where_their_leads_meet() {
    assert_eq!(lead_at_lead(|_, _| {}), [(0, [50.0, 30.0]), (1, [50.0, 30.0])]);
    // Beside each other, with a gap, and dashed like a mechanical line.
    assert!(lead_at_lead(|page, _| page.paths[2].segments = vec![Segment::Line([50.5, 30.0], [50.5, 34.0])]).is_empty());
    assert!(lead_at_lead(|page, _| page.paths[2].segments = vec![Segment::Line([50.0, 30.5], [50.0, 34.0])]).is_empty());
    assert!(lead_at_lead(|page, _| page.paths[2].stroke.as_mut().unwrap().dash = vec![2.0, 1.0]).is_empty());
    // A line across the end, one of them connected there already, one without any connection, and a third symbol there.
    assert!(lead_at_lead(|page, d| { page.paths.push(line(4, [50.0, 30.0], [52.0, 30.0])); d.groups[0].paths.push(4); }).is_empty());
    assert!(lead_at_lead(|_, d| d.groups[1].pins[0].at = [50.0, 30.0]).is_empty());
    assert!(lead_at_lead(|_, d| d.groups[1].pins.clear()).is_empty());
    assert!(lead_at_lead(|_, d| d.groups.push(Group { frame: [50.0, 29.0, 53.0, 31.0], pins: vec![Pin { at: [50.0, 30.0], wire: None, dir: None }], ..Group::default() })).is_empty());
}

#[test]
fn edges_close_to_each_other_are_no_leads() {
    // The same twice, 1 mm and 5 mm beside it.
    let twice = |by: f64| lead_at_lead(|page, d| {
        page.paths.extend([line(4, [50.0 + by, 26.0], [50.0 + by, 30.0]), line(5, [50.0 + by, 30.0], [50.0 + by, 34.0])]);
        d.groups[0].paths.push(4);
        d.groups[1].paths.push(5);
    }).len();
    assert_eq!((twice(1.0), twice(5.0)), (0, 4));
}

#[test]
fn a_conductor_ends_at_the_outer_edge_of_the_line_around_a_motor() {
    let motor = |pen: f64| {
        let mut p = Path { segments: vec![Segment::Circle { c: [50.0, 50.0], r: 7.5 }], ..line(500, [0.0; 2], [0.0; 2]) };
        p.stroke.iter_mut().for_each(|s| s.width = pen);
        p
    };
    // 0.23 mm outside the circle, and as far inside.
    let y = 50.0 - (7.73f64 * 7.73 - 25.0).sqrt();
    let inside = 50.0 - (7.27f64 * 7.27 - 25.0).sqrt();
    assert!(meets_rim([45.0, y], Dir::Up, &motor(0.25)));
    assert!(!meets_rim([45.0, y], Dir::Up, &motor(0.0)) && !meets_rim([45.0, inside], Dir::Up, &motor(0.25)));
    // A thick line does not reach farther and farther.
    assert!(!meets_rim([45.0, y - 0.5], Dir::Up, &motor(2.0)));
}

/// A switch with a fuse in its blade whose paths are changed: the conductors 0 and 1, the bar 2 with its leg 8, the leg 3 of
/// the blade 9. Whether the symbol of the blade has the bar.
fn with_its_bar(change: impl Fn(&mut Vec<Path>)) -> bool {
    let c = [[27.4, 21.9], [29.4, 21.3], [30.7, 26.1], [28.8, 26.7]];
    let mut paths = vec![line(0, [30.0, 5.0], [30.0, 19.0]), line(20, [30.0, 29.0], [30.0, 60.0]), line(300, [29.0, 20.0], [31.0, 20.0]), line(301, [30.0, 28.0], [30.0, 29.0])];
    paths.extend((0..4).map(|k| line(302 + k, c[k], c[(k + 1) % 4])));
    paths.extend([line(306, [30.0, 19.0], [30.0, 20.0]), line(307, [27.5, 19.5], [30.0, 28.0])]);
    change(&mut paths);
    beside_conductors(paths, &[]).groups.iter().any(|g| g.paths.contains(&9) && g.paths.contains(&2))
}

#[test]
fn the_fixed_side_of_a_switch_is_a_short_bar_across_its_leg() {
    let set = |k: usize, a: Point, b: Point| move |p: &mut Vec<Path>| p[k] = line(p[k].z, a, b);
    assert!(with_its_bar(|_| {}) && with_its_bar(set(8, [30.0, 20.0], [30.0, 19.0])));
    // A filled bar, a slanted one, a long one, and a long leg.
    assert!(!with_its_bar(|p| p[2].fill = Some(Default::default())));
    assert!(!with_its_bar(set(2, [29.0, 19.7], [31.0, 20.3])));
    assert!(!with_its_bar(set(2, [28.2, 20.0], [31.8, 20.0])));
    assert!(!with_its_bar(|p| { p[8] = line(306, [30.0, 16.0], [30.0, 20.0]); p[0] = line(0, [30.0, 5.0], [30.0, 16.0]); }));
}

#[test]
fn the_blade_of_a_switch_stands_on_its_leg_in_line_with_the_bar() {
    let blade = |tip: Point, root: Point, leg: [Point; 2]| with_its_bar(|p| {
        p[9] = line(307, tip, root);
        p[3] = line(301, leg[0], leg[1]);
        p[1] = line(20, leg[1], [leg[1][0], 60.0]);
    });
    let (tip, root, leg) = ([27.5, 19.5], [30.0, 28.0], [[30.0, 28.0], [30.0, 29.0]]);
    assert!(blade(tip, root, leg));
    // Its tip too far beside the bar, and right above it.
    assert!(!blade([24.5, 19.5], root, leg) && !blade([29.1, 19.3], root, leg));
    // Its foot beside the line of the leg, and too close to the bar.
    assert!(!blade(tip, [30.6, 28.0], [[30.6, 28.0], [30.6, 29.0]]));
    assert!(!blade(tip, [30.0, 21.5], [[30.0, 21.5], [30.0, 22.5]]));
    // No leg goes on from its foot: one to the side, one back to the bar, and one farther down.
    assert!(!blade(tip, root, [root, [31.0, 28.0]]) && !blade(tip, root, [root, [30.0, 27.0]]) && !blade(tip, root, [[30.0, 30.0], [30.0, 31.0]]));
}

#[test]
fn a_bar_between_two_blades_belongs_to_none() {
    assert!(!with_its_bar(|p| p.extend([line(308, [32.5, 19.5], [30.0, 33.0]), line(309, [30.0, 33.0], [30.0, 34.0])])));
}

#[test]
fn a_loose_piece_of_a_linkage_has_its_next_dash_right_before_it() {
    // A hook left of a device and the dash that leads on to it, both changed.
    let real = |piece: &[Stretch], dash: Stretch, width: f64| {
        let mut paths: Vec<Path> = piece.iter().enumerate().map(|(k, l)| line(200 + k, l.0, l.1)).collect();
        let c = [[24.0, 21.0], [30.0, 21.0], [30.0, 27.0], [24.0, 27.0]];
        paths.push(Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(310, c[0], c[1]) });
        let mut next = line(311, dash.0, dash.1);
        next.stroke.iter_mut().for_each(|s| s.width = width);
        paths.extend([next, line(0, [27.0, 5.0], [27.0, 21.0]), line(20, [27.0, 27.0], [27.0, 60.0])]);
        let d = beside_conductors(paths, &[]);
        d.wiring.wires.iter().enumerate().any(|(k, l)| from_line([20.5, 24.0], l.a, l.b) <= TOUCH && d.wiring.nets[d.wiring.net_of[k]].real)
    };
    let hook: [Stretch; 2] = [([20.0, 21.0], [20.0, 24.0]), ([20.0, 24.0], [21.0, 24.0])];
    let dash = ([21.7, 24.0], [24.0, 24.0]);
    assert!(!real(&hook, dash, 0.25));
    // One of another width, and one farther away than the gaps of a dashed line.
    assert!(real(&hook, dash, 0.5) && real(&hook, ([22.8, 24.0], [24.0, 24.0]), 0.25));
}

#[test]
fn only_a_throw_like_that_of_the_blade_is_the_other_one() {
    let (up, right) = (([27.2, 27.2], [27.2, 25.8]), [([31.4, 27.2], [32.8, 27.2]), ([32.8, 27.2], [32.8, 5.0])]);
    let found = |tip: Point, left: &[Stretch]| at_the_blade(tip, &[left, &right[..]].concat()).len();
    let (tip, hook) = ([27.9, 26.8], ([27.2, 27.2], [28.6, 27.2]));
    assert_eq!(found(tip, &[hook, up]), 1);
    // The hook at the left turns down or not at all, is longer, and lies higher than the blade.
    assert_eq!(found(tip, &[hook, ([27.2, 27.2], [27.2, 28.6])]), 0);
    assert_eq!(found(tip, &[hook]), 0);
    assert_eq!(found(tip, &[([26.4, 27.2], [28.6, 27.2]), ([26.4, 27.2], [26.4, 25.8])]), 0);
    assert_eq!(found([27.9, 28.4], &[hook, up]), 0);
}

/// A terminal at (50, 30) on a conductor with a leg down to another one, whose paths are changed: circle, leg, its line along
/// the conductor and both conductors. What is drawn from 200 on is the symbol. Whether it is connected with the one it stands on.
fn stands_on_bar(change: impl Fn(&mut Vec<Path>)) -> bool {
    let ring = Path { segments: vec![Segment::Circle { c: [50.0, 30.0], r: 0.7 }], ..line(200, [0.0; 2], [0.0; 2]) };
    let mut paths = vec![ring, line(201, [50.0, 30.7], [50.0, 33.0]), line(202, [49.0, 30.0], [51.0, 30.0]), line(0, [5.0, 30.0], [95.0, 30.0]), line(1, [50.0, 33.0], [50.0, 60.0])];
    change(&mut paths);
    let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let own: Vec<usize> = (0..page.paths.len()).filter(|k| page.paths[*k].z >= 200).collect();
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let mut w = wires::recognise(&all, &[], &BTreeSet::from([250]), &own.iter().copied().collect());
    w.nets.iter_mut().for_each(|n| n.real = true);
    let wire = w.ends.iter().find(|e| dist(e.at, [50.0, 33.0]) <= TOUCH).map(|e| e.wire);
    assert!(wire.is_some());
    let groups = vec![Group { frame: [49.0, 29.3, 51.0, 33.0], paths: own, pins: vec![Pin { at: [50.0, 33.0], wire, dir: Some(Dir::Down) }], mark: false }];
    !on_bars(&page, &Drawing { groups, wiring: w, ..Drawing::default() }).is_empty()
}

#[test]
fn a_symbol_on_a_conductor_is_a_terminal_only_when_it_is_drawn_as_one() {
    let set = |k: usize, a: Point, b: Point| move |p: &mut Vec<Path>| p[k] = line(p[k].z, a, b);
    assert!(stands_on_bar(|_| {}));
    // The leg ends before the circle, and the line of its own lies beside the conductor or beside the circle.
    assert!(!stands_on_bar(set(1, [50.0, 32.0], [50.0, 33.0])));
    assert!(!stands_on_bar(set(2, [49.0, 30.4], [51.0, 30.4])) && !stands_on_bar(set(2, [52.0, 30.0], [54.0, 30.0])));
    // A filled area or a slanted line belongs to it as well.
    assert!(!stands_on_bar(|p| p.push(Path { fill: Some(Default::default()), ..line(203, [49.0, 31.0], [51.0, 31.0]) })));
    assert!(!stands_on_bar(|p| p.push(line(203, [49.0, 31.0], [51.0, 29.0]))));
    // Another conductor ends there, and both are one.
    assert!(!stands_on_bar(|p| p.push(line(2, [50.0, 5.0], [50.0, 30.0]))));
    assert!(!stands_on_bar(|p| p.extend([line(2, [50.0, 60.0], [5.0, 60.0]), line(3, [5.0, 60.0], [5.0, 30.0])])));
}

#[test]
fn leads_meet_only_at_the_edges_of_two_symbols_from_both_sides() {
    let wired = |from: f64, real: bool| lead_at_lead(|_, d| {
        d.wiring.wires = vec![wires::Wire { a: [from, 30.0], b: [90.0, 30.0], width: 0, color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: !real }];
        d.wiring.nets = vec![wires::Net { wires: vec![0], ends: Vec::new(), real }];
        d.wiring.net_of = vec![0];
    }).len();
    // A conductor ends there, one that is none, and one elsewhere.
    assert_eq!((wired(50.0, true), wired(50.0, false), wired(60.0, true)), (0, 2, 2));
    let none = |change: &dyn Fn(&mut Page, &mut Drawing)| lead_at_lead(change).is_empty();
    // A mark, a lead as short as a dot, and one that ends within its symbol.
    assert!(none(&|_, d| d.groups[0].mark = true));
    assert!(none(&|page, _| page.paths[1].segments = vec![Segment::Line([50.0, 29.7], [50.0, 30.0])]));
    assert!(none(&|_, d| d.groups[0].frame[3] = 32.0));
    // The other one comes from the side, and from the same side.
    assert!(none(&|page, d| { page.paths[2].segments = vec![Segment::Line([50.0, 30.0], [54.0, 30.0])]; d.groups[1].frame[0] = 50.0; }));
    assert!(none(&|page, d| { page.paths[2].segments = vec![Segment::Line([50.0, 25.0], [50.0, 30.0])]; d.groups[1].frame = [48.0, 15.0, 52.0, 30.0]; }));
}

#[test]
fn a_reference_before_something_else_than_a_contact_shown_again_stays() {
    let set = |k: usize, a: Point, b: Point| move |p: &mut Vec<Path>, _: &mut Vec<crate::page::Text>| p[k] = line(p[k].z, a, b);
    // The other leg is longer, and no blade is there.
    assert_eq!(shown_again(set(1, [28.0, 50.0], [33.5, 50.0])), 1);
    assert_eq!(shown_again(|p, _| { p.remove(2); }), 1);
    // The legs are farther apart than in a contact, and not in one line.
    assert_eq!(shown_again(|p, _| { p[1] = line(1, [33.0, 50.0], [37.0, 50.0]); p[2] = line(2, [28.5, 51.5], [33.0, 50.0]); }), 1);
    assert_eq!(shown_again(|p, _| { p[1] = line(1, [28.0, 51.0], [32.0, 51.0]); p[2] = line(2, [23.5, 52.5], [28.0, 51.0]); }), 1);
}

/// The same device as above with two terminals and the line between them, changed. Whether the line is one within it.
fn within_outline(change: impl Fn(&mut Page, &mut Vec<Group>, &mut Wiring)) -> bool {
    let ring = |y: f64| Path { segments: vec![Segment::Circle { c: [50.0, y], r: 0.7 }], ..line(200, [0.0; 2], [0.0; 2]) };
    let paths = vec![ring(24.0), line(201, [50.0, 20.0], [50.0, 23.3]), ring(46.0), line(203, [50.0, 46.7], [50.0, 50.0]), line(0, [50.0, 24.7], [50.0, 45.3])];
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
    let mut w = wires::recognise(&all, &[], &BTreeSet::from([250]), &(0..4).collect());
    let pin = |y: f64| Pin { at: [50.0, y], wire: Some(0), dir: None };
    let mut groups = vec![
        Group { frame: [49.3, 20.0, 50.7, 24.7], paths: vec![0, 1], pins: vec![pin(24.7)], mark: false },
        Group { frame: [49.3, 45.3, 50.7, 50.0], paths: vec![2, 3], pins: vec![pin(45.3)], mark: false },
    ];
    change(&mut page, &mut groups, &mut w);
    is_inside_device(&page, &groups, &w, 0, &[[30.0, 20.0, 70.0, 50.0]])
}

#[test]
fn a_line_within_an_outline_that_leads_elsewhere_stays_a_conductor() {
    assert!(within_outline(|_, _, _| {}));
    // It leads out of the device, or to nothing.
    assert!(!within_outline(|_, _, w| w.wires[0].b = [80.0, 45.3]));
    assert!(!within_outline(|_, g, _| g.iter_mut().for_each(|g| g.pins.clear())));
    // A larger circle, a dot of one, two of them, and one beside its line.
    let round = |x: f64, r: f64| move |page: &mut Page, _: &mut Vec<Group>, _: &mut Wiring| page.paths[0].segments = vec![Segment::Circle { c: [x, 24.0], r }];
    assert!(!within_outline(round(50.0, 1.5)) && !within_outline(round(50.0, 0.3)) && !within_outline(round(50.5, 0.7)));
    assert!(!within_outline(|_, g, _| g[0].paths.push(2)));
    // A symbol elsewhere is none of its ends.
    assert!(within_outline(|_, g, _| g.push(Group { pins: vec![Pin { at: [90.0, 30.0], wire: None, dir: None }], ..Group::default() })));
}

#[test]
fn filled_dashes_make_an_outline_only_when_their_ends_meet() {
    let sides = [([30.0, 20.0], [71.0, 20.0]), ([30.0, 50.0], [71.0, 50.0]), ([30.0, 20.0], [30.0, 49.0]), ([71.0, 20.0], [71.0, 49.0])];
    let found = |k: usize, a: Point, b: Point| {
        let mut sides = sides;
        sides[k] = (a, b);
        dashed_outlines(&Page { width: 200.0, height: 100.0, paths: sides.iter().map(|l| filled_side(l.0, l.1)).collect(), ..Page::default() }).len()
    };
    assert_eq!(found(0, sides[0].0, sides[0].1), 1);
    // The upper or the lower side is moved along, and one at the left begins too late, ends too early or stands apart.
    assert_eq!(found(0, [40.0, 20.0], [81.0, 20.0]) + found(1, [40.0, 50.0], [81.0, 50.0]), 0);
    assert_eq!(found(2, [30.0, 29.0], [30.0, 49.0]) + found(2, [30.0, 20.0], [30.0, 40.0]) + found(2, [36.0, 20.0], [36.0, 49.0]), 0);
}

/// The device that goes on beyond dashes, changed, and what else is drawn: whether it becomes one outline, and how many of
/// these further lines stay as they are.
fn outline_beyond(change: impl Fn(&mut Vec<Path>), more: &[Stretch]) -> (bool, usize) {
    let mut paths = goes_on_beyond_dashes();
    change(&mut paths);
    let n = paths.len();
    paths.extend(more.iter().enumerate().map(|(k, l)| line(900 + 20 * k, l.0, l.1)));
    let mut page = Page { width: 297.0, height: 210.0, paths, ..Page::default() };
    join_boxes_that_go_on(&mut page);
    let same = page.paths[n..].iter().zip(more).filter(|(p, l)| p.role == Role::Open && only_line(p) == Some(**l)).count();
    (page.paths.iter().any(closed), same)
}

#[test]
fn an_outline_beyond_dashes_has_both_sides_an_edge_and_fields_between_them() {
    let none = |change: &dyn Fn(&mut Vec<Path>)| !outline_beyond(change, &[]).0;
    assert_eq!(outline_beyond(|_| {}, &[]), (true, 0));
    let set = |k: usize, a: Point, b: Point| move |p: &mut Vec<Path>| p[k] = line(p[k].z, a, b);
    // A side ends before the edge, and the edge goes on above or below as a conductor does.
    assert!(none(&set(3, [30.0, 80.0], [130.0, 80.0])));
    assert!(none(&set(4, [150.0, 30.0], [150.0, 80.0])) && none(&set(4, [150.0, 40.0], [150.0, 95.0])));
    // The edge is dashed by its pen, filled, or known as a conductor.
    assert!(none(&|p| p[4].stroke.as_mut().unwrap().dash = vec![2.0, 1.0]));
    assert!(none(&|p| p[4].fill = Some(Default::default())) && none(&|p| p[4].role = Role::Conductor));
    // Fields that reach one side only, and those beyond the edge or before the dashes.
    let fields = |f: fn(Stretch) -> Stretch| move |p: &mut Vec<Path>| for p in p.iter_mut().filter(|p| (50..300).contains(&p.z)) {
        let (a, b) = f(only_line(p).unwrap());
        p.segments = vec![Segment::Line(a, b)];
    };
    assert!(!none(&fields(|l| l)));
    assert!(none(&fields(|(a, b)| (a, [b[0], b[1] - 1.0]))) && none(&fields(|(a, b)| ([a[0], a[1] + 1.0], b))));
    assert!(none(&fields(|(a, b)| ([a[0] + 100.0, a[1]], [b[0] + 100.0, b[1]]))));
    assert!(none(&fields(|(a, b)| ([a[0] - 110.0, a[1]], [b[0] - 110.0, b[1]]))));
}

#[test]
fn conductors_in_line_with_an_outline_beyond_dashes_are_no_part_of_it() {
    // Above and below its edge, right of its sides, and short lines within it that are no fields.
    for l in [([150.0, 20.0], [150.0, 30.0]), ([150.0, 90.0], [150.0, 100.0]), ([160.0, 40.0], [200.0, 40.0]), ([160.0, 80.0], [200.0, 80.0]), ([80.0, 52.0], [80.0, 57.0]), ([80.0, 60.0], [85.0, 60.0])] {
        assert_eq!(outline_beyond(|_| {}, &[l]), (true, 1), "{l:?}");
    }
}

#[test]
fn a_blade_changes_only_between_the_corners_of_two_throws() {
    // The hooks from `left` and `right` on, both turned up or down, and what else is drawn.
    let found = |tip: Point, left: f64, right: f64, turned: f64, more: &[Stretch]| {
        let far = if turned < 0.0 { 5.0 } else { 60.0 };
        let hooks = [([left, 27.2], [left + 1.4, 27.2]), ([left, 27.2], [left, 27.2 + 1.4 * turned]), ([right, 27.2], [right + 1.4, 27.2]), ([right + 1.4, 27.2], [right + 1.4, far])];
        at_the_blade(tip, &[&hooks[..], more].concat()).len()
    };
    assert_eq!(found([27.9, 26.8], 27.2, 31.4, -1.0, &[]), 1);
    // Both turn to the side of the root.
    assert_eq!(found([27.9, 26.8], 27.2, 31.4, 1.0, &[]), 0);
    // The root is beside both of them.
    assert_eq!(found([31.2, 26.8], 30.5, 34.7, -1.0, &[]) + found([24.6, 26.8], 23.9, 28.1, -1.0, &[]), 0);
    // The conductor goes on both ways.
    assert_eq!(found([27.9, 26.8], 27.2, 31.4, -1.0, &[([32.8, 27.2], [32.8, 60.0])]), 0);
}

#[test]
fn a_core_number_beside_a_slant_is_no_potential() {
    // A conductor from the slant at (20, 30) to a box at (50, 30), and the text at the tip of the slant.
    let potential = |name: &str| {
        let c = [[50.0, 27.0], [58.0, 27.0], [58.0, 33.0], [50.0, 33.0]];
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
        let d = beside_conductors(vec![body, line(100, [20.0, 30.0], [50.0, 30.0]), line(200, [20.0, 30.0], [18.7, 28.7])], &[(name, [17.5, 28.6])]);
        d.interruptions.iter().any(|i| i.name.as_deref() == Some(name))
    };
    for name in ["L1", "N", "PE", "24V", "+24V", "-24V", "0V"] {
        assert!(potential(name), "{name}");
    }
    for name in ["1", "12", "BK", "GNYE", "-W1", "-X1"] {
        assert!(!potential(name), "{name}");
    }
}

#[test]
fn a_conductor_goes_on_at_a_large_narrow_arrow() {
    // Arms of 3.35 mm, each a path of its own, at the end of a conductor from a device, with a reference above it.
    let sheet = |half: f64, width: f64| {
        let c = [[20.0, 15.0], [30.0, 15.0], [30.0, 25.0], [20.0, 25.0]];
        let mut paths = vec![Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) }];
        paths.extend([line(50, [30.0, 20.0], [90.0, 20.0]), line(51, [87.0, 20.0 - half], [90.0, 20.0]), line(52, [90.0, 20.0], [87.0, 20.0 + half])]);
        paths.extend((0..4).map(|k| line(100 + 30 * k, [100.0 + 10.0 * k as f64, 45.0], [100.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(300, [100.0, 45.0], [130.0, 45.0]));
        let mut page = Page { width: 200.0, height: 100.0, paths, texts: vec![crate::page::Text { text: "7 /2.3".into(), at: [80.0, 18.0], size: 2.5, width: 8.0, sure: true, ..Default::default() }], ..Page::default() };
        page.paths.iter_mut().filter_map(|p| p.stroke.as_mut()).for_each(|s| s.width = width);
        join_arrows(&mut page);
        recognise(&page).interruptions.len()
    };
    assert_eq!(sheet(1.5, 0.25), 1);
    // The corner of a triangle with even sides.
    assert_eq!(sheet(1.9, 0.25), 0);
    // The arrow of a bus.
    assert_eq!(sheet(1.5, 0.76), 0);
}

#[test]
fn an_arrow_into_a_device_is_no_interruption_named_by_its_connection() {
    let c = [[20.0, 30.0], [60.0, 30.0], [60.0, 60.0], [20.0, 60.0]];
    let mut paths = vec![Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) }];
    paths.extend([line(50, [40.0, 10.0], [40.0, 30.0]), line(51, [38.5, 27.5], [40.0, 30.0]), line(52, [40.0, 30.0], [41.5, 27.5])]);
    paths.extend((0..4).map(|k| line(100 + 30 * k, [100.0 + 10.0 * k as f64, 45.0], [100.0 + 10.0 * k as f64, 60.0])));
    paths.push(line(300, [100.0, 45.0], [130.0, 45.0]));
    let text = |text: &str, at| crate::page::Text { text: text.into(), at, size: 2.5, width: 2.0, sure: true, ..Default::default() };
    let mut page = Page { width: 200.0, height: 100.0, paths, texts: vec![text("L", [39.0, 34.0])], ..Page::default() };
    join_arrows(&mut page);
    assert!(recognise(&page).interruptions.is_empty());
}

/// What the conductor at (30, 30) to (30, 60) with a triangle on a lead at its lower end says, the reference at `at`.
fn long_arrow(text: &str, at: Point) -> Vec<(String, Option<String>)> {
    let tip = [[28.9, 62.0], [31.1, 62.0], [30.0, 65.0]];
    let arrow = Path { segments: (0..3).map(|k| Segment::Line(tip[k], tip[(k + 1) % 3])).collect(), ..line(200, tip[0], tip[1]) };
    let c = [[27.0, 24.0], [33.0, 24.0], [33.0, 30.0], [27.0, 30.0]];
    let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
    let d = beside_conductors(vec![body, line(100, [30.0, 30.0], [30.0, 60.0]), line(201, [30.0, 60.0], [30.0, 62.0]), arrow], &[(text, at)]);
    d.interruptions.iter().map(|i| (i.target.clone(), i.name.clone())).collect()
}

#[test]
fn the_reference_beyond_a_long_arrow_is_that_of_its_conductor() {
    assert_eq!(long_arrow("/24.1", [28.0, 70.5]), [("/24.1".to_string(), None)]);
    // Farther away, and a text that is no reference.
    assert!(long_arrow("/24.1", [28.0, 75.0]).is_empty());
    assert!(long_arrow("-K1", [28.0, 70.5]).iter().all(|l| l.0.is_empty()));
}

#[test]
fn a_supply_at_the_open_end_of_its_conductor_comes_in_there() {
    // A conductor from the open end at (20, 30) to a box.
    let found = |texts: &[(&str, Point)], more: Vec<Path>| {
        let c = [[50.0, 27.0], [58.0, 27.0], [58.0, 33.0], [50.0, 33.0]];
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
        let d = beside_conductors([vec![body, line(100, [20.0, 30.0], [50.0, 30.0])], more].concat(), texts);
        d.interruptions.iter().map(|i| (i.name.clone().unwrap_or_default(), i.target.clone(), i.leaves)).collect::<Vec<_>>()
    };
    for name in ["L1", "N", "PE"] {
        assert_eq!(found(&[(name, [16.5, 30.7])], Vec::new()), [(name.to_string(), String::new(), false)]);
    }
    // Another text, one beside the line of the conductor, one far from its end, and with a line that stands there.
    assert!(found(&[("X7", [16.5, 30.7])], Vec::new()).is_empty());
    assert!(found(&[("L1", [16.5, 34.0])], Vec::new()).is_empty());
    assert!(found(&[("L1", [8.0, 30.7])], Vec::new()).is_empty());
    assert!(found(&[("L1", [16.5, 30.7])], vec![line(300, [20.0, 27.0], [20.0, 33.0])]).is_empty());
}

/// A contact closed at rest between two conductors: its blade, its hook at the end of the leg, and the other leg.
fn at_rest(hook: usize) -> Vec<Path> {
    vec![line(0, [30.0, 10.0], [30.0, 30.0]), line(100, [30.0, 30.0], [30.0, 32.6]), line(hook, [30.0, 32.6], [27.6, 32.6]), line(102, [30.0, 38.0], [27.1, 32.2]), line(103, [30.0, 38.0], [30.0, 40.6]), line(200, [30.0, 40.6], [30.0, 60.0])]
}

#[test]
fn the_hook_and_the_leg_of_a_contact_at_rest_are_one_path_with_its_blade() {
    let joined = |paths: Vec<Path>| {
        let mut page = Page { width: 200.0, height: 150.0, paths, ..Page::default() };
        join_hooks(&mut page);
        page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>()
    };
    assert_eq!(joined(at_rest(101)), [1, 3, 1, 1]);
    // The leg and its hook in one path.
    let mut one = at_rest(101);
    let hook = one.remove(2);
    one[1].segments.extend(hook.segments);
    assert_eq!(joined(one), [1, 3, 1, 1]);
    // The line that couples it to another one runs over it.
    assert_eq!(joined([at_rest(101), vec![line(104, [20.0, 35.3], [31.0, 35.3])]].concat()), [1, 3, 1, 1, 1]);
    // Drawn at another time, a hook on the other side, nothing that goes on, and a conductor over the contact.
    assert_eq!(joined(at_rest(150)).len(), 6);
    let mut other = at_rest(101);
    other[2] = line(101, [30.0, 32.6], [32.4, 32.6]);
    assert_eq!(joined(other).len(), 6);
    assert_eq!(joined(at_rest(101)[1..].to_vec()).len(), 5);
    assert_eq!(joined([at_rest(101), vec![line(300, [30.0, 10.0], [30.0, 60.0])]].concat()).len(), 7);
}

#[test]
fn the_sides_of_boxes_and_cells_of_a_table_are_no_leads() {
    // A line across between both, solid and dashed as the edge of a cabinet.
    let across = |dash: Vec<f64>| lead_at_lead(|page, _| {
        let mut l = line(4, [40.0, 30.0], [60.0, 30.0]);
        l.stroke.as_mut().unwrap().dash = dash.clone();
        page.paths.push(l);
    }).len();
    assert_eq!((across(Vec::new()), across(vec![2.0, 1.0])), (0, 2));
    // A conductor drawn over both leads.
    assert_eq!(lead_at_lead(|page, _| page.paths.push(line(4, [50.0, 27.0], [50.0, 33.0]))).len(), 2);
    // A conductor squarely at the line itself when that is the side of a box, at a lead, and one in line with the side.
    let with = |left: f64, dir| lead_at_lead(|_, d| {
        d.groups[0].frame[0] = left;
        d.groups[0].pins.push(Pin { at: [50.0, 28.0], wire: None, dir: Some(dir) });
    }).len();
    assert_eq!((with(50.0, Dir::Left), with(48.0, Dir::Left), with(50.0, Dir::Up)), (0, 2, 2));
}

#[test]
fn a_conductor_that_ends_a_pen_before_the_leg_of_a_contact_goes_on_from_it() {
    let parts = |end: Point| {
        let mut paths = at_rest(101);
        paths[0] = line(0, [end[0], 10.0], end);
        let mut page = Page { width: 200.0, height: 150.0, paths, ..Page::default() };
        join_hooks(&mut page);
        page.paths.len()
    };
    assert_eq!(parts([30.0, 29.73]), 4);
    // Farther away, and beside the leg.
    assert_eq!((parts([30.0, 29.3]), parts([30.25, 29.9])), (6, 6));
}

/// A box with connections that begin inside it, from `inner` to `outer`, and conductors that go on from them.
fn leads_in_box(at: &[f64], inner: f64, outer: f64) -> Vec<Path> {
    let c = [[20.0, 20.0], [50.0, 20.0], [50.0, 50.0], [20.0, 50.0]];
    let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
    let leads = at.iter().enumerate().map(|(k, y)| line(1 + k, [inner, *y], [outer, *y]));
    let conductors = at.iter().enumerate().map(|(k, y)| line(200 + k, [outer, *y], [57.0 + 40.0, *y]));
    [vec![body], leads.collect(), conductors.collect()].concat()
}

#[test]
fn connections_that_begin_in_a_box_are_its_legs_outside() {
    let parted = |paths: Vec<Path>| {
        let mut page = Page { width: 200.0, height: 150.0, paths, ..Page::default() };
        part_leads(&mut page);
        page.paths
    };
    let paths = parted(leads_in_box(&[25.0, 35.0], 42.0, 52.0));
    let spans: Vec<(Stretch, bool)> = paths[1..5].iter().filter_map(|p| Some((only_line(p)?, p.role == Role::Apart))).collect();
    assert_eq!(spans, [(([42.0, 25.0], [50.0, 25.0]), true), (([50.0, 25.0], [52.0, 25.0]), false), (([42.0, 35.0], [50.0, 35.0]), true), (([50.0, 35.0], [52.0, 35.0]), false)]);
    assert_eq!(paths.len(), 7);
    // One alone, one of another length, one that leads to something inside, and drawn at another time.
    assert_eq!(parted(leads_in_box(&[25.0], 42.0, 52.0)).len(), 3);
    let mut other = leads_in_box(&[25.0, 35.0], 42.0, 52.0);
    other[2] = line(2, [44.0, 35.0], [52.0, 35.0]);
    assert_eq!(parted(other).len(), 5);
    let inside = [leads_in_box(&[25.0, 35.0], 42.0, 52.0), vec![line(9, [42.0, 22.0], [42.0, 28.0])]].concat();
    assert_eq!(parted(inside).len(), 6);
    let mut later = leads_in_box(&[25.0, 35.0], 42.0, 52.0);
    (later[1].z, later[2].z) = (100, 101);
    assert_eq!(parted(later).len(), 5);
}

#[test]
fn an_arrow_with_the_first_piece_of_its_conductor_leads_on() {
    // A triangle with its tip to the right, its lead, and the piece of the conductor drawn with them.
    let tip = [[20.0, 28.9], [20.0, 31.1], [22.7, 30.0]];
    let found = |gap: f64| {
        let head = Path { segments: (0..3).map(|k| Segment::Line(tip[k], tip[(k + 1) % 3])).collect(), ..line(200, tip[0], tip[1]) };
        let c = [[80.0, 27.0], [88.0, 27.0], [88.0, 33.0], [80.0, 33.0]];
        let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
        let d = beside_conductors(vec![body, head, line(201, [22.7, 30.0], [23.5, 30.0]), line(203, [23.5 + gap, 30.0], [26.2, 30.0]), line(300, [26.2, 30.0], [80.0, 30.0])], &[("/15.16", [11.0, 30.8])]);
        d.interruptions.iter().map(|i| i.target.clone()).collect::<Vec<_>>()
    };
    assert_eq!(found(0.27), ["/15.16"]);
    assert!(found(1.5).is_empty());
}

#[test]
fn thousands_of_conductors_that_end_at_a_bar_are_read_in_time() {
    // 75 rows of 20 conductors, each with a short bar across its end and a reference beyond it.
    let places = || (0..1500).map(|k| [5.0 + f64::from(k % 20) * 20.0, 5.0 + f64::from(k / 20) * 3.5]);
    let paths: Vec<Path> = places().enumerate().flat_map(|(k, [x, y])| [line(20 * k, [x, y], [x + 6.0, y]), line(20 * k + 1, [x + 6.0, y - 1.3], [x + 6.0, y + 1.3])]).collect();
    let texts = places().map(|[x, y]| crate::page::Text { text: "L1/3.2".into(), at: [x + 7.0, y + 0.8], width: 8.0, size: 2.0, sure: true, ..Default::default() }).collect();
    let page = Page { width: 420.0, height: 297.0, paths, texts, ..Page::default() };
    let started = std::time::Instant::now();
    assert_eq!(end_bars(&page).len(), 1500);
    assert!(started.elapsed() < openecraft_base::timing::limit(std::time::Duration::from_millis(500)), "{:?}", started.elapsed());
}

#[test]
fn the_contacts_of_a_changeover_are_one_path_with_its_blade() {
    let parts = |hook: [f64; 2], open: f64| {
        let rest = Path { segments: vec![Segment::Line([27.2, 29.0], [27.2, 32.0]), Segment::Line([27.2, 32.0], [hook[0], hook[1]])], ..line(103, [0.0; 2], [0.0; 2]) };
        let blade = Path { segments: vec![Segment::Line([30.0, 40.1], [30.0, 37.3]), Segment::Line([30.0, 37.3], [27.8, 31.7])], ..line(100, [0.0; 2], [0.0; 2]) };
        let mut page = Page { width: 200.0, height: 150.0, paths: vec![blade, rest, line(102, [open, 29.0], [open, 31.7]), line(200, [27.2, 10.0], [27.2, 29.0])], ..Page::default() };
        join_hooks(&mut page);
        page.paths.iter().map(|p| p.segments.len()).collect::<Vec<_>>()
    };
    assert_eq!(parts([28.6, 32.0], 32.8), [5, 1]);
    // The hook leads away from the tip, or does not reach it, and the other contact stands somewhere else.
    for (hook, open) in [([25.8, 32.0], 32.8), ([27.6, 32.0], 32.8), ([28.6, 32.0], 34.0)] {
        assert_eq!(parts(hook, open), [2, 2, 1, 1]);
    }
}

/// A box with round corners, each line and curve a path of its own; the lines end `gap` before the curves.
fn round_parts(gap: f64) -> Vec<Path> {
    let (a, b, r) = (20.0, 50.0, 3.0);
    let lines = [([a + r + gap, a], [b - r, a]), ([b, a + r], [b, b - r]), ([a + r, b], [b - r, b]), ([a, a + r], [a, b - r])];
    let curves = [[[a, a + r], [a, a + 1.0], [a + 1.0, a], [a + r, a]], [[b - r, a], [b - 1.0, a], [b, a + 1.0], [b, a + r]], [[b, b - r], [b, b - 1.0], [b - 1.0, b], [b - r, b]], [[a, b - r], [a, b - 1.0], [a + 1.0, b], [a + r, b]]];
    let curve = |(k, c): (usize, [Point; 4])| Path { segments: vec![Segment::Bezier(c)], ..line(k, c[0], c[3]) };
    curves.into_iter().enumerate().map(curve).chain(lines.into_iter().enumerate().map(|(k, (a, b))| line(4 + k, a, b))).collect()
}

#[test]
fn the_outline_of_a_box_with_round_corners_is_one_path() {
    let joined = |paths: Vec<Path>| {
        let mut page = Page { width: 200.0, height: 150.0, paths, ..Page::default() };
        join_round_boxes(&mut page);
        page.paths
    };
    for gap in [0.0, 0.2] {
        let paths = joined(round_parts(gap));
        assert!(paths.len() == 1 && closed(&paths[0]), "{paths:?}");
        assert_eq!(paths[0].bounds(), Some([20.0, 20.0, 50.0, 50.0]));
    }
    // Too far apart, one side missing, one of another stroke, and a line that goes on from a corner.
    assert_eq!(joined(round_parts(0.6)).len(), 8);
    assert_eq!(joined(round_parts(0.0)[1..].to_vec()).len(), 7);
    let mut other = round_parts(0.0);
    other[5].stroke = Some(crate::page::Stroke { width: 0.9, ..other[5].stroke.clone().unwrap() });
    assert_eq!(joined(other).len(), 8);
    assert_eq!(joined([round_parts(0.0), vec![line(9, [47.0, 20.0], [47.0, 10.0])]].concat()).len(), 9);
}

#[test]
fn a_conductor_between_the_legs_of_two_terminals_in_a_box_is_no_part_of_it() {
    let c = [[20.0, 20.0], [60.0, 20.0], [60.0, 60.0], [20.0, 60.0]];
    let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
    let terminal = |z: usize, y: f64| vec![line(z, [40.0, y - 2.5], [40.0, y - 0.6]), Path { segments: vec![Segment::Circle { c: [40.0, y], r: 0.6 }], ..line(z + 1, [0.0; 2], [0.0; 2]) }, line(z + 2, [40.0, y + 0.6], [40.0, y + 2.5])];
    let thick = |z: usize, a: Point, b: Point, width: f64| {
        let p = line(z, a, b);
        Path { stroke: p.stroke.clone().map(|s| crate::page::Stroke { width, ..s }), ..p }
    };
    let wires = |width: f64| {
        let between = thick(400, [40.0, 32.5], [40.0, 35.5], width);
        let out = [thick(500, [40.0, 40.5], [40.0, 110.0], 0.9), thick(501, [90.0, 20.0], [90.0, 110.0], 0.9)];
        let paths = [vec![body.clone()], terminal(100, 30.0), terminal(200, 38.0), vec![between], out.to_vec()].concat();
        let wire_widths = crate::wires::width_of(&paths[8]).into_iter().collect();
        let d = recognise(&Page { width: 200.0, height: 150.0, paths, wire_widths, ..Page::default() });
        d.wiring.wires.iter().any(|w| w.paths == [7])
    };
    // Drawn as the conductor that leads out, and as the box itself.
    assert!(wires(0.9) && !wires(line(0, c[0], c[1]).stroke.unwrap().width));
}

#[test]
fn a_line_between_the_connections_at_the_edge_of_a_relay_joins_nothing() {
    let c = [[20.0, 20.0], [60.0, 20.0], [60.0, 60.0], [20.0, 60.0]];
    let body = Path { segments: (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect(), ..line(0, c[0], c[1]) };
    let circle = |z: usize, y: f64| Path { segments: vec![Segment::Circle { c: [40.0, y], r: 0.6 }], ..line(z, [0.0; 2], [0.0; 2]) };
    let wide = |z: usize, a: Point, b: Point, width: f64| {
        let p = line(z, a, b);
        Path { stroke: p.stroke.clone().map(|s| crate::page::Stroke { width, ..s }), ..p }
    };
    // The circles on the sides of the relay, with their legs inside, and a line from the one to the other.
    for width in [line(0, c[0], c[1]).stroke.unwrap().width, 0.9] {
        let inner = wide(104, [40.0, 23.0], [40.0, 57.0], width);
        let out = [wide(500, [40.0, 5.0], [40.0, 19.4], 0.9), wide(501, [40.0, 60.6], [40.0, 110.0], 0.9)];
        let paths = [vec![body.clone(), circle(100, 20.0), line(101, [40.0, 20.6], [40.0, 23.0]), circle(102, 60.0), line(103, [40.0, 59.4], [40.0, 57.0]), inner], out.to_vec()].concat();
        let wire_widths = crate::wires::width_of(&paths[6]).into_iter().collect();
        let d = recognise(&Page { width: 200.0, height: 150.0, paths, wire_widths, ..Page::default() });
        let net = |path: usize| d.wiring.wires.iter().position(|w| w.paths.contains(&path)).map(|k| d.wiring.net_of[k]);
        assert!(net(6).is_some() && net(7).is_some() && net(6) != net(7), "{width}");
        assert!(!d.wiring.wires.iter().any(|w| w.paths.contains(&5)), "{width}");
    }
}

#[test]
fn the_three_connections_of_a_changeover_are_three_nets() {
    let rest = Path { segments: vec![Segment::Line([27.2, 29.0], [27.2, 32.0]), Segment::Line([27.2, 32.0], [28.6, 32.0])], ..line(3, [0.0; 2], [0.0; 2]) };
    let blade = Path { segments: vec![Segment::Line([30.0, 40.1], [30.0, 37.3]), Segment::Line([30.0, 37.3], [27.8, 31.7])], ..line(0, [0.0; 2], [0.0; 2]) };
    let ends = [[27.2, 29.0], [32.8, 29.0], [30.0, 40.1]];
    let conductors = [line(200, [27.2, 10.0], ends[0]), line(220, [32.8, 10.0], ends[1]), line(240, ends[2], [30.0, 60.0])];
    let mut page = Page { width: 200.0, height: 150.0, paths: [vec![blade, rest, line(2, [32.8, 29.0], [32.8, 31.7])], conductors.to_vec()].concat(), ..Page::default() };
    join_hooks(&mut page);
    assert_eq!(page.paths.len(), 4);
    let d = beside_conductors(page.paths, &[]);
    let symbol = d.groups.iter().find(|g| g.paths.contains(&0)).unwrap();
    let nets: Vec<_> = ends.iter().map(|p| symbol.pins.iter().find(|q| dist(q.at, *p) <= TOUCH).and_then(|q| q.wire).map(|k| d.wiring.net_of[k])).collect();
    assert!(nets.iter().all(Option::is_some), "{:?}", symbol.pins);
    assert!(nets[0] != nets[1] && nets[1] != nets[2] && nets[0] != nets[2]);
}

#[test]
fn the_half_circle_at_the_contact_of_a_contactor_leaves_the_conductor_to_its_blade() {
    let pins = |r: f64| {
        let arc = Path { segments: vec![Segment::Arc { c: [30.0, 30.0 - r], a: [30.0, 30.0], b: [30.0, 30.0 - 2.0 * r], r, start: 90.0, end: 270.0 }], ..line(103, [0.0; 2], [0.0; 2]) };
        let paths = vec![line(100, [30.0, 35.0], [28.0, 29.3]), arc, line(200, [30.0, 10.0], [30.0, 30.0]), line(220, [30.0, 35.0], [30.0, 55.0])];
        let d = beside_conductors(paths, &[]);
        d.groups.iter().find(|g| g.paths.contains(&0)).map_or(0, |g| g.pins.len())
    };
    assert_eq!(pins(0.6), 2);
}

fn many(z: usize, points: &[Point]) -> Path {
    Path { segments: points.windows(2).map(|q| Segment::Line(q[0], q[1])).collect(), ..line(z, points[0], points[1]) }
}

/// The box of a device, as a conductor of a plan has one at its end.
fn device(z: usize, m: Point) -> Path {
    many(z, &[[m[0] - 2.0, m[1] - 2.0], [m[0] + 2.0, m[1] - 2.0], [m[0] + 2.0, m[1] + 2.0], [m[0] - 2.0, m[1] + 2.0], [m[0] - 2.0, m[1] - 2.0]])
}

fn dot_at(z: usize, m: Point) -> Path {
    let c = [[m[0] - 0.5, m[1] - 0.5], [m[0] + 0.5, m[1] + 0.5]];
    Path { segments: vec![Segment::Circle { c: m, r: 0.5 }], fill: Some(Default::default()), stroke: None, ..line(z, c[0], c[1]) }
}

/// The nets at these places.
fn nets_at(d: &Drawing, places: &[Point]) -> Vec<Option<usize>> {
    places.iter().map(|p| d.wiring.wires.iter().position(|l| from_line(*p, l.a, l.b) <= TOUCH).map(|k| d.wiring.net_of[k]).filter(|n| d.wiring.nets[*n].real)).collect()
}

/// Short pieces of conductors around the joint at 30, 30, each with a long conductor after it, and whether those are one.
fn pieces(more: Vec<Path>, last: bool, dot: bool) -> bool {
    let mut paths = vec![line(0, [27.0, 30.0], [30.0, 30.0]), line(1, [30.0, 30.0], [33.0, 30.0]), many(2, &[[30.0, 30.0], [30.0, 32.0], [30.0, 33.0]])];
    paths.extend(more);
    paths.extend([device(700, [3.0, 30.0]), line(100, [5.0, 30.0], [27.0, 30.0]), line(150, [33.0, 30.0], [55.0, 30.0])]);
    paths.extend(last.then(|| line(200, [30.0, 33.0], [30.0, 55.0])));
    paths.extend(dot.then(|| dot_at(300, [30.0, 30.0])));
    let d = beside_conductors(paths, &[]);
    let nets = nets_at(&d, &[[10.0, 30.0], [50.0, 30.0], [30.0, 50.0]]);
    nets[0].is_some() && nets[0] == nets[1] && nets[0] == nets[2] && !d.groups.iter().any(|g| g.paths.contains(&0))
}

#[test]
fn short_pieces_of_conductors_around_a_dot_are_no_symbol() {
    assert!(pieces(Vec::new(), true, true));
    // A free end is one of a symbol, as of an earth.
    assert!(!pieces(Vec::new(), false, true));
}

#[test]
fn the_dot_of_a_joint_is_no_body_of_a_line_through_it() {
    let joined = |branch: bool| {
        let mut paths = vec![device(700, [3.0, 30.0]), line(0, [26.0, 30.0], [34.0, 30.0]), dot_at(1, [30.0, 30.0]), line(100, [5.0, 30.0], [26.0, 30.0]), line(150, [34.0, 30.0], [55.0, 30.0])];
        paths.extend(branch.then(|| line(200, [30.0, 30.0], [30.0, 55.0])));
        let d = beside_conductors(paths, &[]);
        let nets = nets_at(&d, &[[10.0, 30.0], [50.0, 30.0], [30.0, 50.0]]);
        nets[0].is_some() && nets[0] == nets[1] && nets[0] == nets[2]
    };
    assert!(joined(true));
    // Without the conductor that ends there the dot may be the body of something.
    assert!(!joined(false));
}

/// A contact from 30 to 38 on a line, its conductors drawn on up to these ends, and the nets of its connections.
fn drawn_under(left: f64, right: f64) -> Vec<Point> {
    let mut contact = many(0, &[[30.0, 30.0], [32.0, 30.0], [36.0, 27.5]]);
    contact.segments.push(Segment::Line([36.0, 30.0], [38.0, 30.0]));
    let conductors = [many(100, &[[5.0, 50.0], [5.0, 30.0], [left, 30.0]]), many(200, &[[right, 30.0], [55.0, 30.0], [55.0, 50.0]])];
    let devices = vec![device(700, [5.0, 52.0]), device(800, [55.0, 52.0])];
    let d = beside_conductors([vec![contact], conductors.to_vec(), devices].concat(), &[]);
    let g = d.groups.iter().find(|g| g.paths.contains(&0));
    let pins: Vec<&Pin> = g.iter().flat_map(|g| &g.pins).collect();
    let nets: BTreeSet<usize> = pins.iter().filter_map(|p| p.wire).map(|k| d.wiring.net_of[k]).collect();
    assert!(pins.len() < 2 || nets.len() == 2);
    pins.iter().map(|p| p.at).collect()
}

#[test]
fn conductors_drawn_over_each_other_under_a_contact_end_at_its_sides() {
    assert_eq!(drawn_under(38.0, 30.0).len(), 2);
    assert_eq!(drawn_under(30.0, 38.0).len(), 2);
}

#[test]
fn a_slant_right_before_a_fuse_is_a_joint() {
    // A conductor down to another one, and the slant to the short line that leads to the fuse at its end.
    let nodes = |fuse: bool| {
        let mut paths = vec![line(0, [25.5, 46.0], [25.5, 60.1]), line(1, [5.7, 60.1], [25.5, 60.1]), line(2, [26.9, 60.1], [28.3, 60.1]), line(20, [25.5, 58.7], [26.9, 60.1])];
        paths.extend(fuse.then(|| line(80, [28.3, 60.1], [34.0, 60.1])));
        let mut page = Page { paths, ..Page::default() };
        join_nodes(&mut page);
        page.joints
    };
    assert_eq!(nodes(true).len(), 1);
    // A short line that leads nowhere may be the bar of a contact.
    assert!(nodes(false).is_empty());
}

/// A conductor down through (30, 30) and two branches there, left and right, with a slant to the first `slants` of them, and
/// how many nets there are.
fn forked(slants: usize) -> usize {
    let mut page = Page { width: 200.0, height: 150.0, ..Page::default() };
    page.paths = vec![line(0, [30.0, 10.0], [30.0, 30.0]), line(1, [30.0, 30.0], [30.0, 60.0]), line(2, [10.0, 30.0], [28.0, 30.0]), line(3, [32.0, 30.0], [50.0, 30.0])];
    page.paths.extend([line(40, [30.0, 28.0], [28.0, 30.0]), line(41, [30.0, 28.0], [32.0, 30.0])].into_iter().take(slants));
    if slants < 2 {
        page.paths[3] = line(3, [30.0, 30.0], [50.0, 30.0]);
    }
    page.paths.extend([device(500, [30.0, 8.0]), device(540, [30.0, 62.0]), device(580, [8.0, 30.0]), device(620, [52.0, 30.0])]);
    join_nodes(&mut page);
    let d = recognise(&page);
    nets_at(&d, &[[30.0, 20.0], [30.0, 50.0], [15.0, 30.0], [45.0, 30.0]]).into_iter().collect::<BTreeSet<_>>().len()
}

#[test]
fn two_slants_to_both_sides_of_a_conductor_join_all() {
    assert_eq!(forked(2), 1);
    // One of them alone may be that of a conductor that turns there.
    assert!(forked(1) > 1);
}

#[test]
fn the_closed_side_of_a_changeover_beside_its_root_is_connected() {
    // The root is at (30, 30), the open contact above it, and the closed one comes from above at x = 26.
    let found = |hook: f64, open: bool| {
        let paths = vec![line(0, [26.0, 5.0], [26.0, 26.0]), line(1, [26.0, 26.0], [26.0 + hook, 26.0]), line(100, [30.0, 30.0], [27.0, 25.5]), line(101, [30.0, 30.0], [30.0, 32.0]), line(102, [30.0, 24.0], [30.0, 26.0])];
        let page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        let all: Vec<(usize, &Path)> = page.paths.iter().enumerate().collect();
        let w = wires::recognise(&all, &[], &BTreeSet::from([250]), &HashSet::from([2, 3, 4]));
        let pin = |y: f64, dir: Dir| Pin { at: [30.0, y], wire: None, dir: Some(dir) };
        let mut pins = vec![pin(32.0, Dir::Down)];
        pins.extend(open.then(|| pin(24.0, Dir::Up)));
        let own = pins.len();
        let mut groups = vec![Group { frame: [27.0, 24.0, 30.0, 32.0], paths: vec![2, 3, 4], pins, mark: false }];
        at_blades(&w, &ends_with_doubles(&w), &page, &mut groups);
        groups[0].pins[own..].iter().map(|p| p.at).collect::<Vec<_>>()
    };
    assert_eq!(found(2.0, true), [[28.0, 26.0]]);
    // It ends before the blade, or there is no open contact: nothing tells that it is one.
    assert!(found(1.0, true).is_empty());
    assert!(found(2.0, false).is_empty());
}

#[test]
fn conductors_side_by_side_are_joined_by_slants_from_one_to_the_next() {
    // From the first one down at x = 30 over those at 34 and 38 to the right, a slant at each of the first two.
    let joined = |down: f64| {
        let mut page = Page { width: 200.0, height: 150.0, ..Page::default() };
        page.paths = vec![line(0, [30.0, 10.0], [30.0, 60.0]), line(1, [32.0, 30.0], [34.0, 30.0]), line(2, [34.0, 30.0], [34.0, 30.0 + down]), line(3, [36.0, 30.0], [38.0, 30.0]), line(4, [38.0, 30.0], [38.0, 60.0])];
        page.paths.extend([line(40, [30.0, 32.0], [32.0, 30.0]), line(41, [34.0, 32.0], [36.0, 30.0])]);
        page.paths.extend([device(500, [30.0, 8.0]), device(540, [30.0, 62.0]), device(580, [34.0, 32.0 + down]), device(620, [38.0, 62.0])]);
        join_nodes(&mut page);
        page.joints.len()
    };
    assert_eq!(joined(30.0), 2);
    // As short as the slant itself it is no conductor.
    assert_eq!(joined(4.0), 1);
}

#[test]
fn a_text_below_several_arrows_names_none_of_them() {
    // Conductors that end at y = 50, each with an arrow into it, and a text centred below the one at x = 30, 7.2 mm wide.
    let names = |at: &[f64]| {
        let up = |(k, x): (usize, &f64)| {
            let c = [[x - 0.8, 50.0], [x + 0.8, 50.0], [*x, 47.0]];
            let head = Path { stroke: None, fill: Some(Default::default()), segments: (0..3).map(|k| Segment::Line(c[k], c[(k + 1) % 3])).collect(), ..line(0, c[0], c[1]) };
            [line(20 * k, [*x, 20.0], [*x, 50.0]), Path { z: 20 * k + 5, ..head }]
        };
        let d = beside_conductors(at.iter().enumerate().flat_map(up).collect(), &[("SUPPLY", [26.4, 55.0])]);
        d.interruptions.into_iter().filter_map(|i| i.name).collect::<Vec<_>>()
    };
    assert_eq!(names(&[30.0]), ["SUPPLY"]);
    assert!(names(&[27.5, 30.0, 32.5]).is_empty());
}

#[test]
fn the_dots_on_the_line_of_a_cable_are_no_symbols() {
    // Five cores down from the line at y = 20, the cable down from its left end, and each dot drawn three times over.
    let sheet = |kind: &str| {
        let at: Vec<f64> = (0..5).map(|k| 40.0 + 12.0 * k as f64).collect();
        let mut paths: Vec<Path> = at.iter().enumerate().map(|(k, x)| line(100 + 20 * k, [*x, 20.0], [*x, 60.0])).collect();
        paths.extend([line(300, [15.0, 20.0], [88.0, 20.0]), line(320, [15.0, 20.0], [15.0, 150.0])]);
        // Conductors have corners.
        paths.extend([line(340, [100.0, 20.0], [100.0, 60.0]), line(360, [100.0, 60.0], [120.0, 60.0])]);
        paths.extend(at.iter().enumerate().flat_map(|(k, x)| (0..3).map(move |n| Path { segments: vec![Segment::Circle { c: [*x, 20.0], r: 0.4 }], stroke: None, fill: Some([0; 3]), z: 400 + 20 * k + n, ..Path::default() })));
        let mut texts: Vec<Text> = at.iter().enumerate().map(|(k, x)| Text { text: (k + 1).to_string(), at: [x - 2.5, 28.0], width: 1.2, size: 1.9, sure: true, ..Text::default() }).collect();
        texts.push(Text { text: kind.into(), at: [20.0, 140.0], width: 8.0, size: 2.0, angle: -90.0, sure: true, ..Text::default() });
        recognise(&Page { width: 200.0, height: 200.0, paths, texts, ..Page::default() })
    };
    let on_line = |d: &Drawing| d.groups.iter().filter(|g| (g.frame[1] + g.frame[3] - 40.0).abs() < 0.1 && !g.pins.is_empty()).count();
    let cores = |d: &Drawing| (0..d.wiring.wires.len()).filter(|k| d.wiring.wires[*k].b[1] == 60.0 && d.wiring.wires[*k].b[0] < 90.0).map(|k| d.wiring.net_of[k]).collect::<BTreeSet<_>>().len();
    let (cable, rail) = (sheet("7G 1.5"), sheet("0 V"));
    assert_eq!((on_line(&cable), cores(&cable)), (0, 5));
    // On a rail they join.
    assert_eq!((on_line(&rail), cores(&rail)), (0, 1));
}

#[test]
fn conductors_that_meet_in_a_diode_for_both_ways_are_apart() {
    // The bar at y = 30 in two halves, a triangle on each side of it, and conductors that end in its middle.
    let sheet = |bar: [f64; 2], feet: &[f64]| {
        let tip = [30.0, 30.0];
        let mut paths = vec![line(0, [30.0 - bar[0], 30.0], tip), line(1, tip, [30.0 + bar[1], 30.0])];
        paths.extend(feet.iter().enumerate().map(|(k, y)| {
            let (left, right) = ([28.5, *y], [31.5, *y]);
            Path { segments: vec![Segment::Line(left, tip), Segment::Line(tip, right), Segment::Line(right, left)], ..line(2 + k, tip, left) }
        }));
        paths.extend([line(100, [30.0, 10.0], tip), line(101, [30.0, 60.0], tip)]);
        paths.extend((0..4).map(|k| line(200 + 20 * k, [60.0 + 10.0 * k as f64, 5.0], [60.0 + 10.0 * k as f64, 60.0])));
        paths.push(line(300, [60.0, 5.0], [90.0, 5.0]));
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        part_diodes(&mut page);
        page.paths.iter().filter_map(only_line).filter(|l| l.0[0] == 30.0 && l.1[0] == 30.0).collect::<Vec<Stretch>>()
    };
    assert_eq!(sheet([1.5, 1.5], &[27.0, 33.0]), [([30.0, 10.0], [30.0, 27.0]), ([30.0, 60.0], [30.0, 33.0])]);
    // One triangle only: the other conductor leads to the bar.
    assert_eq!(sheet([1.5, 1.5], &[33.0]), [([30.0, 10.0], [30.0, 30.0]), ([30.0, 60.0], [30.0, 33.0])]);
    // A conductor that branches to both sides without a triangle, and halves of different lengths.
    let whole = [([30.0, 10.0], [30.0, 30.0]), ([30.0, 60.0], [30.0, 30.0])];
    assert_eq!((sheet([1.5, 1.5], &[]), sheet([1.5, 5.0], &[27.0])), (whole.to_vec(), whole.to_vec()));
}

/// Two devices on a rail at 30: their legs end there or this far beyond it, and a conductor ends at the other side of each.
/// `change` the paths, of which the rail is the second and the first device the third to the fifth.
fn on_the_rail(beyond: f64, change: fn(&mut Vec<Path>)) -> Vec<usize> {
    let mut paths = vec![device(700, [3.0, 30.0]), line(0, [5.0, 30.0], [55.0, 30.0])];
    for (n, x) in [(1, 20.0), (2, 35.0)] {
        let z = 100 * n;
        paths.extend([line(z, [x, 30.0 - beyond], [x, 32.0]), many(z + 1, &[[x - 1.5, 32.0], [x + 1.5, 32.0], [x + 1.5, 38.0], [x - 1.5, 38.0], [x - 1.5, 32.0]]), line(z + 2, [x, 38.0], [x, 40.0])]);
        paths.push(line(z + 50, [x, 40.0], [x, 58.0]));
    }
    change(&mut paths);
    let d = beside_conductors(paths, &[]);
    d.groups.iter().filter(|g| g.paths.len() > 1).map(|g| g.pins.len()).collect()
}

#[test]
fn devices_that_hang_on_a_rail_are_connected_with_it() {
    assert_eq!(on_the_rail(0.0, |_| ()), [2, 2]);
    // A leg that goes on beyond the rail crosses it, and one that ends before it does not reach it.
    for beyond in [1.5, -0.1] {
        assert!(on_the_rail(beyond, |_| ()).iter().all(|n| *n < 2), "{beyond}");
    }
}

#[test]
fn what_only_touches_a_line_is_not_connected_with_it() {
    let first = |change: fn(&mut Vec<Path>)| on_the_rail(0.0, change)[0];
    // The dashed outline of a place.
    assert!(first(|p| p[1].stroke.as_mut().unwrap().dash = vec![2.0, 1.0]) < 2);
    // A second leg at the other end of its body, and a line of the device along the rail.
    assert!(first(|p| p[2].segments.push(Segment::Line([21.5, 32.0], [21.5, 30.0]))) < 2);
    assert!(first(|p| p[2].segments.push(Segment::Line([20.0, 30.0], [21.5, 30.0]))) < 2);
    // A leg at the very side of the device.
    assert!(first(|p| p[2] = line(100, [18.5, 30.0], [18.5, 32.0])) < 2);
}
