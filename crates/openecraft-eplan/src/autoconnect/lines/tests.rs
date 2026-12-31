use super::*;
use crate::eod::Record;
use crate::symbols::Pin;

const UP: i64 = 1;
const RIGHT: i64 = 2;
const DOWN: i64 = 4;
const LEFT: i64 = 8;

fn put(sheet: &mut Sheet, class: u16, id: u32, at: (f64, f64), pins: &[(f64, f64, i64)]) {
    let pins: Vec<Pin> = pins.iter().map(|&(x, y, direction)| Pin { pos: (x, y), direction }).collect();
    sheet.add(&Record { id, class, props: None }, at, &pins, false);
}

fn draw(sheet: &mut Sheet, id: u32, from: (f64, f64), to: (f64, f64)) {
    put(sheet, LINE, id, (0.0, 0.0), &[(from.0, from.1, UP), (to.0, to.1, DOWN)]);
}

/// The functions of each network, and how many ends lead to nothing.
fn joined(sheet: &Sheet) -> Vec<(Vec<u32>, usize)> {
    let functions = |n: &Network| {
        let mut out: Vec<u32> = n.nodes.iter().filter_map(|n| Some(n.end?.id)).collect();
        out.sort_unstable();
        out
    };
    sheet.networks(1).iter().map(|n| (functions(n), n.open)).collect()
}

#[test]
fn a_line_goes_to_the_points_it_is_drawn_to() {
    let mut sheet = Sheet::default();
    put(&mut sheet, 17, 1, (0.0, 100.0), &[(0.0, 0.0, DOWN)]);
    put(&mut sheet, 17, 2, (0.1, 50.0), &[(0.0, 0.0, UP), (0.0, -8.0, DOWN)]);
    // It begins beside the one and ends two millimetres before the other one.
    draw(&mut sheet, 90, (0.004, 100.0), (0.1, 52.0));
    assert_eq!(joined(&sheet), [(vec![1, 2], 0)]);
    // This one is too far away from both of its neighbours.
    draw(&mut sheet, 91, (20.0, 100.0), (20.0, 50.0));
    assert_eq!(joined(&sheet), [(vec![1, 2], 0), (vec![], 2)]);
}

#[test]
fn an_end_between_two_points_leads_to_none() {
    let mut sheet = Sheet::default();
    put(&mut sheet, 17, 1, (0.0, 100.0), &[(0.0, 0.0, DOWN)]);
    put(&mut sheet, 17, 2, (-0.4, 50.0), &[(0.0, 0.0, UP)]);
    put(&mut sheet, 17, 3, (0.4, 50.0), &[(0.0, 0.0, UP)]);
    draw(&mut sheet, 90, (0.0, 100.0), (0.0, 51.0));
    assert_eq!(joined(&sheet), [(vec![1], 1)]);
}

#[test]
fn a_short_line_does_not_go_back_to_where_it_begins() {
    let mut sheet = Sheet::default();
    put(&mut sheet, 17, 1, (0.0, 0.0), &[(0.0, 0.0, UP)]);
    put(&mut sheet, JOINT, 80, (0.0, 3.8), &[(0.0, 0.0, LEFT), (0.0, 0.0, DOWN)]);
    put(&mut sheet, 17, 2, (-20.0, 3.8), &[(0.0, 0.0, RIGHT)]);
    draw(&mut sheet, 90, (0.0, 1.8), (0.0, 0.0));
    assert_eq!(joined(&sheet), [(vec![1, 2], 0)]);
}

#[test]
fn branches_on_a_line_join_it_and_crossing_lines_do_not() {
    let mut sheet = Sheet::default();
    put(&mut sheet, 17, 1, (0.0, 0.0), &[(0.0, 0.0, RIGHT)]);
    put(&mut sheet, 17, 2, (100.0, 0.0), &[(0.0, 0.0, LEFT)]);
    put(&mut sheet, 17, 3, (50.0, 40.0), &[(0.0, 0.0, DOWN)]);
    draw(&mut sheet, 90, (0.0, 0.0), (100.0, 0.0));
    put(&mut sheet, JOINT, 80, (50.0, 0.02), &[(-2.0, 0.0, LEFT), (0.0, 2.0, UP), (2.0, 0.0, RIGHT)]);
    draw(&mut sheet, 91, (50.0, 40.0), (50.0, 2.0));
    put(&mut sheet, 17, 4, (70.0, 40.0), &[(0.0, 0.0, DOWN)]);
    put(&mut sheet, 17, 5, (70.0, -40.0), &[(0.0, 0.0, UP)]);
    draw(&mut sheet, 92, (70.0, 40.0), (70.0, -40.0));
    assert_eq!(joined(&sheet), [(vec![1, 2, 3], 0), (vec![4, 5], 0)]);
}

#[test]
fn a_line_that_only_passes_near_a_point_does_not_join_it() {
    let two = |a: (f64, f64, i64), b: (f64, f64, i64), from: (f64, f64), to: (f64, f64)| {
        let mut sheet = Sheet::default();
        put(&mut sheet, 17, 1, (a.0, a.1), &[(0.0, 0.0, a.2)]);
        put(&mut sheet, 17, 2, (b.0, b.1), &[(0.0, 0.0, b.2)]);
        draw(&mut sheet, 90, from, to);
        sheet
    };
    // The point is turned away, the line runs past it, or is a stroke between both, or across them.
    assert_eq!(joined(&two((0.0, 100.0, DOWN), (0.0, 50.0, DOWN), (0.0, 100.0), (0.0, 52.5))), [(vec![1], 1)]);
    assert_eq!(joined(&two((0.0, 100.0, DOWN), (0.0, 52.5, UP), (0.0, 100.0), (0.0, 50.0))), [(vec![1], 1)]);
    assert_eq!(joined(&two((0.0, 6.0, DOWN), (0.0, 0.0, UP), (0.0, 3.4), (0.0, 2.6))), [(vec![], 2)]);
    assert_eq!(joined(&two((0.0, 0.0, UP), (40.0, 0.0, UP), (2.5, 0.0), (37.5, 0.0))), [(vec![], 2)]);
    // Those of a controller point into its box.
    let mut sheet = two((0.0, 100.0, DOWN), (0.0, 50.0, DOWN), (0.0, 100.0), (0.0, 52.5));
    sheet.objects[1].controller = true;
    assert_eq!(joined(&sheet), [(vec![1, 2], 0)]);
    // One that points to the line as others do is joined too.
    let mut facing = two((0.0, 100.0, DOWN), (0.0, 50.0, UP), (0.0, 98.0), (0.0, 50.0));
    facing.objects[0].controller = true;
    assert_eq!(joined(&facing), [(vec![1, 2], 0)]);
    // Something unknown on the line may be its end.
    sheet.unknown.push((0.0, 70.0));
    assert_eq!(joined(&sheet), [(vec![], 2)]);
}

#[test]
fn a_line_may_end_inside_of_a_terminal() {
    let mut sheet = Sheet::default();
    put(&mut sheet, 17, 1, (0.0, 100.0), &[(0.0, 0.0, UP), (0.0, -4.0, DOWN)]);
    put(&mut sheet, 17, 2, (0.0, 50.0), &[(0.0, 0.0, UP)]);
    draw(&mut sheet, 90, (0.0, 97.2), (0.0, 50.0));
    assert_eq!(joined(&sheet), [(vec![1, 2], 0)]);
    assert_eq!(sheet.networks(1)[0].nodes.iter().filter_map(|n| n.end).find(|e| e.id == 1).map(|e| e.pin), Some(1));
}

#[test]
fn a_slanted_line_the_connections_go_over_joins_nothing_itself() {
    let mut sheet = Sheet::default();
    put(&mut sheet, 17, 1, (0.0, 100.0), &[(0.0, 0.0, DOWN)]);
    put(&mut sheet, 17, 2, (1.0, 50.0), &[(0.0, 0.0, UP)]);
    draw(&mut sheet, 90, (0.0, 98.0), (1.0, 88.0));
    assert_eq!(joined(&sheet), [(vec![], 2)]);
    let mut found = crate::autoconnect::Found::default();
    sheet.connect(1, &mut found);
    assert_eq!(found.ways, [[(0.0, 100.0), (0.0, 98.0), (1.0, 88.0), (1.0, 50.0)]]);
}
