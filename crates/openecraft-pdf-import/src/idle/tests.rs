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
    leave_drives(&page, &mut d, tags::Style::Signed);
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

/// Three frames around a drawing of this size with marks between them, a field of the title block below the innermost one
/// and a conductor with a corner in the drawing.
fn form_sheet(r: Rect, width: f64, height: f64) -> Page {
    let path = |lines: &[(Point, Point)]| Path { segments: lines.iter().map(|l| Segment::Line(l.0, l.1)).collect(), stroke: Some(crate::page::Stroke { color: Default::default(), width: 0.25, dash: Vec::new() }), ..Path::default() };
    let inner = [r[0] + 5.0, r[1] + 5.0, r[2] - 5.0, r[3] - 12.0];
    let mut paths = vec![path(&[([r[0], r[1]], [r[2], r[1]]), ([r[2], r[1]], [r[2], r[3]]), ([r[2], r[3]], [r[0], r[3]]), ([r[0], r[3]], [r[0], r[1]])])];
    // The inner one in lines that reach the outer one below.
    paths.extend([([inner[0], inner[1]], [inner[2], inner[1]]), ([inner[0], inner[3]], [inner[2], inner[3]]), ([inner[0], inner[1]], [inner[0], r[3]]), ([inner[2], inner[1]], [inner[2], r[3]])].iter().map(|l| path(&[*l])));
    paths.extend([path(&[([60.0, r[1]], [60.0, inner[1]])]), path(&[([60.0, inner[3]], [60.0, r[3]])]), path(&[([60.0, r[3] - 6.0], [inner[2], r[3] - 6.0])])]);
    paths.push(path(&[([50.0, inner[1] + 20.0], [90.0, inner[1] + 20.0]), ([90.0, inner[1] + 20.0], [90.0, inner[1] + 60.0])]));
    Page { width, height, paths, ..Page::default() }
}

fn apart(mut page: Page) -> Vec<bool> {
    leave_form(&mut page);
    page.paths.iter().map(|p| p.role == Role::Apart).collect()
}

#[test]
fn the_lines_of_the_form_around_the_drawing_conduct_nothing() {
    let all_but_last = [[true; 8].as_slice(), &[false]].concat();
    assert_eq!(apart(form_sheet([5.0, 5.0, 415.0, 292.0], 420.0, 297.0)), all_but_last);
    // The upper half of an upright sheet.
    assert_eq!(apart(form_sheet([5.0, 5.0, 205.0, 140.0], 210.0, 297.0)), all_but_last);
}

#[test]
fn a_line_that_is_none_of_the_form_stays() {
    // The mark ends open between the frames, as the line at the connection of a device that fills the sheet.
    let mut open = form_sheet([5.0, 5.0, 415.0, 292.0], 420.0, 297.0);
    open.paths[5].segments = vec![Segment::Line([60.0, 10.0], [60.0, 7.0])];
    assert_eq!(apart(open)[4..7], [true, false, true]);
    // A line of the drawing from one side of the frame to the other one.
    let mut across = form_sheet([5.0, 5.0, 415.0, 292.0], 420.0, 297.0);
    across.paths[8].segments = vec![Segment::Line([10.0, 30.0], [410.0, 30.0])];
    assert!(!apart(across)[8]);
    // Something lies beyond the frame of a part of the sheet, or the page is a small picture.
    let mut more = form_sheet([5.0, 5.0, 205.0, 140.0], 210.0, 297.0);
    more.paths[8].segments = vec![Segment::Line([50.0, 200.0], [90.0, 200.0])];
    assert!(apart(more).iter().all(|a| !a));
    assert!(apart(form_sheet([5.0, 5.0, 150.0, 115.0], 155.0, 120.0)).iter().all(|a| !a));
}

#[test]
fn a_line_that_only_looks_a_little_like_the_axis_of_a_drive_stays_a_conductor() {
    let line = |a: Point, b: Point| Segment::Line(a, b);
    let square = |x: f64, y: f64, wide: f64, high: f64| move |page: &mut Page, _: &mut Drawing| page.paths[1].segments = vec![Segment::Rect([x, y], [x + wide, y + high])];
    // Two texts of which one may be its number.
    assert!(driven(|_, d| d.wiring.unnumbered.push((2, vec!["7".into(), "8".into()]))));
    // The square wider, higher, with a gap, with a round side, reaching over the outer and over the inner end of the line.
    assert!(!driven(square(6.0, 18.5, 5.0, 3.0)));
    assert!(driven(square(5.0, 18.5, 7.0, 3.0)) && driven(square(7.0, 16.5, 3.0, 7.0)));
    assert!(driven(|page, _| page.paths[1].segments[3] = line([7.0, 21.5], [7.0, 20.5])));
    assert!(driven(|page, _| page.paths[1].segments[1] = Segment::Arc { c: [10.0, 20.0], a: [10.0, 18.5], b: [10.0, 21.5], r: 1.5, start: -90.0, end: 90.0 }));
    assert!(driven(|page, _| page.paths[1].segments = vec![line([7.0, 18.5], [10.0, 19.0]), line([10.0, 19.0], [10.0, 21.5]), line([10.0, 21.5], [7.0, 21.0]), line([7.0, 21.0], [7.0, 18.5])]));
    assert!(driven(square(3.0, 18.5, 3.0, 3.0)) && driven(square(13.0, 18.5, 3.0, 3.0)));
    // At its outer end a slanted line, and one that leads on from elsewhere.
    assert!(driven(|_, d| d.wiring.wires[4].b = [2.0, 22.0]));
    assert!(driven(|_, d| (d.wiring.wires[4].a, d.wiring.wires[4].b) = ([12.0, 20.0], [12.0, 23.0])));
}

#[test]
fn a_dash_that_does_not_lead_to_a_contact_in_line_with_it_makes_no_drive() {
    let dash = |a: Point, b: Point| move |page: &mut Page, _: &mut Drawing| page.paths[0].segments[3] = Segment::Line(a, b);
    assert!(!driven(dash([19.2, 20.0], [16.4, 20.0])));
    // It leans to one side at either end, begins too far away, and goes on past the contact.
    assert!(driven(dash([16.4, 20.5], [19.2, 20.0])) && driven(dash([16.4, 20.0], [19.2, 20.5])));
    assert!(driven(dash([18.0, 20.0], [19.2, 20.0])));
    assert!(driven(dash([16.4, 20.0], [22.0, 20.0])));
    // The connections are not above each other, and the symbol is around the outer end.
    assert!(driven(|_, d| d.groups[0].pins[1].at[0] = 24.0));
    assert!(driven(|_, d| d.groups[0].frame[0] = 2.0));
    // The same from the other end of the line.
    assert!(!driven(|_, d| { let w = &mut d.wiring.wires[2]; std::mem::swap(&mut w.a, &mut w.b); }));
}

/// A breaker from x = 20 to 30 with two connections above and below and the trips at y = 26 and 28, and a line at x = 15 from
/// y = 19 on, through the square of a drive, with a line to each trip. Whether it stays a conductor when that is changed, and
/// how many connections the breaker has then.
fn tripped(change: impl Fn(&mut Page, &mut Drawing)) -> (bool, usize) {
    let wire = |a: Point, b: Point| Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let net = |wires: Vec<usize>| Net { wires, ends: Vec::new(), real: true };
    let wiring = Wiring {
        wires: vec![wire([25.0, 5.0], [25.0, 20.0]), wire([25.0, 35.0], [25.0, 50.0]), wire([15.0, 19.0], [15.0, 26.0]), wire([15.0, 26.0], [15.0, 28.0]), wire([15.0, 26.0], [20.0, 26.0]), wire([15.0, 28.0], [20.0, 28.0])],
        nets: vec![net(vec![0]), net(vec![1]), net(vec![2, 3, 4, 5])],
        net_of: vec![0, 1, 2, 2, 2, 2],
        ..Wiring::default()
    };
    let square = Path { segments: vec![Segment::Rect([13.5, 20.0], [16.5, 23.0])], ..Path::default() };
    let mut page = Page { width: 420.0, height: 297.0, paths: vec![square], ..Page::default() };
    let pins = vec![pin([25.0, 20.0], 0), pin([20.0, 26.0], 4), pin([20.0, 28.0], 5), pin([25.0, 35.0], 1)];
    let mut d = Drawing { groups: vec![group([20.0, 20.0, 30.0, 35.0], pins)], wiring, ..Drawing::default() };
    change(&mut page, &mut d);
    leave_drives(&page, &mut d, tags::Style::Signed);
    assert!(d.wiring.nets[0].real && d.wiring.nets[1].real);
    assert!(d.wiring.nets[2].wires.iter().all(|k| d.wiring.wires[*k].graphic != d.wiring.nets[2].real));
    (d.wiring.nets[2].real, d.groups[0].pins.len())
}

#[test]
fn the_line_from_a_drive_to_the_trips_of_its_breaker_is_no_conductor() {
    assert_eq!(tripped(|_, _| {}), (false, 2));
    // The line to the upper trip is none already.
    let apart = |_: &mut Page, d: &mut Drawing| {
        d.wiring.nets[2].wires = vec![2, 3, 5];
        d.wiring.nets.push(Net { wires: vec![4], ends: Vec::new(), real: false });
        (d.wiring.net_of[4], d.wiring.wires[4].graphic) = (3, true);
    };
    assert_eq!(tripped(apart), (false, 2));
    let stays = (true, 4);
    // No square, one beside the line, and one far from its open end.
    assert_eq!(tripped(|page, _| page.paths.clear()), stays);
    assert_eq!(tripped(|page, _| page.paths[0].segments = vec![Segment::Rect([14.5, 20.0], [17.5, 23.0])]), stays);
    assert_eq!(tripped(|page, _| page.paths[0].segments = vec![Segment::Rect([13.5, 22.0], [16.5, 25.0])]), stays);
    // A number on it, another device at it, and a conductor to somewhere else.
    assert_eq!(tripped(|_, d| d.wiring.wires[2].number = Some("7".into())), stays);
    assert_eq!(tripped(|_, d| d.groups.push(group([13.0, 10.0, 17.0, 19.0], vec![pin([15.0, 19.0], 2)]))), stays);
    assert_eq!(tripped(|_, d| d.wiring.wires[5].b = [12.0, 28.0]), stays);
    // The breaker farther away from the line.
    let farther = |_: &mut Page, d: &mut Drawing| {
        d.groups[0].frame[0] = 24.0;
        for (k, y) in [(4, 26.0), (5, 28.0)] {
            (d.wiring.wires[k].b, d.groups[0].pins[k - 3].at) = ([24.0, y], [24.0, y]);
        }
    };
    assert_eq!(tripped(farther), stays);
    // A bridge between two connections of a device that has no others.
    assert_eq!(tripped(|_, d| { d.groups[0].pins.pop(); }), (true, 3));
}

#[test]
fn a_line_is_that_of_a_drive_only_with_all_its_parts() {
    // From below, and the trip that has a conductor of its own or is a line elsewhere keeps it.
    let below = |page: &mut Page, d: &mut Drawing| {
        let turn = |p: &mut Point| p[1] = 55.0 - p[1];
        d.wiring.wires.iter_mut().for_each(|l| { turn(&mut l.a); turn(&mut l.b); });
        d.groups[0].pins.iter_mut().for_each(|p| turn(&mut p.at));
        page.paths[0].segments = vec![Segment::Rect([13.5, 32.0], [16.5, 35.0])];
    };
    assert_eq!(tripped(below), (false, 2));
    let own = |_: &mut Page, d: &mut Drawing| {
        d.wiring.nets[2].wires = vec![2, 3, 5];
        d.wiring.nets.push(Net { wires: vec![4], ends: Vec::new(), real: true });
        d.wiring.net_of[4] = 3;
    };
    assert_eq!(tripped(own), (false, 3));
    let elsewhere = |_: &mut Page, d: &mut Drawing| {
        let l = Wire { a: [30.0, 25.0], b: [35.0, 25.0], graphic: true, ..d.wiring.wires[4].clone() };
        d.wiring.wires.push(l);
        d.wiring.nets.push(Net { wires: vec![6], ends: Vec::new(), real: false });
        d.wiring.net_of.push(3);
        d.groups[0].pins.push(pin([30.0, 25.0], 6));
    };
    assert_eq!(tripped(elsewhere), (false, 3));
    let stays = (true, 4);
    // A slanted line to a trip, and trips that are not above each other.
    assert_eq!(tripped(|_, d| d.wiring.wires[4].a = [15.0, 27.0]), stays);
    assert_eq!(tripped(|_, d| (d.wiring.wires[5].b, d.groups[0].pins[2].at) = ([20.5, 28.0], [20.5, 28.0])), stays);
    // It goes on as an arrow with a reference.
    assert_eq!(tripped(|_, d| d.interruptions.push(crate::symbols::Interruption { at: [15.0, 19.0], target: "/2.5".into(), more: Vec::new(), name: None, net: 2, leaves: true, path: 0, texts: Vec::new() })), stays);
    // The lower trip is that of a second breaker.
    let two = |_: &mut Page, d: &mut Drawing| {
        let p = std::mem::replace(&mut d.groups[0].pins[2], Pin { at: [30.0, 30.0], wire: None, dir: None });
        d.groups.push(group([20.0, 27.0, 30.0, 35.0], vec![p]));
    };
    assert_eq!(tripped(two), stays);
    // It ends at a connection of the device in line with it.
    let straight = |_: &mut Page, d: &mut Drawing| {
        d.wiring.nets[2].wires = vec![2, 3];
        d.groups[0].frame = [13.0, 28.0, 30.0, 35.0];
        d.groups[0].pins.remove(1);
        d.groups[0].pins[1] = pin([15.0, 28.0], 3);
    };
    assert_eq!(tripped(straight), (true, 3));
}

#[test]
fn only_open_lines_of_the_drawing_are_those_of_a_form() {
    let sheet = || form_sheet([5.0, 5.0, 415.0, 292.0], 420.0, 297.0);
    let mark = |change: fn(&mut Path)| {
        let mut page = sheet();
        change(&mut page.paths[5]);
        leave_form(&mut page);
        page.paths[5].role == Role::Apart
    };
    assert!(mark(|_| {}));
    assert!(!mark(|p| p.fill = Some([0; 3])) && !mark(|p| p.stroke = None) && !mark(|p| p.role = Role::Conductor));
    // A slanted line, and one that ends at the frame with one end only.
    assert!(!mark(|p| p.segments = vec![Segment::Line([60.0, 5.0], [63.0, 10.0])]));
    assert!(!mark(|p| p.segments = vec![Segment::Line([60.0, 7.0], [60.0, 10.0])]));
}

#[test]
fn a_large_box_far_within_the_frame_is_a_device() {
    let with = |by: f64| {
        let mut page = form_sheet([5.0, 5.0, 415.0, 292.0], 420.0, 297.0);
        page.paths.truncate(3);
        page.paths[0].segments = vec![Segment::Rect([5.0, 5.0], [415.0, 292.0])];
        page.paths[1].segments = vec![Segment::Rect([5.0 + by, 5.0 + by], [415.0 - by, 292.0 - by])];
        // From one to the other.
        page.paths[2].segments = vec![Segment::Line([60.0, 5.0], [60.0, 5.0 + by])];
        apart(page)
    };
    assert_eq!(with(5.0), [true; 3]);
    assert_eq!(with(18.0), [true, false, false]);
}

#[test]
fn conductors_that_never_meet_keep_the_width_they_share_with_the_form() {
    let mut page = form_sheet([5.0, 5.0, 415.0, 292.0], 420.0, 297.0);
    let pen = page.paths[0].stroke.clone();
    let conductor = page.paths.len() - 1;
    page.paths[conductor].segments = vec![Segment::Line([50.0, 30.0], [90.0, 30.0])];
    // The circles of terminals at its ends.
    page.paths.extend([49.0, 91.0].map(|x| Path { segments: vec![Segment::Circle { c: [x, 30.0], r: 1.0 }], stroke: pen.clone(), ..Path::default() }));
    for (z, p) in page.paths.iter_mut().enumerate() {
        p.z = 50 * z;
    }
    leave_form(&mut page);
    let w = crate::symbols::recognise(&page).wiring;
    let real: Vec<(Point, Point)> = w.wires.iter().enumerate().filter(|(k, _)| w.nets[w.net_of[*k]].real).map(|(_, l)| (l.a, l.b)).collect();
    assert_eq!(real, [([50.0, 30.0], [90.0, 30.0])]);
}

#[test]
fn the_supply_contact_through_a_module_is_no_conductor() {
    // The body of a module from x = 22 to 28, the line of its contact from a knife at 20 to a socket at 30.
    let sheet = |body: bool, socket: bool| {
        let stroke = Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: Vec::new() });
        let mut all = vec![vec![Segment::Line([20.0, 20.0], [30.0, 20.0])], vec![Segment::Rect([19.0, 19.85], [20.0, 20.15])]];
        if socket {
            all.push(vec![Segment::Arc { c: [30.4, 20.0], a: [30.4, 20.4], b: [30.4, 19.6], r: 0.4, start: 90.0, end: 270.0 }]);
        }
        if body {
            all.push(vec![Segment::Rect([22.0, 10.0], [28.0, 30.0])]);
        }
        let paths = all.into_iter().enumerate().map(|(z, segments)| Path { segments, stroke: stroke.clone(), z, ..Path::default() }).collect();
        let mut page = Page { width: 200.0, height: 100.0, paths, ..Page::default() };
        leave_supply_contacts(&mut page);
        page.paths[0].role == Role::Apart
    };
    assert!(sheet(true, true));
    // A conductor between two parts of plugs, and a line through a body that ends open.
    assert!(!sheet(false, true) && !sheet(true, false));
}

/// What is left of the connections of two symbols with a line between them from `a` to `b`, drawn with these paths.
fn between(a: Point, b: Point, dashed: bool, symbols: [(Rect, Vec<usize>, Vec<Point>); 2], paths: Vec<Path>) -> [usize; 2] {
    let wire = Wire { a, b, width: Default::default(), color: Default::default(), dashed, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false };
    let wiring = Wiring { wires: vec![wire], nets: vec![Net { wires: vec![0], ends: Vec::new(), real: true }], net_of: vec![0], ..Wiring::default() };
    let page = Page { width: 420.0, height: 297.0, paths, ..Page::default() };
    let groups = symbols.map(|(frame, paths, pins)| {
        let pins = pins.into_iter().map(|at| Pin { at, wire: (at == a || at == b).then_some(0), dir: None }).collect();
        Group { frame, paths, pins, ..Group::default() }
    });
    let mut d = Drawing { groups: groups.to_vec(), wiring, ..Drawing::default() };
    leave_drives(&page, &mut d, tags::Style::Signed);
    let left = [0, 1].map(|g| d.groups[g].pins.len());
    assert_eq!(d.wiring.nets[0].real, d.groups.iter().any(|g| g.pins.iter().any(|p| p.wire.is_some())));
    left
}

#[test]
fn the_line_from_a_trip_to_the_core_of_its_breaker_is_no_conductor() {
    // The breaker from (20, 20) to (40, 50) with two poles, the core ends at (35, 40), the trip stands at x = 45.
    let left = |r: f64, side: f64, poles: usize| {
        let arc = Segment::Arc { c: [33.0, 40.0], a: [33.0, 38.0], b: [33.0, 42.0], r, start: -90.0, end: 90.0 };
        let paths = vec![Path { segments: vec![arc], ..Path::default() }, Path { segments: vec![Segment::Rect([45.0, 38.5], [45.0 + side, 41.5])], ..Path::default() }];
        let mut pins = vec![[25.0, 20.0], [30.0, 20.0], [25.0, 50.0], [30.0, 50.0]];
        pins.truncate(poles);
        pins.push([35.0, 40.0]);
        between([35.0, 40.0], [45.0, 40.0], false, [([20.0, 20.0, 40.0, 50.0], vec![0], pins), ([45.0, 38.5, 45.0 + side, 41.5], vec![1], vec![[45.0, 40.0]])], paths)
    };
    assert_eq!(left(2.0, 3.0, 4), [4, 0]);
    // No half circle there, a large device instead of the trip, and something else than a breaker.
    assert_eq!((left(1.0, 3.0, 4), left(2.0, 12.0, 4), left(2.0, 3.0, 2)), ([5, 1], [5, 1], [3, 1]));
}

#[test]
fn the_dashed_line_between_the_coils_of_a_valve_is_no_conductor() {
    let left = |dashed: bool, middle: f64, lower: f64| {
        let l = |a: Point, b: Point| Segment::Line(a, b);
        let (x0, x1) = (middle - 1.5, middle + 1.5);
        let sign = Path { segments: vec![l([x0, 27.0], [x1, 27.0]), l([x1, 27.0], [x0, 33.0]), l([x0, 33.0], [x1, 33.0]), l([x1, 33.0], [x0, 27.0])], ..Path::default() };
        let coil = |x: f64, at: f64| ([x, 24.0, x + 8.0, 36.0], vec![], vec![[x + 4.0, 24.0], [at, 30.0], [x + 4.0, lower]]);
        between([28.0, 30.0], [42.0, 30.0], dashed, [coil(20.0, 28.0), coil(42.0, 42.0)], vec![sign])
    };
    assert_eq!(left(true, 35.0, 36.0), [2, 2]);
    // A conductor, a line without the sign of a valve on it, and symbols with both connections on one side.
    assert_eq!((left(false, 35.0, 36.0), left(true, 60.0, 36.0), left(true, 35.0, 25.0)), ([3, 3], [3, 3], [3, 3]));
}

/// A breaker from x = 20 to 40 with three poles that stand on its trips, and the square of a drive at x = 15 with dashes down
/// to y = 32 and from there to the trips. The connections of the breaker, and whether the poles are parts of it.
fn dashed(change: impl Fn(&mut Page, &mut Drawing)) -> (usize, usize) {
    let solid = |lines: &[(Point, Point)]| Path { segments: lines.iter().map(|l| Segment::Line(l.0, l.1)).collect(), stroke: Some(crate::page::Stroke { color: [0; 3], width: 0.25, dash: Vec::new() }), ..Path::default() };
    let wire = |a: Point, b: Point, graphic: bool| Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic };
    let mut paths = vec![solid(&[([13.5, 20.0], [16.5, 20.0]), ([16.5, 20.0], [16.5, 23.0]), ([16.5, 23.0], [13.5, 23.0]), ([13.5, 23.0], [13.5, 20.0])])];
    // The line through the square, its dashes and those to the trips.
    paths.extend([([15.0, 19.0], [15.0, 24.0]), ([15.0, 25.0], [15.0, 27.0]), ([15.0, 28.0], [15.0, 32.0]), ([15.0, 29.0], [16.0, 29.0]), ([17.0, 29.0], [20.0, 29.0]), ([15.0, 32.0], [16.0, 32.0]), ([17.0, 32.0], [20.0, 32.0])].map(|l| solid(&[l])));
    let mut wires = vec![wire([17.0, 29.0], [20.0, 29.0], true), wire([17.0, 32.0], [20.0, 32.0], false)];
    let (mut groups, mut pins) = (Vec::new(), vec![pin([20.0, 29.0], 0), pin([20.0, 32.0], 1)]);
    for x in [25.0, 30.0, 35.0] {
        pins.push(pin([x, 35.0], wires.len()));
        wires.push(wire([x, 35.0], [x, 50.0], false));
        groups.push(Group { frame: [x - 2.0, 20.0, x, 26.0], paths: vec![paths.len()], pins: vec![pin([x, 20.0], wires.len())], ..Group::default() });
        wires.push(wire([x, 5.0], [x, 20.0], false));
        paths.push(solid(&[([x, 20.0], [x, 21.0]), ([x - 2.0, 21.0], [x, 26.0])]));
    }
    groups.push(Group { frame: [20.0, 26.0, 40.0, 35.0], paths: vec![paths.len()], pins, ..Group::default() });
    paths.push(solid(&[([20.0, 27.0], [40.0, 27.0]), ([20.0, 34.0], [40.0, 34.0])]));
    let nets = wires.iter().enumerate().map(|(k, l)| Net { wires: vec![k], ends: Vec::new(), real: !l.graphic }).collect();
    let wiring = Wiring { net_of: (0..wires.len()).collect(), wires, nets, ..Wiring::default() };
    let mut page = Page { width: 420.0, height: 297.0, paths, ..Page::default() };
    let mut d = Drawing { groups, wiring, ..Drawing::default() };
    change(&mut page, &mut d);
    leave_drives(&page, &mut d, tags::Style::Signed);
    (d.groups[3].pins.len(), d.groups[..3].iter().filter(|g| g.pins.is_empty()).count())
}

#[test]
fn a_breaker_with_a_drive_of_dashes_is_one_symbol() {
    assert_eq!(dashed(|_, _| {}), (6, 3));
    // No line through the square, one far longer than wide, and dashes that end before the trips.
    assert_eq!(dashed(|page, _| page.paths[1].segments = vec![Segment::Line([15.0, 23.0], [15.0, 24.0])]), (8, 3));
    assert_eq!(dashed(|page, _| page.paths[0].segments = vec![Segment::Rect([14.0, 19.0], [16.0, 23.0])]), (8, 3));
    assert_eq!(dashed(|page, _| page.paths[7].segments.clear()), (7, 3));
    // A number at a line to them, and a device at it.
    assert_eq!(dashed(|_, d| d.wiring.wires[1].number = Some("7".into())), (7, 3));
    assert_eq!(dashed(|_, d| d.wiring.wires[1].a = [10.0, 40.0]), (7, 3));
    // Numbers at them, as at the connections of a card.
    assert_eq!(dashed(|page, _| page.texts.push(Text { text: "2".into(), at: [20.5, 31.8], width: 1.0, size: 2.0, ..Text::default() })), (8, 3));
}

#[test]
fn a_single_contact_or_one_on_a_conductor_is_no_part_of_the_device_below_it() {
    // The others with a connection below, as contacts of their own.
    let whole = |d: &mut Drawing, k: usize| {
        let p = d.groups[k].pins[0].clone();
        d.groups[k].pins.push(Pin { at: [p.at[0], 26.0], ..p });
    };
    assert_eq!(dashed(|_, d| { whole(d, 0); whole(d, 1); }).1, 0);
    assert_eq!(dashed(|_, d| whole(d, 0)).1, 2);
    // No connection of the device below the contacts, and a conductor at their feet.
    assert_eq!(dashed(|_, d| d.groups[3].pins.iter_mut().skip(2).for_each(|p| p.at[0] += 1.0)).1, 0);
    assert_eq!(dashed(|_, d| d.wiring.wires[2].a = [25.0, 26.0]).1, 2);
}
