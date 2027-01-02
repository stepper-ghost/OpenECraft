use super::*;
use crate::page::{Path, Point, Segment, Stroke, Text};
use crate::symbols::Group;

/// Circles of terminals with these middles and radii, and texts.
fn sheet(circles: &[(Point, f64)], texts: &[(&str, Point)]) -> (Page, Vec<Group>) {
    let ring = |(c, r): &(Point, f64)| Path { segments: vec![Segment::Circle { c: *c, r: *r }], stroke: Some(Stroke { color: [0; 3], width: 0.25, dash: Vec::new() }), ..Path::default() };
    let groups = circles.iter().enumerate().map(|(k, (c, r))| Group { frame: [c[0] - r, c[1] - r, c[0] + r, c[1] + r], paths: vec![k], ..Group::default() }).collect();
    let texts = texts.iter().map(|(s, at)| Text { text: s.to_string(), at: *at, width: 1.0 * s.len() as f64, size: 1.5, ..Text::default() }).collect();
    (Page { width: 420.0, height: 297.0, paths: circles.iter().map(ring).collect(), texts, ..Page::default() }, groups)
}

/// The tag of the strip at the left, and the numbers right of the terminals.
const NUMBERS: [(&str, Point); 4] = [("-X3", [54.0, 51.0]), ("1", [61.5, 52.5]), ("2", [71.5, 52.5]), ("3", [81.5, 52.5])];
const ROW: [(Point, f64); 3] = [([60.0, 50.5], 0.6), ([70.0, 50.5], 0.6), ([80.0, 50.5], 0.6)];

/// The terminals that get the tag, and how many get a number, with other symbols in these frames on the sheet.
fn row(circles: &[(Point, f64)], texts: &[(&str, Point)], others: &[Rect], fixed: &[usize]) -> (Vec<usize>, usize) {
    let (page, mut groups) = sheet(circles, texts);
    groups.extend(others.iter().map(|r| Group { frame: *r, ..Group::default() }));
    let all: Vec<usize> = (0..groups.len()).collect();
    let blocks: Vec<Block> = page.texts.iter().filter(|t| is_strip(&t.text)).map(|t| Block { text: t.text.clone(), frame: t.bounds(), terminal: false }).collect();
    let found = find(&page, &Drawing { groups, ..Drawing::default() }, &all, &blocks, &fixed.iter().copied().collect(), &BTreeMap::new());
    found.into_iter().next().map_or((Vec::new(), 0), |r| (r.new, r.numbers.len()))
}

#[test]
fn terminals_of_a_row_are_as_large_and_as_high_as_the_first() {
    assert_eq!(row(&ROW, &NUMBERS, &[], &[]), (vec![0, 1, 2], 3));
    // One a little lower, one larger, and the whole row lower than the tag.
    assert_eq!(row(&[ROW[0], ([70.0, 51.0], 0.6), ROW[2]], &NUMBERS, &[], &[]).0, [0, 2]);
    assert_eq!(row(&[ROW[0], ([70.0, 50.9], 1.0), ROW[2]], &NUMBERS, &[], &[]).0, [0, 2]);
    assert!(row(&ROW, &[&[("-X3", [54.0, 46.0])], &NUMBERS[1..]].concat(), &[], &[]).0.is_empty());
    // One that keeps its tag and its number.
    assert_eq!(row(&ROW, &NUMBERS, &[], &[1]), (vec![0, 2], 2));
}

#[test]
fn a_symbol_between_the_tag_and_the_row_keeps_them_apart() {
    assert!(row(&ROW, &NUMBERS, &[[57.5, 49.0, 59.0, 52.0]], &[]).0.is_empty());
    // Below the row, left of the tag, and a large one that the row only touches.
    for other in [[57.5, 60.0, 59.0, 63.0], [40.0, 49.0, 45.0, 52.0], [55.0, 51.0, 160.0, 140.0]] {
        assert_eq!(row(&ROW, &NUMBERS, &[other], &[]).0, [0, 1, 2], "{other:?}");
    }
    // Something small that is no circle is none of its terminals.
    assert_eq!(row(&ROW, &NUMBERS, &[[65.0, 49.9, 66.2, 51.1]], &[]).0, [0, 1, 2]);
}

#[test]
fn a_row_ends_where_another_strip_is_named() {
    let with = |s: &'static str, at: Point| row(&ROW, &[&NUMBERS[..], &[(s, at)]].concat(), &[], &[]).0;
    assert_eq!(with("-X4", [74.0, 51.0]), [0, 1]);
    // At another height, and right at the last terminal with the number of the strip behind a hyphen.
    assert_eq!(with("-X4", [74.0, 90.0]), [0, 1, 2]);
    assert_eq!(with("X24-2", [78.0, 48.5]), [0, 1]);
    // The name of a device, and the own strip once more.
    assert_eq!(with("K24-2", [78.0, 48.5]), [0, 1, 2]);
    assert_eq!(with("X3", [79.0, 48.5]), [0, 1, 2]);
}

#[test]
fn a_strip_may_have_a_number_behind_a_hyphen() {
    assert!(["X1", "-X1", "-X24-2", "X24-12"].iter().all(|s| names_strip(s)));
    assert!(["K1", "K24-2", "-X24-", "-X24-A", "-X24-2B"].iter().all(|s| !names_strip(s)));
}

#[test]
fn the_numbers_of_a_row_stand_at_one_place() {
    let frames: Vec<(usize, Rect)> = [60.0, 70.0, 80.0].iter().enumerate().map(|(k, x)| (k, [*x, 50.0, x + 1.2, 51.2])).collect();
    let text = |x: f64, y: f64| [x, y, x + 1.0, y + 1.5];
    let of = |texts: &[(&'static str, Rect)]| { let (n, clear) = numbers_at(&frames, texts); (n.into_iter().map(|(g, t)| format!("{g}{t}")).collect::<Vec<_>>(), clear) };
    let (a, b, c) = (("1", text(61.5, 51.5)), ("2", text(71.5, 51.5)), ("3", text(81.5, 51.5)));
    assert_eq!(of(&[a, b, c]), (vec!["01".into(), "12".into(), "23".into()], true));
    // One above its terminal, one too far away, and two on top of each other.
    assert_eq!(of(&[a, b, ("3", text(81.5, 47.5))]).0, ["01", "12"]);
    assert_eq!(of(&[a, b, ("3", text(85.0, 51.5))]).0, ["01", "12"]);
    assert_eq!(of(&[a, b, c, ("4", c.1)]).0, ["01", "12"]);
    // A second row of numbers as good as the first.
    assert!(!of(&[a, b, c, ("7", text(61.5, 47.5)), ("8", text(71.5, 47.5)), ("9", text(81.5, 47.5))]).1);
}

/// The numbers of pins 3 mm wide and 9 mm high of `-X3` with these left edges, and texts.
fn pins(at: &[f64], tag: &str, texts: &[(&str, Point)]) -> Vec<String> {
    let (page, _) = sheet(&[], texts);
    let groups = at.iter().map(|x| Group { frame: [*x, 50.0, x + 3.0, 59.0], ..Group::default() }).collect();
    let tagged = at.iter().enumerate().map(|(k, _)| (k, Tagged { tag: tag.into(), block: Some(([30.0, 53.0, 36.0, 56.0], crate::tags::Side::Left)), ..Tagged::default() })).collect();
    of_plugs(&page, &Drawing { groups, ..Drawing::default() }, &tagged).into_iter().map(|n| n.1).collect()
}

#[test]
fn the_pins_of_a_plug_in_a_row_have_the_numbers_beside_them() {
    let at = [40.0, 60.0, 80.0];
    let numbers = [("1", [43.6, 56.0]), ("2", [63.6, 56.0]), ("PE", [83.6, 56.0])];
    assert_eq!(pins(&at, "=S1-X3", &numbers), ["1", "2", "PE"]);
    // One without a number, one twice, two places, a device, two pins, and numbers of the conductors above.
    assert!(pins(&at, "=S1-X3", &numbers[..2]).is_empty());
    assert!(pins(&at, "=S1-X3", &[numbers[0], numbers[1], ("2", [83.6, 56.0])]).is_empty());
    let left = [("4", [38.5, 56.0]), ("5", [58.5, 56.0]), ("6", [78.5, 56.0])];
    assert!(pins(&at, "=S1-X3", &[&numbers[..], &left[..]].concat()).is_empty());
    assert!(pins(&at, "=S1-K3", &numbers).is_empty());
    assert!(pins(&at[..2], "=S1-X3", &numbers[..2]).is_empty());
    assert!(pins(&at, "=S1-X3", &numbers.map(|(s, p)| (s, [p[0], 49.0]))).is_empty());
}

#[test]
fn a_strip_without_its_sign_has_it_before_a_row_with_numbers() {
    let signs = |texts: &[(&str, Point)], known: &[&str]| {
        let (page, groups) = sheet(&ROW, texts);
        with_signs(&page, &Drawing { groups, ..Drawing::default() }, &known.iter().copied().collect()).map(|p| p.texts[0].text.clone())
    };
    let named = |s: &'static str| [&[(s, [55.0, 51.0])], &NUMBERS[1..]].concat();
    assert_eq!(signs(&named("X3"), &["X3"]).as_deref(), Some("-X3"));
    // The plan has no such strip; a terminal without a number; the text above the row, and of a strip with its sign.
    assert_eq!(signs(&named("X3"), &["X4"]), None);
    assert_eq!(signs(&named("X3")[..3], &["X3"]), None);
    assert_eq!(signs(&[&[("X3", [55.0, 44.0])], &NUMBERS[1..]].concat(), &["X3"]), None);
    assert_eq!(signs(&NUMBERS, &["X3"]), None);
}
