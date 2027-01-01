//! The engine half of [`ecad_electrical::pages::generated`]: a generated page's sheets drawn as frame and content
//! parts in paper millimetres, from the rows and sheets the rules work out.

use std::collections::BTreeMap;

use ecad_canvas::doc::{EntityKind, HAlign, Text, VAlign};
use ecad_canvas::geom::Vec3;
use ecad_model::document::book::Book;
use ecad_model::document::sheet::unit_scale;
use ecad_model::{Document, GenKind, PageId, Primitive, Pt};

use crate::convert::kind_for_primitive;
use crate::pages::frame::{FrameInput, Part};
use ecad_electrical::checks::Sentence;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::frames::AsOf;
use ecad_electrical::pages::frames::LABEL_ACI;
use ecad_electrical::pages::generated::*;
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_model::look::TextDraw;
use {crate::styles::draw::DrawStyles, ecad_model::look::TextKind};

/// The space between two bridges' lines in the terminal plan's bridge column.
const BRIDGE_LANE_MM: f64 = 2.0;
/// The room `Sheet 12 of 340` takes over a table, in millimetres.
const SHEET_MARK_MM: f64 = 45.0;

/// A line of a report page as it is drawn: what it was made from, and the box it fills in drawing units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub of: LineOf,
    pub lo: Pt,
    pub hi: Pt,
}

impl Line {
    /// Whether `at` is on it.
    pub fn holds(&self, at: Pt) -> bool {
        (self.lo.x..=self.hi.x).contains(&at.x) && (self.lo.y..=self.hi.y).contains(&at.y)
    }
}

/// The line of what `of` is, filling the box between `a` and `b`, after the `lines` drawn before it. A line whose text goes on
/// in the row under it is one line.
pub(crate) fn add_line(lines: &mut Vec<Line>, of: LineOf, a: Pt, b: Pt) {
    let (lo, hi) = (Pt::new(a.x.min(b.x), a.y.min(b.y)), Pt::new(a.x.max(b.x), a.y.max(b.y)));
    match lines.last_mut().filter(|l| l.of == of) {
        Some(l) => {
            l.lo = Pt::new(l.lo.x.min(lo.x), l.lo.y.min(lo.y));
            l.hi = Pt::new(l.hi.x.max(hi.x), l.hi.y.max(hi.y));
        }
        None => lines.push(Line { of, lo, hi }),
    }
}

/// Draws in paper millimetres, sheet origin at `x0`.
pub struct Draw {
    pub k: f64,
    pub x0: f64,
    /// The weight of a table's rules.
    pub rule_weight: u16,
    /// The weight of its other thin lines.
    pub thin: u16,
    pub out: Vec<Part>,
    /// The lines drawn that have a row in the list the page is made from.
    pub lines: Vec<Line>,
}

impl Draw {
    /// Nothing drawn yet, in `doc`'s table line weight.
    pub fn new(doc: &Document, k: f64, x0: f64) -> Draw {
        Draw {
            k,
            x0,
            rule_weight: ecad_electrical::defaults::line_weight(doc, &ecad_electrical::defaults::pages::TABLE_LINE),
            thin: ecad_electrical::defaults::line_weight(doc, &ecad_electrical::defaults::lines::THIN),
            out: Vec::new(),
            lines: Vec::new(),
        }
    }

    pub fn p(&self, x: f64, y: f64) -> Pt {
        Pt::new((x + self.x0) * self.k, y * self.k)
    }
    pub fn line(&mut self, a: (f64, f64), b: (f64, f64)) {
        let kind = kind_for_primitive(&Primitive::Line { a: self.p(a.0, a.1), b: self.p(b.0, b.1) });
        self.out.push(Part::new(kind, Some(self.rule_weight), None, LAYER));
    }
    /// A line of weight `weight` (a heading's rule).
    pub fn rule(&mut self, a: (f64, f64), b: (f64, f64), weight: u16) {
        let kind = kind_for_primitive(&Primitive::Line { a: self.p(a.0, a.1), b: self.p(b.0, b.1) });
        self.out.push(Part::new(kind, Some(weight), None, LAYER));
    }
    /// A line of weight `weight` through `points`.
    pub fn path(&mut self, points: &[(f64, f64)], weight: u16) {
        let vertices = points.iter().map(|(x, y)| self.p(*x, *y)).collect();
        let kind = kind_for_primitive(&Primitive::Polyline { vertices, closed: false, bulges: ecad_model::Bulges::STRAIGHT });
        self.out.push(Part::new(kind, Some(weight), None, LAYER));
    }
    /// A filled bar from corner `a` to corner `b`, higher than wide.
    pub fn bar(&mut self, a: (f64, f64), b: (f64, f64)) {
        let x = f64::midpoint(a.0, b.0);
        let ends = Primitive::Polyline { vertices: vec![self.p(x, a.1), self.p(x, b.1)], closed: false, bulges: ecad_model::Bulges::STRAIGHT };
        let mut kind = kind_for_primitive(&ends);
        if let EntityKind::LwPolyline(line) = &mut kind {
            line.const_width = (b.0 - a.0).abs() * self.k;
        }
        self.out.push(Part::new(kind, Some(self.rule_weight), None, LAYER));
    }
    /// A filled dot of `radius` millimetres, as at a T.
    pub fn dot(&mut self, at: (f64, f64), radius: f64) {
        let kind = crate::project::dot_kind(self.p(at.0, at.1), radius * self.k);
        self.out.push(Part::new(kind, Some(self.rule_weight), None, LAYER));
    }
    /// A closed rectangle from `a` to `b` (paper millimetres), weight `weight`, colour `aci`.
    pub fn rect(&mut self, a: (f64, f64), b: (f64, f64), weight: u16, aci: Option<u8>) {
        let v = vec![self.p(a.0, a.1), self.p(b.0, a.1), self.p(b.0, b.1), self.p(a.0, b.1)];
        let kind = kind_for_primitive(&Primitive::Polyline { vertices: v, closed: true, bulges: ecad_model::Bulges::STRAIGHT });
        self.out.push(Part::new(kind, Some(weight), aci, LAYER));
    }
    pub fn text(&mut self, at: (f64, f64), draw: TextDraw, value: &str, h: HAlign, aci: Option<u8>, room: Option<f64>) {
        if value.is_empty() {
            return;
        }
        let height = draw.mm;
        let (shown, wf) = ecad_electrical::pages::frames::fit(value, height, room);
        let at = self.p(at.0, at.1);
        let pt = Vec3::new(at.x, at.y, 0.0);
        let kind = EntityKind::Text(Text {
            insert: pt,
            align_pt: Some(pt),
            height: height * self.k,
            value: shown,
            rotation: 0.0,
            width_factor: wf,
            oblique: 0.0,
            style: draw.style.into(),
            halign: h,
            valign: VAlign::Middle,
            backwards: false,
            upside_down: false,
        });
        self.out.push(Part::new(kind, draw.weight, aci, LAYER));
    }
    /// What fills the box between `a` and `b` is the line of what `of` is.
    pub fn line_of(&mut self, of: Option<LineOf>, a: (f64, f64), b: (f64, f64)) {
        if let Some(of) = of {
            let (a, b) = (self.p(a.0, a.1), self.p(b.0, b.1));
            add_line(&mut self.lines, of, a, b);
        }
    }
    /// What was drawn from part `from` on goes to `to` when it is clicked in a PDF.
    pub fn go(&mut self, from: usize, to: Option<&Goes>) {
        crate::pages::frame::go(self.out.get_mut(from..), to);
    }
}

/// The missing-data mark (`ecad.missing-box`): `?` in a thin box inset by the
/// registry's `print.missing_box_inset` into the cell from `lo` to `hi` (model coordinates, `k`
/// drawing units per millimetre), the text in `draw`. Both parts are [`FLAGGED_ACI`] on
/// [`LAYER`]: yellow on screen; Print Book prints them in [`FLAGGED_PRINT_ACI`].
pub fn missing_mark(doc: &Document, lo: Pt, hi: Pt, k: f64, draw: TextDraw) -> Vec<Part> {
    if !(k.is_finite() && k > 0.0) || !lo.is_finite() || !hi.is_finite() {
        return Vec::new();
    }
    let inset_mm =
        ecad_model::registry::resolve(doc, &ecad_electrical::defaults::print::MISSING_BOX_INSET, ecad_model::registry::Scope::project()).number();
    let mut d = Draw::new(doc, k, 0.0);
    let (x0, y0, x1, y1) = (lo.x.min(hi.x) / k, lo.y.min(hi.y) / k, lo.x.max(hi.x) / k, lo.y.max(hi.y) / k);
    let inset = inset_mm.max(0.0).min((x1 - x0) / 4.0).min((y1 - y0) / 4.0);
    d.rect((x0 + inset, y0 + inset), (x1 - inset, y1 - inset), ecad_electrical::cables::words::WIRE_WEIGHT, Some(FLAGGED_ACI));
    d.text((x0 + inset + 1.0, (y0 + y1) / 2.0), draw, MISSING, HAlign::Left, Some(FLAGGED_ACI), Some(x1 - x0 - 2.0 * inset - 1.0));
    d.out
}

/// The content of sheet `i` of a generated page of `kind`, with its frame `input` (paper
/// millimetres, sheet origin at x = `x0`), and its lines.
#[allow(clippy::too_many_arguments)]
fn content(
    doc: &Document, page: PageId, kind: GenKind, input: &FrameInput, i: usize, x0: f64, reports: Option<&ReportPages>, _total: usize,
    laid: &mut Option<std::sync::Arc<Laid>>,
) -> (Vec<Part>, Vec<Line>) {
    let (l, b, r, t) = area(input);
    let mut d = Draw::new(doc, unit_scale(input.unit), x0);
    // Sizes and fonts only: the parts take their colours from the frame.
    let draws = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    let draw = |kind| ecad_drawing_style::text::fonts::text_draw_of(&draws, kind, input.unit);
    let (header, cell_draw, heading) = (draw(TextKind::TableHeader), draw(TextKind::Table), draw(TextKind::TableHeading));
    // The cover's blocks.
    if kind == GenKind::Cover {
        return (crate::pages::front::cover(doc, input, x0).parts, Vec::new());
    }
    // A graphic terminal plan draws its strip sheet.
    if kind == GenKind::TerminalBlocks
        && ecad_electrical::terminal_strips::pages::style_of(doc, page) == ecad_electrical::terminal_strips::pages::Style::Graphic
    {
        return reports.map_or_else(Default::default, |o| crate::terminal_strips::draw::content(doc, page, input, i, x0, o));
    }
    // The I/O test sheet as ruled tables per slot, the node overview as tiles.
    if matches!(kind, GenKind::IoTest | GenKind::PlcNodes) {
        let a = ecad_electrical::plc::sheets::Area { l, b, r, t, scale: (r - l) / A3_AREA };
        let plc = reports.map(|o| &o.rows.plc);
        match kind {
            GenKind::IoTest => crate::plc::draw::sheets::test_sheet(doc, page, reports, &mut d, &draws, input.unit, a, i),
            _ => crate::plc::draw::sheets::node_sheet(doc, plc, &mut d, &draws, input.unit, a, i),
        }
        return (d.out, d.lines);
    }
    // The network page as boxes and the cables between them.
    if kind == GenKind::Network {
        let a = ecad_electrical::plc::sheets::Area { l, b, r, t, scale: (r - l) / A3_AREA };
        crate::devices::network_page::sheet(doc, &mut d, &draws, input.unit, a, i);
        return (d.out, d.lines);
    }
    let lang = Language::of(doc);
    // The table and its sheets are laid out once per page, not once per sheet.
    let Laid { cols, rows, sheets, right, strong_headings } = &**laid.get_or_insert_with(|| Laid::shared(doc, page, kind, reports));
    let scale = (r - l) / A3_AREA;
    let widths: Vec<f64> = cols.iter().map(|(_, w)| w * scale).collect();
    let mut y = t;
    // Which of the page's sheets it is, between the frame and the table.
    if sheets.len() > 1 {
        let mark = lang.said(&Sentence::new("Sheet {n} of {all}").with("n", i + 1).with("all", sheets.len()));
        d.text((r, t + 2.5), header, &mark, HAlign::Right, None, Some(r - l));
    }
    // What a report covers, at the left of it.
    if let Some(covers) = ecad_electrical::pages::generated::covers(doc, page, reports) {
        d.text((l + 1.0, t + 2.5), cell_draw, &covers, HAlign::Left, None, Some(r - l - SHEET_MARK_MM));
    }
    // A ruled table (the cable schedule) carries its header rows itself, one per group.
    let ruled = rows.iter().any(|row| row.marks.ruled);
    let right = |c: usize| right.contains(&c);
    // The Order qty beside it starts with a number too: a gap keeps the two apart (`14`, `1 pack of 5`).
    let gap = 5.0;
    let (row_h, header_h) = (row_mm(doc), header_mm(doc));
    // Header.
    let mut x = l;
    for (c, ((name, _), w)) in cols.iter().zip(&widths).enumerate() {
        if ruled {
            break;
        }
        if right(c) {
            d.text((x + w - gap, y - header_h / 2.0), header, name, HAlign::Right, Some(LABEL_ACI), Some(w - gap - 1.0));
        } else {
            d.text((x + 1.0, y - header_h / 2.0), header, name, HAlign::Left, Some(LABEL_ACI), Some(w - 2.0));
        }
        x += w;
    }
    if !ruled {
        y -= header_h;
        d.line((l, y), (r, y));
    }
    // The sheets as the sheet count makes them; a sheet starting inside a location block repeats it
    // as `(cont.)`, which takes one of its rows.
    let (start, end, prev_heading) = sheets.get(i).cloned().unwrap_or((0, 0, None));
    let page_rows: Vec<&TRow> = rows.get(start..end).unwrap_or_default().iter().collect();
    if let Some(h) = prev_heading {
        d.text((l + 1.0, y - row_h / 2.0), heading, &lang.said(&continued(h)), HAlign::Left, None, Some(r - l - 2.0));
        y -= row_h;
        if !ruled {
            d.line((l, y), (r, y));
        }
    }
    // A ruled table carried onto this sheet repeats its header row (taking the place the list's rule had).
    if ruled && page_rows.first().is_some_and(|row| row.marks.ruled && !row.marks.header) {
        let head = TRow {
            cells: cols.iter().map(|(n, _)| n.to_string()).collect(),
            marks: Marks { ruled: true, header: true, ..Marks::default() },
            ..TRow::default()
        };
        ruled_row(doc, &mut d, l, y, &widths, &head, cell_draw, header);
        y -= row_h;
    }
    let left_of = |c: usize| l + widths.iter().take(c).sum::<f64>();
    // Where each bridge's last dot is, by group.
    let mut last_dots: BTreeMap<usize, f64> = BTreeMap::new();
    for row in page_rows {
        d.line_of(row.of, (l, y - row_h), (r, y));
        if row.heading {
            let text = row.cells.first().map_or("", String::as_str);
            if text == MISSING {
                // Devices with no location head a `?` group,
                // flagged like a missing cell: the mark in the first column's width.
                let w = widths.first().copied().unwrap_or(r - l).min(r - l);
                d.out.extend(missing_mark(doc, d.p(l, y - row_h), d.p(l + w, y), d.k, heading));
            } else {
                d.text((l + 1.0, y - row_h / 2.0), heading, text, HAlign::Left, None, Some(r - l - 2.0));
            }
            last_dots.clear();
        } else if row.marks.ruled {
            ruled_row(doc, &mut d, l, y, &widths, row, cell_draw, header);
        } else {
            let mut x = l;
            let mid = y - row_h / 2.0;
            for (c, (cell, w)) in row.cells.iter().zip(&widths).enumerate() {
                let aci = (cell == MISSING).then_some(FLAGGED_ACI);
                let from = d.out.len();
                if cell == MISSING && row.marks.terminal_block_box != Some(c) {
                    d.out.extend(missing_mark(doc, d.p(x, y - row_h), d.p(x + w, y), d.k, cell_draw));
                } else if row.marks.terminal_block_box == Some(c) {
                    let cx = x + w / 2.0;
                    d.line((cx - 3.0, mid - 2.0), (cx + 3.0, mid - 2.0));
                    d.line((cx + 3.0, mid - 2.0), (cx + 3.0, mid + 2.0));
                    d.line((cx + 3.0, mid + 2.0), (cx - 3.0, mid + 2.0));
                    d.line((cx - 3.0, mid + 2.0), (cx - 3.0, mid - 2.0));
                    d.text((cx, mid), cell_draw, cell, HAlign::Center, aci, Some(*w - 2.0));
                } else if right(c) {
                    d.text((x + w - gap, mid), cell_draw, cell, HAlign::Right, aci, Some(w - gap - 1.0));
                } else {
                    // Clear of the bridges' dots at the column's right.
                    let lanes = row.marks.bridges.iter().filter(|(at, _)| *at == c).flat_map(|(_, on)| on).map(|(lane, _)| lane + 1).max();
                    let dots = lanes.map_or(0.0, |n| 2.0 + (n - 1) as f64 * BRIDGE_LANE_MM);
                    let over = if row.marks.spans == Some(c) { widths.get(c + 1).copied().unwrap_or(0.0) } else { 0.0 };
                    d.text((x + 1.0, mid), cell_draw, cell, HAlign::Left, aci, Some(w + over - 2.0 - dots));
                }
                d.go(from, row.marks.goes_at(c));
                x += w;
            }
            for (c, lane, group) in row.marks.bridges.iter().flat_map(|(c, on)| on.iter().map(|(lane, group)| (*c, *lane, *group))) {
                // At the column's right: the jumper bars are written at its left.
                let cx = left_of(c) + widths.get(c).copied().unwrap_or(0.0) - 3.0 - lane as f64 * BRIDGE_LANE_MM;
                d.dot((cx, mid), 0.5);
                if let Some(y0) = last_dots.insert(group, mid) {
                    d.line((cx, y0), (cx, mid));
                }
            }
            for (c, starts) in row.marks.cables.iter().copied() {
                let x0 = left_of(c) + 0.5;
                let top = if starts { mid } else { y };
                d.line((x0, top), (x0, y - row_h));
            }
        }
        y -= row_h;
        if y < b {
            break;
        }
        // A ruled table draws its own rules; a list rules off each row (a parts list's heading with the frame's weight),
        // but not inside a row whose text wraps onto the next.
        if !ruled && !row.marks.continues {
            if *strong_headings && row.heading {
                d.rule((l, y), (r, y), input.draw.border);
            } else {
                d.line((l, y), (r, y));
            }
        }
    }
    (d.out, d.lines)
}

/// One row of a ruled table at `y` (its top), `l` its left edge: its cells (the first two left aligned, the others
/// centred; a `?` flagged), a rule left of each column and at its right edge, a rule over it when it is a header and
/// under it unless the next row carries it on.
#[allow(clippy::too_many_arguments)]
fn ruled_row(doc: &Document, d: &mut Draw, l: f64, y: f64, widths: &[f64], row: &TRow, draw: TextDraw, header: TextDraw) {
    let row_h = row_mm(doc);
    let (bottom, mid) = (y - row_h, y - row_h / 2.0);
    let right = l + widths.iter().sum::<f64>();
    let style = if row.marks.header { header } else { draw };
    let mut x = l;
    for (c, w) in widths.iter().enumerate() {
        d.line((x, y), (x, bottom));
        if let Some(cell) = row.cells.get(c) {
            let from = d.out.len();
            if cell == MISSING && !row.marks.header {
                d.out.extend(missing_mark(doc, d.p(x, bottom), d.p(x + w, y), d.k, draw));
            } else if c < 2 {
                d.text((x + 1.0, mid), style, cell, HAlign::Left, row.marks.header.then_some(LABEL_ACI), Some(w - 2.0));
            } else {
                d.text((x + w / 2.0, mid), style, cell, HAlign::Center, row.marks.header.then_some(LABEL_ACI), Some(w - 2.0));
            }
            d.go(from, row.marks.goes_at(c));
        }
        x += w;
    }
    d.line((right, y), (right, bottom));
    if row.marks.header {
        d.line((l, y), (right, y));
    }
    if !row.marks.continues {
        d.line((l, bottom), (right, bottom));
    }
}
/// Every frame and content part of `page`: one sheet for an ordinary page, every sheet of a
/// generated one side by side (what Print Book and PDF cut into sheets). `input` is the page's
/// frame input with Total already counting sheets.
pub fn page_parts(doc: &Document, page: PageId, input: &FrameInput, reports: Option<&ReportPages>, total: usize) -> Vec<Part> {
    sheets_parts(doc, page, input, reports, total, None).0
}

/// The frame and content parts of sheet `sheet` (0-based, clamped to the last) of `page`, drawn
/// at the origin: what the page window shows. An ordinary page has one sheet.
pub(crate) fn sheet_parts(doc: &Document, page: PageId, input: &FrameInput, reports: Option<&ReportPages>, total: usize, sheet: usize) -> Vec<Part> {
    sheets_parts(doc, page, input, reports, total, Some(sheet)).0
}

/// The lines of sheet `sheet` of report page `page` that have a row in the list it is made from, where the page window shows
/// them. An ordinary page and a cover have none.
pub fn lines(doc: &Document, page: PageId, reports: Option<&ReportPages>, sheet: usize) -> Vec<Line> {
    let (input, total) = input_of(doc, page, reports);
    sheets_parts(doc, page, &input, reports, total, Some(sheet)).1
}

/// [`page_parts`] for every sheet side by side (`only` `None`), or [`sheet_parts`] for one.
fn sheets_parts(
    doc: &Document, page: PageId, input: &FrameInput, reports: Option<&ReportPages>, total: usize, only: Option<usize>,
) -> (Vec<Part>, Vec<Line>) {
    let Some(kind) = kind_of(doc, page) else { return (crate::pages::frame::parts(input), Vec::new()) };
    let n = sheets_of(doc, page, reports);
    let width = f64::from(input.sheet.width) + SHEET_GAP;
    // A graphic page titles each sheet by its strip.
    let graphic = (kind == GenKind::TerminalBlocks
        && ecad_electrical::terminal_strips::pages::style_of(doc, page) == ecad_electrical::terminal_strips::pages::Style::Graphic)
        .then_some(reports)
        .flatten();
    let (mut out, mut lines) = (Vec::new(), Vec::new());
    let mut laid = None;
    let which = match only {
        Some(i) => i.min(n.saturating_sub(1))..i.min(n.saturating_sub(1)).saturating_add(1),
        None => 0..n,
    };
    for i in which {
        let mut inp = input.clone();
        // Each sheet is a page of the book with its own number; a graphic plan's sheet is titled by its strip and
        // which of the strip's sheets it is.
        if let Some(o) = graphic
            && let Some(t) = ecad_electrical::terminal_strips::pages::sheet_title(doc, page, o, i)
        {
            inp.page_title = t;
        }
        if n > 1 {
            // Each sheet its own number; Next is the next sheet's.
            inp.page = sheet_number(&input.page, i);
            if i + 1 < n {
                inp.next = sheet_number(&input.page, i + 1);
            }
        }
        let x0 = if only.is_some() { 0.0 } else { width * i as f64 };
        let mut frame = crate::pages::frame::parts(&inp);
        if x0 != 0.0 {
            let m = ecad_canvas::geom::Mat3::translate(ecad_canvas::geom::Vec2::new(x0 * unit_scale(input.unit), 0.0));
            for p in &mut frame {
                p.kind.transform(&m);
            }
        }
        out.extend(frame);
        let (parts, on) = content(doc, page, kind, &inp, i, x0, reports, total, &mut laid);
        out.extend(parts);
        lines.extend(on);
    }
    (out, lines)
}

/// The frame input of `page` with Total counting sheets, and that total.
pub fn input_of(doc: &Document, page: PageId, reports: Option<&ReportPages>) -> (FrameInput, usize) {
    let total = book_sheets_of(doc, reports);
    (input_in(doc, page, Book::of(doc), total), total)
}

/// The frame input of `page` in `book`, which has `total` sheets.
fn input_in(doc: &Document, page: PageId, book: &Book, total: usize) -> FrameInput {
    let mut input = FrameInput::of(doc, page, book);
    input.total = total.to_string();
    input
}

/// [`parts_as_of`] for one of many pages of `book`, which has `total` sheets: neither is worked out again for each.
pub(crate) fn printed_parts(doc: &Document, page: PageId, book: &Book, total: usize, reports: Option<&ReportPages>, when: AsOf) -> Vec<Part> {
    let input = input_in(doc, page, book, total).as_of(doc, page, when);
    page_parts(doc, page, &input, reports, total)
}

/// Every frame and content part of `page`, the pages drawn from the report models with
/// `reports` (the project's kept models, or [`ecad_electrical::views::Views::report_models`] for a state
/// it does not keep).
/// Without them those pages are drawn empty, one sheet each.
pub fn parts_of(doc: &Document, page: PageId, reports: Option<&ReportPages>) -> Vec<Part> {
    parts_as_of(doc, page, reports, AsOf::default())
}

/// [`parts_of`] as of `when`: the Rev box, the cover and the watermark say when the drawing has changed since the newest
/// issue, and the foot which day it is.
pub fn parts_as_of(doc: &Document, page: PageId, reports: Option<&ReportPages>, when: AsOf) -> Vec<Part> {
    let (input, total) = input_of(doc, page, reports);
    let input = input.as_of(doc, page, when);
    page_parts(doc, page, &input, reports, total)
}

/// [`parts_as_of`] for sheet `sheet` only, at the origin ([`sheet_parts`]): the page as the
/// page window shows it.
pub(crate) fn shown_parts(doc: &Document, page: PageId, reports: Option<&ReportPages>, when: AsOf, sheet: usize) -> Vec<Part> {
    let (input, total) = input_of(doc, page, reports);
    let input = input.as_of(doc, page, when);
    sheet_parts(doc, page, &input, reports, total, sheet)
}
