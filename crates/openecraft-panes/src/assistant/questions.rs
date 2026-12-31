//! The questions of an import for the connected model, beside the window: the pictures of their places are drawn, a
//! few questions go with each request (`openecraft_assistant::questions`) and the suggestions read from the answers
//! wait until [`Analyst::note`] adds them to their questions. Nothing else here changes a project.

use super::{name_server, request, Settings};
use crate::app::edit_copy_as;
use crate::session::Session;
use openecraft_assistant::provider::{HttpRequest, Provider};
use openecraft_assistant::questions::{self, Answer, Asked, BATCH, SCALE};
use openecraft_client::ehttp;
use openecraft_core::analysis::Analysis;
use openecraft_core::engine::Origin;
use openecraft_core::model::Project;
use openecraft_core::review::{Question, Suggestion};
use openecraft_formats::page_image;
use openecraft_i18n::tr_fmt;
use std::collections::{BTreeSet, VecDeque};
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// The pictures of a batch, none for a question whose place cannot be drawn.
type Pictures = Vec<Option<Vec<u8>>>;

/// Bytes of an error answer that are read, at most: its message is at the start.
const ERROR_BYTES: usize = 100_000;

/// Minutes without a piece of the answer, and those of a whole answer, after which a request is given up: a model on this
/// computer may think long before it begins.
const SILENT: u32 = 5;
const WHOLE: u32 = 20;

/// Why a request is given up at `now`, by when it was sent and when the service was last heard from, in seconds.
fn late([sent, heard]: [f64; 2], now: f64) -> Option<String> {
    let limits = [(heard, SILENT), (sent, WHOLE)];
    let (_, minutes) = limits.into_iter().find(|(since, minutes)| now - since >= f64::from(*minutes) * 60.0)?;
    Some(tr_fmt!("The service gave no complete answer within {} minutes", minutes))
}

/// What the thread of the pictures and the requests deliver, with the number of the analysis or the request.
enum Event {
    Drawn(u64, Pictures),
    Status(u64, u16),
    Chunk(u64, Vec<u8>),
    End(u64),
    Failed(u64, String),
}

/// A suggestion read for the question of the comment `id`, as the question was when it was asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Noted {
    pub id: u64,
    pub question: Question,
    pub suggestion: Suggestion,
}

impl Noted {
    /// Whether the question is still open in `prj` and as it was asked, without a suggestion.
    pub fn fits(&self, prj: &Project) -> bool {
        prj.review.comment(self.id).filter(|c| !c.status.is_done()).and_then(|c| c.question.as_ref()) == Some(&self.question)
    }
}

/// How an analysis ended: the questions asked, the suggestions noted and why it stopped early.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub asked: usize,
    pub noted: usize,
    pub error: Option<String>,
}

struct Job {
    provider: Provider,
    key: String,
    /// The questions whose pictures are not drawn yet, a request each.
    waiting: VecDeque<Vec<Asked>>,
    drawn: VecDeque<(Vec<Asked>, Pictures)>,
    /// The questions of the request under way and its answer so far.
    sent: Option<(Vec<Asked>, Answer)>,
    /// An answer with an error status: its status and body so far.
    failed: Option<(u16, Vec<u8>)>,
    ended: bool,
    asked: usize,
}

#[derive(Default)]
pub struct Analyst {
    inbox: Arc<Mutex<Vec<Event>>>,
    /// The analysis whose pictures are wanted, and the request whose answer is.
    generation: Arc<AtomicU64>,
    sending: Arc<AtomicU64>,
    job: Option<Job>,
    /// When the request under way was sent and its service last heard from; none until the first look at it.
    times: Option<[f64; 2]>,
    /// The project (of the windows of the editor) the questions are of.
    project: Option<u32>,
    found: Vec<Noted>,
    /// Questions of the analysis whose place could not be drawn: the model is not asked about them.
    not_drawn: usize,
    /// Suggestions the editor noted with their questions.
    pub noted: usize,
    outcome: Option<Outcome>,
}

/// The pictures of the places of `batch`; each page is drawn once.
fn draw(prj: &Project, an: &Analysis, batch: &[Asked]) -> Pictures {
    let mut out: Pictures = vec![None; batch.len()];
    let pages: BTreeSet<usize> = batch.iter().map(|a| a.page).filter(|page| *page < prj.pages.len()).collect();
    for page in pages {
        let of: Vec<usize> = (0..batch.len()).filter(|i| batch[*i].page == page).collect();
        let areas: Vec<_> = of.iter().map(|i| batch[*i].area).map(|r| [r.min.x, r.min.y, r.max.x, r.max.y]).collect();
        if let Ok(pictures) = page_image::crops(prj, an, page, &areas, SCALE) {
            for (i, picture) in of.into_iter().zip(pictures) {
                out[i] = picture;
            }
        }
    }
    out
}

impl Analyst {
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    /// How many questions of the project `project` were asked about so far, and of how many, while an analysis runs.
    pub fn progress(&self, project: u32) -> Option<(usize, usize)> {
        let job = self.job.as_ref().filter(|_| self.project == Some(project))?;
        let batches = job.waiting.iter().chain(job.drawn.iter().map(|d| &d.0)).chain(job.sent.iter().map(|s| &s.0));
        Some((job.asked.saturating_sub(batches.map(Vec::len).sum()), job.asked))
    }

    /// Stops an analysis whose service is no longer one of `settings`, or when the user agrees to requests no more.
    pub fn follow(&mut self, settings: &Settings) {
        let allowed = |job: &Job| settings.consent && settings.providers.iter().any(|p| p.id == job.provider.id);
        if self.job.as_ref().is_some_and(|job| !allowed(job)) {
            self.stop();
        }
    }

    /// The project whose questions were asked last.
    pub fn project(&self) -> Option<u32> {
        self.project
    }

    /// Stops the analysis: no further request is made, the answer under way is not wanted.
    pub fn stop(&mut self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        self.sending.fetch_add(1, Ordering::SeqCst);
        self.inbox.lock().unwrap().clear();
        (self.job, self.times) = (None, None);
    }

    /// The project of a window was closed or another one took its place: its questions are asked no further and what
    /// was suggested for them is dropped.
    pub fn forget_project(&mut self, project: u32) {
        if self.project == Some(project) {
            self.stop();
            self.found.clear();
            (self.project, self.outcome) = (None, None);
        }
    }

    /// Asks the model of `provider` about the open questions of `prj`, the project `project` of the editor. Gives how
    /// many it asks; without any nothing starts. On the desktop the pictures are drawn beside the window.
    pub fn start(&mut self, ctx: &egui::Context, project: u32, prj: &Project, provider: Provider, key: String) -> usize {
        self.stop();
        let asked = questions::asked(prj);
        if asked.is_empty() {
            return 0;
        }
        let waiting: VecDeque<Vec<Asked>> = asked.chunks(BATCH).map(<[Asked]>::to_vec).collect();
        (self.project, self.noted, self.outcome) = (Some(project), 0, None);
        self.found.clear();
        self.not_drawn = 0;
        if openecraft_ui::io::threads() {
            let generation = self.generation.load(Ordering::SeqCst);
            let (inbox, ctx, current, prj, batches) = (self.inbox.clone(), ctx.clone(), self.generation.clone(), prj.clone(), waiting.clone());
            openecraft_ui::io::background(move || {
                let an = openecraft_analysis::builtin_analysis(&prj);
                for batch in &batches {
                    if current.load(Ordering::SeqCst) != generation {
                        return;
                    }
                    let pictures = draw(&prj, &an, batch);
                    inbox.lock().unwrap().push(Event::Drawn(generation, pictures));
                    ctx.request_repaint();
                }
            });
        }
        self.job = Some(Job { provider, key, waiting, drawn: VecDeque::new(), sent: None, failed: None, ended: false, asked: asked.len() });
        asked.len()
    }

    /// Sends a request; its answer streams into the inbox.
    fn send(&self, ctx: &egui::Context, req: HttpRequest) {
        let number = self.sending.fetch_add(1, Ordering::SeqCst) + 1;
        let (inbox, ctx, current) = (self.inbox.clone(), ctx.clone(), self.sending.clone());
        if let Some(why) = openecraft_client::encryption::refused(&req.url) {
            inbox.lock().unwrap().push(Event::Failed(number, why));
            ctx.request_repaint();
            return;
        }
        name_server(&req.url);
        openecraft_client::pins::connect_again(&req.url);
        openecraft_client::stream(request(req), move |part| {
            if current.load(Ordering::SeqCst) != number {
                return ControlFlow::Break(());
            }
            let event = match part {
                Ok(ehttp::streaming::Part::Response(r)) => Event::Status(number, r.status),
                Ok(ehttp::streaming::Part::Chunk(bytes)) if bytes.is_empty() => Event::End(number),
                Ok(ehttp::streaming::Part::Chunk(bytes)) => Event::Chunk(number, bytes),
                Err(e) => Event::Failed(number, e),
            };
            let end = matches!(event, Event::End(_) | Event::Failed(..));
            inbox.lock().unwrap().push(event);
            ctx.request_repaint();
            if end { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        });
    }

    /// The next step of the analysis: takes what was delivered, reads an answer that ended and sends the next request.
    /// Where pictures are not drawn beside the window (the browser), those of one request are drawn here from `prj`
    /// with its analysis `an`, once that is there.
    pub fn poll(&mut self, ctx: &egui::Context, prj: &Project, an: Option<&Analysis>) {
        self.poll_at(ctx, prj, an, ctx.input(|i| i.time));
    }

    /// [`Analyst::poll`] at the time `now` in seconds.
    fn poll_at(&mut self, ctx: &egui::Context, prj: &Project, an: Option<&Analysis>, now: f64) {
        let events = std::mem::take(&mut *self.inbox.lock().unwrap());
        let (generation, number) = (self.generation.load(Ordering::SeqCst), self.sending.load(Ordering::SeqCst));
        let Some(job) = &mut self.job else { return };
        let times = self.times.get_or_insert([now; 2]);
        if events.iter().any(|e| matches!(e, Event::Status(n, _) | Event::Chunk(n, _) if *n == number)) {
            times[1] = now;
        }
        let mut error = None;
        for e in events {
            match e {
                Event::Drawn(g, pictures) if g == generation => {
                    if let Some(batch) = job.waiting.pop_front() {
                        job.drawn.push_back((batch, pictures));
                    }
                }
                Event::Status(n, status) if n == number && !(200..300).contains(&status) => job.failed = Some((status, Vec::new())),
                Event::Chunk(n, bytes) if n == number => match (&mut job.failed, &mut job.sent) {
                    (Some((_, body)), _) => {
                        let room = ERROR_BYTES.saturating_sub(body.len());
                        body.extend(bytes.into_iter().take(room));
                    }
                    (None, Some((_, answer))) => match answer.feed(&bytes) {
                        Ok(true) => {}
                        // Longer than a list of suggestions: the rest is not read.
                        Ok(false) => {
                            self.sending.fetch_add(1, Ordering::SeqCst);
                            job.ended = true;
                        }
                        Err(e) => error = Some(e),
                    },
                    (None, None) => {}
                },
                Event::End(n) if n == number => job.ended = true,
                Event::Failed(n, e) if n == number => error = Some(tr_fmt!("The service cannot be reached: {}", e)),
                Event::Drawn(..) | Event::Status(..) | Event::Chunk(..) | Event::End(_) | Event::Failed(..) => {}
            }
        }
        if std::mem::take(&mut job.ended) {
            match (job.failed.take(), job.sent.take()) {
                (Some((status, body)), _) => error = Some(job.provider.error_message(status, &body)),
                (None, Some((batch, answer))) => match answer.finish() {
                    Ok(text) => {
                        let by = if job.provider.model.trim().is_empty() { job.provider.name.clone() } else { job.provider.model.trim().to_string() };
                        for f in questions::parse(&batch, &text) {
                            let Some(asked) = batch.iter().find(|a| a.id == f.id) else { continue };
                            self.found.push(Noted { id: f.id, question: asked.question.clone(), suggestion: Suggestion { answer: f.answer, reason: f.reason, by: by.clone() } });
                        }
                    }
                    Err(e) => error = Some(e),
                },
                (None, None) => {}
            }
        }
        if error.is_none() && job.sent.is_none() {
            if job.drawn.is_empty() && !openecraft_ui::io::threads() {
                if let (Some(an), Some(batch)) = (an, job.waiting.pop_front()) {
                    let pictures = draw(prj, an, &batch);
                    job.drawn.push_back((batch, pictures));
                }
            }
            match job.drawn.pop_front() {
                Some((batch, pictures)) => {
                    self.not_drawn += pictures.iter().filter(|p| p.is_none()).count();
                    let asks = questions::request(&job.provider, &job.key, &batch, &pictures);
                    if let Some((_, held)) = &asks {
                        job.sent = Some((held.clone(), Answer::new(job.provider.kind.wire())));
                        self.times = None;
                    }
                    ctx.request_repaint();
                    if let Some((req, _)) = asks {
                        self.send(ctx, req);
                    }
                    return;
                }
                None if !job.waiting.is_empty() => return,
                None => {}
            }
        } else if error.is_none() {
            error = late(*times, now);
            if error.is_none() {
                // Nothing comes from a service that is silent: look at the time again.
                ctx.request_repaint_after(std::time::Duration::from_secs(10));
                return;
            }
        }
        // Everything is asked and answered, or a request failed: the suggestions read so far stay.
        let asked = job.asked;
        if error.is_none() && self.not_drawn > 0 {
            error = Some(tr_fmt!("Places that could not be drawn as pictures: {}. This can happen on a very large page", self.not_drawn));
        }
        self.stop();
        self.outcome = Some(Outcome { asked, noted: 0, error });
    }

    /// The suggestions of the project `project` that are read and not noted with their questions yet.
    pub fn waiting(&self, project: u32) -> usize {
        if self.project == Some(project) { self.found.len() } else { 0 }
    }

    /// Notes the suggestions read with their questions, as one step made by an agent. They wait while an edit goes on
    /// (`busy`, or one still open), which the step would cut in two, and while there are steps to redo, which it would
    /// drop, unless the user wants them `now`. A refusal ends the analysis, as the next ones would be refused too.
    pub fn note(&mut self, session: &mut Session, busy: bool, now: bool) -> Result<(), String> {
        if !now && (busy || session.has_open_ops() || session.history.can_redo()) {
            return Ok(());
        }
        let found: Vec<Noted> = self.take_found().into_iter().filter(|n| n.fits(&session.prj)).collect();
        if found.is_empty() {
            return Ok(());
        }
        let noted = edit_copy_as(session, Origin::Mcp, "answer_question", |prj| {
            found.iter().try_for_each(|n| openecraft_core::questions::suggest(prj, n.id, n.suggestion.clone()))
        });
        match &noted {
            Ok(()) => self.noted += found.len(),
            Err(_) => {
                self.stop();
                self.outcome = None;
            }
        }
        noted
    }

    /// The suggestions read since the last call.
    pub fn take_found(&mut self) -> Vec<Noted> {
        std::mem::take(&mut self.found)
    }

    /// How the analysis ended, once: with the suggestions noted ([`Analyst::noted`]), so a good end is told when none
    /// waits any more.
    pub fn take_outcome(&mut self) -> Option<Outcome> {
        let outcome = self.outcome.take_if(|o| o.error.is_some() || self.found.is_empty())?;
        Some(Outcome { noted: self.noted, ..outcome })
    }
}

#[cfg(test)]
mod tests;
