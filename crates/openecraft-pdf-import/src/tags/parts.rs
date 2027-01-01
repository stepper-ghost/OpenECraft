//! Evidence for the ownership of a device label when the drawing splits it across parts.

use super::{between, from_frame, level, Drawing, Page, Segment, Sheet, Side, Style, Tagged, Text};
use std::collections::{BTreeMap, BTreeSet};

/// A main contact may be drawn as a separate blade and seat for each pole.
/// Follow a single drawing operation in print order: the contact paths, the
/// terminal numbers and phases, the designation and its sheet reference.
/// Only a full set of line and load pairs can establish a common device.
fn contacts(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    let texts: BTreeMap<_, _> = page.texts.iter().map(|t| (t.z, t)).collect();
    let mut paths = BTreeMap::new();
    for &g in groups {
        for &p in &d.groups[g].paths {
            paths.insert(page.paths[p].z, g);
        }
    }
    let mut found = Vec::new();
    for &t in texts.values().filter(|t| level(t) && crate::kinds::is_device(t.text.trim())) {
        let Some(reference) = texts.get(&(t.z + 1)) else { continue };
        let Some(code) = reference.text.trim().strip_prefix('(').and_then(|s| s.strip_suffix(')')) else { continue };
        let Some((number, field)) = code.split_once('-') else { continue };
        if number.parse::<usize>().is_err() || !crate::kinds::is_device(field) || between(t.bounds(), reference.bounds()) > t.size {
            continue;
        }
        let Some(b) = sheet.blocks.iter().find(|b| b.frame == t.bounds() && b.text.strip_prefix('-') == Some(t.text.trim())) else { continue };
        if let Some(parts) = poles(page, d, &paths, &texts, t) {
            found.push((parts, b));
        }
    }
    // A provisional tag on a neighbour may be displaced only if that exact
    // text has a proved owner of its own.
    for (parts, b) in &found {
        let conflict = |t: &Tagged| !t.tag.is_empty() && t.tag != sheet.whole(&b.text)
            && !found.iter().any(|(_, other)| t.block.is_some_and(|p| p.0 == other.frame));
        if parts.iter().any(|g| out.get(g).is_some_and(conflict)) {
            continue;
        }
        for &g in parts {
            let t = out.entry(g).or_default();
            t.tag = sheet.whole(&b.text);
            t.block = Some((b.frame, Side::Own));
        }
    }
}

fn poles(page: &Page, d: &Drawing, paths: &BTreeMap<usize, usize>, texts: &BTreeMap<usize, &Text>, tag: &Text) -> Option<BTreeSet<usize>> {
    let mut z = tag.z;
    let mut pins = BTreeMap::new();
    let mut parts = BTreeSet::new();
    while z > 0 {
        if let Some(t) = texts.get(&(z - 1)) {
            let name = t.text.trim();
            if name.trim_start_matches(['L', 'T']).parse::<u8>().is_err() {
                break;
            }
            if pins.insert(name, t.bounds()).is_some() {
                return None;
            }
        } else if let Some(&g) = paths.get(&(z - 1)) {
            // Once the preceding terminal captions start, earlier drawing
            // operations belong to the previous device.
            if !parts.is_empty() && !paths.contains_key(&z) {
                break;
            }
            parts.insert(g);
        } else {
            break;
        }
        z -= 1;
    }
    let count = parts.iter().map(|g| d.groups[*g].pins.len()).sum::<usize>();
    if parts.len() < 2 || !(4..=8).contains(&count) || !count.is_multiple_of(2) || pins.len() != 2 * count {
        return None;
    }
    let mut blades = 0;
    for &g in &parts {
        for p in d.groups[g].paths.iter().map(|k| &page.paths[*k]) {
            if !(z..tag.z).contains(&p.z) {
                return None;
            }
            blades += p.segments.iter().filter(|s| matches!(s, Segment::Line(a,b) if (a[0]-b[0]).abs() > 0.5 && (a[1]-b[1]).abs() > 0.5)).count();
        }
    }
    if blades != count / 2 {
        return None;
    }
    let frame = parts.iter().map(|g| d.groups[*g].frame).reduce(crate::page::union)?;
    if between(frame, tag.bounds()) > (frame[2]-frame[0]).max(frame[3]-frame[1]) {
        return None;
    }
    let ends: Vec<_> = parts.iter().flat_map(|g| d.groups[*g].pins.iter().map(|p| p.at)).collect();
    let mut used = BTreeSet::new();
    for i in 1..=count {
        let side = if i % 2 == 1 { 'L' } else { 'T' };
        let phase = format!("{side}{}", i.div_ceil(2));
        let a = *pins.get(i.to_string().as_str())?;
        let b = *pins.get(phase.as_str())?;
        let distance = |j: usize| from_frame(ends[j], a).max(from_frame(ends[j], b));
        let j = (0..count).min_by(|a, b| distance(*a).total_cmp(&distance(*b)))?;
        let gap = distance(j);
        if gap > 3.0 || (0..count).any(|k| k != j && distance(k) < gap + super::CLEARLY) || !used.insert(j) {
            return None;
        }
    }
    Some(parts)
}

pub(super) fn assign(page: &Page, d: &Drawing, groups: &[usize], style: Style, sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    if style == Style::Bare {
        contacts(page, d, groups, sheet, out);
        windings(page, d, groups, sheet, out);
    } else if style == Style::Signed {
        boxed(page, d, groups, out);
        ports(page, d, groups, sheet, out);
        motors(page, d, groups, sheet, out);
    }
}

/// The two windings are sometimes separate symbols. A heavy core between
/// facing rows of arcs identifies the other winding of a tagged transformer.
fn windings(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    let coils: Vec<_> = groups.iter().copied().filter(|g| {
        let group = &d.groups[*g];
        group.pins.len() == 2 && group.paths.iter().flat_map(|k| &page.paths[*k].segments)
            .filter(|s| matches!(s, Segment::Arc { .. } | Segment::Bezier(_))).count() >= 3
    }).collect();
    for b in &sheet.blocks {
        let name = b.text.trim_start_matches('-');
        if !name.starts_with('T') || !crate::kinds::is_device(name) {
            continue;
        }
        let mut pairs = coils.iter().flat_map(|&g| coils.iter().map(move |&o| (g, o))).filter(|&(g, o)| {
            g < o && between(d.groups[g].frame, b.frame) <= super::DEVICE_SIDE && shared_core(page, d, g, o, b.frame)
        });
        let (Some((g, o)), None) = (pairs.next(), pairs.next()) else { continue };
        let whole = crate::page::union(d.groups[g].frame, d.groups[o].frame);
        let tag = sheet.whole(&b.text);
        if sheet.blocks.iter().any(|other| other.frame != b.frame && between(whole, other.frame) <= between(whole, b.frame) + super::CLEARLY)
            || out.iter().any(|(i, t)| {
                if *i == g || *i == o { !t.number.is_empty() || !t.tag.is_empty() && t.tag != tag }
                else { t.block.is_some_and(|p| p.0 == b.frame) }
            }) {
            continue;
        }
        for i in [g, o] {
            let t = out.entry(i).or_default();
            t.tag = tag.clone();
            t.block = Some((b.frame, Side::Own));
        }
    }
}

fn shared_core(page: &Page, d: &Drawing, g: usize, o: usize, label: super::Rect) -> bool {
    let (a, b) = (&d.groups[g], &d.groups[o]);
    let (upper, lower) = if a.frame[1] < b.frame[1] { (a, b) } else { (b, a) };
    let (u, l) = (upper.frame, lower.frame);
    let width = u[2] - u[0];
    let gap = l[1] - u[3];
    let y = (u[3] + l[1]) / 2.0;
    if !(0.0..width / 2.0).contains(&gap) || (super::middle(label)[1] - y).abs() > label[3] - label[1]
        || !(label[2] < u[0] || label[0] > u[2]) || (u[0] - l[0]).abs().max((u[2] - l[2]).abs()) > super::CLEARLY {
        return false;
    }
    let pen = [upper, lower].iter().flat_map(|g| &g.paths).filter_map(|k| page.paths[*k].stroke.as_ref()).map(|s| s.width).fold(0.0, f64::max);
    page.paths.iter().any(|p| {
        let Some(s) = &p.stroke else { return false };
        let [Segment::Line(a, b)] = p.segments[..] else { return false };
        s.dash.is_empty() && s.width >= 2.0 * pen && s.width < gap && (a[1] - b[1]).abs() < 0.1
            && (a[1] - y).abs() < gap / 4.0 && (a[0].min(b[0]) - u[0]).abs() < width / 8.0 && (a[0].max(b[0]) - u[2]).abs() < width / 8.0
    })
}

/// A terminal near the foot of the drawing can lie inside the title band.
/// Its two-line label is local if the same pair is printed in the circuit.
/// An independent occurrence of the function still counts for the sheet.
pub(super) fn local_function(page: &Page, head: &Text) -> bool {
    let below = |t: &Text| page.texts.iter().find(|u| {
        let dy = u.at[1] - t.at[1];
        u.z == t.z + 1 && level(u) && u.text.trim().starts_with('-') && super::is_strip(u.text.trim())
            && (u.size - t.size).abs() <= 0.1 && (0.8..=super::LINE_GAP).contains(&(dy / t.size))
            && ((u.at[0] - t.at[0]).abs() <= super::REFERENCE_EVEN || (u.end()[0] - t.end()[0]).abs() <= super::REFERENCE_EVEN)
    });
    let Some(tag) = below(head) else { return false };
    page.texts.iter().any(|other| {
        other.at[1] < page.height - super::TITLE_BLOCK && level(other) && other.text.trim() == head.text.trim()
            && below(other).is_some_and(|t| t.text.trim() == tag.text.trim() && (t.size - tag.size).abs() <= 0.1)
    })
}

/// A box can extend into the band normally reserved for the title block.
/// Accept a repeated two-line designation only inside the actual outline.
/// When adjacent boxes form a single symbol they must all say the same thing.
fn boxed(page: &Page, d: &Drawing, groups: &[usize], out: &mut BTreeMap<usize, Tagged>) {
    let edge = page.height - super::TITLE_BLOCK;
    let labels: Vec<_> = page.texts.iter().filter(|t| level(t) && t.at[1] >= edge && t.text.trim().starts_with('-') && super::whole_tag(t.text.trim())).collect();
    if labels.is_empty() {
        return;
    }
    for &g in groups {
        let group = &d.groups[g];
        if group.frame[1] >= edge || group.frame[3] < edge || out.get(&g).is_some_and(|t| !t.tag.is_empty() || !t.number.is_empty()) {
            continue;
        }
        let frames: Vec<_> = group.paths.iter().filter_map(|k| {
            let p = &page.paths[*k];
            if let [Segment::Rect(..)] = p.segments[..] { p.bounds() } else { crate::wires::rectangle(p) }
        }).collect();
        let label = |r: &super::Rect| {
            let mut inside = labels.iter().filter(|t| super::within(t.bounds(), *r, 0.0));
            let t = inside.next()?;
            if inside.next().is_some() {
                return None;
            }
            let head = page.texts.iter().find(|h| h.z + 1 == t.z && super::signed(h.text.trim(), '=') && level(h))?;
            let frame = crate::page::union(head.bounds(), t.bounds());
            let dy = t.at[1] - head.at[1];
            if !super::within(frame, *r, 0.0) || !(0.8..=super::LINE_GAP).contains(&(dy / t.size))
                || (super::middle(t.bounds())[0] - super::middle(head.bounds())[0]).abs() > super::CLEARLY {
                return None;
            }
            let name = format!("{}{}", head.text.trim(), t.text.trim());
            // The head and the device can be centred even if their widths
            // differ too much to line up at either edge.
            let repeated = page.texts.iter().any(|u| {
                u.at[1] < edge && level(u) && u.text.trim() == t.text.trim() && (u.size - t.size).abs() <= 0.1
                    && page.texts.iter().any(|h| h.z + 1 == u.z && level(h) && h.text.trim() == head.text.trim()
                        && (super::middle(h.bounds())[0] - super::middle(u.bounds())[0]).abs() <= super::CLEARLY
                        && (u.at[1] - h.at[1] - dy).abs() <= super::CLEARLY)
            });
            repeated.then_some((name, frame))
        };
        let Some((tag, frame)) = frames.first().and_then(label) else { continue };
        if frames.iter().skip(1).all(|r| label(r).is_some_and(|other| other.0 == tag)) {
            let t = out.entry(g).or_default();
            t.tag = tag;
            t.block = Some((frame, Side::Own));
        }
    }
}

/// A label beside a broken outline may name a group of devices. Require
/// its full designation again as the prefix of a connector at the edge.
/// The half circles straddle that exact edge and precede the label in print.
fn ports(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    for p in &page.paths {
        if p.stroke.as_ref().is_none_or(|s| s.dash.is_empty()) {
            continue;
        }
        let Some(r) = crate::wires::rectangle(p).or_else(|| if matches!(p.segments.as_slice(), [Segment::Rect(..)]) { p.bounds() } else { None }) else { continue };
        let mut heads = sheet.blocks.iter().filter(|b| {
            let y = super::middle(b.frame)[1];
            b.text.starts_with('=') && (r[1]..=r[3]).contains(&y) && (b.frame[2] <= r[0] || b.frame[0] >= r[2])
                && between(b.frame, r) <= super::DEVICE_SIDE
        });
        let (Some(b), None) = (heads.next(), heads.next()) else { continue };
        let Some((function, device)) = b.text.split_once('-') else { continue };
        let Some(title) = page.texts.iter().find(|t| t.text.trim().strip_prefix('-') == Some(device) && super::within(t.bounds(), b.frame, 0.0)) else { continue };
        let mut members = Vec::new();
        for &g in groups {
            let part = &d.groups[g];
            if part.pins.len() != 1 || !super::within(part.frame, r, super::THROUGH_SIZE) {
                continue;
            }
            let on_edge = |c: super::Point| (0..2).any(|i| (c[i] - r[i]).abs().min((c[i] - r[i+2]).abs()) < super::BOX_TOUCH);
            let paths = || part.paths.iter().map(|k| &page.paths[*k]);
            if paths().all(|q| q.z > p.z && q.z < title.z)
                && paths().flat_map(|q| &q.segments).any(|s| matches!(s, Segment::Arc { c, .. } if on_edge(*c))) {
                members.push(g);
            }
        }
        if members.is_empty() || members.iter().any(|g| out.get(g).is_some_and(|t| !t.tag.is_empty() || !t.number.is_empty())) {
            continue;
        }
        let mut plugs = page.texts.iter().filter(|t| {
            level(t) && t.z > title.z && t.text.trim().starts_with('-') && t.text.trim()[1..].contains("-X")
                && members.iter().any(|g| between(t.bounds(), d.groups[*g].frame) <= super::DEVICE_SIDE)
        });
        let (Some(plug), None) = (plugs.next(), plugs.next()) else { continue };
        let Some(suffix) = plug.text.trim().strip_prefix(&format!("-{device}-")) else { continue };
        if !super::is_connector(suffix) || !page.texts.iter().any(|h| h.z + 1 == plug.z && h.text.trim() == function
            && level(h) && (h.at[0] - plug.at[0]).abs() <= super::REFERENCE_EVEN && (0.8..=super::LINE_GAP).contains(&((plug.at[1]-h.at[1]) / h.size))) {
            continue;
        }
        for g in members {
            let t = out.entry(g).or_default();
            t.tag = sheet.whole(&b.text);
            t.block = Some((b.frame, Side::Own));
        }
    }
}

/// A location and a motor designation can stand beyond the ordinary
/// reach of a tag. The M inside the circle and the print order must agree.
/// Do not extend the search past another device or another designation.
fn motors(page: &Page, d: &Drawing, groups: &[usize], sheet: &Sheet, out: &mut BTreeMap<usize, Tagged>) {
    for b in &sheet.blocks {
        let Some((place, name)) = b.text.split_once('-') else { continue };
        if !super::is_place(place) || !name.starts_with('M') || !crate::kinds::is_device(name) {
            continue;
        }
        let Some(head) = page.texts.iter().find(|t| t.text.trim() == place && super::within(t.bounds(), b.frame, 0.0)) else { continue };
        if !page.texts.iter().any(|t| t.z == head.z + 1 && t.text.trim().strip_prefix('-') == Some(name) && super::within(t.bounds(), b.frame, 0.0)) {
            continue;
        }
        let mut candidates = groups.iter().copied().filter(|g| {
            let group = &d.groups[*g];
            group.paths.iter().any(|k| {
                let p = &page.paths[*k];
                let [Segment::Circle { c, r }] = p.segments[..] else { return false };
                let distance = between(group.frame, b.frame);
                distance > 0.0 && distance <= 2.0 * r && (super::middle(b.frame)[1] - c[1]).abs() <= r / 2.0
                    && page.texts.iter().any(|u| u.text.trim() == "M" && u.z == p.z + 1 && u.z < head.z && super::dist(super::middle(u.bounds()), c) < r / 3.0)
            })
        });
        let (Some(g), None) = (candidates.next(), candidates.next()) else { continue };
        let group = &d.groups[g];
        let field = crate::page::union(group.frame, b.frame);
        let rival = |o: &usize| *o != g && !super::within(d.groups[*o].frame, group.frame, super::THROUGH_SIZE)
            && between(d.groups[*o].frame, field) <= super::CLEARLY;
        if groups.iter().any(rival) || sheet.blocks.iter().any(|u| u.frame != b.frame && between(u.frame, field) <= super::CLEARLY)
            || out.values().any(|t| t.block.is_some_and(|p| p.0 == b.frame)) {
            continue;
        }
        let t = out.entry(g).or_default();
        if t.tag.is_empty() && t.number.is_empty() {
            t.tag = sheet.whole(&b.text);
            t.block = Some((b.frame, Side::Own));
        }
    }
}
