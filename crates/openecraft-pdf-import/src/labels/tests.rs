use super::*;

fn arrow(texts: &[(&str, f64, f64, f64)], tip: Point, dir: Point) -> Option<(String, Vec<String>)> {
    let texts: Vec<Text> = texts.iter().map(|(s, x, y, size)| Text { text: s.to_string(), at: [*x, *y], width: 0.55 * size * s.len() as f64, size: *size, ..Text::default() }).collect();
    let label = at_arrow(tip, &lines(&texts), &texts, tip, dir)?;
    Some((label.name.unwrap_or_default(), std::iter::once(label.target).chain(label.more).filter(|t| !t.is_empty()).collect()))
}

fn says(name: &str, targets: &[&str]) -> Option<(String, Vec<String>)> {
    Some((name.to_string(), targets.iter().map(|t| t.to_string()).collect()))
}

#[test]
fn the_name_on_the_axis_and_the_reference_below_it_are_those_of_the_arrow() {
    let up = [0.0, -1.0];
    // A name without a sign, its reference without a slash, below the point of an arrow at the lower end of a conductor.
    assert_eq!(arrow(&[("L1", 42.3, 31.2, 3.1), ("4.1", 42.5, 34.0, 2.2)], [44.0, 27.0], up), says("L1", &["4.1"]));
    // Several places, and a sheet put in later.
    assert_eq!(arrow(&[("L1", 42.3, 31.2, 3.1), ("4.1", 42.5, 34.0, 2.2), ("5.a.2", 42.5, 36.5, 2.2)], [44.0, 27.0], up), says("L1", &["4.1", "5.a.2"]));
    // One above and one below the name: not clear which it is.
    assert_eq!(arrow(&[("4.7", 42.5, 28.2, 2.0), ("L1", 42.3, 31.2, 3.1), ("4.1", 42.5, 34.0, 2.2)], [40.0, 30.0], [-1.0, 0.0]), says("L1", &[]));
}

#[test]
fn the_reference_of_the_conductor_beside_is_not_taken() {
    // Two level conductors, their labels right of the points of the arrows, the lower one without a reference.
    let texts = [("L1", 52.0, 50.8, 2.5), ("/4.1", 55.5, 50.8, 2.0), ("L2", 52.0, 53.8, 2.5)];
    let left = [-1.0, 0.0];
    assert_eq!(arrow(&texts, [51.0, 50.0], left), says("L1", &["/4.1"]));
    assert_eq!(arrow(&texts, [51.0, 53.0], left).map(|t| t.1), Some(Vec::new()));
}

#[test]
fn a_reference_names_a_sheet_and_a_column() {
    for s in ["4.1", "/3.a.2", "=K1/2.1", "=K1+S1 / 2.1", "2.0/A", "203.20305"] {
        assert!(sheet_reference(s), "{s}");
    }
    for s in ["L1", "4", "+24/1.5", "K1.4", "2.1/kW", "1.123456", "11-A1"] {
        assert!(!sheet_reference(s), "{s}");
    }
}

#[test]
fn a_reference_may_end_with_the_letter_of_a_row() {
    assert_eq!(before_row(" 2.0/A"), Some(("2.0", "A")));
    assert!(refers("12.3/H") && !refers("2Q1/B") && !refers("1.5/kW"));
    assert!(lettered("+24") && !lettered("+") && !lettered("24"));
}

#[test]
fn a_name_and_a_smaller_reference_off_its_baseline_are_one_text() {
    let t = |text: &str, x: f64, y: f64, width: f64| Text { text: text.into(), at: [x, y], width, size: 2.0, ..Text::default() };
    let lines = lines(&[t("+24VDC", 20.0, 50.41, 8.0), t("/", 28.6, 50.15, 0.6), t("4.0", 29.8, 50.15, 2.0)]);
    assert_eq!(lines.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["+24VDC / 4.0"]);
    let label = at_end([18.0, 49.7], &lines, [18.0, 49.7]).unwrap();
    assert_eq!((label.name.as_deref(), label.target.as_str()), (Some("+24VDC"), "4.0"));
    assert!(is_structure("+S1") && !is_structure("+24VDC"));
}

#[test]
fn a_sheet_and_a_column_behind_a_word_are_a_reference() {
    let t = |text: &str| Text { text: text.into(), at: [20.0, 50.0], width: 12.0, size: 2.0, ..Text::default() };
    let read = |text: &str| lines(&[t(text)])[0].text.clone();
    assert_eq!([read("VERS 045-2"), read("from 3-12")], ["/045.2", "/3.12"]);
    assert_eq!([read("DE 24-A"), read("TYP 045-2"), read("045-2")], ["DE 24-A", "TYP 045-2", "045-2"]);
}

#[test]
fn a_field_named_by_its_row_and_column_is_a_reference() {
    let t = |text: &str| Text { text: text.into(), at: [20.0, 50.0], width: 12.0, size: 2.0, ..Text::default() };
    let read = |text: &str| lines(&[t(text)])[0].text.clone();
    assert_eq!([read("11-A1"), read("/38.C12")], ["11.1/A", "38.12/C"]);
    assert_eq!([read("1-X123"), read("-A1"), read("11-1A"), read("38.C1")], ["1-X123", "-A1", "11-1A", "38.C1"]);
}

#[test]
fn a_reference_in_the_line_of_an_open_end_stands_for_an_arrow() {
    let texts = |all: &[(&str, f64, f64, f64)]| -> Vec<Text> { all.iter().map(|(s, x, y, angle)| Text { text: s.to_string(), at: [*x, *y], width: 0.6 * 2.5 * s.len() as f64, size: 2.5, angle: *angle, sure: true, ..Text::default() }).collect() };
    let read = |all: &[(&str, f64, f64, f64)], p: Point, dir: Point| {
        let texts = texts(all);
        beyond_end(p, &lines(&texts), &texts, dir).map(|l| (l.target, l.name.unwrap_or_default()))
    };
    let (right, left) = ([1.0, 0.0], [-1.0, 0.0]);
    let says = |t: &str, n: &str| Some((t.to_string(), n.to_string()));
    // The conductor begins at (20, 50) and leads to the right, its name is above it; the reference is 6 mm long.
    assert_eq!(read(&[("/1.8", 12.6, 51.25, 0.0), ("L41", 21.0, 49.2, 0.0)], [20.0, 50.0], right), says("/1.8", "L41"));
    // It ends at (80, 50) and comes from the left.
    assert_eq!(read(&[("/2.1", 81.4, 51.25, 0.0)], [80.0, 50.0], left).map(|l| l.0), Some("/2.1".to_string()));
    // Off the line, too far away, on the conductor itself, no reference, and one that is written across.
    for other in [("/1.8", 12.6, 49.2, 0.0), ("/1.8", 9.0, 51.25, 0.0), ("/1.8", 21.0, 51.25, 0.0), ("L18", 12.6, 51.25, 0.0), ("1.8", 12.6, 51.25, 0.0), ("/1.8", 19.0, 53.0, -90.0)] {
        assert_eq!(read(&[other], [20.0, 50.0], right), None, "{other:?}");
    }
    // Two of them: not clear which is meant.
    assert_eq!(read(&[("/1.8", 12.6, 51.25, 0.0), ("/1.9", 12.6, 51.3, 0.0)], [20.0, 50.0], right), None);
}
