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
