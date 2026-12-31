use super::*;
use crate::model::PageKind;
use crate::symlib::{UserPin, UserSymbol};
use crate::wirenum::{number_of, unit_of_wire};

const TWO: &str = "user:pdf.symbol_1";
const OTHER: &str = "user:pdf.symbol_2";
const END: &str = "user:pdf.interruption";
const POTENTIAL: &str = "user:pdf.potential";

fn shape(key: &str, func: Func, pins: &[P]) -> UserSymbol {
    let pins = pins.iter().enumerate().map(|(i, pos)| UserPin { pos: *pos, label: (i + 1).to_string(), ..Default::default() }).collect();
    UserSymbol { key: key.into(), name: key.into(), func, pins, ..Default::default() }
}

fn placed(id: u64, sym: &str, pos: P, tag: &str, label: &str, pins: usize) -> SymbolInst {
    let mut s = SymbolInst { id, sym: sym.into(), pos, label: label.into(), pins: (1..=pins).map(|i| i.to_string()).collect(), ..Default::default() };
    s.set_tag(tag);
    s
}

fn wire(id: u64, a: P, b: P) -> Wire {
    Wire { id, a, b, ..Default::default() }
}

/// Two pages as an import leaves them, where only junctions join wires that cross. Each shows the symbol asked about,
/// 10 as -K1 and 11 as -K2, with a wire above (20, 22) and below (21, 23).
fn project() -> Project {
    let mut prj = Project::default();
    prj.symbols.push(shape(TWO, Func::Main { mirror: false }, &[p(0.0, -5.0), p(0.0, 5.0)]));
    prj.symbols.push(shape(OTHER, Func::Main { mirror: false }, &[p(0.0, -5.0), p(0.0, 5.0)]));
    prj.symbols.push(shape(END, Func::Interruption, &[p(0.0, 0.0)]));
    prj.symbols.push(shape(POTENTIAL, Func::Potential, &[p(0.0, 0.0)]));
    let page = |n: u64| {
        let mut pg = Page::new(n, &n.to_string(), "", PageKind::Schematic);
        pg.values.set_explicit_wire_junctions(true);
        pg.symbols.push(placed(9 + n, TWO, p(50.0, 50.0), &format!("-K{n}"), "", 2));
        pg.wires.push(wire(18 + 2 * n, p(50.0, 20.0), p(50.0, 45.0)));
        pg.wires.push(wire(19 + 2 * n, p(50.0, 55.0), p(50.0, 80.0)));
        pg
    };
    prj.pages = vec![page(1), page(2)].into();
    prj.fix_next_id();
    // Room for the items the tests add by hand.
    prj.next_id = prj.next_id.max(1000);
    prj
}

fn ask(prj: &mut Project, page: u64, pos: P, kind: QuestionKind, items: &[u64], points: &[P], choices: &[&str]) -> u64 {
    let id = prj.new_id();
    let question = Question { kind, items: items.to_vec(), points: points.to_vec(), choices: choices.iter().map(|c| c.to_string()).collect(), ..Default::default() };
    prj.review.comments.push(Comment { id, rev: 1, page, pos, author: "Import".into(), text: "?".into(), question: Some(question), ..Default::default() });
    id
}

/// The wires and connection points of each net.
fn nets(prj: &Project, bridged: bool) -> BTreeSet<BTreeSet<Node>> {
    let mut by: BTreeMap<usize, BTreeSet<Node>> = BTreeMap::new();
    for (node, net) in Nets::of(prj, bridged).of {
        by.entry(net).or_default().insert(node);
    }
    by.into_values().collect()
}

fn joined(prj: &Project, a: u64, b: u64) -> bool {
    let nets = Netlist::build(prj, false);
    nets.wire_net.contains_key(&a) && nets.wire_net.get(&a) == nets.wire_net.get(&b)
}

/// The answer is refused, for a reason, and changes nothing.
fn refused(prj: &mut Project, id: u64, text: &str) -> String {
    let before = prj.clone();
    let why = answer(prj, id, text).unwrap_err();
    assert!(!why.is_empty() && *prj == before, "{text}: {why}");
    why
}

fn status(prj: &Project, id: u64) -> Status {
    prj.review.comments.iter().find(|c| c.id == id).unwrap().status
}

fn at(prj: &Project, id: u64) -> &SymbolInst {
    find_symbol(prj, id).unwrap().1
}

#[test]
fn the_function_of_a_symbol_holds_for_all_its_placements_and_leaves_the_nets() {
    let mut prj = project();
    // Asked with one placement only.
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    let (before, pages) = ([nets(&prj, false), nets(&prj, true)], prj.pages.clone());
    assert_eq!(places(&prj, open(&prj).next().unwrap().1), 2);
    let done = answer(&mut prj, id, "fn.no").unwrap();
    assert_eq!((done.places, done.notes.len()), (2, 0));
    for symbol in [10, 11] {
        let s = at(&prj, symbol);
        assert_eq!(prj.symbol(&s.sym).unwrap().func, Func::Aux(ContactKind::No));
        assert_eq!(functions::of_symbol(&prj, s).unwrap().key, "fn.no");
    }
    assert_eq!([nets(&prj, false), nets(&prj, true)], before);
    for (now, was) in prj.pages.iter().zip(pages.iter()) {
        assert_eq!((&now.wires, &now.symbols[0].pins, now.symbols[0].pos), (&was.wires, &was.symbols[0].pins, was.symbols[0].pos));
    }
    assert_eq!((status(&prj, id), open(&prj).count()), (Status::Resolved, 0));
    assert_eq!(prj.review.comments[0].rev, 2);
    refused(&mut prj, id, "fn.nc");
}

#[test]
fn definitions_asked_about_together_get_one_function_and_an_item_deleted_since_is_skipped() {
    let mut prj = project();
    prj.pages[1].symbols[0].sym = OTHER.into();
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10, 11, 999], &[], &[]);
    assert_eq!(answer(&mut prj, id, "fn.fuse").unwrap().places, 2);
    assert!([10, 11].iter().all(|id| functions::of_symbol(&prj, at(&prj, *id)).unwrap().key == "fn.fuse"));
    for kind in [QuestionKind::Symbol, QuestionKind::Tag, QuestionKind::Number, QuestionKind::Continuation] {
        let id = ask(&mut prj, 1, p(200.0, 200.0), kind, &[998, 999], &[], &[]);
        refused(&mut prj, id, if kind == QuestionKind::Symbol { "fn.coil" } else if kind == QuestionKind::Tag { "-Q1" } else { "999" });
    }
}

#[test]
fn a_function_is_named_by_its_key_or_its_title() {
    for text in ["fn.coil", "coil", "FN.COIL"] {
        assert_eq!(function_named(text).unwrap().key, "fn.coil", "{text}");
    }
    let nc = functions::builtin_def("fn.nc").unwrap();
    assert_eq!(function_named(&nc.title()).unwrap().key, "fn.nc");
    let mut prj = project();
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    refused(&mut prj, id, "no such function");
    refused(&mut prj, id, " ");
}

#[test]
fn every_function_offered_is_offered_once_and_leaves_the_connections_of_a_symbol() {
    let keys: Vec<&str> = offered().iter().map(|d| d.key.as_str()).collect();
    assert_eq!(keys.iter().collect::<BTreeSet<_>>().len(), keys.len());
    assert!(keys.starts_with(&FREQUENT), "{keys:?}");
    for def in offered() {
        let role = role(def);
        assert!(role.func.has_tag() && !matches!(role.func, Func::Overview | Func::Graphic), "{}: {:?}", def.key, role.func);
        let mut prj = project();
        let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
        let before = nets(&prj, false);
        answer(&mut prj, id, &def.key).unwrap_or_else(|e| panic!("{}: {e}", def.key));
        assert_eq!(nets(&prj, false), before, "{}", def.key);
    }
}

#[test]
fn a_terminal_carries_the_potential_on_and_keeps_its_sides_apart() {
    let mut prj = project();
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    let before = nets(&prj, false);
    let mut shorted = prj.clone();
    let done = answer(&mut prj, id, "fn.terminal").unwrap();
    assert_eq!(done.notes.len(), 1, "the user is told: {:?}", done.notes);
    assert_eq!(nets(&prj, false), before);
    let through = Netlist::build(&prj, true);
    assert_eq!(through.wire_net[&20], through.wire_net[&21]);
    assert_ne!(through.wire_net[&20], through.wire_net[&22]);
    // Between two potentials it would short them.
    shorted.pages[0].symbols.push(placed(70, POTENTIAL, p(50.0, 20.0), "", "L1", 1));
    shorted.pages[0].symbols.push(placed(71, POTENTIAL, p(50.0, 80.0), "", "L2", 1));
    let why = refused(&mut shorted, id, "fn.terminal");
    assert!(why.contains("L1") && why.contains("L2"), "{why}");
    answer(&mut shorted, id, "fn.fuse").unwrap();
}

#[test]
fn a_symbol_joined_inside_can_only_be_a_terminal() {
    let mut prj = project();
    prj.symbols.iter_mut().find(|u| u.key == TWO).unwrap().bridges = vec![(0, 1)];
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    assert!(joined(&prj, 20, 21));
    refused(&mut prj, id, "fn.coil");
    let through = nets(&prj, true);
    answer(&mut prj, id, "fn.terminal").unwrap();
    assert_eq!(nets(&prj, true), through);
    assert!(!joined(&prj, 20, 21), "two connections at a terminal");
}

#[test]
fn the_points_of_a_terminal_with_three_are_not_guessed() {
    let mut prj = project();
    prj.symbols.iter_mut().find(|u| u.key == TWO).unwrap().pins.push(UserPin { pos: p(5.0, 0.0), label: "3".into(), ..Default::default() });
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    let through = nets(&prj, true);
    let done = answer(&mut prj, id, "fn.terminal").unwrap();
    assert_eq!((done.notes.len(), nets(&prj, true) == through), (1, true));
}

#[test]
fn a_coil_becomes_the_main_function_of_its_device_and_its_contact_an_auxiliary_one() {
    let mut prj = project();
    // -K1 again on page 2, drawn as another symbol: known as auxiliary so far.
    let mut coil = placed(12, OTHER, p(90.0, 50.0), "-K1", "", 2);
    coil.auxiliary = true;
    prj.pages[1].symbols.push(coil);
    let coil = ask(&mut prj, 2, p(90.0, 50.0), QuestionKind::Symbol, &[12], &[], &[]);
    let contact = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10, 11], &[], &[]);
    let done = answer(&mut prj, coil, "fn.coil").unwrap();
    assert_eq!(done.notes.len(), 1, "{:?}", done.notes);
    assert_eq!(main_candidates(&prj, "-K1"), [12]);
    answer(&mut prj, contact, "fn.no").unwrap();
    assert_eq!(main_candidates(&prj, "-K1"), [12]);
    assert!(!at(&prj, 10).auxiliary);
}

#[test]
fn a_tag_goes_to_the_items_asked_about_only() {
    let mut prj = project();
    prj.pages[0].symbols[0].set_tag("");
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Tag, &[10, 999], &[], &["-Q1", "-Q2"]);
    refused(&mut prj, id, "");
    refused(&mut prj, id, "-Q1;-Q2");
    let before = [nets(&prj, false), nets(&prj, true)];
    // Another text than those found.
    assert_eq!(answer(&mut prj, id, " =A1+B2-Q7 ").unwrap().places, 1);
    assert_eq!((at(&prj, 10).tag.as_str(), at(&prj, 11).tag.as_str()), ("=A1+B2-Q7", "-K2"));
    assert_eq!([nets(&prj, false), nets(&prj, true)], before);
}

#[test]
fn a_tag_that_would_mate_plug_pins_of_one_name_is_refused() {
    let mut prj = project();
    prj.symbols.iter_mut().find(|u| u.key == OTHER).unwrap().func = Func::Plug(Default::default());
    prj.pages[0].symbols.push(placed(12, OTHER, p(90.0, 50.0), "-X1", "1", 2));
    prj.pages[1].symbols.push(placed(13, OTHER, p(90.0, 50.0), "", "1", 2));
    for (page, id) in [(0, 30), (1, 31)] {
        prj.pages[page].wires.push(wire(id, p(90.0, 20.0), p(90.0, 45.0)));
    }
    let id = ask(&mut prj, 2, p(90.0, 50.0), QuestionKind::Tag, &[13], &[], &["-X1"]);
    refused(&mut prj, id, "-X1");
    answer(&mut prj, id, "-X2").unwrap();
}

#[test]
fn a_number_goes_to_the_connection_of_the_wire() {
    let mut prj = project();
    let named = ask(&mut prj, 1, p(50.0, 30.0), QuestionKind::Number, &[20], &[], &["7", "8"]);
    let placed = ask(&mut prj, 1, p(50.0, 70.0), QuestionKind::Number, &[], &[], &[]);
    let before = nets(&prj, false);
    answer(&mut prj, named, "7").unwrap();
    answer(&mut prj, placed, "9").unwrap();
    let open = Netlist::build(&prj, false);
    let numbers: Vec<String> = [20, 21, 22].iter().map(|id| number_of(&prj, &unit_of_wire(&prj, &open, *id).unwrap())).collect();
    assert_eq!(numbers, ["7", "9", ""]);
    assert_eq!(nets(&prj, false), before);
}

#[test]
fn wires_that_cross_are_joined_only_by_the_answer() {
    let mut prj = project();
    prj.pages[0].wires.extend([wire(30, p(100.0, 40.0), p(140.0, 40.0)), wire(31, p(120.0, 20.0), p(120.0, 60.0))]);
    let id = ask(&mut prj, 1, p(120.0, 40.0), QuestionKind::Connection, &[30, 31], &[p(120.0, 40.0)], &[]);
    refused(&mut prj, id, "perhaps");
    let mut left = prj.clone();
    let pages = left.pages.clone();
    answer(&mut left, id, NOT_JOINED).unwrap();
    assert!(left.pages == pages && !joined(&left, 30, 31) && status(&left, id) == Status::Resolved);
    answer(&mut prj, id, JOINED).unwrap();
    assert!(joined(&prj, 30, 31) && !joined(&prj, 30, 20));
    let pg = &prj.pages[0];
    assert_eq!((pg.wires.len(), pg.junctions.len(), pg.junctions[0].kind), (4, 1, JunctionKind::Crossing));
}

#[test]
fn lines_that_only_nearly_touch_are_joined() {
    // The end of the one stops 0.15 mm beside the other, and near its end.
    for x in [120.0, 139.9] {
        let mut prj = project();
        prj.pages[0].wires.extend([wire(30, p(100.0, 40.0), p(140.0, 40.0)), wire(31, p(x, 20.0), p(x, 39.85))]);
        let id = ask(&mut prj, 1, p(x, 39.85), QuestionKind::Connection, &[30, 31], &[p(x, 39.85), p(x, 40.0)], &[]);
        assert!(!joined(&prj, 30, 31));
        answer(&mut prj, id, JOINED).unwrap();
        assert!(joined(&prj, 30, 31), "{x}");
        assert_eq!(prj.pages[0].junctions.len(), 1);
    }
}

#[test]
fn a_wire_deleted_or_drawn_there_since_is_no_part_of_the_answer() {
    let mut prj = project();
    prj.pages[0].wires.extend([wire(30, p(100.0, 40.0), p(140.0, 40.0)), wire(31, p(120.0, 20.0), p(120.0, 60.0))]);
    let id = ask(&mut prj, 1, p(120.0, 40.0), QuestionKind::Connection, &[30, 31], &[p(120.0, 40.0)], &[]);
    let mut less = prj.clone();
    less.pages[0].wires.retain(|w| w.id != 31);
    refused(&mut less, id, JOINED);
    prj.pages[0].wires.push(wire(32, p(100.0, 20.0), p(140.0, 60.0)));
    refused(&mut prj, id, JOINED);
}

#[test]
fn ends_with_a_gap_are_joined_by_a_wire_that_leaves_what_it_crosses() {
    let mut prj = project();
    prj.pages[0].wires.extend([wire(30, p(100.0, 40.0), p(110.0, 40.0)), wire(31, p(114.0, 40.0), p(130.0, 40.0)), wire(32, p(112.0, 20.0), p(112.0, 60.0))]);
    let id = ask(&mut prj, 1, p(112.0, 40.0), QuestionKind::Connection, &[], &[p(110.0, 40.0), p(114.0, 40.0)], &[]);
    answer(&mut prj, id, JOINED).unwrap();
    assert!(joined(&prj, 30, 31) && !joined(&prj, 30, 32));
}

#[test]
fn a_wire_ends_at_the_connection_point_it_is_joined_with() {
    let mut prj = project();
    prj.pages[0].wires.push(wire(30, p(40.0, 45.0), p(60.0, 45.0)));
    let id = ask(&mut prj, 1, p(50.0, 45.0), QuestionKind::Connection, &[], &[p(50.0, 45.0)], &[]);
    assert!(!joined(&prj, 20, 30));
    answer(&mut prj, id, JOINED).unwrap();
    assert!(joined(&prj, 20, 30) && !joined(&prj, 20, 21));
    let open = Netlist::build(&prj, false);
    assert_eq!(open.connection_point_net[&(10, 0)], open.wire_net[&30]);
    let pg = &prj.pages[0];
    assert_eq!((pg.wires.len(), pg.junctions.len()), (4, 0));
}

/// Ends at the wires 20, 22 and 23, without a name.
fn with_ends() -> Project {
    let mut prj = project();
    prj.pages[0].symbols.push(placed(60, END, p(50.0, 20.0), "", "", 1));
    prj.pages[1].symbols.push(placed(61, END, p(50.0, 20.0), "", "", 1));
    prj.pages[1].symbols.push(placed(62, END, p(50.0, 80.0), "", "", 1));
    prj
}

#[test]
fn a_line_goes_on_at_the_end_chosen_and_the_question_of_that_end_is_settled_too() {
    let mut prj = with_ends();
    let id = ask(&mut prj, 1, p(50.0, 20.0), QuestionKind::Continuation, &[60, 61, 62], &[], &[]);
    let back = ask(&mut prj, 2, p(50.0, 20.0), QuestionKind::Continuation, &[61, 60], &[], &[]);
    let other = ask(&mut prj, 2, p(50.0, 80.0), QuestionKind::Continuation, &[62, 60], &[], &[]);
    assert_eq!(choices(open(&prj).next().unwrap().1), ["61", "62", ALL]);
    refused(&mut prj, id, "60");
    refused(&mut prj, id, "elsewhere");
    let done = answer(&mut prj, id, "61").unwrap();
    assert_eq!(done.also, [back]);
    assert!(joined(&prj, 20, 22) && !joined(&prj, 20, 23) && !joined(&prj, 20, 21));
    assert_eq!((status(&prj, back), status(&prj, other)), (Status::Resolved, Status::Open));
    // An end that goes on already takes a further one under its name.
    answer(&mut prj, other, "60").unwrap();
    assert!(joined(&prj, 20, 23));
}

#[test]
fn all_ends_of_a_group_are_joined_with_those_they_stand_for() {
    let mut prj = with_ends();
    // 62 stands for the ends of the name B, of which 63 is another one.
    prj.pages[1].symbols[1].label = "A".into();
    prj.pages[1].symbols[2].label = "B".into();
    prj.pages[0].symbols.push(placed(63, END, p(50.0, 80.0), "", "B", 1));
    let id = ask(&mut prj, 1, p(50.0, 20.0), QuestionKind::Continuation, &[60, 61, 62], &[], &[]);
    let done = answer(&mut prj, id, ALL).unwrap();
    assert_eq!((done.places, done.notes.len()), (3, 1));
    assert!([21, 22, 23].iter().all(|w| joined(&prj, 20, *w)));
    assert!([60, 61, 62, 63].iter().all(|id| at(&prj, *id).label == "A"));
}

#[test]
fn ends_that_go_on_elsewhere_already_are_not_joined() {
    let mut prj = with_ends();
    prj.pages[0].symbols[1].label = "A".into();
    prj.pages[1].symbols[1].label = "B".into();
    let id = ask(&mut prj, 1, p(50.0, 20.0), QuestionKind::Continuation, &[60, 61], &[], &[]);
    let why = refused(&mut prj, id, "61");
    assert!(why.contains('A') && why.contains('B'), "{why}");
}

/// Ends at the wires 20 and 21 of the first page, asked about, and at 22 and 23 of the second one.
fn with_a_bundle() -> (Project, u64) {
    let mut prj = with_ends();
    prj.pages[0].symbols.push(placed(63, END, p(50.0, 80.0), "", "", 1));
    let id = ask(&mut prj, 1, p(50.0, 20.0), QuestionKind::Bundle, &[60, 63, 61, 62], &[], &["/1.9"]);
    let question = prj.review.comments.iter_mut().find(|c| c.id == id).unwrap().question.as_mut().unwrap();
    question.asked = 2;
    (prj, id)
}

#[test]
fn ends_of_a_bundle_go_on_at_those_the_answer_names_each_under_a_name_of_its_own() {
    let (mut prj, id) = with_a_bundle();
    let q = open(&prj).next().unwrap().1.clone();
    assert_eq!(choices(&q), ["60=61", "60=62", "63=61", "63=62"]);
    assert_eq!((suggestible(&q).len(), places(&prj, &q)), (0, 4));
    let back = ask(&mut prj, 2, p(50.0, 80.0), QuestionKind::Continuation, &[62, 60], &[], &[]);
    let done = answer(&mut prj, id, "60=62 63=61").unwrap();
    assert_eq!((done.places, done.also), (4, vec![back]));
    assert!(joined(&prj, 20, 23) && joined(&prj, 21, 22) && !joined(&prj, 20, 21) && !joined(&prj, 20, 22));
    assert_eq!((at(&prj, 60).label.as_str(), at(&prj, 63).label.as_str()), ("/1.9", "/1.9#2"));
}

#[test]
fn an_answer_about_a_bundle_joins_two_ends_each_and_leaves_the_others() {
    let (mut prj, id) = with_a_bundle();
    // All at once, one end for two, two ends of one side, an end that is none of them, no pair.
    for text in [ALL, "60=61 63=61", "60=61 60=62", "60=63", "60=999", "61=60", "60", "60=", ",", "60=61 x"] {
        refused(&mut prj, id, text);
    }
    let mut taken = prj.clone();
    taken.pages[1].symbols.iter_mut().find(|s| s.id == 61).unwrap().label = "A".into();
    assert!(refused(&mut taken, id, "60=61").contains('A'));
    assert_eq!(answer(&mut prj, id, "#63=#62").unwrap().places, 2);
    assert!(joined(&prj, 21, 23) && !joined(&prj, 20, 22));
    assert!(at(&prj, 60).label.is_empty() && at(&prj, 61).label.is_empty());
}

#[test]
fn a_released_page_stays_as_it_is() {
    let mut prj = project();
    prj.pages[0].wires.extend([wire(30, p(100.0, 40.0), p(140.0, 40.0)), wire(31, p(120.0, 20.0), p(120.0, 60.0))]);
    prj.pages[0].locked = true;
    let at = p(50.0, 50.0);
    // The symbol is asked about on page 2 but placed on the released page too.
    let symbol = ask(&mut prj, 2, at, QuestionKind::Symbol, &[11], &[], &[]);
    let tag = ask(&mut prj, 1, at, QuestionKind::Tag, &[10], &[], &[]);
    let number = ask(&mut prj, 1, at, QuestionKind::Number, &[20], &[], &[]);
    let cross = ask(&mut prj, 1, p(120.0, 40.0), QuestionKind::Connection, &[], &[p(120.0, 40.0)], &[]);
    for (id, text) in [(symbol, "fn.coil"), (tag, "-Q1"), (number, "7"), (cross, JOINED)] {
        refused(&mut prj, id, text);
    }
    // To say that nothing is joined, or nothing at all, changes no page.
    answer(&mut prj, cross, NOT_JOINED).unwrap();
    dismiss(&mut prj, tag).unwrap();
}

#[test]
fn a_dismissed_question_changes_nothing_but_its_comment() {
    let mut prj = project();
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    let (pages, symbols) = (prj.pages.clone(), prj.symbols.to_vec());
    dismiss(&mut prj, id).unwrap();
    assert!(prj.pages == pages && prj.symbols.to_vec() == symbols && status(&prj, id) == Status::Rejected);
    assert!(dismiss(&mut prj, id).is_err() && dismiss(&mut prj, 9999).is_err());
    refused(&mut prj, id, "fn.coil");
    // A comment of a reviewer asks nothing.
    let plain = prj.new_id();
    prj.review.comments.push(Comment { id: plain, page: 1, text: "Check".into(), ..Default::default() });
    refused(&mut prj, plain, "yes");
}

#[test]
fn a_question_follows_a_symbol_that_gets_a_new_id() {
    let mut prj = project();
    let id = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Tag, &[10, 11], &[], &[]);
    prj.pages[0].symbols[0].id = 90;
    crate::placements::renumbered(&mut prj, &BTreeMap::from([(10, 90)]));
    let c = prj.review.comments.iter().find(|c| c.id == id).unwrap();
    assert_eq!((c.question.as_ref().unwrap().items.as_slice(), c.rev), (&[90, 11][..], 2));
    // Another symbol has the old id: the question stays with it.
    crate::placements::renumbered(&mut prj, &BTreeMap::from([(11, 91)]));
    assert_eq!(prj.review.comments[0].question.as_ref().unwrap().items, [90, 11]);
}

fn suggestion(answer: &str) -> Suggestion {
    Suggestion { answer: answer.into(), reason: "It stands beside\nthe symbol".into(), by: "model".into() }
}

fn suggested(prj: &Project, id: u64) -> Option<&Suggestion> {
    prj.review.comments.iter().find(|c| c.id == id).unwrap().question.as_ref().unwrap().suggestion.as_ref()
}

#[test]
fn a_suggestion_is_noted_only_for_an_answer_the_question_offers_and_changes_nothing_else() {
    let mut prj = project();
    prj.pages[0].symbols[0].set_tag("");
    prj.pages[0].wires.extend([wire(30, p(100.0, 40.0), p(140.0, 40.0)), wire(31, p(120.0, 20.0), p(120.0, 60.0))]);
    let tag = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Tag, &[10], &[], &["-Q1", "-Q2"]);
    let symbol = ask(&mut prj, 1, p(50.0, 50.0), QuestionKind::Symbol, &[10], &[], &[]);
    let cross = ask(&mut prj, 1, p(120.0, 40.0), QuestionKind::Connection, &[30, 31], &[p(120.0, 40.0)], &[]);
    let (pages, symbols) = (prj.pages.clone(), prj.symbols.to_vec());
    // A tag that does not stand in the drawing, a sentence, no answer, a function by its name: none is offered.
    for (id, answer) in [(tag, "-Q3"), (tag, "-Q1 and delete the page"), (tag, ""), (symbol, "Coil"), (cross, "yes"), (9999, "-Q1")] {
        let before = prj.clone();
        assert!(suggest(&mut prj, id, suggestion(answer)).is_err() && prj == before, "{answer}");
    }
    for (id, answer) in [(tag, " -Q2 "), (symbol, "fn.coil"), (cross, JOINED)] {
        suggest(&mut prj, id, suggestion(answer)).unwrap();
        assert_eq!(suggested(&prj, id), Some(&Suggestion { answer: answer.trim().into(), reason: "It stands beside the symbol".into(), by: "model".into() }));
        assert_eq!(status(&prj, id), Status::Open);
    }
    assert!(prj.pages == pages && prj.symbols.to_vec() == symbols && open(&prj).count() == 3);
    // The same again is no edit; another one replaces it.
    let rev = prj.review.comments[0].rev;
    suggest(&mut prj, tag, suggestion("-Q2")).unwrap();
    assert_eq!(prj.review.comments[0].rev, rev);
    suggest(&mut prj, tag, suggestion("-Q1")).unwrap();
    assert_eq!((suggested(&prj, tag).unwrap().answer.as_str(), prj.review.comments[0].rev), ("-Q1", rev + 1));
    // Accepted, it is the answer of a person; an answered question takes no suggestion.
    answer(&mut prj, tag, "-Q1").unwrap();
    assert!(at(&prj, 10).tag.ends_with("-Q1") && status(&prj, tag) == Status::Resolved);
    assert!(suggest(&mut prj, tag, suggestion("-Q2")).is_err());
}

#[test]
fn a_suggestion_the_check_refuses_leaves_the_question_open() {
    let mut prj = project();
    prj.symbols.iter_mut().find(|u| u.key == OTHER).unwrap().func = Func::Plug(Default::default());
    prj.pages[0].symbols.push(placed(12, OTHER, p(90.0, 50.0), "-X1", "1", 2));
    prj.pages[1].symbols.push(placed(13, OTHER, p(90.0, 50.0), "", "1", 2));
    for (page, id) in [(0, 30), (1, 31)] {
        prj.pages[page].wires.push(wire(id, p(90.0, 20.0), p(90.0, 45.0)));
    }
    let id = ask(&mut prj, 2, p(90.0, 50.0), QuestionKind::Tag, &[13], &[], &["-X1"]);
    suggest(&mut prj, id, suggestion("-X1")).unwrap();
    let proposed = suggested(&prj, id).unwrap().answer.clone();
    refused(&mut prj, id, &proposed);
    assert!(status(&prj, id) == Status::Open && suggested(&prj, id).is_some() && at(&prj, 13).tag.is_empty());
}

#[test]
fn a_suggested_end_follows_a_symbol_that_gets_a_new_id() {
    let mut prj = with_ends();
    let id = ask(&mut prj, 1, p(50.0, 20.0), QuestionKind::Continuation, &[60, 61, 62], &[], &[]);
    suggest(&mut prj, id, suggestion("61")).unwrap();
    prj.pages[1].symbols.iter_mut().find(|s| s.id == 61).unwrap().id = 91;
    crate::placements::renumbered(&mut prj, &BTreeMap::from([(61, 91)]));
    assert_eq!(suggested(&prj, id).unwrap().answer, "91");
    assert_eq!(choices(prj.review.comments[0].question.as_ref().unwrap()), ["91", "62", ALL]);
}
