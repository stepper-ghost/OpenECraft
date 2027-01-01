use super::*;
use openecraft_core::netlist::Netlist;
use openecraft_core::macros::Macro;
use openecraft_import::model::{Graphic, Page as Sheet, Pin, Placement, Shape, Wire};
use openecraft_core::macro_boxes;
use openecraft_core::macros::MacroLibrary;

/// Branches of a breaker, a contactor and a motor below a rail, at `x`, the contactor at `y`.
fn plan(branches: &[(f64, f64)]) -> (Project, Source) {
    let mut src = Source::default();
    for (key, radius) in [("a.breaker", 1.0), ("a.contactor", 2.0), ("a.motor", 3.0)] {
        let pins = vec![Pin { name: "1".into(), at: (0.0, 0.0), ..Pin::default() }, Pin { name: "2".into(), at: (0.0, 10.0), ..Pin::default() }];
        let graphics = vec![Graphic::Circle { center: (0.0, 5.0), radius, filled: false, color: None }];
        src.definitions.insert(key.into(), Definition { key: key.into(), name: key.into(), pins, graphics, ..Definition::default() });
    }
    let mut page = Sheet::default();
    let wire = |id: String, a: (f64, f64), b: (f64, f64)| Wire { id, points: vec![a, b], ..Wire::default() };
    for (k, &(x, y)) in branches.iter().enumerate() {
        for (key, letter, y) in [("a.breaker", "Q", 60.0), ("a.contactor", "K", y), ("a.motor", "M", 180.0)] {
            page.placements.push(Placement { id: format!("{letter}{k}"), definition: key.into(), at: (x, y), tag: format!("-{letter}{}", k + 1), ..Placement::default() });
        }
        page.wires.extend([wire(format!("r{k}"), (x, 40.0), (x, 60.0)), wire(format!("a{k}"), (x, 70.0), (x, y)), wire(format!("b{k}"), (x, y + 10.0), (x, 180.0))]);
        page.junctions.push((x, 40.0));
    }
    let (first, last) = (branches[0].0, branches[branches.len() - 1].0);
    page.wires.push(wire("rail".into(), (first, 40.0), (last, 40.0)));
    src.pages.push(page);
    (openecraft_import::output::project(&src).unwrap().0, src)
}

/// The macros of several devices, and those of one.
fn kept(prj: &Project) -> (Vec<&Macro>, Vec<&Macro>) {
    prj.component_classes.iter().map(|m| &**m).partition(|m| m.clip.symbols.iter().map(|s| &s.tag).collect::<BTreeSet<_>>().len() > 1)
}

#[test]
fn branches_drawn_alike_are_one_macro() {
    let (mut prj, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0), (200.0, 130.0)]);
    // One without a name is counted but not taken.
    prj.pages[0].symbols[0].set_tag(String::new());
    let (was, nets) = (prj.pages.clone(), Netlist::build(&prj, true).nets.len());
    // The breaker is a macro too: the motor has an open connection, a contactor of two connections is a contact.
    assert_eq!(keep(&mut prj, &src), 2);
    let (several, single) = kept(&prj);
    assert_eq!((several.len(), single[0].description.as_str()), (1, "Q ×3"));
    let m = several[0];
    assert!(m.name.starts_with("PDF Q-K-M "), "{}", m.name);
    assert_eq!((m.clip.symbols.len(), m.clip.wires.len(), m.description.as_str()), (3, 2, "Q-K-M ×4"));
    assert_eq!(m.clip.symbol_defs.len(), 3);
    // The plan stays as it is.
    assert!(prj.pages == was && Netlist::build(&prj, true).nets.len() == nets);
}

#[test]
fn a_kept_macro_is_placed_without_a_library() {
    let (mut prj, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    keep(&mut prj, &src);
    // Also after it was stored.
    let mut prj: Project = serde_json::from_str(&serde_json::to_string(&prj).unwrap()).unwrap();
    let name = prj.component_classes[0].name.clone();
    let m = openecraft_core::macros::find(&prj, &MacroLibrary::default(), &name).unwrap().clone();
    let ids = macro_boxes::place(&mut prj, 0, &m, &BTreeMap::new(), openecraft_core::geom::p(300.0, 60.0)).unwrap();
    let tags: BTreeSet<&str> = prj.pages[0].symbols.iter().filter(|s| ids.contains(&s.id)).map(|s| s.tag.as_str()).collect();
    assert_eq!(tags.len(), 3);
    assert!(prj.pages[0].symbols.iter().filter(|s| !ids.contains(&s.id)).all(|s| !tags.contains(s.tag.as_str())), "{tags:?}");
}

#[test]
fn what_is_drawn_once_or_has_no_names_is_no_macro() {
    let (mut other, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    for (k, key) in [(1, 0), (3, 2)] {
        other.pages[0].symbols[k].sym = other.pages[0].symbols[key].sym.clone();
    }
    keep(&mut other, &src);
    assert!(kept(&other).0.is_empty());
    let (mut nameless, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    for s in nameless.pages[0].symbols.iter_mut().step_by(3) {
        s.set_tag(String::new());
    }
    assert_eq!(keep(&mut nameless, &src), 0);
}

#[test]
fn a_device_is_a_macro_when_all_of_it_is_known() {
    let with = |lines: &[[(f64, f64); 2]]| {
        let (_, mut src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
        src.pages[0].shapes = lines.iter().map(|l| Shape { kind: "Line".into(), points: l.to_vec(), width: 0.25, ..Shape::default() }).collect();
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        let (several, single) = kept(&prj);
        let told = |l: Vec<&Macro>| l.iter().map(|m| (m.description.clone(), m.clip.shapes.len())).collect::<Vec<_>>();
        (told(several), told(single))
    };
    let of = |text: &str, shapes: usize| (text.to_string(), shapes);
    assert_eq!(with(&[]), (vec![of("Q-K-M ×3", 0)], vec![of("Q ×3", 0)]));
    // A handle at the first breaker is a part of it, and makes it another drawing.
    assert_eq!(with(&[[(61.0, 65.0), (64.0, 65.0)]]).1, [of("Q ×1", 1), of("Q ×2", 0)]);
    // A line that leads away says that it is not all there, and so does the contact of a pole beside it.
    let unclear = (vec![of("Q-K-M ×2", 0)], vec![of("Q ×2", 0)]);
    assert_eq!(with(&[[(61.0, 65.0), (90.0, 65.0)]]), unclear);
    assert_eq!(with(&[[(66.0, 70.0), (66.0, 67.0)], [(66.0, 67.0), (64.0, 63.0)]]), unclear);
}

/// A box with three connections at its upper edge, each with a conductor, and these names at its lower one.
fn boxed(names: &[&str]) -> usize {
    let pins = (0..3).map(|k| Pin { name: format!("{}", k + 1), at: (10.0 * k as f64, 0.0), ..Pin::default() }).collect();
    let graphics = vec![Graphic::Path { points: vec![(-5.0, 0.0), (35.0, 0.0), (35.0, 20.0), (-5.0, 20.0)], closed: true, filled: false, dashed: false, width: 0.25, color: None }];
    let mut src = Source::default();
    src.definitions.insert("a.box".into(), Definition { key: "a.box".into(), name: "a.box".into(), pins, graphics, ..Definition::default() });
    let mut page = Sheet::default();
    page.placements.push(Placement { id: "u".into(), definition: "a.box".into(), at: (100.0, 60.0), tag: "-U1".into(), ..Placement::default() });
    page.wires = (0..3).map(|k| 100.0 + 10.0 * k as f64).map(|x| Wire { id: format!("w{x}"), points: vec![(x, 40.0), (x, 60.0)], ..Wire::default() }).collect();
    page.texts = names.iter().enumerate().map(|(k, n)| openecraft_import::model::Text { at: (100.0 + 10.0 * k as f64, 78.5), text: n.to_string(), size: 2.5, ..Default::default() }).collect();
    src.pages.push(page);
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src)
}

#[test]
fn a_box_with_names_no_conductor_leads_to_is_no_macro() {
    assert_eq!(boxed(&[]), 1);
    // One may be a rating, and a name of its own twice is none more.
    assert_eq!(boxed(&["16", "1"]), 1);
    assert_eq!(boxed(&["13", "14"]), 0);
    assert_eq!(boxed(&["LI1", "R1A"]), 0);
}

/// The page, place, tag and names of a pole.
type Pole<'a> = (usize, (f64, f64), &'a str, [&'a str; 2]);

/// The macros of symbols with two connections, level or upright.
fn poles(level: bool, function: openecraft_import::model::Function, all: &[Pole]) -> usize {
    let along = |by: f64| if level { (by, 0.0) } else { (0.0, by) };
    let mut src = Source::default();
    let pins = vec![Pin { at: (0.0, 0.0), ..Pin::default() }, Pin { at: along(10.0), ..Pin::default() }];
    let graphics = vec![Graphic::Circle { center: along(5.0), radius: 1.0, filled: false, color: None }];
    src.definitions.insert("a.pole".into(), Definition { key: "a.pole".into(), name: "a.pole".into(), function, pins, graphics, ..Definition::default() });
    src.pages = (0..=all.iter().map(|p| p.0).max().unwrap()).map(|n| Sheet { name: format!("{}", n + 1), ..Sheet::default() }).collect();
    for (k, (page, at, tag, names)) in all.iter().enumerate() {
        let to = |by: f64| (at.0 + along(by).0, at.1 + along(by).1);
        let page = &mut src.pages[*page];
        page.placements.push(Placement { id: format!("p{k}"), definition: "a.pole".into(), at: *at, tag: tag.to_string(), pin_names: names.map(String::from).to_vec(), ..Placement::default() });
        page.wires.extend([(-20.0, 0.0), (10.0, 30.0)].map(|(a, b)| Wire { id: format!("w{k}{a}"), points: vec![to(a), to(b)], ..Wire::default() }));
    }
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src)
}

#[test]
fn a_device_with_a_pole_missing_is_no_macro() {
    use openecraft_core::symbols::ContactKind;
    use openecraft_import::model::Function;
    // Only the first of three poles below each other has the tag.
    let first = (0, (100.0, 60.0), "-Q1", ["1", "2"]);
    assert_eq!(poles(true, Function::Main, &[first]), 1);
    assert_eq!(poles(true, Function::Main, &[first, (0, (100.0, 70.0), "", ["", ""]), (0, (100.0, 80.0), "", ["", ""])]), 0);
    // The third pole is on another sheet.
    let (one, two) = ((0, (100.0, 60.0), "-Q1", ["1", "2"]), (0, (110.0, 60.0), "-Q1", ["3", "4"]));
    let main = Function::Contact(ContactKind::MainNo);
    assert_eq!(poles(false, main, &[one, two]), 1);
    assert_eq!(poles(false, main, &[one, two, (1, (100.0, 60.0), "-Q1", ["5", "6"])]), 0);
}

#[test]
fn devices_of_other_letters_drawn_alike_are_other_macros() {
    let (mut prj, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    prj.pages[0].symbols[0].set_tag("-F9");
    keep(&mut prj, &src);
    assert_eq!(kept(&prj).1.iter().map(|m| m.description.as_str()).collect::<Vec<_>>(), ["F ×1", "Q ×2"]);
}

/// The names of the macros of boxes with a bar at this height, each at a place with a tag.
fn barred(all: &[(f64, (f64, f64), &str)]) -> Vec<String> {
    let mut src = Source::default();
    let mut page = Sheet::default();
    for (k, &(bar, (x, y), tag)) in all.iter().enumerate() {
        let key = format!("a.box{k}");
        let path = |points: Vec<(f64, f64)>, closed| Graphic::Path { points, closed, filled: false, dashed: false, width: 0.25, color: None };
        let graphics = vec![path(vec![(-5.0, 0.0), (5.0, 0.0), (5.0, 10.0), (-5.0, 10.0)], true), path(vec![(-1.0, bar), (1.0, bar)], false)];
        let pins = vec![Pin { name: "1".into(), at: (0.0, 0.0), ..Pin::default() }, Pin { name: "2".into(), at: (0.0, 10.0), ..Pin::default() }];
        src.definitions.insert(key.clone(), Definition { key: key.clone(), name: key.clone(), pins, graphics, ..Definition::default() });
        page.placements.push(Placement { id: key.clone(), definition: key, at: (x, y), tag: tag.into(), ..Placement::default() });
        page.wires.extend([(y - 20.0, y), (y + 10.0, y + 30.0)].map(|(a, b)| Wire { id: format!("w{k}{a}"), points: vec![(x, a), (x, b)], ..Wire::default() }));
    }
    src.pages.push(page);
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src);
    prj.component_classes.iter().map(|m| m.name.clone()).collect()
}

#[test]
fn a_name_stands_for_one_drawing_in_every_plan() {
    let (one, other) = (barred(&[(3.0, (60.0, 60.0), "-Q1")]), barred(&[(3.7, (60.0, 60.0), "-Q1")]));
    assert_eq!((one.len(), other.len()), (1, 1));
    // The bar stands a little lower: another drawing.
    assert_ne!(one, other);
    // Another place and tag: the same.
    assert_eq!(barred(&[(3.0, (131.3, 47.6), "-Q7")]), one);
    // Both in one plan have the names they have alone, whichever comes first.
    let both = |first: f64, second: f64| barred(&[(first, (60.0, 60.0), "-Q1"), (second, (120.0, 60.0), "-Q2")]).into_iter().collect::<BTreeSet<_>>();
    assert_eq!(both(3.0, 3.7), one.iter().chain(&other).cloned().collect());
    assert_eq!(both(3.7, 3.0), both(3.0, 3.7));
}

#[test]
fn an_assembly_drawn_another_way_has_another_name() {
    let name = |branches: &[(f64, f64)]| {
        let (mut prj, src) = plan(branches);
        keep(&mut prj, &src);
        kept(&prj).0.iter().map(|m| m.name.clone()).collect::<Vec<_>>()
    };
    let one = name(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    assert_eq!((one.len(), &name(&[(71.3, 120.0), (131.0, 120.0), (190.6, 120.0)])), (1, &one));
    assert_ne!(name(&[(60.0, 130.0), (100.0, 130.0), (140.0, 130.0)]), one);
}

#[test]
fn an_assembly_keeps_the_handles_of_its_devices_alone() {
    let (_, mut src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    let line = |a: (f64, f64), b: (f64, f64)| Shape { kind: "Line".into(), points: vec![a, b], width: 0.25, ..Shape::default() };
    // A handle at each breaker and each motor, which is no macro of its own, and a line near them that touches nothing.
    src.pages[0].shapes = [60.0, 100.0, 140.0].into_iter().flat_map(|x| [line((x + 1.0, 65.0), (x + 4.0, 65.0)), line((x + 3.0, 185.0), (x + 6.0, 185.0)), line((x + 8.0, 63.0), (x + 8.0, 68.0))]).collect();
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src);
    let (several, _) = kept(&prj);
    assert_eq!(several.len(), 1);
    let mut ends: Vec<f32> = several[0].clip.shapes.iter().map(|s| s.b.x - s.a.x).collect();
    ends.sort_by(f32::total_cmp);
    assert!(ends.len() == 2 && ends.iter().all(|x| (x - 3.0).abs() < 0.01), "{ends:?}");
}

/// A function, a place, a tag and names.
type Upright<'a> = (openecraft_import::model::Function, (f64, f64), &'a str, [&'a str; 2]);

/// The macros of these upright symbols.
fn mixed(all: &[Upright]) -> usize {
    let mut src = Source::default();
    let mut page = Sheet::default();
    for (k, &(function, (x, y), tag, names)) in all.iter().enumerate() {
        let key = format!("a.{function:?}");
        let pins = vec![Pin { at: (0.0, 0.0), ..Pin::default() }, Pin { at: (0.0, 10.0), ..Pin::default() }];
        let graphics = vec![Graphic::Circle { center: (0.0, 5.0), radius: 1.0, filled: false, color: None }];
        src.definitions.insert(key.clone(), Definition { key: key.clone(), name: key.clone(), function, pins, graphics, ..Definition::default() });
        page.placements.push(Placement { id: format!("p{k}"), definition: key, at: (x, y), tag: tag.into(), pin_names: names.map(String::from).to_vec(), ..Placement::default() });
        page.wires.extend([(y - 20.0, y), (y + 10.0, y + 30.0)].map(|(a, b)| Wire { id: format!("w{k}{a}"), points: vec![(x, a), (x, b)], ..Wire::default() }));
    }
    src.pages.push(page);
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src)
}

#[test]
fn a_part_of_a_device_or_a_wrong_name_is_no_macro() {
    use openecraft_core::symbols::ContactKind;
    use openecraft_import::model::Function;
    let (main, aux) = (Function::Contact(ContactKind::MainNo), Function::Contact(ContactKind::No));
    // One main contact alone, and one with an auxiliary contact elsewhere.
    let pole = (main, (100.0, 60.0), "-Q1", ["1", "2"]);
    assert_eq!((mixed(&[pole]), mixed(&[pole, (aux, (200.0, 60.0), "-Q1", ["13", "14"])])), (1, 0));
    // The coil is a macro, two auxiliary contacts beside each other are none.
    let coil = (Function::Coil, (100.0, 60.0), "-K1", ["A1", "A2"]);
    assert_eq!(mixed(&[coil]), 1);
    assert_eq!(mixed(&[coil, (aux, (200.0, 60.0), "-K1", ["13", "14"]), (aux, (210.0, 60.0), "-K1", ["23", "24"])]), 1);
    // Two poles with the same names: one of them is read wrongly.
    let two = |names| mixed(&[pole, (main, (110.0, 60.0), "-Q1", names)]);
    assert_eq!((two(["3", "4"]), two(["1", "2"])), (1, 0));
}

#[test]
fn a_terminal_is_no_macro() {
    use openecraft_import::model::Function;
    let alone = |function, tag| mixed(&[(function, (100.0, 60.0), tag, ["1", "2"])]);
    assert_eq!((alone(Function::Main, "-A1"), alone(Function::Main, "-X1"), alone(Function::Terminal, "-A1")), (1, 0, 0));
    // One without a tag beside a pole does not make the device unclear, a second pole does.
    let pole = Function::Contact(openecraft_core::symbols::ContactKind::MainNo);
    let with = |other| mixed(&[(pole, (100.0, 60.0), "-Q1", ["1", "2"]), (other, (110.0, 60.0), "", ["", ""])]);
    assert_eq!((with(Function::Terminal), with(pole)), (1, 0));
}

/// The macros of a box of this size with a connection above and one below, wired and with these names, and lines of the page.
fn sized(size: (f64, f64), names: [&str; 2], bridged: bool, lines: &[[(f64, f64); 2]]) -> Vec<(Vec<String>, usize)> {
    let pins = [0.0, size.1].iter().map(|y| Pin { at: (0.0, *y), ..Pin::default() }).collect();
    let half = size.0 / 2.0;
    let path = |points: Vec<(f64, f64)>, closed| Graphic::Path { points, closed, filled: false, dashed: false, width: 0.25, color: None };
    let graphics = vec![path(vec![(-half, 0.0), (half, 0.0), (half, size.1), (-half, size.1)], true), path(vec![(-half, 0.0), (half, size.1)], false)];
    let bridges = if bridged { vec![(0, 1)] } else { Vec::new() };
    let mut src = Source::default();
    src.definitions.insert("a.box".into(), Definition { key: "a.box".into(), name: "a.box".into(), pins, graphics, bridges, ..Definition::default() });
    let mut page = Sheet::default();
    page.placements.push(Placement { id: "q".into(), definition: "a.box".into(), at: (200.0, 60.0), tag: "-Q1".into(), pin_names: names.map(String::from).to_vec(), ..Placement::default() });
    page.wires = [(40.0, 60.0), (60.0 + size.1, 80.0 + size.1)].map(|(a, b)| Wire { id: format!("w{a}"), points: vec![(200.0, a), (200.0, b)], ..Wire::default() }).to_vec();
    page.shapes = lines.iter().map(|l| Shape { kind: "Line".into(), points: l.to_vec(), width: 0.25, ..Shape::default() }).collect();
    src.pages.push(page);
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src);
    prj.component_classes.iter().map(|m| (m.clip.symbols[0].pins.clone(), m.clip.shapes.len())).collect()
}

#[test]
fn a_device_is_neither_tiny_nor_a_sheet_nor_a_bridge() {
    let kept = |size, bridged| sized(size, ["1", "2"], bridged, &[]).len();
    assert_eq!(kept((10.0, 10.0), false), 1);
    assert_eq!(kept((10.0, 10.0), true), 0);
    assert_eq!((kept((2.0, 2.0), false), kept((2.0, 4.0), false)), (0, 1));
    assert_eq!((kept((260.0, 180.0), false), kept((240.0, 180.0), false)), (0, 1));
}

#[test]
fn the_tag_read_for_a_connection_is_no_name_of_a_macro() {
    assert_eq!(sized((10.0, 10.0), ["Q1", "2"], false, &[]), [(vec![String::new(), "2".into()], 0)]);
}

#[test]
fn a_line_belongs_to_a_device_when_it_crosses_or_touches_it() {
    let shapes = |line: [(f64, f64); 2]| sized((20.0, 20.0), ["1", "2"], false, &[line]).iter().map(|m| m.1).collect::<Vec<_>>();
    // Over the right side of the box, far from its ends, and between the sides and the slanted line without a touch.
    assert_eq!(shapes([(208.0, 64.0), (213.0, 64.0)]), [1]);
    assert_eq!(shapes([(203.0, 64.0), (205.0, 66.0)]), [0]);
}

#[test]
fn a_contact_image_without_conductors_is_no_part_of_the_device_beside_it() {
    let kept = |image: bool| {
        let (_, mut src) = plan(&[(60.0, 120.0)]);
        if image {
            src.pages[0].placements.push(Placement { id: "i".into(), definition: "a.breaker".into(), at: (70.0, 60.0), tag: "-Q1".into(), pin_names: vec!["13".into(), "14".into()], ..Placement::default() });
        }
        // Another pole, so that the breaker is not one symbol alone.
        src.pages[0].placements.push(Placement { id: "p".into(), definition: "a.breaker".into(), at: (50.0, 60.0), tag: "-Q1".into(), pin_names: vec!["3".into(), "4".into()], ..Placement::default() });
        src.pages[0].wires.extend([(40.0, 60.0), (70.0, 90.0)].map(|(a, b)| Wire { id: format!("p{a}"), points: vec![(50.0, a), (50.0, b)], ..Wire::default() }));
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        prj.component_classes.iter().filter(|m| m.description.starts_with('Q')).map(|m| m.clip.symbols.len()).collect::<Vec<_>>()
    };
    assert_eq!((kept(false), kept(true)), (vec![2], vec![2]));
}

#[test]
fn an_assembly_has_three_devices_at_least() {
    let several = |tag: &str| {
        let (_, mut src) = plan(&[(60.0, 74.0), (100.0, 74.0), (140.0, 74.0)]);
        for (k, p) in src.pages[0].placements.iter_mut().enumerate().filter(|p| p.1.id.starts_with('K')) {
            p.tag = format!("-{tag}{}", k / 3 + 1);
            p.pin_names = vec!["3".into(), "4".into()];
        }
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        kept(&prj).0.len()
    };
    assert_eq!((several("K"), several("Q")), (1, 0));
}

#[test]
fn words_at_the_edge_of_a_box_are_no_connections_of_it() {
    assert_eq!(boxed(&["Drive", "PLC"]), 1);
}

/// The macros of a box of 20 x 20 mm with the tag `-U1`, wired connections at these places and texts.
fn with_texts(pins: &[((f64, f64), &str)], texts: &[((f64, f64), &str)]) -> usize {
    let graphics = vec![Graphic::Path { points: vec![(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)], closed: true, filled: false, dashed: false, width: 0.25, color: None }];
    let mut src = Source::default();
    let mut page = Sheet::default();
    src.definitions.insert("a.box".into(), Definition { key: "a.box".into(), name: "a.box".into(), pins: pins.iter().map(|p| Pin { at: p.0, ..Pin::default() }).collect(), graphics, ..Definition::default() });
    page.placements.push(Placement { id: "u".into(), definition: "a.box".into(), at: (100.0, 60.0), tag: "-U1".into(), pin_names: pins.iter().map(|p| p.1.to_string()).collect(), ..Placement::default() });
    page.wires = pins.iter().enumerate().map(|(k, &((x, y), _))| Wire { id: format!("w{k}"), points: vec![(100.0 + x, 60.0 + y), (100.0 + x, if y > 0.0 { 100.0 } else { 40.0 })], ..Wire::default() }).collect();
    page.texts = texts.iter().map(|((x, y), s)| openecraft_import::model::Text { at: (100.0 + x, 60.0 + y), text: s.to_string(), size: 2.0, ..Default::default() }).collect();
    src.pages.push(page);
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src)
}

#[test]
fn a_box_with_connections_not_read_is_no_macro() {
    let two = [((15.0, 0.0), "21"), ((15.0, 20.0), "22")];
    assert_eq!(with_texts(&two, &[]), 1);
    // A second contact in the box, no conductor leads to it.
    assert_eq!(with_texts(&two, &[((3.0, 3.0), "13"), ((3.0, 18.0), "14")]), 0);
    // The positions of a switch beside its named connection.
    assert_eq!(with_texts(&two, &[((12.5, 3.0), "1"), ((16.5, 3.0), "2")]), 1);
    // Three names in one text at the upper edge; words with one space are a text.
    let below = [((4.0, 20.0), "U2"), ((10.0, 20.0), "V2"), ((16.0, 20.0), "W2")];
    assert_eq!(with_texts(&below, &[((1.0, 3.0), "L1    L2    L3")]), 0);
    assert_eq!(with_texts(&below, &[((1.0, 3.0), "L1 L2 L3")]), 1);
    // Names beside connections that have others.
    assert_eq!(with_texts(&below, &[((5.0, 18.0), "3"), ((11.0, 18.0), "4")]), 0);
    assert_eq!(with_texts(&[below[0], below[1], ((16.0, 20.0), "X1:4")], &[((5.0, 18.0), "3"), ((17.0, 18.0), "4")]), 1);
}

#[test]
fn a_symbol_with_the_tag_of_another_device_in_it_is_no_macro() {
    let two = [((15.0, 0.0), "1"), ((15.0, 20.0), "2")];
    for (text, count) in [("-G1", 0), ("-U1", 1), ("G1 24V", 1)] {
        assert_eq!(with_texts(&two, &[((6.0, 11.0), text)]), count, "{text}");
    }
    // Beside it is the place of any tag.
    assert_eq!(with_texts(&two, &[((25.0, 11.0), "-G1")]), 1);
}

#[test]
fn devices_that_touch_where_no_connection_is_are_no_macros() {
    // Two boxes one above the other with conductors at their sides, `gap` between them.
    let of = |gap: f64, joined: bool| {
        let mut src = Source::default();
        let mut page = Sheet::default();
        for (k, y, tag) in [(0, 60.0, "-Q1"), (1, 80.0 + gap, "-U1")] {
            let line = |points: Vec<(f64, f64)>, closed| Graphic::Path { points, closed, filled: false, dashed: false, width: 0.25, color: None };
            let mut pins: Vec<Pin> = [-5.0, 25.0].iter().map(|x| Pin { at: (*x, 10.0), ..Pin::default() }).collect();
            let middle = (10.0, if k == 0 { 20.0 } else { 0.0 });
            if joined {
                pins.push(Pin { at: middle, ..Pin::default() });
            }
            // A line leads from the upper box down to the lower one.
            let graphics = vec![line(vec![(0.0, 0.0), (20.0, 0.0), (20.0, 15.0), (0.0, 15.0)], true), line(vec![(-5.0, 10.0), (0.0, 10.0)], false), line(vec![(20.0, 10.0), (25.0, 10.0)], false), if k == 0 { line(vec![(10.0, 15.0), middle], false) } else { line(vec![(5.0, 5.0), (15.0, 5.0)], false) }];
            let key = format!("a.{k}");
            page.wires.extend([(95.0, 75.0), (125.0, 145.0)].map(|(a, b)| Wire { id: format!("w{k}{a}"), points: vec![(a, y + 10.0), (b, y + 10.0)], ..Wire::default() }));
            src.definitions.insert(key.clone(), Definition { key: key.clone(), name: key.clone(), pins, graphics, ..Definition::default() });
            page.placements.push(Placement { id: key.clone(), definition: key, at: (100.0, y), tag: tag.into(), ..Placement::default() });
        }
        src.pages.push(page);
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        kept(&prj).1.len()
    };
    assert_eq!(of(0.0, false), 0);
    // Apart, and with a connection of both at the place.
    assert_eq!(of(2.0, false), 2);
    assert_eq!(of(0.0, true), 2);
}

#[test]
fn a_device_drawn_whole_beside_an_overview_is_a_macro() {
    use openecraft_core::symbols::ContactKind;
    use openecraft_import::model::Function;
    // A symbol of an overview and the box with its connections on the next sheet.
    let of = |function: Function, ends: usize, overview: &[&str], names: [&str; 3]| {
        let path = |points: Vec<(f64, f64)>| Graphic::Path { points, closed: true, filled: false, dashed: false, width: 0.25, color: None };
        let mut src = Source::default();
        for (number, count, function, names) in [(0, ends, function, overview), (1, 3, Function::Main, &names[..])] {
            let key = format!("a.{number}");
            let pins = (0..count).map(|k| Pin { at: (10.0 * k as f64, 0.0), ..Pin::default() }).collect();
            src.definitions.insert(key.clone(), Definition { key: key.clone(), name: key.clone(), function, pins, graphics: vec![path(vec![(-5.0, 0.0), (35.0, 0.0), (35.0, 20.0), (-5.0, 20.0)])], ..Definition::default() });
            let placement = Placement { id: key.clone(), definition: key, at: (100.0, 60.0), tag: "-G1".into(), pin_names: names.iter().map(|n| n.to_string()).collect(), auxiliary: number == 1, ..Placement::default() };
            let wires = (0..count).map(|k| 100.0 + 10.0 * k as f64).map(|x| Wire { id: format!("w{number}{x}"), points: vec![(x, 40.0), (x, 60.0)], ..Wire::default() }).collect();
            src.pages.push(Sheet { name: format!("{}", number + 1), placements: vec![placement], wires, ..Sheet::default() });
        }
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        prj.component_classes.iter().map(|m| (m.clip.symbols[0].pins.len(), m.clip.symbols[0].auxiliary)).collect::<Vec<_>>()
    };
    let names = ["L", "N", "PE"];
    assert_eq!(of(Function::Main, 2, &[], names), [(3, false)]);
    assert_eq!(of(Function::Main, 2, &["L", "N"], names), [(3, false)]);
    // Another connection, another function, and a symbol as large on the other sheet; nothing known of this one.
    assert!(of(Function::Main, 2, &["L", "+"], names).is_empty());
    assert!(of(Function::Contact(ContactKind::No), 2, &[], names).is_empty());
    assert!(of(Function::Main, 2, &[], ["", "", "PE"]).is_empty());
    assert!(!of(Function::Main, 3, &["1", "2", "3"], names).iter().any(|m| m.1));
    assert_eq!(of(Function::Main, 3, &["1", "2", "3"], names).len(), 1);
}

/// The assemblies of two drives with a motor each: a tag and its conductors, of three, that lead to the motor, through a
/// terminal where `strip` is set.
fn drives(all: &[(&str, usize)], strip: bool) -> Vec<(String, usize)> {
    use openecraft_import::model::Function;
    let mut src = Source::default();
    let path = |points: Vec<(f64, f64)>| Graphic::Path { points, closed: true, filled: false, dashed: false, width: 0.25, color: None };
    let row = |y: f64| (0..3).map(move |k| Pin { at: (10.0 * k as f64, y), ..Pin::default() });
    let mut add = |key: &str, function, pins: Vec<Pin>, graphics| src.definitions.insert(key.into(), Definition { key: key.into(), name: key.into(), function, pins, graphics, ..Definition::default() });
    add("a.drive", Function::Main, row(0.0).chain(row(20.0)).collect(), vec![path(vec![(-5.0, 0.0), (25.0, 0.0), (25.0, 20.0), (-5.0, 20.0)])]);
    add("a.motor", Function::Main, row(0.0).collect(), vec![Graphic::Circle { center: (10.0, 10.0), radius: 10.0, filled: false, color: None }]);
    add("a.terminal", Function::Terminal, vec![Pin { at: (0.0, 0.0), ..Pin::default() }, Pin { at: (0.0, 2.0), ..Pin::default() }], vec![Graphic::Circle { center: (0.0, 1.0), radius: 1.0, filled: false, color: None }]);
    let mut page = Sheet::default();
    for (n, &(tag, count)) in all.iter().enumerate() {
        let x = 60.0 + 80.0 * n as f64;
        let mut put = |id: String, key: &str, at, tag: &str, label: String| page.placements.push(Placement { id, definition: key.into(), at, tag: tag.into(), label, ..Placement::default() });
        put(format!("u{n}"), "a.drive", (x, 60.0), tag, String::new());
        put(format!("m{n}"), "a.motor", (x, 140.0), &format!("-M{}", n + 1), String::new());
        for k in 0..3 {
            let x = x + 10.0 * k as f64;
            let mut wire = |a: f64, b: f64| page.wires.push(Wire { id: format!("w{x}-{a}"), points: vec![(x, a), (x, b)], ..Wire::default() });
            wire(40.0, 60.0);
            match (k < count, strip) {
                (true, true) => {
                    wire(80.0, 110.0);
                    wire(112.0, 140.0);
                }
                (true, false) => wire(80.0, 140.0),
                // Both ends lead somewhere else.
                (false, _) => {
                    wire(80.0, 90.0);
                    wire(130.0, 140.0);
                }
            }
        }
        for k in (0..count).filter(|_| strip) {
            page.placements.push(Placement { id: format!("x{n}{k}"), definition: "a.terminal".into(), at: (x + 10.0 * k as f64, 110.0), tag: "-X1".into(), label: format!("{}", 3 * n + k + 1), ..Placement::default() });
        }
    }
    src.pages.push(page);
    let mut prj = openecraft_import::output::project(&src).unwrap().0;
    keep(&mut prj, &src);
    kept(&prj).0.iter().map(|m| (m.description.clone(), m.clip.symbols.len())).collect()
}

#[test]
fn two_devices_joined_by_several_conductors_are_an_assembly() {
    let of = |text: &str, symbols: usize| vec![(text.to_string(), symbols)];
    assert_eq!(drives(&[("-U1", 3), ("-U2", 3)], false), of("U-M ×2", 2));
    assert_eq!(drives(&[("-U1", 2), ("-U2", 2)], false), of("U-M ×2", 2));
    assert_eq!(drives(&[("-U1", 3), ("-U2", 3)], true), of("U-X-M ×2", 5));
    // One conductor, drawn once, and joined in another way.
    assert!(drives(&[("-U1", 1), ("-U2", 1)], false).is_empty());
    assert!(drives(&[("-U1", 1), ("-U2", 1)], true).is_empty());
    assert!(drives(&[("-U1", 3)], false).is_empty());
    assert!(drives(&[("-U1", 3), ("-U2", 2)], false).is_empty());
}

#[test]
fn a_minus_before_a_word_in_a_box_is_no_tag_of_another_device() {
    let two = [((15.0, 0.0), "1"), ((15.0, 20.0), "2")];
    for texts in [&[((6.0, 11.0), "-V")][..], &[((6.0, 11.0), "-Vin")], &[((6.0, 11.0), "-S")], &[((6.0, 8.0), "+V1"), ((6.0, 14.0), "-V1")]] {
        assert_eq!(with_texts(&two, texts), 1, "{texts:?}");
    }
    assert_eq!(with_texts(&two, &[((6.0, 14.0), "-V1")]), 0);
}

#[test]
fn names_right_on_the_edge_of_a_box_stand_in_it() {
    // Their baseline is the lower edge.
    let above = [((4.0, 0.0), "U2"), ((10.0, 0.0), "V2"), ((16.0, 0.0), "W2")];
    assert_eq!(with_texts(&above, &[((3.0, 20.0), "3"), ((12.0, 20.0), "4")]), 0);
    assert_eq!(with_texts(&above, &[((3.0, 22.5), "3"), ((12.0, 22.5), "4")]), 1);
}

#[test]
fn a_device_with_single_connections_elsewhere_on_the_page_is_no_macro() {
    let kept = |tag: &str, wired: bool| {
        let (_, mut src) = plan(&[(60.0, 120.0)]);
        src.definitions.insert("a.stub".into(), Definition { key: "a.stub".into(), name: "a.stub".into(), pins: vec![Pin { at: (0.0, 0.0), ..Pin::default() }], graphics: vec![Graphic::Circle { center: (0.0, -2.0), radius: 2.0, filled: false, color: None }], ..Definition::default() });
        src.definitions.get_mut("a.breaker").unwrap().pins.push(Pin { name: "3".into(), at: (5.0, 0.0), ..Pin::default() });
        src.pages[0].placements.push(Placement { id: "s".into(), definition: "a.stub".into(), at: (200.0, 60.0), tag: tag.into(), ..Placement::default() });
        src.pages[0].wires.push(Wire { id: "t".into(), points: vec![(65.0, 40.0), (65.0, 60.0)], ..Wire::default() });
        if wired {
            src.pages[0].wires.push(Wire { id: "s".into(), points: vec![(200.0, 60.0), (200.0, 90.0)], ..Wire::default() });
        }
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        prj.component_classes.iter().filter(|m| m.description.starts_with('Q')).count()
    };
    assert_eq!((kept("-Q9", true), kept("-Q1", false), kept("-Q1", true)), (1, 1, 0));
}

#[test]
fn a_device_of_a_macro_has_one_main_symbol_of_its_own() {
    // The tag, the number of connections and whether the symbol leads to the one of its device.
    let main = |all: &[(&str, usize, bool)]| {
        let symbols = all.iter().enumerate().map(|(k, s)| SymbolInst { id: k as u64 + 1, tag: s.0.into(), pins: vec![String::new(); s.1], auxiliary: s.2, ..SymbolInst::default() }).collect();
        let clip = clean(Clip { symbols, ..Clip::default() }, &BTreeSet::new());
        clip.symbols.iter().map(|s| !s.auxiliary).collect::<Vec<_>>()
    };
    // The contactor has its coil on another sheet: its larger symbol is the main one, also beside a breaker that has one.
    assert_eq!(main(&[("-K7", 2, true), ("-K7", 6, true)]), [false, true]);
    assert_eq!(main(&[("-Q3", 2, false), ("-K7", 6, true), ("-K7", 2, true)]), [true, true, false]);
    // One that is there stays the only one.
    assert_eq!(main(&[("-K7", 2, false), ("-K7", 6, true)]), [true, false]);
}

#[test]
fn a_whole_circuit_is_no_assembly() {
    // Two rows alike of so many devices, each wired to the next one.
    let assemblies = |count: usize| {
        let (_, mut src) = plan(&[(60.0, 120.0)]);
        let mut page = Sheet::default();
        for row in 0..2 {
            let x = 60.0 + 60.0 * row as f64;
            for k in 0..count {
                let y = 20.0 * k as f64;
                page.placements.push(Placement { id: format!("q{row}-{k}"), definition: "a.breaker".into(), at: (x, y), tag: format!("-Q{}", 100 * (row + 1) + k), ..Placement::default() });
                page.wires.push(Wire { id: format!("w{row}-{k}"), points: vec![(x, y + 10.0), (x, y + 20.0)], ..Wire::default() });
            }
        }
        src.pages = vec![page];
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        kept(&prj).0.iter().map(|m| m.clip.symbols.len()).collect::<Vec<_>>()
    };
    assert_eq!(assemblies(24), [24]);
    assert!(assemblies(25).is_empty());
}

#[test]
fn a_contact_that_lacks_a_connection_is_no_macro() {
    let two = [((15.0, 0.0), "2"), ((15.0, 20.0), "3")];
    assert_eq!(with_texts(&two, &[((5.0, 3.0), "1")]), 0);
    // `12` and `14` of a changeover contact `11`, and a number that does not go with them.
    let with = |names: [&'static str; 2], text: &'static str| with_texts(&[(two[0].0, names[0]), (two[1].0, names[1])], &[((5.0, 3.0), text)]);
    assert_eq!((with(["12", "14"], "11"), with(["2", "3"], "7"), with(["21", "22"], "1")), (0, 1, 1));
}

#[test]
fn a_single_part_of_a_breaker_or_a_later_connection_alone_is_no_macro() {
    use openecraft_core::symbols::ContactKind;
    use openecraft_import::model::Function;
    let one = |tag, names| mixed(&[(Function::Contact(ContactKind::MainNo), (100.0, 60.0), tag, names)]);
    assert_eq!((one("-Q1", ["43", "44"]), one("-F1", ["95", "96"]), one("-S1", ["13", "14"]), one("-Q1", ["1", "2"])), (0, 0, 1, 1));
    assert_eq!((one("-B1", ["6", ""]), one("-B1", ["", "2"]), one("-S1", ["", "22"])), (0, 1, 1));
}

#[test]
fn two_symbols_with_the_same_names_beside_them_are_no_device() {
    let with = |other: [&str; 2]| {
        let mut src = Source::default();
        let mut page = Sheet::default();
        let pins = vec![Pin { at: (0.0, 0.0), ..Pin::default() }, Pin { at: (0.0, 10.0), ..Pin::default() }];
        let graphics = vec![Graphic::Circle { center: (0.0, 5.0), radius: 1.0, filled: false, color: None }];
        src.definitions.insert("a.part".into(), Definition { key: "a.part".into(), name: "a.part".into(), pins, graphics, ..Definition::default() });
        for (x, names) in [(100.0, ["1", "2"]), (110.0, other)] {
            page.placements.push(Placement { id: format!("p{x}"), definition: "a.part".into(), at: (x, 60.0), tag: "-Y1".into(), ..Placement::default() });
            page.wires.extend([(40.0, 60.0), (70.0, 90.0)].map(|(a, b)| Wire { id: format!("w{x}{a}"), points: vec![(x, a), (x, b)], ..Wire::default() }));
            page.texts.extend([(61.0, names[0]), (71.0, names[1])].map(|(y, n)| openecraft_import::model::Text { at: (x - 2.5, y), text: n.to_string(), size: 2.0, ..Default::default() }));
        }
        src.pages.push(page);
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src)
    };
    assert_eq!((with(["1", "2"]), with(["3", "4"])), (0, 1));
}

#[test]
fn a_stroke_on_a_conductor_is_no_part_of_the_device_at_its_end() {
    let with = |lines: &[[(f64, f64); 2]]| sized((10.0, 10.0), ["1", "2"], false, lines).len();
    // The conductor goes up from the device; a stub at its end, dashes over it, one beside it that leads away.
    let free = with(&[]);
    assert_eq!(free, 1);
    assert_eq!(with(&[[(200.0, 60.0), (200.0, 59.9)]]), 1);
    assert_eq!(with(&[[(200.0, 60.0), (200.0, 58.0)], [(200.0, 57.0), (200.0, 55.0)]]), 1);
    assert_eq!(with(&[[(200.0, 60.0), (220.0, 59.0)]]), 0);
}

#[test]
fn a_box_below_contacts_without_a_tag_is_no_macro() {
    // A box with three connections above and three below, with contacts on conductors of 5 mm, or 20 mm, above it.
    let drawn = |poles: usize, way: f64, tag: &str, slant: f64| {
        let mut src = Source::default();
        let graphics = vec![Graphic::Path { points: vec![(-5.0, 0.0), (15.0, 0.0), (15.0, 5.0), (-5.0, 5.0)], closed: true, filled: false, dashed: false, width: 0.25, color: None }];
        let pins = (0..6).map(|k| Pin { name: format!("{}", k + 1), at: (5.0 * (k % 3) as f64, 5.0 * (k / 3) as f64), ..Pin::default() }).collect();
        src.definitions.insert("a.trips".into(), Definition { key: "a.trips".into(), name: "a.trips".into(), pins, graphics, ..Definition::default() });
        let pins = vec![Pin { at: (0.0, 0.0), ..Pin::default() }, Pin { at: (0.0, 5.0), ..Pin::default() }];
        let graphics = vec![Graphic::Path { points: vec![(-slant, 0.0), (0.0, 5.0)], closed: false, filled: false, dashed: false, width: 0.25, color: None }];
        src.definitions.insert("a.pole".into(), Definition { key: "a.pole".into(), name: "a.pole".into(), pins, graphics, ..Definition::default() });
        let mut page = Sheet::default();
        page.placements.push(Placement { id: "b".into(), definition: "a.trips".into(), at: (100.0, 100.0), tag: "-F1".into(), ..Placement::default() });
        let wire = |id: String, x: f64, a: f64, b: f64| Wire { id, points: vec![(x, a), (x, b)], ..Wire::default() };
        for k in 0..3 {
            let x = 100.0 + 5.0 * k as f64;
            page.wires.extend([wire(format!("a{k}"), x, 100.0 - way, 100.0), wire(format!("b{k}"), x, 105.0, 130.0)]);
            if k < poles {
                page.placements.push(Placement { id: format!("p{k}"), definition: "a.pole".into(), at: (x, 95.0 - way), tag: tag.into(), ..Placement::default() });
                page.wires.push(wire(format!("c{k}"), x, 60.0, 95.0 - way));
            }
        }
        src.pages.push(page);
        let mut prj = openecraft_import::output::project(&src).unwrap().0;
        keep(&mut prj, &src);
        kept(&prj).1.iter().filter(|m| m.clip.symbols.iter().any(|s| s.pins.len() == 6)).count()
    };
    let with = |poles, way, tag| drawn(poles, way, tag, 2.0);
    assert_eq!(with(3, 5.0, ""), 0);
    // No blades, as terminals have none.
    assert_eq!(drawn(3, 5.0, "", 0.0), 1);
    // Contacts of another device, far away, and a single one.
    assert_eq!((with(3, 5.0, "-Q1"), with(3, 20.0, ""), with(1, 5.0, "")), (1, 1, 1));
}
