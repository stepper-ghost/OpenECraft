//! Contacts of ladder plans: two equal bars across the conductor with a gap between them, `--| |--`, one that opens with a
//! slash through it. The conductor runs right up to the bars. A capacitor and the end bars of two rails are drawn the same
//! way, so a name of a contact has to stand above or below them, or beside them where the conductor runs upright.

use super::*;

/// How far the name is from the bars.
const NAME: f64 = 6.0;
/// How much longer than from corner to corner of the gap a slash is at most.
const SLASH: f64 = 2.0;
/// Letters of devices with contacts: by IEC 81346 and older plans, and by American ones, where the number may come first.
const LETTERS: [&str; 5] = ["K", "Q", "S", "F", "B"];
const AMERICAN: [&str; 14] = ["CR", "TR", "TD", "M", "OL", "LS", "PB", "SS", "PS", "FS", "TS", "MCR", "PRS", "SW"];
const SECOND: [&str; 12] = ["KA", "KM", "KT", "KF", "QF", "QA", "QM", "SA", "SB", "SQ", "SF", "FR"];

/// Bars of a contact, the axis along which they run, and what else is part of the symbol.
struct Bars {
    pair: [usize; 2],
    more: Vec<usize>,
}

fn middle(l: Stretch) -> Point {
    [(l.0[0] + l.1[0]) / 2.0, (l.0[1] + l.1[1]) / 2.0]
}

fn hull(a: Stretch, b: Stretch) -> Rect {
    [a.0, a.1, b.0, b.1].into_iter().map(|p| [p[0], p[1], p[0], p[1]]).reduce(union).unwrap_or_default()
}

/// A slanted line through the middle of the gap from one bar to the other.
fn is_slash(l: Stretch, gap: Rect, k: usize) -> bool {
    let m = 1 - k;
    let (wide, high) = (gap[m + 2] - gap[m], gap[k + 2] - gap[k]);
    let at = middle(l);
    let run = [(l.0[m] - l.1[m]).abs(), (l.0[k] - l.1[k]).abs()];
    (0..2).all(|n| (at[n] - (gap[n] + gap[n + 2]) / 2.0).abs() <= wide / 4.0) && run[0] >= wide / 2.0 && run[1] >= high / 4.0 && dist(l.0, l.1) <= SLASH * wide.hypot(high)
}

/// The device of a name: `1CR` of `1CR-3`, `K1` of `=A+B-K1`.
fn device(s: &str) -> &str {
    let s = s.trim();
    let own = if s.starts_with(['=', '+', '-']) { s.rsplit('-').next().unwrap_or(s) } else { s.split('-').next().unwrap_or(s) };
    own.split(['/', '(', '.', ':', ' ']).next().unwrap_or(own)
}

/// The tag of a device with contacts.
fn names_contact(s: &str) -> bool {
    let own = device(s);
    let digits = |s: &str| !s.is_empty() && s.len() <= 5 && s.bytes().all(|b| b.is_ascii_digit());
    let rest = own.trim_start_matches(|c: char| c.is_ascii_digit());
    let letters = rest.trim_end_matches(|c: char| c.is_ascii_digit());
    let (before, after) = (&own[..own.len() - rest.len()], &rest[letters.len()..]);
    AMERICAN.contains(&letters) && (digits(before) || digits(after)) || digits(after) && (LETTERS.contains(&letters) || SECOND.contains(&letters))
}

/// The tag or the value of a capacitor.
fn names_capacitor(s: &str) -> bool {
    let own = device(s);
    let number = |s: &str| s.starts_with(|c: char| c.is_ascii_digit()) && s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' '));
    let tag = ["C", "CAP"].iter().filter_map(|l| own.strip_prefix(l)).any(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    let farad = s.trim().strip_suffix(['F', 'f']).and_then(|s| s.strip_suffix(['p', 'n', 'u', 'm', 'P', 'N', 'U', 'M', 'µ', 'μ']));
    tag || farad.is_some_and(number)
}

impl Sheet<'_> {
    /// Takes the contacts of two bars out of the bundles, where they are none by their leads already.
    pub(super) fn with_contacts_of_bars(&self, mut groups: Vec<Vec<usize>>) -> (Vec<Vec<usize>>, Vec<Vec<usize>>) {
        let mut out = Vec::new();
        for c in self.contacts_of_bars() {
            let whole = |g: &Vec<usize>| c.pair.iter().all(|i| g.contains(i)) && g.len() >= 3 && size(self.frame(g)) <= PLAIN_SIZE;
            if groups.iter().any(whole) {
                continue;
            }
            let own: Vec<usize> = c.pair.into_iter().chain(c.more).collect();
            groups.iter_mut().for_each(|g| g.retain(|i| !own.contains(i)));
            out.push(own);
        }
        groups.retain(|g| !g.is_empty());
        (groups, out)
    }

    fn contacts_of_bars(&self) -> Vec<Bars> {
        let path = |i: usize| &self.page.paths[i];
        let solid = |i: usize| path(i).fill.is_none() && path(i).stroke.as_ref().is_some_and(|s| s.dash.is_empty());
        let mut bars: Vec<(usize, Stretch)> = (0..self.page.paths.len()).filter(|i| solid(*i) && path(*i).role != Role::Apart).filter_map(|i| Some((i, only_line(path(i))?))).filter(|(_, l)| PLATE.contains(&dist(l.0, l.1)) && axis(*l).is_some()).collect();
        bars.sort_by_key(|b| self.z(b.0));
        let mut pairs: Vec<([(usize, Stretch); 2], usize)> = Vec::new();
        for (n, a) in bars.iter().enumerate() {
            for b in bars[n + 1..].iter().take_while(|b| self.z(b.0) <= self.z(a.0) + BOX_ORDER) {
                if let Some(k) = plates(a.1, b.1).filter(|k| path(a.0).stroke == path(b.0).stroke && self.is_named_contact(hull(a.1, b.1), *k)) {
                    pairs.push(([*a, *b], k));
                }
            }
        }
        if pairs.is_empty() {
            return Vec::new();
        }
        let lines: Vec<(usize, Stretch)> = (0..self.page.paths.len()).flat_map(|i| all_stretches(path(i)).into_iter().map(move |l| (i, l))).collect();
        let cells = Cells::new(lines.iter().map(|l| l.1));
        // One bar between two others is a part of something else.
        let once = |i: usize| pairs.iter().filter(|p| p.0.iter().any(|b| b.0 == i)).count() == 1;
        pairs.iter().filter(|p| p.0.iter().all(|b| once(b.0))).filter_map(|(pair, k)| self.contact_of_bars(*pair, *k, &lines, &cells)).collect()
    }

    /// The name of a contact stands at an end of the bars, and none of a capacitor.
    fn is_named_contact(&self, r: Rect, k: usize) -> bool {
        let m = 1 - k;
        let near = |t: Rect| {
            let away = (r[k] - t[k + 2]).max(t[k] - r[k + 2]);
            (-TOUCH..=NAME).contains(&away) && t[m] <= r[m + 2] && r[m] <= t[m + 2]
        };
        let mut found = false;
        for t in self.page.texts.iter().filter(|t| !t.hidden && t.role != Role::Apart && near(t.bounds())) {
            if names_capacitor(&t.text) {
                return false;
            }
            found |= names_contact(&t.text);
        }
        found
    }

    /// A conductor ends at the middle of one bar at least, the other one has one too or is free, and nothing else is at them
    /// or between them but a slash.
    fn contact_of_bars(&self, pair: [(usize, Stretch); 2], k: usize, lines: &[(usize, Stretch)], cells: &Cells) -> Option<Bars> {
        let m = 1 - k;
        let [(a, bar), (b, other)] = pair;
        let gap = hull(bar, other);
        // The squares of the lines are two millimetres wide.
        let around = |p: Point| (-3..=3).flat_map(move |x| (-3..=3).map(move |y| [p[0] + 1.5 * f64::from(x), p[1] + 1.5 * f64::from(y)]));
        let ids: BTreeSet<usize> = around(middle((middle(bar), middle(other)))).flat_map(|p| cells.at(p)).collect();
        let near: Vec<(usize, Stretch)> = ids.into_iter().map(|i| lines[i]).filter(|l| l.0 != a && l.0 != b && dist(l.1 .0, l.1 .1) > SKEW).collect();
        let (slashes, near): (Vec<_>, Vec<_>) = near.into_iter().partition(|(i, l)| axis(*l).is_none() && only_line(&self.page.paths[*i]).is_some() && is_slash(*l, gap, k));
        if slashes.len() > 1 {
            return None;
        }
        // Between them.
        let inner = [(gap[0] + TOUCH), gap[1] + TOUCH, gap[2] - TOUCH, gap[3] - TOUCH];
        let text = |r: Rect| holds(inner, [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0], 0.0);
        if near.iter().any(|(_, l)| overlaps(hull(*l, *l), inner)) || self.page.texts.iter().any(|t| !t.hidden && text(t.bounds())) {
            return None;
        }
        let mut more: Vec<usize> = slashes.iter().map(|s| s.0).collect();
        let mut led = 0;
        for (own, across) in [(bar, other), (other, bar)] {
            let root = middle(own);
            let away = (own.0[m] - across.0[m]).signum();
            let at: Vec<&(usize, Stretch)> = near.iter().filter(|(_, l)| between(own.0, own.1, l.0, l.1) <= TOUCH).collect();
            match at[..] {
                [] => {
                    // Nothing goes on from the free one, as the next cell of a battery.
                    let mut far = root;
                    far[m] += away * (gap[m + 2] - gap[m]);
                    if near.iter().any(|(_, l)| between(root, far, l.0, l.1) <= TOUCH) {
                        return None;
                    }
                }
                [(i, l)] => {
                    let leads = |(p, q): Stretch| dist(p, root) <= TOUCH && (q[m] - p[m]) * away > TOUCH;
                    if axis(*l) != Some(m) || !(leads(*l) || leads((l.1, l.0))) {
                        return None;
                    }
                    let path = &self.page.paths[*i];
                    if !could_be_wire(path, self.widths) {
                        // The leg of the symbol in its own line width.
                        only_line(path).filter(|l| dist(l.0, l.1) <= *LEG.end() && path.fill.is_none())?;
                        more.push(*i);
                    }
                    led += 1;
                }
                _ => return None,
            }
        }
        (led > 0).then_some(Bars { pair: [a, b], more })
    }
}

fn overlaps(a: Rect, b: Rect) -> bool {
    (0..2).all(|k| a[k] < b[k + 2] && b[k] < a[k + 2])
}

/// The bars of a symbol that is nothing but two of them, its legs and a slash.
fn bars_of(page: &Page, paths: &[usize]) -> Option<([Stretch; 2], usize)> {
    let lines: Vec<Stretch> = paths.iter().map(|i| only_line(&page.paths[*i]).filter(|_| page.paths[*i].fill.is_none())).collect::<Option<_>>()?;
    let pairs = lines.iter().enumerate().flat_map(|(n, a)| lines[n + 1..].iter().filter_map(move |b| Some(([*a, *b], plates(*a, *b)?))));
    let mut fits = pairs.filter(|([a, b], k)| {
        let on_axis = |l: &Stretch| axis(*l) == Some(1 - k) && dist(l.0, middle(*a)).min(dist(l.1, middle(*a))).min(dist(l.0, middle(*b))).min(dist(l.1, middle(*b))) <= TOUCH;
        lines.iter().filter(|l| *l != a && *l != b).all(|l| on_axis(l) || is_slash(*l, hull(*a, *b), *k))
    });
    fits.next().filter(|_| fits.next().is_none())
}

/// Whether the symbol is a contact of two bars, and if so whether it opens.
pub fn opens(page: &Page, g: &Group) -> Option<bool> {
    let ([a, b], k) = bars_of(page, &g.paths).filter(|_| g.pins.len() == 2)?;
    let gap = hull(a, b);
    // The slash may be drawn apart from the bars.
    let slants = page.paths.iter().filter_map(only_line).filter(|l| axis(*l).is_none() && between(l.0, l.1, middle(a), middle(b)) <= TOUCH);
    let all: Vec<bool> = slants.map(|l| is_slash(l, gap, k)).collect();
    match all[..] {
        [] => Some(false),
        [true] => Some(true),
        _ => None,
    }
}

/// The connection at the free bar of a contact that has a conductor at the other one only.
pub(super) fn open_side(page: &Page, g: &Group) -> Option<Point> {
    let [pin] = &g.pins[..] else { return None };
    let ([a, b], _) = bars_of(page, &g.paths)?;
    let (one, other) = (middle(a), middle(b));
    if dist(pin.at, one) <= REACH {
        Some(other)
    } else {
        (dist(pin.at, other) <= REACH).then_some(one)
    }
}

#[cfg(test)]
mod tests;
