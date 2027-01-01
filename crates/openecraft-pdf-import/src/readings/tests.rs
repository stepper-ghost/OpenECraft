use super::*;
use crate::symbols::Group;

/// The bodies of the labels, by number, in a row of bodies 2 mm wide.
fn of(bodies: &[f64], labels: &[(f64, f64)]) -> Vec<Option<usize>> {
    let groups = bodies.iter().map(|x| Group { frame: [x - 1.0, 0.0, x + 1.0, 10.0], ..Group::default() }).collect();
    let d = Drawing { groups, ..Drawing::default() };
    let names: Vec<String> = (0..labels.len()).map(|k| format!("R{k}")).collect();
    let labels: Vec<Label> = names.iter().zip(labels).map(|(n, (a, b))| Label::level(n, [*a, 4.0, *b, 6.0])).collect();
    let all: Vec<usize> = (0..bodies.len()).collect();
    Row { d: &d, bodies: &all, labels: &labels, even: 0.2 }.read(|l, r| between(l, r) <= 3.0, |_, _| true)
}

const BODIES: [f64; 4] = [10.0, 20.0, 30.0, 40.0];

#[test]
fn a_label_left_over_at_an_end_tells_the_side_of_all() {
    let all = vec![Some(0), Some(1), Some(2), Some(3)];
    // Both readings are as near: the labels fill the room between two bodies.
    assert_eq!(of(&BODIES, &BODIES.map(|x| (x + 2.0, x + 8.0))), all);
    assert_eq!(of(&BODIES, &BODIES.map(|x| (x - 8.0, x - 2.0))), all);
    // Nearer to the next body, and yet those of the one before.
    assert_eq!(of(&BODIES, &BODIES.map(|x| (x + 3.0, x + 8.9))), all);
}

#[test]
fn a_row_that_proves_neither_side_names_only_the_clearly_nearer_body() {
    let between_all = |a: f64, b: f64| of(&BODIES, &[10.0, 20.0, 30.0].map(|x| (x + a, x + b)));
    assert_eq!(between_all(2.0, 8.0), vec![None; 3]);
    assert_eq!(between_all(1.5, 6.5), vec![Some(0), Some(1), Some(2)]);
}

#[test]
fn labels_at_uneven_distances_are_no_row() {
    assert_eq!(of(&BODIES, &[(11.5, 14.0), (22.0, 24.9), (32.6, 34.0), (41.1, 43.7)]), vec![None; 4]);
}

#[test]
fn a_body_with_two_labels_has_none() {
    assert_eq!(of(&BODIES, &[(11.5, 14.0), (21.5, 24.0), (31.5, 34.0), (41.5, 44.0), (41.5, 44.0)]), vec![Some(0), Some(1), Some(2), None, None]);
}
