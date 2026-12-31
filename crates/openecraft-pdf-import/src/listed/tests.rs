use super::*;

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
