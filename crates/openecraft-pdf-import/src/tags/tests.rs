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
