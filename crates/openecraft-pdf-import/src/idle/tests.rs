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

/// A contact at x = 20 between two conductors, with a dash at its blade, and a line at the same height from x = 4 to 15 with
/// a bar at its outer end, through a square with its middle at this height. Whether the line stays a conductor when that is
/// changed.
fn driven(change: impl Fn(&mut Page, &mut Drawing)) -> bool {
    let wire = |a: Point, b: Point| Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let net = |wires: Vec<usize>| Net { wires, ends: Vec::new(), real: true };
    let wiring = Wiring {
        wires: vec![wire([20.0, 5.0], [20.0, 15.0]), wire([20.0, 25.0], [20.0, 35.0]), wire([4.0, 20.0], [15.0, 20.0]), wire([4.0, 19.3], [4.0, 20.0]), wire([4.0, 20.0], [4.0, 20.7])],
        nets: vec![net(vec![0]), net(vec![1]), net(vec![2, 3, 4])],
        net_of: vec![0, 1, 2, 2, 2],
        ..Wiring::default()
    };
    let path = |lines: &[(Point, Point)]| Path { segments: lines.iter().map(|l| Segment::Line(l.0, l.1)).collect(), ..Path::default() };
    let contact = path(&[([20.0, 15.0], [20.0, 17.0]), ([18.0, 17.0], [20.0, 22.0]), ([20.0, 22.0], [20.0, 25.0]), ([16.4, 20.0], [19.2, 20.0])]);
    let square = path(&[([7.0, 18.5], [10.0, 18.5]), ([10.0, 18.5], [10.0, 21.5]), ([10.0, 21.5], [7.0, 21.5]), ([7.0, 21.5], [7.0, 18.5])]);
    let mut page = Page { width: 420.0, height: 297.0, paths: vec![contact, square], ..Page::default() };
    let mut d = Drawing { groups: vec![group([16.4, 15.0, 20.0, 25.0], vec![pin([20.0, 15.0], 0), pin([20.0, 25.0], 1)])], wiring, ..Drawing::default() };
    change(&mut page, &mut d);
    leave_drives(&page, &mut d);
    assert!(d.wiring.nets[0].real && d.wiring.nets[1].real);
    assert_eq!(d.wiring.wires[2].graphic, !d.wiring.nets[2].real);
    d.wiring.nets[2].real
}

#[test]
fn the_axis_of_a_drive_by_hand_is_no_conductor() {
    assert!(!driven(|_, _| {}));
    // Without the bar, and with the square drawn at once.
    assert!(!driven(|_, d| d.wiring.nets[2].wires.truncate(1)));
    assert!(!driven(|page, _| page.paths[1].segments = vec![Segment::Rect([7.0, 18.5], [10.0, 21.5])]));
}

#[test]
fn a_conductor_that_ends_open_beside_a_contact_stays_one() {
    // No square, one beside the line, and one that is open.
    assert!(driven(|page, _| page.paths.truncate(1)));
    assert!(driven(|page, _| page.paths[1].segments = vec![Segment::Rect([7.0, 20.0], [10.0, 23.0])]));
    assert!(driven(|page, _| page.paths[1].segments.truncate(3)));
    // Nothing of the contact goes on in line with it, or the contact lies elsewhere.
    assert!(driven(|page, _| page.paths[0].segments.truncate(3)));
    assert!(driven(|_, d| d.groups[0].pins.iter_mut().for_each(|p| p.at[1] += 20.0)));
    // A number, a connection of another symbol, and a conductor from its outer end on.
    assert!(driven(|_, d| d.wiring.wires[2].number = Some("7".into())));
    assert!(driven(|_, d| d.groups.push(group([2.0, 18.0, 4.0, 22.0], vec![pin([4.0, 20.0], 2)]))));
    assert!(driven(|_, d| d.wiring.wires[4].b = [4.0, 60.0]));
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
