use super::*;
use crate::page::Stroke;
use crate::symbols::recognise;

fn drawn(z: usize, lines: &[Stretch], color: [u8; 3], dash: &[f64]) -> Path {
    Path { segments: lines.iter().map(|l| Segment::Line(l.0, l.1)).collect(), stroke: Some(Stroke { color, width: 0.25, dash: dash.to_vec() }), z, ..Path::default() }
}

fn line(z: usize, a: Point, b: Point) -> Path {
    drawn(z, &[(a, b)], [0; 3], &[])
}

fn page(paths: Vec<Path>) -> Page {
    Page { width: 200.0, height: 100.0, paths, ..Page::default() }
}

/// The nets of the conductors that hold these points.
fn nets(page: &Page, at: &[Point]) -> Vec<Option<usize>> {
    nets_of(&recognise(page).wiring, at)
}

fn nets_of(w: &crate::wires::Wiring, at: &[Point]) -> Vec<Option<usize>> {
    at.iter().map(|p| w.wires.iter().position(|l| from_line(*p, l.a, l.b) <= TOUCH).map(|k| w.net_of[k])).collect()
}

fn one(nets: &[Option<usize>]) -> bool {
    nets[0].is_some() && nets.iter().all(|n| *n == nets[0])
}

const BLUE: [u8; 3] = [0, 0, 255];

/// A conductor down through the corner (30, 30), the sign of a joint there, and a branch to the right.
fn branch(color: [u8; 3], dash: &[f64]) -> Vec<Path> {
    let black = |z, a, b| drawn(z, &[(a, b)], [0; 3], dash);
    vec![black(0, [30.0, 10.0], [30.0, 30.0]), black(1, [30.0, 30.0], [30.0, 60.0]), drawn(2, &[([32.0, 30.0], [70.0, 30.0])], color, dash), black(50, [30.0, 28.0], [30.0, 32.0]), black(51, [30.0, 28.0], [32.0, 30.0])]
}

const BRANCH: [Point; 3] = [[30.0, 15.0], [30.0, 50.0], [60.0, 30.0]];

#[test]
fn a_branch_of_another_colour_or_dashed_belongs_to_its_joint() {
    for (color, dash) in [(BLUE, vec![]), ([0; 3], vec![3.0, 1.5])] {
        let mut p = page(branch(color, &dash));
        signs(&mut p);
        assert_eq!(p.joints, [[30.0, 30.0]]);
        assert!(p.paths.iter().flat_map(|p| p.segments.iter().filter_map(is_line)).all(|l| axis(l).is_some()));
        assert!(one(&nets(&p, &BRANCH)));
    }
}

#[test]
fn both_sides_of_a_fork_belong_to_its_joint() {
    let v = drawn(51, &[([28.0, 30.0], [30.0, 32.0]), ([32.0, 30.0], [30.0, 32.0])], [0; 3], &[]);
    let mut p = page(vec![line(0, [30.0, 10.0], [30.0, 30.0]), line(1, [5.0, 30.0], [28.0, 30.0]), line(2, [32.0, 30.0], [70.0, 30.0]), line(50, [30.0, 28.0], [30.0, 32.0]), v]);
    signs(&mut p);
    assert_eq!(p.joints.len(), 1);
    assert!(one(&nets(&p, &[[30.0, 15.0], [10.0, 30.0], [60.0, 30.0]])));
    // Nothing of the point of the V is left below.
    assert!(p.paths.iter().filter_map(Path::bounds).all(|r| r[3] <= 30.0));
}

#[test]
fn what_only_looks_like_a_joint_stays() {
    let left = |mut paths: Vec<Path>, more: Vec<Path>| {
        paths.extend(more);
        let mut p = page(paths);
        let before = p.paths.clone();
        signs(&mut p);
        assert!(p.joints.is_empty());
        assert!(p.paths.iter().zip(&before).all(|(a, b)| a.segments == b.segments));
    };
    // Nothing leads on from the slant, as beside the emitter of a transistor.
    let mut all = branch([0; 3], &[]);
    all.remove(2);
    left(all, vec![]);
    // The short line is not drawn with the slant.
    let mut all = branch(BLUE, &[]);
    all[4].z = 60;
    left(all, vec![]);
    // Its middle is not the corner.
    let mut all = branch(BLUE, &[]);
    all[3].segments = vec![Segment::Line([30.0, 28.0], [30.0, 36.0])];
    left(all, vec![]);
    // A conductor on the fourth side.
    left(branch(BLUE, &[]), vec![line(80, [5.0, 30.0], [30.0, 30.0])]);
}

/// A line down along x = 30 and a branch that leaves it at (30, 32) over a slant of 2 mm to the right.
fn tapped() -> Vec<Path> {
    vec![line(0, [30.0, 10.0], [30.0, 40.0]), line(1, [30.0, 40.0], [30.0, 60.0]), drawn(9, &[([30.0, 32.0], [32.0, 30.0]), ([32.0, 30.0], [70.0, 30.0])], [0; 3], &[])]
}

fn after(paths: Vec<Path>) -> Page {
    let mut p = page(paths);
    taps(&mut p);
    p
}

#[test]
fn a_branch_over_a_slant_in_its_own_path_is_a_conductor() {
    let p = after(tapped());
    assert_eq!(p.joints, [[30.0, 30.0]]);
    assert_eq!(p.paths[2].segments, [Segment::Line([30.0, 30.0], [70.0, 30.0])]);
    assert!(one(&nets(&p, &BRANCH)));
    // Written the other way round, and as two paths.
    let mut paths = tapped();
    paths[2] = drawn(9, &[([70.0, 30.0], [32.0, 30.0]), ([32.0, 30.0], [30.0, 32.0])], [0; 3], &[]);
    assert_eq!(after(paths).paths[2].segments, [Segment::Line([70.0, 30.0], [30.0, 30.0])]);
    let mut paths = tapped();
    paths.truncate(2);
    paths.extend([line(9, [32.0, 30.0], [70.0, 30.0]), line(20, [30.0, 32.0], [32.0, 30.0])]);
    assert!(one(&nets(&after(paths), &BRANCH)));
    // Slants at both ends, to another line.
    let mut paths = tapped();
    paths[2].segments[1] = Segment::Line([32.0, 30.0], [68.0, 30.0]);
    paths[2].segments.push(Segment::Line([68.0, 30.0], [70.0, 28.0]));
    paths.push(line(30, [70.0, 5.0], [70.0, 60.0]));
    assert_eq!(after(paths).paths[2].segments, [Segment::Line([30.0, 30.0], [70.0, 30.0])]);
}

#[test]
fn branches_on_both_sides_of_one_place_are_not_joined_past_their_line() {
    // Together they would look like a conductor that crosses the line.
    let mut paths = tapped();
    paths.push(drawn(12, &[([30.0, 32.0], [28.0, 30.0]), ([28.0, 30.0], [5.0, 30.0])], [0; 3], &[]));
    assert!(after(paths).joints.is_empty());
    // One of them drawn up to the line already.
    let mut paths = tapped();
    paths.push(line(12, [5.0, 30.0], [30.0, 30.0]));
    assert!(after(paths).joints.is_empty());
}

#[test]
fn a_slant_that_is_no_branch_stays() {
    let stays = |paths: Vec<Path>| assert!(after(paths).joints.is_empty());
    // A contact that opens: from the lower conductor to the bar at the end of the upper one, past it by a little or not.
    for bar in [32.0, 32.4] {
        stays(vec![line(0, [30.0, 5.0], [30.0, 28.0]), line(1, [30.0, 28.0], [bar, 28.0]), line(2, [32.0, 28.0], [30.0, 30.0]), line(3, [30.0, 30.0], [30.0, 60.0])]);
    }
    // A cut corner, no line goes on past it.
    stays(vec![line(0, [30.0, 32.0], [30.0, 60.0]), drawn(9, &[([30.0, 32.0], [32.0, 30.0]), ([32.0, 30.0], [70.0, 30.0])], [0; 3], &[])]);
    // The line ends at the foot, and nothing holds it there.
    stays(vec![line(0, [30.0, 10.0], [30.0, 32.0]), tapped().remove(2)]);
    // Another conductor ends between the corner and the slant.
    let mut paths = tapped();
    paths.push(line(20, [31.0, 5.0], [31.0, 30.0]));
    stays(paths);
    // The line is wider than the branch: the frame of a device.
    let mut paths = tapped();
    paths[..2].iter_mut().for_each(|p| p.stroke.iter_mut().for_each(|s| s.width = 0.5));
    stays(paths);
}

#[test]
fn a_dashed_branch_leaves_a_dashed_line_over_a_slant() {
    let dashed = |mut paths: Vec<Path>, which: &[usize]| {
        which.iter().for_each(|k| paths[*k].stroke.iter_mut().for_each(|s| s.dash = vec![3.0, 1.0]));
        after(paths).joints.len()
    };
    assert_eq!(dashed(tapped(), &[0, 1, 2]), 1);
    // A solid one at a dashed line, and the other way round.
    assert_eq!(dashed(tapped(), &[0, 1]), 0);
    assert_eq!(dashed(tapped(), &[2]), 0);
}

#[test]
fn a_slant_at_the_short_line_to_a_terminal_is_a_branch() {
    // One conductor from above turns right at (30, 28) to what is at (33, 28), the other goes down from the slant.
    let with = |at_end: Path| after(vec![line(0, [30.0, 5.0], [30.0, 28.0]), line(1, [30.0, 28.0], [33.0, 28.0]), line(2, [32.0, 28.0], [30.0, 30.0]), line(3, [30.0, 30.0], [30.0, 60.0]), at_end]);
    let round = Path { segments: vec![Segment::Circle { c: [33.5, 28.0], r: 0.5 }], ..line(4, [0.0; 2], [0.0; 2]) };
    let p = with(round.clone());
    assert_eq!(p.joints, [[30.0, 28.0]]);
    assert!(one(&nets(&p, &[[30.0, 10.0], [30.0, 50.0]])));
    // The bar of a contact that opens, next to its linkage or to a dot.
    assert!(with(line(4, [33.2, 28.0], [36.0, 28.0])).joints.is_empty());
    assert!(with(Path { fill: Some([0; 3]), stroke: None, ..round }).joints.is_empty());
}

#[test]
fn a_symbol_whose_leg_ends_at_the_corner_of_a_branch_is_connected_there() {
    // A switch of three circles. Its lower leg ends at (30, 40), where a conductor comes from the left and another one
    // leaves to the right over a slant from the circle.
    let pins = |slant: bool, right: f64| {
        let circle = |z, c| Path { segments: vec![Segment::Circle { c, r: 0.7 }], ..line(z, [0.0; 2], [0.0; 2]) };
        let mut paths = vec![line(0, [30.0, 10.0], [30.0, 33.0]), line(1, [5.0, 10.0], [30.0, 10.0]), line(2, [5.0, 40.0], [30.0, 40.0]), line(3, [right, 40.0], [70.0, 40.0]), line(4, [70.0, 40.0], [70.0, 60.0])];
        if slant {
            paths.push(line(20, [30.0, 38.6], [31.4, 40.0]));
        }
        paths.extend([line(50, [30.0, 32.5], [30.0, 33.6]), circle(51, [30.0, 37.9]), line(52, [30.0, 38.6], [30.0, 40.0]), circle(53, [27.9, 35.0]), circle(54, [30.0, 34.3])]);
        paths.extend([line(55, [27.2, 35.3], [29.3, 38.1]), line(56, [28.5, 34.6], [30.6, 37.4])]);
        let d = recognise(&after(paths));
        let nets = nets_of(&d.wiring, &[[10.0, 40.0], [60.0, 40.0]]);
        let here = d.groups.iter().flat_map(|g| &g.pins).filter(|p| dist(p.at, [30.0, 40.0]) <= TOUCH);
        here.map(|p| p.wire.map(|k| d.wiring.net_of[k])).map(|n| nets.iter().all(|m| *m == n)).collect::<Vec<bool>>()
    };
    assert_eq!(pins(true, 31.4), [true]);
    // Without the slant the conductor only passes the end of the leg, and may cross what goes on from it.
    assert!(pins(false, 30.0).is_empty());
}

#[test]
fn a_joint_of_three_lines_joins_all_its_ways() {
    // From the left to (30, 30) and down; the slant leads from there on to the right.
    let sign = |right: f64| {
        vec![line(0, [10.0, 30.0], [28.75, 30.0]), line(1, [right, 30.0], [60.0, 30.0]), line(2, [30.0, 31.25], [30.0, 60.0]), line(50, [28.75, 30.0], [30.0, 30.0]), line(51, [30.0, 30.0], [30.0, 31.25]), line(52, [30.0, 31.25], [31.25, 30.0])]
    };
    let ways = [[15.0, 30.0], [50.0, 30.0], [30.0, 50.0]];
    let mut p = page(sign(31.25));
    signs(&mut p);
    assert_eq!(p.joints, [[30.0, 30.0]]);
    assert!(one(&nets(&p, &ways)));
    // Nothing leads on from the slant, and a conductor on the fourth side.
    let mut above = sign(31.25);
    above.push(line(3, [30.0, 10.0], [30.0, 30.0]));
    for paths in [sign(35.0), above] {
        let mut p = page(paths);
        signs(&mut p);
        assert!(p.joints.is_empty());
    }
}
