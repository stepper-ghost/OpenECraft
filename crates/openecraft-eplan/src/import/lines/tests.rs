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
    use crate::project::{Function, Page, Project};
    let files = crate::archive::Files::default();
    let (definitions, libraries) = (crate::definitions::Definitions::read(&files, ""), crate::symbols::Libraries::read(&files, ""));
    let graphics = crate::graphics::Graphics::read(&files, "", Some(&libraries), None, "");
    let function = |x: f64| Function { class: 17, readable: true, main: true, tag: "-K1".into(), pins: vec!["1".into()], page: Some(1), pos: Some((x, 100.0)), ..Default::default() };
    let project = Project {
        pages: [(1, Page { number: "1".into(), scale: 1.0, ..Default::default() })].into_iter().collect(),
        functions: [(1, function(50.0)), (2, function(150.0))].into_iter().collect(),
        ..Default::default()
    };
    let mut import = Import::new(&project, &definitions, &libraries, &graphics, Default::default());
    import.run();
    import.drawn_lines(networks);
    import.finish()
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
