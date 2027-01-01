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
    }
}
