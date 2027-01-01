use super::*;
use crate::page::Stroke;

fn path(lines: &[Stretch]) -> Path {
    Path { segments: lines.iter().map(|(a, b)| Segment::Line(*a, *b)).collect(), stroke: Some(Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), ..Path::default() }
}

fn boxed([x0, y0, x1, y1]: Rect) -> [Stretch; 4] {
    let c = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
    [0, 1, 2, 3].map(|k| (c[k], c[(k + 1) % 4]))
}

/// Nets of one line each, held by what the paths and the other nets draw at their ends.
fn runs(page: &Page, nets: &[Stretch]) -> Vec<Run> {
    let drawn: Vec<(Of, Stretch)> = page.paths.iter().enumerate().flat_map(|(i, p)| p.segments.iter().filter_map(Segment::ends).map(move |l| (Of::Path(i), l))).chain(nets.iter().enumerate().map(|(n, l)| (Of::Net(n), *l))).collect();
    let held = |n: usize, p: Point| drawn.iter().filter(|(of, l)| *of != Of::Net(n) && from_line(p, l.0, l.1) <= REACH).copied().collect();
    nets.iter().enumerate().map(|(n, l)| Run { net: n, lines: vec![*l], ends: [l.0, l.1].map(|p| (p, held(n, p))).to_vec() }).collect()
}

fn found(paths: Vec<Path>, nets: &[Stretch]) -> Vec<usize> {
    let page = Page { width: 420.0, height: 297.0, paths, ..Page::default() };
    let mut out: Vec<usize> = lines(&page, &HashSet::new(), &runs(&page, nets), &[]).into_iter().collect();
    out.sort_unstable();
    out
}

/// The top of a title block right of a line of the form and one column line of it, a line from the frame to a symbol, one between two symbols.
const NETS: [Stretch; 4] = [([250.0, 240.0], [400.0, 240.0]), ([300.0, 240.0], [300.0, 280.0]), ([20.0, 100.0], [98.0, 100.0]), ([102.0, 100.0], [148.0, 100.0])];

fn symbols() -> Vec<Path> {
    vec![path(&boxed([98.0, 97.0, 102.0, 103.0])), path(&boxed([148.0, 97.0, 152.0, 103.0]))]
}

#[test]
fn what_hangs_on_the_frame_of_the_sheet_is_a_form() {
    let left = path(&[([250.0, 10.0], [250.0, 280.0])]);
    let sheet = [20.0, 10.0, 400.0, 280.0];
    let one = [symbols(), vec![left.clone(), path(&boxed(sheet))]].concat();
    assert_eq!(found(one, &NETS), [0, 1]);
    // The frame drawn as four lines.
    let four = [symbols(), vec![left.clone()], boxed(sheet).iter().map(|l| path(&[*l])).collect()].concat();
    assert_eq!(found(four, &NETS), [0, 1]);
    // Three of them are none.
    let three = [symbols(), vec![left], boxed(sheet)[..3].iter().map(|l| path(&[*l])).collect()].concat();
    assert!(found(three, &NETS).is_empty());
}

#[test]
fn a_line_held_by_more_than_the_form_stays() {
    // A symbol touches the end of the column line; the top of the block passes there and stays one of the form.
    let paths = vec![path(&boxed([20.0, 10.0, 400.0, 280.0])), path(&[([250.0, 10.0], [250.0, 280.0])]), path(&[([298.0, 238.0], [302.0, 242.0])])];
    assert_eq!(found(paths, &NETS[..2]), [0]);
}

#[test]
fn the_partitions_of_a_box_are_no_conductors() {
    let body = || path(&boxed([100.0, 50.0, 200.0, 90.0]));
    let part = ([140.0, 50.0], [140.0, 90.0]);
    let shelf = ([140.0, 70.0], [200.0, 70.0]);
    assert_eq!(found(vec![body()], &[part, shelf]), [0, 1]);
    // A conductor arrives at the edge from outside where the line in the box begins.
    assert_eq!(found(vec![body()], &[part, shelf, ([140.0, 20.0], [140.0, 50.0])]), Vec::<usize>::new());
    // One end is open, or at a symbol in the box.
    assert!(found(vec![body()], &[([140.0, 50.0], [140.0, 80.0])]).is_empty());
    assert!(found(vec![body(), path(&boxed([138.0, 80.0, 142.0, 84.0]))], &[([140.0, 50.0], [140.0, 80.0])]).is_empty());
}

#[test]
fn the_outline_between_the_circles_of_a_device_is_no_conductor() {
    // Four connections on the upper edge, the line drawn between them; a conductor arrives at each from above.
    let circle = |x: f64| Path { segments: vec![Segment::Circle { c: [x, 50.0], r: 0.9 }], ..path(&[]) };
    let places = [110.0, 120.0, 130.0, 140.0];
    let mut nets: Vec<Stretch> = [110.0, 120.0, 130.0].iter().map(|x: &f64| ([*x + 0.9, 50.0], [*x + 9.1, 50.0])).collect();
    nets.extend(places.iter().map(|x| ([*x, 20.0], [*x, 49.1])));
    let found = |circles: usize, foot: f64| {
        let mut paths: Vec<Path> = places[..circles].iter().map(|x| circle(*x)).collect();
        let body = [([109.1, 50.0], [100.0, 50.0]), ([100.0, 50.0], [100.0, foot]), ([100.0, foot], [150.0, foot]), ([150.0, foot], [150.0, 50.0]), ([150.0, 50.0], [140.9, 50.0])];
        paths.push(path(&body));
        // What the nets are made of is drawn too.
        paths.extend(nets.iter().map(|l| path(&[*l])));
        let page = Page { width: 420.0, height: 297.0, paths, ..Page::default() };
        let mut out: Vec<usize> = outlines(&page, &runs(&page, &nets)).into_iter().collect();
        out.sort_unstable();
        out
    };
    assert_eq!(found(4, 80.0), [0, 1, 2]);
    // Without the circles there are gaps; a row lower than any device is a strip of terminals with bridges.
    assert!(found(2, 80.0).is_empty());
    assert!(found(4, 55.0).is_empty());
}

#[test]
fn the_outline_of_a_device_with_two_connections_is_no_conductor() {
    // A connection in the upper side and one in the lower, each with a conductor from outside, and the halves between them.
    let circle = |y: f64| Path { segments: vec![Segment::Circle { c: [115.0, y], r: 0.9 }], ..path(&[]) };
    let half = |net: usize, a: f64, b: f64, foot: f64| Run { net, ..way(&[[a, 50.0], [b, 50.0], [b, foot], [a, foot]]) };
    let found = |foot: f64, comes: bool| {
        let halves = [half(0, 114.1, 110.0, foot), half(1, 115.9, 120.0, foot)];
        let mut paths = vec![circle(50.0), circle(foot)];
        paths.extend(halves.iter().map(|r| path(&r.lines)));
        if comes {
            paths.push(path(&[([115.0, 20.0], [115.0, 49.1]), ([115.0, foot + 0.9], [115.0, 100.0])]));
        }
        let mut out: Vec<usize> = outlines(&Page { width: 420.0, height: 297.0, paths, ..Page::default() }, &halves).into_iter().collect();
        out.sort_unstable();
        out
    };
    assert_eq!(found(64.0, true), [0, 1]);
    assert_eq!(found(56.0, true), [0, 1]);
    // Two lamps side by side in a loop of conductors, and a box too low for a device.
    assert!(found(64.0, false).is_empty());
    assert!(found(54.0, true).is_empty());
}

#[test]
fn the_outline_of_a_device_parted_by_the_cups_of_its_plugs_is_no_conductor() {
    // Three cups in the upper side with their middle a little above it, and what the cups leave of the outline.
    let found = |apart: f64, turned: bool| {
        let places = [0.0, 1.0, 2.0].map(|n| 110.0 + n * apart);
        let (from, to) = (places[0] - 0.8, places[2] + 0.8);
        let nets = [way(&[[from, 50.0], [100.0, 50.0], [100.0, 80.0], [150.0, 80.0], [150.0, 50.0], [to, 50.0]]), Run { net: 1, ..way(&[[places[0] + 0.8, 50.0], [places[1] - 0.8, 50.0]]) }];
        let cup = |x: f64| {
            let (c, r) = ([x, 49.8], 0.8);
            let ends = if turned { [[x, 50.6], [x, 49.0]] } else { [[x + r, 49.8], [x - r, 49.8]] };
            Path { segments: vec![Segment::Arc { c, a: ends[0], b: ends[1], r, start: 0.0, end: 180.0 }], ..path(&[]) }
        };
        let mut paths: Vec<Path> = places.iter().map(|x| cup(*x)).collect();
        paths.extend(nets.iter().map(|r| path(&r.lines)));
        paths.push(path(&[([places[1] + 0.8, 50.0], [places[2] - 0.8, 50.0])]));
        let mut out: Vec<usize> = outlines(&Page { width: 420.0, height: 297.0, paths, ..Page::default() }, &nets).into_iter().collect();
        out.sort_unstable();
        out
    };
    assert_eq!(found(10.0, false), [0, 1]);
    // The arcs of a winding in a loop of conductors, and cups that open along the line, as plugs within conductors.
    assert!(found(1.7, false).is_empty());
    assert!(found(10.0, true).is_empty());
}

/// A net along these points.
fn way(points: &[Point]) -> Run {
    let ends = [points[0], points[points.len() - 1]].map(|p| (p, Vec::new())).to_vec();
    Run { net: 0, lines: points.windows(2).map(|w| (w[0], w[1])).collect(), ends }
}

#[test]
fn an_outline_from_one_connection_of_a_device_to_the_other_is_told_from_a_bridge() {
    // A box open at a terminal in its lower side, one with two terminals there, and drawn in more pieces.
    let around = |a: f64, b: f64| way(&[[a, 43.0], [10.0, 43.0], [10.0, 26.0], [30.0, 26.0], [30.0, 43.0], [b, 43.0]]);
    assert!(goes_around(&around(19.0, 20.5)) && goes_around(&around(16.0, 23.5)));
    assert!(goes_around(&way(&[[19.0, 43.0], [10.0, 43.0], [10.0, 30.0], [10.0, 26.0], [30.0, 26.0], [30.0, 43.0], [20.5, 43.0]])));
    // The body of a fuse holder with shoulders.
    let body = [[12.0, 14.0], [12.0, 10.0], [16.0, 10.0], [16.0, 11.0], [24.0, 11.0], [24.0, 21.0], [16.0, 21.0], [16.0, 22.0], [12.0, 22.0], [12.0, 18.0]];
    assert!(goes_around(&way(&body)));
    // A bridge beside a device, one around a wide device, and one back over it from the same side.
    assert!(!goes_around(&way(&[[20.0, 10.0], [30.0, 10.0], [30.0, 30.0], [20.0, 30.0]])));
    assert!(!goes_around(&around(12.0, 28.0)));
    assert!(!goes_around(&way(&[[20.0, 10.0], [30.0, 10.0], [30.0, 5.0], [5.0, 5.0], [5.0, 20.0], [20.0, 20.0]])));
    // A branch on the way, and a third end.
    let mut branched = around(19.0, 20.5);
    branched.lines.push(([30.0, 26.0], [50.0, 26.0]));
    assert!(!goes_around(&branched));
    branched.ends.push(([50.0, 26.0], Vec::new()));
    assert!(!goes_around(&branched));
}

/// The frame of a sheet whose title block has no line at its foot: the sides go on below the line above it.
fn open_below() -> Vec<Stretch> {
    vec![([3.0, 3.0], [420.0, 3.0]), ([3.0, 3.0], [2.96, 270.0]), ([420.0, 0.0], [420.0, 290.0]), ([0.0, 270.0], [420.0, 270.0]), ([0.0, 0.0], [420.0, 0.0]), ([0.0, 0.0], [0.0, 290.0])]
}

#[test]
fn a_frame_whose_sides_go_on_below_it_is_one() {
    // One side is drawn as wide as conductors, with the ticks of the rows on it: a net with many ends.
    let lines: Vec<Stretch> = open_below();
    let tick = |y: f64| ([0.0, y], [3.0, y]);
    let frame = |lines: &[Stretch]| -> Vec<usize> {
        let paths: Vec<Path> = lines.iter().map(|l| path(&[*l])).collect();
        let page = Page { width: 420.0, height: 297.0, paths, ..Page::default() };
        let all: Vec<(Point, Vec<(Of, Stretch)>)> = [[3.0, 3.0], [2.96, 270.0], [0.0, 90.0], [0.0, 180.0]].iter().map(|p| (*p, page.paths.iter().enumerate().filter(|(i, _)| *i != 1).flat_map(|(i, p)| p.segments.iter().filter_map(Segment::ends).map(move |l| (Of::Path(i), l))).filter(|(_, l)| from_line(*p, l.0, l.1) <= REACH).collect())).collect();
        let side = Run { net: 0, lines: vec![([2.98, 3.0], [2.98, 90.0]), ([2.98, 90.0], [2.98, 180.0]), ([2.98, 180.0], [2.98, 270.0]), tick(90.0), tick(180.0)], ends: all };
        // A conductor between two devices stays one.
        let wire = Run { net: 1, lines: vec![([102.0, 100.0], [148.0, 100.0])], ends: vec![([102.0, 100.0], Vec::new()), ([148.0, 100.0], Vec::new())] };
        let mut out: Vec<usize> = super::lines(&page, &HashSet::from([1]), &[side, wire], &[]).into_iter().collect();
        out.sort_unstable();
        out
    };
    assert_eq!(frame(&lines), [0]);
    // Lines as long away from the edges of the sheet may be rails with conductors between them.
    let rails = |by: f64| lines.iter().take(4).map(|(a, b)| ([a[0] * by + 20.0, a[1] * by + 20.0], [b[0] * by + 20.0, b[1] * by + 20.0])).collect::<Vec<Stretch>>();
    assert!(!frame(&rails(0.85)).contains(&1));
    let drawn = |lines: &[Stretch]| lines.iter().enumerate().map(|(i, l)| (i, vec![*l])).collect::<Vec<_>>();
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    assert_eq!(frames(&page, &drawn(&lines)).len(), 6);
    assert!(frames(&page, &drawn(&rails(0.85))).is_empty());
    // Without the line above the title block there is no frame, nor with one that is too far up.
    assert!(frames(&page, &drawn(&[&lines[..3], &lines[4..]].concat())).is_empty());
    let mut high = lines;
    high[3] = ([0.0, 120.0], [420.0, 120.0]);
    assert!(frames(&page, &drawn(&high)).is_empty());
}

#[test]
fn the_head_of_a_table_drawn_askew_is_no_symbol() {
    let table = || path(&boxed([24.0, 18.0, 129.0, 38.0]));
    let sides = |right: f64| [([24.0, 12.0], [24.0, 18.0]), ([129.0, right], [129.0, 18.0])];
    let head = |right: f64| path(&[([24.0, 12.0], [129.0, right])]);
    assert_eq!(found(vec![table(), head(12.7)], &sides(12.7)), [0, 1]);
    // As slanted as the blade of a contact, or a conductor beyond one of its ends.
    assert!(found(vec![table(), head(15.0)], &sides(15.0)).is_empty());
    let beyond = [sides(12.7)[0], sides(12.7)[1], ([129.0, 2.0], [129.0, 12.7])];
    assert!(found(vec![table(), head(12.7)], &beyond).is_empty());
}

#[test]
fn ticks_between_the_lines_of_a_frame_are_no_conductors() {
    // A line of the form lies on the inner frame and goes on to the outer one; it is known as no conductor already.
    let page = Page { width: 420.0, height: 297.0, paths: vec![path(&boxed([5.0, 5.0, 415.0, 292.0])), path(&boxed([10.0, 10.0, 410.0, 287.0]))], ..Page::default() };
    let ticks = [([60.0, 5.0], [60.0, 10.0]), ([200.0, 5.0], [200.0, 10.0])];
    let without_first = |first: Stretch| {
        let all = runs(&page, &[first, ticks[0], ticks[1]]);
        let mut out: Vec<usize> = lines(&page, &HashSet::new(), &all[1..], &[]).into_iter().collect();
        out.sort_unstable();
        out
    };
    assert_eq!(without_first(([5.0, 10.0], [174.0, 10.0])), [1, 2]);
    // One that leads away from a tick holds it.
    assert_eq!(without_first(([60.0, 10.0], [60.0, 50.0])), [2]);
    // Among the nets to look at the line along the frame is a part of it itself.
    assert_eq!(found(page.paths.clone(), &[([5.0, 10.0], [174.0, 10.0]), ticks[0], ticks[1]]), [0, 1, 2]);
}

#[test]
fn a_frame_with_rounded_corners_is_one() {
    // Within the outer frame four sides that stop before their corners, and ticks between both.
    let (r, [x0, y0, x1, y1]) = (5.0, [10.0, 10.0, 410.0, 287.0]);
    let sides = [([x0 + r, y0], [x1 - r, y0]), ([x0 + r, y1], [x1 - r, y1]), ([x0, y0 + r], [x0, y1 - r]), ([x1, y0 + r], [x1, y1 - r])];
    let arc = |c: Point, a: Point, b: Point, start: f64| Segment::Arc { c, a, b, r, start, end: start + 90.0 };
    let arcs = [
        arc([x0 + r, y0 + r], [x0, y0 + r], [x0 + r, y0], 180.0),
        arc([x1 - r, y0 + r], [x1 - r, y0], [x1, y0 + r], 270.0),
        arc([x1 - r, y1 - r], [x1, y1 - r], [x1 - r, y1], 0.0),
        arc([x0 + r, y1 - r], [x0 + r, y1], [x0, y1 - r], 90.0),
    ];
    let ticks = [([60.0, 5.0], [60.0, 10.0]), ([5.0, 100.0], [10.0, 100.0]), ([300.0, 270.0], [300.0, 287.0]), ([300.0, 270.0], [410.0, 270.0])];
    let outer = || path(&boxed([5.0, 5.0, 415.0, 292.0]));
    let round = |s: &Segment| Path { segments: vec![s.clone()], ..path(&[]) };
    let apart: Vec<Path> = [vec![outer()], sides.iter().map(|l| path(&[*l])).collect(), arcs.iter().map(round).collect()].concat();
    assert_eq!(found(apart.clone(), &ticks), [0, 1, 2, 3]);
    let whole = Path { segments: sides.iter().map(|l| Segment::Line(l.0, l.1)).chain(arcs).collect(), ..path(&[]) };
    assert_eq!(found(vec![outer(), whole], &ticks), [0, 1, 2, 3]);
    // Without the corners the lines are no frame, and a conductor between two symbols stays one.
    assert!(!found(apart[..5].to_vec(), &ticks).contains(&2));
    assert!(found([apart, symbols()].concat(), &NETS[3..]).is_empty());
}

#[test]
fn a_line_lies_along_another_with_its_greater_part() {
    let side = ([10.0, 10.0], [410.0, 10.0]);
    assert!(lies_along(&([5.0, 10.0], [174.0, 10.0]), &side) && lies_along(&([174.0, 10.0], [5.0, 10.0]), &side));
    assert!(!lies_along(&([400.0, 10.0], [440.0, 10.0]), &side));
    assert!(!lies_along(&([5.0, 12.0], [174.0, 12.0]), &side) && !lies_along(&([60.0, 5.0], [60.0, 15.0]), &side));
}

#[test]
fn the_sides_of_a_frame_that_go_on_beyond_its_corners_cross_at_the_edge_of_the_sheet() {
    // Top, left, right and the line above the title block, one of them drawn elsewhere.
    let sides = [([0.0, 2.0], [420.0, 2.0]), ([1.0, 0.0], [1.0, 290.0]), ([419.0, 0.0], [419.0, 290.0]), ([0.0, 270.0], [420.0, 270.0])];
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    let count = |k: usize, a: Point, b: Point| {
        let mut lines = sides;
        lines[k] = (a, b);
        frames(&page, &lines.iter().enumerate().map(|(i, l)| (i, vec![*l])).collect::<Vec<_>>()).len()
    };
    assert_eq!(count(0, sides[0].0, sides[0].1), 4);
    // Away from the edge.
    assert_eq!(count(0, [0.0, 8.0], [420.0, 8.0]) + count(1, [8.0, 0.0], [8.0, 290.0]) + count(2, [410.0, 0.0], [410.0, 290.0]), 0);
    // One ends before another one.
    assert_eq!(count(0, [10.0, 2.0], [420.0, 2.0]) + count(0, [0.0, 2.0], [410.0, 2.0]), 0);
    assert_eq!(count(1, [1.0, 10.0], [1.0, 290.0]) + count(2, [419.0, 10.0], [419.0, 290.0]), 0);
    assert_eq!(count(1, [1.0, 0.0], [1.0, 200.0]) + count(2, [419.0, 0.0], [419.0, 200.0]), 0);
    assert_eq!(count(3, [10.0, 270.0], [420.0, 270.0]) + count(3, [0.0, 270.0], [410.0, 270.0]), 0);
}

#[test]
fn a_line_that_leaves_another_one_does_not_lie_along_it() {
    let side = ([10.0, 10.0], [410.0, 10.0]);
    for l in [([5.0, 10.0], [174.0, 12.0]), ([5.0, 12.0], [174.0, 10.0])] {
        assert!(!lies_along(&l, &side), "{l:?}");
    }
}

#[test]
fn the_head_of_a_table_is_long_solid_and_open() {
    let with = |right: f64, change: fn(&mut Path)| {
        let mut head = path(&[([24.0, 12.0], [right, 12.3])]);
        change(&mut head);
        found(vec![path(&boxed([24.0, 18.0, right, 38.0])), head], &[([24.0, 12.0], [24.0, 18.0]), ([right, 12.3], [right, 18.0])])
    };
    assert_eq!(with(129.0, |_| {}), [0, 1]);
    assert!(with(129.0, |p| p.fill = Some([0; 3])).is_empty() && with(129.0, |p| p.stroke.as_mut().unwrap().dash = vec![2.0, 1.0]).is_empty());
    // As short as a symbol.
    assert!(with(54.0, |_| {}).is_empty());
}

#[test]
fn a_line_between_conductors_is_no_head_of_a_table() {
    let head = || path(&[([24.0, 12.0], [129.0, 12.3])]);
    let ways = [([24.0, 12.0], [24.0, 18.0]), ([129.0, 12.3], [129.0, 18.0])];
    // They lead to a conductor and not to a table.
    assert!(found(vec![head()], &[ways[0], ways[1], ([24.0, 18.0], [129.0, 18.0])]).is_empty());
    // One of them has a corner.
    let page = Page { width: 420.0, height: 297.0, paths: vec![path(&boxed([24.0, 18.0, 129.0, 38.0])), head()], ..Page::default() };
    let heads = |more: &[Stretch]| {
        let mut all = runs(&page, &ways);
        all[0].lines.extend(more);
        heads(&page, &HashSet::new(), &all).len()
    };
    assert_eq!((heads(&[]), heads(&[([24.0, 15.0], [30.0, 15.0])])), (2, 0));
}
