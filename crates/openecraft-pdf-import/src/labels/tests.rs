use super::*;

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
