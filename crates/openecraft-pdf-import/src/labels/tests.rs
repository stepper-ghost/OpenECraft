use super::*;

#[test]
fn a_reference_may_end_with_the_letter_of_a_row() {
    assert_eq!(before_row(" 2.0/A"), Some(("2.0", "A")));
    assert!(refers("12.3/H") && !refers("2Q1/B") && !refers("1.5/kW"));
    assert!(lettered("+24") && !lettered("+") && !lettered("24"));
}
