//! Reads the tags of the devices and the names of their connections from the texts of a page.
//!
//! Plans write the tag of a device beside its symbol: at its left, above or below it, the place (`+S1`) and the
//! function (`=A1`) on lines of their own above the device (`-K1`), or left out where they are those of the sheet. At
//! the right of a symbol, in it or at its upper left corner a tag counts where it is clearly that of one symbol, or
//! where the page has the tags of most symbols of its kind at that place (`places`). A tag before a row of terminals is
//! that of all of them (`rows`). What is drawn in the box of a device gets the tag of the box. Tags without a sign are
//! told apart in `bare`, those above or below that are of something else in `columns`.
//!
//! Only what stands there is read: with two different tags equally close a symbol gets none, and a name of a connection
//! is taken only when it and the connection are nearest to each other or the names of most connections of a side stand
//! at one place. A wrong tag or name would join what is apart in the plan, a missing one does not.

use crate::page::{dist, holds, within, Page, Path, Point, Rect, Segment, Text};
use crate::readings::{Label, Row};
use crate::symbols::{Drawing, Group, Pin};
use crate::terminals;
use crate::wires::{Dir, Wiring};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

mod parts;

/// Farthest a name stands from its connection.
const NAME_DISTANCE: f64 = 5.0;
/// Names at one place beside the connections of a side: how far inside the device they stand and how far across, how
/// exactly they are at that place, and how many show it.
const PLACE_INSIDE: [f64; 2] = [-0.6, 5.5];
const PLACE_ACROSS: f64 = 3.0;
const PLACE_EVEN: f64 = 0.25;
const PLACE_PINS: usize = 3;
/// An upright name: its baseline from the axis of the conductor.
const COLUMN_DISTANCE: f64 = 1.5;
/// Farther to the left a tag counts only for a row of symbols with the same tag.
const LEFT_NEAR: f64 = 20.0;
/// The widest gap in such a row, but for the terminals of a strip and what is in the box of the device.
const ROW_GAP: f64 = 60.0;
/// How far an upright conductor goes beyond a row to divide it.
const ROW_CROSSED: f64 = 1.0;
/// Another text in the line of a connection.
const ROW_TEXT: f64 = 10.0;
/// Largest symbol of a terminal, and of one with a conductor in and one out.
const TERMINAL_SIZE: f64 = 3.5;
const THROUGH_SIZE: f64 = 5.0;
const THROUGH_LEG: f64 = 1.5;
/// The line of a cable: its end from the tag, at a corner, beyond the conductor it crosses.
const CABLE_NEAR: f64 = 2.5;
const CABLE_CORNER: f64 = 0.3;
const CABLE_BEYOND: f64 = 0.5;
/// Gap between the tag of a cable and its data below, in heights of the tag.
const CABLE_DATA: f64 = 0.5;
/// The boxes of the two texts overlap a little where the lines are close.
const CABLE_LAPS: f64 = -0.1;
/// The title block, from the lower edge of the sheet.
pub const TITLE_BLOCK: f64 = 30.0;
/// The type of a part below its tag: its letters as a part of those of the tag, how even, and the gap in heights of the tag.
const TYPE_SIZE: f64 = 0.9;
const TYPE_EVEN: f64 = 0.5;
const TYPE_GAP: f64 = 0.5;
/// How far apart the lines of a list stand, by their size.
const LIST_LINE: f64 = 2.5;
/// Farthest a tag with what the device is behind it stands from its symbol.
const TOLD: f64 = 5.0;
/// A sign alone in a title block and its value.
const SIGN_GAP: f64 = 4.0;
/// How far apart `+UP` and `-UP` stand as the two poles of one potential.
const POLARITY: f64 = 40.0;
/// Lines of a tag: their distance in sizes of the text, and how far apart they begin.
const LINE_GAP: f64 = 1.6;
const COLUMN: f64 = 3.0;
/// A tag and the place of its device below begin or end at the same place.
const REFERENCE_EVEN: f64 = 0.5;
/// Farthest a tag is from its symbol.
const LEFT: f64 = 400.0;
/// A tag above a symbol is not that of one this much larger at its right; the poles of a device are alike.
const OWNER_SMALLER: f64 = 3.0;
const ABOVE: f64 = 60.0;
const BELOW: f64 = 30.0;
/// Farthest a tag is from the upper left corner of its symbol.
const CORNER: f64 = 4.0;
/// Different tags without a sign that show it is the way of the plan.
const UNSIGNED: usize = 3;
const BARE: usize = 5;
const BARE_SHARE: usize = 3;
/// A tag this close to a symbol without one may be its own; with more of them it is a list.
const MAY_BE: f64 = 8.0;
const CHOICES: usize = 4;
/// Two tags are equally close.
const UNCLEAR: f64 = 2.0;
/// How many coils of a row, and how many of ten, have contacts on other pages.
const ROW_COILS: usize = 3;
const ROW_SHOWN: usize = 8;
/// How much nearer than its tag a text of its own is to a symbol.
const NEIGHBOUR: f64 = 0.5;
/// The name of a connection that looks like a tag without its sign stands this close to it.
const AT_PIN: f64 = 3.5;
/// How far a tag reaches into the symbol.
const OVERLAP: f64 = 4.0;
/// A tag at the right of its symbol, a name of a terminal or plug with its strip, and the largest symbol of one.
const RIGHT: f64 = 3.0;
const RIGHT_OVERLAP: f64 = 1.0;
/// So many times as far as its own tag, and more, one behind the row is clearly farther from it.
const TWICE: f64 = 2.0;
const STRIP_TEXT: f64 = 5.0;
const STRIP_SIZE: f64 = 6.0;
/// So many connections has a card at least, and so far from one of them stands its address.
const CARD: usize = 4;
const AT_CARD: f64 = 2.0;
/// So many words at most say what a connection is for.
const CAPTION: usize = 4;
/// How many texts `X0.2` at terminals show that they name these.
const DOTTED: usize = 3;
/// Farthest a tag named by its sheet stands from its terminal, and one terminal of a row from the next.
const AT_TERMINAL: f64 = 15.0;
const STRIP_CLEAR: f64 = 0.5;
/// How far an upright text may be off the middle of the symbol beside which it stands.
const STRIP_MIDDLE: f64 = 0.5;
/// A number as close to a symbol as this is its own.
const STRIP_NUMBER: f64 = 1.5;
/// Texts of terminals at the same place beside them, and how many show the place.
const STRIP_PLACE: f64 = 0.2;
const STRIP_PLACES: usize = 2;
/// Symbols in a row: how even their edges are, and the places of their tags.
const ROW_EVEN: f64 = 0.3;
const ROW_TAGS: f64 = 1.0;
/// What takes so much of the width and of the height of a sheet is its frame.
pub const SHEET_FRAME: f64 = 0.85;
/// The box of a place: its shortest side, and how far its text is from the corner.
const PLACE_SIDE: f64 = 15.0;
const PLACE_CORNER: f64 = 5.0;
const PLACE_EDGE: f64 = 1.5;
/// How far before a text a conductor ends whose target it may be.
const PLACE_LEAD: f64 = 10.0;
/// Units that some plans write as a text of their own, and how much wider than high the wave of `3~` is at least.
const UNITS: [&str; 5] = ["A", "mA", "kA", "kW", "VA"];
const WAVE: f64 = 1.8;
/// The text of a group of connections: on the line of the name, and how far before it.
const GROUP_ROW: f64 = 0.3;
const GROUP_BEFORE: f64 = 40.0;
/// The box of a device: its shortest side, how far its tag is from the corner and between two dashes.
const DEVICE_SIDE: f64 = 8.0;
const DEVICE_TAG: f64 = 4.0;
/// The box of another device in that of one takes at most this share of it.
const OWN_SHARE: f64 = 0.8;
const DASH_GAP: f64 = 1.6;
/// How far to the side a tag above the left corner of its box starts from there.
const BOX_CORNER: f64 = 4.0;
/// A tag below the left corner of its box: how far it is at most, in heights of the text, and how even with the side.
const BELOW_BOX: f64 = 1.5;
const BELOW_EVEN: f64 = 1.0;
/// What is drawn so near below such a tag and beside it may be what it is of.
const BELOW_CLEAR: f64 = 10.0;
const BESIDE_CLEAR: f64 = 20.0;
/// How far from the lower side of the card a line is none of it.
const FOOT: f64 = 0.1;
/// Tags in a row above boxes with one upper line: how high they stand.
const BOX_TAGS: f64 = 10.0;
/// A symbol with others in it: its longer and its shorter side, and its largest part of the sheet.
const HOST: [f64; 2] = [8.0, 3.0];
const HOST_SHARE: f64 = 0.5;
/// How much larger it is than what is in it.
const HOST_LARGER: f64 = 1.5;
/// Ends of the lines of a box meet.
const BOX_TOUCH: f64 = 0.2;
/// Shortest edge of a plug box, and how far before each other its edges may end at bevelled corners.
const PLUG_EDGE: f64 = 3.0;
const PLUG_BEVEL: f64 = 3.0;
/// Largest part of the sheet a plug box takes; the frame of the sheet closes around a lone text too.
const PLUG_SHARE: f64 = 0.5;

/// The box of a plug in a device.
#[derive(Clone, Debug)]
pub struct PlugBox {
    pub plug: String,
    pub frame: Rect,
}

pub fn level(t: &Text) -> bool {
    ((t.angle + 180.0).rem_euclid(360.0) - 180.0).abs() < 0.5
}

pub fn middle(r: Rect) -> Point {
    [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]
}

/// The characters of a tag after its sign.
pub fn word(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.')
}

/// Level and steep lines at least `least` long, the sides of drawn rectangles too: from, to and where across.
fn edges<'a>(paths: impl Iterator<Item = &'a Path>, least: f64, skip: impl Fn(Point, Point) -> bool) -> [Vec<[f64; 3]>; 2] {
    let mut out: [Vec<[f64; 3]>; 2] = Default::default();
    let mut add = |a: Point, b: Point| {
        let (dx, dy) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
        let k = if dy <= BOX_TOUCH && dx >= least {
            0
        } else if dx <= BOX_TOUCH && dy >= least {
            1
        } else {
            return;
        };
        if !skip(a, b) {
            out[k].push([a[k].min(b[k]), a[k].max(b[k]), (a[1 - k] + b[1 - k]) / 2.0]);
        }
    };
    for p in paths {
        for s in &p.segments {
            match s {
                Segment::Line(a, b) => add(*a, *b),
                Segment::Rect(a, b) if p.stroke.is_some() => {
                    let c = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
                    (0..4).for_each(|k| add(c[k], c[(k + 1) % 4]));
                }
                _ => {}
            }
        }
    }
    out
}

/// Level and upright lines as long as the side of a box at least, those of dashes too: from, to and where across.
pub fn long_edges<'a>(paths: impl Iterator<Item = &'a Path>) -> [Vec<[f64; 3]>; 2] {
    edges(paths, 0.0, |_, _| false).map(|mut all| {
        all.sort_by(|a, b| ((a[2] / BOX_TOUCH).round(), a[0]).partial_cmp(&((b[2] / BOX_TOUCH).round(), b[0])).unwrap_or(std::cmp::Ordering::Equal));
        let mut out: Vec<[f64; 3]> = Vec::new();
        for l in all {
            match out.last_mut().filter(|o| (o[2] - l[2]).abs() <= BOX_TOUCH && l[0] - o[1] <= DASH_GAP) {
                Some(o) => o[1] = o[1].max(l[1]),
                None => out.push(l),
            }
        }
        out.retain(|l| l[1] - l[0] >= DEVICE_SIDE);
        out
    })
}

/// The plug boxes: around a text `-X…` the nearest lines on all sides that close to a box, no other
/// such text in it.
pub fn plug_boxes(page: &Page, w: &Wiring) -> Vec<PlugBox> {
    let names: Vec<(&str, Point)> = page.texts.iter().filter(|t| level(t)).filter_map(|t| t.text.trim().strip_prefix('-').filter(|s| s.starts_with('X') && word(s)).map(|s| (s, middle(t.bounds())))).collect();
    if names.is_empty() {
        return Vec::new();
    }
    let key = |a: Point, b: Point| [a[0], a[1], b[0], b[1]].map(|v| (v * 10.0).round() as i64);
    let wires: HashSet<[i64; 4]> = w.wires.iter().flat_map(|l| [key(l.a, l.b), key(l.b, l.a)]).collect();
    let lines = page.paths.iter().filter(|p| !p.segments.iter().any(|s| matches!(s, Segment::Rect(..))));
    let [level, steep] = edges(lines, PLUG_EDGE, |a, b| wires.contains(&key(a, b)));
    let mut out = Vec::new();
    for (plug, c) in &names {
        let near = |all: &[[f64; 3]], along: f64, across: f64, before: bool| {
            let hits = all.iter().filter(|l| l[0] <= along && along <= l[1] && if before { l[2] < across } else { l[2] > across });
            hits.min_by(|a, b| (a[2] - across).abs().total_cmp(&(b[2] - across).abs())).copied()
        };
        let (Some(left), Some(right), Some(top), Some(bottom)) = (near(&steep, c[1], c[0], true), near(&steep, c[1], c[0], false), near(&level, c[0], c[1], true), near(&level, c[0], c[1], false)) else { continue };
        let frame = [left[2], top[2], right[2], bottom[2]];
        let closes = |l: [f64; 3], from: f64, to: f64| l[0] - from <= PLUG_BEVEL && to - l[1] <= PLUG_BEVEL;
        if page.width > 0.0 && (frame[2] - frame[0]) * (frame[3] - frame[1]) > PLUG_SHARE * page.width * page.height {
            continue;
        }
        if [top, bottom].iter().all(|l| closes(*l, frame[0], frame[2])) && [left, right].iter().all(|l| closes(*l, frame[1], frame[3])) && names.iter().filter(|n| holds(frame, n.1, 0.0)).count() == 1 {
            out.push(PlugBox { plug: plug.to_string(), frame });
        }
    }
    out
}

/// The tag of a device with everything in front of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub text: String,
    pub frame: Rect,
    /// Written without a sign as `XM1`, it tags terminals alone.
    pub terminal: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Left,
    Above,
    Below,
    /// At its right or in it, and clearly of no other symbol.
    Own,
}

/// What the texts say about a symbol.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tagged {
    pub tag: String,
    pub block: Option<(Rect, Side)>,
    /// Names of its connections; empty or one for each.
    pub names: Vec<String>,
    /// The number of a terminal.
    pub number: String,
    /// It has a text for the symbol as a whole that is no number.
    pub labelled: bool,
    /// The place comes from a box drawn around it, or could not be told.
    pub place_box: bool,
    pub place_unclear: bool,
    /// The pin of a plug whose device is not clear.
    pub plug_unclear: bool,
    /// Connections with several possible names: none taken, and one taken.
    pub unclear: Vec<(usize, Vec<String>)>,
    pub second: Vec<(usize, [String; 2])>,
    /// Only the tag of a part whose device is not named.
    pub part_only: String,
}

/// The tag before a remark in brackets that is a part of it: `-K1(Fan_1)`. Behind a blank it is a text of its own.
fn before_remark(s: &str) -> &str {
    let inner = |r: &str| !r.is_empty() && r.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.'));
    s.strip_suffix(')').and_then(|h| h.split_once('(')).filter(|(tag, r)| tag.contains('-') && inner(r)).map_or(s, |p| p.0)
}

/// A device after its `-`: a letter, or a number before the letters (`15X1`). A number with a unit (`24V`)
/// is none.
fn device(s: &str) -> bool {
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &s[digits..];
    let letters = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len();
    word(s) && if digits == 0 { letters > 0 } else { digits <= 3 && (1..=3).contains(&letters) && rest[letters..].starts_with(|c: char| c.is_ascii_digit()) }
}

fn signed(s: &str, sign: char) -> bool {
    s.strip_prefix(sign).is_some_and(word)
}

/// `+24V`, `+5 V`, `+24VDC`: a potential, which a sheet writes like a place.
fn is_voltage(s: &str) -> bool {
    let s = s.trim_start_matches('+');
    let unit = s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
    unit.len() < s.len() && unit.trim_start().strip_prefix(['V', 'v']).is_some_and(|r| !r.starts_with(|c: char| c.is_ascii_digit()))
}

/// `+24V1`: a voltage and its number. `+2V1` may be a place.
fn is_numbered_voltage(s: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    s.strip_prefix('+').and_then(|s| s.split_once('V')).is_some_and(|(volts, number)| volts.len() > 1 && digits(volts) && digits(number))
}

/// `=K1+S1`
fn function_and_place(s: &str) -> bool {
    s.strip_prefix('=').and_then(|s| s.split_once('+')).is_some_and(|(a, b)| word(a) && word(b))
}

/// `=K1+S1-K1`, its first parts optional.
pub(crate) fn whole_tag(s: &str) -> bool {
    let Some((head, tail)) = before_remark(s).split_once('-') else { return false };
    // `-?K1`: a tag that is not settled yet.
    let tail = tail.strip_prefix('?').filter(|t| t.starts_with(|c: char| c.is_ascii_uppercase())).unwrap_or(tail);
    device(tail) && (head.is_empty() || signed(head, '=') || signed(head, '+') || function_and_place(head))
}

/// A terminal or a plug: class X of IEC 81346-2.
pub fn is_connector(tag: &str) -> bool {
    let tag = before_remark(tag);
    let s = tag.rsplit_once('-').map_or(tag, |t| t.1);
    let rest = s.trim_start_matches(|c: char| c.is_ascii_digit());
    s.len() - rest.len() <= 3 && rest.starts_with('X') && word(s)
}

/// A terminal, a plug or a terminal block of class TB, as American plans name it: `-TB1`, `-TB24V`.
pub fn is_strip(tag: &str) -> bool {
    let own = before_remark(tag);
    let own = own.rsplit_once('-').map_or(own, |t| t.1);
    is_connector(tag) || own.strip_prefix("TB").is_some_and(word)
}

/// `=A1+S1-X1:7` or `X1:7`: the tag with its sign and the number of a terminal or of the connection of a plug.
fn strip_and_number(s: &str) -> Option<(String, String)> {
    let (tag, number) = s.rsplit_once(':')?;
    let sign = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.');
    if !(1..=5).contains(&number.len()) || !number.chars().all(sign) {
        return None;
    }
    if whole_tag(tag) {
        return Some((tag.to_string(), number.to_string()));
    }
    (is_connector(tag) && tag.contains(|c: char| c.is_ascii_digit())).then(|| (if tag.starts_with(['-', '=', '+']) { tag.to_string() } else { format!("-{tag}") }, number.to_string()))
}

/// `X1-7`, `X12-3.1` without a sign: the strip and the number of a terminal.
fn strip_hyphen_number(s: &str) -> Option<(String, String)> {
    let (tag, number) = s.split_once('-')?;
    let (level, place) = number.split_once('.').unwrap_or((number, "1"));
    let digits = |n: &str| (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    (is_connector(tag) && tag.ends_with(|c: char| c.is_ascii_digit()) && digits(level) && digits(place)).then(|| (format!("-{tag}"), number.to_string()))
}

/// `X0.2`, `X1.10` without a sign: the strip and the number of a terminal, or an input of a controller.
fn strip_dot_number(s: &str) -> Option<(String, String)> {
    let (strip, number) = s.strip_prefix('X')?.split_once('.')?;
    let digits = |n: &str, most: usize| (1..=most).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    (digits(strip, 2) && digits(number, 3)).then(|| (format!("-X{strip}"), number.to_string()))
}

/// A device named without a sign by its sheet: `2Q1`, `2Q1/B` with its row, `7H2/C.1`. `1L1` and `2T1` are
/// connections.
fn numbered(s: &str) -> bool {
    let (head, row) = s.split_once('/').map_or((s, None), |(a, b)| (a, Some(b)));
    let rest = head.trim_start_matches(|c: char| c.is_ascii_digit());
    let end = rest.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let (sheet, class) = (head.len() - rest.len(), &rest[..rest.len() - end.len()]);
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let in_row = |r: &str| r.starts_with(|c: char| c.is_ascii_uppercase()) && (r.len() == 1 || r[1..].strip_prefix('.').is_some_and(digits));
    (1..=3).contains(&sheet) && (1..=3).contains(&class.len()) && digits(end) && row.map_or(!matches!(class, "L" | "T"), in_row)
}

/// How a plan writes the tags of its devices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `-K1`
    Signed,
    /// `2Q1/B`, without a sign and with the number of the sheet.
    BySheet,
    /// `Q101` for most devices, with a sign for a few at most.
    Bare,
}

/// The page with a sign at the words that name a device. `None` without any.
pub fn with_names(page: &Page, words: &BTreeSet<String>) -> Option<Page> {
    let found: Vec<usize> = page.texts.iter().enumerate().filter(|(_, t)| level(t) && t.at[1] < page.height - TITLE_BLOCK && words.contains(t.text.trim())).map(|p| p.0).collect();
    if found.is_empty() {
        return None;
    }
    let mut out = page.clone();
    for k in found {
        out.texts[k].text = format!("-{}", page.texts[k].text.trim());
    }
    Some(out)
}

/// The style of the pages. Without a sign it takes several tags of one kind, and hardly any other.
pub fn style<'a>(pages: impl Iterator<Item = &'a Page>) -> Style {
    let mut found: [BTreeSet<&str>; 3] = Default::default();
    for page in pages {
        for t in page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK) {
            let s = t.text.trim();
            let kinds = [whole_tag(s) && !is_connector(s), numbered(s), bare_tag(s) && !is_connector(s)];
            for k in (0..3).filter(|k| kinds[*k]) {
                found[k].insert(s);
            }
        }
    }
    let [signed, by_sheet, bare] = found.map(|f| f.len());
    // Types of parts look like those with the number of the sheet: `3SB1`.
    if signed == 0 && by_sheet >= UNSIGNED && BARE_SHARE * by_sheet >= bare {
        Style::BySheet
    } else if bare >= BARE && bare >= BARE_SHARE * signed {
        Style::Bare
    } else {
        Style::Signed
    }
}

/// `Q101`, `KM201A`, `X10`, `LSL101`: the letter of a class of devices that hardly a connection begins with, or several.
fn bare_tag(s: &str) -> bool {
    let rest = s.trim_start_matches(|c: char| c.is_ascii_uppercase());
    let end = rest.trim_start_matches(|c: char| c.is_ascii_digit());
    let letters = s.len() - rest.len();
    let class = s.starts_with(['B', 'F', 'G', 'H', 'K', 'M', 'P', 'Q', 'S', 'T', 'X']) || letters >= 3;
    class && (1..=4).contains(&letters) && (1..=4).contains(&(rest.len() - end.len())) && (end.is_empty() || end.len() == 1 && end.as_bytes()[0].is_ascii_uppercase())
}

/// The tag in `F4 · KSD301` right beside a symbol without one, or in it, where it stands nowhere alone and is as large as the
/// tags of the sheet. No other symbol and no connection is near.
fn told_tags(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    let here: Vec<&Text> = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK).collect();
    // `F4.1` is a part of it.
    let heads = |s: &str| here.iter().any(|t| t.text.trim().strip_prefix(s).is_some_and(|n| n.is_empty() || n.starts_with('.')));
    let high = |r: Rect| r[3] - r[1];
    let Some(least) = sheet.blocks.iter().filter(|b| !is_strip(&b.text)).map(|b| high(b.frame)).min_by(f64::total_cmp) else { return };
    let all = told_devices(&here);
    let once = |s: &str| all.iter().filter(|o| o.1 == s).count() == 1;
    let told = all.iter().filter(|(_, s, r)| bare_tag(s) && !is_strip(s) && !numbered_signal(s) && !heads(s) && once(s) && high(*r) >= TYPE_SIZE * least);
    let frame = |g: usize| d.groups[g].frame;
    let devices: Vec<usize> = groups.iter().copied().filter(|g| !terminals::is_circle(page, &d.groups[*g])).collect();
    // The frame around several devices is none of them.
    let around = |g: usize, r: Rect| holds(frame(g), middle(r), 0.0) && devices.iter().any(|o| *o != g && within(frame(*o), frame(g), 0.0));
    let mut of: BTreeMap<usize, Vec<(&str, Rect)>> = BTreeMap::new();
    for (_, s, r) in told {
        if groups.iter().flat_map(|g| &d.groups[*g].pins).any(|p| from_frame(p.at, *r) <= AT_PIN) {
            continue;
        }
        let mut near: Vec<(f64, usize)> = devices.iter().filter(|g| !around(**g, *r)).map(|g| (between(*r, frame(*g)), *g)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let clear = near.get(1).is_none_or(|n| n.0 - near[0].0 >= UNCLEAR);
        // In a symbol with other tags it is one of its parts.
        let parts = |g: usize| sheet.blocks.iter().any(|b| holds(frame(g), middle(b.frame), 0.0));
        if let Some(&(_, g)) = near.first().filter(|n| clear && n.0 <= TOLD && !(n.0 == 0.0 && parts(n.1))) {
            of.entry(g).or_default().push((s, *r));
        }
    }
    for (g, names) in of {
        if let [(s, r)] = names[..] {
            out.entry(g).or_insert_with(|| Tagged { tag: format!("-{s}"), block: Some((r, Side::Own)), ..Tagged::default() });
        }
    }
}

/// The tag in texts that say what the device is after it, `F4 · KSD301` and `B1: door`, with the place of the tag. Lines of
/// a list below each other stand beside no symbol.
pub fn told_devices<'a>(texts: &[&'a Text]) -> Vec<(&'a Text, &'a str, Rect)> {
    let split = |t: &'a Text| {
        let (head, rest) = t.text.trim().split_once(' ')?;
        let (tag, mark) = head.strip_suffix(':').map_or((head, None), |h| (h, Some(rest)));
        let rest = mark.or_else(|| ["· ", "- ", "– ", "— "].iter().find_map(|m| rest.strip_prefix(m)))?;
        rest.contains(|c: char| c.is_alphabetic()).then_some((t, tag))
    };
    let all: Vec<(&Text, &str)> = texts.iter().filter_map(|t| split(t)).collect();
    let in_list = |t: &Text| all.iter().any(|(o, _)| !std::ptr::eq(*o, t) && (o.at[0] - t.at[0]).abs() <= TYPE_EVEN && (o.at[1] - t.at[1]).abs() <= LIST_LINE * t.size);
    let part = |t: &Text, s: &str| {
        let r = t.bounds();
        [r[0], r[1], r[0] + (r[2] - r[0]) * s.chars().count() as f64 / t.text.trim().chars().count().max(1) as f64, r[3]]
    };
    all.iter().filter(|(t, _)| !in_list(t)).map(|(t, s)| (*t, *s, part(t, s))).collect()
}

/// The type of a part in smaller letters right below its tag, both even at one side or in the middle: `OTP16` below `Q01`.
fn type_below(t: &Text, texts: &[&Text]) -> bool {
    let r = t.bounds();
    texts.iter().any(|o| {
        let s = o.text.trim();
        let letters = s.trim_end_matches(|c: char| c.is_ascii_digit());
        let tag = (1..=3).contains(&letters.len()) && letters.bytes().all(|b| b.is_ascii_uppercase()) && (1..=4).contains(&(s.len() - letters.len()));
        // Or with what the part is in the line between.
        let between = |u: &&Text| {
            let (u, q) = (u.bounds(), o.bounds());
            (middle(u)[0] - middle(r)[0]).abs() <= TYPE_EVEN && u[1] >= q[3] - TYPE_EVEN && u[3] <= r[1] + TYPE_EVEN
        };
        let even = |q: Rect| (q[0] - r[0]).abs().min((q[2] - r[2]).abs()).min((middle(q)[0] - middle(r)[0]).abs()) <= TYPE_EVEN;
        let second = || (0.0..=LIST_LINE * t.size).contains(&(r[1] - o.bounds()[3])) && even(o.bounds()) && texts.iter().any(between);
        tag && t.size <= TYPE_SIZE * o.size && (right_below(r, o) || second())
    })
}

/// Below this text, even with it at one side or in the middle.
fn right_below(r: Rect, o: &Text) -> bool {
    let q = o.bounds();
    let even = (q[0] - r[0]).abs().min((q[2] - r[2]).abs()).min((middle(q)[0] - middle(r)[0]).abs()) <= TYPE_EVEN;
    even && (-TYPE_EVEN..=TYPE_GAP * o.size).contains(&(r[1] - q[3]))
}

/// The values of resistors and capacitors right below their tags, `560E` below `-R3` and `100n` below `C1`, and these tags:
/// none of them names a connection. Elsewhere `1M` may be one.
fn part_values(texts: &[Text]) -> Vec<&Text> {
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.').len();
    let unit = |t: &Text| Some(t.text.trim()).filter(|s| digits(s) > 0).map(|s| &s[digits(s)..]).filter(|u| matches!(*u, "E" | "R" | "K" | "k" | "M" | "n" | "p" | "u" | "nF" | "pF" | "uF")).map(str::to_string);
    let class = |t: &Text| {
        let own = t.text.trim().rsplit('-').next().unwrap_or_default();
        Some(own.trim_end_matches(|c: char| c.is_ascii_digit())).filter(|c| matches!(*c, "R" | "RV" | "C") && own.len() > c.len()).map(str::to_string)
    };
    let tags: Vec<(String, &Text)> = texts.iter().filter(|t| level(t)).filter_map(|t| Some((class(t)?, t))).collect();
    let mut out = Vec::new();
    for (unit, t) in texts.iter().filter(|t| !tags.is_empty() && level(t)).filter_map(|t| Some((unit(t)?, t))) {
        let farad = unit.starts_with(['n', 'p', 'u']);
        let r = t.bounds();
        let of = tags.iter().filter(|(c, o)| farad == (c == "C") && t.size <= 1.05 * o.size && right_below(r, o)).map(|o| o.1);
        let before = out.len();
        out.extend(of);
        if out.len() > before {
            out.push(t);
        }
    }
    out
}

/// The name of a connection: `13`, `A1`, `1.2`, `PE`, `1/L1`.
fn connection_name(s: &str) -> bool {
    if matches!(s, "PE" | "N" | "U" | "V" | "W" | "1/L1" | "2/T1" | "3/L2" | "4/T2" | "5/L3" | "6/T3") {
        return true;
    }
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let letters = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_alphabetic()).len();
    let n = letters(s);
    let rest = &s[n..];
    let d = digits(rest);
    if n > 3 || !(1..=3).contains(&d) {
        return false;
    }
    let mut rest = &rest[d..];
    // `250mA`, `50uF` and `2.5A` rate a device; `5A` may be a connection.
    if n == 0 && matches!(rest.trim_start_matches(|c: char| c == '.' || c.is_ascii_digit()), "mA" | "kA" | "AT" | "VA" | "kV" | "kW" | "Hz" | "uF" | "nF" | "pF") {
        return false;
    }
    // `1W` is a connection of a motor, `36W` rates a lamp.
    if n == 0 && d > 1 && rest == "W" {
        return false;
    }
    if let Some(r) = rest.strip_prefix('.') {
        if n == 0 && r.ends_with(['A', 'V', 'W']) {
            return false;
        }
        let d = digits(r);
        if !(1..=2).contains(&d) {
            return false;
        }
        rest = &r[d..];
    }
    rest.len() <= 2 && letters(rest) == rest.len()
}

/// What makes a value of a number: the units that are texts of their own, by the row they are in, and the curves of waves.
struct Units<'a> {
    rows: HashMap<i64, Vec<&'a Text>>,
    curves: Vec<Rect>,
}

impl<'a> Units<'a> {
    fn of(page: &'a Page) -> Units<'a> {
        let mut rows: HashMap<i64, Vec<&Text>> = HashMap::new();
        for u in page.texts.iter().filter(|u| UNITS.contains(&u.text.trim()) && level(u)) {
            rows.entry(u.at[1].floor() as i64).or_default().push(u);
        }
        let curves = page.paths.iter().flat_map(|p| &p.segments).filter(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_))).map(Segment::bounds).collect();
        Units { rows, curves }
    }

    /// The text is a value: `0.40` before a unit that is a text of its own, and the number of phases before the wave of `3~`.
    fn is_value(&self, t: &Text) -> bool {
        let (s, end) = (t.text.trim(), t.at[0] + t.width);
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !level(t) {
            return false;
        }
        if s.split_once('.').is_some_and(|(a, b)| digits(a) && digits(b)) {
            let y = t.at[1].floor() as i64;
            let near = |u: &&Text| (u.at[1] - t.at[1]).abs() <= GROUP_ROW && (u.size - t.size).abs() < 0.1 && (-0.3..=t.size).contains(&(u.at[0] - end));
            return (y - 1..=y + 1).filter_map(|y| self.rows.get(&y)).flatten().any(near);
        }
        matches!(s, "1" | "3") && self.is_wave([end - 0.2 * t.size, t.at[1] - t.size, end + 2.2 * t.size, t.at[1] + 0.3 * t.size], t.size)
    }

    /// The curves in this room behind a text of this size are a wave: lower than wide, unlike the half circle of a contact.
    fn is_wave(&self, room: Rect, size: f64) -> bool {
        let curves = self.curves.iter().copied().filter(|b| within(*b, room, 0.0));
        curves.reduce(crate::page::union).is_some_and(|b| b[0] <= room[0] + size && b[2] - b[0] >= (0.5 * size).max(WAVE * (b[3] - b[1])))
    }
}

/// `1A` and `220V`; `0V` is a potential.
fn is_rating(s: &str) -> bool {
    s.strip_suffix(['A', 'V']).is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit() || b == b'.') && n.parse::<f64>().is_ok_and(|n| n > 0.0))
}

/// `3x14AWG`, `3 G 1,5`
fn cable_data(s: &str) -> bool {
    let c: Vec<char> = s.chars().collect();
    let digit = |k: Option<usize>| k.is_some_and(|k| c[k].is_ascii_digit());
    (0..c.len()).any(|k| {
        let near = |mut it: Box<dyn Iterator<Item = usize>>| it.find(|i| !c[*i].is_whitespace());
        matches!(c[k], 'x' | 'X' | 'G') && digit(near(Box::new((0..k).rev()))) && digit(near(Box::new(k + 1..c.len())))
    })
}

/// `/12.4`: where else the cable is drawn.
fn to_sheet(s: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    s.strip_prefix('/').and_then(|s| s.split_once('.')).is_some_and(|(sheet, column)| digits(sheet) && digits(column))
}

/// The devices the plan names with a sign on any page, its lists too: `K5` of `-K5` and of `=A1+S1-K5:13`.
pub fn signed_names(pages: &[Page]) -> BTreeSet<&str> {
    let words = pages.iter().flat_map(|p| &p.texts).flat_map(|t| t.text.split_whitespace());
    let tags = words.map(|s| s.split_once(':').map_or(s, |p| p.0)).filter(|s| whole_tag(s) && !is_connector(s));
    tags.filter_map(|s| s.split_once('-')).map(|p| p.1).collect()
}

/// The strips and plugs the plan names with a sign on any page: `X5` of `-X5` and of `=A1+S1-X5:3`.
pub fn signed_strips(pages: &[Page]) -> BTreeSet<&str> {
    let tags = pages.iter().flat_map(|p| &p.texts).map(|t| t.text.trim()).map(|s| s.split_once(':').map_or(s, |p| p.0));
    tags.filter(|s| whole_tag(s) && is_connector(s)).filter_map(|s| s.split_once('-')).map(|p| p.1).collect()
}

/// The page with the sign at the tags it writes without one: `K5`, right below it where the device itself is drawn,
/// `/27.4`, and `-K5` is among the `known` names of the plan. `None` without such a tag.
pub fn with_signs(page: &Page, known: &BTreeSet<&str>) -> Option<Page> {
    let places: Vec<&Text> = page.texts.iter().filter(|t| level(t) && to_sheet(t.text.trim())).collect();
    let referred = |t: &Text| {
        places.iter().any(|p| {
            let down = p.at[1] - t.at[1];
            let even = (p.at[0] - t.at[0]).abs().min((p.end()[0] - t.end()[0]).abs());
            down > 0.0 && down <= LINE_GAP * t.size && even <= REFERENCE_EVEN
        })
    };
    let found: Vec<usize> = page.texts.iter().enumerate().filter(|(_, t)| level(t) && known.contains(t.text.trim()) && referred(t)).map(|p| p.0).collect();
    if found.is_empty() {
        return None;
    }
    let mut out = page.clone();
    for k in found {
        out.texts[k].text = format!("-{}", page.texts[k].text.trim());
    }
    Some(out)
}

/// Level or upright.
pub fn squarely(t: &Text) -> bool {
    let m = t.angle.rem_euclid(90.0);
    !(0.5..=89.5).contains(&m)
}

pub fn from_frame(p: Point, r: Rect) -> f64 {
    (r[0] - p[0]).max(0.0).max(p[0] - r[2]).hypot((r[1] - p[1]).max(0.0).max(p[1] - r[3]))
}

pub fn between(a: Rect, b: Rect) -> f64 {
    (a[0] - b[2]).max(0.0).max(b[0] - a[2]).hypot((a[1] - b[3]).max(0.0).max(b[1] - a[3]))
}

/// The only one of the values with this sign in the title block: whole texts (`=A1`) and a sign alone with its value
/// at its right.
fn of_sheet(page: &Page, sign: char) -> String {
    let field: Vec<&Text> = page.texts.iter().filter(|t| level(t) && t.at[1] >= page.height - TITLE_BLOCK).collect();
    let mut found: BTreeSet<String> = field.iter().filter(|t| {
        let s = t.text.trim();
        signed(s, sign) && !is_voltage(s) && !(sign == '=' && parts::local_function(page, t))
    }).map(|t| t.text.trim().to_string()).collect();
    for t in field.iter().filter(|t| t.text.trim().chars().eq([sign])) {
        let end = t.at[0] + t.width;
        let row = (0.3 * if t.size > 0.0 { t.size } else { 2.0 }).max(0.5);
        let right = field.iter().filter(|n| word(n.text.trim()) && !is_voltage(n.text.trim()) && (n.at[1] - t.at[1]).abs() <= row && (-0.5..=SIGN_GAP).contains(&(n.at[0] - end)));
        if let Some(n) = right.min_by(|a, b| a.at[0].total_cmp(&b.at[0])) {
            found.insert(format!("{sign}{}", n.text.trim()));
        }
    }
    found.retain(|s| !is_numbered_voltage(s));
    if found.len() == 1 { found.pop_first().unwrap_or_default() } else { String::new() }
}

/// The function `=…` of the sheet in its title block.
pub fn sheet_function(page: &Page) -> String {
    of_sheet(page, '=')
}

/// The place `+…` of the sheet in its title block.
pub fn sheet_place(page: &Page) -> String {
    of_sheet(page, '+')
}

/// The tags on a page. One without a sign gets it where the plan has both.
pub fn blocks(page: &Page, style: Style) -> Vec<Block> {
    if style == Style::BySheet {
        let texts = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK).map(|t| (t.text.trim(), t.bounds()));
        return texts.filter(|(s, _)| numbered(s) || is_connector(s) && s.ends_with(|c: char| c.is_ascii_digit())).map(|(s, frame)| Block { text: s.into(), frame, terminal: !numbered(s) }).collect();
    }
    let texts: Vec<&Text> = page.texts.iter().filter(|t| level(t) && !t.text.trim().is_empty()).collect();
    let column = |a: &Text, b: &Text| (a.at[0] - b.at[0]).abs() <= COLUMN || a.width > 0.0 && b.width > 0.0 && (a.at[0] + a.width - b.at[0] - b.width).abs() <= COLUMN;
    let letters = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic());
    let positive: Vec<(&str, Rect)> = texts.iter().filter_map(|t| Some((t.text.trim().strip_prefix('+').filter(|s| letters(s))?, t.bounds()))).collect();
    let heads: Vec<&Text> = texts.iter().copied().filter(|t| Some(t.text.trim()).is_some_and(|s| is_place(s) || signed(s, '=') || function_and_place(s))).collect();
    let mut out = Vec::new();
    for t in &texts {
        let mut text = t.text.trim().to_string();
        if !whole_tag(&text) || t.at[1] >= page.height - TITLE_BLOCK {
            continue;
        }
        let (mut frame, mut lowest) = (t.bounds(), *t);
        for _ in 0..2 {
            let mut above = heads.iter().filter(|o| {
                let up = lowest.at[1] - o.at[1];
                !std::ptr::eq(**o, lowest) && (o.size - lowest.size).abs() < 0.3 && column(o, lowest) && up > 0.0 && up <= LINE_GAP * lowest.size
            });
            let (Some(o), None) = (above.next(), above.next()) else { break };
            let s = o.text.trim();
            if s.starts_with('=') && text.contains('=') || s.starts_with('+') && text.starts_with('=') || s.contains('+') && text.contains('+') {
                break;
            }
            text.insert_str(0, s);
            let r = o.bounds();
            frame = [frame[0].min(r[0]), frame[1].min(r[1]), frame[2].max(r[2]), frame[3]];
            lowest = o;
        }
        // `-UP` with `+UP` beside it is a sign of polarity. In plans with signs the symbol beside it is left without a tag.
        if text.strip_prefix('-').is_some_and(|s| positive.iter().any(|p| p.0 == s && between(p.1, frame) <= POLARITY)) {
            if style == Style::Bare {
                continue;
            }
            text.clear();
        }
        out.push(Block { text, frame, terminal: false });
    }
    if style == Style::Bare {
        let bare = texts.iter().filter(|t| t.at[1] < page.height - TITLE_BLOCK && bare_tag(t.text.trim()) && !numbered_signal(t.text.trim()) && !type_below(t, &texts));
        out.extend(bare.map(|t| Block { text: format!("-{}", t.text.trim()), frame: t.bounds(), terminal: false }));
        return out;
    }
    // No other tag is that of the symbol beside the one of several devices.
    let several = texts.iter().filter(|t| t.at[1] < page.height - TITLE_BLOCK && of_several(t.text.trim()));
    out.extend(several.map(|t| Block { text: String::new(), frame: t.bounds(), terminal: false }));
    // `K1` as large as the tags names the device `-K1` of the sheet. Without one it is not clear, and no other tag is
    // that of the symbol beside it.
    let sizes: Vec<f64> = texts.iter().filter(|t| whole_tag(t.text.trim())).map(|t| t.size).collect();
    let coils = ["A1", "A2"].iter().all(|s| texts.iter().any(|t| t.text.trim() == *s));
    for t in texts.iter().filter(|t| t.at[1] < page.height - TITLE_BLOCK && without_sign(t.text.trim(), coils) && sizes.iter().any(|s| (s - t.size).abs() < 0.1)) {
        let tag = format!("-{}", t.text.trim());
        let known = out.iter().any(|b| b.text == tag);
        out.push(Block { text: if known { tag } else { String::new() }, frame: t.bounds(), terminal: false });
    }
    out
}

/// `-C1/C2/C3`: one symbol that stands for several devices of a kind, drawn as one line.
fn of_several(s: &str) -> bool {
    let Some((first, more)) = s.split_once('/') else { return false };
    let kind = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
    let own = first.rsplit_once('-').map_or("", |t| t.1);
    whole_tag(first) && more.split('/').all(|m| device(m) && m.len() > kind(m).len() && kind(m) == kind(own))
}

/// Symbols with a tag below them and the next tag of their kind in the line under it, as none of both is clearly theirs:
/// the symbol right above one of them, that looks the same, has none.
fn of_a_column(d: &Drawing, groups: &[usize], blocks: &[Block], out: &BTreeMap<usize, Tagged>) -> Vec<usize> {
    let kind = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
    let close = |a: f64, b: f64| (a - b).abs() <= ROW_EVEN;
    out.iter().filter(|(g, t)| {
        let Some((b, Side::Below)) = t.block.filter(|b| b.1 == Side::Below) else { return false };
        let r = d.groups[**g].frame;
        let Some(own) = blocks.iter().find(|o| o.frame == b) else { return false };
        let under = blocks.iter().any(|o| {
            let gap = o.frame[1] - b[3];
            o.text != own.text && kind(&o.text) == kind(&own.text) && (-0.5..=b[3] - b[1]).contains(&gap) && o.frame[0] <= b[2] && b[0] <= o.frame[2] && !out.values().any(|t| t.block.is_some_and(|b| b.0 == o.frame))
        });
        let above = |o: &usize| {
            let f = d.groups[*o].frame;
            !out.contains_key(o) && close(f[0], r[0]) && close(f[2], r[2]) && close(f[3] - f[1], r[3] - r[1]) && f[1] < r[1] && r[1] - f[3] <= r[3] - r[1]
        };
        under && groups.iter().any(above)
    }).map(|t| *t.0).collect()
}

/// `K1`, a letter that stands for devices and hardly for connections; `A2` only where no `A1` and `A2` of coils are.
fn without_sign(s: &str, coils: bool) -> bool {
    s.strip_prefix('A').filter(|_| !coils).or_else(|| s.strip_prefix(['B', 'D', 'F', 'G', 'H', 'K', 'M', 'P', 'Q', 'R', 'S', 'T', 'Y'])).is_some_and(|n| (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Texts as `T1` and `T2`, each at a connection of this symbol: they name the connections and are no tags without a sign.
fn names_like_tags(page: &Page, g: &Group) -> Vec<Rect> {
    let at_pin = |r: Rect| g.pins.iter().any(|p| from_frame(p.at, r) <= AT_PIN);
    let near: Vec<(&str, Rect)> = page.texts.iter().filter(|t| level(t) && without_sign(t.text.trim(), false)).map(|t| (t.text.trim(), t.bounds())).filter(|t| at_pin(t.1)).collect();
    let alike = |a: &str, b: &str| a != b && a.len() == b.len() && a[..1] == b[..1];
    near.iter().filter(|a| near.iter().any(|b| alike(a.0, b.0))).map(|a| a.1).collect()
}

/// The tags of cables: at the end of a single line across conductors that is joined with nothing. They name no
/// device.
fn cable_tags(page: &Page, w: &Wiring, blocks: &[Block]) -> BTreeSet<usize> {
    // The tag with its data below, where the line often begins.
    let data: Vec<Rect> = page.texts.iter().filter(|t| level(t) && (cable_data(&t.text) || to_sheet(t.text.trim()))).map(Text::bounds).collect();
    let reach: Vec<Rect> = blocks.iter().map(|b| {
        let mut r = b.frame;
        let mut data = data.iter().filter(|q| (CABLE_LAPS * (r[3] - r[1])..=CABLE_DATA * (r[3] - r[1])).contains(&(q[1] - r[3])) && q[0] < r[2] && q[2] > r[0]);
        if let (Some(q), None) = (data.next(), data.next()) {
            r = [r[0].min(q[0]), r[1], r[2].max(q[2]), q[3]];
        }
        r
    }).collect();
    let wire_of: HashMap<usize, usize> = w.wires.iter().enumerate().flat_map(|(k, l)| l.paths.iter().map(move |p| (*p, k))).collect();
    let free = |own: usize, q: Point| {
        page.paths.iter().enumerate().filter(|(i, _)| *i != own).flat_map(|(_, p)| &p.segments).all(|s| match s {
            Segment::Line(a, b) => crate::labels::from_line(q, *a, *b) > CABLE_CORNER,
            s => from_frame(q, s.bounds()) > CABLE_CORNER,
        })
    };
    let crosses = |a: Point, b: Point, own: Option<usize>| {
        w.wires.iter().enumerate().filter(|(k, _)| Some(*k) != own).any(|(_, l)| {
            (0..2).any(|k| {
                let m = 1 - k;
                // The line stands on axis `k`, the conductor runs along it.
                (a[k] - b[k]).abs() <= 0.05 && (l.a[m] - l.b[m]).abs() <= 0.05 && l.a[k].min(l.b[k]) < a[k] && a[k] < l.a[k].max(l.b[k]) && a[m].min(b[m]) + CABLE_BEYOND < l.a[m] && l.a[m] < a[m].max(b[m]) - CABLE_BEYOND
            })
        })
    };
    let mut out = BTreeSet::new();
    for (i, p) in page.paths.iter().enumerate() {
        let [Segment::Line(a, b)] = p.segments[..] else { continue };
        let near: BTreeSet<usize> = (0..blocks.len()).filter(|k| from_frame(a, reach[*k]).min(from_frame(b, reach[*k])) <= CABLE_NEAR).collect();
        let wire = wire_of.get(&i).copied();
        if near.is_subset(&out) || wire.is_some_and(|k| w.nets[w.net_of[k]].wires.len() > 1) {
            continue;
        }
        if crosses(a, b, wire) && free(i, a) && free(i, b) {
            out.extend(near);
        }
    }
    out
}

/// The box of a device, drawn through or dashed, whose tag stands at the upper end of its left side or above its upper
/// left corner.
#[derive(Clone, Debug)]
pub struct DeviceBox {
    pub tag: Rect,
    pub frame: Rect,
    /// The tag stands below it, as at the card of a control.
    pub below: bool,
}

/// The boxes of devices with no other device in them: what is drawn inside is a part of the device.
pub fn device_boxes(page: &Page, blocks: &[Block]) -> Vec<DeviceBox> {
    boxes_with_others(page, blocks, &[]).into_iter().map(|b| b.0).collect()
}

/// The boxes of devices, and in each the boxes of the other devices there, as the control unit in the box of a drive: the
/// largest of `frames` around the tag of each. With another tag in it that has no such box it is not clear what is whose.
fn boxes_with_others(page: &Page, blocks: &[Block], frames: &[Rect]) -> Vec<(DeviceBox, Vec<Rect>)> {
    let devices: Vec<&Block> = blocks.iter().filter(|b| !b.terminal && !is_connector(&b.text)).collect();
    if devices.is_empty() {
        return Vec::new();
    }
    let sides = long_edges(page.paths.iter());
    let [rows, columns] = &sides;
    let same = |a: f64, b: f64| (a - b).abs() <= DASH_GAP;
    let cards = Cards::of(page);
    // Tags that stand below a box, and the boxes of them.
    let mut low: Vec<(&Block, Rect)> = Vec::new();
    // The tag, its box, and the other tags in it with the boxes around them.
    let mut found: Vec<(Rect, Rect, Vec<(Rect, Option<Rect>)>)> = Vec::new();
    for b in devices.iter().filter(|b| !b.text.is_empty()) {
        let r = b.frame;
        let over = if names_a_card(&b.text) { cards.over(r) } else { None };
        // The box below it has a tag below it as well.
        let in_rows = || over.is_some() && cards.under(r).is_some_and(|f| devices.iter().any(|o| o.frame != r && names_a_card(&o.text) && cards.over(o.frame) == Some(f)));
        let first = |fits: &dyn Fn(&[f64; 3]) -> bool| columns.iter().filter(|c| (-0.5..=DEVICE_TAG).contains(&(c[2] - r[2])) && fits(c)).min_by(|a, b| a[2].total_cmp(&b[2])).copied();
        let own = |c: [f64; 3]| own_side(b, c, rows, &devices);
        let left = match first(&|c| c[0] - 0.5 <= r[3] && r[1] - c[0] <= DEVICE_TAG) {
            Some(c) => own(c),
            None => first(&|c| c[0] < r[1] && r[1] < c[1]).and_then(own).or_else(|| side_below(r, rows, columns).filter(|_| !in_rows()).copied()),
        };
        let Some(left) = left else {
            low.extend(over.map(|f| (*b, f)));
            continue;
        };
        let across = |y: f64| rows.iter().filter(move |l| same(l[2], y) && same(l[0], left[2])).map(|l| l[1]).collect::<Vec<_>>();
        let (top, bottom) = (across(left[0]), across(left[1]));
        let right = top.iter().filter(|x| bottom.iter().any(|b| same(**x, *b)) && columns.iter().any(|c| same(c[2], **x) && c[0] <= left[0] + DASH_GAP && c[1] >= left[1] - DASH_GAP));
        let Some(right) = right.max_by(|a, b| a.total_cmp(b)) else { continue };
        let frame = [left[2], left[0], *right, left[1]];
        // Several tags above one line: it may be that of several boxes.
        let over = |o: Rect| r[2] > frame[0] + 0.5 && (frame[0]..=frame[2]).contains(&middle(o)[0]) && (0.0..=BOX_TAGS).contains(&(frame[1] - o[3]));
        if devices.iter().any(|o| o.text != b.text && over(o.frame)) {
            continue;
        }
        let area = |r: Rect| (r[2] - r[0]) * (r[3] - r[1]);
        let is_box = |f: &Rect| within(*f, frame, 0.3) && (f[2] - f[0]).min(f[3] - f[1]) >= DEVICE_SIDE && area(*f) <= OWN_SHARE * area(frame);
        let of_its_own = |tag: Rect| frames.iter().copied().filter(|f| is_box(f) && within(tag, *f, 0.0)).max_by(|a, b| area(*a).total_cmp(&area(*b)));
        found.push((r, frame, devices.iter().filter(|o| holds(frame, middle(o.frame), 0.0)).map(|o| (o.frame, of_its_own(o.frame))).collect()));
    }
    // A device in the box may have its tag beside a box of its own, as the brake in that of a motor. The smallest first: what
    // is in that one has to be clear as well.
    let area = |r: Rect| (r[2] - r[0]) * (r[3] - r[1]);
    let mut by_size: Vec<usize> = (0..found.len()).collect();
    by_size.sort_by(|a, b| area(found[*a].1).total_cmp(&area(found[*b].1)));
    let mut clear: Vec<Option<Vec<Rect>>> = vec![None; found.len()];
    for k in by_size {
        let frame = found[k].1;
        let beside = |tag: Rect| {
            let own = found.iter().zip(&clear).find(|(o, others)| o.0 == tag && others.is_some()).map(|o| o.0.1);
            own.filter(|f| !frames.is_empty() && within(*f, frame, 0.3) && area(*f) <= OWN_SHARE * area(frame))
        };
        let others: Option<Vec<Rect>> = found[k].2.iter().map(|(tag, own)| own.or_else(|| beside(*tag))).collect();
        clear[k] = others;
    }
    let mut out: Vec<(DeviceBox, Vec<Rect>)> = found.iter().zip(clear).filter_map(|(f, others)| Some((DeviceBox { tag: f.0, frame: f.1, below: false }, others?))).collect();
    // The lowest first: what is below a tag is no rival where it has its own.
    low.sort_by(|a, b| b.0.frame[1].total_cmp(&a.0.frame[1]));
    for (b, frame) in low {
        let inside = || devices.iter().any(|o| holds(frame, middle(o.frame), 0.0));
        let owned = |r: Rect| out.iter().any(|o| within(r, o.0.frame, 0.3));
        if !inside() && !another_at(b, frame, &devices, &cards) && !cards.rival(b.frame, frame, owned) {
            out.push((DeviceBox { tag: b.frame, frame, below: true }, Vec::new()));
        }
    }
    out
}

/// The part of the left side of a box that is that of the device `b`. Boxes on each other share a line: each begins at a
/// level line beside its tag. With another tag beside the side and no such line it is not clear what the box is of.
fn own_side(b: &Block, side: [f64; 3], rows: &[[f64; 3]], devices: &[&Block]) -> Option<[f64; 3]> {
    let [from, to, x] = side;
    let beside = |r: Rect| (-0.5..=DEVICE_TAG).contains(&(x - r[2])) && (from..=to).contains(&middle(r)[1]);
    let others: Vec<Rect> = devices.iter().filter(|o| !o.text.is_empty() && o.text != b.text && beside(o.frame)).map(|o| o.frame).collect();
    let lines = || rows.iter().filter(|l| (l[0] - x).abs() <= DASH_GAP && from + DASH_GAP < l[2] && l[2] < to - DASH_GAP).map(|l| l[2]);
    let start = |r: Rect| std::iter::once(from).chain(lines()).filter(|y| y - 0.5 <= r[3] && r[1] - y <= DEVICE_TAG).min_by(f64::total_cmp);
    let top = start(b.frame)?;
    // A line beside a tag begins a box only below that of another one.
    if top > from && !others.iter().any(|o| o[1] < b.frame[1]) {
        return None;
    }
    let mut bottom = to;
    for o in others.iter().filter(|o| o[1] > b.frame[1]) {
        bottom = bottom.min(start(*o).filter(|y| *y > top)?);
    }
    (bottom - top >= DEVICE_SIDE).then_some([top, bottom, x])
}

/// The left side of the box whose upper left corner is close below a tag. Between two lines the text may be that of
/// either box, or of a table.
fn side_below<'a>(tag: Rect, rows: &[[f64; 3]], columns: &'a [[f64; 3]]) -> Option<&'a [f64; 3]> {
    let close = |d: f64| (-0.5..=DEVICE_TAG).contains(&d);
    if rows.iter().any(|l| l[0] <= tag[0] && l[1] >= tag[2] && close(tag[1] - l[2])) {
        return None;
    }
    let top = rows.iter().filter(|l| close(l[2] - tag[3]) && (tag[0] - l[0]).abs() <= DEVICE_TAG && tag[0] < l[1]).min_by(|a, b| a[2].total_cmp(&b[2]))?;
    columns.iter().find(|c| (c[2] - top[0]).abs() <= DASH_GAP && (c[0] - top[2]).abs() <= DASH_GAP)
}

/// The text may be the tag of a card when it stands below it: a letter and a number, no cable and no potential.
fn names_a_card(tag: &str) -> bool {
    let name = tag.rsplit('-').next().unwrap_or_default();
    let potential = |s: &str| crate::kinds::is_potential(s) || crate::kinds::is_supply(s);
    name.bytes().any(|b| b.is_ascii_digit()) && !of_cable(tag) && !potential(name) && !potential(name.trim_start_matches(|c: char| c.is_ascii_digit()))
}

/// Another tag stands at the box above the tag `b`: it is not clear whose the box is. One above it may be that of the card
/// on top of it.
fn another_at(b: &Block, frame: Rect, devices: &[&Block], cards: &Cards) -> bool {
    let far = |r: Rect| BELOW_BOX * (r[3] - r[1]);
    let at_it = |o: Rect| {
        let along = frame[0] <= o[0] + BELOW_EVEN && o[0] < frame[2] - BELOW_EVEN;
        let beside = (-0.5..=DEVICE_TAG).contains(&(frame[0] - o[2])) && frame[1] <= o[3] && o[1] <= frame[3];
        let above = (-0.5..=far(o)).contains(&(frame[1] - o[3])) && cards.over(o).is_none();
        beside || along && (above || (-0.5..=far(o)).contains(&(o[1] - frame[3])))
    };
    devices.iter().any(|o| o.text != b.text && !of_cable(&o.text) && at_it(o.frame))
}

/// What the cards of a sheet are drawn of, as lines or as rectangles.
struct Cards {
    parts: Vec<Segment>,
    rows: Vec<[f64; 3]>,
    columns: Vec<[f64; 3]>,
}

impl Cards {
    fn of(page: &Page) -> Cards {
        let sides = |s: &Segment| match s {
            Segment::Rect(a, b) => {
                let c = [*a, [b[0], a[1]], *b, [a[0], b[1]]];
                (0..4).map(|k| Segment::Line(c[k], c[(k + 1) % 4])).collect()
            }
            s => vec![s.clone()],
        };
        let all = Path { segments: page.paths.iter().flat_map(|p| &p.segments).flat_map(sides).collect(), ..Path::default() };
        let [rows, columns] = long_edges(std::iter::once(&all));
        Cards { parts: all.segments, rows, columns }
    }

    /// The box whose lower left corner is right above the tag, as the card of a control: the tag begins at its left side.
    /// Cards side by side have their lines in common, each ends at the next upright one.
    fn over(&self, tag: Rect) -> Option<Rect> {
        let far = BELOW_BOX * (tag[3] - tag[1]);
        let foot = self.rows.iter().filter(|l| l[0] < tag[2] && tag[0] < l[1] && (-0.5..=far).contains(&(tag[1] - l[2]))).map(|l| l[2]).max_by(f64::total_cmp)?;
        let left = self.columns.iter().filter(|c| (c[2] - tag[0]).abs() <= BELOW_EVEN && near(c[1], foot)).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
        let right = self.columns.iter().filter(|c| c[2] - left[2] >= DEVICE_SIDE && c[0] <= left[0] + DASH_GAP && c[1] >= foot - DASH_GAP).map(|c| c[2]).min_by(f64::total_cmp)?;
        self.closed([left[2], left[0], right, foot])
    }

    /// The box whose upper left corner is right below the tag.
    fn under(&self, tag: Rect) -> Option<Rect> {
        let top = self.rows.iter().filter(|l| l[0] < tag[2] && tag[0] < l[1] && (-0.5..=BELOW_CLEAR).contains(&(l[2] - tag[3]))).map(|l| l[2]).min_by(f64::total_cmp)?;
        let left = self.columns.iter().filter(|c| (c[2] - tag[0]).abs() <= BELOW_EVEN && near(c[0], top)).max_by(|a, b| (a[1] - a[0]).total_cmp(&(b[1] - b[0])))?;
        let right = self.columns.iter().filter(|c| c[2] - left[2] >= DEVICE_SIDE && c[0] <= top + DASH_GAP && c[1] >= left[1] - DASH_GAP).map(|c| c[2]).min_by(f64::total_cmp)?;
        self.closed([left[2], top, right, left[1]])
    }

    fn closed(&self, f: Rect) -> Option<Rect> {
        let line = |y: f64| self.rows.iter().any(|l| near(l[2], y) && l[0] <= f[0] + DASH_GAP && l[1] >= f[2] - DASH_GAP);
        (line(f[1]) && line(f[3])).then_some(f)
    }

    /// Something else the tag below the card may be of is drawn beside it or below it: all but upright conductors, the
    /// connections at the lower side of the card and what is in a box with a tag of its own.
    fn rival(&self, tag: Rect, card: Rect, owned: impl Fn(Rect) -> bool) -> bool {
        let foot = card[3];
        // In the corner of a box that begins where the card ends.
        let y = middle(tag)[1];
        let ends = |c: &[f64; 3]| self.rows.iter().any(|l| near(l[2], c[1]) && near(l[0], c[2]) && l[1] > tag[2]);
        if self.columns.iter().any(|c| c[2] <= tag[0] + BELOW_EVEN && near(c[0], foot) && y < c[1] && ends(c)) {
            return true;
        }
        self.parts.iter().any(|s| {
            let r = s.bounds();
            let conductor = matches!(s, Segment::Line(a, b) if (a[0] - b[0]).abs() <= BOX_TOUCH);
            let pin = r[1] <= foot + FOOT && r[3] <= foot + TERMINAL_SIZE;
            let gap = |k: usize| (r[k] - tag[k + 2]).max(tag[k] - r[k + 2]);
            !conductor && !pin && gap(0) <= BESIDE_CLEAR && gap(1) <= BELOW_CLEAR && !owned(r)
        })
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= DASH_GAP
}

struct PlaceBox {
    /// Empty when several places stand at its corner.
    place: String,
    frame: Rect,
}

/// The name of a potential behind a `+`, or a number alone: `+PE`, `+UB`, `+V`, `+10`. Beside the corner of a frame it is no place.
fn names_potential(place: &str) -> bool {
    let name = place.trim_start_matches('+');
    crate::kinds::is_supply(name) || matches!(name, "PEN" | "UB" | "V" | "M" | "VS" | "US" | "UN") || name.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// The sides of a box: both level ones from `x0` to `x1`, both steep ones from `y0` to `y1`.
fn closed(rows: &[[f64; 3]], columns: &[[f64; 3]]) -> Vec<Rect> {
    let same = |a: f64, b: f64| (a - b).abs() <= BOX_TOUCH;
    let upright = |x: f64, y0: f64, y1: f64| columns.iter().any(|v| same(v[2], x) && same(v[0], y0) && same(v[1], y1));
    let (mut out, mut seen) = (Vec::new(), HashSet::new());
    for &[x0, x1, y0] in rows {
        for &[u0, u1, y1] in rows {
            if y1 - y0 < PLACE_SIDE || !same(u0, x0) || !same(u1, x1) || !upright(x0, y0, y1) || !upright(x1, y0, y1) {
                continue;
            }
            if seen.insert([x0, y0, x1, y1].map(|v| (v * 10.0).round() as i64)) {
                out.push([x0, y0, x1, y1]);
            }
        }
    }
    out
}

/// The boxes of places: all in them is at the place written at their upper left corner. At a frame of dashes without one there
/// it may also stand above the corner, or upright beside it, if it is of nothing else: no line on its other side is as near,
/// and it is in no other box.
fn place_boxes(page: &Page, blocks: &[Block]) -> Vec<PlaceBox> {
    let upright_text = |t: &Text| (t.angle.rem_euclid(180.0) - 90.0).abs() < 0.5;
    let places: Vec<(&str, Rect, bool)> = page.texts.iter().filter(|t| (level(t) || upright_text(t)) && is_place(t.text.trim())).map(|t| (t.text.trim(), t.bounds(), level(t))).collect();
    if places.is_empty() {
        return Vec::new();
    }
    // A line of a tag is no place of a box.
    let of_tag = |s: &str, r: Rect| blocks.iter().any(|b| b.text != s && within(r, b.frame, 0.1));
    let places: Vec<(&str, Rect, bool)> = places.into_iter().filter(|(s, r, _)| !of_tag(s, *r)).collect();
    let key = |f: &Rect| f.map(|v| (v * 10.0).round() as i64);
    // Drawn in single lines, or whole.
    let boxes = |paths: &[&Path]| -> Vec<Rect> {
        let [rows, columns] = edges(paths.iter().copied(), PLACE_SIDE, |_, _| false);
        let mut out = closed(&rows, &columns);
        let mut seen: HashSet<[i64; 4]> = out.iter().map(key).collect();
        let whole = paths.iter().filter(|p| p.stroke.is_some()).flat_map(|p| &p.segments).filter(|s| matches!(s, Segment::Rect(..))).map(Segment::bounds);
        out.extend(whole.filter(|r| r[2] - r[0] >= PLACE_SIDE && r[3] - r[1] >= PLACE_SIDE && seen.insert(key(r))));
        out
    };
    let frames = boxes(&page.paths.iter().collect::<Vec<_>>());
    let dashes: Vec<&Path> = page.paths.iter().filter(|p| p.stroke.as_ref().is_some_and(|s| !s.dash.is_empty())).collect();
    let dashed: HashSet<[i64; 4]> = boxes(&dashes).iter().map(key).collect();
    let mut out = Vec::new();
    for &frame in &frames {
        let [x0, y0, ..] = frame;
        let left = |r: &Rect| x0 - PLACE_CORNER <= r[2] && r[2] <= x0 + 0.5;
        let at_corner = |r: &Rect| left(r) && r[1] - PLACE_CORNER <= y0 && y0 <= r[3] + 0.5;
        let mut found: BTreeSet<&str> = places.iter().filter(|p| p.2 && at_corner(&p.1) && !names_potential(p.0)).map(|p| p.0).collect();
        if found.is_empty() && dashed.contains(&key(&frame)) {
            let above = |r: &Rect| y0 - PLACE_CORNER <= r[3] && r[3] <= y0 + 0.5 && (r[0] - x0).abs() <= PLACE_EDGE;
            let beside = |r: &Rect| left(r) && (r[1] - y0).abs() <= PLACE_EDGE;
            let near = places.iter().filter(|(s, r, level)| !names_potential(s) && if *level { above(r) } else { beside(r) });
            found = near.filter(|(_, r, level)| of_frame(page, &frames, frame, *r, usize::from(*level))).map(|p| p.0).collect();
        }
        if let Some(first) = found.first() {
            out.push(PlaceBox { place: if found.len() == 1 { first.to_string() } else { String::new() }, frame });
        }
    }
    out
}

/// The text `r` before a frame in the direction `k`, 0 left of it and 1 above it, is of this frame: no other line is between
/// them or as near to the text, no conductor ends in front of it, and no box has it that does not have the frame too.
fn of_frame(page: &Page, frames: &[Rect], frame: Rect, r: Rect, k: usize) -> bool {
    let gap = (frame[k] - r[k + 2]).max(PLACE_EDGE) + BOX_TOUCH;
    // All round the text up to the frame, which has its own side there.
    let mut room = [r[0] - PLACE_EDGE, r[1] - PLACE_EDGE, r[2] + PLACE_EDGE, r[3] + PLACE_EDGE];
    (room[k], room[k + 2]) = (r[k] - gap, frame[k] - BOX_TOUCH);
    let other = page.paths.iter().flat_map(|p| &p.segments).any(|s| {
        let b = s.bounds();
        // Around both, as the frame of the sheet.
        let around = !matches!(s, Segment::Line(..)) && within(frame, b, 0.0) && within(r, b, 0.0);
        !around && b[0] <= room[2] && room[0] <= b[2] && b[1] <= room[3] && room[1] <= b[3]
    });
    let inside = frames.iter().any(|f| holds(*f, middle(r), 0.0) && !within(frame, *f, BOX_TOUCH));
    !other && !inside && !led_to(page, r, 1 - k)
}

/// A line in the row of the text, which runs in the direction `k`, ends before it or behind it at no other line.
fn led_to(page: &Page, r: Rect, k: usize) -> bool {
    let lines = || page.paths.iter().flat_map(|p| &p.segments).filter_map(Segment::ends);
    let at = |p: Point, q: Point| (p[0] - q[0]).abs() <= BOX_TOUCH && (p[1] - q[1]).abs() <= BOX_TOUCH;
    lines().any(|(a, b)| {
        let in_row = (a[1 - k] - b[1 - k]).abs() <= BOX_TOUCH && (r[1 - k]..=r[3 - k]).contains(&a[1 - k]);
        in_row && [(a, b), (b, a)].into_iter().any(|(end, from)| {
            let faces = (end[k] - r[k + 2] >= 0.0 && from[k] > end[k] && end[k] - r[k + 2] <= PLACE_LEAD) || (r[k] - end[k] >= 0.0 && from[k] < end[k] && r[k] - end[k] <= PLACE_LEAD);
            faces && lines().filter(|(c, d)| at(*c, end) || at(*d, end)).count() == 1
        })
    })
}

/// The closed boxes with the tag of a device, written alone, left of the upper end of their left side.
pub(crate) fn closed_boxes(page: &Page) -> Vec<(DeviceBox, &str)> {
    let named: Vec<(&str, Rect)> = page.texts.iter().filter(|t| level(t)).map(|t| (t.text.trim(), t.bounds())).filter(|(s, _)| s.strip_prefix('-').is_some_and(|d| word(d) && device(d)) && !is_connector(s)).collect();
    if named.is_empty() {
        return Vec::new();
    }
    let [rows, columns] = edges(page.paths.iter(), DEVICE_SIDE, |_, _| false);
    let same = |a: f64, b: f64| (a - b).abs() <= BOX_TOUCH;
    let side = |x: f64, from: f64, to: f64| columns.iter().any(|c| same(c[2], x) && same(c[0], from) && same(c[1], to));
    let mut out = Vec::new();
    for (name, tag) in named {
        for top in rows.iter().filter(|r| (-0.5..=DEVICE_TAG).contains(&(r[0] - tag[2])) && tag[1] - DEVICE_TAG <= r[2] && r[2] <= tag[3]) {
            let bottom = rows.iter().filter(|b| b[2] > top[2] + DEVICE_SIDE && same(b[0], top[0]) && same(b[1], top[1]) && side(top[0], top[2], b[2]) && side(top[1], top[2], b[2]));
            out.extend(bottom.map(|b| (DeviceBox { tag, frame: [top[0], top[2], top[1], b[2]], below: false }, name)));
        }
    }
    out
}

/// The point is in a box with the name of a place.
pub(crate) fn in_place_box(page: &Page, p: Point) -> bool {
    place_boxes(page, &[]).iter().any(|b| b.frame[0] < p[0] && p[0] < b.frame[2] && b.frame[1] < p[1] && p[1] < b.frame[3])
}

/// Where a tag stands beside a symbol, and how far.
fn beside(b: Rect, g: Rect) -> Option<(Side, f64)> {
    let across = b[0] <= g[2] && b[2] >= g[0];
    if b[0] < g[0] && b[2] <= g[0] + OVERLAP && b[1] <= g[3] && b[3] >= g[1] && g[0] - b[2] <= LEFT {
        Some((Side::Left, (g[0] - b[2]).max(0.0)))
    } else if b[1] < g[1] && b[3] <= g[1] + OVERLAP && across && g[1] - b[3] <= ABOVE {
        Some((Side::Above, (g[1] - b[3]).max(0.0)))
    } else if b[3] > g[3] && b[1] >= g[3] - OVERLAP && across && b[1] - g[3] <= BELOW {
        Some((Side::Below, (b[1] - g[3]).max(0.0)))
    } else {
        None
    }
}

/// Right below the tag is the upper left corner of a box, nearer than `far`: it is the tag of that.
pub fn at_box_corner([level, steep]: &[Vec<[f64; 3]>; 2], tag: Rect, far: f64) -> bool {
    let side = |x: f64, y: f64| steep.iter().any(|s| (s[2] - x).abs() <= BOX_TOUCH && (s[0] - y).abs() <= BOX_TOUCH);
    level.iter().any(|l| (l[0] - tag[0]).abs() <= BOX_CORNER && (-OVERLAP..far).contains(&(l[2] - tag[3])) && side(l[0], l[2]) && side(l[1], l[2]))
}

/// A text `-X1:7` beside a terminal or the connection of a plug.
#[derive(Clone, Debug, PartialEq)]
struct Strip {
    tag: String,
    number: String,
    frame: Rect,
    level: bool,
    at: Point,
    angle: f64,
}

fn strips(page: &Page, style: Style) -> Vec<Strip> {
    written_strips(page, style, strip_and_number)
}

fn written_strips(page: &Page, style: Style, parts: fn(&str) -> Option<(String, String)>) -> Vec<Strip> {
    page.texts.iter().filter(|t| squarely(t) && t.at[1] < page.height - TITLE_BLOCK).filter_map(|t| {
        let s = t.text.trim();
        let (mut tag, number) = parts(s)?;
        if style == Style::BySheet && !s.starts_with('-') {
            tag = tag.trim_start_matches('-').to_string();
        }
        Some(Strip { tag, number, frame: t.bounds(), level: level(t), at: t.at, angle: t.angle.round().rem_euclid(360.0) })
    }).collect()
}

/// Words lead to the text, before it in its line or in the one above: a note such as `see +R2 -Q7`.
fn in_sentence(page: &Page, t: &Text) -> bool {
    let b = t.bounds();
    page.texts.iter().filter(|u| level(u) && u.text.split_whitespace().any(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= 3 && !w.contains(|c: char| c.is_ascii_digit()))).any(|u| {
        let r = u.bounds();
        let before = (u.at[1] - t.at[1]).abs() <= STRIP_CLEAR && (-STRIP_CLEAR..=t.size).contains(&(b[0] - r[2]));
        let above = (u.at[0] - t.at[0]).abs() <= STRIP_CLEAR && (0.0..=2.0 * t.size).contains(&(t.at[1] - u.at[1])) && u.at[1] < t.at[1];
        before || above
    })
}

/// A place and its device in a single text with a gap, e.g. "+R2 -Q7".
/// Only the adjacent symbol can take it. Do not extend it along a row.
fn spaced_tags(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    let labels: Vec<_> = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK).filter_map(|t| {
        let (place, tag) = t.text.trim().split_once(char::is_whitespace)?;
        let tag = tag.trim_start();
        (is_place(place) && tag.starts_with('-') && whole_tag(tag) && tag.contains(|c: char| c.is_ascii_digit()) && !in_sentence(page, t)).then(|| (t.bounds(), format!("{place}{tag}")))
    }).collect();
    for (b, tag) in &labels {
        let distance = |g: usize| between(*b, d.groups[g].frame);
        let Some(g) = closest(groups, distance, DEVICE_TAG) else { continue };
        let r = d.groups[g].frame;
        if labels.iter().any(|(other, name)| name != tag && between(*other, r) <= DEVICE_TAG)
            || sheet.blocks.iter().any(|other| between(other.frame, r) <= DEVICE_TAG) {
            continue;
        }
        let adjacent = b[1] <= r[3] && b[3] >= r[1];
        if adjacent {
            local_tag(out.entry(g).or_default(), r, sheet.placed(tag, *b, Side::Own, r));
        }
    }
}

/// A distant strip name shared by a row yields to a label at the contact itself.
/// Preserve pin names and any unresolved questions about them.
fn local_tag(old: &mut Tagged, frame: Rect, new: Tagged) {
    let distant = is_strip(&old.tag) && old.block.is_some_and(|b| between(b.0, frame) > AT_TERMINAL);
    if old.number.is_empty() && (old.tag.is_empty() || distant) {
        (old.tag, old.block, old.place_box, old.place_unclear) = (new.tag, new.block, new.place_box, new.place_unclear);
    }
}

fn closest(groups: &[usize], distance: impl Fn(usize) -> f64, reach: f64) -> Option<usize> {
    let &g = groups.iter().min_by(|a, b| distance(**a).total_cmp(&distance(**b)))?;
    let gap = distance(g);
    (gap <= reach && groups.iter().all(|o| *o == g || distance(*o) >= gap + STRIP_CLEAR)).then_some(g)
}

/// Some blocks have a separate one-pin symbol for each contact, named in full (e.g. TB2:7).
/// A long name can end on the next contact, so the whole row tells whether they stand before their contacts or behind.
fn contact_positions<'a>(page: &'a Page, d: &Drawing, groups: &[usize]) -> Vec<(usize, &'a Text)> {
    let labels: Vec<&Text> = page.texts.iter().filter(|t| {
        let Some((block, number)) = t.text.trim().split_once(':') else { return false };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
        let index = block.trim_start_matches(|c: char| c.is_ascii_uppercase());
        // X1:7 already has a strip and a terminal number of its own.
        squarely(t) && t.at[1] < page.height - TITLE_BLOCK && is_strip(block) && !is_connector(block) && digits(index) && digits(number)
    }).collect();
    if labels.len() < PLACE_PINS {
        return Vec::new();
    }
    let small: Vec<usize> = groups.iter().copied().filter(|g| size(d.groups[*g].frame) <= STRIP_SIZE).collect();
    let marks: Vec<Label> = labels.iter().map(|t| Label::of(t)).collect();
    let row = Row { d, bodies: &small, labels: &marks, even: STRIP_PLACE };
    let contact = |g: usize| match d.groups[g].pins.as_slice() {
        [_] => true,
        [] | [Pin { wire: None, .. }, Pin { wire: None, .. }] => terminals::spare(page, &d.groups[g]).is_some(),
        _ => false,
    };
    row.read(|l, r| between(l, r) <= STRIP_TEXT, |_, _| true).into_iter().zip(labels.iter().copied())
        .filter(|(_, t)| labels.iter().filter(|o| o.text.trim() == t.text.trim()).count() == 1)
        .filter_map(|(g, t)| Some((g.filter(|g| contact(*g))?, t))).collect()
}

/// Adding a free pin must neither cut a conductor nor connect it to another symbol.
fn clear(d: &Drawing, at: Point) -> bool {
    d.groups.iter().flat_map(|g| &g.pins).all(|p| dist(p.at, at) > STRIP_CLEAR)
        && d.wiring.wires.iter().all(|w| crate::labels::from_line(at, w.a, w.b) > STRIP_CLEAR)
}

/// Keep the unconnected members of a row only when their printed names confirm the pattern.
pub fn spare_contacts(page: &Page, d: &mut Drawing) {
    spare_sockets(page, d);
    let groups: Vec<_> = (0..d.groups.len()).collect();
    let found = contact_positions(page, d, &groups);
    let listed: Vec<bool> = found.iter().map(|(g, t)| in_list(page, d, *g, t, &found)).collect();
    for (&(g, _), listed) in found.iter().zip(listed) {
        if listed || !d.groups[g].pins.is_empty() {
            continue;
        }
        if let Some(ends) = terminals::spare(page, &d.groups[g]).filter(|ends| ends.iter().all(|p| clear(d, *p))) {
            d.groups[g].pins.extend(ends.map(|at| Pin { at, wire: None, dir: None }));
        }
    }
}

/// A line parts the contact and its name from the next one of the row: signs in a ruled list.
fn in_list(page: &Page, d: &Drawing, g: usize, t: &Text, row: &[(usize, &Text)]) -> bool {
    let at = |g: usize| middle(d.groups[g].frame);
    let own = at(g);
    let Some(next) = row.iter().map(|r| at(r.0)).filter(|p| *p != own).min_by(|a, b| dist(own, *a).total_cmp(&dist(own, *b))) else { return false };
    let k = usize::from((next[1] - own[1]).abs() > (next[0] - own[0]).abs());
    let whole = crate::page::union(d.groups[g].frame, t.bounds());
    page.paths.iter().filter(|p| p.stroke.is_some()).flat_map(|p| &p.segments).filter_map(crate::symbols::is_line).any(|(a, b)| {
        let across = (a[k] - b[k]).abs() <= STRIP_PLACE && own[k].min(next[k]) < a[k] && a[k] < own[k].max(next[k]);
        across && a[1 - k].min(b[1 - k]) <= whole[1 - k] && whole[3 - k] <= a[1 - k].max(b[1 - k])
    })
}

/// Look for named sockets drawn beside their wired plugs. The printed stub on the
/// free side leaves the same gap to the pin as the lead on the wired side.
fn spare_sockets(page: &Page, d: &mut Drawing) {
    let labels: Vec<_> = page.texts.iter().filter(|t| level(t) && is_connector(t.text.trim())).collect();
    if labels.len() < PLACE_PINS {
        return;
    }
    // In close rows a name below its own socket is above the next one as well.
    let free: Vec<usize> = (0..d.groups.len()).filter(|g| d.groups[*g].pins.is_empty()).collect();
    let marks: Vec<Label> = labels.iter().map(|t| Label::of(t)).collect();
    let row = Row { d, bodies: &free, labels: &marks, even: PLACE_EVEN };
    let over = |l: Rect, r: Rect| (r[0]..=r[2]).contains(&middle(l)[0]) && between(l, r) <= l[3] - l[1];
    let mut named = row.read(over, |_, _| true);
    // A name and a socket with nothing else near them need no row.
    for (i, l) in marks.iter().enumerate().filter(|(i, _)| named[*i].is_none()).collect::<Vec<_>>() {
        let near: Vec<usize> = free.iter().copied().filter(|g| over(l.frame, d.groups[*g].frame)).collect();
        if near.iter().all(|g| crate::readings::one_place(d, *g, near[0]) && marks.iter().filter(|o| over(o.frame, d.groups[*g].frame)).count() == 1) {
            named[i] = near.first().copied();
        }
    }
    let mut pairs = Vec::new();
    for (i, g) in d.groups.iter().enumerate().filter(|(_, g)| g.pins.is_empty()) {
        let r = g.frame;
        let mut above = labels.iter().zip(&named).filter(|(t, _)| {
            let b = t.bounds();
            let x = middle(b)[0];
            (r[0]..=r[2]).contains(&x) && (-STRIP_CLEAR..=t.size).contains(&(r[1] - b[3]))
        });
        let Some((t, of)) = above.next() else { continue };
        if !of.is_some_and(|o| crate::readings::one_place(d, o, i)) || above.next().is_some() || labels.iter().filter(|u| t.text.trim() == u.text.trim()).count() > 1 {
            continue;
        }
        if let Some((at, gap)) = terminals::mate(page, d, g) {
            let name = t.text.trim();
            if !pairs.iter().any(|&(_, label, p, _)| label == name && p == at) {
                pairs.push((i, name, at, gap));
            }
        }
    }
    for &(i, name, at, gap) in &pairs {
        let similar = pairs.iter().filter(|p| (gap - p.3).abs() <= STRIP_PLACE && crate::places::alike(d.groups[i].frame, d.groups[p.0].frame));
        if similar.count() >= PLACE_PINS && pairs.iter().filter(|p| p.1 == name).count() == 1 && clear(d, at) {
            d.groups[i].pins.push(Pin { at, wire: None, dir: None });
        }
    }
}

fn contact_tags(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    for (g, t) in contact_positions(page, d, groups) {
        let frame = d.groups[g].frame;
        if d.groups[g].pins.len() == 1 && out.get(&g).is_some_and(|t| !t.names.is_empty()) {
            continue;
        }
        let tag = format!("-{}", t.text.trim());
        local_tag(out.entry(g).or_default(), frame, sheet.placed(&tag, t.bounds(), Side::Own, frame));
    }
}

/// The texts `X1-7`. Where the terminal has a number beside it, that is a strip called so.
fn hyphen_strips(page: &Page, d: &Drawing, groups: &[usize], style: Style) -> Vec<Strip> {
    let numbers: Vec<Rect> = page.texts.iter().filter(|t| squarely(t) && matches!(t.text.trim().len(), 1..=3) && t.text.trim().bytes().all(|b| b.is_ascii_digit())).map(Text::bounds).collect();
    let small: Vec<Rect> = groups.iter().map(|g| d.groups[*g].frame).filter(|r| size(*r) <= STRIP_SIZE).collect();
    let mut out = written_strips(page, style, strip_hyphen_number);
    out.retain(|s| {
        let nearest = small.iter().min_by(|a, b| between(s.frame, **a).total_cmp(&between(s.frame, **b)));
        nearest.is_some_and(|r| numbers.iter().all(|n| between(*n, *r) > STRIP_NUMBER))
    });
    out
}

/// The texts `X0.2` in a plan without signs, where several stand beside circles that a conductor leads into and out of: a
/// terminal does so, an input of a controller has one conductor.
fn dotted_strips(page: &Page, d: &Drawing, groups: &[usize], style: Style) -> Vec<Strip> {
    let mut out = if style == Style::Bare { written_strips(page, style, strip_dot_number) } else { Vec::new() };
    let small: Vec<usize> = groups.iter().copied().filter(|g| size(d.groups[*g].frame) <= STRIP_SIZE).collect();
    out.retain(|s| {
        let far = |g: usize| between(s.frame, d.groups[g].frame);
        let nearest = small.iter().copied().min_by(|a, b| far(*a).total_cmp(&far(*b))).filter(|g| far(*g) <= STRIP_TEXT);
        nearest.is_some_and(|g| d.groups[g].pins.len() == 2 && terminals::is_circle(page, &d.groups[g]))
    });
    if out.len() >= DOTTED { out } else { Vec::new() }
}

/// The symbols a text clearly belongs to, by their index: the tag at the right of a symbol or in it, and the text
/// `-X1:7` on any side of a small one. Each text goes to one symbol at most: the next one has to be farther away, and
/// no other text may be as near to the symbol.
fn own(symbols: &[(usize, Rect)], blocks: &[Block], strips: &[Strip]) -> (BTreeMap<usize, usize>, BTreeMap<usize, usize>) {
    let single = single_devices(symbols, blocks);
    let small: Vec<(usize, Rect)> = single.iter().copied().filter(|s| size(s.1) <= STRIP_SIZE).collect();
    let nearest = |r: Rect, among: &[(usize, Rect)], reach: f64| {
        let mut d: Vec<(f64, usize, Rect)> = among.iter().map(|s| (between(r, s.1), s.0, s.1)).collect();
        d.sort_by(|a, b| a.0.total_cmp(&b.0));
        d.first().copied().filter(|n| n.0 <= reach && d.get(1).is_none_or(|m| m.0 - n.0 >= UNCLEAR))
    };
    // Another block or strip with other words as near to the symbol, by its place in the lists.
    let rival = |g: Rect, least: f64, block: Option<usize>, strip: Option<usize>| {
        blocks.iter().enumerate().any(|(k, b)| block.is_none_or(|o| o != k && blocks[o].text != b.text) && between(b.frame, g) < least)
            || strips.iter().enumerate().any(|(k, t)| strip.is_none_or(|o| o != k && (&strips[o].tag, &strips[o].number) != (&t.tag, &t.number)) && between(t.frame, g) < least)
    };
    let (mut tags, mut numbers) = (BTreeMap::new(), BTreeMap::new());
    for (k, b) in blocks.iter().enumerate().filter(|b| !b.1.text.is_empty()) {
        let Some((d, g, r)) = nearest(b.frame, &single, RIGHT) else { continue };
        let right = b.frame[0] >= r[2] - RIGHT_OVERLAP && b.frame[1] <= r[3] && b.frame[3] >= r[1];
        if (right || within(b.frame, r, 0.0)) && !rival(r, d + UNCLEAR, Some(k), None) {
            tags.insert(g, k);
        }
    }
    for (g, k) in on_its_level(&single, blocks, strips) {
        if !tags.contains_key(&g) && !tags.values().any(|o| *o == k) {
            tags.insert(g, k);
        }
    }
    for (k, t) in strips.iter().enumerate() {
        let Some((d, g, r)) = nearest(t.frame, &small, STRIP_TEXT) else { continue };
        // An upright text that runs past the symbol belongs to one at its end, if it does not stand at its middle.
        let passes = !t.level && t.frame[1] < r[1] && t.frame[3] > r[3] && (middle(t.frame)[1] - middle(r)[1]).abs() > STRIP_MIDDLE;
        if !passes && !rival(r, d + STRIP_CLEAR, None, Some(k)) {
            numbers.insert(g, k);
        }
    }
    let more = at_the_same_place(symbols, strips, &numbers);
    numbers.extend(more);
    (tags, numbers)
}

/// The tags at the right of symbols that stand right above each other: on the level of each tag is its symbol alone, which
/// is also the nearest, and on that of the symbol no other tag.
fn on_its_level(symbols: &[(usize, Rect)], blocks: &[Block], strips: &[Strip]) -> Vec<(usize, usize)> {
    // The middle of the text is as high as the symbol, and nothing but a little room is between them.
    let meets = |text: Rect, r: Rect| (r[1]..=r[3]).contains(&middle(text)[1]) && text[0] - r[2] <= RIGHT + UNCLEAR && r[0] - text[2] <= RIGHT + UNCLEAR;
    let mut out = Vec::new();
    for (k, b) in blocks.iter().enumerate().filter(|b| !b.1.text.is_empty()) {
        let mut there = symbols.iter().filter(|s| meets(b.frame, s.1));
        let (Some(&(g, r)), None) = (there.next(), there.next()) else { continue };
        let another = blocks.iter().any(|o| o.text != b.text && meets(o.frame, r)) || strips.iter().any(|s| meets(s.frame, r));
        let nearer = symbols.iter().any(|s| between(b.frame, s.1) < between(b.frame, r));
        if (-RIGHT_OVERLAP..=RIGHT).contains(&(b.frame[0] - r[2])) && !another && !nearer {
            out.push((g, k));
        }
    }
    out
}

/// Further texts of small symbols: a plan writes them at the same place beside each. A place that several clear ones
/// have counts where one text and one symbol meet there, and each symbol nearer to the text has a number of its own.
fn at_the_same_place(symbols: &[(usize, Rect)], strips: &[Strip], clear: &BTreeMap<usize, usize>) -> BTreeMap<usize, usize> {
    let small: BTreeMap<usize, Rect> = symbols.iter().copied().filter(|s| size(s.1) <= STRIP_SIZE).collect();
    let place = |r: Rect, s: &Strip| [s.at[0] - middle(r)[0], s.at[1] - middle(r)[1], s.angle];
    let same = |a: &[f64; 3], b: &[f64; 3]| a.iter().zip(b).all(|(a, b)| (a - b).abs() <= STRIP_PLACE);
    let all: Vec<[f64; 3]> = clear.iter().filter_map(|(g, k)| Some(place(*small.get(g)?, &strips[*k]))).collect();
    let places: Vec<&[f64; 3]> = all.iter().filter(|p| all.iter().filter(|o| same(p, o)).count() >= STRIP_PLACES).collect();
    let mut meet: Vec<(usize, usize)> = Vec::new();
    for (g, r) in &small {
        meet.extend(strips.iter().enumerate().filter(|s| places.iter().any(|p| same(p, &place(*r, s.1)))).map(|s| (*g, s.0)));
    }
    let once = |(g, k): (usize, usize)| meet.iter().filter(|m| m.0 == g || m.1 == k).count() == 1;
    let mut out: BTreeMap<usize, usize> = meet.iter().copied().filter(|m| once(*m) && !clear.contains_key(&m.0) && !clear.values().any(|k| *k == m.1)).collect();
    loop {
        let robs = |g: usize, k: usize| small.iter().any(|(o, r)| *o != g && !clear.contains_key(o) && !out.contains_key(o) && between(strips[k].frame, *r) < between(strips[k].frame, small[&g]));
        let Some(g) = out.iter().find(|m| robs(*m.0, *m.1)).map(|m| *m.0) else { return out };
        out.remove(&g);
    }
}

/// The symbols without the frame of a sheet or an area with several devices.
fn single_devices(symbols: &[(usize, Rect)], blocks: &[Block]) -> Vec<(usize, Rect)> {
    let holds_tags = |r: Rect| blocks.iter().filter(|b| holds(r, middle(b.frame), 0.0)).map(|b| &b.text).collect::<BTreeSet<_>>().len();
    symbols.iter().copied().filter(|s| holds_tags(s.1) < 2).collect()
}

/// Symbols in a row that each have their tag at the right, as near as the others. The next symbol may be nearer to it,
/// but then the first one had none and the last tag no symbol. The symbols and the places of their tags in the list.
pub fn tags_at_right(symbols: &[(usize, Rect)], blocks: &[Block]) -> BTreeMap<usize, usize> {
    let beside = |b: Rect, r: Rect| b[1] <= r[3] && b[3] >= r[1];
    let offset = |k: usize, r: Rect| blocks[k].frame[0] - r[2];
    let right = |r: Rect| {
        let mut near = (0..blocks.len()).filter(|k| beside(blocks[*k].frame, r) && (-RIGHT_OVERLAP..=RIGHT + UNCLEAR).contains(&offset(*k, r)));
        near.next().filter(|_| near.next().is_none())
    };
    let clear = |row: &[(usize, Rect, usize)]| {
        let (first, last) = (row[0], row[row.len() - 1]);
        let pitch = row.windows(2).map(|w| w[1].1[0] - w[0].1[0]).fold(0.0, f64::max);
        let offsets: Vec<f64> = row.iter().map(|s| offset(s.2, s.1)).collect();
        let even = offsets.iter().all(|o| offsets.iter().all(|p| (o - p).abs() <= ROW_TAGS));
        let texts: BTreeSet<&str> = row.iter().map(|s| blocks[s.2].text.as_str()).filter(|t| !t.is_empty()).collect();
        let others: Vec<Rect> = symbols.iter().filter(|s| row.iter().all(|r| r.0 != s.0)).map(|s| s.1).collect();
        // A tag at the left of the first, if it is not that of a symbol nearer to it.
        let strips = texts.iter().any(|t| is_strip(t));
        let before = |r: Rect, known: &[usize]| {
            // That of a terminal above or below a device is not its own.
            let of_terminal = |b: &Block| !strips && is_strip(&b.text) && !beside(b.frame, r);
            blocks.iter().enumerate().filter(|b| !known.contains(&b.0) && !of_terminal(b.1)).any(|(_, b)| {
                let (b, gap) = (b.frame, r[0] - b.frame[2]);
                let at_left = beside(b, r) && b[0] < r[0] && gap <= pitch;
                between(b, r) <= RIGHT + UNCLEAR || at_left && !others.iter().any(|o| beside(b, *o) && (-RIGHT_OVERLAP..gap).contains(&(b[0] - o[2])))
            })
        };
        // A symbol of another height before the first, whose tag stands at its right just so: the row begins there.
        let mut start = (first.1, first.2);
        while before(start.0, &[start.1]) {
            let even = |k: usize, r: Rect| (offset(k, r) - offsets[0]).abs() <= ROW_EVEN && [1, 3].iter().all(|i| (blocks[k].frame[*i] - blocks[first.2].frame[*i]).abs() <= ROW_EVEN);
            let prior = others.iter().filter(|o| o[2] < start.0[0]).filter_map(|o| right(*o).filter(|k| even(*k, *o) && blocks[*k].frame[2] <= start.0[0]).map(|k| (*o, k)));
            let Some(prior) = prior.max_by(|a, b| a.0[2].total_cmp(&b.0[2])).filter(|p| !before(start.0, &[start.1, p.1])) else { return false };
            start = prior;
        }
        let end = blocks[last.2].frame;
        // One behind the last tag that is clearly farther from it than the last symbol of the row has no tag here.
        let own = offsets.iter().copied().fold(0.0, f64::max);
        let behind = others.iter().any(|o| beside(end, *o) && o[2] >= end[0] && o[0] - end[2] <= pitch.min(TWICE * (own + UNCLEAR)) && !(o[0] <= last.1[0] && o[2] >= end[2]));
        even && texts.len() == row.len() && !behind
    };
    let (mut out, mut seen) = (BTreeMap::new(), BTreeSet::new());
    for (g, r) in symbols {
        if seen.contains(g) {
            continue;
        }
        let mut row: Vec<(usize, Rect)> = symbols.iter().copied().filter(|s| [1, 3].iter().all(|k| (s.1[*k] - r[*k]).abs() <= ROW_EVEN)).collect();
        seen.extend(row.iter().map(|s| s.0));
        row.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
        let row: Vec<(usize, Rect, Option<usize>)> = row.into_iter().map(|(g, r)| (g, r, right(r))).collect();
        // Another tag between two symbols ends the row.
        let next = |a: &(usize, Rect, Option<usize>), b: &(usize, Rect, Option<usize>)| {
            let another = |(k, t): (usize, &Block)| a.2 != Some(k) && beside(t.frame, b.1) && a.1[2] <= t.frame[0] && t.frame[0] < b.1[0];
            a.2.is_some() && b.2.is_some() && !blocks.iter().enumerate().any(another)
        };
        for part in row.chunk_by(next).filter(|p| p.len() > 1) {
            let part: Vec<(usize, Rect, usize)> = part.iter().filter_map(|s| Some((s.0, s.1, s.2?))).collect();
            if clear(&part) {
                out.extend(part.iter().map(|s| (s.0, s.2)));
            }
        }
    }
    out
}

fn with_place(tag: &str, place: &str) -> String {
    let k = tag.find('-').unwrap_or(tag.len());
    format!("{}{place}{}", &tag[..k], &tag[k..])
}

struct Sheet {
    unsigned: bool,
    blocks: Vec<Block>,
    function: String,
    place: String,
    boxes: Vec<PlaceBox>,
    /// Strips for the protective conductor without a sign: `GND2`.
    grounds: Vec<Rect>,
}

impl Sheet {
    fn of(page: &Page, d: &Drawing, style: Style) -> Sheet {
        let mut blocks = blocks(page, style);
        // `-Up` at the arrow of a conductor that goes on names the conductor, not the box above it. As at a sign of
        // polarity, the symbol beside it is left without a tag in plans with signs.
        let lines: Vec<Rect> = d.interruptions.iter().flat_map(|i| &i.texts).filter_map(|t| page.texts.get(*t)).filter(|t| !t.text.contains(|c: char| c.is_ascii_digit())).map(Text::bounds).collect();
        if style == Style::Bare {
            blocks.retain(|b| !lines.contains(&b.frame));
        } else {
            blocks.iter_mut().filter(|b| lines.contains(&b.frame)).for_each(|b| b.text.clear());
        }
        let cables = cable_tags(page, &d.wiring, &blocks);
        let cables: Vec<Block> = cables.into_iter().map(|k| blocks[k].clone()).collect();
        blocks.retain(|b| !cables.contains(b));
        let boxes = place_boxes(page, &blocks);
        let ground = |s: &str| s.strip_prefix("GND").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
        let grounds = page.texts.iter().filter(|t| level(t) && ground(t.text.trim())).map(Text::bounds).collect();
        Sheet { unsigned: style == Style::BySheet, function: of_sheet(page, '='), place: of_sheet(page, '+'), boxes, grounds, blocks }
    }

    /// The same without the tags of terminals.
    fn devices(&self) -> Sheet {
        let blocks = self.blocks.iter().filter(|b| !b.terminal).cloned().collect();
        Sheet { blocks, boxes: Vec::new(), grounds: Vec::new(), function: self.function.clone(), place: self.place.clone(), unsigned: self.unsigned }
    }

    /// A tag with the place and the function of the sheet.
    fn whole(&self, tag: &str) -> String {
        let tag = if tag.contains('+') { tag.to_string() } else { with_place(tag, &self.place) };
        if tag.starts_with('=') { tag } else { format!("{}{tag}", self.function) }
    }

    /// The tag of a symbol from the nearest block that is none of the `names` of its connections. The place is that of
    /// the tag, else that of the box around it, else that of the sheet.
    fn tag(&self, g: Rect, terminal: bool, names: &[Rect]) -> Option<Tagged> {
        let mut best: BTreeMap<Side, (f64, usize)> = BTreeMap::new();
        for (k, b) in self.blocks.iter().enumerate().filter(|b| (!self.unsigned || b.1.terminal == terminal) && !names.contains(&b.1.frame)) {
            if let Some((side, d)) = beside(b.frame, g) {
                let e = best.entry(side).or_insert((d, k));
                if d < e.0 {
                    *e = (d, k);
                }
            }
        }
        let mut near: Vec<(f64, usize, Side)> = best.into_iter().map(|(s, (d, k))| (d, k, s)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let &(d, k, side) = near.first()?;
        let b = &self.blocks[k];
        if b.text.is_empty() {
            return None;
        }
        if near.get(1).is_some_and(|n| n.0 - d < UNCLEAR && self.blocks[n.1].text != b.text) {
            return None;
        }
        // Another strip as large as the tag and nearer to the terminal: which one it is of is not told.
        let high = |r: Rect| r[3] - r[1];
        if terminal && self.grounds.iter().any(|r| (high(*r) - high(b.frame)).abs() < 0.1 && beside(*r, g).is_some_and(|n| n.1 < d)) {
            return None;
        }
        Some(self.placed(&b.text, b.frame, side, g))
    }

    /// The tag `text` of the symbol `g` with its place and function.
    fn placed(&self, text: &str, frame: Rect, side: Side, g: Rect) -> Tagged {
        let mut out = Tagged { tag: text.to_string(), block: Some((frame, side)), ..Tagged::default() };
        if self.unsigned {
            return out;
        }
        let c = middle(g);
        let around = self.boxes.iter().filter(|o| o.frame[0] < c[0] && c[0] < o.frame[2] && o.frame[1] < c[1] && c[1] < o.frame[3]);
        let size = |r: Rect| (r[2] - r[0]) * (r[3] - r[1]);
        if !out.tag.contains('+') {
            match around.min_by(|a, b| size(a.frame).total_cmp(&size(b.frame))) {
                Some(o) if o.place.is_empty() => out.place_unclear = true,
                Some(o) => {
                    out.tag = with_place(&out.tag, &o.place);
                    out.place_box = true;
                }
                None => out.tag = with_place(&out.tag, &self.place),
            }
        }
        if !out.tag.starts_with('=') {
            out.tag.insert_str(0, &self.function);
        }
        out
    }
}

fn upright_pin(p: &Pin) -> bool {
    matches!(p.dir, Some(Dir::Up | Dir::Down))
}

/// A middle and a radius.
type Circle = (Point, f64);

/// The lines and circles of the graphics of a symbol.
fn drawn(page: &Page, g: &Group) -> (Vec<(Point, Point)>, Vec<Circle>) {
    let (mut lines, mut circles) = (Vec::new(), Vec::new());
    for s in g.paths.iter().flat_map(|i| &page.paths[*i].segments) {
        match s {
            Segment::Line(a, b) => lines.push((*a, *b)),
            Segment::Circle { c, r } => circles.push((*c, *r)),
            _ => {}
        }
    }
    (lines, circles)
}

fn size(r: Rect) -> f64 {
    (r[2] - r[0]).max(r[3] - r[1])
}

/// A small symbol with a conductor in and one out at opposite sides, each with a line of its own to it: one text beside
/// it names the symbol and not a connection.
fn through(g: &Group, lines: &[(Point, Point)]) -> bool {
    let [a, b] = &g.pins[..] else { return false };
    let r = g.frame;
    let d = [(a.at[0] - b.at[0]).abs(), (a.at[1] - b.at[1]).abs()];
    let along = |k: usize| r[k + 2] - r[k] > 0.0 && d[k] >= 0.8 * (r[k + 2] - r[k]) && d[1 - k] <= 0.1;
    if size(r) > THROUGH_SIZE || !(along(0) || along(1)) {
        return false;
    }
    let k = usize::from(!along(0));
    [a, b].iter().all(|p| lines.iter().any(|(u, v)| (u[1 - k] - v[1 - k]).abs() <= 0.05 && dist(p.at, *u).min(dist(p.at, *v)) <= THROUGH_LEG))
}

/// The text is on the side of the symbol where the connection is.
fn on_side(p: Point, g: Rect, r: Rect) -> bool {
    let (t, c) = (middle(r), middle(g));
    for k in [1, 0] {
        if g[k + 2] - g[k] > 0.5 && ((p[k] - g[k]).abs() < 0.5 || (p[k] - g[k + 2]).abs() < 0.5) {
            return (t[k] - c[k]) * (p[k] - c[k]) > 0.0;
        }
    }
    true
}

/// The way from the baseline of an upright text to the feet of its letters.
fn foot(t: &Text) -> f64 {
    -t.angle.to_radians().sin()
}

/// The letters of an upright text cover the axis `x`.
fn covers(t: &Text, x: f64) -> bool {
    let end = t.at[0] - 0.7 * t.size * foot(t);
    t.at[0].min(end) < x && x < t.at[0].max(end)
}

type Names = BTreeMap<(usize, usize), String>;

struct Naming<'a> {
    page: &'a Page,
    drawing: &'a Drawing,
    unclear: Vec<((usize, usize), Vec<String>)>,
    second: Vec<((usize, usize), [String; 2])>,
}

impl Naming<'_> {
    /// The names of the connections of these symbols; those in `anywhere` on any side of theirs. A level and an upright
    /// text of different wording leave the name open when the level one is nearer.
    fn names(&mut self, groups: &[usize], anywhere: &BTreeMap<usize, String>) -> Names {
        let (page, all) = (self.page, &self.drawing.groups);
        let pins: Vec<((usize, usize), &Pin)> = groups.iter().flat_map(|g| all[*g].pins.iter().enumerate().map(move |(i, p)| ((*g, i), p))).collect();
        let axes: Vec<Point> = pins.iter().filter(|p| upright_pin(p.1)).map(|p| p.1.at).collect();
        // Within a device an upright text over the axis of a connection says what the column is for.
        let of_column = |t: &Text, r: Rect| axes.iter().any(|p| covers(t, p[0]) && r[1] - NAME_DISTANCE <= p[1] && p[1] <= r[3] + NAME_DISTANCE);
        let units = Units::of(page);
        let values = part_values(&page.texts);
        let texts: Vec<(&str, Rect, &Text)> = page.texts.iter().filter(|t| squarely(t) && connection_name(t.text.trim()) && t.at[1] < page.height - TITLE_BLOCK && !units.is_value(t)).map(|t| (t.text.trim(), t.bounds(), t)).filter(|(_, r, t)| level(t) || !of_column(t, *r)).collect();
        if texts.is_empty() || pins.is_empty() {
            return Names::new();
        }
        let mut taken = HashSet::new();
        for t in page.texts.iter().filter(|t| !t.text.trim().is_empty() && squarely(t) && !level(t)) {
            let r = t.bounds();
            taken.extend(pins.iter().filter(|(_, p)| upright_pin(p) && covers(t, p.at[0]) && from_frame(p.at, r) <= NAME_DISTANCE).map(|p| p.0));
        }
        let may = |k: &(usize, usize), p: &Pin, t: &Text| if level(t) { !taken.contains(k) } else { upright_pin(p) && beside_axis(t, p.at) };
        let mut nearest = Vec::new();
        for (k, p) in &pins {
            let mut d: Vec<(f64, usize)> = texts.iter().enumerate().filter(|(_, (_, r, t))| (anywhere.contains_key(&k.0) || on_side(p.at, all[k.0].frame, *r)) && may(k, p, t)).map(|(j, (_, r, _))| (from_frame(p.at, *r), j)).collect();
            d.sort_by(|a, b| a.0.total_cmp(&b.0));
            let near: Vec<usize> = d.iter().take_while(|d| d.0 <= NAME_DISTANCE).map(|d| d.1).collect();
            let Some(&first) = near.first() else { continue };
            let words: BTreeSet<&str> = near.iter().map(|j| texts[*j].0).collect();
            if level(texts[first].2) && near.iter().any(|j| !level(texts[*j].2)) && words.len() > 1 {
                self.unclear.push((*k, words.into_iter().map(str::to_string).collect()));
            } else if d.len() == 1 || d[1].0 - d[0].0 > 0.2 {
                nearest.push((*k, p.at, first));
            }
        }
        let mut out = Names::new();
        for (k, at, j) in nearest {
            let (name, r, t) = texts[j];
            // What stands farther away is the name of something else.
            if values.iter().any(|v| std::ptr::eq(*v, t)) {
                continue;
            }
            // Connections at one point are one place.
            let own = from_frame(at, r);
            if pins.iter().any(|(q, p)| ((p.at[0] - at[0]).abs() > 0.01 || (p.at[1] - at[1]).abs() > 0.01) && from_frame(p.at, r) - own <= 0.2 && *q != k && may(q, p, t)) {
                continue;
            }
            let g = &all[k.0];
            if let Some(other) = in_row(page, at, r, name, g.frame, &drawn(page, g).1) {
                self.unclear.push((k, BTreeSet::from([name.to_string(), other]).into_iter().collect()));
                continue;
            }
            if !level(t) {
                if let Some(other) = second_on_axis(page, at, g.frame, name) {
                    self.second.push((k, [name.to_string(), other]));
                }
            }
            out.insert(k, name.to_string());
        }
        // The only text at a symbol with two connections, as `1A` at a fuse, rates it. In a plug it is a number.
        let rates = |(g, i): (usize, usize), name: &str| is_rating(name) && all[g].pins.len() == 2 && !anywhere.contains_key(&g) && !out.contains_key(&(g, 1 - i));
        let ratings: Vec<(usize, usize)> = out.iter().filter(|(k, name)| rates(**k, name)).map(|(k, _)| *k).collect();
        out.retain(|k, _| !ratings.contains(k));
        out
    }

    /// Further names: inside a device they stand at one place beside each connection of a side, or of two opposite
    /// ones. Where nearly all of them have a text there, it is their name even if it has another form than most.
    fn at_one_place(&self, groups: &[usize], old: &Names) -> Names {
        const SIDES: [&[Dir]; 6] = [&[Dir::Left], &[Dir::Right], &[Dir::Up], &[Dir::Down], &[Dir::Left, Dir::Right], &[Dir::Up, Dir::Down]];
        let (page, all) = (self.page, &self.drawing.groups);
        let texts: Vec<(&str, Rect, &Text)> = page.texts.iter().filter(|t| !t.text.trim().is_empty() && squarely(t) && t.at[1] < page.height - TITLE_BLOCK).map(|t| (t.text.trim(), t.bounds(), t)).collect();
        let points: Vec<Point> = all.iter().flat_map(|g| &g.pins).map(|p| p.at).collect();
        let mut out = Names::new();
        for &g in groups {
            let group = &all[g];
            let inside: Vec<usize> = (0..texts.len()).filter(|j| holds(group.frame, middle(texts[*j].1), 0.0)).collect();
            let mut done: HashSet<usize> = HashSet::new();
            for sides in SIDES {
                let pins: Vec<(usize, Dir)> = group.pins.iter().enumerate().filter(|p| !done.contains(&p.0)).filter_map(|(i, p)| Some((i, p.dir.filter(|d| sides.contains(d))?))).collect();
                if pins.len() < PLACE_PINS || sides.len() == 2 && (pins.len() == PLACE_PINS || pins.iter().all(|p| p.1 == pins[0].1)) {
                    continue;
                }
                // A connection and a text, how far inside the text begins, and its start, middle and end across.
                let mut spots: Vec<(usize, usize, f64, [f64; 3])> = Vec::new();
                for &(i, dir) in &pins {
                    let p = group.pins[i].at;
                    let k = usize::from(matches!(dir, Dir::Up | Dir::Down));
                    for &j in &inside {
                        let r = texts[j].1;
                        let along = if matches!(dir, Dir::Left | Dir::Up) { r[k] - p[k] } else { p[k] - r[k + 2] };
                        let across = [r[1 - k], middle(r)[1 - k], r[3 - k]].map(|v| v - p[1 - k]);
                        if (PLACE_INSIDE[0]..=PLACE_INSIDE[1]).contains(&along) && across.iter().any(|v| v.abs() <= PLACE_ACROSS) {
                            spots.push((i, j, along, across));
                        }
                    }
                }
                // The names by their connections, and how well they fit: how many, and how near.
                type Best = ((usize, f64, f64), BTreeMap<usize, usize>);
                let mut best: Option<Best> = None;
                for s in &spots {
                    let t = texts[s.1].2;
                    for m in 0..3 {
                        let mut here: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                        for o in spots.iter().filter(|o| (o.2 - s.2).abs() <= PLACE_EVEN && (o.3[m] - s.3[m]).abs() <= PLACE_EVEN) {
                            let u = texts[o.1].2;
                            if level(u) == level(t) && (u.size - t.size).abs() < 0.1 {
                                here.entry(o.0).or_default().push(o.1);
                            }
                        }
                        let one: BTreeMap<usize, usize> = here.into_iter().filter(|h| h.1.len() == 1).map(|(i, j)| (i, j[0])).collect();
                        let score = (one.len(), -s.3[m].abs(), -s.2);
                        let apart = one.values().collect::<HashSet<_>>().len() == one.len();
                        if apart && best.as_ref().is_none_or(|b| score > b.0) {
                            best = Some((score, one));
                        }
                    }
                }
                let Some((_, found)) = best.filter(|b| b.1.len() >= PLACE_PINS && b.1.len() * 5 >= pins.len() * 4) else { continue };
                if found.values().filter(|j| free_name(texts[**j].0)).count() < PLACE_PINS {
                    continue;
                }
                done.extend(found.keys());
                let theirs: HashSet<usize> = found.values().copied().collect();
                for (&i, &j) in &found {
                    let (s, r, _) = texts[j];
                    let p = group.pins[i].at;
                    let known = old.contains_key(&(g, i)) || self.unclear.iter().any(|u| u.0 == (g, i));
                    let twice = theirs.iter().any(|o| *o != j && texts[*o].0 == s);
                    let another = || texts.iter().enumerate().any(|(o, t)| !theirs.contains(&o) && t.0 != s && connection_name(t.0) && from_frame(p, t.1) <= NAME_DISTANCE);
                    let nearer = || points.iter().any(|q| from_frame(p, r) - from_frame(*q, r) > 0.05);
                    if !known && !twice && free_name(s) && !another() && !nearer() {
                        out.insert((g, i), s.split_whitespace().collect::<Vec<_>>().join(" "));
                    }
                }
            }
        }
        out
    }
}

/// A text as it may be the name of a connection where its place tells that it is one: `+24V`, `GND`, `X1:3`, and
/// `X53:1 k` with the plug and the connection behind it. No tag, number of a wire or reference to a sheet.
pub fn free_name(s: &str) -> bool {
    let of = |s: &str, more: &str, most: usize| (1..=most).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if let Some((front, name)) = s.split_once(char::is_whitespace) {
        let plug = front.split_once(':').is_some_and(|(p, n)| p.strip_prefix('X').is_some_and(digits) && of(n, "+-.", 5));
        return plug && of(name.trim(), "+-/", 6);
    }
    let reference = s.rsplit_once('/').and_then(|r| r.1.split_once('.')).is_some_and(|(a, b)| digits(a) && digits(b));
    let says = s.contains(|c: char| c.is_ascii_alphabetic() || matches!(c, '+' | '-' | '~'));
    connection_name(s) || says && of(s, "+-/_.:'~*#?&", 10) && !reference && !whole_tag(s)
}

/// An upright name stands with its feet beside the axis of the conductor.
fn beside_axis(t: &Text, p: Point) -> bool {
    let d = (p[0] - t.at[0]) * foot(t);
    d > 0.0 && d <= COLUMN_DISTANCE
}

/// Two upright texts on the axis of a connection, one inside the device and one outside: the other one.
fn second_on_axis(page: &Page, p: Point, hull: Rect, name: &str) -> Option<String> {
    let on: Vec<(&str, bool)> = page.texts.iter().filter(|t| !t.text.trim().is_empty() && squarely(t) && !level(t) && beside_axis(t, p)).map(|t| (t.text.trim(), t.bounds())).filter(|(_, r)| from_frame(p, *r) <= NAME_DISTANCE).map(|(s, r)| (s, (hull[1]..=hull[3]).contains(&middle(r)[1]))).collect();
    let [(a, i), (b, j)] = on[..] else { return None };
    let says = |s: &str| s != name && s.contains(|c: char| c.is_alphanumeric() || c == '+' || c == '-');
    match (i != j && a != b, says(a), says(b)) {
        (true, true, false) => Some(a.to_string()),
        (true, false, true) => Some(b.to_string()),
        _ => None,
    }
}

/// The name stands beside the line of the connection while another text of the device stands in it. A letter in a circle
/// of the symbol, as in a lamp, does not count.
fn in_row(page: &Page, p: Point, r: Rect, name: &str, hull: Rect, circles: &[(Point, f64)]) -> Option<String> {
    if (r[1]..=r[3]).contains(&p[1]) {
        return None;
    }
    let other = page.texts.iter().filter(|t| level(t)).find(|t| {
        let (s, q) = (t.text.trim(), t.bounds());
        let m = middle(q);
        !s.is_empty() && s != name && (q[1]..=q[3]).contains(&p[1]) && from_frame(p, q) <= ROW_TEXT && holds(hull, m, 0.0) && !circles.iter().any(|(c, r)| dist(m, *c) <= *r)
    })?;
    Some(other.text.trim().to_string())
}

/// The text of a group of connections before a name: `InAC` in another colour at the start of the line `L1 L2 L3`
/// makes `InAC:L2`.
fn group_text(page: &Page, name: &str, p: Point) -> Option<String> {
    let t = page.texts.iter().filter(|t| t.text.trim() == name && level(t)).min_by(|a, b| from_frame(p, a.bounds()).total_cmp(&from_frame(p, b.bounds())))?;
    let row: Vec<&Text> = page.texts.iter().filter(|u| level(u) && u.color != t.color && (u.at[1] - t.at[1]).abs() <= GROUP_ROW).collect();
    let mut found = row.iter().filter(|u| {
        let end = u.at[0] + u.width;
        let s = u.text.trim();
        word(s) && s.starts_with(|c: char| c.is_ascii_alphabetic()) && end <= t.at[0] && t.at[0] - end <= GROUP_BEFORE && !row.iter().any(|v| end < v.at[0] && v.at[0] < t.at[0])
    });
    found.next().filter(|_| found.next().is_none()).map(|u| u.text.trim().to_string())
}

/// The text `name` beside the connection at `at` of the symbol `g` is the one its tag was read from, or in a plan with
/// bare tags that of another device: `K1` at the left of a contact is as near to its upper connection as `13` would be.
fn names_a_device(page: &Page, tagged: &BTreeMap<usize, Tagged>, g: usize, at: Point, name: &str, style: Style) -> bool {
    tagged.iter().filter(|(o, _)| **o == g || style == Style::Bare).any(|(_, t)| {
        let Some((frame, _)) = t.block.filter(|_| t.tag.ends_with(&format!("-{name}"))) else { return false };
        from_frame(at, frame) <= NAME_DISTANCE && page.texts.iter().any(|t| t.text.trim() == name && t.bounds() == frame)
    })
}

/// The text `name` stands in the `frame` of the symbol `g`, which has another connection named with the same letters: `T1`
/// beside `T2` and `T3` in the box of a drive, `X0` beside `X1` at a controller. That a small circle in the box took one of
/// them for its tag tells nothing.
fn one_of_a_row(page: &Page, names: &BTreeMap<(usize, usize), String>, g: usize, frame: Rect, name: &str) -> bool {
    let letters = |s: &str| s.trim_end_matches(|c: char| c.is_ascii_digit()).to_string();
    let kind = letters(name);
    !kind.is_empty() && names.iter().any(|((o, _), n)| *o == g && n != name && letters(n) == kind) && page.texts.iter().any(|t| t.text.trim() == name && holds(frame, middle(t.bounds()), 0.0))
}

/// Whether a name is one that connections of a device have by custom, beside another one that goes with it: `A1` and `A2`,
/// `13` and `14`, `11` and `12` or `14`, `1/L1` and `2/T1`, `U1`, `V1` and `W1`. `own` are the names of the device in
/// capitals. Alone it may be the number of a wire, as at the boxes of a terminal strip.
fn customary(name: &str, own: &[String]) -> bool {
    let has = |s: String| own.contains(&s);
    let name = name.to_ascii_uppercase();
    if let Some((before, after)) = name.split_once('/') {
        let other = |n: u32| if n % 2 == 1 { n + 1 } else { n - 1 };
        let Some(n) = before.parse::<u32>().ok().filter(|n| (1..=6).contains(n)) else { return false };
        return match after.strip_prefix('L') {
            Some(k) => has(format!("{}/T{k}", other(n))),
            None => after.strip_prefix('T').is_some_and(|k| has(format!("{}/L{k}", other(n)))),
        };
    }
    if let Some(kind) = name.strip_prefix(['U', 'V', 'W']) {
        return matches!(kind, "" | "1" | "2") && ["U", "V", "W"].iter().all(|c| has(format!("{c}{kind}")));
    }
    match name.as_str() {
        "A1" => return has("A2".into()),
        "A2" => return has("A1".into()),
        "X1" => return has("X2".into()),
        "X2" => return has("X1".into()),
        _ => {}
    }
    let Some(n) = name.parse::<u32>().ok().filter(|n| n.to_string() == name && *n < 100) else { return false };
    let others = match (n, n % 10) {
        (1 | 3 | 5, _) => vec![n + 1],
        (2 | 4 | 6, _) => vec![n - 1],
        (0..=10, _) => vec![],
        (_, 1) => vec![n + 1, n + 3],
        (_, 2) => vec![n - 1],
        (_, 3 | 7) => vec![n + 1],
        (_, 4) => vec![n - 1, n - 3],
        (_, 5) => vec![n + 1, n + 3],
        (_, 6) => vec![n - 1],
        (_, 8) => vec![n - 1, n - 3],
        _ => vec![],
    };
    others.iter().any(|o| has(o.to_string()))
}

/// Most connections of a device whose names are known by custom.
const CUSTOMARY: usize = 6;

/// Takes away the numbers of wires that are the names of connections: the text nearest to a connection that says its name
/// is that name and tells nothing about the wire it stands along. The same number written on it once more stays. Whether
/// any was taken away.
pub fn without_names(page: &Page, d: &mut Drawing, tags: &BTreeMap<usize, Tagged>) -> bool {
    let mut names: BTreeSet<usize> = BTreeSet::new();
    for (g, t) in tags.iter().filter(|t| d.groups[*t.0].pins.len() <= CUSTOMARY) {
        // `X1:3` is the plug and what stands beside its connection.
        let last = |name: &str| name.rsplit(':').next().unwrap_or_default().to_string();
        let own: Vec<String> = t.names.iter().map(|n| last(n).to_ascii_uppercase()).filter(|n| !n.is_empty()).collect();
        for (pin, name) in d.groups[*g].pins.iter().zip(t.names.iter().map(|n| last(n))).filter(|n| customary(&n.1, &own)) {
            let near = page.texts.iter().enumerate().filter(|(_, u)| u.text.trim() == name).map(|(k, u)| (from_frame(pin.at, u.bounds()), k)).min_by(|a, b| a.0.total_cmp(&b.0));
            names.extend(near.filter(|n| n.0 <= NAME_DISTANCE).map(|n| n.1));
        }
    }
    let mut any = false;
    for w in d.wiring.wires.iter_mut().filter(|w| w.number.is_some()) {
        w.texts.retain(|t| !names.contains(t));
        if w.texts.is_empty() {
            w.number = None;
            any = true;
        }
    }
    any
}

/// What the texts say about the symbols with connections, by their index.
pub fn read(page: &Page, d: &Drawing, style: Style) -> BTreeMap<usize, Tagged> {
    let groups: Vec<usize> = (0..d.groups.len()).filter(|g| !d.groups[*g].pins.is_empty() && !frames_sheet(page, d.groups[*g].frame)).collect();
    let mut out = BTreeMap::new();
    if groups.is_empty() {
        return out;
    }
    let sheet = Sheet::of(page, d, style);
    let bare = if style == Style::Bare { crate::bare::assign(page, d, &groups, &sheet.blocks) } else { BTreeMap::new() };
    for (g, k) in bare {
        let b = &sheet.blocks[k];
        out.insert(g, Tagged { tag: sheet.whole(&b.text), block: Some((b.frame, Side::Left)), ..Tagged::default() });
    }
    let own_names: BTreeMap<usize, Vec<Rect>> = groups.iter().filter(|_| style == Style::Signed).map(|g| (*g, names_like_tags(page, &d.groups[*g]))).filter(|n| !n.1.is_empty()).collect();
    let mut edges = None;
    for &g in groups.iter().filter(|_| style != Style::Bare) {
        let r = d.groups[g].frame;
        // What stands below it but is the tag of a box leaves it the next one.
        let mut others = own_names.get(&g).cloned().unwrap_or_default();
        others.extend(sheet.blocks.iter().map(|b| b.frame).filter(|b| beside(*b, r).is_some_and(|s| s.0 == Side::Below) && at_box_corner(edges.get_or_insert_with(|| long_edges(page.paths.iter())), *b, b[1] - r[3])));
        if let Some(t) = sheet.tag(r, terminals::is_circle(page, &d.groups[g]), &others) {
            out.insert(g, t);
        }
    }
    // A tag above a symbol or at its left is not that of the one above it too.
    let others: Vec<Rect> = out.values().filter_map(|t| t.block).filter(|b| b.1 != Side::Below).map(|b| b.0).collect();
    out.retain(|_, t| !t.block.is_some_and(|b| b.1 == Side::Below && others.contains(&b.0)));
    for g in if style == Style::Bare { Vec::new() } else { hidden(d, &out) } {
        out.remove(&g);
    }
    let mut strips = strips(page, style);
    strips.extend(hyphen_strips(page, d, &groups, style));
    strips.extend(dotted_strips(page, d, &groups, style));
    if style == Style::BySheet {
        // The numbers of terminals are read apart.
        own_tags(&sheet.devices(), d, &groups, &[], &mut out);
    }
    let numbered = if style == Style::Signed { own_tags(&sheet, d, &groups, &strips, &mut out) } else { own_numbers(&sheet, d, &groups, style, &strips, &mut out) };
    let all_poles = poles(page, d, &groups, &out);
    out.extend(all_poles);
    let plugs = plug_boxes(page, &d.wiring);
    let mut in_plug = plug_pins(page, &sheet, d, &groups, &plugs, &mut out);
    let in_cards = parts_of_boxes(page, &sheet, d, &groups, &own_names.into_values().flatten().collect::<Vec<_>>(), &mut out, &mut in_plug);
    if style == Style::Signed {
        parts_of_devices(page, d, &groups, &mut out, &mut in_plug);
        for g in far_off(d, &out, &in_plug) {
            out.remove(&g);
        }
        let more = at_corner(&sheet, d, &groups, &strips, &out);
        out.extend(more);
        for g in of_a_column(d, &groups, &sheet.blocks, &out) {
            out.remove(&g);
        }
    }
    let fixed: BTreeSet<usize> = numbered.keys().chain(in_plug.keys()).copied().collect();
    at_their_places(page, &sheet, d, &groups, style, &fixed, &mut out);
    for g in if style == Style::Bare { of_neighbours(page, d, &fixed, &out) } else { Vec::new() } {
        out.remove(&g);
    }
    crate::columns::clear(page, d, &groups, &fixed, &mut out);
    in_lines(page, &sheet, d, &groups, style, &fixed, &mut out);
    let rows = crate::rows::find(page, d, &groups, &sheet.blocks, &fixed, &out);
    for (g, k) in rows.iter().flat_map(|r| r.new.iter().map(|g| (*g, r.block))) {
        let b = &sheet.blocks[k];
        let bare = || Tagged { tag: sheet.whole(&b.text), block: Some((b.frame, Side::Left)), ..Tagged::default() };
        out.insert(g, if style == Style::Bare { bare() } else { sheet.placed(&b.text, b.frame, Side::Left, d.groups[g].frame) });
    }
    for g in if style == Style::Bare { Vec::new() } else { bridges_of_others(page, d, &groups, &fixed, &out) } {
        out.remove(&g);
    }
    for (g, k) in if style == Style::BySheet { strips_by_sheet(page, d, &groups, &sheet.blocks, &out) } else { Vec::new() } {
        let b = &sheet.blocks[k];
        out.insert(g, sheet.placed(&b.text, b.frame, Side::Own, d.groups[g].frame));
    }
    if style == Style::Bare {
        bare_headings(page, d, &groups, &sheet, &mut out);
        dotted_rows(page, d, &groups, &sheet, &mut out);
        told_tags(page, d, &groups, &sheet, &mut out);
    }
    // Without signs such a text is often a signal or the type of a part.
    let nearest = if style == Style::Bare { Vec::new() } else { crate::nearest::find(page, d, &groups, &sheet.blocks, &out) };
    for (k, symbols) in nearest {
        let b = &sheet.blocks[k];
        out.extend(symbols.into_iter().map(|g| (g, sheet.placed(&b.text, b.frame, Side::Own, d.groups[g].frame))));
    }
    if style == Style::Signed {
        for (tag, frame, g) in crate::upright::find(page, d, &groups, &sheet.blocks, &out) {
            out.insert(g, sheet.placed(&tag, frame, Side::Own, d.groups[g].frame));
        }
        for (tag, frame, g) in crate::sides::find(page, d, &groups, &sheet.blocks, &out) {
            out.insert(g, sheet.placed(&tag, frame, Side::Own, d.groups[g].frame));
        }
    }
    // The number beside a terminal or a plug is its own.
    let named: Vec<usize> = groups.iter().copied().filter(|g| in_plug.contains_key(g) || size(d.groups[*g].frame) > TERMINAL_SIZE && !out.get(g).is_some_and(|t| is_connector(&t.tag))).collect();
    let mut naming = Naming { page, drawing: d, unclear: Vec::new(), second: Vec::new() };
    let mut names = naming.names(&named, &in_plug);
    let more = naming.at_one_place(&named, &names);
    names.extend(more);
    for &g in &named {
        let (lines, circles) = drawn(page, &d.groups[g]);
        if through(&d.groups[g], &lines) && names.contains_key(&(g, 0)) != names.contains_key(&(g, 1)) {
            let number = names.remove(&(g, 0)).or_else(|| names.remove(&(g, 1))).unwrap_or_default();
            let t = out.entry(g).or_default();
            if !circles.is_empty() && number.len() <= 4 && number.bytes().all(|b| b.is_ascii_digit()) {
                t.number = number;
            } else {
                t.labelled = true;
            }
        }
    }
    crate::spare::names(page, d, &named, &mut names);
    let own = |g: usize, name: &str| out.get(&g).is_some_and(|t| t.tag.ends_with(&format!("-{name}")));
    let row = |g: usize, name: &str| !own(g, name) && one_of_a_row(page, &names, g, d.groups[g].frame, name);
    let twice: Vec<(usize, usize)> = names.iter().filter(|((g, i), name)| names_a_device(page, &out, *g, d.groups[*g].pins[*i].at, name, style) && !row(*g, name)).map(|n| *n.0).collect();
    for k in twice {
        names.remove(&k);
    }
    for ((g, i), texts) in naming.unclear {
        if let Some(t) = out.get_mut(&g) {
            t.unclear.push((i, texts));
        }
    }
    for ((g, i), texts) in naming.second {
        if let Some(t) = out.get_mut(&g).filter(|_| names.contains_key(&(g, i))) {
            t.second.push((i, texts));
        }
    }
    for ((g, i), mut name) in names {
        let group = &d.groups[g];
        let at = group.pins[i].at;
        let mut within_plug = plugs.iter().filter(|p| holds(p.frame, at, 0.3) && within(p.frame, group.frame, 1.0));
        let plug = in_plug.get(&g).filter(|p| !p.is_empty()).cloned().or_else(|| within_plug.next().filter(|_| within_plug.next().is_none()).map(|p| p.plug.clone()));
        if let Some(front) = plug.or_else(|| group_text(page, &name, at)) {
            name = format!("{front}:{name}");
        }
        let t = out.entry(g).or_default();
        t.names.resize(group.pins.len(), String::new());
        t.names[i] = name;
    }
    for g in in_cards {
        if let (Some(name), Some(t)) = (in_a_socket(page, &d.groups[g]), out.get_mut(&g)) {
            t.names = if name.is_empty() { Vec::new() } else { vec![name] };
        }
    }
    for (g, number) in terminal_numbers(page, d, &groups, &out) {
        if let Some(t) = out.get_mut(&g) {
            t.number = number;
        }
    }
    // A long number is as near to the next terminal: in a row all stand at one place, if none was read from another.
    for row in rows {
        let read = |g: &usize| out.get(g).map_or("", |t| t.number.as_str());
        if row.numbers.iter().all(|(g, n)| read(g).is_empty() || read(g) == n) {
            for (g, n) in row.numbers {
                if let Some(t) = out.get_mut(&g).filter(|t| is_strip(&t.tag)) {
                    t.number = n;
                }
            }
        }
    }
    for (g, number) in crate::rows::of_plugs(page, d, &out) {
        if let Some(t) = out.get_mut(&g) {
            t.number = number;
        }
    }
    let notes = target_notes(&numbered, &out);
    for (g, (tag, number)) in numbered {
        // The box of a device may have given it another tag.
        if let Some(t) = out.get_mut(&g).filter(|t| t.tag == tag) {
            t.number = number;
            t.labelled = false;
        }
    }
    for g in notes {
        out.remove(&g);
    }
    if style == Style::Signed {
        spaced_tags(page, d, &groups, &sheet, &mut out);
    }
    contact_tags(page, d, &groups, &sheet, &mut out);
    parts::assign(page, d, &groups, style, &sheet, &mut out);
    out
}

/// A PDF writer may concatenate a whole row of equally spaced labels. Only
/// split equal-length runs of one series. The bodies must confirm the pitch below.
fn dotted(t: &Text) -> Vec<(&str, Rect)> {
    let s = t.text.trim();
    let Some((head, _)) = s.split_once('.') else { return Vec::new() };
    if !level(t) || !s.is_ascii() || !crate::kinds::is_device(head) || is_strip(head) || crate::kinds::is_potential(head) {
        return Vec::new();
    }
    let count = s.matches('.').count();
    let length = s.len() / count;
    if length <= head.len() + 1 || length * count != s.len() {
        return Vec::new();
    }
    let [x, y, right, bottom] = t.bounds();
    let step = (right - x) / count as f64;
    let mut labels = Vec::new();
    for i in 0..count {
        let name = &s[i * length..(i + 1) * length];
        if !name.starts_with(head) || name.as_bytes()[head.len()] != b'.' || !name[head.len() + 1..].bytes().all(|c| c.is_ascii_digit()) {
            return Vec::new();
        }
        let left = x + step * i as f64;
        labels.push((name, [left, y, left + step, bottom]));
    }
    labels
}

/// `I0.0`, `E1.3`, `Q4.0`, `DB1.2`: bits of a controller, not its devices. They have no number above 7. `E0.1` may be a
/// heater as well, so the sheet has to show that it is an address: bit 0, outputs beside inputs, or one at a card.
fn is_bit(d: &Drawing, name: &str, all: &[(&str, Rect)]) -> bool {
    let bit = |l: &str| {
        let (head, n) = l.split_once('.')?;
        let area = head.trim_end_matches(|c: char| c.is_ascii_digit());
        (n.len() == 1 && n.bytes().all(|c| (b'0'..=b'7').contains(&c)) && matches!(area, "I" | "Q" | "E" | "A" | "M" | "DB")).then(|| (head.to_string(), area.to_string()))
    };
    let Some((head, area)) = bit(name) else { return false };
    let same: Vec<&(&str, Rect)> = all.iter().filter(|l| l.0.split_once('.').is_some_and(|l| l.0 == head)).collect();
    let other = match area.as_str() { "I" => "Q", "Q" => "I", "E" => "A", "A" => "E", _ => "" };
    let at_card = |r: Rect| d.groups.iter().filter(|g| g.pins.len() >= CARD).flat_map(|g| &g.pins).any(|p| from_frame(p.at, r) <= AT_CARD);
    same.iter().all(|l| bit(l.0).is_some())
        && (area == "DB" || same.iter().any(|l| l.0.ends_with(".0") || at_card(l.1)) || all.iter().filter_map(|l| bit(l.0)).any(|l| l.1 == other))
}

/// Like bodies in a row with labels at the same distance beside them. The whole row tells at which side.
fn dotted_rows(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    let all: Vec<_> = page.texts.iter().filter(|t| t.at[1] < page.height - TITLE_BLOCK).flat_map(dotted).collect();
    let labels: Vec<_> = all.iter().copied().filter(|l| !is_bit(d, l.0, &all)).collect();
    if labels.len() < PLACE_PINS {
        return;
    }
    let marks: Vec<Label> = labels.iter().map(|(name, b)| Label::level(name, *b)).collect();
    let row = Row { d, bodies: groups, labels: &marks, even: PLACE_EVEN };
    let beside = |b: Rect, r: Rect| {
        let height = b[3] - b[1];
        let gap = (b[0] - r[2]).max(r[0] - b[2]);
        (-RIGHT_OVERLAP..=RIGHT).contains(&gap) && (middle(b)[1] - middle(r)[1]).abs() <= height / 2.0 && r[3] - r[1] > 2.0 * height
    };
    let head = |s: &str| s.split('.').next().map(str::to_string);
    let found = row.read(beside, |(a, r), (b, s)| head(a) == head(b) && (r[1] - s[1]).abs() <= PLACE_EVEN);
    for (i, g) in found.iter().enumerate().filter_map(|(i, g)| Some((i, (*g)?))) {
        let (name, b) = labels[i];
        if found.iter().zip(&labels).filter(|(g, l)| g.is_some() && l.0 == name).count() > 1 {
            continue;
        }
        let t = out.entry(g).or_default();
        if t.tag.is_empty() && t.number.is_empty() {
            t.tag = sheet.whole(&format!("-{name}"));
            t.block = Some((b, Side::Own));
        }
    }
}

/// `E1 Input 24V`: what a connection is for. In a sentence a potential tells nothing.
fn names_a_potential(s: &str) -> bool {
    let words: Vec<&str> = s.split(|c: char| c.is_whitespace() || matches!(c, ',' | '/' | '(' | ')')).filter(|w| !w.is_empty()).collect();
    words.len() <= CAPTION && words.last().is_some_and(|w| crate::kinds::is_potential(w))
}

/// In block diagrams a short name such as U1 can be a device or a pin. Accept it only
/// where several named boxes of the sheet show the same heading, away from any pin.
fn bare_headings(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    let corner = |r: Rect, b: Rect| {
        let x = b[0] - r[0];
        let y = b[1] - r[1];
        (r[2] - r[0] >= DEVICE_SIDE && r[3] - r[1] >= DEVICE_SIDE && (0.0..=CORNER).contains(&x) && y.abs() <= CORNER && b[2] <= r[2]).then_some([x, y, b[3] - b[1]])
    };
    let known: Vec<_> = out.iter().filter_map(|(g, t)| {
        let (b, _) = t.block?;
        Some((corner(d.groups[*g].frame, b)?, t.tag.clone()))
    }).collect();
    let short = |s: &str| s.strip_prefix(['A', 'E', 'R', 'U', 'Y']).is_some_and(|n| (1..=3).contains(&n.len()) && n.bytes().all(|c| c.is_ascii_digit()));
    let labels: Vec<_> = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK && short(t.text.trim())).collect();
    for &g in groups {
        if out.contains_key(&g) {
            continue;
        }
        let r = d.groups[g].frame;
        if sheet.blocks.iter().any(|b| corner(r, b.frame).is_some()) {
            continue;
        }
        let mut candidates = labels.iter().filter(|t| {
            let b = t.bounds();
            (0.0..=3.0 * t.size).contains(&(b[0] - r[0])) && (b[1] - r[1]).abs() <= CORNER && b[2] <= r[2]
        });
        let (Some(t), None) = (candidates.next(), candidates.next()) else { continue };
        let (name, b) = (t.text.trim(), t.bounds());
        let repeated = corner(r, b).is_some_and(|offset| {
            let same = |p: &[f64; 3]| p.iter().zip(offset).all(|(a, b)| (a - b).abs() <= PLACE_EVEN);
            known.iter().filter(|(p, _)| same(p)).map(|(_, tag)| tag).collect::<BTreeSet<_>>().len() >= PLACE_PINS
        });
        // The caption inside the box can repeat the designation above it.
        let caption = || page.texts.iter().any(|u| {
            let mut words = u.text.split_whitespace();
            level(u) && words.next() == Some(name) && words.next().is_some() && !names_a_potential(&u.text) && within(u.bounds(), r, 0.0)
                && u.bounds()[1] > b[3] && between(b, u.bounds()) <= 3.0 * t.size
        });
        if !repeated && !caption() {
            continue;
        }
        let rival = |o: usize| o != g && between(d.groups[o].frame, b) <= between(r, b) + CLEARLY;
        if groups.iter().any(|o| rival(*o) || d.groups[*o].pins.iter().any(|p| from_frame(p.at, b) <= NAME_DISTANCE)) {
            continue;
        }
        out.insert(g, Tagged { tag: sheet.whole(&format!("-{name}")), block: Some((b, Side::Own)), ..Tagged::default() });
    }
}

/// The tags near the symbols `without` one, whole as [`read`] gives them, that no symbol of the page has.
pub fn candidates(page: &Page, d: &Drawing, style: Style, tagged: &BTreeMap<usize, Tagged>, without: &[usize]) -> Vec<(usize, Vec<String>)> {
    if without.is_empty() {
        return Vec::new();
    }
    let sheet = Sheet::of(page, d, style);
    let free: Vec<&Block> = sheet.blocks.iter().filter(|b| !b.text.is_empty() && !tagged.values().any(|t| t.tag.ends_with(&b.text))).collect();
    without.iter().filter_map(|g| {
        let r = d.groups[*g].frame;
        let found: BTreeSet<String> = free.iter().filter(|b| between(b.frame, r) <= MAY_BE).map(|b| sheet.placed(&b.text, b.frame, Side::Own, r).tag).collect();
        (1..=CHOICES).contains(&found.len()).then(|| (*g, found.into_iter().collect()))
    }).collect()
}

/// The frame of the sheet is no device, whatever stands in it.
pub fn frames_sheet(page: &Page, r: Rect) -> bool {
    page.width > 0.0 && page.height > 0.0 && r[2] - r[0] >= SHEET_FRAME * page.width && r[3] - r[1] >= SHEET_FRAME * page.height
}

/// Terminals beside which `-P1:X1` says where the conductor leads: the device -P1 stands on the sheet with a connection
/// X1 of its own.
fn target_notes(numbered: &BTreeMap<usize, (String, String)>, out: &BTreeMap<usize, Tagged>) -> Vec<usize> {
    let drawn = |g: usize, tag: &str, number: &String| out.iter().any(|(o, t)| *o != g && t.tag == tag && t.names.contains(number));
    numbered.iter().filter(|(g, (tag, number))| !is_connector(tag) && drawn(**g, tag, number)).map(|n| *n.0).collect()
}

/// Gives the symbols the tags that are clearly theirs instead of one from farther away, which no other symbol but the
/// parts that meet it keeps. The tags and numbers of terminals and plugs written as `-X1:7`.
fn own_tags(sheet: &Sheet, d: &Drawing, groups: &[usize], strips: &[Strip], out: &mut BTreeMap<usize, Tagged>) -> BTreeMap<usize, (String, String)> {
    let symbols: Vec<(usize, Rect)> = groups.iter().map(|g| (*g, d.groups[*g].frame)).collect();
    let (mut tags, numbers) = own(&symbols, &sheet.blocks, strips);
    let tagged = |g: usize, k: usize| sheet.placed(&sheet.blocks[k].text, sheet.blocks[k].frame, Side::Own, d.groups[g].frame);
    let apart = |a: usize, b: usize| a != b && between(d.groups[a].frame, d.groups[b].frame) > 0.05;
    // A tag in a symbol may be that of a part in it: one close beside the symbol stays.
    tags.retain(|g, k| {
        let r = d.groups[*g].frame;
        !within(sheet.blocks[*k].frame, r, 0.0) || out.get(g).is_none_or(|t| t.tag == tagged(*g, *k).tag || t.block.is_none_or(|b| between(b.0, r) > DEVICE_SIDE))
    });
    // Between two symbols a text is near to both. One that has a tag takes none that another one would then lack.
    loop {
        let robs = |(g, k): (&usize, &usize)| out.get(g).is_some_and(|t| t.tag != tagged(*g, *k).tag) && out.iter().any(|(o, t)| t.block.is_some_and(|b| b.0 == sheet.blocks[*k].frame) && apart(*o, *g) && !tags.contains_key(o) && !numbers.contains_key(o));
        let Some(g) = tags.iter().find(|t| robs(*t)).map(|t| *t.0) else { break };
        tags.remove(&g);
    }
    for (g, k) in tags_at_right(&single_devices(&symbols, &sheet.blocks), &sheet.blocks) {
        if !numbers.contains_key(&g) && !tags.iter().any(|(o, b)| *b == k && *o != g) {
            tags.insert(g, k);
        }
    }
    // One that had the same tag before leaves the others theirs, as in a row of terminals of one strip.
    let owner: Vec<(Rect, usize)> = tags.iter().filter(|(g, k)| out.get(*g).is_none_or(|t| t.tag != tagged(**g, **k).tag)).map(|(g, k)| (sheet.blocks[*k].frame, *g)).collect();
    out.retain(|g, t| !t.block.is_some_and(|b| owner.iter().any(|(frame, o)| *frame == b.0 && apart(*o, *g))));
    for (g, k) in &tags {
        out.insert(*g, tagged(*g, *k));
    }
    // The text of a strip or plug that is not clearly that of one symbol, nearer to a small one than its tag from another
    // device: it may be the one meant.
    let local = |tag: &str| tag.rsplit_once('-').map_or(tag, |t| t.1).to_string();
    let used: BTreeSet<usize> = numbers.values().copied().collect();
    let free: Vec<&Strip> = strips.iter().enumerate().filter(|(k, s)| !used.contains(k) && is_connector(&s.tag)).map(|s| s.1).collect();
    out.retain(|g, t| {
        let r = d.groups[*g].frame;
        let Some((b, _)) = t.block.filter(|_| size(r) <= STRIP_SIZE && !numbers.contains_key(g)) else { return true };
        let nearest = free.iter().map(|s| (between(s.frame, r), *s)).min_by(|a, b| a.0.total_cmp(&b.0));
        nearest.is_none_or(|(n, s)| n > STRIP_TEXT || n >= between(b, r) || local(&s.tag) == local(&t.tag))
    });
    let mut found = BTreeMap::new();
    for (g, k) in numbers {
        let s = &strips[k];
        let t = sheet.placed(&s.tag, s.frame, Side::Own, d.groups[g].frame);
        found.insert(g, (t.tag.clone(), s.number.clone()));
        out.insert(g, t);
    }
    found
}

/// Terminals whose strip is named by its sheet as the devices are, `1A107`: the tag stands at either side of its terminal,
/// both are the nearest to each other by far. From a tag at the left the row goes on as long as none is nearer.
fn strips_by_sheet(page: &Page, d: &Drawing, groups: &[usize], blocks: &[Block], tagged: &BTreeMap<usize, Tagged>) -> Vec<(usize, usize)> {
    let row = |a: Rect, b: Rect| a[1] <= b[3] && a[3] >= b[1];
    let gap = |a: Rect, b: Rect| (b[0] - a[2]).max(a[0] - b[2]).max(0.0);
    let frame = |g: usize| d.groups[g].frame;
    // The name of a terminal in a level conductor stands above or below it.
    let level_through = |g: usize| [Dir::Left, Dir::Right].iter().all(|w| d.groups[g].pins.iter().any(|p| p.dir == Some(*w))) && d.groups[g].pins.len() == 2;
    let beside = |b: Rect, g: usize| row(b, frame(g)) || between(b, frame(g)) <= NAME_DISTANCE && b[0] <= frame(g)[2] && b[2] >= frame(g)[0] && level_through(g) && !tagged.values().any(|t| t.block.is_some_and(|o| o.0 == b));
    let all: Vec<usize> = groups.iter().copied().filter(|g| frame(*g)[2] - frame(*g)[0] < 0.5 * page.width).collect();
    let free = |g: usize| size(frame(g)) <= STRIP_SIZE && tagged.get(&g).is_none_or(|t| t.tag.is_empty()) && terminals::is_circle(page, &d.groups[g]);
    let rival = |k: usize, g: usize| blocks.iter().any(|b| b.text != blocks[k].text && beside(b.frame, g) && between(b.frame, frame(g)) < between(blocks[k].frame, frame(g)) + UNCLEAR);
    let mut own: BTreeMap<usize, usize> = BTreeMap::new();
    for (k, b) in blocks.iter().enumerate().filter(|b| !b.1.terminal) {
        let mut near: Vec<(f64, usize)> = all.iter().filter(|g| beside(b.frame, **g)).map(|g| (between(b.frame, frame(*g)), *g)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(far, g)) = near.first() else { continue };
        if far <= AT_TERMINAL && near.get(1).is_none_or(|n| n.0 - far >= UNCLEAR) && free(g) && !rival(k, g) {
            own.insert(g, k);
        }
    }
    let mut out: Vec<(usize, usize)> = own.iter().map(|(g, k)| (*g, *k)).collect();
    for (&first, &k) in own.iter().filter(|(g, k)| blocks[**k].frame[2] <= frame(**g)[0] + UNCLEAR) {
        let f = frame(first);
        let mut behind: Vec<usize> = all.iter().copied().filter(|g| *g != first && row(frame(*g), f) && frame(*g)[0] > f[0]).collect();
        behind.sort_by(|a, b| frame(*a)[0].total_cmp(&frame(*b)[0]));
        let mut last = f;
        for g in behind {
            let r = frame(g);
            let even = (r[1] - f[1]).abs() <= 0.3 && (r[3] - f[3]).abs() <= 0.3;
            if !even || own.contains_key(&g) || gap(last, r) > AT_TERMINAL || !free(g) || rival(k, g) {
                break;
            }
            out.push((g, k));
            last = r;
        }
    }
    out
}

/// The numbers beside terminals: a text and a terminal that are nearest to each other, no connection of a device as
/// near to the text.
fn terminal_numbers(page: &Page, d: &Drawing, groups: &[usize], tagged: &BTreeMap<usize, Tagged>) -> Vec<(usize, String)> {
    let is_terminal = |g: usize| terminals::is_circle(page, &d.groups[g]);
    let (circles, others): (Vec<usize>, Vec<usize>) = groups.iter().copied().partition(|g| is_terminal(*g));
    let own: Vec<(usize, Point)> = circles.iter().filter_map(|g| Some((*g, terminals::circle(page, &d.groups[*g])?))).collect();
    let pins: Vec<Point> = others.iter().flat_map(|g| &d.groups[*g].pins).map(|p| p.at).collect();
    let texts: Vec<(&str, Rect)> = page.texts.iter().filter(|t| squarely(t) && t.at[1] < page.height - TITLE_BLOCK).filter_map(|t| Some((terminal_number(t.text.trim())?, t.bounds()))).collect();
    let clearly = |mut d: Vec<(f64, usize)>| {
        d.sort_by(|a, b| a.0.total_cmp(&b.0));
        d.first().copied().filter(|n| n.0 <= NAME_DISTANCE && d.get(1).is_none_or(|m| m.0 - n.0 > 0.2))
    };
    own.iter().filter(|(g, _)| tagged.get(g).is_some_and(|t| is_strip(&t.tag))).filter_map(|(g, at)| {
        let (_, j) = clearly(texts.iter().enumerate().map(|(j, t)| (from_frame(*at, t.1), j)).collect())?;
        let (n, k) = clearly(own.iter().map(|(g, p)| (from_frame(*p, texts[j].1), *g)).collect())?;
        (k == *g && pins.iter().all(|p| from_frame(*p, texts[j].1) > n)).then(|| (*g, texts[j].0.to_string()))
    }).collect()
}

/// The number in `7`, `L1`, `PE` and in `7 a`, where the letter names the connection of the terminal.
pub(crate) fn terminal_number(s: &str) -> Option<&str> {
    let digits = |n: &str| (1..=3).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit());
    let letter = |c: &str| c.len() == 1 && c.as_bytes()[0].is_ascii_lowercase();
    let number = s.split_once(' ').filter(|(n, c)| digits(n) && letter(c)).map_or(s, |p| p.0);
    (connection_name(number) && !number.contains('/') && !is_connector(number)).then_some(number)
}

/// Symbols whose tag at the left is not theirs: it stands nearer above or below a much smaller symbol, another device or an
/// upright conductor lies between, or it is far away without symbols of the same tag on the way.
fn hidden(d: &Drawing, tagged: &BTreeMap<usize, Tagged>) -> Vec<usize> {
    let w = &d.wiring;
    let frame = |g: usize| d.groups[g].frame;
    let row = |a: Rect, b: Rect| a[1] <= b[3] && a[3] >= b[1];
    let mut out = Vec::new();
    for (&g, t) in tagged {
        let Some((b, Side::Left)) = t.block else { continue };
        let r = frame(g);
        let chain: Vec<usize> = tagged.keys().copied().filter(|o| *o != g && b[0] <= frame(*o)[0] && frame(*o)[2] <= r[0] && row(frame(*o), r)).collect();
        let far = r[0] - b[2] > LEFT_NEAR && chain.is_empty();
        let own: HashSet<usize> = chain.iter().filter(|o| tagged[o].tag == t.tag).flat_map(|o| &d.groups[*o].pins).filter_map(|p| p.wire).map(|k| w.net_of[k]).collect();
        let crossed = || w.wires.iter().enumerate().any(|(k, l)| {
            let x = (l.a[0] + l.b[0]) / 2.0;
            (l.a[0] - l.b[0]).abs() <= 0.05 && b[2] < x && x < r[0] && l.a[1].min(l.b[1]) < r[1] - ROW_CROSSED && l.a[1].max(l.b[1]) > r[3] + ROW_CROSSED && !own.contains(&w.net_of[k])
        });
        let taken = tagged.iter().any(|(o, s)| matches!(s.block, Some((at, Side::Above | Side::Below)) if at == b) && size(r) > OWNER_SMALLER * size(frame(*o)) && between(b, frame(*o)) < between(b, r));
        if far || taken || crossed() || chain.iter().any(|o| tagged[o].tag != t.tag && b[2] <= frame(*o)[0]) {
            out.push(g);
        }
    }
    out
}

/// Terminals joined by a bridge that have the tag of a device: one farther away than the text of a strip is, or one that is
/// nearer to another symbol with it.
fn bridges_of_others(page: &Page, d: &Drawing, groups: &[usize], fixed: &BTreeSet<usize>, out: &BTreeMap<usize, Tagged>) -> Vec<usize> {
    let away = |g: usize, tag: Rect| between(tag, d.groups[g].frame);
    let taken = |g: usize| {
        let Some((tag, _)) = out.get(&g).filter(|t| !is_strip(&t.tag)).and_then(|t| t.block) else { return false };
        away(g, tag) > STRIP_TEXT || out.iter().any(|(o, t)| *o != g && t.block.is_some_and(|b| b.0 == tag) && away(*o, tag) < away(g, tag))
    };
    groups.iter().copied().filter(|g| !fixed.contains(g) && terminals::is_row(page, &d.groups[*g]) && taken(*g)).collect()
}

/// Symbols far behind the others of their tag or the tag itself, with nothing that shows the device goes on to them.
fn far_off(d: &Drawing, tagged: &BTreeMap<usize, Tagged>, in_box: &BTreeMap<usize, String>) -> Vec<usize> {
    let mut out = Vec::new();
    for (&g, t) in tagged {
        let Some((b, Side::Left)) = t.block.filter(|_| !in_box.contains_key(&g) && !is_strip(&t.tag)) else { continue };
        let r = d.groups[g].frame;
        let mut row: Vec<[f64; 2]> = tagged.iter().filter(|o| *o.0 != g && o.1.tag == t.tag).map(|o| d.groups[*o.0].frame).filter(|o| o[2] <= r[0] && o[1] <= r[3] && o[3] >= r[1]).map(|o| [o[0], o[2]]).collect();
        row.push([r[0]; 2]);
        row.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut end = b[2];
        let mut gap: f64 = 0.0;
        for [from, to] in row {
            gap = gap.max(from - end);
            end = end.max(to);
        }
        if gap > ROW_GAP {
            out.push(g);
        }
    }
    out
}

/// Tags that no symbol has yet, at the upper left corner of one without a tag: neither beside it nor above it. The next
/// symbol and any other tag have to be clearly farther away. That of a strip or plug is of small symbols alone.
fn at_corner(sheet: &Sheet, d: &Drawing, groups: &[usize], strips: &[Strip], out: &BTreeMap<usize, Tagged>) -> BTreeMap<usize, Tagged> {
    let symbols: Vec<(usize, Rect)> = groups.iter().map(|g| (*g, d.groups[*g].frame)).collect();
    let single = single_devices(&symbols, &sheet.blocks);
    let mut found = BTreeMap::new();
    for b in sheet.blocks.iter().filter(|b| !b.text.is_empty() && !out.values().any(|t| t.block.is_some_and(|o| o.0 == b.frame))) {
        let mut near: Vec<(f64, usize, Rect)> = single.iter().map(|s| (between(b.frame, s.1), s.0, s.1)).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let Some(&(far, g, r)) = near.first() else { continue };
        if far > CORNER || near.get(1).is_some_and(|n| n.0 - far < UNCLEAR) || out.contains_key(&g) {
            continue;
        }
        let corner = b.frame[2] < r[0] && b.frame[3] < r[1];
        let rival = sheet.blocks.iter().any(|o| o.text != b.text && between(o.frame, r) < far + UNCLEAR) || strips.iter().any(|s| between(s.frame, r) < far + UNCLEAR);
        if corner && !rival && (size(r) <= STRIP_SIZE || !is_strip(&b.text)) {
            found.insert(g, sheet.placed(&b.text, b.frame, Side::Own, r));
        }
    }
    found
}

/// The terminals and plugs with a text of their own, `X1:7`, in a plan that writes its tags without a sign: their tag and
/// number. `X0.2` may as well be an input of a controller.
fn own_numbers(sheet: &Sheet, d: &Drawing, groups: &[usize], style: Style, strips: &[Strip], out: &mut BTreeMap<usize, Tagged>) -> BTreeMap<usize, (String, String)> {
    let symbols: Vec<(usize, Rect)> = groups.iter().map(|g| (*g, d.groups[*g].frame)).collect();
    let mut found = BTreeMap::new();
    for (g, k) in own(&symbols, &sheet.blocks, strips).1 {
        let s = &strips[k];
        if !is_connector(&s.tag) || s.number.is_empty() {
            continue;
        }
        let tag = if style == Style::Bare { sheet.whole(&s.tag) } else { s.tag.clone() };
        found.insert(g, (tag.clone(), s.number.clone()));
        out.insert(g, Tagged { tag, block: Some((s.frame, Side::Own)), ..Tagged::default() });
    }
    found
}

/// Two to four letters that are the name of a signal, a potential, an interface or an address with a number behind it.
const NO_CLASS: [&str; 34] = [
    "AC", "AI", "AO", "CH", "CN", "CO", "DB", "DC", "DI", "DO", "EN", "ID", "IN", "IO", "IP", "IW", "IX", "LN", "MX", "NC", "NO", "OB", "PE", "QD", "QW", "QX", "RJ", "RS", "UV", "VC",
    "COM", "GND", "OUT", "VDC",
];

/// `COM1`, `OUT3`: connections of a control unit. Of two letters, as `PE1`, it may be a device.
fn numbered_signal(s: &str) -> bool {
    let class = s.trim_end_matches(|c: char| c.is_ascii_digit());
    class.len() == 3 && class.len() < s.len() && NO_CLASS.contains(&class)
}

/// Letters and a number that may be a tag: `DP03`, `YV8`, `OL3`.
fn loose_tag(s: &str) -> bool {
    let class = s.len() - s.trim_start_matches(|c: char| c.is_ascii_uppercase()).len();
    let number = s[class..].strip_suffix(|c: char| c.is_ascii_uppercase()).unwrap_or(&s[class..]);
    (2..=4).contains(&class) && (1..=4).contains(&number.len()) && number.bytes().all(|b| b.is_ascii_digit()) && !NO_CLASS.contains(&&s[..class])
}

/// The symbols of a plan without signs that have the tag of a neighbour: a text of their own that names a device is
/// nearer, though its form is none of the tags here, as `OL3` at the relay below the contactor `K3`. A text outside a
/// frame around the symbol and its tag does not count, nor the type of a part right at the tag.
fn of_neighbours(page: &Page, d: &Drawing, fixed: &BTreeSet<usize>, out: &BTreeMap<usize, Tagged>) -> Vec<usize> {
    // The tag alone or with a remark behind a sign: `OL3 · 18 A`.
    let names = |s: &str| {
        let mut words = s.split_whitespace();
        words.next().is_some_and(|w| loose_tag(w) && !bare_tag(w)) && !words.next().is_some_and(|w| w.starts_with(char::is_alphanumeric))
    };
    let own: Vec<Rect> = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK && names(&t.text)).map(Text::bounds).collect();
    let nearer = |g: usize, tag: Rect| {
        let r = d.groups[g].frame;
        let around: Vec<Rect> = d.groups.iter().map(|o| o.frame).filter(|f| within(r, *f, 0.3) && holds(*f, middle(tag), 0.0)).collect();
        own.iter().any(|t| between(*t, r) < between(tag, r) - NEIGHBOUR && between(*t, tag) > tag[3] - tag[1] && around.iter().all(|f| holds(*f, middle(*t), 0.0)))
    };
    out.iter().filter(|(g, t)| !fixed.contains(*g) && t.block.is_some_and(|b| nearer(**g, b.0))).map(|t| *t.0).collect()
}

/// Texts that are tags only where others of their kind of symbol have theirs, in a plan without signs: `DP03`, `YV8`.
fn loose_tags(page: &Page, style: Style, blocks: &[Block]) -> Vec<Block> {
    let texts = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK && loose_tag(t.text.trim())).map(|t| (t.text.trim(), t.bounds()));
    let sign = if style == Style::Bare { "-" } else { "" };
    texts.filter(|t| !blocks.iter().any(|b| b.frame == t.1)).map(|(s, frame)| Block { text: format!("{sign}{s}"), frame, terminal: false }).collect()
}

/// Gives the symbols the tags at the place where the page has those of their kind. One of the same kind that had such a
/// tag loses it. The `fixed` ones, in the box of a device or with the text of a strip, stay as they are.
fn at_their_places(page: &Page, sheet: &Sheet, d: &Drawing, groups: &[usize], style: Style, fixed: &BTreeSet<usize>, out: &mut BTreeMap<usize, Tagged>) {
    let frame = |g: usize| d.groups[g].frame;
    let block = |t: Option<&Tagged>| t.and_then(|t| t.block).map(|b| b.0);
    let loose = if style == Style::Signed { Vec::new() } else { loose_tags(page, style, &sheet.blocks) };
    let blocks = [&sheet.blocks[..], &loose[..]].concat();
    let mut found = crate::places::assign(d, groups, &blocks, sheet.blocks.len());
    found.retain(|g, k| !fixed.contains(g) && !out.get(g).is_some_and(|t| t.plug_unclear) && block(out.get(g)) != Some(blocks[*k].frame));
    out.retain(|g, t| fixed.contains(g) || !found.iter().any(|(o, k)| *o != *g && block(Some(&*t)) == Some(blocks[*k].frame) && between(frame(*o), frame(*g)) > 0.05 && crate::places::alike(frame(*o), frame(*g))));
    for (g, k) in found {
        let b = &blocks[k];
        let bare = || Tagged { tag: sheet.whole(&b.text), block: Some((b.frame, Side::Own)), ..Tagged::default() };
        out.insert(g, if style == Style::Bare { bare() } else { sheet.placed(&b.text, b.frame, Side::Own, frame(g)) });
    }
}

/// Gives the symbols in a line the tags at the side that the ends of the line show. The next symbol loses such a tag.
fn in_lines(page: &Page, sheet: &Sheet, d: &Drawing, groups: &[usize], style: Style, fixed: &BTreeSet<usize>, out: &mut BTreeMap<usize, Tagged>) {
    let found = crate::in_line::assign(page, d, groups, &sheet.blocks);
    let block = |t: Option<&Tagged>| t.and_then(|t| t.block).map(|b| b.0);
    for f in &found {
        if let Some(o) = f.not.filter(|o| !fixed.contains(o) && block(out.get(o)) == Some(sheet.blocks[f.block].frame)) {
            out.remove(&o);
        }
    }
    for f in found.iter().filter(|f| !fixed.contains(&f.group)) {
        let b = &sheet.blocks[f.block];
        let bare = || Tagged { tag: sheet.whole(&b.text), block: Some((b.frame, Side::Own)), ..Tagged::default() };
        if block(out.get(&f.group)) != Some(b.frame) {
            out.insert(f.group, if style == Style::Bare { bare() } else { sheet.placed(&b.text, b.frame, Side::Own, d.groups[f.group].frame) });
        }
    }
}

/// The names of the devices a page shows with a symbol of several connections that is no coil: `K1` of `=A-K1`.
pub fn contact_names(d: &Drawing, tagged: &BTreeMap<usize, Tagged>) -> BTreeSet<String> {
    let contact = |g: usize, t: &Tagged| d.groups[g].pins.len() > 1 && !t.names.iter().any(|n| n == "A1" || n == "A2");
    let tags = tagged.iter().filter(|(g, t)| contact(**g, t)).filter_map(|(_, t)| t.tag.rsplit_once('-'));
    tags.map(|t| t.1.to_string()).filter(|n| !n.is_empty()).collect()
}

/// A name with each number as one digit: `RQ0.0` of `RQ1.12`.
fn form(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let digit = c.is_ascii_digit();
        if !(digit && out.ends_with('0')) {
            out.push(if digit { '0' } else { c });
        }
    }
    out
}

/// The tags of coils that stand beside the conductors, where those may have their numbers. That they are tags is shown by
/// the contacts on other pages, which `elsewhere` knows; that they are those of the coils by the row: each coil has exactly
/// one at the same place and none is left over. Only for rows without any tag.
pub fn coils_of_contacts(page: &Page, d: &Drawing, style: Style, elsewhere: &dyn Fn(&str) -> bool, tagged: &mut BTreeMap<usize, Tagged>) {
    let coil = |t: &Tagged| t.names.iter().filter(|n| !n.is_empty()).map(String::as_str).collect::<BTreeSet<_>>() == BTreeSet::from(["A1", "A2"]);
    let coils: Vec<usize> = tagged.iter().filter(|t| coil(t.1)).map(|t| *t.0).collect();
    if style == Style::BySheet || coils.len() < ROW_COILS {
        return;
    }
    let texts = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK);
    let texts = texts.map(|t| (t.text.trim(), t.bounds())).map(|(s, r)| (s.strip_prefix('-').unwrap_or(s), r));
    let names: Vec<(&str, Rect)> = texts.filter(|t| t.0.ends_with(|c: char| c.is_ascii_digit()) && whole_tag(&format!("-{}", t.0))).collect();
    let forms: BTreeSet<String> = names.iter().filter(|n| elsewhere(n.0)).map(|n| form(n.0)).collect();
    let names: Vec<(&str, Rect)> = names.into_iter().filter(|n| forms.contains(&form(n.0))).collect();
    let frames: Vec<Rect> = names.iter().map(|n| n.1).collect();
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for &g in &coils {
        match rows.iter_mut().find(|r| crate::places::alike(d.groups[r[0]].frame, d.groups[g].frame)) {
            Some(r) => r.push(g),
            None => rows.push(vec![g]),
        }
    }
    let sheet = Sheet::of(page, d, style);
    for row in rows.iter().filter(|r| r.len() >= ROW_COILS) {
        if row.iter().any(|g| !tagged[g].tag.is_empty()) {
            continue;
        }
        let found = crate::places::one_each(d, row, &frames);
        let shown = found.values().filter(|k| elsewhere(names[**k].0)).count();
        let differ = found.values().map(|k| names[*k].0).collect::<BTreeSet<_>>().len() == row.len();
        if !differ || shown < ROW_COILS || shown * 10 < row.len() * ROW_SHOWN {
            continue;
        }
        for (g, k) in found {
            let (name, frame) = names[k];
            let tag = format!("-{name}");
            let own = if style == Style::Bare { Tagged { tag: sheet.whole(&tag), block: Some((frame, Side::Own)), ..Tagged::default() } } else { sheet.placed(&tag, frame, Side::Own, d.groups[g].frame) };
            if let Some(t) = tagged.get_mut(&g) {
                (t.tag, t.block, t.place_box, t.place_unclear) = (own.tag, own.block, own.place_box, own.place_unclear);
            }
        }
    }
}

/// A symbol without a tag that several symbols of one tag rest on, as the release of a motor protection switch below its
/// poles. A terminal at two poles is no part of the device, and what several terminals rest on none of their strip.
fn poles(page: &Page, d: &Drawing, groups: &[usize], out: &BTreeMap<usize, Tagged>) -> Vec<(usize, Tagged)> {
    let round = |g: usize| terminals::is_circle(page, &d.groups[g]);
    let free = groups.iter().filter(|g| !out.contains_key(g));
    free.filter_map(|g| {
        let r = d.groups[*g].frame;
        let on: Vec<(usize, &Tagged)> = out.iter().filter(|(o, _)| between(d.groups[**o].frame, r) <= 0.05).map(|o| (*o.0, o.1)).collect();
        let alike = || round(*g) == is_strip(&on[0].1.tag) || on.iter().any(|o| round(o.0) == round(*g));
        (on.len() >= 2 && on.iter().all(|o| o.1.tag == on[0].1.tag) && alike()).then(|| (*g, on[0].1.clone()))
    }).collect()
}

fn of_cable(tag: &str) -> bool {
    tag.rsplit_once('-').is_some_and(|t| t.1.trim_start_matches(|c: char| c.is_ascii_digit()).starts_with('W'))
}

/// What is drawn in the box of a device or connected at its edge gets its tag. A connector written smaller than that
/// tag is the plug of the connection beside it, one as large has a tag of its own. The `names` of connections in it are
/// no other devices.
fn parts_of_boxes(page: &Page, sheet: &Sheet, d: &Drawing, groups: &[usize], names: &[Rect], out: &mut BTreeMap<usize, Tagged>, in_plug: &mut BTreeMap<usize, String>) -> Vec<usize> {
    let mut in_cards = Vec::new();
    if sheet.unsigned {
        return in_cards;
    }
    let high = |r: Rect| r[3] - r[1];
    let blocks: Vec<Block> = sheet.blocks.iter().filter(|b| !names.contains(&b.frame)).cloned().collect();
    // The tag of a cable below the box says nothing about the box.
    let cables: Vec<Rect> = blocks.iter().filter(|b| of_cable(&b.text)).map(|b| b.frame).chain(names.iter().copied()).collect();
    let frames: Vec<Rect> = d.groups.iter().map(|g| g.frame).collect();
    // Of cards side by side with one tag each the next tag is as near, and says the same.
    let text = |r: Rect| blocks.iter().find(|b| b.frame == r).map(|b| b.text.as_str());
    for (b, others) in boxes_with_others(page, &blocks, &frames) {
        let Some(tag) = sheet.tag(b.frame, false, if cables.contains(&b.tag) { names } else { &cables[..] }).filter(|t| t.block.is_some_and(|o| o.0 == b.tag || text(o.0).is_some_and(|s| !s.is_empty() && text(b.tag) == Some(s)))) else { continue };
        for &g in groups {
            let inside = within(d.groups[g].frame, b.frame, 0.3);
            // A terminal of a strip may stand on the edge as well.
            let at_edge = || terminals::on_side_of(page, &d.groups[g], b.frame) && !out.get(&g).is_some_and(|t| is_strip(&t.tag));
            let of_another = others.iter().any(|o| between(*o, d.groups[g].frame) <= 0.3);
            if in_plug.contains_key(&g) || of_another || !inside && !at_edge() {
                continue;
            }
            let plug = out.get(&g).filter(|t| is_connector(&t.tag)).and_then(|t| Some((t.block?.0, t.tag.rsplit_once('-')?.1.to_string()))).filter(|p| holds(b.frame, middle(p.0), 0.0));
            if plug.as_ref().is_some_and(|p| high(p.0) > 0.9 * high(b.tag)) {
                continue;
            }
            out.insert(g, tag.clone());
            in_plug.insert(g, plug.map_or(String::new(), |p| p.1));
            if b.below {
                in_cards.push(g);
            }
        }
    }
    in_cards
}

/// The name of the connection of a card that is drawn as a socket alone: that of its plug, written smaller at the left,
/// and the number at the right on the same line. Without the plug the number alone would be that of another connection.
fn in_a_socket(page: &Page, g: &crate::symbols::Group) -> Option<String> {
    if g.pins.len() != 1 || g.paths.is_empty() || !g.paths.iter().all(|i| terminals::is_socket(&page.paths[*i])) {
        return None;
    }
    let r = g.frame;
    let texts = || page.texts.iter().filter(|t| level(t)).map(|t| (t.text.trim(), t.bounds(), t.at[1]));
    let near = |gap: f64, b: Rect| {
        let high = BELOW_BOX * (b[3] - b[1]);
        (0.0..=high).contains(&gap) && b[1] - r[3] <= high && r[1] - b[3] <= high
    };
    let plugs = texts().filter(|(s, b, _)| s.starts_with('-') && is_connector(s) && near(r[0] - b[2], *b));
    let Some((plug, _, line)) = plugs.min_by(|a, b| (r[0] - a.1[2]).total_cmp(&(r[0] - b.1[2]))) else { return Some(String::new()) };
    let numbers = texts().filter(|(s, b, y)| (y - line).abs() <= 0.3 && !s.is_empty() && s.len() <= 3 && s.bytes().all(|c| c.is_ascii_digit()) && near(b[0] - r[2], *b));
    let number = numbers.min_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    Some(number.map_or(String::new(), |n| format!("{}:{}", plug.trim_start_matches('-'), n.0)))
}

/// Symbols without a tag in a larger one get its tag, as the pins at the edge of a card. The smallest one around them
/// counts, and none with the tag of another device in it. A connector and the line of a cable are no such box.
fn parts_of_devices(page: &Page, d: &Drawing, groups: &[usize], out: &mut BTreeMap<usize, Tagged>, in_plug: &mut BTreeMap<usize, String>) {
    let area = |r: Rect| (r[2] - r[0]) * (r[3] - r[1]);
    let host = |r: Rect| {
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        w.max(h) >= HOST[0] && w.min(h) >= HOST[1] && area(r) < HOST_SHARE * page.width * page.height
    };
    let hosts: Vec<usize> = groups.iter().copied().filter(|g| host(d.groups[*g].frame)).collect();
    let devices: Vec<(&str, Point)> = page.texts.iter().filter(|t| level(t) && t.at[1] < page.height - TITLE_BLOCK).map(|t| (t.text.trim(), middle(t.bounds()))).filter(|(s, _)| whole_tag(s) && !is_connector(s)).collect();
    let mut found = Vec::new();
    for g in groups.iter().copied().filter(|g| !in_plug.contains_key(g) && out.get(g).is_none_or(|t| t.tag.is_empty() && !t.plug_unclear)) {
        let r = d.groups[g].frame;
        let around = hosts.iter().copied().filter(|h| *h != g && within(r, d.groups[*h].frame, 0.3) && area(d.groups[*h].frame) > HOST_LARGER * area(r));
        let Some(h) = around.min_by(|a, b| area(d.groups[*a].frame).total_cmp(&area(d.groups[*b].frame))) else { continue };
        let Some(t) = out.get(&h).filter(|t| !t.tag.is_empty() && !is_connector(&t.tag) && !of_cable(&t.tag)) else { continue };
        if !devices.iter().any(|(s, at)| holds(d.groups[h].frame, *at, 0.0) && !t.tag.ends_with(*s)) {
            found.push((g, Tagged { tag: t.tag.clone(), block: t.block, place_box: t.place_box, place_unclear: t.place_unclear, ..Tagged::default() }));
        }
    }
    for (g, t) in found {
        out.insert(g, t);
        in_plug.insert(g, String::new());
    }
}

/// The pins drawn as symbols of their own in the box of a plug get the tag of the device around it. With the tag of
/// another device nearer to the plug, the device is not clear.
fn plug_pins(page: &Page, sheet: &Sheet, d: &Drawing, groups: &[usize], plugs: &[PlugBox], out: &mut BTreeMap<usize, Tagged>) -> BTreeMap<usize, String> {
    let mut found = BTreeMap::new();
    let area = |r: Rect| (r[2] - r[0]) * (r[3] - r[1]);
    for &g in groups {
        let mut inside = plugs.iter().filter(|p| within(d.groups[g].frame, p.frame, 0.3));
        let (Some(plug), None) = (inside.next(), inside.next()) else { continue };
        // A conductor leads through a terminal and ends at the pin of a plug.
        let through = |g: &Group| [[Dir::Up, Dir::Down], [Dir::Left, Dir::Right]].iter().any(|w| w.iter().all(|e| g.pins.iter().any(|p| p.dir == Some(*e) && p.wire.is_some())));
        if out.get(&g).is_some_and(|t| is_strip(&t.tag)) && terminals::is_circle(page, &d.groups[g]) && through(&d.groups[g]) {
            continue;
        }
        let mut around: Vec<Rect> = d.groups.iter().enumerate().filter(|(k, o)| *k != g && within(plug.frame, o.frame, 1.0)).map(|o| o.1.frame).collect();
        around.sort_by(|a, b| area(*a).total_cmp(&area(*b)));
        let device = around.into_iter().find_map(|r| sheet.tag(r, false, &[]).filter(|t| !is_connector(&t.tag)).map(|t| (r, t)));
        let clear = device.filter(|(r, t)| {
            let own = t.block.map(|b| b.0).unwrap_or_default();
            let near = between(own, plug.frame);
            !sheet.blocks.iter().any(|b| !is_connector(&b.text) && b.frame != own && holds(*r, middle(b.frame), 0.0) && between(b.frame, plug.frame) < near)
        });
        match clear {
            Some((_, t)) => {
                out.insert(g, t);
                found.insert(g, plug.plug.clone());
            }
            None => {
                out.insert(g, Tagged { plug_unclear: true, ..Tagged::default() });
            }
        }
    }
    found
}

/// Rows of tags above the connections of an overview, and how clearly a name is the nearest.
const HEAD_ROW: f64 = 6.0;
const HEAD_COLUMN: f64 = 1.0;
const CLEARLY: f64 = 0.5;

/// The tags and names of the connections of an overview: the tag stands at the head of the column. One without a place or
/// a function is often that of a part whose device the sheet does not name, and is not taken.
pub fn read_marks(page: &Page, d: &Drawing) -> BTreeMap<usize, Tagged> {
    let marks: Vec<(usize, Point)> = d.groups.iter().enumerate().filter(|g| g.1.mark).filter_map(|(k, g)| Some((k, g.pins.first()?.at))).collect();
    let mut out: BTreeMap<usize, Tagged> = BTreeMap::new();
    if marks.is_empty() {
        return out;
    }
    let (blocks, function) = (blocks(page, Style::Signed), of_sheet(page, '='));
    for &(g, p) in &marks {
        let above: Vec<&Block> = blocks.iter().filter(|b| b.frame[3] <= p[1]).collect();
        let row = above.iter().map(|b| b.frame[3]).fold(f64::MIN, f64::max);
        let row: Vec<&&Block> = above.iter().filter(|b| row - b.frame[3] <= HEAD_ROW && b.frame[0] <= p[0] + HEAD_COLUMN).collect();
        let left = row.iter().map(|b| b.frame[0]).fold(f64::MIN, f64::max);
        let texts: BTreeSet<&str> = row.iter().filter(|b| b.frame[0] == left).map(|b| b.text.as_str()).collect();
        let [text] = texts.into_iter().collect::<Vec<_>>()[..] else { continue };
        let t = out.entry(g).or_default();
        if text.starts_with('=') {
            t.tag = text.to_string();
        } else if text.contains('+') {
            t.tag = format!("{function}{text}");
        } else {
            t.part_only = text.to_string();
        }
    }
    let texts: Vec<(&str, Rect)> = page.texts.iter().filter(|t| level(t) && connection_name(t.text.trim()) && t.at[1] < page.height - TITLE_BLOCK).map(|t| (t.text.trim(), t.bounds())).collect();
    // The nearest one, when it is clearly nearer than the next.
    let nearest = |all: &mut dyn Iterator<Item = (f64, usize)>| {
        let mut d: Vec<(f64, usize)> = all.collect();
        d.sort_by(|a, b| a.0.total_cmp(&b.0));
        d.first().copied().filter(|n| d.get(1).is_none_or(|m| m.0 - n.0 > CLEARLY))
    };
    for &(g, p) in &marks {
        let Some((_, j)) = nearest(&mut texts.iter().enumerate().map(|(j, t)| (from_frame(p, t.1), j))).filter(|n| n.0 <= NAME_DISTANCE) else { continue };
        if nearest(&mut marks.iter().map(|m| (from_frame(m.1, texts[j].1), m.0))).is_some_and(|n| n.1 == g) {
            out.entry(g).or_default().names = vec![texts[j].0.to_string()];
        }
    }
    out
}

/// `+S1`
pub fn is_place(s: &str) -> bool {
    signed(s, '+') && !is_voltage(s) && !is_numbered_voltage(s)
}

#[cfg(test)]
mod tests;
