use super::*;

#[test]
fn symbols_of_another_size_are_not_alike() {
    assert!(alike([0.0, 0.0, 10.0, 5.0], [40.0, 20.0, 50.0, 25.0]));
    assert!(!alike([0.0, 0.0, 10.0, 5.0], [40.0, 20.0, 45.0, 30.0]));
}

/// A conductor from (20, 40) to (50, 40), and one from (80, 40) to (90, 40) of another net.
fn level_wires() -> Wiring {
    let wire = |a: crate::page::Point, b: crate::page::Point| crate::wires::Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    Wiring { wires: vec![wire([20.0, 40.0], [50.0, 40.0]), wire([80.0, 40.0], [90.0, 40.0]), wire([20.0, 40.0], [23.0, 70.0])], net_of: vec![0, 1, 0], ..Wiring::default() }
}

#[test]
fn a_text_beside_a_conductor_is_close_to_it_and_not_past_its_ends() {
    let beside = |x: f64, y: f64| runs_beside(&level_wires(), 0, [x, y, x + 6.0, y + 2.5], 0);
    assert!(beside(30.0, 36.5) && beside(30.0, 41.0) && beside(50.5, 36.5) && beside(13.5, 36.5));
    // Above and below it, past both ends, and beside one of another net.
    assert!(!beside(30.0, 35.0) && !beside(30.0, 42.5));
    assert!(!beside(52.0, 36.5) && !beside(12.0, 36.5) && !beside(82.0, 36.5));
    // A conductor that does not run along the axis, past the end of the level one.
    let slanted = Wiring { wires: level_wires().wires[2..].to_vec(), net_of: vec![0], ..Wiring::default() };
    assert!(!runs_beside(&slanted, 0, [20.0, 41.0, 26.0, 43.5], 0));
}

#[test]
fn a_text_beyond_a_symbol_stands_where_its_conductor_goes_on() {
    let pin = |at: crate::page::Point, wire: usize, dir: crate::wires::Dir| crate::symbols::Pin { at, wire: Some(wire), dir: Some(dir) };
    let left = || pin([50.0, 40.0], 0, crate::wires::Dir::Left);
    let of = |pins: Vec<crate::symbols::Pin>, x: f64, y: f64| beyond([x, y, x + 6.0, y + 2.5], &Group { pins, ..Group::default() }, &level_wires());
    let two = || vec![left(), pin([55.0, 45.0], 1, crate::wires::Dir::Down)];
    assert!(of(two(), 30.0, 36.5));
    // At the other side of it, above and below its height, and anywhere there when it is the only one.
    assert!(!of(two(), 52.0, 36.5) && !of(vec![left()], 52.0, 36.5));
    assert!(!of(two(), 30.0, 30.0) && !of(two(), 30.0, 50.0));
    assert!(of(vec![left()], 30.0, 30.0));
}
