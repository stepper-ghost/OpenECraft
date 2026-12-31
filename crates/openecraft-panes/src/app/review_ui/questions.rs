//! The questions of an import in the Review pane: the picture of a symbol with the functions it can have, the possible
//! tags, numbers and ends, and the step that answers. After an answer the next question is shown. What an assistant
//! suggests is shown with its reason; accepted, it is the answer of the person who clicked, checked like any other.

use super::{edit_copy, ReviewOut, ReviewUi};
use crate::editor::{symbol_icon, Editor};
use crate::session::Session;
use openecraft_core::model::Project;
use openecraft_core::properties::find_symbol;
use openecraft_core::questions::{self, Answered};
use openecraft_core::review::{Comment, Question, QuestionKind};
use openecraft_core::structure::page_full_name;
use openecraft_i18n::{tr, tr_fmt};
use openecraft_ui::icons::{self, Icon};
use std::collections::BTreeMap;

/// What is typed and shown for the question selected.
#[derive(Default)]
pub struct QuestionUi {
    /// The comment it is for: another one starts anew.
    of: u64,
    /// The tag or number typed.
    pub answer: String,
    /// The text the functions are searched by.
    pub find: String,
    /// The ends of a bundle with those chosen for them.
    pairs: BTreeMap<u64, u64>,
    /// The place Show goes to next, counted through all placements.
    place: usize,
}

/// Where a question is: the page, the item to select (0: none) and the place on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub page: usize,
    pub item: u64,
    pub at: openecraft_core::geom::P,
}

/// The places of a question, for Show: its symbols, else the marker of its comment.
pub fn places(prj: &Project, c: &Comment, q: &Question) -> Vec<Place> {
    let item = |id: &u64| find_symbol(prj, *id).map(|(page, s)| Place { page, item: *id, at: s.pos });
    let items: Vec<Place> = match q.kind {
        QuestionKind::Symbol | QuestionKind::Tag => q.items.iter().filter_map(item).collect(),
        QuestionKind::Continuation => q.items.iter().take(1).filter_map(item).collect(),
        QuestionKind::Bundle => questions::sides(q).0.iter().filter_map(item).collect(),
        QuestionKind::Connection | QuestionKind::Number => Vec::new(),
    };
    if !items.is_empty() {
        return items;
    }
    prj.pages.iter().position(|pg| pg.id == c.page).map(|page| Place { page, item: 0, at: c.pos }).into_iter().collect()
}

impl ReviewUi {
    /// Lists the open questions of the import on all pages and selects the first. Gives their number; without any the
    /// pane stays as it is.
    pub fn show_questions(&mut self, prj: &Project) -> usize {
        let n = questions::open(prj).count();
        if n > 0 {
            (self.questions, self.all_pages) = (true, true);
            let first = questions::open(prj).next().map(|(c, _)| c.id);
            self.select(first.map(openecraft_core::review::Hit::Comment));
        }
        n
    }
}

/// The open question after the comment `id` in the order of the list, else the first one.
fn next_question(prj: &Project, id: u64) -> Option<(&Comment, &Question)> {
    let at = |id: u64| prj.review.comments.iter().position(|c| c.id == id && !c.deleted);
    let here = at(id);
    questions::open(prj).find(|(c, _)| at(c.id) > here).or_else(|| questions::open(prj).next())
}

/// Answers the question of the comment `id`, without an answer dismisses it, as one undo step.
pub fn answer_step(session: &mut Session, id: u64, answer: Option<&str>) -> Result<Answered, String> {
    let mut done = Answered::default();
    edit_copy(session, "answer_question", |prj| {
        match answer {
            Some(text) => done = questions::answer(prj, id, text)?,
            None => questions::dismiss(prj, id)?,
        }
        Ok(())
    })?;
    Ok(done)
}

/// What accepting the suggestions did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accepted {
    pub done: usize,
    pub notes: Vec<String>,
    /// The comment whose suggestion was refused, and why: the ones after it were not tried.
    pub refused: Option<(u64, String)>,
}

/// Whether the suggestion may be accepted with others at once. One that joins wires a person reads by itself: a wrong
/// connection is worse than an open question.
pub fn at_once(q: &Question) -> bool {
    q.suggestion.is_some() && !matches!(q.kind, QuestionKind::Connection | QuestionKind::Continuation | QuestionKind::Bundle)
}

/// Answers the open questions with their suggestions in the order of the list, but for those about joined wires. Each
/// is a step of its own, and the first answer that is refused ends it.
pub fn accept_all(session: &mut Session) -> Accepted {
    let mut out = Accepted::default();
    loop {
        // An answer can settle further questions: the next one is looked up anew.
        let next = questions::open(&session.prj).filter(|(_, q)| at_once(q)).find_map(|(c, q)| Some((c.id, q.suggestion.as_ref()?.answer.clone())));
        let Some((id, answer)) = next else { return out };
        match answer_step(session, id, Some(&answer)) {
            Ok(done) => {
                out.done += 1;
                out.notes.extend(done.notes);
            }
            Err(e) => {
                out.refused = Some((id, e));
                return out;
            }
        }
    }
}

/// An answer as the pane names it: a function by its name, the answers of a connection and of all ends in words.
fn shown_answer(q: &Question, answer: &str) -> String {
    match q.kind {
        QuestionKind::Symbol => questions::offered().into_iter().find(|d| d.key == answer).map_or_else(|| answer.to_string(), |d| d.title()),
        QuestionKind::Connection if answer == questions::JOINED => tr("Joined").to_string(),
        QuestionKind::Connection if answer == questions::NOT_JOINED => tr("Not joined").to_string(),
        QuestionKind::Continuation if answer == questions::ALL => tr("All of them").to_string(),
        _ => answer.to_string(),
    }
}

/// Shows a place on the pages.
fn go(editor: &mut Editor, out: &mut ReviewOut, place: Place) {
    (out.page, out.item) = (Some(place.page), place.item);
    if place.item == 0 {
        editor.zoom = editor.zoom.max(3.0);
        editor.center_on = Some(place.at);
    }
}

/// The card of the open question `q` of the comment `c`.
pub(super) fn question_card(session: &mut Session, editor: &mut Editor, st: &mut ReviewUi, ui: &mut egui::Ui, (c, q): (&Comment, &Question), out: &mut ReviewOut) {
    let form = &mut st.question;
    if form.of != c.id {
        *form = QuestionUi { of: c.id, ..Default::default() };
    }
    let mut answer = None;
    let mut dismiss = false;
    openecraft_ui::ui_kit::card(ui, |ui| {
        openecraft_ui::ui_kit::card_header(ui, tr("Question of the import"));
        ui.label(&c.text);
        let shown = places(&session.prj, c, q);
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!shown.is_empty(), egui::Button::new(tr("Show"))).on_hover_text(tr("Shows the place on the page, with each click the next one")).clicked() {
                go(editor, out, shown[form.place % shown.len()]);
                form.place += 1;
            }
            ui.weak(tr_fmt!("Places it settles: {}", questions::places(&session.prj, q)));
        });
        ui.add_space(4.0);
        let mut accepted = None;
        if let Some(s) = &q.suggestion {
            ui.horizontal_wrapped(|ui| {
                ui.strong(tr_fmt!("Suggestion: {}", shown_answer(q, &s.answer)));
                if ui.button(tr("Accept")).on_hover_text(tr("Answers the question with the suggestion. An answer that would connect or separate anything else is refused")).clicked() {
                    accepted = Some(s.answer.clone());
                }
            });
            let why: Vec<&str> = [s.by.as_str(), s.reason.as_str()].into_iter().filter(|text| !text.is_empty()).collect();
            if !why.is_empty() {
                ui.weak(why.join(": "));
            }
            ui.add_space(4.0);
        }
        answer = match q.kind {
            QuestionKind::Symbol => functions(&session.prj, q, form, ui),
            QuestionKind::Tag => typed(q, form, tr("Device tag"), ui),
            QuestionKind::Number => typed(q, form, tr("Wire number"), ui),
            QuestionKind::Connection => connection(ui),
            QuestionKind::Continuation => ends(&session.prj, editor, q, out, ui),
            QuestionKind::Bundle => bundle(&session.prj, editor, q, form, out, ui),
        };
        answer = accepted.or(answer.take());
        openecraft_ui::ui_kit::hairline(ui);
        dismiss = icons::text_button(ui, Icon::Delete, tr("Dismiss")).on_hover_text(tr("Closes the question; the drawing stays as it is")).clicked();
    });
    if answer.is_none() && !dismiss {
        return;
    }
    match answer_step(session, c.id, answer.as_deref()) {
        Ok(done) => {
            out.notes.extend(done.notes);
            let next = next_question(&session.prj, c.id).map(|(next, q)| (next.id, places(&session.prj, next, q).first().copied()));
            match next {
                Some((id, place)) => {
                    st.select(Some(openecraft_core::review::Hit::Comment(id)));
                    if let Some(place) = place {
                        go(editor, out, place);
                    }
                }
                None => out.notes.push(tr("All questions of the import are answered").into()),
            }
        }
        Err(e) => out.errors.push(e),
    }
}

/// The picture of the symbol and the functions it can have, those asked for most first.
fn functions(prj: &Project, q: &Question, form: &mut QuestionUi, ui: &mut egui::Ui) -> Option<String> {
    if let Some((_, s)) = q.items.iter().find_map(|id| find_symbol(prj, *id)) {
        symbol_icon(ui, prj, &s.sym, egui::vec2(120.0, 80.0));
    }
    ui.add(egui::TextEdit::singleline(&mut form.find).hint_text(tr("Search…")).desired_width(f32::INFINITY));
    let find = form.find.trim().to_lowercase();
    let mut chosen = None;
    egui::ScrollArea::vertical().id_salt("question_functions").max_height(240.0).show(ui, |ui| {
        for def in questions::offered() {
            let (title, group) = (def.title(), def.category.title());
            if !find.is_empty() && ![title.as_str(), group, def.key.as_str()].iter().any(|text| text.to_lowercase().contains(&find)) {
                continue;
            }
            if ui.selectable_label(false, &title).on_hover_text(group).clicked() {
                chosen = Some(def.key.clone());
            }
        }
    });
    chosen
}

/// The texts found in the drawing as buttons and a field for another one.
fn typed(q: &Question, form: &mut QuestionUi, hint: &str, ui: &mut egui::Ui) -> Option<String> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        for text in &q.choices {
            if ui.button(text).clicked() {
                chosen = Some(text.clone());
            }
        }
    });
    openecraft_ui::ui_kit::row_from_right(ui, |ui| {
        let ready = !form.answer.trim().is_empty();
        let sent = ui.add_enabled(ready, egui::Button::new(tr("Answer"))).clicked();
        let width = ui.available_width().max(80.0);
        let field = ui.add(egui::TextEdit::singleline(&mut form.answer).hint_text(hint).desired_width(width));
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ready && (sent || entered) {
            chosen = Some(form.answer.trim().to_string());
        }
    });
    chosen
}

fn connection(ui: &mut egui::Ui) -> Option<String> {
    let mut chosen = None;
    ui.horizontal_wrapped(|ui| {
        for (answer, title) in [(questions::JOINED, tr("Joined")), (questions::NOT_JOINED, tr("Not joined"))] {
            if ui.button(title).clicked() {
                chosen = Some(answer.to_string());
            }
        }
    });
    chosen
}

/// An end by its page and its place there, and where to show it.
fn end_at(prj: &Project, id: u64) -> Option<(String, Place)> {
    let (page, end) = find_symbol(prj, id)?;
    let name = tr_fmt!("Page {}", page_full_name(&prj.pages[page]));
    Some((format!("{name} · {:.0} / {:.0} mm", end.pos.x, end.pos.y), Place { page, item: id, at: end.pos }))
}

/// The ends asked about, each with a list of those it may go on at. One chosen for another end is not offered again, and
/// an end without a choice stays as it is.
fn bundle(prj: &Project, editor: &mut Editor, q: &Question, form: &mut QuestionUi, out: &mut ReviewOut, ui: &mut egui::Ui) -> Option<String> {
    let (asked, others) = questions::sides(q);
    for &id in asked {
        let Some((title, place)) = end_at(prj, id) else { continue };
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("Show")).clicked() {
                go(editor, out, place);
            }
            ui.label(title);
            let before = form.pairs.get(&id).copied();
            let mut chosen = before;
            let of = |id: Option<u64>| id.and_then(|id| end_at(prj, id));
            egui::ComboBox::from_id_salt(("question_end", id)).selected_text(of(before).map_or_else(|| "–".to_string(), |e| e.0)).show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, "–");
                for &other in others.iter().filter(|o| before == Some(**o) || !form.pairs.values().any(|p| p == *o)) {
                    if let Some((title, _)) = end_at(prj, other) {
                        ui.selectable_value(&mut chosen, Some(other), title);
                    }
                }
            });
            if chosen != before {
                match chosen {
                    Some(other) => form.pairs.insert(id, other),
                    None => form.pairs.remove(&id),
                };
                if let Some((_, place)) = of(chosen) {
                    go(editor, out, place);
                }
            }
        });
    }
    let ready = !form.pairs.is_empty();
    let sent = ui.add_enabled(ready, egui::Button::new(tr("Answer"))).clicked();
    sent.then(|| form.pairs.iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join(" "))
}

/// The ends the line may go on at, each with a button that shows it.
fn ends(prj: &Project, editor: &mut Editor, q: &Question, out: &mut ReviewOut, ui: &mut egui::Ui) -> Option<String> {
    let mut chosen = None;
    for &id in q.items.iter().skip(1) {
        let Some((title, place)) = end_at(prj, id) else { continue };
        ui.horizontal_wrapped(|ui| {
            if ui.button(title).on_hover_text(tr("The line goes on here")).clicked() {
                chosen = Some(id.to_string());
            }
            if ui.button(tr("Show")).clicked() {
                go(editor, out, place);
            }
        });
    }
    if q.items.len() > 2 && ui.button(tr("All of them")).on_hover_text(tr("All these ends belong together")).clicked() {
        chosen = Some(questions::ALL.to_string());
    }
    chosen
}

#[cfg(test)]
mod tests;
