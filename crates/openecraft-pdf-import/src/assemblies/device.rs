//! The symbols of one device that stand beside each other on a page, and whether they are all of it.

use super::drawing::{around, dist, frame, gap, grown, marks, meet, of_shape, of_symbol, off, overlap, pattern, spot, within, Frame, Lead, Look, Spot, Stroke};
use super::{holds, place, Place};
use crate::tags;
use openecraft_core::model::{Page, Project, ShapeKind, TextItem};
use openecraft_core::symbols::{ContactKind, Func};
use openecraft_core::symlib::PREFIX;
use openecraft_import::model::Source;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The room between the poles of a device side by side, and between its symbols one below the other.
const ROOM: [f64; 2] = [12.0, 5.0];
/// Lines that near touch.
const TOUCH: f64 = 0.35;
/// The gap in a dashed line drawn as single dashes.
const DASH: f64 = 1.6;
/// What belongs to a device reaches out this far.
const REACH: f64 = 14.0;
/// What stands on the conductor side of a connection, such as the half circle of a main contact.
const BESIDE: f64 = 1.5;
/// More lines than that at a symbol are another drawing.
const LINES: usize = 200;
/// A device is no smaller, and no larger than a sheet.
const SMALL: f64 = 3.0;
const SHEET: Spot = [250.0, 170.0];
/// Names of connections stand this close to the edge of a box, and this close to their own connection. One may be a rating.
const EDGE: f64 = 5.0;
const AT_PIN: f64 = 4.5;
const UNREAD: usize = 2;
/// A device that is drawn whole beside an overview has so many names of connections at least.
const NAMED: usize = 2;
/// A line that ends this close to another is on it, and one farther than that from a connection is not at it.
const ON: f64 = 0.15;
const FREE: f64 = 0.5;
/// How far from the next pole one stands that was not recognised, and the length of a contact.
const POLE: f64 = 9.0;
const BLADE: std::ops::RangeInclusive<f64> = 2.0..=8.0;

pub struct Symbol<'a> {
    tag: &'a str,
    names: Vec<&'a str>,
    /// The function of its drawing, and the one it has in its device.
    drawn: Func,
    function: Func,
    pins: Vec<Spot>,
    wired: Vec<bool>,
    /// A conductor or another symbol is at each connection.
    joined: bool,
    bridged: bool,
    frame: Frame,
    strokes: Vec<Stroke>,
    marks: [usize; 2],
}

impl Symbol<'_> {
    fn is_device(&self) -> bool {
        !matches!(self.drawn, Func::Interruption | Func::Graphic | Func::Terminal | Func::Potential | Func::Junction)
    }

    fn is_coil(&self) -> bool {
        self.drawn == Func::Main { mirror: true }
    }

    fn is_lead(&self) -> bool {
        matches!(self.function, Func::Main { .. } | Func::Aux(ContactKind::MainNo))
    }
}

/// What the whole plan shows of one tag.
#[derive(Default)]
pub struct Times<'a> {
    /// Symbols with the tag, and its main contacts with a conductor.
    pub symbols: usize,
    pub poles: usize,
    /// Symbols of more than two connections, and those with a function of their own such as a contact or a coil.
    pub large: usize,
    pub parts: usize,
    /// The names of its connections.
    pub names: BTreeSet<&'a str>,
}

struct Line {
    id: u64,
    frame: Frame,
    strokes: Vec<Stroke>,
    straight: bool,
}

/// A page with what is drawn on it.
pub struct Sheet<'a> {
    pub symbols: Vec<Option<Symbol<'a>>>,
    lines: Vec<Line>,
    conductors: Vec<Stroke>,
    /// The names that may be those of connections, by their middle.
    names: Vec<(Spot, &'a str)>,
    /// The texts that are a tag with its sign, by their middle.
    tags: Vec<(Spot, &'a str)>,
}

/// What the symbols of a device beside each other are.
pub enum Kind {
    /// All of it, with the shapes of the page that belong to it.
    Whole(Vec<u64>),
    /// Nothing is missing, but it says too little to be a macro of its own.
    Small(Vec<u64>),
    /// Something is not recognised, or stands elsewhere.
    Unclear,
}

pub struct Group {
    pub symbols: Vec<usize>,
    pub kind: Kind,
}

/// `13`, `L1`, `LI1`.
fn names_connection(s: &str) -> bool {
    let number = s.bytes().all(|b| b.is_ascii_digit());
    let word = s.starts_with(|c: char| c.is_ascii_uppercase()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) && s.bytes().any(|b| b.is_ascii_digit());
    !s.is_empty() && (number && s.len() <= 2 || word && s.len() <= 4)
}

/// The words of a text that are two spaces or more apart, `L1    L2    L3`, each with the letters before it.
fn words(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut from = 0;
    for part in s.split("  ") {
        let word = part.trim();
        if !word.is_empty() {
            let before = from + part.len() - part.trim_start().len();
            out.push((s[..before].chars().count(), word));
        }
        from += part.len() + 2;
    }
    out
}

/// A contact alone that belongs to a coil: the letters say relay, contactor or timer.
fn of_relay(tag: &str) -> bool {
    let word = letters(tag);
    word.starts_with('K') || word == "T"
}

/// An auxiliary contact alone, `13` and `14`, that belongs to a breaker: its poles stand elsewhere.
fn of_breaker(tag: &str, names: &[&str]) -> bool {
    letters(tag).starts_with(['Q', 'F']) && !names.is_empty() && names.iter().all(|n| n.parse::<u32>().is_ok_and(|n| n > 10))
}

/// One with the third, fourth or a later connection of a device that has two.
fn is_later(names: &[&str]) -> bool {
    matches!(names, [n] if n.parse::<u32>().is_ok_and(|n| (3..10).contains(&n)))
}

/// The letters of a tag.
fn letters(tag: &str) -> String {
    let own = tag.split('(').next().unwrap_or_default().rsplit(['-', '+', '=']).next().unwrap_or_default();
    let word: String = own.split('/').next().unwrap_or_default().trim_start_matches(|c: char| c.is_ascii_digit()).chars().take_while(char::is_ascii_alphabetic).collect();
    word.to_ascii_uppercase()
}

/// The symbols are all of their device, although another sheet shows it first: what stands there has two connections at
/// most, no function of its own and no name that is not here, as in an overview with one line for all conductors.
fn is_whole(own: &[&Symbol], names: &[&str], times: &Times) -> bool {
    let large = own.iter().filter(|s| s.pins.len() > 2).count();
    large > 0 && times.large == large && times.parts == 0 && names.len() >= NAMED && times.names.iter().all(|n| names.contains(n))
}

impl<'a> Sheet<'a> {
    pub fn new(prj: &Project, page: &'a Page, src: &Source) -> Sheet<'a> {
        let table = prj.symbol_table();
        let wires: Vec<(Place, Place)> = page.wires.iter().map(|w| (place(w.a), place(w.b))).collect();
        let pins: Vec<Vec<openecraft_core::geom::P>> = page.symbols.iter().map(|s| table.get(&s.sym).map(|d| (0..d.pins.len()).map(|i| d.pin_world(i, s.pos, s.rot, s.mirror)).collect()).unwrap_or_default()).collect();
        let mut at: HashMap<Place, usize> = HashMap::new();
        for own in &pins {
            for q in own.iter().map(|q| place(*q)).collect::<BTreeSet<_>>() {
                *at.entry(q).or_default() += 1;
            }
        }
        let symbols = page.symbols.iter().zip(&pins).map(|(s, pins)| {
            let def = table.get(&s.sym)?;
            let d = src.definitions.get(s.sym.strip_prefix(PREFIX)?)?;
            let wired: Vec<bool> = pins.iter().map(|q| place(*q)).map(|q| wires.iter().any(|w| w.0 == q || w.1 == q || holds(*w, q))).collect();
            let joined = pins.iter().zip(&wired).all(|(q, w)| *w || at.get(&place(*q)).is_some_and(|n| *n > 1));
            let pins: Vec<Spot> = pins.iter().map(|q| spot(*q)).collect();
            let strokes = of_symbol(d, spot(s.pos));
            Some(Symbol {
                tag: &s.tag,
                // The tag read once more is no name.
                names: (0..pins.len()).map(|i| s.pins.get(i).map(|n| n.trim()).filter(|n| !super::is_tag(n, &s.tag)).unwrap_or_default()).collect(),
                drawn: def.func,
                function: s.func(&def),
                frame: frame(pins.iter().copied().chain(strokes.iter().flatten().copied())),
                pins,
                wired,
                joined,
                bridged: !d.bridges.is_empty(),
                strokes,
                marks: marks(d),
            })
        }).collect();
        let conductors: Vec<Stroke> = page.wires.iter().map(|w| [spot(w.a), spot(w.b)]).collect();
        // The dashes of a conductor and a stroke drawn over it once more say nothing of a device.
        let conducts = |s: &[Stroke]| s.iter().all(|[a, b]| conductors.iter().any(|c| off(*a, *c) <= ON && off(*b, *c) <= ON));
        // A filled shape is a mark of the page or a watermark.
        let lines = page.graphics().shapes().iter().filter(|s| !s.fill).map(|s| {
            let strokes = of_shape(s);
            Line { id: s.id, frame: frame(strokes.iter().flatten().copied()), strokes, straight: s.kind == ShapeKind::Line }
        }).filter(|l| !l.strokes.is_empty() && !conducts(&l.strokes)).collect();
        // The middle of `count` letters of a text, `before` letters behind its start.
        let middle = |t: &TextItem, before: usize, count: usize| {
            let (at, size) = (spot(t.pos), f64::from(t.size));
            let along = 0.6 * size * (before as f64 + 0.5 * count as f64);
            let upright = (f64::from(t.angle).rem_euclid(180.0) - 90.0).abs() < 1.0;
            // The place of a text is half a letter above its baseline.
            if upright { [at[0], at[1] - along] } else { [at[0] + along, at[1]] }
        };
        let names = page.texts.iter().flat_map(|t| words(t.text.trim()).into_iter().map(move |w| (t, w))).filter(|(_, w)| names_connection(w.1)).map(|(t, (before, w))| (middle(t, before, w.len()), w)).collect();
        // `-V` stands beside `+V`, `-S` is a part without a number.
        let numbered = |s: &str| s.strip_prefix('-').is_some_and(|s| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.contains(|c: char| c.is_ascii_digit()));
        let poles: HashSet<Option<&str>> = page.texts.iter().map(|o| o.text.trim().strip_prefix('+')).collect();
        let pole = |s: &str| poles.contains(&s.strip_prefix('-'));
        let tags = page.texts.iter().map(|t| (t, t.text.trim())).filter(|(_, s)| numbered(s) && tags::whole_tag(s) && !pole(s)).map(|(t, s)| (middle(t, 0, s.chars().count()), s)).collect();
        Sheet { symbols, lines, conductors, names, tags }
    }

    fn of(&self, group: &[usize]) -> Vec<&Symbol<'a>> {
        group.iter().filter_map(|k| self.symbols[*k].as_ref()).collect()
    }

    /// The devices of the page. `times`: what the plan shows of each tag.
    pub fn devices(&self, times: &HashMap<&str, Times>) -> Vec<Group> {
        let mut by: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (k, s) in self.symbols.iter().enumerate().filter_map(|(k, s)| Some((k, s.as_ref()?))) {
            // A contact image has no conductor.
            if !s.tag.is_empty() && s.is_device() && s.wired.contains(&true) {
                by.entry(s.tag).or_default().push(k);
            }
        }
        let beside = |a: usize, b: usize| {
            let (Some(a), Some(b)) = (&self.symbols[a], &self.symbols[b]) else { return false };
            let gap = gap(a.frame, b.frame);
            gap[1] == 0.0 && gap[0] <= ROOM[0] || gap[0] == 0.0 && gap[1] <= ROOM[1]
        };
        let mut out = Vec::new();
        for mut left in by.into_values() {
            while let Some(first) = left.pop() {
                let mut group = vec![first];
                let mut k = 0;
                while k < group.len() {
                    let (near, far): (Vec<usize>, Vec<usize>) = left.iter().copied().partition(|o| beside(group[k], *o));
                    group.extend(near);
                    left = far;
                    k += 1;
                }
                group.sort_unstable();
                let kind = self.kind(&group, times);
                out.push(Group { symbols: group, kind });
            }
        }
        out.sort_by_key(|g| g.symbols[0]);
        out
    }

    fn kind(&self, group: &[usize], times: &HashMap<&str, Times>) -> Kind {
        let own = self.of(group);
        let room = around(own.iter().map(|s| s.frame));
        let (wide, high) = (room[2] - room[0], room[3] - room[1]);
        let names: Vec<&str> = own.iter().flat_map(|s| s.names.iter().copied()).filter(|n| !n.is_empty()).collect();
        let alone = own.len() == 1 && own[0].pins.len() == 2 && !own[0].is_coil();
        let none = Times::default();
        let times = times.get(own[0].tag).unwrap_or(&none);
        let here = own.iter().filter(|s| s.drawn == Func::Aux(ContactKind::MainNo)).count();
        if own.iter().any(|s| s.pins.len() < 2 || s.bridged)
            || here > 0 && times.poles > here
            || !own.iter().any(|s| s.is_lead()) && !is_whole(&own, &names, times)
            || alone && times.symbols > 1
            || own.len() > 1 && names.iter().collect::<HashSet<_>>().len() < names.len()
            || wide.max(high) < SMALL
            || wide >= SHEET[0] && high >= SHEET[1]
            || alone && (of_breaker(own[0].tag, &names) || is_later(&names))
            || self.has_unread(&own, &names)
            || self.lacks_throw(&own, &names)
            || self.says_twice(&own)
            || self.has_tag(&own)
            || self.touches(group, &own)
            || self.others_at(group, &own, room)
            || self.contacts_before(&own)
            || self.contact_beside(group, room)
        {
            return Kind::Unclear;
        }
        let Some(shapes) = self.drawn_with(group, &own, room) else { return Kind::Unclear };
        if tags::is_strip(own[0].tag) || alone && of_relay(own[0].tag) || own.iter().any(|s| !s.joined) {
            return Kind::Small(shapes);
        }
        Kind::Whole(shapes)
    }

    /// Names of connections stand inside a box at its edge where it has none: no conductor leads to them. In a box of more
    /// than two connections one beside a connection with another name is unread too; at two it may be a position.
    fn has_unread(&self, own: &[&Symbol], names: &[&str]) -> bool {
        let known = |name: &str| names.iter().any(|n| *n == name || n.rsplit(':').next() == Some(name));
        own.iter().any(|s| {
            let at_edge = |q: Spot| within([q[0], q[1], q[0], q[1]], s.frame) && !within([q[0], q[1], q[0], q[1]], grown(s.frame, -EDGE));
            let away = |q: Spot| s.pins.iter().zip(&s.names).all(|(p, n)| dist(*p, q) > AT_PIN || s.pins.len() > 2 && !n.is_empty());
            let unread = |(q, name): &&(Spot, &str)| at_edge(*q) && !known(name) && away(*q);
            self.names.iter().filter(unread).map(|n| n.1).collect::<HashSet<_>>().len() >= UNREAD
        })
    }

    /// A changeover contact with two connections: the name of the third one stands in it, `1` beside `2` and `3`.
    fn lacks_throw(&self, own: &[&Symbol], names: &[&str]) -> bool {
        let ([s], [a, b]) = (own, names) else { return false };
        let (Ok(a), Ok(b)) = (a.parse::<u32>(), b.parse::<u32>()) else { return false };
        s.pins.len() == 2
            && self.names.iter().filter(|(q, _)| within([q[0], q[1], q[0], q[1]], s.frame)).filter_map(|n| n.1.parse::<u32>().ok()).any(|c| {
                let mut all = [a, b, c];
                all.sort_unstable();
                all[0] % 10 == 1 && all[1] == all[0] + 1 && (all[2] == all[0] + 2 || all[2] == all[0] + 3)
            })
    }

    /// Two symbols whose names were not read have the same one printed at a connection: they are two devices.
    fn says_twice(&self, own: &[&Symbol]) -> bool {
        let mut said: HashMap<&str, usize> = HashMap::new();
        own.iter().enumerate().any(|(k, s)| {
            s.pins.iter().zip(&s.names).filter(|(_, n)| n.is_empty()).any(|(p, _)| {
                let near = self.names.iter().map(|(q, n)| (dist(*p, *q), *n)).filter(|n| n.0 <= AT_PIN).min_by(|a, b| a.0.total_cmp(&b.0));
                near.is_some_and(|(_, n)| *said.entry(n).or_insert(k) != k)
            })
        })
    }

    /// The tag of another device stands in a symbol: two devices were read as one.
    fn has_tag(&self, own: &[&Symbol]) -> bool {
        own.iter().any(|s| self.tags.iter().any(|(q, tag)| within([q[0], q[1], q[0], q[1]], s.frame) && !s.tag.ends_with(*tag)))
    }

    /// A line of another device ends on one of this where neither has a connection: it was not recognised.
    fn touches(&self, group: &[usize], own: &[&Symbol]) -> bool {
        self.symbols.iter().enumerate().filter(|(k, _)| !group.contains(k)).filter_map(|(_, s)| s.as_ref()).filter(|o| o.is_device() && o.wired.contains(&true)).any(|o| {
            own.iter().filter(|s| overlap(grown(s.frame, TOUCH), o.frame)).any(|s| {
                let free = |q: Spot| s.pins.iter().chain(&o.pins).all(|p| dist(*p, q) > FREE);
                let ends = |a: &[Stroke], b: &[Stroke]| a.iter().flatten().any(|q| free(*q) && b.iter().any(|t| off(*q, *t) <= ON));
                ends(&s.strokes, &o.strokes) || ends(&o.strokes, &s.strokes)
            })
        })
    }

    /// Another symbol stands in the device, a pole without a tag beside it, or more main functions of it elsewhere on the page.
    fn others_at(&self, group: &[usize], own: &[&Symbol], room: Frame) -> bool {
        let inner = grown(room, -0.3);
        self.symbols.iter().enumerate().filter(|(k, _)| !group.contains(k)).filter_map(|(_, s)| s.as_ref()).any(|s| {
            let pole = |o: &&Symbol| {
                let gap = gap(s.frame, o.frame);
                let equal = |k: usize| (s.frame[k] - o.frame[k]).abs() <= 0.6 && (s.frame[k + 2] - o.frame[k + 2]).abs() <= 0.6;
                let level = |s: &Symbol| s.pins.len() == 2 && (s.pins[0][1] - s.pins[1][1]).abs() <= 0.3;
                let beside = gap[1] == 0.0 && gap[0] <= ROOM[0] && equal(1);
                let below = level(s) && level(o) && gap[0] == 0.0 && gap[1] <= ROOM[0] && equal(0);
                (beside || below) && s.pins.len() == o.pins.len()
            };
            s.drawn != Func::Interruption && overlap(s.frame, inner)
                || s.is_device() && s.tag.is_empty() && !s.pins.is_empty() && own.iter().any(pole)
                || s.tag == own[0].tag && s.wired.contains(&true) && matches!(s.drawn, Func::Main { mirror: false } | Func::Aux(ContactKind::MainNo)) && own.iter().any(|o| !o.is_coil())
        })
    }

    /// Conductors of the same length lead from a box straight to symbols of two connections without a tag, side by side: the
    /// contacts of a breaker above its trips.
    fn contacts_before(&self, own: &[&Symbol]) -> bool {
        // A terminal is no contact, and a symbol with contacts of its own has them all.
        let blade = |s: &Symbol| s.strokes.iter().any(|[a, b]| (a[0] - b[0]).abs() > ON && (a[1] - b[1]).abs() > ON && BLADE.contains(&dist(*a, *b)));
        let poles: Vec<&Symbol> = self.symbols.iter().flatten().filter(|s| s.is_device() && s.tag.is_empty() && s.pins.len() == 2 && blade(s)).collect();
        own.iter().filter(|s| s.pins.len() > 2 && !blade(s)).any(|s| {
            let ways: Vec<(Spot, Spot)> = s.pins.iter().filter_map(|p| {
                let of = |q: Spot| poles.iter().any(|o| o.pins.iter().any(|e| dist(*e, q) <= ON));
                let far = self.conductors.iter().filter_map(|[a, b]| if dist(*a, *p) <= ON { Some(*b) } else if dist(*b, *p) <= ON { Some(*a) } else { None }).chain([*p]).find(|q| of(*q))?;
                (dist(far, *p) <= ROOM[0]).then_some((*p, far))
            }).collect();
            ways.iter().enumerate().any(|(k, (p, e))| ways[..k].iter().any(|(q, f)| {
                let beside = |a: Spot, b: Spot| (0..2).any(|k| (a[k] - b[k]).abs() <= ON && (a[1 - k] - b[1 - k]).abs() <= ROOM[0]);
                beside(*p, *q) && beside(*e, *f) && (0..2).all(|k| ((e[k] - p[k]) - (f[k] - q[k])).abs() <= ON)
            }))
        })
    }

    /// The blade of a contact beside the device, on an upright line, belongs to no symbol with a tag.
    fn contact_beside(&self, group: &[usize], room: Frame) -> bool {
        let free = self.symbols.iter().enumerate().filter(|(k, _)| !group.contains(k)).filter_map(|(_, s)| s.as_ref()).filter(|s| s.tag.is_empty()).flat_map(|s| &s.strokes);
        let near = |s: &&Stroke| overlap(frame(s.iter().copied()), grown(room, POLE + 3.0));
        let blades: Vec<&Stroke> = self.lines.iter().flat_map(|l| &l.strokes).chain(free).filter(near).filter(|[a, b]| {
            let (w, h) = ((a[0] - b[0]).abs(), (a[1] - b[1]).abs());
            let away = (a[0].min(b[0]) - room[2]).max(room[0] - a[0].max(b[0]));
            let level = a[1].max(b[1]).min(room[3]) - a[1].min(b[1]).max(room[1]);
            BLADE.contains(&w.hypot(h)) && w >= 0.8 && h > w + 0.15 && away > 0.0 && away <= POLE && level >= 0.8 * h
        }).collect();
        if blades.is_empty() {
            return false;
        }
        let drawn = self.symbols.iter().flatten().flat_map(|s| &s.strokes);
        let upright: Vec<&Stroke> = self.lines.iter().flat_map(|l| &l.strokes).chain(&self.conductors).chain(drawn).filter(near).filter(|[a, b]| (a[0] - b[0]).abs() <= 0.05 && (a[1] - b[1]).abs() >= 0.5).collect();
        blades.iter().any(|&&[a, b]| [(a, b), (b, a)].into_iter().any(|(foot, tip)| upright.iter().any(|&&[c, d]| {
            [(c, d), (d, c)].into_iter().any(|(end, far)| dist(end, foot) <= 0.2 && (far[1] - end[1]) * (tip[1] - foot[1]) < 0.0)
        })))
    }

    /// The shapes of the page that belong to the device: the linkage of its poles, its handle. `None` if they lead to
    /// something else.
    fn drawn_with(&self, group: &[usize], own: &[&Symbol], room: Frame) -> Option<Vec<u64>> {
        let wide = grown(room, REACH + 10.0);
        // A frame around the device is not its own.
        let near: Vec<&Line> = self.lines.iter().filter(|l| overlap(l.frame, wide) && !within(room, grown(l.frame, -0.5))).collect();
        let mut taken = vec![false; near.len()];
        let mut found: Vec<usize> = Vec::new();
        let mut take = |from: &[Stroke]| {
            let next: Vec<usize> = (0..near.len()).filter(|k| !taken[*k] && (meet(from, &near[*k].strokes, TOUCH) || near[*k].straight && meet(from, &near[*k].strokes, DASH))).collect();
            next.iter().for_each(|k| taken[*k] = true);
            next
        };
        for s in own {
            found.extend(take(&s.strokes));
        }
        let mut k = 0;
        while k < found.len() {
            if found.len() > LINES {
                return None;
            }
            found.extend(take(&near[found[k]].strokes));
            k += 1;
        }
        // What is drawn at the coil of a relay is the image of its contacts.
        if !found.is_empty() && of_relay(own[0].tag) && own.iter().any(|s| s.is_coil()) {
            return None;
        }
        let others: Vec<&Symbol> = self.symbols.iter().enumerate().filter(|(k, _)| !group.contains(k)).filter_map(|(_, s)| s.as_ref()).filter(|s| overlap(s.frame, wide)).collect();
        let fits = |l: &Line| {
            within(l.frame, grown(room, REACH))
                && !others.iter().any(|s| meet(&l.strokes, &s.strokes, TOUCH))
                && !meet(&l.strokes, &self.conductors, 0.1)
                && (within(l.frame, grown(room, BESIDE)) || !own.iter().flat_map(|s| &s.pins).any(|q| l.strokes.iter().any(|s| off(*q, *s) <= TOUCH)))
        };
        found.iter().all(|k| fits(near[*k])).then(|| found.iter().map(|k| near[*k].id).collect())
    }

    /// The drawing of these symbols with these shapes of the page and the conductors between them.
    pub fn look(&self, group: &[usize], shapes: &[u64], wires: Vec<Stroke>) -> Look {
        let own = self.of(group);
        let mut leads = Vec::new();
        for s in &own {
            let device = own.iter().position(|o| o.tag == s.tag).unwrap_or_default();
            let function = format!("{} {:?}", super::class(s.tag), s.drawn);
            // `11` and `21` of a box are two connections, of two contacts the same one.
            let counts = s.pins.len() < 3 || matches!(s.drawn, Func::Aux(_));
            leads.extend(s.pins.iter().zip(&s.names).map(|(q, n)| Lead { at: *q, device, function: function.clone(), name: if counts { pattern(n) } else { n.to_string() } }));
        }
        let marks = own.iter().fold([0; 2], |sum, s| [sum[0] + s.marks[0], sum[1] + s.marks[1]]);
        let more = self.lines.iter().filter(|l| shapes.contains(&l.id)).flat_map(|l| &l.strokes);
        Look::new(leads, own.iter().flat_map(|s| &s.strokes).chain(more).copied().collect(), wires, marks)
    }
}
