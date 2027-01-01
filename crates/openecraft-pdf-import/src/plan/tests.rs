use super::*;

fn piece(a: Point, b: Point, number: &str) -> Piece {
    Piece { a, b, number: number.into() }
}

#[test]
fn a_net_becomes_runs_from_joint_to_joint() {
    let pieces = [piece([0.0, 0.0], [10.0, 0.0], "1"), piece([10.0, 0.04], [20.0, 0.0], ""), piece([20.0, 0.0], [20.0, 10.0], ""), piece([20.0, 0.0], [30.0, 0.0], "1")];
    let ends = snapped(&pieces, &[]);
    let runs = runs(0, &pieces, &ends, &HashSet::new(), &[]);
    assert_eq!(runs.len(), 3);
    assert_eq!((runs[0].points.clone(), runs[0].number.as_str()), (vec![(0, 0), (1000, 4), (2000, 0)], "1"));
    assert!(runs[1..].iter().all(|r| r.number.is_empty()));
}

#[test]
fn a_run_goes_on_through_a_crossing_although_the_number_changes() {
    let pieces = [piece([0.0, 0.0], [10.0, 0.0], "1"), piece([10.0, 0.0], [20.0, 0.0], "2")];
    let ends = snapped(&pieces, &[]);
    let of = |crossings: &[Point]| runs(0, &pieces, &ends, &HashSet::new(), crossings);
    assert_eq!(of(&[]).len(), 2);
    let across = Run { net: 1, points: vec![(1000, -500), (1000, 500)], number: String::new() };
    let mut all = of(&[[10.0, 0.0]]);
    assert_eq!((all.len(), &all[0].points[..], all[0].number.as_str()), (1, &[(0, 0), (2000, 0)][..], "1"));
    all.push(across);
    assert!(touching(&all, &[]).is_empty());
}

#[test]
fn a_wire_is_cut_where_something_is_connected() {
    let pieces = cut(vec![piece([0.0, 0.0], [10.0, 0.0], "")], &[[4.0, 0.0], [10.0, 0.0], [5.0, 1.0]]);
    assert_eq!(pieces.iter().map(|p| (p.a[0], p.b[0])).collect::<Vec<_>>(), [(0.0, 4.0), (4.0, 10.0)]);
}

#[test]
fn a_corner_on_the_wire_of_another_net_is_found() {
    let run = |net, points: &[Place]| Run { net, points: points.to_vec(), number: String::new() };
    let cross = [run(0, &[(0, 500), (1000, 500)]), run(1, &[(500, 0), (500, 1000)])];
    assert!(touching(&cross, &[]).is_empty());
    let tee = [run(0, &[(0, 500), (1000, 500)]), run(1, &[(500, 0), (500, 500)])];
    assert_eq!(touching(&tee, &[]).len(), 2);
}

fn drawn(points: &[Point]) -> Path {
    Path { segments: points.windows(2).map(|w| Segment::Line(w[0], w[1])).collect(), ..Path::default() }
}

#[test]
fn only_the_ends_of_conductors_on_top_of_each_other_tell_what_they_join() {
    let found = |paths: &[Path], at: &[Point]| proved(&paths.iter().collect::<Vec<_>>(), at);
    let first = drawn(&[[10.0, 25.0], [10.0, 20.0], [50.0, 20.0], [50.0, 25.0]]);
    let second = drawn(&[[15.0, 25.0], [15.0, 20.0], [55.0, 20.0], [55.0, 25.0]]);
    let at = [[10.0, 25.0], [15.0, 25.0], [50.0, 25.0], [55.0, 25.0]];
    assert_eq!(found(&[first.clone(), second.clone()], &at), [vec![0, 2], vec![1, 3]]);
    // One that ends on the way of the other joins nothing, as it may belong to what lies there too.
    assert_eq!(found(&[first.clone(), drawn(&[[30.0, 40.0], [30.0, 20.0]])], &[at[0], at[2], [30.0, 40.0]]), [vec![0, 1]]);
    // One that goes on where the other ends, drawn back and forth there, and one in lines of their own.
    let on = drawn(&[[50.0, 25.0], [50.0, 40.0], [50.0, 25.0]]);
    assert_eq!(found(&[first, on], &[at[0], [50.0, 40.0]]), [vec![0, 1]]);
    let lines = [drawn(&[[10.0, 25.0], [10.0, 20.0]]), drawn(&[[50.0, 20.0], [10.0, 20.0]]), drawn(&[[50.0, 20.0], [50.0, 25.0]])];
    assert_eq!(found(&lines, &at), [vec![0, 2]]);
    // A connection the conductor only passes.
    assert!(found(&[second], &[[15.0, 25.0], [30.0, 20.0]]).is_empty());
}

#[test]
fn nets_that_touch_are_apart_and_those_that_were_none_are_not() {
    let wiring = || {
        let paths = [drawn(&[[10.0, 25.0], [10.0, 20.0], [50.0, 20.0], [50.0, 25.0]]), drawn(&[[15.0, 25.0], [15.0, 20.0], [55.0, 20.0], [55.0, 25.0]])].map(|p| Path { stroke: Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: Vec::new() }), ..p });
        crate::wires::recognise(&paths.iter().enumerate().collect::<Vec<_>>(), &[], &[250].into(), &HashSet::new())
    };
    let mut d = Drawing { wiring: wiring(), ..Drawing::default() };
    assert_eq!(d.wiring.nets.len(), 2);
    let out = plan(&mut d, true);
    assert_eq!((out.runs.len(), out.touching, out.apart.len()), (0, 2, 2));
    assert!(!out.at_wire([30.0, 20.0]));
    // Without the one that is no conductor the other one has its wires.
    let mut d = Drawing { wiring: wiring(), ..Drawing::default() };
    d.wiring.nets[1].real = false;
    let out = plan(&mut d, true);
    assert_eq!((out.runs.len(), out.touching, out.apart.len()), (1, 0, 0));
    assert!(out.at_wire([30.0, 20.0]) && !out.at_wire([30.0, 21.0]));
}

#[test]
fn the_lines_of_one_path_are_joined_at_their_ends_only() {
    let lines = |l: &[(Point, Point)]| Path { segments: l.iter().map(|l| Segment::Line(l.0, l.1)).collect(), ..Path::default() };
    let found = |paths: &[Path], at: &[Point]| proved(&paths.iter().collect::<Vec<_>>(), at).len();
    let (a, b) = ([10.0, 20.0], [30.0, 25.0]);
    // Two lines to one corner, drawn in any direction.
    for two in [[(a, [20.0, 20.0]), (b, [20.0, 20.0])], [([20.0, 20.0], a), ([20.0, 20.0], b)], [(a, [20.0, 20.0]), ([20.0, 20.0], b)], [([20.0, 20.0], a), (b, [20.0, 20.0])]] {
        assert_eq!(found(&[lines(&two)], &[a, b]), 1, "{two:?}");
    }
    // A point of the pen at the end is no line.
    assert_eq!(found(&[lines(&[(a, a), (a, b)])], &[a, b]), 1);
    // One that ends on the corner of another path may belong to what lies there.
    assert_eq!(found(&[lines(&[(a, [20.0, 20.0]), ([20.0, 20.0], b)]), lines(&[([20.0, 20.0], [20.0, 40.0])])], &[a, [20.0, 40.0]]), 0);
}

#[test]
fn two_symbols_drawn_right_at_each_other_both_stay() {
    let group = |paths: usize, at: &[(Point, Option<usize>)]| crate::symbols::Group {
        paths: (0..paths).collect(),
        pins: at.iter().map(|p| crate::symbols::Pin { at: p.0, wire: p.1, dir: None }).collect(),
        ..crate::symbols::Group::default()
    };
    let stay = |groups: Vec<crate::symbols::Group>| plan(&mut Drawing { groups, ..Drawing::default() }, true).symbols;
    let meet = ([20.0, 10.0], None);
    let two = || vec![group(3, &[([10.0, 10.0], None), meet]), group(1, &[meet, ([30.0, 10.0], None)])];
    assert_eq!(stay(two()), [true, true]);
    // Three at one place, and two that are not exactly there: nothing connected them.
    assert_eq!(stay([two(), vec![group(2, &[meet])]].concat()), [true, false, false]);
    let mut beside = two();
    beside[1].pins[0].at = [20.002, 10.0];
    assert_eq!(stay(beside), [true, false]);
}

#[test]
fn symbols_at_conductors_that_are_none_are_not_drawn_right_at_each_other() {
    use crate::symbols::{Group, Pin};
    let meet = [20.0, 10.0];
    let group = |paths: usize, far: Point, wire: Option<usize>| Group {
        paths: (0..paths).collect(),
        pins: vec![Pin { at: far, wire: None, dir: None }, Pin { at: meet, wire, dir: None }],
        ..Group::default()
    };
    // A line that is no conductor leads to the connection of one of them or both.
    let stay = |first: Option<usize>, second: Option<usize>| {
        let wire = crate::wires::Wire { a: meet, b: [20.0, 40.0], width: 250, color: [0; 3], dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: true };
        let net = crate::wires::Net { wires: vec![0], ends: Vec::new(), real: false };
        let wiring = Wiring { wires: vec![wire], net_of: vec![0], nets: vec![net], ..Wiring::default() };
        plan(&mut Drawing { groups: vec![group(3, [10.0, 10.0], first), group(1, [30.0, 10.0], second)], wiring, ..Drawing::default() }, true).symbols
    };
    assert_eq!(stay(None, None), [true, true]);
    assert_eq!([stay(Some(0), None), stay(None, Some(0))], [[true, false], [true, false]]);
}
