use super::*;
use openecraft_core::netlist::Netlist;
use openecraft_import::model::{Graphic, Page as Sheet, Pin, Placement, Wire};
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

#[test]
fn branches_drawn_alike_are_one_macro() {
    let (mut prj, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0), (200.0, 130.0)]);
    // One without a name is counted but not taken.
    prj.pages[0].symbols[0].set_tag(String::new());
    let (was, nets) = (prj.pages.clone(), Netlist::build(&prj, true).nets.len());
    assert_eq!(keep(&mut prj, &src), 1);
    let m = &prj.component_classes[0];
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
    assert_eq!(keep(&mut other, &src), 0);
    let (mut nameless, src) = plan(&[(60.0, 120.0), (100.0, 120.0), (140.0, 120.0)]);
    for s in nameless.pages[0].symbols.iter_mut().step_by(3) {
        s.set_tag(String::new());
    }
    assert_eq!(keep(&mut nameless, &src), 0);
}
