use super::super::super::testkit::click;
use super::super::review_pane;
use super::*;
use crate::test_steps::{one_step, refused};
use openecraft_core::geom::p;
use openecraft_core::model::{SymbolInst, Wire};
use openecraft_core::review::Hit;
use openecraft_core::symbols::Func;

/// The demo with an interruption end on each of three pages and three questions: what `coil` is (`symbol`), whether two
/// wires are joined and where the first end goes on.
fn asked() -> (Session, [u64; 3], [u64; 3]) {
    let mut prj = openecraft_core::sample::demo_project();
    let shape = |key: &str, func: Func, points: &[openecraft_core::geom::P]| openecraft_core::symlib::UserSymbol {
        key: key.into(),
        name: key.into(),
        func,
        pins: points.iter().enumerate().map(|(i, pos)| openecraft_core::symlib::UserPin { pos: *pos, label: (i + 1).to_string(), ..Default::default() }).collect(),
        ..Default::default()
    };
    prj.symbols.push(shape("user:pdf.symbol_1", Func::Main { mirror: false }, &[p(0.0, -5.0), p(0.0, 5.0)]));
    prj.symbols.push(shape("user:pdf.interruption", Func::Interruption, &[p(0.0, 0.0)]));
    let page = openecraft_core::model::Page::new(prj.new_id(), "900", "", openecraft_core::model::PageKind::Schematic);
    let id = page.id;
    prj.pages.push(page);
    let i = prj.pages.len() - 1;
    let mut place = |sym: &str, tag: &str, x: f32| {
        let mut s = SymbolInst { id: prj.new_id(), sym: sym.into(), pos: p(x, 50.0), ..Default::default() };
        s.set_tag(tag);
        let id = s.id;
        prj.pages[i].symbols.push(s);
        id
    };
    let symbol = place("user:pdf.symbol_1", "-K901", 50.0);
    let ends = [100.0, 120.0, 140.0].map(|x| place("user:pdf.interruption", "", x));
    let wires = [(p(200.0, 40.0), p(240.0, 40.0)), (p(220.0, 20.0), p(220.0, 60.0))].map(|(a, b)| {
        let id = prj.new_id();
        prj.pages[i].wires.push(Wire { id, a, b, ..Default::default() });
        id
    });
    prj.pages[i].values.set_explicit_wire_junctions(true);
    let mut ask = |kind, items: &[u64], pos| {
        let comment = prj.new_id();
        let question = Question { kind, items: items.to_vec(), points: vec![pos], ..Default::default() };
        prj.review.comments.push(Comment { id: comment, rev: 1, page: id, pos, text: format!("Question {kind:?}"), question: Some(question), ..Default::default() });
        comment
    };
    let questions = [ask(QuestionKind::Symbol, &[symbol], p(50.0, 50.0)), ask(QuestionKind::Connection, &wires, p(220.0, 40.0)), ask(QuestionKind::Continuation, &ends, p(100.0, 50.0))];
    (Session::new(prj, None), questions, ends)
}

#[test]
fn an_answer_is_one_step_and_a_refused_one_none() {
    let (mut session, [symbol, joined, _], _) = asked();
    refused(&mut session, |s| answer_step(s, symbol, Some("no such function")));
    one_step(&mut session, "answer_question", |s| answer_step(s, symbol, Some("fn.coil")).unwrap());
    one_step(&mut session, "answer_question", |s| answer_step(s, joined, None).unwrap());
    refused(&mut session, |s| answer_step(s, joined, Some(questions::JOINED)));
    assert_eq!(questions::open(&session.prj).count(), 1);
}

#[test]
fn an_answer_leads_to_the_next_question() {
    let (mut session, [symbol, joined, on], ends) = asked();
    let (ctx, mut editor, mut st) = (egui::Context::default(), Editor::default(), ReviewUi::default());
    assert_eq!(st.show_questions(&session.prj), 3);
    assert!(st.questions && st.all_pages && st.selected == Some(Hit::Comment(symbol)));
    let page = session.prj.pages.len() - 1;
    // Only what is searched for is listed.
    st.question.of = symbol;
    st.question.find = "fn.coil".into();
    let title = openecraft_core::functions::builtin_def("fn.coil").unwrap().title();
    let out = click(&ctx, &title, egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    // The place of a connection is shown, as no item stands for it.
    assert_eq!((st.selected, out.page, out.item, editor.center_on), (Some(Hit::Comment(joined)), Some(page), 0, Some(p(220.0, 40.0))));
    let out = click(&ctx, "Not joined", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert_eq!((st.selected, out.item), (Some(Hit::Comment(on)), ends[0]));
    let out = click(&ctx, "All of them", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(out.errors.is_empty() && !out.notes.is_empty());
    assert_eq!(questions::open(&session.prj).count(), 0);
}

#[test]
fn the_ends_chosen_for_a_bundle_are_its_answer() {
    let (session, [symbol, joined, on], ends) = asked();
    let mut prj = Project::clone(&session.prj);
    prj.review.comments.retain(|c| ![symbol, joined].contains(&c.id));
    let c = prj.review.comments.iter_mut().find(|c| c.id == on).unwrap();
    let q = c.question.as_mut().unwrap();
    (q.kind, q.asked) = (QuestionKind::Bundle, 1);
    let c = c.clone();
    let q = c.question.clone().unwrap();
    assert_eq!(places(&prj, &c, &q).iter().map(|p| p.item).collect::<Vec<_>>(), [ends[0]]);
    assert!(!at_once(&q));
    let mut session = Session::new(prj, None);
    let (ctx, mut editor, mut st) = (egui::Context::default(), Editor::default(), ReviewUi::default());
    assert_eq!(st.show_questions(&session.prj), 1);
    st.question.of = on;
    st.question.pairs = BTreeMap::from([(ends[0], ends[2])]);
    let out = click(&ctx, "Answer", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    let name = |id: u64| find_symbol(&session.prj, id).unwrap().1.label.clone();
    assert!(!name(ends[0]).is_empty() && name(ends[0]) == name(ends[2]) && name(ends[1]).is_empty());
    assert_eq!(questions::open(&session.prj).count(), 0);
}

#[test]
fn questions_and_comments_of_people_are_listed_apart() {
    let (mut session, ..) = asked();
    let page = session.prj.pages[0].id;
    let mut prj = Project::clone(&session.prj);
    openecraft_core::review::add_comment(&mut prj, page, p(1.0, 1.0), "ann", "2026-12-24", "Check the fuse");
    session = Session::new(prj, None);
    let (ctx, mut editor) = (egui::Context::default(), Editor::default());
    let mut st = ReviewUi { all_pages: true, ..Default::default() };
    // `click` gives up when the text is not drawn.
    click(&ctx, "Comments (1 open)", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    click(&ctx, "Questions of the import (3 open)", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(st.questions, "the switch");
}

#[test]
fn show_goes_through_the_places_of_a_question() {
    let (session, [symbol, joined, on], ends) = asked();
    let of = |id: u64| {
        let c = session.prj.review.comments.iter().find(|c| c.id == id).unwrap();
        places(&session.prj, c, c.question.as_ref().unwrap())
    };
    assert_eq!(of(symbol).len(), 1);
    assert_eq!((of(joined)[0].item, of(joined)[0].at), (0, p(220.0, 40.0)));
    assert_eq!(of(on).iter().map(|p| p.item).collect::<Vec<_>>(), [ends[0]]);
    // A project without questions leaves the pane as it is.
    let mut st = ReviewUi::default();
    assert_eq!(st.show_questions(&openecraft_core::sample::demo_project()), 0);
    assert!(!st.questions && st.selected.is_none());
}

/// [`asked`] with a suggestion for each question. With `across` the wires are suggested to be joined and another wire
/// was drawn through the place since: joining there is refused.
fn suggested(across: bool) -> (Session, [u64; 3], [u64; 3]) {
    let (session, ids, ends) = asked();
    let mut prj = Project::clone(&session.prj);
    let [symbol, joined, on] = ids;
    for (id, answer) in [(symbol, "fn.coil".to_string()), (joined, if across { questions::JOINED } else { questions::NOT_JOINED }.to_string()), (on, questions::ALL.to_string())] {
        questions::suggest(&mut prj, id, openecraft_core::review::Suggestion { answer, reason: "As the picture shows".into(), by: "model".into() }).unwrap();
    }
    if across {
        let (id, page) = (prj.new_id(), prj.pages.len() - 1);
        prj.pages[page].wires.push(Wire { id, a: p(200.0, 20.0), b: p(240.0, 60.0), ..Default::default() });
    }
    (Session::new(prj, None), ids, ends)
}

#[test]
fn a_suggestion_is_shown_with_its_reason_and_accepted_with_a_click() {
    let (mut session, [symbol, joined, _], _) = suggested(false);
    let (ctx, mut editor, mut st) = (egui::Context::default(), Editor::default(), ReviewUi::default());
    assert_eq!(st.show_questions(&session.prj), 3);
    // Nothing is answered by the suggestions themselves.
    assert_eq!(questions::open(&session.prj).count(), 3);
    let title = openecraft_core::functions::builtin_def("fn.coil").unwrap().title();
    click(&ctx, &format!("Suggestion: {title}"), egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    click(&ctx, "model: As the picture shows", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert_eq!(questions::open(&session.prj).count(), 3, "the texts are no buttons");
    // The first text is the button above the list, the second the one of the card.
    let out = one_step(&mut session, "answer_question", |session| {
        super::super::super::testkit::click_nth(&ctx, "Accept", 1, egui::PointerButton::Primary, egui::Modifiers::NONE, &mut |ui| review_pane(session, &mut editor, &mut st, "", ui))
    });
    assert!(out.errors.is_empty(), "{:?}", out.errors);
    assert!(questions::open(&session.prj).all(|(c, _)| c.id != symbol));
    assert_eq!(st.selected, Some(Hit::Comment(joined)), "the next question");
}

#[test]
fn suggestions_about_joined_wires_are_not_accepted_at_once() {
    let (mut session, [_, joined, on], _) = suggested(false);
    let steps = session.history.undo_steps();
    let done = accept_all(&mut session);
    assert_eq!((done.done, done.refused), (1, None));
    assert_eq!(session.history.undo_steps(), steps + 1);
    assert_eq!(questions::open(&session.prj).map(|(c, _)| c.id).collect::<Vec<_>>(), [joined, on]);
    assert!(questions::open(&session.prj).all(|(_, q)| q.suggestion.is_some()));
    // Each by itself is an answer like any other, and one that joins more than asked is refused.
    let (mut session, [_, joined, _], _) = suggested(true);
    assert!(answer_step(&mut session, joined, Some(questions::JOINED)).is_err());
    assert_eq!(questions::open(&session.prj).count(), 3);
}

#[test]
fn accepting_all_suggestions_stops_at_the_first_one_that_is_refused() {
    let (session, [symbol, ..], _) = suggested(false);
    // As a changed file may hold it: no function the question offers.
    let mut prj = Project::clone(&session.prj);
    let c = prj.review.comments.iter_mut().find(|c| c.id == symbol).unwrap();
    c.question.as_mut().unwrap().suggestion.as_mut().unwrap().answer = "no function".into();
    let mut session = Session::new(prj, None);
    let (ctx, mut editor, mut st) = (egui::Context::default(), Editor::default(), ReviewUi::default());
    st.show_questions(&session.prj);
    let out = click(&ctx, "Accept all suggestions (1)", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert_eq!((out.errors.len(), st.selected), (1, Some(Hit::Comment(symbol))));
    assert_eq!(questions::open(&session.prj).count(), 3);
}

#[test]
fn suggestions_that_wait_for_the_steps_to_redo_can_be_asked_for() {
    let (mut session, ..) = asked();
    let (ctx, mut editor) = (egui::Context::default(), Editor::default());
    let mut st = ReviewUi { suggestions_waiting: 2, ..Default::default() };
    let frame = super::super::super::testkit::frame;
    let shown = |texts: Vec<(String, egui::Rect)>| texts.iter().any(|(text, _)| text == "Add the suggestions now");
    // They are noted at the end of the edit: nothing to ask.
    assert!(!shown(frame(&ctx, Vec::new(), &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui)).1));
    edit_copy(&mut session, "rename_project", |prj| {
        prj.info.name = "Renamed".into();
        Ok(())
    })
    .unwrap();
    session.undo();
    let out = click(&ctx, "Add the suggestions now", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(out.note_suggestions && session.history.can_redo());
}

#[test]
fn an_analysis_under_way_is_shown_and_stopped_with_a_click() {
    let (mut session, ..) = asked();
    let (ctx, mut editor) = (egui::Context::default(), Editor::default());
    let mut st = ReviewUi { analysis: Some((6, 20)), ..Default::default() };
    let out = click(&ctx, "6 of 20 done", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(!out.stop_analysis, "the text is no button");
    let out = click(&ctx, "Stop the analysis", egui::Modifiers::NONE, &mut |ui| review_pane(&mut session, &mut editor, &mut st, "", ui));
    assert!(out.stop_analysis);
}
