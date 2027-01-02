//! Schematics printed to PDF, read back into projects.

pub mod assemblies;
mod bare;
mod changeover;
pub mod color;
mod columns;
mod contacts;
pub mod content;
mod crowded;
pub mod document;
pub mod font;
pub mod forms;
mod functions;
pub mod graphics;
mod hidden;
mod hints;
mod idle;
mod in_line;
mod joints;
pub mod kinds;
pub mod labels;
pub mod layers;
mod linkages;
mod listed;
mod modules;
mod nearest;
mod nested;
mod notes;
pub mod objects;
mod other_widths;
pub mod page;
pub mod picture;
mod places;
pub mod plan;
mod plants;
pub mod questions;
mod readings;
pub mod references;
mod rows;
mod ruled;
mod sides;
mod slashes;
pub mod source;
mod spare;
mod strokes;
pub mod symbols;
pub mod tags;
pub mod terminals;
pub mod titles;
mod upright;
pub mod wires;
mod words;

use openecraft_import::model::Source;


/// Reads a PDF file into a project. `name`: that of the project.
pub fn read(bytes: &[u8], name: &str) -> Result<Source, String> {
    Ok(source::source(&document::read(bytes)?, name))
}
