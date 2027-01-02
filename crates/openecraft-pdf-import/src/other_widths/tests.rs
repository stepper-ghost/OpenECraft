use super::*;
use crate::page::{Stroke, Text};

/// The conductors of the page, and another width that proves nothing.
const MOST: f64 = 0.25;
const OTHER: f64 = 0.13;

fn drawn(width: f64, points: &[Point]) -> Path {
    Path { segments: points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), stroke: Some(Stroke { color: [0; 3], width, dash: vec![] }), ..Path::default() }
}

fn line(a: Point, b: Point) -> Path {
    drawn(OTHER, &[a, b])
}

fn ring(x: f64, y: f64) -> Path {
    Path { segments: vec![Segment::Circle { c: [x, y], r: 1.0 }], ..line([0.0; 2], [0.0; 2]) }
}

/// A filled arrow from x = 60 to its tip at x = 63.
fn arrow() -> Path {
    Path { stroke: None, fill: Some([0; 3]), ..drawn(OTHER, &[[63.0, 20.0], [60.0, 21.0], [60.0, 19.0], [63.0, 20.0]]) }
}

fn name(x: f64) -> Text {
    Text { text: "L1.3".into(), at: [x, 20.7], size: 2.0, width: 6.0, sure: true, ..Text::default() }
}

/// Which of these paths are conductors on a page with others in the width of most.
fn taken_with(paths: Vec<Path>, texts: Vec<Text>) -> Vec<bool> {
    let n = paths.len();
    let mut all = paths;
    all.push(drawn(MOST, &[[10.0, 80.0], [190.0, 80.0]]));
    all.extend((1..=17).map(|k| drawn(MOST, &[[10.0 * k as f64 + 5.0, 80.0], [10.0 * k as f64 + 5.0, 95.0]])));
    let mut page = Page { width: 200.0, height: 100.0, paths: all, texts, ..Page::default() };
    mark(&mut page);
    page.paths[..n].iter().map(|p| p.role == Role::Conductor).collect()
}

fn taken(paths: Vec<Path>) -> Vec<bool> {
    taken_with(paths, vec![])
}

#[test]
fn a_line_between_a_terminal_and_a_contact_is_a_conductor() {
    let contact = |blade: Path| vec![line([30.0, 21.0], [30.0, 40.0]), line([30.0, 48.0], [30.0, 60.0]), ring(30.0, 20.0), ring(30.0, 61.0), blade];
    assert_eq!(taken(contact(line([30.0, 40.0], [27.0, 49.0]))), [true, true, false, false, false]);
    // Without a blade nothing is known of the ends.
    assert_eq!(taken(contact(line([90.0, 40.0], [87.0, 49.0]))), [false; 5]);
    // Contacts alone, as at the outline of a letter N.
    assert_eq!(taken(vec![line([30.0, 21.0], [30.0, 40.0]), line([30.0, 40.0], [27.0, 49.0]), line([30.0, 48.0], [30.0, 60.0]), line([30.0, 21.0], [27.0, 12.0]), line([30.0, 13.0], [30.0, 5.0])]), [false; 5]);
    // Something is drawn in the gap.
    let mut paths = contact(line([30.0, 40.0], [27.0, 49.0]));
    paths.push(drawn(0.5, &[[30.0, 42.0], [30.0, 46.0]]));
    assert!(!taken(paths).contains(&true));
}

#[test]
fn a_thick_line_between_a_terminal_and_a_fuse_is_a_conductor() {
    let fuse = Path { segments: vec![Segment::Rect([28.5, 40.0], [31.5, 47.0])], ..line([0.0; 2], [0.0; 2]) };
    let square = Path { segments: vec![Segment::Rect([29.2, 19.0], [30.8, 20.6])], ..line([0.0; 2], [0.0; 2]) };
    assert_eq!(taken(vec![drawn(0.5, &[[30.0, 20.6], [30.0, 40.0]]), square, fuse]), [true, false, false]);
}

#[test]
fn an_arrow_with_a_name_is_a_reference_and_one_at_a_line_a_dimension() {
    let paths = |end: f64| vec![line([31.0, 20.0], [end, 20.0]), ring(30.0, 20.0), arrow()];
    assert_eq!(taken_with(paths(60.0), vec![name(64.0)]), [true, false, false]);
    assert_eq!(taken(paths(60.0)), [false; 3]);
    // The line goes to the tip, or the arrow points to a line across it.
    assert_eq!(taken_with(paths(63.0), vec![name(64.0)]), [false; 3]);
    let mut dimension = paths(60.0);
    dimension.push(line([63.0, 12.0], [63.0, 28.0]));
    assert_eq!(taken_with(dimension, vec![name(64.0)]), [false; 4]);
}

#[test]
fn every_end_of_a_net_counts() {
    let net = |last: Path| vec![drawn(OTHER, &[[30.0, 21.0], [30.0, 40.0], [60.0, 40.0]]), line([45.0, 40.0], [45.0, 59.0]), ring(30.0, 20.0), ring(61.0, 40.0), last];
    assert_eq!(taken(net(ring(45.0, 60.0))), [true, true, false, false, false]);
    assert_eq!(taken(net(ring(90.0, 60.0))), [false; 5]);
    // The edge of a housing that three leads come to.
    let mut rail = vec![line([10.0, 20.0], [90.0, 20.0])];
    for x in [30.0, 50.0, 70.0] {
        rail.extend([line([x, 20.0], [x, 39.0]), ring(x, 40.0)]);
    }
    assert!(!taken(rail).contains(&true));
}

#[test]
fn a_dot_is_no_terminal() {
    let dot = |x| Path { fill: Some([0; 3]), ..ring(x, 20.0) };
    let paths = |a, b| vec![line([31.0, 20.0], [59.0, 20.0]), a, b];
    assert_eq!(taken(paths(ring(30.0, 20.0), ring(60.0, 20.0))), [true, false, false]);
    assert_eq!(taken(paths(dot(30.0), dot(60.0))), [false; 3]);
    // A terminal filled with white.
    let white = |x| Path { fill: Some([255; 3]), ..ring(x, 20.0) };
    assert_eq!(taken(paths(white(30.0), white(60.0))), [true, false, false]);
}

/// A line between two terminals, and what is drawn around it.
fn between(more: Vec<Path>) -> bool {
    let mut paths = vec![line([31.0, 20.0], [59.0, 20.0]), ring(30.0, 20.0), ring(60.0, 20.0)];
    paths.extend(more);
    taken(paths)[0]
}

#[test]
fn drawings_of_things_have_no_conductors() {
    assert!(between(vec![]));
    // A tube between its sockets.
    assert!(!between(vec![line([31.0, 20.5], [59.0, 20.5])]));
    // The edge of a device with terminals at its corners.
    assert!(!between(vec![line([30.0, 21.0], [30.0, 50.0]), line([60.0, 21.0], [60.0, 50.0])]));
    // A grid with a circle at each of its places.
    assert!(!between(vec![line([10.0, 20.0], [29.0, 20.0]), line([30.0, 10.0], [30.0, 32.0])]));
    // Within a device from its edge on.
    assert!(!between(vec![Path { segments: vec![Segment::Rect([30.0, 10.0], [90.0, 50.0])], ..line([0.0; 2], [0.0; 2]) }]));
    // Walls go round.
    let walls = [[30.0, 20.0], [60.0, 20.0], [60.0, 50.0], [30.0, 50.0], [30.0, 20.0]];
    let mut paths: Vec<Path> = walls.windows(2).map(|w| line(w[0], w[1])).collect();
    paths.extend([line([11.0, 30.0], [30.0, 30.0]), line([60.0, 30.0], [79.0, 30.0]), ring(10.0, 30.0), ring(80.0, 30.0)]);
    assert!(!taken(paths).contains(&true));
}

#[test]
fn hoses_are_told_by_their_plastic_and_diameters() {
    for s in ["2xPA12 2x8/6", "PUN-8x1,25", "PU 6x4", "PUR 6/4", "PA Ø8", "Hose 1"] {
        assert!(names_hose(s), "{s}");
    }
    for s in ["2x0,75", "3x1.5", "4G2.5", "PUR 3x0,75", "PUR 4G2.5", "PUR 6x4", "PU 3x1.5", "PA 4x2,5 mm²", "3/N/PE 6/4", "PA12", "8/6"] {
        assert!(!names_hose(s), "{s}");
    }
}

#[test]
fn hoses_are_no_conductors() {
    let text = |s: &str, x: f64, y: f64| Text { text: s.into(), at: [x, y], size: 2.0, width: 10.0, sure: true, ..Text::default() };
    // Two lines between terminals and the mark of their bundle across them, its type at one end below it.
    let bundle = |mark: f64, s: &str| {
        let mut paths = vec![line([40.0, 21.0], [40.0, 59.0]), line([50.0, 21.0], [50.0, 59.0])];
        paths.extend([40.0, 50.0].into_iter().flat_map(|x| [ring(x, 20.0), ring(x, 60.0)]));
        paths.push(line([10.0, 40.0], [mark, 40.0]));
        taken_with(paths, vec![text(s, 12.0, 42.5)])[..2].to_vec()
    };
    assert_eq!(bundle(55.0, "2xPA12 2x8/6"), [false, false]);
    assert_eq!(bundle(55.0, "PUR 2x0.75"), [true, true]);
    // The mark does not reach the second line.
    assert_eq!(bundle(45.0, "2xPA12 2x8/6"), [false, true]);
    // The name along the line itself.
    let along = |s: &str, y: f64| taken_with(vec![line([31.0, 20.0], [59.0, 20.0]), ring(30.0, 20.0), ring(60.0, 20.0)], vec![text(s, 40.0, y)])[0];
    assert!(!along("PU 8/6", 19.0) && along("PU 8/6", 12.0) && along("2x1.5", 19.0));
}

#[test]
fn what_its_layer_says_stays() {
    let apart = Path { role: Role::Apart, ..line([31.0, 20.0], [59.0, 20.0]) };
    let mut page = Page { width: 200.0, height: 100.0, paths: vec![apart, ring(30.0, 20.0), ring(60.0, 20.0)], ..Page::default() };
    mark(&mut page);
    assert_eq!(page.paths[0].role, Role::Apart);
}

#[test]
fn conductors_are_found_where_only_the_form_has_lines_that_meet() {
    // The form in the width of most, on so many pages, and on the first one a conductor between a terminal and a contact,
    // and one from a terminal to something unknown.
    let first = |pages: usize| {
        let form = || std::iter::once(drawn(MOST, &[[10.0, 80.0], [190.0, 80.0]])).chain((1..=17).map(|k| drawn(MOST, &[[10.0 * k as f64 + 5.0, 80.0], [10.0 * k as f64 + 5.0, 95.0]])));
        let mut all: Vec<Page> = (0..pages).map(|_| Page { width: 200.0, height: 100.0, paths: form().collect(), ..Page::default() }).collect();
        all[0].paths.extend([line([30.0, 21.0], [30.0, 40.0]), line([30.0, 48.0], [30.0, 60.0]), ring(30.0, 20.0), ring(30.0, 61.0), line([30.0, 40.0], [27.0, 49.0])]);
        all[0].paths.extend([ring(90.0, 20.0), line([90.0, 21.0], [90.0, 40.0])]);
        wires::mark_symbol_widths(&mut all);
        mark(&mut all[0]);
        all.swap_remove(0)
    };
    let unknown = |page: &Page| crate::symbols::recognise(page).wiring.wires.iter().any(|w| w.paths.contains(&24));
    let page = first(6);
    assert_eq!((&page.form_widths[..], &page.wire_widths[..]), (&[250][..], &[130][..]));
    assert!(unknown(&page) && page.paths.iter().all(|p| p.role == Role::Open));
    // The same lines on this page alone may be conductors: the others count each for itself.
    let page = first(1);
    assert!(page.form_widths.is_empty() && page.wire_widths.is_empty() && !unknown(&page));
    assert!(page.paths[18].role == Role::Conductor && page.paths[24].role == Role::Open);
}

#[test]
fn boxes_with_more_corners_do_not_hide_the_width_of_the_conductors() {
    // Thick boxes, conductors between two terminals each, and lines that meet and lead to something unknown.
    let page = |conductors: usize| {
        let body = |x: f64| drawn(MOST, &[[x, 70.0], [x + 8.0, 70.0], [x + 8.0, 90.0], [x, 90.0], [x, 70.0]]);
        let mut paths: Vec<Path> = (0..12).map(|k| body(10.0 + 15.0 * k as f64)).collect();
        paths.extend([line([10.0, 10.0], [10.0, 50.0]), line([10.0, 30.0], [20.0, 30.0]), line([10.0, 40.0], [20.0, 40.0])]);
        for x in (0..conductors).map(|k| 40.0 + 15.0 * k as f64) {
            paths.extend([ring(x, 20.0), line([x, 21.0], [x, 49.0]), ring(x, 50.0)]);
        }
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        mark(&mut page);
        page
    };
    let found = |page: &Page| crate::symbols::recognise(page).wiring.wires.iter().any(|w| w.paths.contains(&12));
    let many = page(PROVEN);
    assert_eq!(many.wire_widths, [130]);
    assert!(found(&many) && many.paths[12].role == Role::Open && many.paths[16].role == Role::Conductor);
    // Fewer count each for itself.
    let few = page(PROVEN - 1);
    assert!(few.wire_widths.is_empty() && !found(&few) && few.paths[16].role == Role::Conductor);
}

#[test]
fn an_open_arrow_with_a_name_is_a_reference() {
    let head = |x: f64| [line([x, 20.0], [x - 3.0, 21.0]), line([x, 20.0], [x - 3.0, 19.0])];
    let paths = |both: bool| [vec![line([31.0, 20.0], [60.0, 20.0]), ring(30.0, 20.0)], head(60.0)[..if both { 2 } else { 1 }].to_vec()].concat();
    assert!(taken_with(paths(true), vec![name(61.0)])[0]);
    // Half a head, and no name.
    assert!(!taken_with(paths(false), vec![name(61.0)])[0]);
    assert!(!taken(paths(true))[0]);
}

#[test]
fn a_triangle_in_a_gap_is_no_contact() {
    let with = |blades: &[Path]| taken([&[line([30.0, 21.0], [30.0, 40.0]), line([30.0, 48.0], [30.0, 60.0]), ring(30.0, 20.0), ring(30.0, 61.0)], blades].concat())[0];
    let (left, right) = (line([30.0, 40.0], [27.0, 49.0]), line([30.0, 40.0], [33.0, 49.0]));
    assert!(with(std::slice::from_ref(&left)));
    assert!(!with(&[left, right]));
}

#[test]
fn three_lines_at_the_edge_of_a_device_are_a_square_terminal() {
    // The square at (30, 20) is open to the left, where the device is; the conductor goes to a circle.
    let square = |k: usize| [line([29.2, 19.2], [30.8, 19.2]), line([30.8, 19.2], [30.8, 20.8]), line([30.8, 20.8], [29.2, 20.8])][..k].to_vec();
    let with = |k: usize| taken([vec![line([30.8, 20.0], [59.0, 20.0]), ring(60.0, 20.0)], square(k)].concat())[0];
    assert!(with(3));
    assert!(!with(2));
}

/// A circle of two quarter arcs and a half one drawn as two curves, or only the upper part of it.
fn ring_in_pieces(x: f64, y: f64, whole: bool) -> Path {
    let arc = |start: f64, a: Point, b: Point| Segment::Arc { c: [x, y], a, b, r: 1.0, start, end: start + 90.0 };
    let (top, right, foot, left) = ([x, y - 1.0], [x + 1.0, y], [x, y + 1.0], [x - 1.0, y]);
    let mut segments = vec![Segment::Bezier([left, [x - 1.0, y - 0.55], [x - 0.55, y - 1.0], top]), arc(270.0, top, right)];
    if whole {
        segments.extend([arc(0.0, right, foot), Segment::Bezier([foot, [x - 0.55, y + 1.0], [x - 1.0, y + 0.55], left])]);
    }
    Path { segments, ..line([0.0; 2], [0.0; 2]) }
}

#[test]
fn a_circle_drawn_in_pieces_is_a_terminal() {
    let to = |last: Path| taken(vec![line([30.0, 21.0], [30.0, 59.0]), ring(30.0, 20.0), last])[0];
    assert!(to(ring_in_pieces(30.0, 60.0, true)));
    // Two quarters are the bow of a line, and a filled circle is a dot.
    assert!(!to(ring_in_pieces(30.0, 60.0, false)));
    assert!(!to(Path { fill: Some([0; 3]), ..ring_in_pieces(30.0, 60.0, true) }));
}

#[test]
fn numbers_that_are_no_diameters_make_no_hose() {
    for s in ["PUN 20x1.25", "PA 8/7.5", "PA 3/1", "PU 6.5x4", "PU 6x4.5", "PUN 8x0", "PUN 8x2.5", "PA Øx", "PU 8/6 mm²", "PU 8/6 mm2", "AxPA12 8/6", "xPA12 8/6"] {
        assert!(!names_hose(s), "{s}");
    }
}

#[test]
fn the_name_of_a_hose_stands_along_its_own_line() {
    let text = |x: f64, y: f64, angle: f64| Text { text: "PU 8/6".into(), at: [x, y], size: 2.0, width: 10.0, sure: true, angle, ..Text::default() };
    let stays = |t: Text| taken_with(vec![line([31.0, 20.0], [59.0, 20.0]), ring(30.0, 20.0), ring(60.0, 20.0)], vec![t])[0];
    assert!(!stays(text(40.0, 19.0, 0.0)));
    // Across it, and mostly beyond its end.
    assert!(stays(text(45.0, 15.0, 90.0)) && stays(text(56.0, 19.0, 0.0)));
}

#[test]
fn the_mark_of_a_bundle_has_the_name_and_leads_to_nothing() {
    let hoses = |y: f64, more: Option<Path>| {
        let mut paths = vec![line([40.0, 21.0], [40.0, 59.0]), line([50.0, 21.0], [50.0, 59.0])];
        paths.extend([40.0, 50.0].into_iter().flat_map(|x| [ring(x, 20.0), ring(x, 60.0)]));
        paths.push(line([10.0, 40.0], [55.0, 40.0]));
        paths.extend(more);
        let name = Text { text: "2xPA12 2x8/6".into(), at: [12.0, y], size: 2.0, width: 10.0, sure: true, ..Text::default() };
        taken_with(paths, vec![name])[..2] == [false, false]
    };
    assert!(hoses(42.5, None));
    // The name stands farther away, and the line across goes on.
    assert!(!hoses(50.0, None) && !hoses(42.5, Some(line([10.0, 30.0], [10.0, 50.0]))));
}

/// Conductors from a rail in a width of its own with a name at its end, each to a terminal; `more` is drawn in their width.
fn from_a_rail(conductors: usize, more: Vec<Path>) -> Vec<Width> {
    let most = (1..=17).map(|k| drawn(MOST, &[[10.0 * k as f64 + 5.0, 80.0], [10.0 * k as f64 + 5.0, 95.0]]));
    let mut paths: Vec<Path> = std::iter::once(drawn(MOST, &[[10.0, 80.0], [190.0, 80.0]])).chain(most).collect();
    paths.push(drawn(0.5, &[[20.0, 10.0], [180.0, 10.0]]));
    for x in (0..conductors).map(|k| 30.0 + 15.0 * k as f64) {
        paths.extend([line([x, 10.0], [x, 39.0]), ring(x, 40.0)]);
    }
    paths.extend(more);
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    mark(&mut page);
    page.wire_widths
}

#[test]
fn lines_that_lead_from_a_rail_to_symbols_show_their_width_and_that_of_the_rail() {
    assert_eq!(from_a_rail(LEADING, vec![]), [130, 500]);
    assert!(from_a_rail(LEADING - 1, vec![]).is_empty());
    // As many lines that lead to nothing, as in a drawing of something.
    let nothing = |n: usize| (0..n).map(|k| line([30.0 + 10.0 * k as f64, 50.0], [30.0 + 10.0 * k as f64, 70.0])).collect();
    assert_eq!(from_a_rail(LEADING, nothing(LEADING - 1)), [130, 500]);
    assert!(from_a_rail(LEADING, nothing(LEADING)).is_empty());
    // Other lines as thick as the rail that nothing comes from.
    let thick = |y: f64| drawn(0.5, &[[20.0, y], [180.0, y]]);
    assert_eq!(from_a_rail(LEADING, vec![thick(60.0)]), [130]);
}

/// The same conductors, and a device with terminals at its edge in whose outline lines of their width join two of these.
fn beside_a_device(around: bool) -> Vec<Role> {
    let rect = |x: f64, y: f64, w: f64, h: f64| drawn(0.6, &[[x, y], [x + w, y], [x + w, y + h], [x, y + h], [x, y]]);
    let most = (1..=17).map(|k| drawn(MOST, &[[10.0 * k as f64 + 5.0, 80.0], [10.0 * k as f64 + 5.0, 95.0]]));
    let mut paths: Vec<Path> = std::iter::once(drawn(MOST, &[[10.0, 80.0], [190.0, 80.0]])).chain(most).collect();
    for x in (0..LEADING).map(|k| 30.0 + 15.0 * k as f64) {
        paths.extend([line([x, 10.0], [x, 39.0]), ring(x, 40.0)]);
    }
    paths.extend([rect(120.0, 41.0, 40.0, 20.0), ring(130.0, 41.0), ring(145.0, 41.0)]);
    if around {
        paths.extend([rect(110.0, 30.0, 60.0, 40.0), ring(125.0, 30.0), ring(155.0, 30.0)]);
    }
    let at = paths.len();
    // In the device, and from its edge to that of the place around it.
    paths.extend([line([130.0, 42.0], [130.0, 46.0]), line([130.0, 46.0], [145.0, 46.0]), line([145.0, 46.0], [145.0, 42.0]), line([130.0, 31.5], [130.0, 40.0])]);
    paths.push(drawn(0.5, &[[20.0, 10.0], [180.0, 10.0]]));
    let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
    mark(&mut page);
    assert!(page.wire_widths.contains(&130), "{:?}", page.wire_widths);
    page.paths[at..at + 4].iter().map(|p| p.role).collect()
}

#[test]
fn what_is_drawn_in_a_device_joins_none_of_its_terminals() {
    for around in [false, true] {
        let roles = beside_a_device(around);
        assert!(roles[..3].iter().all(|r| *r == Role::Apart) && roles[3] != Role::Apart, "{around} {roles:?}");
    }
}

#[test]
fn a_thick_rail_with_conductors_in_dots_at_it_is_one_of_them() {
    // A line in a width of its own over the conductors down from it, with dots at so many of them, and with `more`.
    let rail = |dots: usize, more: &[Path]| {
        let dot = |x: f64| Path { stroke: None, fill: Some([0; 3]), segments: vec![Segment::Circle { c: [x, 20.0], r: 0.6 }], ..Path::default() };
        let at = |k: usize| 60.0 + 30.0 * k as f64;
        let mut paths = vec![drawn(0.45, &[[30.0, 20.0], [180.0, 20.0]])];
        paths.extend((0..3).map(|k| line([at(k), 20.0], [at(k), 50.0])));
        paths.extend((0..dots).map(|k| dot(at(k))));
        paths.extend(more.iter().cloned());
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        // The conductors' width is that of a grid of lines elsewhere.
        page.paths.push(line([10.0, 90.0], [190.0, 90.0]));
        page.paths.extend((0..20).map(|k| line([12.0 + 8.0 * k as f64, 90.0], [12.0 + 8.0 * k as f64, 70.0])));
        mark(&mut page);
        page.paths[0].role == Role::Conductor
    };
    assert!(rail(3, &[]) && rail(2, &[]));
    // One dot, and the upper side of a box.
    let sides = [drawn(0.45, &[[30.0, 20.0], [30.0, 60.0]]), drawn(0.45, &[[180.0, 20.0], [180.0, 60.0]])];
    assert!(!rail(1, &[]) && !rail(3, &sides));
}
