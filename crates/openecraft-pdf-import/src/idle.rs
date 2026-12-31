//! Ends of lines at a symbol that are no connection of it.

use crate::page::Page;
use crate::symbols::Drawing;
use crate::tags;

/// The frame of the sheet, drawn in one path, is no symbol, whatever line of the form or conductor ends at it.
pub fn leave_sheet_frame(page: &Page, d: &mut Drawing) {
    for g in d.groups.iter_mut().filter(|g| g.paths.len() == 1 && tags::frames_sheet(page, g.frame)) {
        g.pins.clear();
    }
}

#[cfg(test)]
mod tests;
