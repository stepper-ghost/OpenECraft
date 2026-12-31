use super::*;
use openecraft_assistant::chat::Wire;
use openecraft_assistant::provider::Kind;
use openecraft_core::geom::p;
use openecraft_core::review::{Comment, QuestionKind};

/// A page with two wires that cross and the question whether they are joined.
fn project() -> (Project, u64) {
    let mut prj = Project::default();
    let page = prj.pages[0].id;
    for (a, b) in [(p(100.0, 40.0), p(140.0, 40.0)), (p(120.0, 20.0), p(120.0, 60.0))] {
        let id = prj.new_id();
        prj.pages[0].wires.push(openecraft_core::model::Wire { id, a, b, ..Default::default() });
    }
    let id = prj.new_id();
    let question = Question { kind: QuestionKind::Connection, points: vec![p(120.0, 40.0)], ..Default::default() };
    prj.review.comments.push(Comment { id, rev: 1, page, pos: p(120.0, 40.0), text: "Joined?".into(), question: Some(question), ..Default::default() });
    (prj, id)
}

fn local() -> Provider {
    let mut provider = Provider::new(Kind::Ollama, "o");
    provider.model = "vision".into();
    provider
}

/// An analysis that sent the questions of `prj` and waits for the answer.
fn sent(prj: &Project) -> Analyst {
    let asked = questions::asked(prj);
    let job = Job { provider: local(), key: String::new(), waiting: VecDeque::new(), drawn: VecDeque::new(), sent: Some((asked.clone(), Answer::new(Wire::OpenAi))), failed: None, ended: false, asked: asked.len() };
    Analyst { job: Some(job), project: Some(1), ..Default::default() }
}

fn chunk(content: &str) -> Vec<u8> {
    format!("data: {}\n\n", serde_json::json!({ "choices": [{ "delta": { "content": content } }] })).into_bytes()
}

#[test]
fn the_places_of_a_batch_are_drawn_and_one_that_is_not_there_has_no_picture() {
    let (prj, _) = project();
    let an = openecraft_analysis::builtin_analysis(&prj);
    let mut asked = questions::asked(&prj);
    asked.push(Asked { page: 7, ..asked[0].clone() });
    let pictures = draw(&prj, &an, &asked);
    assert!(pictures[0].as_ref().is_some_and(|png| png.starts_with(b"\x89PNG")) && pictures[1].is_none());
}

#[test]
fn nothing_starts_without_a_question_and_a_stopped_analysis_is_gone() {
    let ctx = egui::Context::default();
    let mut analyst = Analyst::default();
    assert_eq!(analyst.start(&ctx, 1, &Project::default(), local(), String::new()), 0);
    assert!(!analyst.running() && analyst.project().is_none());
    let (prj, _) = project();
    // No frame follows here, so no request is sent.
    assert_eq!(analyst.start(&ctx, 1, &prj, local(), String::new()), 1);
    assert!(analyst.running() && analyst.project() == Some(1));
    analyst.stop();
    assert!(!analyst.running() && analyst.take_outcome().is_none());
}

#[test]
fn the_suggestions_of_an_answer_wait_for_the_editor_and_fit_only_the_question_as_asked() {
    let (prj, id) = project();
    let ctx = egui::Context::default();
    let mut analyst = sent(&prj);
    let number = analyst.sending.load(Ordering::SeqCst);
    let answer = format!("[{{\"id\": {id}, \"answer\": \"not_joined\", \"reason\": \"No dot\"}}, {{\"id\": {id}0, \"answer\": \"joined\"}}]");
    analyst.inbox.lock().unwrap().extend([Event::Status(number, 200), Event::Chunk(number, chunk(&answer)), Event::Chunk(number + 1, chunk("]")), Event::End(number)]);
    analyst.poll(&ctx, &prj, None);
    let found = analyst.take_found();
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].id, &found[0].suggestion), (id, &Suggestion { answer: "not_joined".into(), reason: "No dot".into(), by: "vision".into() }));
    assert!(!analyst.running(), "nothing is left to ask");
    analyst.noted = 1;
    assert_eq!(analyst.take_outcome(), Some(Outcome { asked: 1, noted: 1, error: None }));
    assert!(analyst.take_outcome().is_none() && analyst.take_found().is_empty());
    // Another question came to have the id, or the question got a suggestion or an answer since.
    assert!(found[0].fits(&prj));
    let changed = |f: fn(&mut Comment)| {
        let mut other = prj.clone();
        f(&mut other.review.comments[0]);
        other
    };
    assert!(!found[0].fits(&changed(|c| c.question.as_mut().unwrap().points.clear())));
    assert!(!found[0].fits(&changed(|c| c.question.as_mut().unwrap().suggestion = Some(Suggestion::default()))));
    assert!(!found[0].fits(&changed(|c| c.status = openecraft_core::review::Status::Resolved)));
    assert!(!found[0].fits(&Project::default()));
}

#[test]
fn an_error_of_the_service_ends_the_analysis_with_its_message() {
    let (prj, _) = project();
    let ctx = egui::Context::default();
    let mut analyst = sent(&prj);
    let number = analyst.sending.load(Ordering::SeqCst);
    analyst.inbox.lock().unwrap().extend([Event::Status(number, 400), Event::Chunk(number, br#"{"error":{"message":"The model takes no pictures"}}"#.to_vec()), Event::End(number)]);
    analyst.poll(&ctx, &prj, None);
    let outcome = analyst.take_outcome().unwrap();
    assert!(outcome.error.is_some_and(|e| e.contains("The model takes no pictures")) && analyst.take_found().is_empty() && !analyst.running());
}

/// A session with an open question and an analysis that read the suggestion `not_joined` for it.
fn suggested() -> (Session, Analyst) {
    let (prj, id) = project();
    let question = prj.review.comments[0].question.clone().unwrap();
    let suggestion = Suggestion { answer: "not_joined".into(), reason: "No dot".into(), by: "vision".into() };
    let analyst = Analyst { project: Some(1), found: vec![Noted { id, question, suggestion }], outcome: Some(Outcome { asked: 1, noted: 0, error: None }), ..Default::default() };
    (Session::new(prj, None), analyst)
}

fn has_suggestion(session: &Session) -> bool {
    session.prj.review.comments[0].question.as_ref().unwrap().suggestion.is_some()
}

fn rename(prj: &mut Project) -> Result<(), String> {
    prj.info.name = "Renamed".into();
    Ok(())
}

#[test]
fn a_suggestion_waits_for_the_end_of_an_edit() {
    let (mut session, mut analyst) = suggested();
    let steps = session.history.undo_steps();
    analyst.note(&mut session, true, false).unwrap();
    crate::app::open_copy(&mut session, rename).unwrap();
    analyst.note(&mut session, false, false).unwrap();
    assert!(session.has_open_ops() && !has_suggestion(&session), "the edit goes on");
    assert_eq!((analyst.waiting(1), analyst.waiting(2), session.history.undo_steps()), (1, 0, steps));
    assert!(analyst.take_outcome().is_none(), "told once the suggestions are there");
    session.commit(true);
    analyst.note(&mut session, false, false).unwrap();
    assert!(has_suggestion(&session));
    assert_eq!((analyst.waiting(1), session.history.undo_steps()), (0, steps + 2), "the edit is one step");
    let txn = &session.history.log().entries().last().unwrap().txn;
    assert_eq!((txn.command.as_str(), txn.origin), ("answer_question", Origin::Mcp));
    assert_eq!(analyst.take_outcome(), Some(Outcome { asked: 1, noted: 1, error: None }));
}

#[test]
fn a_suggestion_leaves_the_steps_to_redo_unless_the_user_wants_it_now() {
    for now in [false, true] {
        let (mut session, mut analyst) = suggested();
        crate::app::edit_copy(&mut session, "rename_project", rename).unwrap();
        session.undo();
        analyst.note(&mut session, false, false).unwrap();
        assert!(session.history.can_redo() && !has_suggestion(&session) && analyst.waiting(1) == 1);
        if !now {
            session.redo();
            assert_eq!(session.prj.info.name, "Renamed");
        }
        analyst.note(&mut session, false, now).unwrap();
        assert!(has_suggestion(&session) && !session.history.can_redo() && analyst.waiting(1) == 0);
    }
}

#[test]
fn a_refused_suggestion_ends_the_analysis() {
    let (mut session, mut analyst) = suggested();
    analyst.found[0].suggestion.answer = "no answer of the question".into();
    analyst.job = sent(&session.prj).job;
    assert!(analyst.note(&mut session, false, false).is_err());
    assert!(!analyst.running() && analyst.waiting(1) == 0 && analyst.take_outcome().is_none() && !has_suggestion(&session));
}

/// The events of a request whose answer goes on.
fn deliver(analyst: &Analyst, events: impl IntoIterator<Item = fn(u64) -> Event>) {
    let number = analyst.sending.load(Ordering::SeqCst);
    analyst.inbox.lock().unwrap().extend(events.into_iter().map(|e| e(number)));
}

#[test]
fn a_service_that_goes_silent_ends_the_analysis_and_says_so() {
    let (prj, _) = project();
    let ctx = egui::Context::default();
    let mut analyst = sent(&prj);
    let silent = f64::from(SILENT) * 60.0;
    analyst.poll_at(&ctx, &prj, None, 1000.0);
    analyst.poll_at(&ctx, &prj, None, 999.0 + silent);
    assert!(analyst.running());
    // What is heard gives it the time anew, an event of a request before does not.
    deliver(&analyst, [(|n| Event::Status(n, 200)) as fn(u64) -> Event]);
    analyst.poll_at(&ctx, &prj, None, 999.0 + silent);
    deliver(&analyst, [(|n| Event::Chunk(n + 1, Vec::new())) as fn(u64) -> Event]);
    analyst.poll_at(&ctx, &prj, None, 998.0 + 2.0 * silent);
    assert!(analyst.running());
    analyst.poll_at(&ctx, &prj, None, 999.0 + 2.0 * silent);
    let outcome = analyst.take_outcome().unwrap();
    assert!(outcome.error.is_some_and(|e| e.contains(&SILENT.to_string())) && !analyst.running());
}

#[test]
fn an_answer_that_never_ends_is_given_up() {
    assert_eq!(late([0.0, 0.0], 60.0), None);
    let whole = f64::from(WHOLE) * 60.0;
    assert_eq!(late([0.0, whole - 1.0], whole - 1.0), None);
    assert!(late([0.0, whole - 1.0], whole).is_some_and(|e| e.contains(&WHOLE.to_string())));
}

#[test]
fn the_progress_of_an_analysis_is_known_until_it_is_stopped() {
    let (prj, _) = project();
    let ctx = egui::Context::default();
    let mut analyst = sent(&prj);
    let batch = questions::asked(&prj);
    let job = analyst.job.as_mut().unwrap();
    (job.asked, job.waiting) = (4, VecDeque::from([batch.clone()]));
    job.drawn.push_back((batch, vec![None]));
    assert_eq!((analyst.progress(1), analyst.progress(2)), (Some((1, 4)), None));
    analyst.found.push(Noted { id: 1, question: Question::default(), suggestion: Suggestion::default() });
    let sending = analyst.sending.load(Ordering::SeqCst);
    analyst.stop();
    assert_eq!((analyst.progress(1), analyst.waiting(1)), (None, 1), "what was suggested stays");
    // The answer under way is not wanted any more and nothing further is sent.
    analyst.poll_at(&ctx, &prj, None, 0.0);
    assert!(!analyst.running() && analyst.sending.load(Ordering::SeqCst) == sending + 1);
}

#[test]
fn an_analysis_ends_with_the_service_or_the_consent_taken_away() {
    let (prj, _) = project();
    let connected = Settings { consent: true, providers: vec![local()], ..Default::default() };
    let mut analyst = sent(&prj);
    analyst.follow(&connected);
    assert!(analyst.running());
    analyst.follow(&Settings { providers: Vec::new(), ..connected.clone() });
    assert!(!analyst.running());
    let mut analyst = sent(&prj);
    analyst.follow(&Settings { consent: false, ..connected });
    assert!(!analyst.running());
}

#[test]
fn questions_without_a_picture_are_told_at_the_end() {
    let (prj, _) = project();
    let ctx = egui::Context::default();
    let mut analyst = sent(&prj);
    let job = analyst.job.as_mut().unwrap();
    // Nothing is sent for a batch without a picture.
    (job.sent, job.drawn) = (None, VecDeque::from([(questions::asked(&prj), vec![None])]));
    analyst.poll_at(&ctx, &prj, None, 0.0);
    analyst.poll_at(&ctx, &prj, None, 0.0);
    let outcome = analyst.take_outcome().unwrap();
    assert!(outcome.error.is_some_and(|e| e.contains("pictures: 1.")) && !analyst.running());
    assert_eq!(analyst.sending.load(Ordering::SeqCst), 1, "only the stop at the end");
}

#[test]
fn an_error_answer_without_an_end_does_not_fill_the_memory() {
    let (prj, _) = project();
    let ctx = egui::Context::default();
    let mut analyst = sent(&prj);
    analyst.inbox.lock().unwrap().extend([Event::Status(0, 500), Event::Chunk(0, vec![b'x'; ERROR_BYTES - 1]), Event::Chunk(0, vec![b'x'; ERROR_BYTES])]);
    analyst.poll_at(&ctx, &prj, None, 0.0);
    assert_eq!(analyst.job.as_ref().unwrap().failed.as_ref().unwrap().1.len(), ERROR_BYTES);
}
