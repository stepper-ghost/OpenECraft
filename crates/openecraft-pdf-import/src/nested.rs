//! Devices in the box of another device: `-S1` in the box of `-S20` is `-S20-S1` where the plan writes that name elsewhere.

use crate::page::{Document, Rect};
use crate::plants::Shown;
use crate::tags::{closed_boxes, DeviceBox};
use std::collections::{BTreeMap, BTreeSet};

/// How far a contact of a plug in the side of a box stands out of it at most, as the half of the socket does.
const OUT: f64 = 3.0;

/// `=S1+P1-K1` → `=S1`, `+P1`, `-K1`.
fn parts(tag: &str) -> Option<[&str; 3]> {
    let (plant, device) = tag.split_at(tag.find('-')?);
    let (function, place) = plant.split_at(plant.find('+').unwrap_or(plant.len()));
    Some([function, place, device])
}

/// The names of devices in devices a plan writes, `-S20-S1`, each with its plant and place.
fn written(doc: &Document) -> BTreeMap<&str, BTreeSet<[&str; 2]>> {
    let mut out: BTreeMap<&str, BTreeSet<[&str; 2]>> = BTreeMap::new();
    for t in doc.pages.iter().flat_map(|p| &p.texts) {
        let text = t.text.trim();
        let Some([function, place, device]) = parts(text.split_once(':').map_or(text, |p| p.0)) else { continue };
        if device.matches('-').count() > 1 && (function.is_empty() || function.starts_with('=')) && device.split('-').skip(1).all(crate::tags::word) {
            out.entry(device).or_default().insert([function, place]);
        }
    }
    out
}

/// Gives the devices in the boxes of other devices their whole names.
pub fn assign(doc: &Document, pages: &mut [Shown]) {
    let written = written(doc);
    if written.is_empty() {
        return;
    }
    let holds = |f: Rect, r: Rect| f[0] <= r[0] && f[1] <= r[1] && r[2] <= f[2] && r[3] <= f[3];
    // In the box, or across one side of it.
    let in_side = |f: Rect, r: Rect| {
        let out = [f[0] - r[0], f[1] - r[1], r[2] - f[2], r[3] - f[3]];
        out.iter().filter(|o| **o > 0.0).count() <= 1 && (0..4).all(|k| out[k] <= OUT && out[k] < r[2 + k % 2] - r[k % 2])
    };
    for (page, shown) in doc.pages.iter().zip(pages) {
        let Some((d, tags)) = shown else { continue };
        let boxes: Vec<(DeviceBox, &str)> = closed_boxes(page);
        for (g, t) in tags.iter_mut() {
            let (Some((at, _)), Some([function, place, device])) = (t.block, parts(&t.tag)) else { continue };
            // Only a tag written alone: all before it is of the sheet.
            let alone = page.texts.iter().any(|x| x.bounds() == at && x.text.trim() == device);
            let around: BTreeSet<&str> = boxes.iter().filter(|(b, _)| holds(b.frame, at) && in_side(b.frame, d.groups[*g].frame)).map(|b| b.1).filter(|o| *o != device).collect();
            let (true, 1, Some(outer)) = (alone, around.len(), around.first()) else { continue };
            let name = format!("{outer}{device}");
            let same = |[f, p]: &[&str; 2]| (*f == function || f.is_empty() && without_plant(&written, &name)) && (p.is_empty() || *p == place);
            if written.get(name.as_str()).is_some_and(|w| w.iter().any(same)) {
                t.tag = format!("{function}{place}{name}");
            }
        }
    }
}

/// The name is nowhere written with a plant.
fn without_plant(written: &BTreeMap<&str, BTreeSet<[&str; 2]>>, name: &str) -> bool {
    written.get(name).is_some_and(|w| w.iter().all(|p| p[0].is_empty()))
}

#[cfg(test)]
mod tests;
