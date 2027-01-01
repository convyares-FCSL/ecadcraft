//! The generated cover: a heading, the customer
//! and site, typed notes, a wire-colour legend, a symbol legend of only the symbols used, the last
//! revisions and the structure tags, above the page's own title block.
//!
//! # Semantics
//! - Every block but the notes is derived. Notes are the project property [`NOTES_KEY`]: lines,
//!   each a note, numbered when drawn; at most [`MAX_NOTES`] of [`MAX_NOTE_CHARS`] characters (a
//!   hostile file's excess is cut and reported by Checks).
//! - Each block has a registry toggle (`front.cover.*`, standard and project), and its place in the order of the blocks
//!   ([`order::Order`]). A block that is off keeps its place empty beside the others on its line; a line with none on takes no height,
//!   and the symbol legend takes the height freed.
//! - Distances are millimetres on A3 and scale with the drawing area's width.
//! - On screen only, each derived block has a dashed outline with its source caption, and the
//!   notes block its own; they are drawn on a layer that does not print.

pub mod order;

use std::collections::BTreeSet;

use ecad_model::document::effect::Effect;
use ecad_model::geometry::colour::ColourTable;
use ecad_model::{DefinitionId, Document};

use crate::CmdError;
use crate::checks::Sentence;
use crate::defaults::pages as look;
use crate::language::{Language, Prints};
use crate::pages::frames::FrameInput;
use crate::styles::wire::WireDraws;
use ecad_model::look::TextKind;

/// The project property holding the cover's notes, and its bounds: at most
/// [`MAX_NOTES`] of [`MAX_NOTE_CHARS`] characters.
pub const NOTES_KEY: &str = "cover.notes";
pub const MAX_NOTES: usize = 40;
pub const MAX_NOTE_CHARS: usize = 400;
pub const NOTES_TOO_LONG: &str = "The cover takes up to 40 notes of 400 characters.";
/// The A3 drawing area's width the layout is measured on.
const A3_W: f64 = 390.0;
/// A block's title band, and the space under a legend cell, millimetres on A3.
const HEAD_MM: f64 = 16.0;
const CELL_GAP_MM: f64 = 4.0;
/// The space above and below the logo.
const LOGO_GAP_MM: f64 = 5.0;
/// Most legend columns; the cells spread evenly over the rows they need (8 cells: two rows of 4),
/// so no row is left half empty.
const LEGEND_COLUMNS: usize = 5;

/// The cover's notes as stored, cut to the bounds: (notes, whether anything was cut).
pub fn notes(doc: &Document) -> (Vec<String>, bool) {
    let Some(text) = crate::pages::frames::project_text(doc, NOTES_KEY) else { return (Vec::new(), false) };
    let mut cut = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if out.len() == MAX_NOTES {
            cut = true;
            break;
        }
        let n = line.chars().count();
        cut |= n > MAX_NOTE_CHARS;
        out.push(line.chars().take(MAX_NOTE_CHARS).filter(|c| !c.is_control()).collect());
    }
    (out, cut)
}

/// Whether `text` may be written as the cover's notes.
///
/// # Errors
/// [`NOTES_TOO_LONG`] past the bounds.
pub fn check_notes(text: &str) -> Result<(), CmdError> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.len() > MAX_NOTES || lines.iter().any(|l| l.chars().count() > MAX_NOTE_CHARS) {
        return Err(CmdError::refused(NOTES_TOO_LONG));
    }
    Ok(())
}

/// The project properties holding the person's rows of the wire-colour legend and the symbol
/// legend: one row per line, `<key>\t<shown 1|0>\t<label>`.
pub const WIRE_ROWS_KEY: &str = "cover.wire_colours";
pub const LEGEND_ROWS_KEY: &str = "cover.symbol_legend";
/// Most rows, and most characters of a label.
pub const MAX_ROWS: usize = 64;
pub const MAX_LABEL_CHARS: usize = 64;
/// The refusal for rows past the bounds.
pub(crate) const ROWS_TOO_LONG: &str = "A cover table takes up to 64 rows with labels of 64 characters.";
/// Most characters of a row key (a definition ID, a mark word, a colour and cross-section).
const MAX_KEY_CHARS: usize = 64;

/// One row the person set: its key, whether it is shown, and its label (empty: the generated).
#[derive(Debug, Clone, PartialEq)]
pub struct RowOverride {
    pub key: String,
    pub shown: bool,
    pub label: String,
}

/// A generated row as the editor shows it: its key, its generated words, the label drawn, and
/// whether it is shown.
#[derive(Debug, Clone, PartialEq)]
pub struct EditedRow {
    pub key: String,
    pub generated: String,
    pub label: String,
    pub shown: bool,
}

/// Read stored rows, within the bounds: malformed lines and the excess are left out.
pub(crate) fn parse_overrides(text: &str) -> Vec<RowOverride> {
    text.lines()
        .filter_map(|l| {
            let mut parts = l.splitn(3, '\t');
            let key = parts.next()?.trim();
            let shown = parts.next().map(str::trim) != Some("0");
            let label: String = parts.next().unwrap_or_default().trim().chars().take(MAX_LABEL_CHARS).filter(|c| !c.is_control()).collect();
            (!key.is_empty() && key.chars().count() <= MAX_KEY_CHARS).then(|| RowOverride { key: key.to_string(), shown, label })
        })
        .take(MAX_ROWS)
        .collect()
}

/// Whether `text` may be written as a block's rows.
///
/// # Errors
/// [`ROWS_TOO_LONG`] past the bounds or for a malformed row.
pub fn check_overrides(text: &str) -> Result<(), CmdError> {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.len() > MAX_ROWS {
        return Err(CmdError::refused(ROWS_TOO_LONG));
    }
    for l in lines {
        let parts: Vec<&str> = l.splitn(3, '\t').collect();
        let ok = match parts.as_slice() {
            [k, s, label] => {
                !k.trim().is_empty()
                    && k.chars().count() <= MAX_KEY_CHARS
                    && matches!(s.trim(), "0" | "1")
                    && label.chars().count() <= MAX_LABEL_CHARS
                    && !label.chars().any(char::is_control)
            }
            _ => false,
        };
        if !ok {
            return Err(CmdError::refused(ROWS_TOO_LONG));
        }
    }
    Ok(())
}

/// The rows the project stores under `key`.
pub fn overrides(doc: &Document, key: &str) -> Vec<RowOverride> {
    doc.display().get(key).map(|t| parse_overrides(t)).unwrap_or_default()
}

/// The text a block's rows are stored as: every row, its label only when the person changed it.
pub fn overrides_text(rows: &[EditedRow]) -> String {
    rows.iter()
        .take(MAX_ROWS)
        .map(|r| {
            let label =
                if r.label == r.generated { String::new() } else { r.label.chars().take(MAX_LABEL_CHARS).filter(|c| !c.is_control()).collect() };
            format!("{}\t{}\t{label}", r.key, if r.shown { 1 } else { 0 })
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The generated rows `(key, words)` in the order the overrides give (the rows they name first,
/// then the rest in generated order), each with its index in `generated`. A key no longer
/// generated is dropped.
fn arrange(generated: Vec<(String, String)>, ov: &[RowOverride]) -> Vec<(usize, EditedRow)> {
    let mut out = Vec::new();
    let mut used = vec![false; generated.len()];
    for o in ov {
        if let Some(i) = generated.iter().position(|(k, _)| *k == o.key)
            && !used.get(i).copied().unwrap_or(true)
            && let Some((k, g)) = generated.get(i)
        {
            if let Some(u) = used.get_mut(i) {
                *u = true;
            }
            let label = if o.label.is_empty() { g.clone() } else { o.label.clone() };
            out.push((i, EditedRow { key: k.clone(), generated: g.clone(), label, shown: o.shown }));
        }
    }
    for (i, (k, g)) in generated.iter().enumerate() {
        if !used.get(i).copied().unwrap_or(true) {
            out.push((i, EditedRow { key: k.clone(), generated: g.clone(), label: g.clone(), shown: true }));
        }
    }
    out
}

/// The cover's parts that can be turned off, in the Page tab's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Block {
    Notes,
    WireColours,
    SymbolLegend,
    Revisions,
    StructureTags,
    CustomerSite,
}

impl Block {
    pub const ALL: [Block; 6] = [Block::Notes, Block::WireColours, Block::SymbolLegend, Block::Revisions, Block::StructureTags, Block::CustomerSite];

    /// Those with a place in the order of the blocks ([`order::Order`]): all but the customer and the site, which are under the heading.
    pub const PLACED: [Block; 5] = [Block::Notes, Block::WireColours, Block::SymbolLegend, Block::Revisions, Block::StructureTags];

    /// The word it is stored by in the order of the blocks: the end of its entry's key.
    pub fn word(self) -> &'static str {
        let key = self.entry().key;
        key.rsplit_once('.').map_or(key, |(_, word)| word)
    }

    /// Its registry entry.
    pub fn entry(self) -> &'static ecad_model::registry::Entry {
        use crate::defaults::pages as d;
        match self {
            Block::Notes => &d::NOTES,
            Block::WireColours => &d::WIRE_COLOURS,
            Block::SymbolLegend => &d::SYMBOL_LEGEND,
            Block::Revisions => &d::REVISIONS,
            Block::StructureTags => &d::STRUCTURE_TAGS,
            Block::CustomerSite => &d::CUSTOMER_SITE,
        }
    }

    /// Whether it is on in `doc`.
    pub fn on(self, doc: &Document) -> bool {
        ecad_model::naming::words::flag(ecad_model::registry::resolve(doc, self.entry(), ecad_model::registry::Scope::project()).word())
            != Some(false)
    }
}

/// The colour words of colours `c` in `lang`: `BK` black, `GN/YE` green / yellow, from
/// `table` ([`Document::colours`]).
pub fn colour_words(table: &ColourTable, lang: Language, c: &ecad_model::objects::wire::Colours) -> String {
    c.list().iter().map(|x| lang.say(&table.forms(*x).name).to_lowercase()).collect::<Vec<_>>().join(" / ")
}

/// One line of the wire-colour legend: the potentials whose wires are so, the cross-section and the colour
/// tag (both may be empty).
#[derive(Debug, Clone, PartialEq)]
pub struct WireLine {
    pub names: Vec<Sentence>,
    pub cross_section: String,
    pub colour: Option<ecad_model::objects::wire::Colours>,
    /// The person's own words for the line (the table editor), shown instead of the generated.
    pub label: Option<String>,
    /// What the project's libraries call the colours.
    pub table: ColourTable,
}

impl WireLine {
    /// Its key for the overrides: the colour and cross-section it merges on (`bk/2.5`).
    pub fn key(&self) -> String {
        format!("{}/{}", self.colour.as_ref().map(ToString::to_string).unwrap_or_default().to_ascii_lowercase(), self.cross_section)
    }

    /// `L1, L2, L3 · 2.5 mm² · black`, or the person's label.
    pub fn text(&self, lang: Language) -> String {
        if let Some(l) = &self.label {
            return l.clone();
        }
        self.generated(lang)
    }

    /// The generated words in `lang`, whatever the label.
    pub fn generated(&self, lang: Language) -> String {
        let names = self.names.iter().map(|n| lang.said(n)).collect::<Vec<_>>().join(", ");
        let mut parts: Vec<String> = (!names.is_empty()).then_some(names).into_iter().collect();
        if !self.cross_section.is_empty() {
            parts.push(format!("{} mm²", self.cross_section));
        }
        if let Some(c) = &self.colour {
            parts.push(colour_words(&self.table, lang, c));
        }
        parts.join(" · ")
    }
}

/// Most wire-colour lines drawn (a hostile project's excess is left out).
const MAX_WIRE_LINES: usize = 24;

/// The wire-colour legend as drawn: [`wire_rows`] shown, in their order, with their labels.
pub fn wire_lines(doc: &Document) -> Vec<WireLine> {
    wire_lines_of(doc, &WireDraws::new(doc))
}

fn wire_lines_of(doc: &Document, draws: &WireDraws) -> Vec<WireLine> {
    wire_rows_of(doc, draws).into_iter().filter(|(_, r)| r.shown).map(|(l, _)| l).collect()
}

/// Every generated wire-colour line with the person's overrides: their
/// order, whether each is shown, its label.
pub fn wire_rows(doc: &Document) -> Vec<(WireLine, EditedRow)> {
    wire_rows_of(doc, &WireDraws::new(doc))
}

fn wire_rows_of(doc: &Document, draws: &WireDraws) -> Vec<(WireLine, EditedRow)> {
    let lines = generated_wire_lines(doc, draws);
    let lang = Language::of(doc);
    let rows = arrange(lines.iter().map(|l| (l.key(), l.generated(lang))).collect(), &overrides(doc, WIRE_ROWS_KEY));
    rows.into_iter()
        .filter_map(|(i, r)| {
            let mut l = lines.get(i)?.clone();
            l.label = (r.label != r.generated).then(|| r.label.clone());
            Some((l, r))
        })
        .collect()
}

/// The wire-colour legend as generated: one line for each colour and size its panel wires have, with the potentials they
/// take them from, in the order of the potentials table. A wire with neither has no line.
fn generated_wire_lines(doc: &Document, draws: &WireDraws) -> Vec<WireLine> {
    let potentials = &doc.settings().wiring.potentials;
    let row_of = |id| potentials.iter().position(|p| Some(p.id) == id).unwrap_or(potentials.len());
    let mut used: BTreeSet<(usize, String, String)> = BTreeSet::new();
    for w in doc.wires().keys().filter(|w| crate::reports::wire_types::is_cut(doc, **w)) {
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::CoverWire);
        let (colour, size, potential) = draws.of_cut(doc, *w);
        if colour.is_some() || size.is_some() {
            let text = |t: Option<String>| t.unwrap_or_default();
            used.insert((row_of(potential), text(colour.map(|c| c.to_string())), text(size.map(|s| s.to_string()))));
        }
    }
    let mut out: Vec<WireLine> = Vec::new();
    for (row, colour, cross_section) in used {
        let colour = ecad_model::objects::wire::Colours::parse(&colour);
        let name = potentials.get(row).map(|p| Sentence::subject(p.name.to_string()));
        if let Some(l) = out.iter_mut().find(|l| l.colour == colour && l.cross_section == cross_section) {
            l.names.extend(name);
        } else if out.len() < MAX_WIRE_LINES {
            out.push(WireLine { names: name.into_iter().collect(), cross_section, colour, label: None, table: doc.colours().clone() });
        }
    }
    out
}

/// A cell of the symbol legend: a definition in use, or a drawn mark.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Symbol(DefinitionId, Sentence),
    Cable,
    Continuation,
}

impl Cell {
    /// Its name; a mark's, and a symbol's in ECAD's own words, in `lang`.
    pub fn name(&self, lang: Language) -> String {
        match self {
            Cell::Symbol(_, n) => lang.said(n),
            Cell::Cable => lang.say("Cable").to_string(),
            Cell::Continuation => lang.say("Reference arrow").to_string(),
        }
    }
}

impl Cell {
    /// Its key for the overrides: the definition's ID, or the mark's word.
    pub fn key(&self) -> String {
        match self {
            Cell::Symbol(id, _) => format!("{:032x}", id.0),
            Cell::Cable => "cable".into(),
            Cell::Continuation => "continuation".into(),
        }
    }
}

/// Every generated legend cell with the person's overrides.
pub fn legend_rows(doc: &Document) -> Vec<(Cell, EditedRow)> {
    let cells = generated_cells(doc);
    let lang = Language::of(doc);
    let rows = arrange(cells.iter().map(|c| (c.key(), c.name(lang))).collect(), &overrides(doc, LEGEND_ROWS_KEY));
    rows.into_iter().filter_map(|(i, r)| Some((cells.get(i)?.clone(), r))).collect()
}

/// The symbol legend's cells as generated: each definition with a placed copy
/// (through the definition index), in definition order, then the marks in use.
fn generated_cells(doc: &Document) -> Vec<Cell> {
    let mut out: Vec<Cell> = doc
        .definitions()
        .iter()
        .filter(|(id, _)| !doc.items_using(**id).is_empty())
        .map(|(id, d)| {
            let typed = || Sentence::subject(d.name.chars().take(40).filter(|c| !c.is_control()).collect::<String>());
            let built_in = crate::symbols::catalogue::of_definition(d).filter(|s| s.name == d.name.as_str());
            Cell::Symbol(*id, built_in.map_or_else(typed, |s| Sentence::new(s.name)))
        })
        .collect();
    if !doc.cables().is_empty() {
        out.push(Cell::Cable);
    }
    if doc.aids().values().any(|a| a.kind() == ecad_model::AidKind::Continuation) {
        out.push(Cell::Continuation);
    }
    out
}

/// The `=` functions and `+` locations in use, as the project's list shows them
/// each stored entry key as its tag and description (`=F1 Pumps`), `?` for
/// a key with no entry, naturally sorted, at most 200 of each.
pub fn structure_tags(doc: &Document) -> (Vec<String>, Vec<String>) {
    use crate::locations::designations::{Aspect, Uses, designation_of};
    let uses = Uses::of(doc);
    let list = |a: Aspect| {
        let shown: BTreeSet<String> = uses
            .keys(a)
            .take(200)
            .map(|k| match (designation_of(doc, a, k), crate::language::description(doc, a, k)) {
                (Some(tag), Some(d)) => format!("{tag} {d}"),
                (Some(tag), None) => tag,
                (None, _) => "?".to_string(),
            })
            .collect();
        let mut v: Vec<String> = shown.into_iter().collect();
        v.sort_by(|a, b| crate::locations::natural_cmp(a, b));
        v
    };
    (list(Aspect::Function), list(Aspect::Location))
}

/// How the symbol legend was laid out: cells shown of all (Checks' `cover-legend-cut`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LegendFit {
    pub shown: usize,
    pub all: usize,
}

/// A line of the cover's blocks: those that are on, each with its left and right edge.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockLine {
    /// None where no block on it is on.
    pub height: f64,
    pub blocks: Vec<(Block, f64, f64)>,
}

/// Where the cover's blocks go inside a frame, in paper millimetres: what the cover's
/// drawing places and what [`check_rows`] reads of the symbol legend.
#[derive(Debug, Clone)]
pub struct Layout {
    /// The drawing area: left, bottom, right, top.
    pub area: (f64, f64, f64, f64),
    /// The scale against A3.
    pub s: f64,
    /// The logo's box, above the blocks at the left or the right: left, bottom, right, top.
    pub logo: (f64, f64, f64, f64),
    /// Whether the logo is at the right of its box, which is then at the right of the page.
    pub logo_at_right: bool,
    /// The heading line's and the customer line's y, and the top of the blocks.
    pub heading_y: f64,
    pub customer_y: f64,
    pub blocks_y: f64,
    pub gap: f64,
    /// The blocks' left edge.
    pub bl: f64,
    /// The lines of blocks that have one on, from the top.
    pub lines: Vec<BlockLine>,
    pub line_h: f64,
    pub notes: Vec<String>,
    pub wires: Vec<WireLine>,
    pub revs: Vec<crate::releases::revisions::Revision>,
    pub tags: (Vec<String>, Vec<String>),
    /// The symbol legend: its rows shown, their cells, columns, a cell's width and height
    /// and its row's height, and how many cells are drawn.
    pub legend: Vec<(Cell, EditedRow)>,
    pub cells: Vec<Cell>,
    pub columns: usize,
    pub cell: (f64, f64, f64),
    pub take: usize,
    pub fit: LegendFit,
}

/// The cover's [`Layout`] inside the frame `input`, its heading `cover_mm` high.
pub fn layout(doc: &Document, input: &FrameInput, cover_mm: f64) -> Layout {
    layout_of(doc, input, cover_mm, &WireDraws::new(doc))
}

fn layout_of(doc: &Document, input: &FrameInput, cover_mm: f64, draws: &WireDraws) -> Layout {
    let (l, b, r, t) = crate::pages::generated::area(input);
    let s = ((r - l) / A3_W).clamp(0.5, 4.0);
    let on = |b: Block| b.on(doc);
    let heading_y = t + 5.0 - 22.0 * s;
    let customer_y = heading_y - (cover_mm / 2.0 + 6.0 * s);
    let y = customer_y - 10.0 * s;

    let mm = |e: &ecad_model::registry::Entry| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).number() * s;
    let gap = mm(&look::COVER_GAP);
    let (bl, br) = (l + 10.0 * s, r - 10.0 * s);
    let line_h = mm(&look::COVER_LINE);
    let head_h = HEAD_MM * s;
    let pad = 5.0 * s;

    // Each line is as tall as the tallest block that is on. The symbol legend gives way when the lines do not all fit above the title
    // block.
    let (notes_list, _) = notes(doc);
    let wires = if on(Block::WireColours) { wire_lines_of(doc, draws) } else { Vec::new() };
    let notes_h = if on(Block::Notes) { head_h + line_h * notes_list.len().max(3) as f64 + pad } else { 0.0 };
    let wires_h = if on(Block::WireColours) { head_h + line_h * wires.len().max(3) as f64 + pad } else { 0.0 };
    let revs: Vec<crate::releases::revisions::Revision> = crate::releases::revisions::issued(doc).into_iter().take(8).collect();
    let tags = if on(Block::StructureTags) { structure_tags(doc) } else { (Vec::new(), Vec::new()) };
    let rev_h = if on(Block::Revisions) { head_h + 6.0 * s + line_h * revs.len().max(1) as f64 + pad } else { 0.0 };
    let tags_h = if on(Block::StructureTags) { head_h + line_h * tags.0.len().max(tags.1.len()).clamp(2, 8) as f64 + pad } else { 0.0 };
    let high = |block: Block| match block {
        Block::Notes => notes_h,
        Block::WireColours => wires_h,
        Block::Revisions => rev_h,
        Block::StructureTags => tags_h,
        Block::SymbolLegend | Block::CustomerSite => 0.0,
    };
    let mut lines: Vec<BlockLine> = order::Order::of(doc).lines().iter().map(|line| block_line(line, (bl, br), gap, &on, &high)).collect();
    lines.retain(|l| !l.blocks.is_empty());
    let legend: Vec<(Cell, EditedRow)> =
        if on(Block::SymbolLegend) { legend_rows(doc).into_iter().filter(|(_, r)| r.shown).collect() } else { Vec::new() };
    let cells: Vec<Cell> = legend.iter().map(|(c, _)| c.clone()).collect();
    let (width, height) = (mm(&look::COVER_SYMBOL_WIDTH), mm(&look::COVER_SYMBOL_HEIGHT));
    let big = (width, height, height + CELL_GAP_MM * s);
    let small_cell = (width.min(10.0 * s), height.min(7.0 * s), 10.0 * s);
    let others = lines.iter().map(|l| l.height).filter(|h| *h > 0.0);
    let legend_room = (y - b) - others.clone().sum::<f64>() - gap * others.count() as f64;
    let rows_needed = cells.len().div_ceil(LEGEND_COLUMNS).max(1);
    let columns = cells.len().div_ceil(rows_needed).clamp(3, LEGEND_COLUMNS);
    let legend_h_for = |row_h: f64, rows: usize| head_h + row_h * rows as f64 + pad;
    let (mut cw, mut ch, mut row_h) = big;
    if legend_h_for(row_h, rows_needed) > legend_room {
        (cw, ch, row_h) = small_cell;
    }
    let rows_fit = (((legend_room - head_h - pad) / row_h).floor().max(1.0) as usize).min(1_000);
    let legend_rows = rows_needed.min(rows_fit);
    let legend_h = if on(Block::SymbolLegend) { legend_h_for(row_h, legend_rows) } else { 0.0 };
    if let Some(line) = lines.iter_mut().find(|l| l.blocks.iter().any(|(b, ..)| *b == Block::SymbolLegend)) {
        line.height = legend_h;
    }
    let mut take = cells.len().min(legend_rows * columns);
    if take < cells.len() && take > 0 {
        take -= 1;
    }
    let fit = LegendFit { shown: if on(Block::SymbolLegend) { take } else { 0 }, all: cells.len() };
    let logo_w = mm(&look::COVER_LOGO_WIDTH);
    let at_right = ecad_model::registry::resolve(doc, &look::COVER_LOGO_SIDE, ecad_model::registry::Scope::project()).word() == look::RIGHT;
    let logo_l = if at_right { br - logo_w } else { bl };
    Layout {
        area: (l, b, r, t),
        logo: (logo_l, y + LOGO_GAP_MM * s, logo_l + logo_w, t - LOGO_GAP_MM * s),
        logo_at_right: at_right,
        s,
        heading_y,
        customer_y,
        blocks_y: y,
        gap,
        bl,
        lines,
        line_h,
        notes: notes_list,
        wires,
        revs,
        tags,
        legend,
        cells,
        columns,
        cell: (cw, ch, row_h),
        take,
        fit,
    }
}

/// `line` between `from` and `to`, with the blocks that are `on`, each as `high` as it is. The last one ends where the line does.
fn block_line(line: &[order::Placed], (from, to): (f64, f64), gap: f64, on: &impl Fn(Block) -> bool, high: &impl Fn(Block) -> f64) -> BlockLine {
    let shares: Vec<u8> = line.iter().map(|p| p.share).collect();
    let (mut x, mut out) = (from, BlockLine { height: 0.0, blocks: Vec::new() });
    for (i, (placed, wide)) in line.iter().zip(order::widths(&shares, to - from, gap)).enumerate() {
        let right = if i + 1 == line.len() { to } else { x + wide };
        if on(placed.block) {
            out.height = out.height.max(high(placed.block));
            out.blocks.push((placed.block, x, right));
        }
        x = right + gap;
    }
    out
}

/// The cover's Checks rows: `cover-legend-cut` when the legend shows fewer cells
/// than are used, `cover-notes-cut` when the stored notes are past the bounds. Read with the reports
/// (`crate::checks::Key::ReportPages`), what the wires take from their potentials from `draws`; kept while no change reaches
/// them ([`touches`]).
pub(crate) fn check_rows(doc: &Document, look: &dyn ecad_model::look::Look, draws: &WireDraws) -> Vec<crate::checks::Check> {
    use crate::checks::{Check, Kind, Object, Sentence};
    let cover_page = doc.page_order().iter().copied().find(|p| crate::pages::generated::kind_of(doc, *p) == Some(ecad_model::GenKind::Cover));
    let Some(page) = cover_page else { return Vec::new() };
    let mut out = Vec::new();
    if notes(doc).1 {
        out.push(Check { kind: Kind::CoverNotesCut, page: Some(page), at: None, object: Object::None, said: Sentence::none(), fix: None });
    }
    let input = FrameInput::with(doc, page, ecad_model::document::book::Book::of(doc), look, look.frame_text(doc).sizes());
    let cover_mm = ecad_model::document::sheet::height_mm(look.text_style(doc, TextKind::Cover).height, input.unit);
    let fit = layout_of(doc, &input, cover_mm, draws).fit;
    if fit.shown < fit.all {
        let said = Sentence::new("The cover's symbol legend shows {shown} of {all} symbols.").with("shown", fit.shown).with("all", fit.all);
        out.push(Check { kind: Kind::CoverLegendCut, page: Some(page), at: None, object: Object::None, said, fix: None });
    }
    out
}

/// Whether `effect` may change [`check_rows`], which say how many cells of the symbol legend have room, looked up in `doc` (the
/// state before it, then the state after). That follows how tall the other blocks are: how many colours and sizes the wires
/// have, how many locations and functions are used, the revisions and the notes; and the page's own frame. What the wires take
/// from their potentials is followed apart ([`crate::wires::given`]).
pub(crate) fn touches(doc: &Document, effect: &Effect<'_>) -> bool {
    use crate::locations::designations::{Aspect, places_differ};
    use ecad_model::{ItemKind, ObjectRef};
    // A symbol whose definition has no copy drawn in one of the two states.
    let first = |i: &&ecad_model::Item| matches!(&i.kind, ItemKind::Symbol(s) if doc.items_using(s.definition).is_empty());
    match effect {
        Effect::Item { before, after, .. } => before.iter().chain(after.iter()).any(first),
        Effect::Device { before, after, .. } => places_differ(*before, *after),
        Effect::Prop { object: ObjectRef::Device(_), key, .. } => Aspect::of_property(key.raw).is_some(),
        Effect::Wire { before: Some(b), after: Some(a), .. } => {
            (&b.colours, &b.size, &b.wire_type, &b.busbar) != (&a.colours, &a.size, &a.wire_type, &a.busbar)
        }
        Effect::Definition { before, after, .. } => before.is_some() && after.is_some(),
        Effect::Wire { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Page { .. }
        | Effect::Folder { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Aid { .. } => true,
        Effect::Layer { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Route { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::DeviceLink { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. } => false,
    }
}
