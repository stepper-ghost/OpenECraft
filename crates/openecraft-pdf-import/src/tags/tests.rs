use super::*;

#[test]
fn a_device_named_by_its_sheet_is_no_connection() {
    for s in ["2Q1", "2Q1/B", "7H2/C.1", "1XF3/F"] {
        assert!(numbered(s), "{s}");
    }
    for s in ["1L1", "2T1", "A1", "24V", "13", "2.0/A", "Q1/B", "2Q1/B1", "3G1.5"] {
        assert!(!numbered(s), "{s}");
    }
}

#[test]
fn a_tag_without_its_sign_counts_only_with_one_that_has_it() {
    let page = |tags: &[&str]| Page { height: 200.0, texts: tags.iter().enumerate().map(|(k, s)| Text { text: s.to_string(), at: [20.0, 20.0 + 20.0 * k as f64], width: 4.0, size: 2.5, ..Text::default() }).collect(), ..Page::default() };
    let of = |tags: &[&str]| blocks(&page(tags), false).into_iter().map(|b| b.text).collect::<Vec<_>>();
    assert_eq!(of(&["-K1", "K1", "K7", "A1", "A2"]), ["-K1", "-K1", ""]);
    assert!(of(&["K1"]).is_empty());
}
