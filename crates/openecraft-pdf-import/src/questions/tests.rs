use super::*;
use crate::page::{Page, Text};
use crate::symbols::{Group, Interruption, Pin};
use crate::wires::{Dir, Finding, Net, Wire, Wiring};
use openecraft_import::model::Placement;

/// A symbol of strokes to and fro, `high` millimetres high, with its connections at these heights.
fn definition(number: usize, function: Function, high: f64, pins: &[f64]) -> Definition {
    let points = (0..8).map(|k| (f64::from(k % 2) * 6.0, high * f64::from(k) / 7.0)).collect();
    let graphics = vec![Graphic::Path { points, closed: false, filled: false, dashed: false, width: 0.25, color: None }];
    let pins = pins.iter().map(|y| model::Pin { at: (0.0, *y), ..model::Pin::default() }).collect();
    Definition { key: format!("pdf.symbol_{number}"), name: format!("PDF {number}"), function, graphics, pins, ..Definition::default() }
}

/// Pages with these symbols by the number of their definition, each with a conductor from above.
fn plan(definitions: Vec<Definition>, pages: &[&[usize]]) -> Source {
    let mut src = Source { definitions: definitions.into_iter().map(|d| (d.key.clone(), d)).collect(), ..Source::default() };
    for (p, symbols) in pages.iter().enumerate() {
        let mut page = model::Page { name: (p + 1).to_string(), ..model::Page::default() };
        for (g, number) in symbols.iter().enumerate() {
            let x = 20.0 + 10.0 * g as f64;
            page.placements.push(Placement { id: format!("pdf-{p}-{g}"), definition: format!("pdf.symbol_{number}"), at: (x, 60.0), pin_names: vec![(g + 1).to_string()], ..Placement::default() });
            page.wires.push(model::Wire { id: format!("w{g}"), points: vec![(x, 40.0), (x, 60.0)], ..model::Wire::default() });
        }
        src.pages.push(page);
    }
    src
}

fn asked(src: &Source, doubts: Doubts) -> (Project, Vec<String>) {
    let mut prj = openecraft_import::output::project(src).unwrap().0;
    let told = add(&mut prj, src, &doubts);
    (prj, told)
}

fn questions(prj: &Project) -> Vec<&Question> {
    prj.review.comments.iter().filter_map(|c| c.question.as_ref()).collect()
}

fn ids(prj: &Project, places: &[(usize, usize)]) -> Vec<u64> {
    places.iter().map(|(p, s)| prj.pages[*p].symbols[*s].id).collect()
}

#[test]
fn a_plan_without_doubts_gets_no_comment() {
    let (prj, told) = asked(&plan(vec![definition(1, Function::Coil, 10.0, &[0.0])], &[&[1, 1]]), Doubts::default());
    assert!(prj.review.comments.is_empty() && told.is_empty());
}

#[test]
fn a_symbol_on_many_pages_is_one_question() {
    // The second symbol has one connection in use less, the third one is another symbol.
    let definitions = vec![definition(1, Function::Main, 10.0, &[0.0, 10.0]), definition(2, Function::Main, 10.0, &[0.0]), definition(3, Function::Main, 12.0, &[0.0])];
    let (prj, told) = asked(&plan(definitions, &[&[3, 1], &[2], &[1, 1]]), Doubts::default());
    let all = questions(&prj);
    assert_eq!(all.len(), 2);
    assert_eq!((all[0].kind, &all[0].items), (QuestionKind::Symbol, &ids(&prj, &[(0, 1), (1, 0), (2, 0), (2, 1)])));
    assert_eq!(all[1].items, ids(&prj, &[(0, 0)]));
    let first = &prj.review.comments[0];
    assert_eq!((first.page, first.pos), (prj.pages[0].id, prj.pages[0].symbols[1].pos));
    assert!(first.status == openecraft_core::review::Status::Open && first.rev == 1 && !first.text.is_empty());
    let used: HashSet<u64> = prj.pages.iter().flat_map(|p| p.symbols.iter().map(|s| s.id).chain(p.wires.iter().map(|w| w.id)).chain([p.id])).collect();
    assert!(prj.review.comments.iter().all(|c| !used.contains(&c.id)) && first.id != prj.review.comments[1].id);
    assert!(told[0].ends_with(": 2"), "{told:?}");
}

#[test]
fn lines_frames_and_symbols_without_a_wire_are_told_and_not_asked_about() {
    let definitions = vec![definition(1, Function::Main, 0.2, &[0.0]), definition(2, Function::Main, 60.0, &[0.0]), definition(3, Function::Main, 10.0, &[5.0]), definition(4, Function::Main, 10.0, &[0.0])];
    let (prj, told) = asked(&plan(definitions, &[&[1, 2, 3, 4]]), Doubts::default());
    assert_eq!(questions(&prj).iter().map(|q| q.items.clone()).collect::<Vec<_>>(), [ids(&prj, &[(0, 3)])]);
    assert!(told[1].contains('3'), "{told:?}");
}

#[test]
fn a_long_list_ends_with_what_settles_least() {
    let definitions = (1..=70).map(|k| definition(k, Function::Main, 5.0 + 0.2 * k as f64, &[0.0])).collect();
    let mut symbols: Vec<usize> = (1..=70).collect();
    symbols.push(70);
    let (prj, told) = asked(&plan(definitions, &[&symbols]), Doubts::default());
    let all = questions(&prj);
    assert_eq!((all.len(), &all[0].items), (SYMBOLS, &ids(&prj, &[(0, 69), (0, 70)])));
    assert!(told[1].contains("10"), "{told:?}");
}

fn wire(a: Point, b: Point) -> Wire {
    Wire { a, b, width: Default::default(), color: Default::default(), dashed: false, paths: Vec::new(), number: None, texts: Vec::new(), graphic: false }
}

/// A drawing of these conductors, each a net of its own.
fn drawing(lines: &[(Point, Point)]) -> (Drawing, Plan) {
    let nets = (0..lines.len()).map(|k| Net { wires: vec![k], ends: Vec::new(), real: true }).collect();
    let wiring = Wiring { wires: lines.iter().map(|l| wire(l.0, l.1)).collect(), nets, net_of: (0..lines.len()).collect(), ..Wiring::default() };
    let runs = lines.iter().enumerate().map(|(net, l)| Run { net, points: vec![place(l.0), place(l.1)], number: String::new() }).collect();
    (Drawing { wiring, ..Drawing::default() }, Plan { runs, ..Plan::default() })
}

fn with_lines(lines: &[(Point, Point)]) -> Source {
    let wires = lines.iter().enumerate().map(|(k, l)| model::Wire { id: k.to_string(), points: vec![(l.0[0], l.0[1]), (l.1[0], l.1[1])], ..model::Wire::default() }).collect();
    Source { pages: vec![model::Page { name: "1".into(), wires, ..model::Page::default() }], ..Source::default() }
}

#[test]
fn only_a_place_between_two_nets_is_asked_about_and_once() {
    let lines = [([20.0, 50.0], [80.0, 50.0]), ([50.0, 50.1], [50.0, 90.0]), ([20.0, 120.0], [80.0, 120.0])];
    let (mut d, plan) = drawing(&lines);
    let finding = |at: Point| Finding { doubt: Doubt::Connection, at, text: String::new() };
    d.wiring.findings = vec![finding([50.0, 50.0]), finding([50.1, 50.1]), finding([40.0, 120.0])];
    let of_page = of_page(&Page::default(), &d, &plan, &BTreeMap::new(), Style::Signed);
    assert_eq!((of_page.joins.len(), of_page.places), (1, 3));
    let (prj, told) = asked(&with_lines(&lines), Doubts { pages: vec![of_page], ..Doubts::default() });
    let all = questions(&prj);
    assert_eq!((all.len(), all[0].kind, all[0].points.len()), (1, QuestionKind::Connection, 2));
    let mut wires: Vec<u64> = prj.pages[0].wires.iter().filter(|w| w.a.y < 100.0).map(|w| w.id).collect();
    let mut items = all[0].items.clone();
    wires.sort_unstable();
    items.sort_unstable();
    assert_eq!(items, wires);
    assert!(told[1].contains('2'), "{told:?}");
}

#[test]
fn a_question_is_where_the_project_has_moved_its_page() {
    // What is drawn at the left of the sheet moves the page onto it.
    for (left, moved) in [(0.0, 0.0), (-40.0, 20.0)] {
        let lines = [([20.0 + left, 50.0], [80.0 + left, 50.0]), ([50.0 + left, 50.1], [50.0 + left, 90.0])];
        let joins = vec![([50.0 + left, 50.0], vec![[50.0 + left, 50.0], [50.0 + left, 50.1]])];
        let (prj, _) = asked(&with_lines(&lines), Doubts { pages: vec![OfPage { joins, places: 1, ..OfPage::default() }], ..Doubts::default() });
        let x = (50.0 + left + moved) as f32;
        assert_eq!(prj.review.comments[0].pos, p(x, 50.0));
        assert_eq!((questions(&prj)[0].items.len(), questions(&prj)[0].points[0].x), (2, x));
    }
}

#[test]
fn a_wire_is_asked_about_when_a_text_beside_it_looks_like_its_number() {
    let lines = [([20.0, 50.0], [80.0, 50.0]), ([20.0, 90.0], [80.0, 90.0])];
    let (mut d, plan) = drawing(&lines);
    let texts = |all: &[&str]| all.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    d.wiring.unnumbered = vec![(0, texts(&["3", "I103"])), (1, texts(&["1.5", "BK"]))];
    let page = of_page(&Page::default(), &d, &plan, &BTreeMap::new(), Style::Signed);
    let (prj, _) = asked(&with_lines(&lines), Doubts { pages: vec![page], ..Doubts::default() });
    let wire = prj.pages[0].wires.iter().find(|w| w.a.y < 60.0).unwrap().id;
    assert_eq!(questions(&prj), [&Question { kind: QuestionKind::Number, items: vec![wire], choices: texts(&["3", "I103"]), ..Question::default() }]);
    // Another wire of its net has one.
    d.wiring.wires[0].number = Some("I103".into());
    assert!(of_page(&Page::default(), &d, &plan, &BTreeMap::new(), Style::Signed).numbers.is_empty());
}

#[test]
fn numbers_of_wires_are_told_from_what_else_stands_beside_them() {
    for s in ["I103", "16L41", "118", "D147", "0V1", "6246"] {
        assert!(may_be_number(s), "{s}");
    }
    for s in ["1", "L1", "BK", "BU-16", "1.5", "2,5mm\u{b2}", "4x0.75", "22AWG", "1/L1", ".105", "PE", "Outputs"] {
        assert!(!may_be_number(s), "{s}");
    }
}

#[test]
fn symbols_beside_one_free_tag_are_asked_about_together() {
    let (mut d, mut plan) = drawing(&[([52.0, 20.0], [52.0, 50.0])]);
    let group = |y: f64| Group { frame: [50.0, y, 54.0, y + 4.0], pins: vec![Pin { at: [52.0, y], wire: Some(0), dir: None }], ..Group::default() };
    d.groups = vec![group(50.0), group(56.0), group(120.0)];
    plan.symbols = vec![true; 3];
    let page = Page { width: 420.0, height: 297.0, texts: vec![Text { text: "-F7".into(), at: [40.0, 55.0], width: 4.0, size: 2.5, ..Text::default() }], ..Page::default() };
    let tags = |tagged: &BTreeMap<usize, Tagged>| of_page(&page, &d, &plan, tagged, Style::Signed).tags;
    assert_eq!(tags(&BTreeMap::new()), [(0, vec!["-F7".to_string()]), (1, vec!["-F7".to_string()])]);
    // It is that of another symbol.
    assert!(tags(&BTreeMap::from([(2, Tagged { tag: "-F7".into(), ..Tagged::default() })])).is_empty());

    let ask = |src: &Source| {
        let page = OfPage { tags: tags(&BTreeMap::new()), ..OfPage::default() };
        asked(src, Doubts { pages: vec![page], ..Doubts::default() }).0
    };
    let mut src = plan_of_coils();
    let prj = ask(&src);
    assert_eq!(questions(&prj), [&Question { kind: QuestionKind::Tag, items: ids(&prj, &[(0, 0), (0, 1)]), choices: vec!["-F7".into()], ..Question::default() }]);
    // One tag for both would join their connections of one name.
    src.pages[0].placements[1].pin_names = vec!["1".into()];
    assert_eq!(questions(&ask(&src)).len(), 2);
}

fn plan_of_coils() -> Source {
    plan(vec![definition(1, Function::Coil, 10.0, &[0.0])], &[&[1, 1, 1]])
}

/// Two pages with ends of conductors at these heights, each with its name in the project.
fn with_ends(ends: [&[(f64, &str)]; 2]) -> Source {
    let end = Definition { key: INTERRUPTION.into(), name: "End".into(), function: Function::Interruption, pins: vec![model::Pin::default()], ..Definition::default() };
    let mut src = Source { definitions: [(end.key.clone(), end)].into_iter().collect(), ..Source::default() };
    for (p, all) in ends.into_iter().enumerate() {
        let mut page = model::Page { name: (p + 1).to_string(), ..model::Page::default() };
        for (k, (y, name)) in all.iter().enumerate() {
            page.placements.push(Placement { id: format!("pdf-{p}-i{k}"), definition: INTERRUPTION.into(), at: (100.0, *y), label: name.to_string(), ..Placement::default() });
            page.wires.push(model::Wire { id: format!("w{k}"), points: vec![(60.0, *y), (100.0, *y)], ..model::Wire::default() });
        }
        src.pages.push(page);
    }
    src
}

#[test]
fn ends_without_a_name_that_fit_several_are_one_question_and_the_others_are_told_with_their_reason() {
    let bundle = |ends: &[(usize, usize)], to: &[(usize, usize)]| crate::references::Bundle { name: "/1.9".into(), ends: ends.to_vec(), to: to.to_vec() };
    let src = with_ends([&[(40.0, ""), (50.0, ""), (90.0, ""), (100.0, "")], &[(40.0, ""), (50.0, "")]]);
    // The third end of the first page has no other one, the fourth has a name without another end.
    let doubts = Doubts { bundles: vec![bundle(&[(0, 0), (0, 1)], &[(1, 0), (1, 1)])], nameless: vec![(0, 0), (0, 1), (0, 2), (1, 0), (1, 1)], ..Doubts::default() };
    let (prj, told) = asked(&src, doubts);
    assert_eq!(questions(&prj), [&Question { kind: QuestionKind::Bundle, items: ids(&prj, &[(0, 0), (0, 1), (1, 0), (1, 1)]), asked: 2, choices: vec!["/1.9".into()], ..Question::default() }]);
    let reasons: Vec<&String> = told.iter().filter(|t| t.starts_with("Not asked where they go on")).collect();
    assert_eq!(reasons.len(), 2, "{told:?}");
    assert!(reasons[0].contains("no other end has their name") && reasons[0].contains(": 1 "), "{told:?}");
    assert!(reasons[1].contains("they have no name") && reasons[1].contains(": 1 "), "{told:?}");
    // An end that goes on already is not offered, so the question would not be complete.
    let src = with_ends([&[(40.0, ""), (50.0, "")], &[(40.0, ""), (50.0, "A")]]);
    assert!(questions(&asked(&src, Doubts { bundles: vec![bundle(&[(0, 0), (0, 1)], &[(1, 0), (1, 1)])], ..Doubts::default() }).0).is_empty());
}

#[test]
fn names_of_potentials_are_told_from_other_names() {
    use Potential::{Earth, Neutral, Phase, Plus, Zero};
    for (s, is) in [("PE", Earth), ("N", Neutral), ("2N", Neutral), ("L1", Phase('1')), ("2L3", Phase('3')), ("L1.4", Phase('1')), ("+24V", Plus(Some(24))), ("24 VDC", Plus(Some(24))), ("2L+", Plus(None)), ("0V", Zero), ("GND", Zero), ("1L-", Zero), ("24VTI", Plus(Some(24))), ("0VTI", Zero), ("48VT9", Plus(Some(48))), ("0VT9", Zero), ("48VCUV", Plus(Some(48)))] {
        assert_eq!(potential(s), Some(is), "{s}");
    }
    for s in ["", "1", "M", "COM", "L", "L4", "L12", "16L41", "L1.", "X1L1", "NC", "1N4", "IN1", "230V", "-24V", "0V1", "24V2", "24VAC", "24VAC1", "24VA", "230VTI", "24VSUPPLY", "24V-A", "VTI", "V", "BN"] {
        assert_eq!(potential(s), None, "{s}");
    }
    assert!(clash(Phase('1'), Phase('2')) && clash(Neutral, Earth) && clash(Zero, Plus(None)) && clash(Plus(Some(24)), Plus(Some(12))));
    assert!(!clash(Zero, Earth) && !clash(Neutral, Zero) && !clash(Plus(Some(24)), Plus(None)) && !clash(Earth, Earth));
}

#[test]
fn a_conductor_with_the_names_of_two_potentials_gets_a_remark() {
    let lines = [([20.0, 50.0], [80.0, 50.0]), ([20.0, 90.0], [80.0, 90.0]), ([20.0, 120.0], [80.0, 120.0])];
    let (mut d, mut plan) = drawing(&lines);
    plan.symbols = vec![false; 2];
    for (k, number) in ["L1", "0V", "L2"].into_iter().enumerate() {
        d.wiring.wires[k].number = Some(number.into());
    }
    let arrow = |net: usize, y: f64, target: &str, name: Option<&str>| Interruption { at: [80.0, y], target: target.into(), more: Vec::new(), name: name.map(Into::into), net, leaves: true, path: 0, texts: Vec::new() };
    // The second conductor is earthed, the third one a phase that goes to the connection L1 of a device.
    d.interruptions = vec![arrow(0, 50.0, "2L1/3.4", None), arrow(1, 90.0, "/3.5", Some("PE"))];
    d.groups = [50.0, 120.0].map(|y| Group { frame: [16.0, y - 2.0, 20.0, y + 2.0], pins: vec![Pin { at: [20.0, y], wire: Some(if y < 100.0 { 0 } else { 2 }), dir: None }], ..Group::default() }).into();
    let tagged = |first: &str| BTreeMap::from([(0, Tagged { names: vec![first.into()], ..Tagged::default() }), (1, Tagged { names: vec!["L1".into()], ..Tagged::default() })]);
    let page = |d: &Drawing, first: &str| of_page(&Page::default(), d, &plan, &tagged(first), Style::Signed);
    assert!(page(&d, "1").clashes.is_empty());
    let found = page(&d, "PE");
    assert_eq!(found.clashes, [([20.0, 50.0], ["L1".to_string(), "PE".to_string()])]);
    let (prj, told) = asked(&with_lines(&lines), Doubts { pages: vec![found], ..Doubts::default() });
    let [comment] = &prj.review.comments[..] else { panic!("{:?}", prj.review.comments) };
    assert!(comment.question.is_none() && comment.text.contains("L1") && comment.text.contains("PE"));
    assert_eq!((comment.page, comment.pos), (prj.pages[0].id, p(20.0, 50.0)));
    assert!(told[0].ends_with(": 1"), "{told:?}");
    // The name an arrow goes on to counts as well, a net that stays graphics does not.
    d.interruptions[0].target = "N/3.4".into();
    assert_eq!(page(&d, "1").clashes, [([80.0, 50.0], ["L1".to_string(), "N".to_string()])]);
    d.wiring.nets[0].real = false;
    assert!(page(&d, "1").clashes.is_empty());
}

#[test]
fn remarks_on_joined_potentials_leave_room_for_the_questions() {
    let lines = [([20.0, 50.0], [80.0, 50.0]), ([50.0, 50.1], [50.0, 90.0])];
    let doubts = |clashes: usize, joins: usize| {
        let clashes = (0..clashes).map(|k| ([20.0 + k as f64, 50.0], ["L1".to_string(), "PE".to_string()])).collect();
        let joins = vec![([50.0, 50.0], vec![[50.0, 50.0], [50.0, 50.1]]); joins];
        Doubts { pages: vec![OfPage { clashes, joins, ..OfPage::default() }], ..Doubts::default() }
    };
    let kinds = |prj: &Project| prj.review.comments.iter().map(|c| c.question.is_some()).collect::<Vec<_>>();
    let (prj, told) = asked(&with_lines(&lines), doubts(250, 60));
    assert_eq!(kinds(&prj), [vec![false; REMARKS], vec![true; 60], vec![false; MOST - REMARKS - 60]].concat());
    // The remarks keep their order, and those left out are told as what they are.
    let at: Vec<f32> = prj.review.comments.iter().filter(|c| c.question.is_none()).map(|c| c.pos.x).collect();
    assert!(at.is_sorted(), "{at:?}");
    assert!(told.iter().any(|t| t.starts_with("Not noted") && t.contains(": 110 ")), "{told:?}");
    assert!(!told.iter().any(|t| t.contains("settle least")), "{told:?}");
    // With more questions than there is room for, those that settle least are left out.
    let (prj, told) = asked(&with_lines(&lines), doubts(120, 130));
    assert_eq!(kinds(&prj), [vec![false; REMARKS], vec![true; MOST - REMARKS]].concat());
    assert!(told.iter().any(|t| t.contains("settle least: 30 ")) && told.iter().any(|t| t.contains(": 20 ")), "{told:?}");
    // A few remarks stand before all questions.
    assert_eq!(kinds(&asked(&with_lines(&lines), doubts(3, 2)).0), [false, false, false, true, true]);
}

#[test]
fn a_page_that_may_be_a_circuit_is_asked_about() {
    let page = |lines: usize| OfPage { maybe: (lines > 0).then_some(([30.0, 40.0], lines)), ..OfPage::default() };
    let src = |pages: usize| Source { pages: (0..pages).map(|k| model::Page { name: (k + 1).to_string(), ..model::Page::default() }).collect(), ..Source::default() };
    let (prj, told) = asked(&src(3), Doubts { pages: vec![page(0), page(4), page(9)], ..Doubts::default() });
    let on: Vec<(u64, bool)> = prj.review.comments.iter().map(|c| (c.page, c.question.is_none())).collect();
    assert_eq!(on, [(prj.pages[2].id, true), (prj.pages[1].id, true)]);
    assert_eq!(prj.review.comments[0].pos, p(30.0, 40.0));
    assert!(prj.review.comments[0].text.contains('9') && told[0].ends_with(": 2"), "{told:?}");
    // Of many pages only those with the most lines, the others are told.
    let (prj, told) = asked(&src(PAGES + 3), Doubts { pages: (0..PAGES + 3).map(|k| page(k + 3)).collect(), ..Doubts::default() });
    assert_eq!((prj.review.comments.len(), prj.review.comments[0].page), (PAGES, prj.pages[PAGES + 2].id));
    assert!(told.iter().any(|t| t.contains("symbol to symbol: 3 ")), "{told:?}");
}

#[test]
fn many_inputs_of_a_controller_on_one_conductor_get_one_remark() {
    let lines = [([20.0, 50.0], [80.0, 50.0]), ([20.0, 60.0], [80.0, 60.0]), ([20.0, 70.0], [80.0, 70.0]), ([20.0, 90.0], [80.0, 90.0])];
    let (mut d, mut plan) = drawing(&lines);
    plan.symbols = vec![false];
    d.wiring.net_of = vec![0, 0, 0, 3];
    let pin = |x: f64| Pin { at: [x, 50.0], wire: Some(0), dir: None };
    d.groups = vec![Group { pins: vec![pin(20.0), pin(80.0)], ..Group::default() }];
    let found = |d: &mut Drawing, numbers: [&str; 4], names: [&str; 2]| {
        d.wiring.wires.iter_mut().zip(numbers).for_each(|(w, n)| w.number = Some(n.into()));
        let tagged = BTreeMap::from([(0, Tagged { names: names.map(String::from).into(), ..Tagged::default() })]);
        of_page(&Page::default(), d, &plan, &tagged, Style::Signed).addresses
    };
    let five = found(&mut d, ["I8.0", "I8.1", "I8.12", "I8.2"], ["%I8.3", "%I8.4"]);
    let all = |names: &[&str]| names.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(five, [([50.0, 50.0], all(&["I8.0", "I8.1", "I8.12", "I8.3", "I8.4"]))]);
    let (prj, _) = asked(&with_lines(&lines), Doubts { pages: vec![OfPage { addresses: five, ..OfPage::default() }], ..Doubts::default() });
    let [comment] = &prj.review.comments[..] else { panic!("{:?}", prj.review.comments) };
    assert!(comment.question.is_none() && comment.text.contains("I8.0, I8.1, I8.12, I8.3, …"), "{}", comment.text);
    assert_eq!(comment.pos, p(50.0, 50.0));
    // One input at two connections, an output that is read back, terminals and other numbers of conductors.
    assert!(found(&mut d, ["I8.0", "I8.1", "I8.0", "I8.2"], ["%I8.1", ""]).is_empty());
    assert!(found(&mut d, ["Q4.0", "I8.0", "I8.1", "I8.2"], ["Q4.1", ""]).is_empty());
    assert!(found(&mut d, ["X3:1", "X3:2", "X3:3", "1"], ["1.1", "I103"]).is_empty());
    // A net that stays graphics.
    d.wiring.nets[0].real = false;
    assert!(found(&mut d, ["I8.0", "I8.1", "I8.2", "I8.3"], ["", ""]).is_empty());
}

#[test]
fn a_protective_conductor_on_one_net_with_a_phase_gets_a_remark() {
    // From a dot down to three terminals, with a text below each of them in the device.
    let lines = [([20.0, 50.0], [20.0, 60.0]), ([30.0, 40.0], [30.0, 60.0]), ([40.0, 50.0], [40.0, 60.0])];
    let (mut d, mut plan) = drawing(&lines);
    plan.symbols = vec![false; 3];
    d.wiring.net_of = vec![0; 3];
    d.groups = lines.iter().enumerate().map(|(k, l)| Group { pins: vec![Pin { at: l.1, wire: Some(k), dir: Some(Dir::Up) }], ..Group::default() }).collect();
    let page = |names: [&str; 3]| {
        let texts = names.iter().zip(lines).map(|(s, l)| Text { text: s.to_string(), at: [l.1[0] - 0.7, 63.5], width: 1.4, size: 2.0, sure: true, ..Text::default() }).collect();
        Page { width: 420.0, height: 297.0, texts, ..Page::default() }
    };
    let found = |d: &Drawing, names: [&str; 3], tagged: &BTreeMap<usize, Tagged>| {
        let of = of_page(&page(names), d, &plan, tagged, Style::Signed);
        (of.earthed, of.clashes.len())
    };
    let none = BTreeMap::new();
    let with = |at: Point, name: &str| (vec![(at, name.to_string())], 0);
    assert_eq!(found(&d, ["L", "N", "PE"], &none), with([40.0, 60.0], "L"));
    assert_eq!(found(&d, ["PE", "N", "L2"], &none), with([20.0, 60.0], "L2"));
    // The name of a connection counts before a text beyond it.
    let own = BTreeMap::from([(0, Tagged { names: vec!["U".into()], ..Tagged::default() })]);
    assert_eq!(found(&d, ["L", "N", "PE"], &own), (vec![], 0));
    // A neutral that is the protective conductor as well, a combined one, and no phase or no protective conductor.
    for names in [["N", "N", "PE"], ["L", "PEN", "PE"], ["L", "N", "N"], ["1", "2", "PE"], ["", "", ""]] {
        assert_eq!(found(&d, names, &none), (vec![], 0), "{names:?}");
    }
    // Drawn green, or green and yellow, between lines of other colours: with a neutral as well.
    for color in [[0, 170, 0], [100, 190, 30]] {
        d.wiring.wires[2].color = color;
        assert_eq!(found(&d, ["1", "N", "2"], &none), with([40.0, 55.0], "N"), "{color:?}");
        assert_eq!(found(&d, ["1", "PEN", "N"], &none), (vec![], 0));
        assert_eq!(found(&d, ["1", "2", "3"], &none), (vec![], 0));
    }
    // A plan that draws all of it green or yellow.
    d.wiring.wires[0].color = [0, 170, 0];
    d.wiring.wires[1].color = [255, 230, 0];
    assert_eq!(found(&d, ["1", "N", "2"], &none), (vec![], 0));
    d.wiring.wires[0].color = [0, 0, 255];
    let (earthed, _) = found(&d, ["1", "N", "2"], &none);
    let (prj, told) = asked(&with_lines(&lines), Doubts { pages: vec![OfPage { earthed, ..OfPage::default() }], ..Doubts::default() });
    let [comment] = &prj.review.comments[..] else { panic!("{:?}", prj.review.comments) };
    assert!(comment.question.is_none() && comment.text.contains("with N here"), "{}", comment.text);
    assert_eq!((comment.pos, told[0].ends_with(": 1")), (p(40.0, 55.0), true));
    // Two names that clash are told already.
    d.wiring.wires[0].number = Some("PE".into());
    d.wiring.wires[1].number = Some("N".into());
    assert_eq!(found(&d, ["", "", ""], &none), (vec![], 1));
    d.wiring.nets[0].real = false;
    assert_eq!(found(&d, ["L", "N", "PE"], &none), (vec![], 0));
}

#[test]
fn arrows_joined_by_their_name_alone_get_a_remark() {
    let src = with_lines(&[([20.0, 50.0], [80.0, 50.0])]);
    let page = |by_name| OfPage { by_name, ..OfPage::default() };
    let (prj, _) = asked(&src, Doubts { pages: vec![page(vec![([20.0, 50.0], "Motor on".into(), 0)])], ..Doubts::default() });
    let [comment] = &prj.review.comments[..] else { panic!("{:?}", prj.review.comments) };
    assert!(comment.text.starts_with("Motor on ") && comment.question.is_none());
    assert!(asked(&src, Doubts { pages: vec![page(Vec::new())], ..Doubts::default() }).0.review.comments.is_empty());
}
