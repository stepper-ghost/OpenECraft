use super::*;
use crate::page::{Path, Segment};
use crate::symbols::{Group, Pin};
use crate::wires::{Net, Wire, Wiring};

fn symbol(frame: Rect) -> Group {
    let x = (frame[0] + frame[2]) / 2.0;
    let pins = [[x, frame[1]], [x, frame[3]]].iter().map(|at| Pin { at: *at, wire: None, dir: None }).collect();
    Group { frame, pins, ..Group::default() }
}

fn tag(text: &str, x: f64, y: f64) -> Block {
    Block { text: text.into(), frame: [x, y, x + 15.0, y + 2.4], terminal: false }
}

fn tagged(text: &str, frame: Rect) -> Tagged {
    Tagged { tag: text.into(), block: Some((frame, crate::tags::Side::Own)), ..Tagged::default() }
}

/// What the tags find on a page with these symbols and lines, those in the last list with a tag already.
fn found(groups: &[Group], lines: &[Stretch], blocks: &[Block], have: &[(usize, Tagged)]) -> Vec<(usize, Vec<usize>)> {
    let mut page = Page { width: 420.0, height: 297.0, ..Page::default() };
    page.paths = lines.iter().map(|l| Path { segments: vec![Segment::Line(l.0, l.1)], ..Path::default() }).collect();
    // A small square frame is that of a terminal.
    let mut groups = groups.to_vec();
    for g in groups.iter_mut().filter(|g| g.frame[2] - g.frame[0] == 2.0) {
        g.paths = vec![page.paths.len()];
        page.paths.push(Path { segments: vec![Segment::Circle { c: middle(g.frame), r: 1.0 }], ..Path::default() });
    }
    let all: Vec<usize> = (0..groups.len()).collect();
    let d = Drawing { groups, ..Drawing::default() };
    find(&page, &d, &all, blocks, &have.iter().cloned().collect())
}

const POLE: Rect = [100.0, 80.0, 104.0, 92.0];

#[test]
fn a_tag_far_at_the_right_is_that_of_all_poles() {
    let poles = [symbol([90.0, 80.0, 94.0, 92.0]), symbol([95.0, 80.0, 99.0, 92.0]), symbol(POLE), symbol([40.0, 80.0, 44.0, 92.0])];
    let of = |x: f64, y: f64| found(&poles, &[], &[tag("-Q1", x, y)], &[]);
    assert_eq!(of(116.0, 84.0), [(0, vec![0, 1, 2])]);
    // Off the corner too, but not from anywhere.
    assert_eq!(of(108.0, 72.0), [(0, vec![0, 1, 2])]);
    assert!(of(120.0, 84.0).is_empty() && of(116.0, 60.0).is_empty());
    // At the upper left corner only close to it.
    assert_eq!((of(22.0, 76.0), of(20.0, 73.0)), (vec![(0, vec![3])], vec![]));
}

#[test]
fn the_next_symbol_and_the_next_tag_have_to_be_farther_away() {
    let of = |more: Rect, blocks: &[Block]| found(&[symbol(POLE), symbol(more)], &[], blocks, &[]).len();
    let own = tag("-Q1", 114.0, 84.0);
    assert_eq!(of([145.0, 70.0, 149.0, 79.0], std::slice::from_ref(&own)), 1);
    assert_eq!(of([140.0, 70.0, 144.0, 83.0], std::slice::from_ref(&own)), 0);
    assert_eq!(of([240.0, 70.0, 244.0, 83.0], &[own, tag("-K2", 84.0, 106.0)]), 1);
    let both = [tag("-Q1", 114.0, 84.0), tag("-K2", 78.0, 84.0)];
    assert_eq!(found(&[symbol(POLE)], &[], &both, &[]), [(1, vec![0])]);
    assert!(found(&[symbol(POLE)], &[], &[tag("-Q1", 112.0, 84.0), both[1].clone()], &[]).is_empty());
    // A text that may be a tag.
    assert_eq!(of([240.0, 70.0, 244.0, 83.0], &[tag("-Q1", 114.0, 84.0), tag("", 84.0, 95.0)]), 0);
}

#[test]
fn of_two_tags_one_below_the_other_neither_is_taken() {
    let of = |more: Block| found(&[symbol(POLE)], &[], &[tag("-C2", 100.0, 92.2), more], &[]).len();
    // Right below it, and where the next one stands apart.
    assert_eq!((of(tag("-C3", 101.5, 95.4)), of(tag("-C3", 101.5, 98.0))), (0, 1));
}

#[test]
fn a_tag_another_symbol_has_is_not_given_again() {
    let frame = tag("-K1", 108.0, 77.0).frame;
    let of = |second: Rect, text: &str| found(&[symbol(POLE), symbol(second)], &[], &[tag("-K1", 108.0, 77.0)], &[(1, tagged(text, frame))]);
    assert!(of([200.0, 80.0, 204.0, 92.0], "=A1-K1").is_empty());
    // Neither when the other one has its whole text from elsewhere, and a terminal keeps it too.
    assert!(of([200.0, 80.0, 204.0, 92.0], "=A1+S1-K1").is_empty() && of([125.0, 80.0, 127.0, 82.0], "=A1-K7").is_empty());
    assert_eq!(found(&[symbol(POLE), symbol([125.0, 80.0, 127.0, 82.0])], &[], &[tag("-K1", 108.0, 77.0)], &[]), [(0, vec![0])]);
    // The symbol has one, and the tag is that of a strip.
    assert!(found(&[symbol(POLE)], &[], &[tag("-K1", 108.0, 77.0)], &[(0, tagged("-K7", POLE))]).is_empty());
    assert!(found(&[symbol(POLE)], &[], &[tag("-X1", 108.0, 77.0)], &[]).is_empty());
}

#[test]
fn a_symbol_with_its_own_tag_nearer_is_no_rival() {
    // The tag is 12 mm at the right of the pole and 1 mm beside another symbol, whose own tag is at the distance given.
    let of = |own: f64| {
        let other = [100.0, 88.0, 104.0, 100.0];
        let blocks = [tag("-K1", 114.0, 84.0), tag("-V1", 104.0 + own, 96.0)];
        found(&[symbol([98.0, 74.0, 102.0, 86.0]), symbol(other)], &[], &blocks, &[(1, tagged("-V1", blocks[1].frame))])
    };
    assert_eq!((of(0.5), of(11.0)), (vec![(0, vec![0])], vec![]));
}

#[test]
fn a_second_contact_has_the_tag_again_but_terminals_do_not() {
    let other = tag("-K1", 205.0, 84.0);
    let of = |blocks: &[Block]| found(&[symbol(POLE), symbol([200.0, 80.0, 204.0, 92.0])], &[], blocks, &[(1, tagged("=A1-K1", other.frame))]).len();
    assert_eq!(of(&[tag("-K1", 108.0, 84.0), other.clone()]), 1);
    assert_eq!(of(&[tag("-K1", 108.0, 84.0), other.clone(), tag("-K1", 300.0, 200.0)]), 0);
}

#[test]
fn a_text_far_off_on_a_slant_or_at_the_end_of_a_line_is_of_something_else() {
    let of = |lines: &[Stretch], x: f64, y: f64| found(&[symbol(POLE)], lines, &[tag("-S4", x, y)], &[]).len();
    assert_eq!((of(&[], 113.0, 72.0), of(&[], 113.0, 76.0)), (0, 1));
    assert_eq!((of(&[([113.0, 85.0], [90.0, 60.0])], 114.0, 84.0), of(&[([109.0, 85.0], [90.0, 60.0])], 114.0, 84.0)), (0, 1));
}

#[test]
fn a_text_at_the_end_of_a_conductor_says_where_it_goes() {
    let d = |b: Point| Drawing { wiring: Wiring { wires: vec![Wire { a: [80.0, 85.0], b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false }], ..Wiring::default() }, ..Drawing::default() };
    let text = tag("-K1", 108.0, 84.0).frame;
    assert!(at_an_end(&d([106.5, 85.0]), text) && !at_an_end(&d([100.0, 85.0]), text));
    let ends = Drawing { groups: vec![Group { pins: vec![Pin { at: [106.5, 85.0], wire: None, dir: None }], ..Group::default() }], ..d([106.5, 85.0]) };
    assert!(!at_an_end(&ends, text));
}

#[test]
fn a_tag_of_another_style_as_near_to_the_symbol_is_a_rival() {
    let of = |s: &str, x: f64| {
        let text = crate::page::Text { text: s.into(), at: [x, 88.0], width: 6.0, size: 2.5, ..Default::default() };
        let page = Page { width: 420.0, height: 297.0, texts: vec![text], ..Page::default() };
        let d = Drawing { groups: vec![symbol(POLE)], ..Drawing::default() };
        find(&page, &d, &[0], &[tag("3FU2", 106.0, 84.0)], &BTreeMap::new()).len()
    };
    // The name of a connection or a value is none, nor is one farther away.
    assert_eq!((of("KA4", 92.0), of("A1", 92.0), of("KA4", 85.0)), (0, 1, 1));
}

#[test]
fn a_legend_beside_a_drawing_names_no_symbol() {
    let of = |others: &[f64]| {
        let blocks: Vec<Block> = [84.0].iter().chain(others).enumerate().map(|(k, y)| tag(&format!("-F{k}"), 73.0, *y)).collect();
        found(&[symbol(POLE)], &[], &blocks, &[]).len()
    };
    assert_eq!((of(&[60.0, 120.0]), of(&[60.0])), (0, 1));
}

#[test]
fn an_earth_beside_the_tag_is_no_rival() {
    let mut earth = symbol([110.0, 90.0, 116.0, 95.0]);
    earth.pins.truncate(1);
    let of = |g: Group| found(&[symbol(POLE), g], &[], &[tag("-M1", 106.0, 85.0)], &[]).len();
    assert_eq!(of(earth.clone()), 1);
    earth.frame = [110.0, 90.0, 130.0, 115.0];
    assert_eq!(of(earth), 0);
    // A contact of which one connection was found is as large, but that is at its edge.
    let alone = |x: f64| found(&[Group { pins: vec![Pin { at: [x, 80.0], wire: None, dir: None }], ..symbol([100.0, 80.0, 104.0, 88.5]) }], &[], &[tag("-Q1", 114.0, 84.0)], &[]).len();
    assert_eq!((alone(102.0), alone(104.0)), (0, 1));
}

#[test]
fn a_tag_in_a_symbol_is_its_own_and_that_of_a_cable_is_none() {
    let of = |text: &str| found(&[symbol([100.0, 80.0, 140.0, 120.0])], &[], &[tag(text, 110.0, 90.0)], &[]).len();
    assert_eq!(["-A21", "=A1+S1-KW2", "-W406", "+E-AG1W21", "-WTP3.1"].map(of), [1, 1, 0, 0, 0]);
}

#[test]
fn the_line_of_a_box_parts_a_tag_from_a_symbol() {
    let of = |lines: &[Stretch]| found(&[symbol(POLE)], lines, &[tag("-A2", 75.0, 84.0)], &[]).len();
    assert_eq!(of(&[]), 1);
    // Between both, through the tag, and in dashes.
    assert_eq!(of(&[([95.0, 70.0], [95.0, 110.0])]), 0);
    assert_eq!(of(&[([85.0, 85.0], [85.0, 110.0])]), 0);
    let dashes: Vec<Stretch> = (0..10).map(|k| ([95.0, 70.0 + 4.0 * f64::from(k)], [95.0, 73.0 + 4.0 * f64::from(k)])).collect();
    assert_eq!(of(&dashes), 0);
    // A short one, one beside the way and the side of the symbol itself.
    assert_eq!(of(&[([95.0, 84.0], [95.0, 88.0])]), 1);
    assert_eq!(of(&[([95.0, 90.0], [95.0, 110.0]), ([100.0, 80.0], [100.0, 92.0])]), 1);
}

#[test]
fn a_conductor_is_no_line_of_a_box() {
    let page = Page { paths: vec![Path { segments: vec![Segment::Line([95.0, 70.0], [95.0, 110.0])], ..Path::default() }], ..Page::default() };
    let of = |real: bool| {
        let wire = Wire { a: [95.0, 70.0], b: [95.0, 110.0], width: Default::default(), color: Default::default(), dashed: false, paths: vec![0], number: None, texts: Vec::new(), graphic: !real };
        let wiring = Wiring { wires: vec![wire], nets: vec![Net { wires: vec![0], ends: Vec::new(), real }], net_of: vec![0], ..Wiring::default() };
        box_lines(&page, &Drawing { wiring, ..Drawing::default() }).len()
    };
    assert_eq!((of(true), of(false)), (0, 1));
}
