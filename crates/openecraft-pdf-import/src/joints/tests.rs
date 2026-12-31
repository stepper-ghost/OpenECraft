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
    let w = recognise(page).wiring;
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
