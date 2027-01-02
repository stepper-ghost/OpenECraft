use super::*;
use crate::page::Point;
use crate::symbols::{Group, Pin};

/// Symbols 8 by 9 mm with the left corner at each place, one conductor up.
fn drawing(at: &[Point]) -> Drawing {
    let group = |p: &Point| Group { frame: [p[0], p[1], p[0] + 8.0, p[1] + 9.0], pins: vec![Pin { at: [p[0] + 4.0, p[1]], wire: None, dir: None }], ..Group::default() };
    Drawing { groups: at.iter().map(group).collect(), ..Drawing::default() }
}

fn tags(at: &[(&str, Point)]) -> Vec<Block> {
    at.iter().map(|(s, p)| Block { text: s.to_string(), frame: [p[0], p[1], p[0] + 15.0, p[1] + 2.4], terminal: false }).collect()
}

fn read(at: &[Point], texts: &[(&str, Point)]) -> Vec<(usize, usize)> {
    let d = drawing(at);
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    let mut out: Vec<(usize, usize)> = assign(&page, &d, &(0..at.len()).collect::<Vec<_>>(), &tags(texts)).iter().map(|g| (g.group, g.block)).collect();
    out.sort_unstable();
    out
}

const ROW: [Point; 3] = [[100.0, 100.0], [121.0, 100.0], [141.0, 100.0]];

#[test]
fn the_end_of_a_row_tells_the_side_of_its_tags() {
    // Snapped to a grid, the tags are nearer to the next symbols.
    assert_eq!(read(&ROW, &[("-M1", [106.5, 100.0]), ("-M2", [128.0, 100.0]), ("-M3", [149.0, 100.0])]), [(0, 0), (1, 1), (2, 2)]);
    assert_eq!(read(&ROW, &[("-M1", [86.0, 100.0]), ("-M2", [106.0, 100.0]), ("-M3", [127.5, 100.0])]), [(0, 0), (1, 1), (2, 2)]);
    // The last one a little lower.
    assert_eq!(read(&ROW, &[("-M1", [106.5, 99.0]), ("-M2", [128.0, 99.0]), ("-M3", [151.0, 104.0])]), [(0, 0), (1, 1), (2, 2)]);
}

#[test]
fn a_row_with_tags_between_its_symbols_alone_or_at_both_ends_tells_nothing() {
    assert!(read(&ROW, &[("-M1", [106.5, 100.0]), ("-M2", [128.0, 100.0])]).is_empty());
    assert!(read(&ROW, &[("-M1", [84.0, 100.0]), ("-M2", [106.5, 100.0]), ("-M3", [128.0, 100.0]), ("-M4", [150.0, 100.0])]).is_empty());
}

#[test]
fn a_gap_in_the_row_does_not_move_the_tags_behind_it() {
    let row = [ROW[0], ROW[1], ROW[2], [161.0, 100.0]];
    assert_eq!(read(&row, &[("-M1", [106.5, 100.0]), ("-M3", [147.5, 100.0]), ("-M4", [168.0, 100.0])]), [(0, 0), (2, 1), (3, 2)]);
}

#[test]
fn tags_above_their_symbols_are_theirs_and_those_of_the_next_row_are_left() {
    let below = |x: [f64; 3], y: f64| read(&ROW, &[("-M1", [x[0], y]), ("-M2", [x[1], y]), ("-M3", [x[2], y])]);
    assert_eq!(below([97.0, 118.0, 138.0], 96.0), [(0, 0), (1, 1), (2, 2)]);
    // Not at one place.
    assert!(below([95.0, 118.0, 138.0], 96.0).is_empty());
    // The row below has the tags at its own height.
    let rows = [ROW[0], ROW[1], [100.0, 115.0], [121.0, 115.0]];
    assert_eq!(read(&rows, &[("-K1", [108.5, 118.0]), ("-K2", [129.5, 118.0])]), [(2, 0), (3, 1)]);
}

#[test]
fn a_text_before_the_row_that_is_no_tag_as_written_leaves_it_open() {
    let d = drawing(&ROW);
    let blocks = tags(&[("-S2", [106.5, 100.0]), ("-S3", [128.0, 100.0]), ("-S4", [149.0, 100.0])]);
    let text = |s: &str| crate::page::Text { text: s.to_string(), at: [84.0, 101.92], size: 2.4, width: 15.0, ..Default::default() };
    let given = |s: &str| assign(&Page { width: 420.0, height: 297.0, texts: vec![text(s)], ..Page::default() }, &d, &[0, 1, 2], &blocks).len();
    assert_eq!(given("-SI"), 0);
    assert_eq!(given("(4-F2)"), 3);
}

#[test]
fn motors_take_no_tags_of_contactors_and_contacts_of_plugs_none_at_all() {
    let mut d = drawing(&ROW);
    let blocks = |c: char| [106.5, 128.0, 149.0].iter().enumerate().map(|(i, x)| Block { text: format!("-{c}{i}"), frame: [*x, 100.0, x + 15.0, 102.4], terminal: false }).collect::<Vec<_>>();
    let letter = |p: &Point| crate::page::Text { text: "M".to_string(), at: [p[0] + 3.0, p[1] + 5.0], size: 2.4, width: 2.0, ..Default::default() };
    let page = Page { width: 420.0, height: 297.0, texts: ROW.iter().map(letter).collect(), ..Page::default() };
    assert_eq!(assign(&page, &d, &[0, 1, 2], &blocks('M')).len(), 3);
    assert_eq!(assign(&page, &d, &[0, 1, 2], &blocks('K')).len(), 0);
    for g in &mut d.groups {
        (g.frame[2], g.frame[3]) = (g.frame[0] + 1.5, g.frame[1] + 3.0);
    }
    assert_eq!(assign(&page, &d, &[0, 1, 2], &blocks('M')).len(), 0);
}

#[test]
fn a_symbol_of_the_row_a_little_larger_does_not_break_it() {
    let mut d = drawing(&[ROW[0], ROW[1], ROW[2], [161.0, 100.0]]);
    for g in [0, 2] {
        d.groups[g].frame[3] += 1.3;
    }
    let blocks = tags(&[("-F1", [84.5, 100.0]), ("-F2", [105.5, 100.0]), ("-F3", [125.5, 100.0]), ("-F4", [145.5, 100.0])]);
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    let given: BTreeMap<usize, usize> = assign(&page, &d, &[0, 1, 2, 3], &blocks).iter().map(|g| (g.group, g.block)).collect();
    assert_eq!(given, BTreeMap::from([(0, 0), (1, 1), (2, 2), (3, 3)]));
}

#[test]
fn the_tag_of_a_terminal_below_a_column_does_not_end_it() {
    // Tags at the left of two contacts in a column, a little above their middle, and that of a terminal below them.
    let mut d = drawing(&[[100.0, 50.0], [100.0, 75.0]]);
    d.groups.push(Group { frame: [103.0, 97.0, 104.5, 98.5], pins: vec![Pin { at: [103.7, 97.0], wire: None, dir: None }], ..Group::default() });
    let blocks = tags(&[("-K1", [84.0, 50.0]), ("-K2", [84.0, 75.0]), ("-A1", [86.0, 96.5])]);
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    assert!(assign(&page, &d, &[0, 1, 2], &blocks).is_empty());
}

#[test]
fn boxes_with_the_name_of_another_device_and_contacts_in_a_device_get_no_tag() {
    let row = [[100.0, 100.0], [100.0, 120.0], [100.0, 140.0]];
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    let found = |d: &Drawing, x: f64| assign(&page, d, &[0, 1, 2], &tags(&[("-K1", [x, 100.3]), ("-K2", [x, 120.3]), ("-F3", [x, 140.3])])).len();
    let mut d = drawing(&row);
    assert_eq!((found(&d, 97.0), found(&d, 92.0)), (0, 3));
    d.groups.iter_mut().for_each(|g| g.pins.push(g.pins[0].clone()));
    assert_eq!(found(&d, 97.0), 3);
    let mut d = drawing(&row);
    for g in &mut d.groups {
        (g.frame[2], g.frame[3]) = (g.frame[0] + 3.0, g.frame[1] + 3.0);
    }
    assert_eq!(found(&d, 92.0), 0);
}
