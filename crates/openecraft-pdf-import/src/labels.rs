//! Reads the texts beside the end of a wire that goes on elsewhere: its name and where it goes on.

use crate::page::{dist, round_to, Point, Rect, Text};
use crate::references::sheet_number;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Farthest the reference stands from the end of the wire.
const REFERENCE_DISTANCE: f64 = 8.0;
const NAME_LENGTH: usize = 20;
/// To and from another sheet.
const WORDS: [&str; 6] = ["VERS", "DE", "TO", "FROM", "NACH", "VON"];
/// How far from the end of a conductor the line of a ladder diagram stands that it goes on at: from one that is shown
/// broken off, and from any other. How much nearer it is than another one, and how far its name is from the end.
const LINE_AT_BREAK: f64 = 4.0;
const LINE_AT_END: f64 = 1.0;
const LINE_CLEAR: f64 = 0.3;
const LINE_NAME: f64 = 2.5;
const LINE_DIGITS: std::ops::RangeInclusive<usize> = 2..=7;
/// Farthest a name without a reference stands.
const LONE_NAME_DISTANCE: f64 = 4.0;
/// A field of a sheet in brackets: the digits of its column.
const FIELD_DIGITS: usize = 2;
/// A name in the line of the arrow: how far its baseline is off and how far it stands away.
const ROW_OFFSET: f64 = 1.0;
const ROW_DISTANCE: f64 = 15.0;
/// How far the references of arrows below each other stand off them, compared with each other.
const OFFSET_SPREAD: f64 = 3.0;
/// How many arrows with their reference at the same place show that it belongs there, and how exactly.
const STEADY: usize = 3;
const STEADY_OFF: f64 = 0.3;
/// Widest gap between the pieces of a line of text.
const PIECE_GAP: f64 = 1.5;
/// The name on the axis of a conductor: how far from the point of the arrow.
const AXIS_DISTANCE: f64 = 5.0;
/// How far the point of an arrow into a conductor lies beyond its end at least.
const INTO: f64 = 0.5;
/// A reference right beyond the open end of a conductor that has no arrow: how far from the end it begins, and how far its
/// middle is off the line of the conductor.
const BEYOND_END: std::ops::RangeInclusive<f64> = -0.2..=2.5;
const BEYOND_BAR: std::ops::RangeInclusive<f64> = -0.2..=4.0;
const OFF_LINE: f64 = 0.35;
/// A name that stands on a level conductor: how far from its end, and how far its baseline is above it, in sizes of the
/// text. The reference beyond the arrow: how far from the end it begins, and how far its middle is off the conductor.
const ON_CONDUCTOR: std::ops::RangeInclusive<f64> = -0.5..=4.0;
const ABOVE: std::ops::RangeInclusive<f64> = 0.0..=0.35;
const PAST_ARROW: std::ops::RangeInclusive<f64> = -0.3..=6.0;
const OFF_MIDDLE: f64 = 0.15;
/// Overlap allowed between a name and the reference beside it, in millimetres.
const ROW_OVERLAP: f64 = 0.2;
/// References above, below and under each other: their gap and overlap in sizes of the text.
const STACK_GAP: f64 = 0.4;
const STACK_OVERLAP: f64 = 0.3;
/// A reference is not larger than its name.
const REFERENCE_SIZE: f64 = 1.05;
const COLUMN_DIGITS: usize = 5;
/// Labels of several lines: how far a part may be, how close their frames are, how close the first is.
const BLOCK_RADIUS: f64 = 16.0;
const BLOCK_EDGE: f64 = 1.0;
const BLOCK_START: f64 = 4.0;

/// A line of text joined from its pieces.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub at: Point,
    pub width: f64,
    pub angle: f64,
    pub size: f64,
    /// The texts of the page it consists of.
    pub ids: Vec<usize>,
}

/// What stands at the end of a wire.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// Where the wire goes on; empty when nothing says so.
    pub target: String,
    /// Further places the same end goes on to.
    pub more: Vec<String>,
    pub name: Option<String>,
    pub ids: Vec<usize>,
}

/// Distance of a point from the line between two others.
pub fn from_line(p: Point, a: Point, b: Point) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let n = d[0] * d[0] + d[1] * d[1];
    let t = if n == 0.0 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / n).clamp(0.0, 1.0) };
    dist(p, [a[0] + t * d[0], a[1] + t * d[1]])
}

fn digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

/// `12.3`, a sheet and a column.
fn place(s: &str) -> bool {
    s.split_once('.').is_some_and(|(a, b)| digits(a) && digits(b))
}

/// `2.0/A` or `2.0:A`, a sheet, a column and the letter of a row: the first two. Before a colon the place may also stand
/// behind a `/`, as in `/2.0:A` and `=K1/2.0:A`.
pub fn before_row(s: &str) -> Option<(&str, &str)> {
    let s = s.trim();
    let row = |b: &str| b.len() == 1 && b.starts_with(|c: char| c.is_ascii_uppercase());
    let behind = |a: &str| a.split_once('/').map_or(place(a), |(head, a)| (head.is_empty() || is_structure(head.trim_end())) && place(a.trim_start()));
    s.rsplit_once('/').filter(|(a, b)| place(a) && row(b)).or_else(|| s.rsplit_once(':').filter(|(a, b)| behind(a) && row(b)))
}

/// A reference like `/2.2` or `=S1/12.3` is in the text.
fn refers(s: &str) -> bool {
    before_row(s).is_some() || s.match_indices('/').any(|(k, _)| s[k + 1..].trim_start().starts_with(|c: char| c.is_ascii_digit()))
}

/// The whole text is a reference: `2.1`, `/2.1`, `=K1/2.1`, `2.1:A`.
fn is_reference(s: &str) -> bool {
    let s = before_row(s).filter(|_| s.contains(':')).map_or(s, |p| p.0);
    let head = s.trim_end_matches(|c: char| c.is_ascii_digit());
    let Some(before) = head.strip_suffix('.').filter(|_| head.len() < s.len()) else { return false };
    let head = before.trim_end_matches(|c: char| c.is_ascii_digit());
    if head.len() == before.len() {
        return false;
    }
    let head = head.trim_end();
    let head = head.strip_suffix('/').unwrap_or(head).trim_end();
    head.is_empty() || is_structure(head)
}

/// `=K1` or `+S1`, not the voltage `+24VDC`.
fn is_structure(s: &str) -> bool {
    s.starts_with(['=', '+']) && !s.contains(|c: char| c.is_whitespace() || c == '/') && !is_voltage(s)
}

/// `+24VDC`, `+24`.
pub fn is_voltage(s: &str) -> bool {
    s.strip_prefix('+').is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()) && (digits(s) || s.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('V')))
}

/// The name of a signal: `-L0:D`, `=K1-L0:D`.
fn is_name(s: &str) -> bool {
    let tail = |s: &str| s.len() > 1 && !s.contains(char::is_whitespace);
    if s.starts_with(['=', '+']) {
        return s.match_indices('-').any(|(k, _)| !s[..k].contains(|c: char| c.is_whitespace() || c == '/') && tail(&s[k..]));
    }
    s.starts_with('-') && tail(s)
}

/// `-N1 /`: the place where it goes on is missing.
fn without_target(s: &str) -> bool {
    s.trim_end().strip_suffix('/').is_some_and(|h| h.ends_with(char::is_whitespace) && !h.trim_end().is_empty())
}

/// `2.1 / -L0:2B`: the reference stands first.
fn target_first(s: &str) -> bool {
    s.split_once(" / ").map(|p| p.0.trim()).is_some_and(|l| is_reference(l) && !is_structure(l))
}

/// `NAME / (4C)`, `(4C) / NAME`: a name, and the field where it goes on in brackets, its column and its row. Which sheet the
/// field is on it does not say, so it joins nothing by itself.
fn with_field(s: &str) -> Option<(&str, &str)> {
    let (a, b) = s.trim().split_once(" / ").map(|(a, b)| (a.trim(), b.trim()))?;
    let field = |s: &str| {
        let inner = s.strip_prefix('(').and_then(|s| s.strip_suffix(')'));
        let column = inner.and_then(|s| s.strip_suffix(|c: char| c.is_ascii_uppercase()));
        column.is_some_and(|c| digits(c) && c.len() <= FIELD_DIGITS)
    };
    let name = |s: &str| lettered(s) && !s.contains(['/', '(', ')']);
    match (field(a), field(b)) {
        (true, false) if name(b) => Some((b, a)),
        (false, true) if name(a) => Some((a, b)),
        _ => None,
    }
}

/// `+P1 /1.6`: the place and the reference there.
fn placed(s: &str) -> Option<String> {
    let (a, b) = s.trim().split_once('/')?;
    let (head, b) = (a.trim_end(), b.trim());
    let to = b.split_once(':').filter(|_| before_row(b).is_some()).map_or(b, |t| t.0);
    (is_structure(head) && head.len() < a.len() && place(to)).then(|| format!("{head}/{b}"))
}

/// With a letter, or a voltage such as `+24`.
fn lettered(s: &str) -> bool {
    s.contains(|c: char| c.is_ascii_alphabetic()) || s.trim().strip_prefix(['+', '-']).is_some_and(digits)
}

/// `11-A1`, `/11.A1`, a sheet, a row and a column: `11.1/A`.
fn row_first(s: &str) -> Option<String> {
    let s = s.trim();
    let (sheet, field) = s.strip_prefix('/').map_or_else(|| s.split_once('-'), |s| s.split_once('.'))?;
    let column = field.strip_prefix(|c: char| c.is_ascii_uppercase())?;
    (digits(sheet) && digits(column) && column.len() <= 2).then(|| format!("{sheet}.{column}/{}", &field[..1]))
}

/// `to 1105`, `from 200019`: the line of a ladder diagram where the conductor goes on, and whether it leads there.
pub fn ladder_line(s: &str) -> Option<(u32, bool)> {
    let (word, line) = s.trim().split_once(' ')?;
    let leaves = if word.eq_ignore_ascii_case("to") { true } else if word.eq_ignore_ascii_case("from") { false } else { return None };
    let line = line.trim();
    (digits(line) && LINE_DIGITS.contains(&line.len())).then(|| line.parse().ok().map(|n| (n, leaves)))?
}

/// The line of a ladder diagram that stands at the end of a conductor, with the name in the same type beside it, and
/// whether the conductor leads there. Whether the drawing has such lines the references of all sheets tell.
pub fn at_ladder_line(p: Point, lines: &[Line], texts: &[Text], broken: bool) -> Option<(Label, bool)> {
    let away = |l: &Line| {
        let r = l.ids.iter().map(|k| texts[*k].bounds()).reduce(crate::page::union)?;
        Some((r[0] - p[0]).max(p[0] - r[2]).max(0.0).hypot((r[1] - p[1]).max(p[1] - r[3]).max(0.0)))
    };
    let reach = if broken { LINE_AT_BREAK } else { LINE_AT_END };
    let mut near: Vec<(f64, &Line, bool)> = lines.iter().filter_map(|l| Some((l, ladder_line(&l.text)?.1))).filter_map(|(l, leaves)| Some((away(l)?, l, leaves))).filter(|n| n.0 <= reach).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let (first, line, leaves) = *near.first()?;
    if near.get(1).is_some_and(|n| n.0 - first < LINE_CLEAR) {
        return None;
    }
    let alike = |l: &Line| (l.angle - line.angle).abs() < 1.0 && (l.size - line.size).abs() <= 0.05 * line.size && l.text.contains(char::is_alphabetic) && ladder_line(&l.text).is_none();
    let name = lines.iter().filter(|l| alike(l)).filter_map(|l| Some((away(l)?, l))).filter(|n| n.0 <= LINE_NAME).min_by(|a, b| a.0.total_cmp(&b.0)).map(|n| n.1);
    let ids = line.ids.iter().chain(name.iter().flat_map(|n| &n.ids)).copied().collect();
    Some((Label { target: line.text.trim().to_string(), more: Vec::new(), name: name.map(|n| n.text.trim().to_string()), ids }, leaves))
}

/// `VERS 045-2`, `DE 035-20`, the sheet and the column behind a word: `/045.2`.
fn worded(s: &str) -> Option<String> {
    let (word, to) = s.trim().split_once(' ')?;
    let (sheet, column) = to.trim().split_once('-')?;
    (WORDS.contains(&word.to_uppercase().as_str()) && digits(sheet) && digits(column)).then(|| format!("/{sheet}.{column}"))
}

fn short(s: &str) -> bool {
    s.chars().count() <= NAME_LENGTH
}

fn level(angle: f64) -> bool {
    angle.abs() < 0.5
}

/// The whole text names a sheet and a column, also a sheet put in later: `4.1`, `/3.a.2`, `=K1/2.1`, `2.0/A`.
fn sheet_reference(s: &str) -> bool {
    let s = before_row(s).map_or(s.trim(), |p| p.0);
    let rest = if s.starts_with(['=', '+']) {
        let Some((head, rest)) = s.split_once('/') else { return false };
        if !is_structure(head.trim_end()) {
            return false;
        }
        rest
    } else {
        s.strip_prefix('/').unwrap_or(s)
    };
    rest.trim_start().rsplit_once('.').is_some_and(|(sheet, column)| sheet_number(sheet) && digits(column) && column.len() <= COLUMN_DIGITS)
}

/// What the texts on the axis of a conductor say: the name in front of the point of the arrow or behind it, over the
/// axis, and its references in the row of the name, behind a `/`, or right above or below it. With several possible names
/// or references it says nothing of them. A sign alone, as the name of a pole, is one only with a reference. `along`: the
/// axis, 0 for a level conductor.
fn on_axis(texts: &[Text], tip: Point, along: usize) -> Option<Label> {
    let across = 1 - along;
    let mut nearest: [Option<(f64, usize)>; 2] = [None; 2];
    for (k, t) in texts.iter().enumerate().filter(|(_, t)| !t.text.trim().is_empty()) {
        let r = t.bounds();
        let away = (r[along] - tip[along]).max(tip[along] - r[along + 2]).max(0.0);
        if away > AXIS_DISTANCE || tip[across] < r[across] || tip[across] > r[across + 2] {
            continue;
        }
        let side = &mut nearest[usize::from(r[along] + r[along + 2] > 2.0 * tip[along])];
        if side.is_none_or(|n| away < n.0) {
            *side = Some((away, k));
        }
    }
    let pole = |s: &str| matches!(s, "+" | "-");
    let name = |s: &str| (pole(s) || lettered(s)) && short(s) && !s.contains('/') && !sheet_reference(s) && worded(s).is_none() && row_first(s).is_none();
    let found: Vec<Label> = nearest.into_iter().flatten().filter(|(_, k)| name(texts[*k].text.trim())).map(|(_, k)| {
        let ids = references_of(texts, k);
        let mut targets = ids.iter().map(|i| texts[*i].text.trim().to_string()).filter(|s| s != "/");
        Label { target: targets.next().unwrap_or_default(), more: targets.collect(), name: Some(texts[k].text.trim().to_string()), ids: [&[k][..], &ids[..]].concat() }
    }).filter(|l| !l.target.is_empty() || !l.name.as_deref().is_some_and(pole)).collect();
    let full = found.iter().filter(|l| !l.target.is_empty()).count();
    single(found.into_iter().filter(|l| full == 0 || !l.target.is_empty()))
}

/// The references of a name with the `/` before them; none when several groups may be meant.
fn references_of(texts: &[Text], name: usize) -> Vec<usize> {
    let n = &texts[name];
    let (sin, cos) = n.angle.to_radians().sin_cos();
    // In the direction of reading: start, upper edge, end, lower edge.
    let frame = |t: &Text| -> Rect {
        let (a, b) = (t.at[0] * cos + t.at[1] * sin, t.at[1] * cos - t.at[0] * sin);
        [a, b - 0.8 * t.size, a + t.width, b + 0.2 * t.size]
    };
    let own = frame(n);
    let near: Vec<(usize, Rect)> = texts.iter().enumerate().filter(|(k, t)| {
        let turned = (t.angle - n.angle + 180.0).rem_euclid(360.0) - 180.0;
        *k != name && turned.abs() < 0.5 && t.size <= REFERENCE_SIZE * n.size
    }).map(|(k, t)| (k, frame(t))).collect();
    let refs: Vec<(usize, Rect)> = near.iter().copied().filter(|(k, _)| sheet_reference(texts[*k].text.trim())).collect();
    let middle = |r: Rect| (r[1] + r[3]) / 2.0;
    let in_row = |r: Rect| own[1] <= middle(r) && middle(r) <= own[3];
    let mut found: BTreeSet<Vec<usize>> = BTreeSet::new();
    for right in [true, false] {
        let follows = |a: Rect, b: Rect| (-ROW_OVERLAP..=PIECE_GAP).contains(&if right { b[0] - a[2] } else { a[0] - b[2] });
        let beside: Vec<usize> = refs.iter().filter(|(_, r)| in_row(*r) && follows(own, *r)).map(|r| r.0).collect();
        if beside.len() == 1 {
            found.insert(beside);
        }
        for (slash, s) in near.iter().filter(|(k, r)| texts[*k].text.trim() == "/" && in_row(*r) && follows(own, *r)) {
            let behind = stacks(texts, refs.iter().copied().filter(|(_, r)| follows(*s, *r)).collect());
            for run in behind.iter().filter(|run| run[0].1[1] <= middle(*s) && middle(*s) <= run[run.len() - 1].1[3]) {
                found.insert(std::iter::once(*slash).chain(run.iter().map(|r| r.0)).collect());
            }
        }
    }
    for run in stacks(texts, refs.iter().copied().filter(|(_, r)| own[2].min(r[2]) > own[0].max(r[0])).collect()) {
        let (first, last) = (run[0], run[run.len() - 1]);
        let touches = |gap: f64, k: usize| (-STACK_OVERLAP * texts[k].size..=STACK_GAP * texts[k].size).contains(&gap);
        if touches(first.1[1] - own[3], first.0) || touches(own[1] - last.1[3], last.0) {
            found.insert(run.iter().map(|r| r.0).collect());
        }
    }
    single(found.into_iter()).unwrap_or_default()
}

/// Texts right below each other.
fn stacks(texts: &[Text], mut all: Vec<(usize, Rect)>) -> Vec<Vec<(usize, Rect)>> {
    all.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]));
    let mut out: Vec<Vec<(usize, Rect)>> = Vec::new();
    for (k, r) in all {
        match out.last_mut().filter(|o| o.last().is_some_and(|l| r[1] - l.1[3] <= STACK_GAP * texts[k].size)) {
            Some(run) => run.push((k, r)),
            None => out.push(vec![(k, r)]),
        }
    }
    out
}

/// The name that stands on a level conductor at its end and the reference in line with it beyond the arrow. Under each
/// other, such conductors have the name of the next one right below them.
fn on_conductor(p: Point, texts: &[Text], dir: Point) -> Option<Label> {
    let level = |t: &Text| (t.angle + 180.0).rem_euclid(360.0) - 180.0;
    // From the end into the conductor: where a text begins and ends.
    let span = |t: &Text| {
        let r = t.bounds();
        if dir[0] > 0.0 { (r[0] - p[0], r[2] - p[0]) } else { (p[0] - r[2], p[0] - r[0]) }
    };
    let all = || texts.iter().enumerate().filter(|(_, t)| t.size > 0.0 && level(t).abs() < 0.5);
    let is_name = |s: &str| lettered(s) && short(s) && !s.contains('/') && !sheet_reference(s) && worded(s).is_none();
    let name = single(all().filter(|(_, t)| ON_CONDUCTOR.contains(&span(t).0) && ABOVE.contains(&((p[1] - t.at[1]) / t.size)) && is_name(t.text.trim())))?;
    let to = single(all().filter(|(_, t)| {
        let r = t.bounds();
        PAST_ARROW.contains(&-span(t).1) && ((r[1] + r[3]) / 2.0 - p[1]).abs() <= OFF_MIDDLE * t.size && sheet_reference(t.text.trim())
    }))?;
    Some(Label { target: to.1.text.trim().to_string(), more: Vec::new(), name: Some(name.1.text.trim().to_string()), ids: vec![name.0, to.0] })
}

/// What stands at the arrow at the end `p` of a conductor. The name on its axis counts before what is only near: the
/// labels of conductors drawn side by side are as close to each other as to theirs.
pub fn at_arrow(p: Point, lines: &[Line], texts: &[Text], tip: Point, dir: Point) -> Option<Label> {
    if let Some(own) = on_conductor(p, texts, dir).filter(|_| dir[1].abs() < 0.01) {
        return Some(own);
    }
    let near = at_end(p, lines, tip);
    let along = if dir[1].abs() < 0.01 {
        0
    } else if dir[0].abs() < 0.01 {
        1
    } else {
        return near;
    };
    // The texts of an arrow into the conductor stand at its tail, where the conductor ends.
    let into = (tip[along] - p[along]) * dir[along] > INTO;
    let at_tail = || on_axis(texts, p, along).filter(|l| into || !l.target.is_empty());
    let Some(own) = on_axis(texts, tip, along).or_else(at_tail) else { return near };
    if !own.target.is_empty() {
        return Some(own);
    }
    let Some(other) = near else { return Some(own) };
    // The reference of another name is that of the conductor beside this one.
    let over = |k: &usize| {
        let r = texts[*k].bounds();
        r[1 - along] <= tip[1 - along] && tip[1 - along] <= r[3 - along]
    };
    let beside = !other.target.trim_matches([' ', '/']).is_empty() && other.name.as_deref().map(str::trim).is_some_and(|n| Some(n) != own.name.as_deref() && !other.ids.iter().any(|k| texts[*k].text.contains(n) && over(k)));
    Some(if beside { own } else { other })
}

/// The reference that stands for an arrow: some programs only write `/1.8` in the line of a conductor right beyond its open
/// end `p`, and its name beside it. `dir` leads from the end into the conductor.
pub fn beyond_end(p: Point, lines: &[Line], texts: &[Text], dir: Point) -> Option<Label> {
    let k = usize::from(dir[0].abs() < dir[1].abs());
    let t = single(lines.iter().filter(|t| {
        let s = t.text.trim();
        if !s.starts_with('/') || !is_reference(s) {
            return false;
        }
        let Some(r) = t.ids.iter().map(|i| texts[*i].bounds()).reduce(crate::page::union) else { return false };
        let gap = if dir[k] < 0.0 { r[k] - p[k] } else { p[k] - r[k + 2] };
        // It is written along the conductor.
        let along = r[k + 2] - r[k] > r[3 - k] - r[1 - k];
        along && BEYOND_END.contains(&gap) && on_line(t, k, p[1 - k])
    }))?;
    at_arrow(p, lines, texts, p, dir).filter(|l| l.target.trim() == t.text.trim())
}

/// `=A1.B1/4`: a sheet without a column.
fn to_sheet(s: &str) -> bool {
    s.split_once('/').is_some_and(|(head, n)| is_structure(head) && digits(n))
}

/// A name with its reference, or that alone, in the line of a conductor beyond the short bar across its end `p`, as some
/// programs draw in place of an arrow. `dir` leads from the end into the conductor.
pub fn beyond_bar(p: Point, lines: &[Line], texts: &[Text], dir: Point) -> Option<Label> {
    let k = usize::from(dir[0].abs() < dir[1].abs());
    let t = single(lines.iter().filter(|t| {
        let Some(r) = t.ids.iter().map(|i| texts[*i].bounds()).reduce(crate::page::union) else { return false };
        let gap = if dir[k] < 0.0 { r[k] - p[k] } else { p[k] - r[k + 2] };
        let along = r[k + 2] - r[k] > r[3 - k] - r[1 - k];
        // Its words last: a page has thousands of bars and texts, and few of these are near each other.
        let s = t.text.trim();
        along && BEYOND_BAR.contains(&gap) && ((r[1 - k] + r[3 - k]) / 2.0 - p[1 - k]).abs() <= t.size / 2.0
            && (is_reference(s) || s.split_once('/').is_some_and(|(name, to)| name.chars().count() <= NAME_LENGTH && (is_reference(to) || to_sheet(to))))
    }))?;
    let s = t.text.trim();
    if let Some((name, to)) = s.split_once('/').filter(|(name, to)| !name.is_empty() && to_sheet(to)) {
        return Some(Label { target: to.to_string(), more: Vec::new(), name: Some(name.to_string()), ids: t.ids.clone() });
    }
    // A name before it is taken off where the ends are joined.
    Some(Label { target: s.to_string(), more: Vec::new(), name: None, ids: t.ids.clone() })
}

/// The middle of the letters of an upright text is at this place across the axis `k` along which it is written.
fn on_line(t: &Line, k: usize, at: f64) -> bool {
    let (sin, cos) = t.angle.to_radians().sin_cos();
    // Half their size from the baseline towards their tops.
    let middle = [t.at[0] + sin * t.size / 2.0, t.at[1] - cos * t.size / 2.0];
    (middle[1 - k] - at).abs() <= OFF_LINE
}

/// The texts of a page as lines: pieces on one baseline that follow closely are one text.
pub fn lines(texts: &[Text]) -> Vec<Line> {
    let pieces: Vec<Line> = texts.iter().enumerate().map(|(k, t)| Line { text: t.text.clone(), at: t.at, width: t.width, angle: t.angle, size: t.size, ids: vec![k] }).collect();
    let (mut row, turned): (Vec<Line>, Vec<Line>) = pieces.into_iter().partition(|t| level(t.angle));
    // A name and its reference in a smaller type stand a little off each other's baseline.
    row.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let mm = |v: f64| v.floor() as i64;
    let mut level: Vec<Line> = Vec::new();
    // The lines so far by their baseline and where they end.
    let mut at: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
    for t in row {
        let ends = mm(t.at[0] - PIECE_GAP - 0.01)..=mm(t.at[0] + 0.21);
        let near = (mm(t.at[1]) - 1..=mm(t.at[1]) + 1).flat_map(|y| ends.clone().map(move |x| (y, x))).filter_map(|c| at.get(&c)).flatten().copied();
        let mut before: Vec<usize> = near.filter(|k| {
            let l = &level[*k];
            (t.at[1] - l.at[1]).abs() <= 0.3 && (-0.2..=PIECE_GAP).contains(&(t.at[0] - l.at[0] - l.width))
        }).collect();
        before.sort_by_key(|k| (mm(level[*k].at[1]), *k));
        match before.into_iter().min_by(|a, b| (t.at[1] - level[*a].at[1]).abs().total_cmp(&(t.at[1] - level[*b].at[1]).abs())) {
            Some(k) => {
                let l = &mut level[k];
                if let Some(old) = at.get_mut(&(mm(l.at[1]), mm(l.at[0] + l.width))) {
                    old.retain(|i| *i != k);
                }
                l.text = format!("{} {}", l.text, t.text);
                l.width = t.at[0] + t.width - l.at[0];
                l.ids.extend(t.ids);
                at.entry((mm(l.at[1]), mm(l.at[0] + l.width))).or_default().push(k);
            }
            None => {
                at.entry((mm(t.at[1]), mm(t.at[0] + t.width))).or_default().push(level.len());
                level.push(t);
            }
        }
    }
    level.sort_by(|a, b| round_to(a.at[1], 1).total_cmp(&round_to(b.at[1], 1)).then(a.at[0].total_cmp(&b.at[0])));
    let mut out = turned_lines(turned);
    out.extend(level);
    for l in &mut out {
        if let Some(to) = worded(&l.text).or_else(|| row_first(&l.text)) {
            l.text = to;
        }
    }
    out
}

/// `3/7`, a sheet and a column, as `3.7`.
fn by_slash(s: &str) -> Option<String> {
    let (sheet, column) = s.split_once('/')?;
    (sheet_number(sheet) && !sheet.contains('.') && digits(column) && column.len() <= COLUMN_DIGITS).then(|| format!("{sheet}.{column}"))
}

/// The same texts, where the column stands behind a slash as the sheet does: `=K1/2/1` and `/ 2/1` read as `=K1/2.1` and
/// `/ 2.1`. Without the slash before it `2/1` may be anything, unless a slash drawn for itself stands beside it in its row.
pub fn with_points(texts: &[Text]) -> Cow<'_, [Text]> {
    let slashes: Vec<&Text> = texts.iter().filter(|t| t.text.trim() == "/").collect();
    let beside = |t: &Text| {
        let (sin, cos) = t.angle.to_radians().sin_cos();
        let next = |a: &Text, b: &Text| {
            let d = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
            [sin, -sin].iter().any(|s| (d[0] * s - d[1] * cos).abs() <= 0.3 && (-0.2..=PIECE_GAP).contains(&(d[0] * cos + d[1] * s - a.width)))
        };
        slashes.iter().any(|s| (s.angle - t.angle).abs() < 0.5 && (next(t, s) || next(s, t)))
    };
    let read = |t: &Text| {
        let s = t.text.trim();
        let rest = s.strip_prefix('/').map_or(s, str::trim_start);
        let start = &s[..s.len() - rest.len()];
        if let Some((head, to)) = rest.split_once('/').filter(|p| is_structure(p.0)) {
            return Some(format!("{start}{head}/{}", by_slash(to.trim_start())?));
        }
        by_slash(rest).filter(|_| !start.is_empty() || beside(t)).map(|to| format!("{start}{to}"))
    };
    let read: Vec<(usize, String)> = texts.iter().enumerate().filter_map(|(k, t)| Some((k, read(t)?))).collect();
    if read.is_empty() {
        return Cow::Borrowed(texts);
    }
    let mut out = texts.to_vec();
    read.into_iter().for_each(|(k, s)| out[k].text = s);
    Cow::Owned(out)
}

/// Turned pieces are joined only around a `/`: other neighbours may be the number of a connection
/// beside a name. Programs differ in which way they count angles, so both ways are tried.
fn turned_lines(pieces: Vec<Line>) -> Vec<Line> {
    let mut next: HashMap<usize, usize> = HashMap::new();
    let mut taken = BTreeSet::new();
    // The first of the line that ends with a piece, and the last of the one that begins with it: joined, they would be a ring.
    let (mut first, mut last): (HashMap<usize, usize>, HashMap<usize, usize>) = Default::default();
    let heads: Vec<usize> = (0..pieces.len()).filter(|k| pieces[*k].text.trim_start().starts_with('/')).collect();
    let all: Vec<usize> = (0..pieces.len()).collect();
    for (i, a) in pieces.iter().enumerate() {
        let (sin, cos) = a.angle.to_radians().sin_cos();
        let follows = |b: &Line| {
            let d = [b.at[0] - a.at[0], b.at[1] - a.at[1]];
            [sin, -sin].iter().any(|s| (d[0] * s - d[1] * cos).abs() <= 0.3 && (-0.2..=PIECE_GAP).contains(&(d[0] * cos + d[1] * s - a.width)))
        };
        let may = if a.text.trim_end().ends_with('/') { &all } else { &heads };
        let found = may.iter().copied().find(|&j| i != j && (a.angle - pieces[j].angle).abs() <= 0.5 && follows(&pieces[j]) && !taken.contains(&j) && last.get(&j) != Some(&i));
        if let Some(j) = found {
            let (from, to) = (first.get(&i).copied().unwrap_or(i), last.get(&j).copied().unwrap_or(j));
            first.insert(to, from);
            last.insert(from, to);
            next.insert(i, j);
            taken.insert(j);
        }
    }
    let mut out = Vec::new();
    for (i, a) in pieces.iter().enumerate().filter(|(i, _)| !taken.contains(i)) {
        let (mut t, mut k) = (a.clone(), i);
        while let Some(&j) = next.get(&k) {
            let b = &pieces[j];
            t.text = format!("{} {}", t.text, b.text);
            t.ids.extend(&b.ids);
            t.width = dist(t.at, b.at) + b.width;
            k = j;
        }
        out.push(t);
    }
    out
}

/// Distance of a point from the baseline; the nearer of both ways it may be turned.
fn from_text(p: Point, t: &Line) -> f64 {
    let (sin, cos) = t.angle.to_radians().sin_cos();
    [sin, -sin].iter().map(|s| from_line(p, t.at, [t.at[0] + t.width * cos, t.at[1] + t.width * s])).fold(f64::MAX, f64::min)
}

/// What the texts around the end `p` of a wire say, `tip` the point of the arrow there.
pub fn at_end(p: Point, lines: &[Line], tip: Point) -> Option<Label> {
    let mut near: Vec<(f64, &Line)> = lines.iter().map(|t| (from_text(p, t), t)).filter(|n| n.0 <= REFERENCE_DISTANCE).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let Some((d, t)) = near.iter().find(|(_, t)| refers(&t.text) || without_target(&t.text) || target_first(&t.text) || with_field(&t.text).is_some()) else {
        return block(p, lines, tip).or_else(|| lone_name(p, lines, tip));
    };
    // A name that begins with a digit, as of a potential, looks like a reference behind the `/`.
    if let Some((name, field)) = with_field(&t.text) {
        // In the row of the conductor, else the one of the conductor beside it may be meant.
        let in_row = level(t.angle) && (t.at[1] - p[1]).abs() <= t.size / 2.0;
        return (in_row || *d <= LONE_NAME_DISTANCE).then(|| Label { target: field.to_string(), more: Vec::new(), name: Some(name.to_string()), ids: t.ids.clone() });
    }
    let mut target = t.text.clone();
    if let Some(s) = placed(&target) {
        target = s;
    } else if target.contains(" /") {
        let (mut name, mut to) = if let Some((a, b)) = target.split_once(" / ") {
            (a.trim().to_string(), b.trim().to_string())
        } else if let Some(a) = target.trim_end().strip_suffix('/') {
            (a.trim().to_string(), String::new())
        } else {
            let (a, b) = target.split_once(" /").unwrap_or_default();
            (a.trim().to_string(), format!("/{}", b.trim()))
        };
        if is_reference(&name) && !is_reference(&to) {
            std::mem::swap(&mut name, &mut to);
        }
        return Some(Label { target: to, more: Vec::new(), name: Some(name).filter(|n| !n.is_empty()), ids: t.ids.clone() });
    }
    let mut ids = t.ids.clone();
    if let Some((_, n)) = near.iter().find(|(d, n)| !refers(&n.text) && lettered(&n.text) && short(&n.text) && *d <= REFERENCE_DISTANCE / 2.0) {
        ids.extend(&n.ids);
        return Some(Label { target, more: Vec::new(), name: Some(n.text.clone()), ids });
    }
    if let Some(b) = block(p, lines, tip).filter(|b| b.target == target.trim()) {
        return Some(b);
    }
    let name = name_in_row(p, lines);
    ids.extend(name.iter().flat_map(|n| &n.ids));
    Some(Label { target, more: Vec::new(), name: name.map(|n| n.text.trim().to_string()), ids })
}

/// The end of a wire that goes on elsewhere, as far as its label is concerned.
pub struct Labelled<'a> {
    pub at: Point,
    pub target: &'a str,
    pub ids: &'a [usize],
    pub net: usize,
}

/// Of arrows below or beside each other several may be nearest to one reference. It belongs to the one in whose line it
/// stands, and where all stand off their arrows, each arrow has its own in the same order. Which ends have another
/// reference than they were given: the line they lose and the one they get; none where nothing is left for them.
pub fn own_references<'a>(ends: &[Labelled], lines: &'a [Line]) -> Vec<(usize, &'a Line, Option<&'a Line>)> {
    let claimed: Vec<Option<usize>> = ends.iter().map(|e| lines.iter().position(|t| refers(&t.text) && t.text == e.target && t.ids.iter().all(|i| e.ids.contains(i)))).collect();
    let mut out = Vec::new();
    let mut done: HashSet<usize> = HashSet::new();
    for first in 0..ends.len() {
        let Some(shared) = claimed[first].filter(|t| !done.contains(t)) else { continue };
        if !(0..ends.len()).any(|k| claimed[k] == Some(shared) && ends[k].net != ends[first].net) {
            continue;
        }
        done.insert(shared);
        // The axis the arrows stand along: across the texts.
        let way = |t: usize| usize::from(level(lines[t].angle));
        let k = way(shared);
        let row: Vec<usize> = (0..ends.len()).filter(|e| (ends[*e].at[1 - k] - ends[first].at[1 - k]).abs() <= OFF_LINE && claimed[*e].is_none_or(|t| way(t) == k)).collect();
        if (0..ends.len()).any(|e| claimed[e] == Some(shared) && !row.contains(&e)) {
            continue;
        }
        let elsewhere: HashSet<usize> = (0..ends.len()).filter(|e| !row.contains(e)).filter_map(|e| claimed[e]).collect();
        let free: Vec<usize> = (0..lines.len()).filter(|t| refers(&lines[*t].text) && way(*t) == k && !elsewhere.contains(t)).collect();
        let in_line = |e: usize, t: usize| on_line(&lines[t], 1 - k, ends[e].at[k]) && from_text(ends[e].at, &lines[t]) <= ROW_DISTANCE;
        let near = |e: usize, t: usize| from_text(ends[e].at, &lines[t]) <= REFERENCE_DISTANCE;
        // The arrows and references that may belong to each other.
        let (mut arrows, mut texts) = (BTreeSet::from([first]), BTreeSet::from([shared]));
        loop {
            let before = (arrows.len(), texts.len());
            texts.extend(free.iter().filter(|t| arrows.iter().any(|e| near(*e, **t) || in_line(*e, **t))));
            arrows.extend(row.iter().filter(|e| texts.iter().any(|t| near(**e, *t) || in_line(**e, *t))));
            if before == (arrows.len(), texts.len()) {
                break;
            }
        }
        done.extend(&texts);
        let mut own: BTreeMap<usize, usize> = BTreeMap::new();
        for &t in &texts {
            if let Some(e) = single(arrows.iter().copied().filter(|e| in_line(*e, t))) {
                if single(texts.iter().filter(|t| in_line(e, **t))).is_some() {
                    own.insert(e, t);
                }
            }
        }
        let place = |t: usize| lines[t].at[k];
        let mut open: Vec<usize> = arrows.iter().copied().filter(|e| !own.contains_key(e)).collect();
        let mut rest: Vec<usize> = texts.iter().copied().filter(|t| !own.values().any(|o| o == t)).collect();
        open.sort_by(|a, b| ends[*a].at[k].total_cmp(&ends[*b].at[k]));
        rest.sort_by(|a, b| place(*a).total_cmp(&place(*b)));
        let pairs: Vec<(usize, usize)> = open.iter().copied().zip(rest.iter().copied()).collect();
        let off = |(e, t): (usize, usize)| place(t) - ends[e].at[k];
        let stays = |p: &(usize, usize)| claimed[p.0] == Some(p.1);
        let like = |p: &(usize, usize)| pairs.iter().any(|q| stays(q) && (off(*q) - off(*p)).abs() <= OFFSET_SPREAD);
        if open.len() == rest.len() && pairs.iter().all(|p| near(p.0, p.1) && (stays(p) || like(p))) {
            own.extend(pairs.iter().copied());
        }
        for &e in &arrows {
            let Some(old) = claimed[e] else { continue };
            match own.get(&e) {
                Some(&t) if t != old => out.push((e, &lines[old], Some(&lines[t]))),
                None if own.values().any(|t| *t == old) => out.push((e, &lines[old], None)),
                _ => {}
            }
        }
    }
    out
}

/// A program writes the reference at the same place beside each of its arrows. Where one is left over although arrows have
/// it there, `STEADY` arrows or more with a reference each at just this place have those, whatever is nearer to them.
pub fn steady_references<'a>(ends: &[Labelled], lines: &'a [Line]) -> Vec<(usize, &'a Line, Option<&'a Line>)> {
    let claimed: Vec<Option<usize>> = ends.iter().map(|e| lines.iter().position(|t| refers(&t.text) && t.text == e.target && t.ids.iter().all(|i| e.ids.contains(i)))).collect();
    let taken: HashSet<usize> = ends.iter().flat_map(|e| e.ids).copied().collect();
    let refs: Vec<usize> = (0..lines.len()).filter(|t| refers(&lines[*t].text)).collect();
    let mut now = claimed.clone();
    for &left in refs.iter().filter(|t| !lines[**t].ids.iter().any(|i| taken.contains(i))) {
        for first in (0..ends.len()).filter(|e| claimed[*e].is_some()) {
            let off = [lines[left].at[0] - ends[first].at[0], lines[left].at[1] - ends[first].at[1]];
            if from_text(ends[first].at, &lines[left]) > REFERENCE_DISTANCE || now.contains(&Some(left)) {
                continue;
            }
            // The arrows in a row with this one and what each has at the same place.
            let row = |e: usize| ends[e].at.iter().zip(&ends[first].at).any(|(a, b)| (a - b).abs() <= OFF_LINE);
            let at = |e: usize, t: usize| (lines[t].angle - lines[left].angle).abs() < 1.0 && dist([ends[e].at[0] + off[0], ends[e].at[1] + off[1]], lines[t].at) <= STEADY_OFF;
            let own: Vec<(usize, usize)> = (0..ends.len()).filter(|e| claimed[*e].is_some() && row(*e)).filter_map(|e| Some((e, single(refs.iter().copied().filter(|t| at(e, *t)))?))).collect();
            let texts: HashSet<usize> = own.iter().map(|o| o.1).collect();
            if own.len() < STEADY || texts.len() < own.len() {
                continue;
            }
            for (k, has) in now.iter_mut().enumerate() {
                if let Some(o) = own.iter().find(|o| o.0 == k) {
                    *has = Some(o.1);
                } else if has.is_some_and(|t| texts.contains(&t)) {
                    *has = None;
                }
            }
        }
    }
    (0..ends.len()).filter(|k| now[*k] != claimed[*k]).filter_map(|k| Some((k, &lines[claimed[k]?], now[k].map(|t| &lines[t])))).collect()
}

/// The only one of several.
fn single<T>(mut all: impl Iterator<Item = T>) -> Option<T> {
    all.next().filter(|_| all.next().is_none())
}

/// An arrow with a name but no reference: the other end is missing in the document. It is never
/// connected with another one.
fn lone_name(p: Point, lines: &[Line], tip: Point) -> Option<Label> {
    let t = single(lines.iter().filter(|t| {
        let s = t.text.trim();
        lettered(s) && !s.contains('/') && short(s) && from_text(p, t).min(from_text(tip, t)) <= LONE_NAME_DISTANCE
    }))?;
    Some(Label { target: String::new(), more: Vec::new(), name: Some(t.text.trim().to_string()), ids: t.ids.clone() })
}

/// A name above the wire in the line of the arrow, farther away, as of a potential along the sheet.
fn name_in_row(p: Point, lines: &[Line]) -> Option<&Line> {
    single(lines.iter().filter(|t| {
        let s = t.text.trim();
        if !level(t.angle) || !lettered(s) || refers(s) || !short(s) || (t.at[1] - p[1]).abs() > ROW_OFFSET {
            return false;
        }
        let end = t.at[0] + t.width;
        let away = if end <= p[0] { p[0] - end } else { t.at[0] - p[0] };
        (0.0..=ROW_DISTANCE).contains(&away)
    }))
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Slash,
    Structure,
    Target,
    Name,
}

fn part(s: &str) -> Option<(Part, String)> {
    let s = s.trim();
    let core = s.trim_matches(['/', ' ']).trim();
    let kind = if s == "/" {
        Part::Slash
    } else if is_structure(s) {
        Part::Structure
    } else if is_reference(core) && !is_structure(core) {
        return Some((Part::Target, core.to_string()));
    } else if is_name(s) && short(s) {
        Part::Name
    } else {
        return None;
    };
    Some((kind, s.to_string()))
}

fn frame(t: &Line) -> Rect {
    if level(t.angle) {
        return [t.at[0], t.at[1] - 3.0, t.at[0] + t.width, t.at[1]];
    }
    if t.size > 0.0 {
        return Text { at: t.at, width: t.width, size: t.size, angle: t.angle, ..Text::default() }.bounds();
    }
    [t.at[0] - 3.0, t.at[1] - t.width, t.at[0] + 3.0, t.at[1] + t.width]
}

fn from_rect(p: Point, r: Rect) -> f64 {
    (r[0] - p[0]).max(0.0).max(p[0] - r[2]).hypot((r[1] - p[1]).max(0.0).max(p[1] - r[3]))
}

/// A label of several lines: structure, name, `/` and place each a text of its own. Valid only with
/// exactly one name and a `/` or a single place.
fn block(p: Point, lines: &[Line], tip: Point) -> Option<Label> {
    let parts: Vec<(&Line, Part, String, Rect)> = lines.iter().filter(|t| from_text(p, t) <= BLOCK_RADIUS).filter_map(|t| part(&t.text).map(|(k, s)| (t, k, s, frame(t)))).collect();
    let away = |r: Rect| from_rect(p, r).min(from_rect(tip, r));
    let first = (0..parts.len()).min_by(|a, b| away(parts[*a].3).total_cmp(&away(parts[*b].3)))?;
    if away(parts[first].3) > BLOCK_START {
        return None;
    }
    let touch = |a: Rect, b: Rect| a[0] - BLOCK_EDGE <= b[2] && b[0] - BLOCK_EDGE <= a[2] && a[1] - BLOCK_EDGE <= b[3] && b[1] - BLOCK_EDGE <= a[3];
    let (mut ids, mut open) = (BTreeSet::from([first]), vec![first]);
    while let Some(i) = open.pop() {
        for j in 0..parts.len() {
            if touch(parts[i].3, parts[j].3) && ids.insert(j) {
                open.push(j);
            }
        }
    }
    let mut by: BTreeMap<Part, &str> = BTreeMap::new();
    for &i in &ids {
        if by.insert(parts[i].1, &parts[i].2).is_some() {
            return None;
        }
    }
    let name = *by.get(&Part::Name)?;
    if !by.contains_key(&Part::Target) && !by.contains_key(&Part::Slash) {
        return None;
    }
    let name = match by.get(&Part::Structure) {
        Some(s) if name.starts_with('-') => format!("{s}{name}"),
        _ => name.to_string(),
    };
    let texts = ids.iter().flat_map(|i| parts[*i].0.ids.iter().copied()).collect();
    Some(Label { target: by.get(&Part::Target).map(|s| s.to_string()).unwrap_or_default(), more: Vec::new(), name: Some(name), ids: texts })
}

#[cfg(test)]
mod tests;
