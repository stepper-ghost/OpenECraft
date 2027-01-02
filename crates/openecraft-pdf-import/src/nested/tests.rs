use super::*;
use crate::page::{Page, Path, Segment, Text};
use crate::symbols::{Drawing, Group};
use crate::tags::{Side, Tagged};

fn text(s: &str, x: f64, y: f64) -> Text {
    Text { text: s.into(), at: [x, y], width: 6.0, size: 2.5, ..Text::default() }
}

fn frame(r: Rect) -> Vec<Path> {
    let c = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
    (0..4).map(|k| Path { segments: vec![Segment::Line(c[k], c[(k + 1) % 4])], ..Path::default() }).collect()
}

/// The tags of the symbols right of `-S1` at `at`, read as `=S1+P1-S1`, beside a box from 30, 40 to 200, 100 with the text
/// `outer` at its upper left corner. `names` stand on another sheet.
fn read(outer: &str, at: [f64; 2], names: &[&str]) -> String {
    of(outer, at, [at[0] + 10.0, at[1] - 5.0, at[0] + 20.0, at[1] + 5.0], names)
}

/// The same with the symbol at `symbol`.
fn of(outer: &str, at: [f64; 2], symbol: Rect, names: &[&str]) -> String {
    let tag = text("-S1", at[0], at[1]);
    let block = Some((tag.bounds(), Side::Left));
    let first = Page { width: 420.0, height: 297.0, texts: vec![text(outer, 23.0, 42.5), tag], paths: frame([30.0, 40.0, 200.0, 100.0]), ..Page::default() };
    let second = Page { width: 420.0, height: 297.0, texts: names.iter().map(|n| text(n, 50.0, 50.0)).collect(), ..Page::default() };
    let doc = Document { pages: vec![first, second], ..Document::default() };
    let d = Drawing { groups: vec![Group { frame: symbol, ..Group::default() }], ..Drawing::default() };
    let mut tags = BTreeMap::from([(0, Tagged { tag: "=S1+P1-S1".into(), block, ..Tagged::default() })]);
    assign(&doc, &mut [Some((&d, &mut tags)), None]);
    tags.remove(&0).map(|t| t.tag).unwrap_or_default()
}

#[test]
fn a_device_in_the_box_of_another_one_has_the_names_of_both() {
    for name in ["=S1-S20-S1", "=S1+P1-S20-S1", "=S1+P1-S20-S1:14", "-S20-S1"] {
        assert_eq!(read("-S20", [60.0, 70.0], &[name]), "=S1+P1-S20-S1", "{name}");
    }
}

#[test]
fn a_device_keeps_its_name_where_the_plan_shows_no_other() {
    let own = "=S1+P1-S1";
    // Nowhere written, of another plant or place, or of another device.
    for names in [&[][..], &["=S2-S20-S1"], &["=S1+P2-S20-S1"], &["=S2-S20-S1", "-S20-S1"], &["=S1-S20-S11"], &["=S1-S2-S1"]] {
        assert_eq!(read("-S20", [60.0, 70.0], names), own, "{names:?}");
    }
    // Beside the box, across its side, and in the box of a place, a plant, a strip or itself.
    let names = ["=S1-S20-S1"];
    assert_eq!(read("-S20", [230.0, 70.0], &names), own);
    assert_eq!(read("-S20", [185.0, 70.0], &names), own);
    for outer in ["+S20", "=S20", "-X20", "-S1", "S20"] {
        assert_eq!(read(outer, [60.0, 70.0], &["=S1-S20-S1", "=S1-X20-S1", "=S1-S1-S1"]), own, "{outer}");
    }
}

#[test]
fn a_contact_of_a_plug_in_the_side_of_a_box_is_in_it() {
    let (own, both, names) = ("=S1+P1-S1", "=S1+P1-S20-S1", ["=S1-S20-S1"]);
    let plug = |symbol: Rect, at: [f64; 2]| of("-S20", at, symbol, &names);
    assert_eq!(plug([60.0, 38.0, 62.0, 43.0], [33.0, 44.0]), both);
    // Right outside, farther out, over a corner, and with its tag outside.
    assert_eq!(plug([60.0, 37.0, 62.0, 39.9], [33.0, 44.0]), own);
    assert_eq!(plug([60.0, 35.0, 62.0, 43.0], [33.0, 44.0]), own);
    assert_eq!(plug([199.0, 38.0, 201.0, 43.0], [180.0, 44.0]), own);
    assert_eq!(plug([60.0, 38.0, 62.0, 43.0], [50.0, 37.0]), own);
    // Written nowhere else.
    assert_eq!(of("-S20", [33.0, 44.0], [60.0, 38.0, 62.0, 43.0], &[]), own);
}
