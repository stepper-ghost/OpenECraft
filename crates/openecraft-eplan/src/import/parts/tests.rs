use super::*;

#[test]
fn the_functions_of_a_part_are_its_coils_and_contacts() {
    let of = |definition: (i64, i64, i64), pins: &[&str]| function(&Template { definition: (Some(definition.0), Some(definition.1), Some(definition.2)), pins: pins.iter().map(|p| p.to_string()).collect() });
    assert_eq!(of((200, 1, 1), &["A1", "A2"]), Some(json!({ "kind": FnKind::Coil, "pins": "A1 A2" })));
    assert_eq!(of((201, 1, 2), &["13", "14"]), Some(json!({ "kind": FnKind::No, "pins": "13 14" })));
    // Names are apart by spaces: one with a space cannot be told.
    assert_eq!(of((201, 1, 2), &["1 3", "14"]), None);
    assert_eq!(of((100, 1, 1), &["1"]), None);
}
