use super::*;
use crate::page::{Point, Rect};
use crate::symbols::{Group, Pin};
use crate::wires::{Net, Wire, Wiring};

fn pin(at: Point, wire: usize) -> Pin {
    Pin { at, wire: Some(wire), dir: None }
}

fn group(frame: Rect, pins: Vec<Pin>) -> Group {
    Group { frame, paths: vec![0], pins, ..Group::default() }
}

#[test]
fn the_frame_of_the_sheet_is_no_symbol() {
    let page = Page { width: 420.0, height: 297.0, ..Page::default() };
    let left = |frame: Rect| {
        let mut d = Drawing { groups: vec![group(frame, vec![pin([frame[2], 40.0], 0)])], ..Drawing::default() };
        leave_sheet_frame(&page, &mut d);
        d.groups[0].pins.len()
    };
    assert_eq!(left([10.0, 10.0, 410.0, 287.0]), 0);
    // A long module and a box as high as the sheet.
    assert_eq!(left([10.0, 30.0, 410.0, 120.0]), 1);
    assert_eq!(left([100.0, 10.0, 200.0, 287.0]), 1);
}

/// A button at (10, 20) and a contact at x = 20 with a conductor above and below it, coupled by a line that is no conductor
/// unless `real`. The connections of both symbols afterwards, their names, and whether they are symbols.
fn coupled(real: bool, name: &str, tag: &str) -> (Vec<usize>, Vec<String>, Vec<bool>) {
    let wire = |a: Point, b: Point| Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let net = |k: usize, real: bool| Net { wires: vec![k], ends: Vec::new(), real };
    let wiring = Wiring {
        wires: vec![wire([20.0, 5.0], [20.0, 15.0]), wire([12.0, 20.0], [19.0, 20.0]), wire([20.0, 25.0], [20.0, 35.0])],
        nets: vec![net(0, true), net(1, real), net(2, true)],
        net_of: vec![0, 1, 2],
        ..Wiring::default()
    };
    let contact = group([19.0, 15.0, 20.0, 25.0], vec![pin([20.0, 15.0], 0), pin([19.0, 20.0], 1), pin([20.0, 25.0], 2)]);
    let mut d = Drawing { groups: vec![group([10.0, 18.0, 12.0, 22.0], vec![pin([12.0, 20.0], 1)]), contact], wiring, ..Drawing::default() };
    let mut plan = Plan { symbols: vec![true, true], ..Plan::default() };
    let mut tags = BTreeMap::from([
        (0, Tagged { tag: "-S1".into(), names: vec![String::new()], ..Tagged::default() }),
        (1, Tagged { tag: tag.into(), names: vec!["13".into(), name.into(), "14".into()], ..Tagged::default() }),
    ]);
    uncouple(&mut d, &mut plan, &mut tags);
    (d.groups.iter().map(|g| g.pins.len()).collect(), tags[&1].names.clone(), plan.symbols)
}

#[test]
fn the_linkage_of_a_contact_is_no_connection_and_its_button_no_symbol() {
    let names = |n: &[&str]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(coupled(false, "", "-S1"), (vec![1, 2], names(&["13", "14"]), vec![false, true]));
    // A button whose tag no contact has stays, as nothing else would show the device.
    assert_eq!(coupled(false, "", "-S2"), (vec![1, 2], names(&["13", "14"]), vec![true, true]));
    // A conductor, and a connection with a name.
    assert_eq!(coupled(true, "", "-S1").0, [1, 3]);
    assert_eq!(coupled(false, "12", "-S1"), (vec![1, 3], names(&["13", "12", "14"]), vec![true, true]));
}
