use super::*;

#[test]
fn symbols_of_another_size_are_not_alike() {
    assert!(alike([0.0, 0.0, 10.0, 5.0], [40.0, 20.0, 50.0, 25.0]));
    assert!(!alike([0.0, 0.0, 10.0, 5.0], [40.0, 20.0, 45.0, 30.0]));
}
