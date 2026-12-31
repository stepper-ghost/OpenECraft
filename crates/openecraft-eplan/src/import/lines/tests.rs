use super::*;

#[test]
fn connection_points_are_joined_up_to_the_next_one() {
    // 0 – 3 – 1 with 2 at the branch 3, and 4 behind 1.
    let pins = [true, true, true, false, true];
    let ways = ways_between(&pins, &[(0, 3), (3, 1), (3, 2), (1, 4)]);
    assert_eq!(ways, [vec![1, 4], vec![0, 3, 1], vec![0, 3, 2], vec![1, 3, 2]]);
}

#[test]
fn a_branch_has_straight_arms() {
    let mut places = vec![(0, 10), (1000, 0), (2000, 0), (1003, 900)];
    let mut edges = vec![(0, 1), (1, 2), (1, 3)];
    straight_arms(&mut places, &mut edges, &[true, false, true, true]);
    assert_eq!(places[4..], [(800, 0), (1000, 200)]);
    assert_eq!(edges, [(0, 4), (4, 1), (1, 2), (1, 5), (5, 3)]);
    // A corner needs none.
    let (mut places, mut edges) = (vec![(0, 10), (1000, 0), (1003, 900)], vec![(0, 1), (1, 2)]);
    straight_arms(&mut places, &mut edges, &[true, false, true]);
    assert_eq!((places.len(), edges), (3, vec![(0, 1), (1, 2)]));
}

#[test]
fn a_place_is_inside_of_a_slanted_piece_a_little_beside_it() {
    assert!(inside((500, 6), (0, 0), (1000, 10)));
    assert!(!inside((500, 10), (0, 0), (1000, 10)));
    assert!(!inside((0, 0), (0, 0), (1000, 10)) && !inside((1200, 12), (0, 0), (1000, 10)));
}

#[test]
fn lines_touch_with_an_end_and_not_by_crossing() {
    let level = [((0, 0), (1000, 0))];
    assert!(!touch(&level, &[((500, -500), (500, 500))]));
    assert!(touch(&level, &[((500, 0), (500, 500))]));
    assert!(touch(&[((1000, 0), (1000, 900))], &level));
}

/// One page with the lines of the networks between the first connection points of two terminals, if they lead there.
fn with_lines(networks: &[Network]) -> openecraft_import::model::Source {
    with_ways(networks, &[(50.0, 100.0), (150.0, 100.0)], &[], &Default::default())
}

/// The same with terminals at these places, connections of the source between them, and the ways found for these.
fn with_ways(networks: &[Network], at: &[(f64, f64)], connections: &[(u32, u32)], found: &crate::autoconnect::Found) -> openecraft_import::model::Source {
    use crate::project::{Function, Page, Project};
    let files = crate::archive::Files::default();
    let (definitions, libraries) = (crate::definitions::Definitions::read(&files, ""), crate::symbols::Libraries::read(&files, ""));
    let graphics = crate::graphics::Graphics::read(&files, "", Some(&libraries), None, "");
    let function = |at: (f64, f64)| Function { class: 17, readable: true, main: true, tag: "-K1".into(), pins: vec!["1".into()], page: Some(1), pos: Some(at), ..Default::default() };
    let project = Project {
        pages: [(1, Page { number: "1".into(), scale: 1.0, ..Default::default() })].into_iter().collect(),
        functions: (1..).zip(at.iter().map(|&at| function(at))).collect(),
        connections: (1..).zip(connections.iter().map(|&c| connection(c))).collect(),
        ..Default::default()
    };
    let mut import = Import::new(&project, &definitions, &libraries, &graphics, Default::default());
    import.run();
    import.drawn_lines(networks);
    import.ways(found);
    import.finish()
}

fn connection((a, b): (u32, u32)) -> crate::project::Connection {
    use crate::project::{End, EndKind};
    crate::project::Connection { readable: true, page: Some(1), ends: [a, b].map(|id| Some(End { kind: EndKind::Function, id, pin: 0 })), ..Default::default() }
}

fn network(from: Option<u32>, to: Option<u32>, at: [(f64, f64); 2]) -> Network {
    use crate::project::{End, EndKind};
    let node = |(id, at): (Option<u32>, (f64, f64))| crate::autoconnect::lines::Node { end: id.map(|id| End { kind: EndKind::Function, id, pin: 0 }), at };
    Network { page: 1, nodes: [from, to].into_iter().zip(at).map(node).collect(), edges: vec![(0, 1)], open: 0 }
}

#[test]
fn lines_that_lead_to_no_connection_point_are_no_wires() {
    let shapes = with_lines(&[]).pages[0].shapes.len();
    let cross = [network(None, None, [(80.0, 50.0), (120.0, 60.0)]), network(None, None, [(80.0, 60.0), (120.0, 50.0)])];
    let out = with_lines(&cross);
    assert_eq!((out.pages[0].wires.len(), out.pages[0].shapes.len() - shapes, out.connections.len()), (0, 2, 0));
    assert!(out.losses.iter().any(|l| l.text.contains("lead to no connection point")));
}

#[test]
fn a_line_between_two_connection_points_is_a_connection() {
    let joins = || network(Some(1), Some(2), [(50.0, 100.0), (150.0, 100.0)]);
    let out = with_lines(&[joins()]);
    assert_eq!((out.connections.len(), out.pages[0].wires.len()), (1, 1));
    // Twice the same one is one connection.
    assert_eq!(with_lines(&[joins(), joins()]).connections.len(), 1);
    // One over a connection point it does not lead to would join it as a wire.
    let over = with_lines(&[network(Some(1), None, [(50.0, 100.0), (200.0, 100.0)])]);
    assert_eq!((over.connections.len(), over.pages[0].wires.len()), (0, 0));
    assert!(over.losses.iter().any(|l| l.text.contains("not certain")));
    // So would one that ends on it without a branch.
    let beside = with_lines(&[joins(), network(None, None, [(100.0, 100.0), (100.0, 50.0)])]);
    assert_eq!((beside.connections.len(), beside.pages[0].wires.len()), (1, 1));
}

#[test]
fn twisted_conductors_go_over_the_slanted_lines() {
    // Two upright conductors that change their sides twice.
    let at = [(50.0, 200.0), (60.0, 200.0), (50.0, 100.0), (60.0, 100.0)];
    let strokes = [[(50.0, 180.0), (60.0, 170.0)], [(60.0, 180.0), (50.0, 170.0)], [(50.0, 130.0), (60.0, 120.0)], [(60.0, 130.0), (50.0, 120.0)]];
    let networks = strokes.map(|s| network(None, None, s));
    let way = |x: f64, y: f64| vec![(x, 200.0), (x, 180.0), (y, 170.0), (y, 130.0), (x, 120.0), (x, 100.0)];
    let connections = [(1, 3), (2, 4)];
    let found = crate::autoconnect::Found { connections: connections.map(connection).into(), ways: vec![way(50.0, 60.0), way(60.0, 50.0)], ..Default::default() };
    let count = |s: &openecraft_import::model::Source| (s.pages[0].wires.len(), s.pages[0].shapes.iter().filter(|s| s.kind == "Line").count());
    let lines = count(&with_ways(&[], &at, &connections, &Default::default())).1;
    let out = with_ways(&networks, &at, &connections, &found);
    assert_eq!((count(&out), out.pages[0].junctions.len()), ((10, lines), 0));
    assert!(out.connections.iter().all(|c| c.drawn) && !out.losses.iter().any(|l| l.text.contains("lead to no connection point")));
    let (project, _) = openecraft_import::output::project(&out).unwrap();
    let mut nets: Vec<Vec<usize>> = openecraft_core::netlist::Netlist::build(&project, true).nets.iter().map(|n| n.pins.iter().map(|p| p.sym).collect()).filter(|n: &Vec<usize>| n.len() > 1).collect();
    nets.iter_mut().for_each(|n| n.sort_unstable());
    nets.sort();
    assert_eq!(nets, [[0, 2], [1, 3]]);
    // A slanted way without a drawn line is not taken.
    assert_eq!(count(&with_ways(&[], &at, &connections, &found)), (0, lines));
}
