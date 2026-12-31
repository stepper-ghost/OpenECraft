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
