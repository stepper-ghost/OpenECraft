use super::*;
use crate::symbols::{Group, Pin};

fn text(s: &str, at: [f64; 2]) -> Text {
    Text { text: s.into(), at, width: 1.5 * s.len() as f64, size: 2.5, ..Text::default() }
}

/// A sheet with ten columns of 40 mm, `0` to `9`.
fn sheet(texts: &[(&str, [f64; 2])]) -> Page {
    let head = (0..10).map(|k| text(&k.to_string(), [19.25 + 40.0 * f64::from(k), 8.0]));
    Page { width: 420.0, height: 297.0, texts: head.chain(texts.iter().map(|t| text(t.0, t.1))).collect(), ..Page::default() }
}

fn of(tag: &str, names: &[&str], column: &str) -> Listed {
    Listed { tag: tag.into(), names: names.iter().map(|n| n.to_string()).collect(), column: column.into() }
}

#[test]
fn a_text_the_tree_lists_as_a_device_in_its_column_is_a_tag() {
    let listed = [of("-120F1", &["1", "2"], "3"), of("-X2", &["7"], "3"), of("-A1-X5", &["1"], "3"), of("-A1-H1", &["x1"], "3"), of("-M1", &["U1", "V1"], "3"), of("-U1", &["L"], "3")];
    let read = |s: &str, x: f64, more: &[(&str, [f64; 2])]| {
        let page = sheet(&[&[(s, [x, 100.0])][..], more].concat());
        let here = Here::of(&page, &listed).unwrap();
        here.with_signs(&page).map_or(s.to_string(), |p| p.texts[10].text.clone())
    };
    // In the column, and at the end of the one before it.
    assert_eq!(read("120F1", 130.0, &[]), "-120F1");
    assert_eq!(read("120F1", 105.0, &[]), "-120F1");
    assert_eq!(read("X2", 130.0, &[]), "-X2");
    assert_eq!(read("X5", 130.0, &[]), "-X5");
    // Another column, a device it does not list, a part of another device, the name of a connection, and a tag the sheet
    // writes with its sign.
    assert_eq!(read("120F1", 230.0, &[]), "120F1");
    assert_eq!(read("120F2", 130.0, &[]), "120F2");
    assert_eq!(read("H1", 130.0, &[]), "H1");
    assert_eq!(read("U1", 130.0, &[]), "U1");
    assert_eq!(read("120F1", 130.0, &[("-120F1", [200.0, 100.0])]), "120F1");
}

#[test]
fn a_sheet_without_numbers_of_columns_tells_no_place() {
    let listed = [of("-K1", &[], "3")];
    assert!(Here::of(&Page { texts: vec![text("K1", [130.0, 100.0])], width: 420.0, height: 297.0, ..Page::default() }, &listed).is_none());
    assert!(Here::of(&sheet(&[]), &[]).is_none());
}

/// What the connections of the symbols are called: a contact -K1 with two of them at x = 140, and a terminal -X2 at 150.
fn completed(texts: &[(&str, [f64; 2])], listed: &[Listed], names: [&str; 2]) -> ([String; 2], String) {
    use crate::page::{Path, Segment};
    let ring = Path { segments: vec![Segment::Circle { c: [150.0, 104.0], r: 0.7 }], ..Path::default() };
    let page = Page { paths: vec![ring], ..sheet(texts) };
    let group = |frame: Rect, paths: Vec<usize>, pins: &[Point]| Group { frame, paths, pins: pins.iter().map(|at| Pin { at: *at, wire: None, dir: None }).collect(), ..Group::default() };
    let groups = vec![group([137.0, 100.0, 140.0, 108.0], Vec::new(), &[[140.0, 100.0], [140.0, 108.0]]), group([149.3, 103.3, 150.7, 104.7], vec![0], &[[150.0, 103.3], [150.0, 104.7]])];
    let d = Drawing { groups, ..Drawing::default() };
    let names = if names == [""; 2] { Vec::new() } else { names.map(str::to_string).to_vec() };
    let mut tags = BTreeMap::from([(0, Tagged { tag: "=A1+S1-K1".into(), names, ..Tagged::default() }), (1, Tagged { tag: "-X2".into(), labelled: true, ..Tagged::default() })]);
    Here::of(&page, listed).unwrap().complete(&page, &d, &mut tags);
    let name = |i: usize| tags[&0].names.get(i).cloned().unwrap_or_default();
    ([name(0), name(1)], tags[&1].number.clone())
}

#[test]
fn a_text_at_a_connection_the_tree_lists_there_is_its_name() {
    let listed = [of("-K1", &[".3", ".4"], "3"), of("-X2", &["DQ+"], "3")];
    let texts = [(".3", [141.0, 101.0]), (".4", [141.0, 109.0]), ("DQ+", [151.5, 105.0])];
    let whole = |a: &str, b: &str, n: &str| ([a.to_string(), b.to_string()], n.to_string());
    assert_eq!(completed(&texts, &listed, [""; 2]), whole(".3", ".4", "DQ+"));
    // What the drawing told stays, and a name of the device is not given twice.
    assert_eq!(completed(&texts, &listed, ["13", ""]), whole("13", ".4", "DQ+"));
    assert_eq!(completed(&texts, &listed, [".4", ""]), whole(".4", "", "DQ+"));
    // It lists them for another device or in another column, or they are not written.
    assert_eq!(completed(&texts, &[of("-K2", &[".3", ".4"], "3"), of("-X2", &["DQ+"], "7")], [""; 2]), whole("", "", ""));
    assert_eq!(completed(&texts[..1], &listed, [""; 2]), whole(".3", "", ""));
}

#[test]
fn a_text_between_two_connections_is_the_name_of_none() {
    let listed = [of("-K1", &[".3", ".4"], "3")];
    let half = |s: &str| completed(&[(s, [141.0, 104.75])], &listed, [""; 2]).0;
    assert_eq!(half(".3"), [String::new(), String::new()]);
}
