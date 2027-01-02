//! The five line weights that computed pages are drawn in, each used for one kind of line on every one of them, and the weight of the lines of
//! symbols on a drawing. What has a weight of its own (a frame, a wire type, a table) says it there.
//!
//! Read them once for a page with [`LineWeights::of`].

use ecad_model::Document;
use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Level, ProjectSource};

use super::line_weight;

/// How heavy a line of a computed page is, beside the others on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stroke {
    /// Rails, trunking, dimensions and hatches of a layout, hidden lines of a background drawing, rules of the test results.
    Fine,
    /// Strip drawings, faces of a layout, the triangle of a revision cloud, frames in the test results.
    Thin,
    /// Devices of a layout, visible lines of a background drawing.
    Medium,
    /// Lines of a graph.
    Thick,
    /// The bridge in a terminal, a failed result.
    Heavy,
}

const fn entry(key: &'static str, label: &'static str) -> Entry {
    Entry {
        key,
        label,
        group: "Line weights",
        kind: super::LINE_WEIGHT,
        slot: Slot::new(&super::data::DATA),
        levels: &[Level::Standard, Level::Project],
        project: ProjectSource::Property,
    }
}

static FINE: Entry = entry("page.line.fine", "Fine lines");
pub static THIN: Entry = entry("page.line.thin", "Thin lines");
static MEDIUM: Entry = entry("page.line.medium", "Medium lines");
static THICK: Entry = entry("page.line.thick", "Thick lines");
static HEAVY: Entry = entry("page.line.heavy", "Heavy lines");
/// The lines of the symbols on a drawing, and of nothing else: wires, clouds and lines drawn by hand have weights of their own.
static SYMBOL: Entry = entry("page.line.symbol", "Symbol lines");

/// The weight of the lines of symbols in `doc`, in hundredths of a millimetre.
pub fn symbol_lines(doc: &Document) -> u16 {
    line_weight(doc, &SYMBOL)
}

/// Every entry of this file.
pub static ENTRIES: &[&Entry] = &[&FINE, &THIN, &MEDIUM, &THICK, &HEAVY, &SYMBOL];

/// The weights of the lines of a project's computed pages, in hundredths of a millimetre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineWeights {
    pub fine: u16,
    pub thin: u16,
    pub medium: u16,
    pub thick: u16,
    pub heavy: u16,
}

impl LineWeights {
    pub fn of(doc: &Document) -> LineWeights {
        let w = |e| line_weight(doc, e);
        LineWeights { fine: w(&FINE), thin: w(&THIN), medium: w(&MEDIUM), thick: w(&THICK), heavy: w(&HEAVY) }
    }

    /// The weight of `stroke`.
    pub fn get(&self, stroke: Stroke) -> u16 {
        match stroke {
            Stroke::Fine => self.fine,
            Stroke::Thin => self.thin,
            Stroke::Medium => self.medium,
            Stroke::Thick => self.thick,
            Stroke::Heavy => self.heavy,
        }
    }
}
