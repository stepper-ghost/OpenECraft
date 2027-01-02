use super::*;
use crate::page::Stroke;
use crate::wires::Dir;

fn path(z: usize, segments: Vec<Segment>) -> Path {
    Path { segments, stroke: Some(Stroke { color: [0; 3], width: 0.25, dash: Vec::new() }), z, ..Path::default() }
}

fn line(z: usize, a: Point, b: Point) -> Path {
    path(z, vec![Segment::Line(a, b)])
}

fn sides(z: usize, [x0, y0, x1, y1]: Rect) -> Path {
    let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    path(z, (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect())
}

fn group(paths: usize, pins: &[(Point, usize, Dir)]) -> Group {
    Group { paths: (0..paths).collect(), pins: pins.iter().map(|p| Pin { at: p.0, wire: Some(p.1), dir: Some(p.2) }).collect(), ..Group::default() }
}

/// A half circle at (52, y) that is open to the left or to the right, with its line to the right.
fn half(z: usize, y: f64, open_left: bool) -> [Path; 2] {
    let (start, end) = if open_left { (-90.0, 90.0) } else { (90.0, 270.0) };
    let (up, down) = ([52.0, y - 1.0], [52.0, y + 1.0]);
    let (a, b) = if open_left { (up, down) } else { (down, up) };
    let from = if open_left { 53.0 } else { 52.0 };
    [path(z, vec![Segment::Arc { c: [52.0, y], a, b, r: 1.0, start, end }]), line(z + 1, [from, y], [54.0, y])]
}

/// A bar 1.8 long whose tip ends at `tip`, drawn as an area and its outline, with its line to the left.
fn bar(z: usize, tip: f64, y: f64) -> [Path; 3] {
    let r = [tip - 1.8, y - 0.5, tip, y + 0.5];
    [Path { stroke: None, fill: Some([0; 3]), ..sides(z, r) }, sides(z + 1, r), line(z + 2, [tip - 2.8, y], [tip - 1.8, y])]
}

fn contact(tip: f64, y: f64, open_left: bool) -> Page {
    Page { width: 200.0, height: 100.0, paths: bar(0, tip, y).into_iter().chain(half(3, 30.0, open_left)).collect(), ..Page::default() }
}

#[test]
fn the_contact_of_a_plug_in_its_socket_is_told_by_its_shape() {
    let mated = |p: &Page| is_mated(p, &(0..p.paths.len()).collect::<Vec<_>>());
    for tip in [51.8, 52.0, 52.7] {
        assert!(mated(&contact(tip, 30.0, true)), "{tip}");
    }
    // Too far off, beyond the bottom, beside the axis, and a socket turned away.
    for page in [contact(51.2, 30.0, true), contact(53.4, 30.0, true), contact(51.8, 30.4, true), contact(51.8, 30.0, false)] {
        assert!(!mated(&page));
    }
    // Something else with it, as a part of a device.
    let mut more = contact(51.8, 30.0, true);
    more.paths.push(line(9, [53.0, 28.0], [53.0, 32.0]));
    assert!(!mated(&more));
    // The bar alone and the socket alone.
    let page = contact(51.8, 30.0, true);
    assert!(!is_mated(&page, &[0, 1, 2]) && !is_mated(&page, &[3, 4]));
}

#[test]
fn a_conductor_ends_in_the_opening_of_a_socket() {
    let leg = |a: f64, b: f64| vec![([a, 30.0], [b, 30.0])];
    let [left, _] = half(0, 30.0, true);
    for x in [51.8, 52.0, 52.6] {
        assert!(in_socket(&left, [x, 30.0], Dir::Left, &leg(53.0, 54.0)), "{x}");
    }
    let [right, _] = half(0, 30.0, false);
    assert!(in_socket(&right, [52.0, 30.0], Dir::Right, &leg(51.0, 50.0)));
    // Too far off, beside the axis, coming from the bottom, from the side, and beyond the bottom.
    for (at, dir) in [([51.4, 30.0], Dir::Left), ([52.0, 30.3], Dir::Left), ([52.0, 30.0], Dir::Right), ([52.0, 30.0], Dir::Up), ([53.4, 30.0], Dir::Left)] {
        assert!(!in_socket(&left, at, dir, &leg(53.0, 54.0)), "{at:?}");
    }
    // An arc without a line from its bottom, one into it, and a whole circle.
    assert!(!in_socket(&left, [52.0, 30.0], Dir::Left, &[]));
    assert!(!in_socket(&left, [52.0, 30.0], Dir::Left, &leg(53.0, 52.0)));
    assert!(!in_socket(&path(0, vec![Segment::Circle { c: [52.0, 30.0], r: 1.0 }]), [51.0, 30.0], Dir::Left, &leg(53.0, 54.0)));
}

#[test]
fn a_plug_joins_only_what_comes_from_both_sides() {
    let page = contact(51.8, 30.0, true);
    let (left, right) = (([49.0, 30.0], 0, Dir::Left), ([54.0, 30.0], 1, Dir::Right));
    assert!(joins_plug(&page, &group(5, &[left, right])));
    assert!(!joins_plug(&page, &group(5, &[left])));
    assert!(!joins_plug(&page, &group(5, &[left, ([54.0, 30.0], 1, Dir::Up)])));
    assert!(!joins_plug(&page, &group(5, &[left, right, right])));
}

#[test]
fn a_bar_with_a_ring_behind_it_is_one_contact_of_a_plug() {
    // The ring from 29 to 31, its line to the bar from 31.8 to 34, and a line behind the ring.
    let fill = |r: Rect| Path { stroke: None, fill: Some([0; 3]), ..sides(2, r) };
    let pin = |r: Rect| vec![path(0, vec![Segment::Circle { c: [30.0, 30.0], r: 1.0 }]), line(1, [31.0, 30.0], [r[0], 30.0]), fill(r), sides(3, r), line(4, [28.0, 30.0], [29.0, 30.0])];
    let (ring, tip) = (([28.0, 30.0], 0, Dir::Left), ([34.0, 30.0], 1, Dir::Right));
    let bar = [31.8, 29.3, 34.0, 30.7];
    let joins = |paths: Vec<Path>, pins: &[(Point, usize, Dir)], names: &[&str]| {
        let g = group(paths.len(), pins);
        joins_pin(&Page { width: 200.0, height: 100.0, paths, ..Page::default() }, &g, &names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
    };
    assert!(joins(pin(bar), &[ring, tip], &[]) && joins(pin(bar), &[tip, ring], &["4", "4"]));
    // Two names, one side alone, both on one side, one conductor.
    assert!(!joins(pin(bar), &[ring, tip], &["1", "2"]) && !joins(pin(bar), &[ring], &[]));
    assert!(!joins(pin(bar), &[ring, ([34.0, 30.0], 1, Dir::Up)], &[]) && !joins(pin(bar), &[ring, ([34.0, 30.0], 0, Dir::Right)], &[]));
    // A bar beside the axis, one as wide as the ring, a square one, an open one.
    for r in [[31.8, 29.8, 34.0, 31.2], [31.8, 29.0, 34.4, 31.0], [31.8, 29.3, 33.2, 30.7]] {
        assert!(!joins(pin(r), &[ring, ([r[2], 30.0], 1, Dir::Right)], &[]), "{r:?}");
    }
    let mut open = pin(bar);
    open.remove(2);
    assert!(!joins(open, &[ring, tip], &[]));
    // Nothing between the ring and the bar, a slanted line there, something else with them.
    let mut gap = pin(bar);
    gap.remove(1);
    assert!(!joins(gap, &[ring, tip], &[]));
    let mut slanted = pin(bar);
    slanted[1] = line(1, [31.0, 30.0], [31.8, 29.4]);
    assert!(!joins(slanted, &[ring, tip], &[]));
    let mut more = pin(bar);
    more.push(line(5, [32.0, 28.0], [32.0, 32.0]));
    assert!(!joins(more, &[ring, tip], &[]));
}

/// A terminal of one circle with a line of 1 mm on both sides.
fn terminal(r: f64) -> Page {
    let circle = path(0, vec![Segment::Circle { c: [30.0, 30.0], r }]);
    Page { width: 200.0, height: 100.0, paths: vec![circle, line(1, [30.0, 30.0 - r], [30.0, 29.0 - r]), line(2, [30.0, 30.0 + r], [30.0, 31.0 + r])], ..Page::default() }
}

const ABOVE: (Point, usize, Dir) = ([30.0, 28.0], 0, Dir::Up);
const BELOW: (Point, usize, Dir) = ([30.0, 32.0], 1, Dir::Down);

#[test]
fn a_conductor_through_one_circle_is_one_potential() {
    for r in [0.9999, 1.0001] {
        assert!(leads_through(&terminal(r), &group(3, &[ABOVE, BELOW]), &[]), "{r}");
        assert!(is_terminal(&terminal(r), &group(3, &[ABOVE, BELOW]), "-X1"), "{r}");
    }
    // One name for both sides is the number of the terminal.
    assert!(leads_through(&terminal(1.0), &group(3, &[BELOW, ABOVE]), &["4".into(), "4".into()]));
    assert!(!leads_through(&terminal(1.2), &group(3, &[ABOVE, BELOW]), &[]));
}

#[test]
fn a_conductor_drawn_on_over_one_circle_runs_through_it() {
    let wiring = |b: Point| Wiring { wires: vec![crate::wires::Wire { a: [30.0, 5.0], b, width: 250, color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false }], ..Wiring::default() };
    let one = |below: Point| group(3, &[ABOVE, (below, 0, Dir::Down)]);
    assert!(runs_through(&terminal(1.0), &one(BELOW.0), &wiring([30.0, 60.0])));
    // It ends before the circle, or both connections are on one side of it.
    assert!(!runs_through(&terminal(1.0), &one(BELOW.0), &wiring([30.0, 28.0])));
    assert!(!runs_through(&terminal(1.0), &one([30.0, 28.5]), &wiring([30.0, 60.0])));
    assert!(!runs_through(&terminal(1.0), &group(3, &[ABOVE, BELOW]), &Wiring { net_of: vec![0, 0], ..wiring([30.0, 60.0]) }));
}

#[test]
fn a_conductor_that_ends_in_the_middle_of_a_terminal_is_led_through() {
    assert!(leads_through(&terminal(1.0), &group(3, &[ABOVE, ([30.0, 30.0], 1, Dir::Down)]), &[]));
    // The other one comes from the same side.
    assert!(!leads_through(&terminal(1.0), &group(3, &[ABOVE, ([30.0, 30.0], 1, Dir::Up)]), &[]));
}

#[test]
fn what_may_be_a_device_is_not_led_through() {
    let both = || group(3, &[ABOVE, BELOW]);
    // Two names, a letter in the circle, a corner, one side alone, one conductor on both sides.
    assert!(!leads_through(&terminal(1.0), &both(), &["A1".into(), "A2".into()]));
    let mut lettered = terminal(1.0);
    lettered.texts.push(crate::page::Text { text: "M".into(), at: [29.4, 30.6], size: 1.6, width: 1.2, ..Default::default() });
    assert!(!leads_through(&lettered, &both(), &[]));
    assert!(!leads_through(&terminal(1.0), &group(3, &[ABOVE, ([31.0, 30.0], 1, Dir::Right)]), &[]));
    assert!(!leads_through(&terminal(1.0), &group(3, &[ABOVE]), &[]));
    assert!(!leads_through(&terminal(1.0), &group(3, &[ABOVE, ([30.0, 32.0], 0, Dir::Down)]), &[]));
    // One that ends within the circle beside its middle.
    assert!(!leads_through(&terminal(1.0), &group(3, &[ABOVE, ([30.0, 30.5], 1, Dir::Down)]), &[]));
    // The two circles of a contact, and a square.
    let mut contact = terminal(1.0);
    contact.paths.push(path(3, vec![Segment::Circle { c: [30.0, 36.0], r: 1.0 }]));
    contact.paths.push(line(4, [30.0, 32.0], [30.0, 35.0]));
    assert!(!leads_through(&contact, &group(5, &[ABOVE, ([30.0, 37.0], 1, Dir::Down)]), &[]));
    let mut boxed = terminal(1.0);
    boxed.paths[0] = sides(0, [29.0, 29.0, 31.0, 31.0]);
    assert!(!leads_through(&boxed, &both(), &[]));
}

/// Two rings in a level row with a line between them, and a stub above and below each.
fn row() -> Vec<Path> {
    let ring = |z: usize, x: f64| path(z, vec![Segment::Circle { c: [x, 30.0], r: 0.75 }]);
    let stubs = |z: usize, x: f64| [line(z, [x, 28.0], [x, 29.25]), line(z + 1, [x, 30.75], [x, 32.0])];
    [vec![ring(0, 30.0), ring(1, 34.0), line(2, [30.75, 30.0], [33.25, 30.0])], stubs(3, 34.0).to_vec(), stubs(5, 30.0).to_vec()].concat()
}

const LEFT: (Point, usize, Dir) = ([29.25, 30.0], 0, Dir::Left);
const RIGHT: (Point, usize, Dir) = ([34.75, 30.0], 1, Dir::Right);

#[test]
fn conductors_at_both_ends_of_a_row_of_rings_with_stubs_are_one() {
    let along = |paths: Vec<Path>, pins: &[(Point, usize, Dir)], names: &[&str]| {
        let g = group(paths.len(), pins);
        leads_along(&Page { width: 200.0, height: 100.0, paths, ..Page::default() }, &g, &names.iter().map(|n| n.to_string()).collect::<Vec<_>>())
    };
    assert!(along(row(), &[LEFT, RIGHT], &[]) && along(row(), &[RIGHT, LEFT], &["", "6"]));
    // A contact: two names, or a ring without a stub. No line from one ring to the other.
    assert!(!along(row(), &[LEFT, RIGHT], &["13", "14"]));
    assert!(!along(row()[..3].to_vec(), &[LEFT, RIGHT], &[]) && !along(row()[..5].to_vec(), &[LEFT, RIGHT], &[]));
    let mut open = row();
    open.remove(2);
    assert!(!along(open, &[LEFT, RIGHT], &[]));
    // One side alone, a conductor at a stub, one conductor at both.
    assert!(!along(row(), &[LEFT], &[]) && !along(row(), &[LEFT, ([34.0, 28.0], 1, Dir::Up)], &[]) && !along(row(), &[LEFT, (RIGHT.0, 0, Dir::Right)], &[]));
}

#[test]
fn a_terminal_of_a_strip_may_be_connected_on_one_side() {
    let one = || group(3, &[ABOVE]);
    let page = terminal(1.0);
    for number in ["", "7", "PE", "1.2"] {
        assert!(ends_at(&page, &one(), "-X1", number), "{number}");
    }
    // The address of a card, no strip, both sides connected.
    assert!(!ends_at(&page, &one(), "-X1", "I0.2") && !ends_at(&page, &one(), "-X1", "Q4.0"));
    assert!(!ends_at(&page, &one(), "-K1", "7") && !ends_at(&page, &one(), "", "7"));
    assert!(!ends_at(&page, &group(3, &[ABOVE, BELOW]), "-X1", "7"));
}

#[test]
fn a_terminal_has_a_connection_at_its_free_side() {
    let one = group(3, &[ABOVE]);
    let free = |others: Vec<Path>, more: Vec<Group>| {
        let mut page = terminal(1.0);
        page.paths.extend(others);
        free_side(&page, &Drawing { groups: [vec![one.clone()], more].concat(), ..Drawing::default() }, &one)
    };
    assert_eq!(free(Vec::new(), Vec::new()), Some([30.0, 32.0]));
    // A line or a circle there, and the connection of another symbol. What is farther off does not count.
    assert_eq!(free(vec![line(3, [20.0, 32.0], [40.0, 32.0])], Vec::new()), None);
    assert_eq!(free(vec![path(3, vec![Segment::Circle { c: [30.0, 32.5], r: 0.5 }])], Vec::new()), None);
    assert_eq!(free(Vec::new(), vec![group(0, &[([30.0, 32.2], 1, Dir::Down)])]), None);
    assert_eq!(free(vec![line(3, [20.0, 33.0], [40.0, 33.0])], Vec::new()), Some([30.0, 32.0]));
    // Both sides connected, and a line to the side instead of across.
    let page = terminal(1.0);
    assert_eq!(free_side(&page, &Drawing::default(), &group(3, &[ABOVE, BELOW])), None);
    let mut corner = terminal(1.0);
    corner.paths[2] = line(2, [31.0, 30.0], [32.0, 30.0]);
    assert_eq!(free_side(&corner, &Drawing::default(), &one), None);
}

#[test]
fn a_wired_terminal_has_a_connection_at_each_stub_without_a_conductor() {
    let g = group(7, &[LEFT, RIGHT, ([34.0, 32.0], 2, Dir::Down)]);
    let free = |others: Vec<Path>, more: Vec<Group>| {
        let page = Page { width: 200.0, height: 100.0, paths: [row(), others].concat(), ..Page::default() };
        free_stubs(&page, &Drawing { groups: [vec![g.clone()], more].concat(), ..Drawing::default() }, &g)
    };
    assert_eq!(free(Vec::new(), Vec::new()), [[34.0, 28.0], [30.0, 28.0], [30.0, 32.0]]);
    // A line past two of the ends, and the connection of another symbol at the third.
    assert_eq!(free(vec![line(7, [20.0, 28.0], [40.0, 28.0])], Vec::new()), [[30.0, 32.0]]);
    assert_eq!(free(Vec::new(), vec![group(0, &[([30.0, 32.0], 3, Dir::Down)])]), [[34.0, 28.0], [30.0, 28.0]]);
    // Nothing but the rings and the line between them.
    let page = Page { width: 200.0, height: 100.0, paths: row(), ..Page::default() };
    assert!(free_stubs(&page, &Drawing::default(), &group(3, &[LEFT, RIGHT])).is_empty());
}

#[test]
fn a_circle_on_the_edge_of_a_box_is_no_terminal() {
    let circle = path(0, vec![Segment::Circle { c: [30.0, 30.0], r: 0.5 }]);
    let with = |other: Path| Page { width: 200.0, height: 100.0, paths: vec![circle.clone(), line(1, [27.0, 30.0], [29.5, 30.0]), other], ..Page::default() };
    let input = group(2, &[([27.0, 30.0], 0, Dir::Left)]);
    assert!(!ends_at(&with(line(2, [30.5, 10.0], [30.5, 50.0])), &input, "-X1", "36"));
    assert!(!ends_at(&with(sides(2, [30.5, 10.0, 60.0, 50.0])), &input, "-X1", "36"));
    assert!(!ends_at(&with(path(2, vec![Segment::Rect([30.5, 10.0], [60.0, 50.0])])), &input, "-X1", "36"));
    // The line of the strip goes through the circle, and that of another conductor stops at it.
    assert!(ends_at(&with(line(2, [30.0, 10.0], [30.0, 50.0])), &input, "-X1", "36"));
    assert!(ends_at(&with(line(2, [30.5, 30.0], [40.0, 30.0])), &input, "-X1", "36"));
}

/// A terminal whose lines end `gap` outside the circle.
fn apart(gap: f64, pen: f64) -> Page {
    let mut page = terminal(0.5);
    page.paths[1] = line(1, [30.0, 29.5 - gap], [30.0, 28.0]);
    page.paths[2] = line(2, [30.0, 30.5 + gap], [30.0, 32.0]);
    for p in &mut page.paths {
        p.stroke = Some(Stroke { color: [0; 3], width: pen, dash: Vec::new() });
    }
    page
}

#[test]
fn the_lines_of_a_terminal_may_end_at_the_outside_of_its_stroke() {
    let both = group(3, &[ABOVE, BELOW]);
    assert!(is_terminal(&apart(0.133, 0.266), &both, "-X1") && leads_through(&apart(0.133, 0.266), &both, &[]));
    // Farther off than the stroke is wide, and a stroke as wide as the circle.
    assert!(!is_circle(&apart(0.133, 0.05), &both) && !is_circle(&apart(0.3, 0.266), &both) && !is_circle(&apart(0.3, 2.0), &both));
}

#[test]
fn a_terminal_with_one_line_has_its_free_side_there() {
    let paths = vec![path(0, vec![Segment::Circle { c: [30.0, 30.0], r: 0.5 }]), line(1, [30.0, 29.5], [30.0, 28.0])];
    let free = |pin: Point, more: Vec<Path>| {
        let page = Page { width: 200.0, height: 100.0, paths: [paths.clone(), more].concat(), ..Page::default() };
        let one = group(2, &[(pin, 0, Dir::Down)]);
        free_side(&page, &Drawing { groups: vec![one.clone()], ..Drawing::default() }, &one)
    };
    assert_eq!(free([30.0, 30.5], Vec::new()), Some([30.0, 28.0]));
    // Something drawn at the line, a conductor at the line, which may be that of a device, and one at the side.
    assert_eq!(free([30.0, 30.5], vec![line(2, [20.0, 28.0], [40.0, 28.0])]), None);
    assert_eq!(free([30.0, 28.0], Vec::new()), None);
    assert_eq!(free([30.5, 30.0], Vec::new()), None);
}

#[test]
fn the_connection_at_the_edge_of_a_device_leads_out_of_it() {
    let device = [20.0, 40.0, 60.0, 80.0];
    let of = |c: Point, end: Point, pin: Point| {
        let way = [(end[0] - c[0]).signum(), (end[1] - c[1]).signum()];
        let from = if end[0] == c[0] { [c[0], c[1] + 0.5 * way[1]] } else { [c[0] + 0.5 * way[0], c[1]] };
        let page = Page { width: 200.0, height: 100.0, paths: vec![path(0, vec![Segment::Circle { c, r: 0.5 }]), line(1, from, end)], ..Page::default() };
        on_side_of(&page, &group(2, &[(pin, 0, Dir::Up)]), device)
    };
    assert!(of([30.0, 40.0], [30.0, 35.0], [30.0, 35.0]) && of([30.0, 80.0], [30.0, 85.0], [30.0, 85.0]));
    assert!(of([20.0, 50.0], [15.0, 50.0], [15.0, 50.0]) && of([60.0, 50.0], [65.0, 50.0], [65.0, 50.0]));
    // Into the device, left and right of it at the same height, and a conductor that ends at the circle.
    assert!(!of([30.0, 40.0], [30.0, 45.0], [30.0, 45.0]));
    assert!(!of([10.0, 40.0], [10.0, 35.0], [10.0, 35.0]) && !of([70.0, 40.0], [70.0, 35.0], [70.0, 35.0]));
    assert!(!of([30.0, 40.0], [30.0, 35.0], [29.5, 40.0]));
}

#[test]
fn a_terminal_that_can_be_opened_has_a_slanted_line_across_its_circle() {
    let leads = |more: Vec<Path>| {
        let mut page = terminal(0.66);
        page.paths.extend(more);
        leads_through(&page, &group(page.paths.len(), &[ABOVE, BELOW]), &[])
    };
    let slant = |x: f64| line(3, [x - 1.0, 30.8], [x + 1.0, 29.2]);
    let stub = line(4, [32.6, 30.0], [30.8, 30.0]);
    assert!(leads(vec![slant(30.0)]) && leads(vec![slant(30.0), stub]));
    // Beside the middle, only within the circle, and the cross of a lamp.
    assert!(!leads(vec![slant(30.3)]) && !leads(vec![line(3, [29.5, 30.4], [30.5, 29.6])]));
    assert!(!leads(vec![slant(30.0), line(4, [29.0, 29.2], [31.0, 30.8])]));
}

#[test]
fn a_dashed_line_from_terminal_to_terminal_is_none_of_their_conductors() {
    let page = Page { width: 200.0, height: 100.0, paths: vec![path(0, vec![Segment::Circle { c: [50.0, 30.0], r: 0.6 }]), line(1, [50.0, 27.5], [50.0, 29.4]), line(2, [50.0, 30.6], [50.0, 32.5])], ..Page::default() };
    let g = group(3, &[([50.0, 27.5], 0, Dir::Up), ([50.0, 30.0], 1, Dir::Right), ([50.0, 32.5], 2, Dir::Down)]);
    let wiring = |dashed: bool| {
        let wire = |a: Point, b: Point, dashed: bool| crate::wires::Wire { a, b, width: 250, color: [0; 3], dashed, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
        Wiring { wires: vec![wire([50.0, 10.0], [50.0, 27.5], false), wire([50.0, 30.0], [70.0, 30.0], dashed), wire([50.0, 32.5], [50.0, 60.0], false)], ..Wiring::default() }
    };
    assert_eq!(dashes_across(&page, &g, &wiring(true)), [1]);
    // A solid line is a branch, and a dashed conductor may end at the terminal where no other goes on.
    assert!(dashes_across(&page, &g, &wiring(false)).is_empty());
    let end = group(3, &[([50.0, 27.5], 0, Dir::Up), ([50.0, 30.0], 1, Dir::Right)]);
    assert!(dashes_across(&page, &end, &wiring(true)).is_empty());
}

#[test]
fn a_dashed_line_is_across_a_terminal_only_where_its_conductor_leads_through_the_middle() {
    let wire = |a: Point, b: Point, dashed: bool| crate::wires::Wire { a, b, width: 250, color: [0; 3], dashed, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    // The middle of the circle, and the ends of the lines at the other connections.
    let across = |x: f64, up: Point, down: [Point; 2]| {
        let page = Page { width: 200.0, height: 100.0, paths: vec![path(0, vec![Segment::Circle { c: [x, 30.0], r: 0.6 }]), line(1, [x, 27.5], [x, 29.4]), line(2, [x, 30.6], [x, 32.5])], ..Page::default() };
        let g = group(3, &[([50.0, 27.5], 0, Dir::Up), ([50.0, 30.0], 1, Dir::Right), (down[0], 2, Dir::Down)]);
        let w = Wiring { wires: vec![wire(up, [50.0, 27.5], false), wire([50.0, 30.0], [70.0, 30.0], true), wire(down[0], down[1], false)], ..Wiring::default() };
        dashes_across(&page, &g, &w)
    };
    let (up, down) = ([50.0, 10.0], [[50.0, 32.5], [50.0, 60.0]]);
    assert_eq!(across(50.0, up, down), [1]);
    // It ends beside the middle, a conductor goes off to the side, and one that stands beside the other.
    assert!(across(50.4, up, down).is_empty());
    assert!(across(50.0, [30.0, 27.5], down).is_empty() && across(50.0, up, [[50.0, 32.5], [70.0, 32.5]]).is_empty());
    assert!(across(50.0, up, [[51.0, 32.5], [51.0, 60.0]]).is_empty());
}

#[test]
fn a_conductor_ends_at_a_screw_with_its_slot() {
    let (middle, slot) = ([50.0, 30.0], ([50.0, 29.5], [50.0, 30.5]));
    let at = |p: Point, dir: Dir, slots: &[Stretch]| at_screw(middle, 1.0, p, dir, slots);
    assert!(at([49.4, 30.0], Dir::Left, &[slot]) && at([50.6, 30.1], Dir::Right, &[slot]));
    // It leads through the circle, past its middle, or ends outside it.
    assert!(!at([49.4, 30.0], Dir::Right, &[slot]) && !at([49.4, 30.6], Dir::Left, &[slot]) && !at([48.8, 30.0], Dir::Left, &[slot]));
    // No slot, one that goes beyond the circle or beside the middle, and two lines.
    for slots in [&[][..], &[([50.0, 28.5], [50.0, 31.5])], &[([50.5, 29.5], [50.5, 30.5])], &[slot, ([49.5, 30.0], [50.5, 30.0])]] {
        assert!(!at([49.4, 30.0], Dir::Left, slots), "{slots:?}");
    }
}
