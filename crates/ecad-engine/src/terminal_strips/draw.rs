//! Graphical terminal-strip pages: the `graphic` style of a `connection_points`
//! generated page. Each strip is drawn as it is wired on the rail: one column per plan row of
//! [`ecad_electrical::terminal_strips::strip_model::StripData::plan`], clamp 1's conductors up to their targets, clamp 2's
//! down, each cable's bar and box on the side its cores land on, jumper bars, bridges, levels and accessories in the band.
//!
//! It reads only the kept report models ([`ReportModels`]: the strips, the cable and device rows). It
//! stores nothing in the document and is never a second model: the table style and this one draw
//! the same rows. Text is in ink; only a PE position is in colour (green and yellow). It does not draw panels or
//! click-through.
//!
//! The kept layout data, the style and the sheets are [`ecad_electrical::terminal_strips::pages`]'s; this module
//! draws.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

use ecad_canvas::doc::{EntityKind, HAlign, Text, VAlign};
use ecad_canvas::geom::Vec3;
use ecad_model::document::sheet::unit_scale;
use ecad_model::{CableId, DeviceId, Document, PageId, Primitive, Pt, WireId};

use crate::convert::kind_for_primitive;
use crate::pages::frame::{FrameInput, Part};
use crate::pages::generated::{Line, add_line};
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::frames::THIN_WEIGHT;
use ecad_electrical::pages::generated::LineOf;
use ecad_electrical::pages::generated::{Goes, LAYER, MISSING, continued};
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::accessories::Acc;
use ecad_electrical::terminal_strips::pages::*;
use ecad_electrical::terminal_strips::strip_model::{BarSide, BlockRow, BridgeLine, SideCell, StripData};
use ecad_model::look::TextDraw;
use ecad_model::objects::devices::GapItem;
use {crate::styles::draw::DrawStyles, ecad_model::look::TextKind};

/// Guard: at most this many cable bar lanes; further cables share the last.
pub(crate) const MAX_CABLE_LANES: usize = 8;
/// Guard: conductors drawn as leads on one side of a column; more are counted `+n`.
pub(crate) const MAX_LEADS_PER_SIDE: usize = 2;
/// Guard: far devices named under a cable box; more are counted `+n`.
pub(crate) const MAX_FAR_DEVICES: usize = 3;
/// The first jumper bar's height above the band's centre line, clear of the terminals' numbers.
const JUMPER_BAR_FIRST_MM: f64 = 3.0;
/// On a strip with a bar past a fuse or disconnect terminal: the first bar's distance inside the band's edge, the
/// spacing of the next ones inwards as a part of the space between jumper bars, and the least half height left between the two sides for the fuse and the number.
const CLAMP_BAR_EDGE_MM: f64 = 1.75;
const CLAMP_BAR_LANE: f64 = 0.75;
const BREAK_HALF_MM: f64 = 4.2;
/// The number and the place beside a fuse: their distance from the column's centre.
const BESIDE_BREAK_MM: f64 = 3.0;
/// A potential's name's distance from the band.
const POTENTIAL_GAP_MM: f64 = 1.6;
/// `ecad.jumper bar-stub`: a jumper bar's continuation past the sheet's first or last column.
const JUMPER_BAR_STUB_MM: f64 = 4.0;
/// Two leads on one side sit this far either side of the column centre.
const LEAD_OFFSET_MM: f64 = 1.5;
/// The line that joins the levels of a terminal bridged inside it, hundredths of a millimetre.
const BRIDGE_WEIGHT: u16 = 70;
/// The spacing of the lines under a cable's arrow (each far device's tag, description and location).
const FAR_LINE_MM: f64 = 2.4;
/// An end device's box: its height beyond the targets.
const END_BOX_H_MM: f64 = 8.0;
/// Room for a clamp 2 target's text below its lead.
const TARGET_MM: f64 = 26.0;
/// The same on a short area, where the text narrows to it.
const SHORT_TARGET_MM: f64 = 16.0;
/// The most room a clamp 1 target's text gets above its lead.
const IN_TARGET_MM: f64 = 45.0;
/// `ecad.dot-size`: a connection dot's radius.
const DOT_MM: f64 = 0.5;
/// A PE body's stripes (`ecad.strip.pe`): green and yellow by the colour index (ACI), each stroke this wide and
/// as far apart.
const ACI_GREEN: u8 = 3;
const ACI_YELLOW: u8 = 2;
const PE_STROKE_MM: f64 = 0.35;
const PE_WEIGHT: u16 = 35;
/// The area height (mm) at which the vertical layout is drawn at full size.
const FULL_AREA_MM: f64 = 260.0;
/// Below this area height the leads scale down and the band is in the middle.
const SCALE_BELOW_MM: f64 = 160.0;

/// Draws in paper millimetres, sheet origin at `x0`.
struct Pen {
    k: f64,
    x0: f64,
    out: Vec<Part>,
    /// The terminals and accessories drawn, each a line of the plan.
    lines: Vec<Line>,
}

impl Pen {
    fn p(&self, x: f64, y: f64) -> Pt {
        Pt::new((x + self.x0) * self.k, y * self.k)
    }
    fn line_w(&mut self, a: (f64, f64), b: (f64, f64), weight: u16) {
        let kind = kind_for_primitive(&Primitive::Line { a: self.p(a.0, a.1), b: self.p(b.0, b.1) });
        self.out.push(Part::new(kind, Some(weight), None, LAYER));
    }
    fn line(&mut self, a: (f64, f64), b: (f64, f64)) {
        self.line_w(a, b, THIN_WEIGHT);
    }
    /// A dashed line (`ecad.jumper_bar`): 1.5 mm dashes, 1 mm gaps.
    fn dashed(&mut self, a: (f64, f64), b: (f64, f64)) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        if !(len.is_finite() && len > 0.0) {
            return;
        }
        let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let mut s = 0.0;
        // Bounded by the line's length (at most a sheet's width).
        while s < len && s < 2000.0 {
            let e = (s + 1.5).min(len);
            self.line((a.0 + ux * s, a.1 + uy * s), (a.0 + ux * e, a.1 + uy * e));
            s += 2.5;
        }
    }
    /// A line, dashed when `skips`.
    fn run(&mut self, a: (f64, f64), b: (f64, f64), skips: bool) {
        if skips { self.dashed(a, b) } else { self.line(a, b) }
    }
    fn rect(&mut self, a: (f64, f64), b: (f64, f64)) {
        let v = vec![self.p(a.0, a.1), self.p(b.0, a.1), self.p(b.0, b.1), self.p(a.0, b.1)];
        let kind = kind_for_primitive(&Primitive::Polyline { vertices: v, closed: true, bulges: ecad_model::Bulges::STRAIGHT });
        self.out.push(Part::new(kind, Some(THIN_WEIGHT), None, LAYER));
    }
    fn dashed_rect(&mut self, a: (f64, f64), b: (f64, f64)) {
        self.dashed((a.0, a.1), (b.0, a.1));
        self.dashed((b.0, a.1), (b.0, b.1));
        self.dashed((b.0, b.1), (a.0, b.1));
        self.dashed((a.0, b.1), (a.0, a.1));
    }
    /// A solid bar (`ecad.strip.accessory`): its outline filled with lines 0.2 mm apart.
    fn bar(&mut self, a: (f64, f64), b: (f64, f64)) {
        let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
        self.rect(a, b);
        let mut x = x0 + 0.2;
        while x < x1 - 0.1 && x < x0 + 10.0 {
            self.line((x, a.1), (x, b.1));
            x += 0.2;
        }
    }
    /// A PE position's body in green and yellow (`ecad.strip.pe`): 45° stripes across the rectangle `a`–`b`, green
    /// and yellow by turns, leaving the channel `clear` (its left and right x) free for the number and reference. The
    /// green strokes are on [`PE_LAYER`], the yellow on [`PE_SECOND_LAYER`], so outputs know them from their layer.
    fn pe_stripes(&mut self, a: (f64, f64), b: (f64, f64), clear: (f64, f64)) {
        let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
        let (w, h) = (x1 - x0, y1 - y0);
        // Lines y − y0 = (x − x0) − c for c from −h to w, one stroke wide apart; each stripe is four strokes.
        let mut c = -h + PE_STROKE_MM / 2.0;
        let mut n = 0usize;
        while c < w && n < 2000 {
            let (sx, sy) = if c >= 0.0 { (x0 + c, y0) } else { (x0, y0 - c) };
            let run = (x1 - sx).min(y1 - sy);
            let (aci, layer) = if (n / 4).is_multiple_of(2) { (ACI_GREEN, PE_LAYER) } else { (ACI_YELLOW, PE_SECOND_LAYER) };
            // The parts of the stroke left and right of the clear channel.
            for (t0, t1) in [(0.0, run.min(clear.0 - sx)), ((clear.1 - sx).max(0.0), run)] {
                if t1 > t0 {
                    let kind = kind_for_primitive(&Primitive::Line { a: self.p(sx + t0, sy + t0), b: self.p(sx + t1, sy + t1) });
                    self.out.push(Part::new(kind, Some(PE_WEIGHT), Some(aci), layer));
                }
            }
            c += PE_STROKE_MM;
            n += 1;
        }
    }
    /// A filled dot of `radius` millimetres, as at a T.
    fn dot(&mut self, at: (f64, f64), radius: f64) {
        let kind = crate::project::dot_kind(self.p(at.0, at.1), radius * self.k);
        self.out.push(Part::new(kind, Some(THIN_WEIGHT), None, LAYER));
    }
    /// Text at `at`, rotated 90° (reading upwards) when `up`, fitted to `room` along its line.
    fn text(&mut self, at: (f64, f64), draw: TextDraw, value: &str, h: HAlign, up: bool, room: Option<f64>) {
        if value.is_empty() {
            return;
        }
        let (shown, wf) = ecad_electrical::pages::frames::fit(value, draw.mm, room);
        let at = self.p(at.0, at.1);
        let pt = Vec3::new(at.x, at.y, 0.0);
        let kind = EntityKind::Text(Text {
            insert: pt,
            align_pt: Some(pt),
            height: draw.mm * self.k,
            value: shown,
            rotation: if up { FRAC_PI_2 } else { 0.0 },
            width_factor: wf,
            oblique: 0.0,
            style: draw.style.into(),
            halign: h,
            valign: VAlign::Middle,
            backwards: false,
            upside_down: false,
        });
        self.out.push(Part::new(kind, draw.weight, None, LAYER));
    }
    /// [`Pen::text`] that goes to `to` when it is clicked in a PDF.
    #[allow(clippy::too_many_arguments)]
    fn reference(&mut self, at: (f64, f64), draw: TextDraw, value: &str, up: bool, room: Option<f64>, to: Option<(PageId, Pt)>) {
        let from = self.out.len();
        self.text(at, draw, value, HAlign::Center, up, room);
        crate::pages::frame::go(self.out.get_mut(from..), to.map(Goes::spot).as_ref());
    }
    /// A value, or the `?` box about `at` when it is missing.
    fn value(&mut self, doc: &Document, at: (f64, f64), draw: TextDraw, value: Option<&str>, h: HAlign, room: Option<f64>) {
        match value.map(str::trim).filter(|v| !v.is_empty()) {
            Some(v) => self.text(at, draw, v, h, true, room),
            None => {
                let s = (draw.mm + 1.4).max(2.4);
                let y = match h {
                    HAlign::Right => at.1 - s,
                    HAlign::Center => at.1 - s / 2.0,
                    _ => at.1,
                };
                let (lo, hi) = (self.p(at.0 - s / 2.0, y), self.p(at.0 + s / 2.0, y + s));
                self.out.extend(crate::pages::generated::missing_mark(doc, lo, hi, self.k, draw));
            }
        }
    }
}

/// The text looks a strip page draws with.
struct Draws {
    tag: TextDraw,
    table: TextDraw,
    /// A terminal's number or label (its own kind, `PointLabel`).
    point: TextDraw,
    /// The strip's location in the tag box (`LocationLabel`).
    location: TextDraw,
    reference: TextDraw,
    wire: TextDraw,
    cable: TextDraw,
    description: TextDraw,
    /// A cable's line; its bar is twice as heavy.
    cable_weight: u16,
}

/// The content of sheet `i` of graphic `connection_points` page `page` (paper millimetres, sheet origin at
/// `x0`) and its lines: its strip's columns that fall on this sheet. O(rows of that strip + what it draws).
pub(crate) fn content(doc: &Document, page: PageId, input: &FrameInput, i: usize, x0: f64, o: &ReportPages) -> (Vec<Part>, Vec<Line>) {
    let (l, b, r, t) = ecad_electrical::pages::generated::area(input);
    let mut pen = Pen { k: unit_scale(input.unit), x0, out: Vec::new(), lines: Vec::new() };
    // Sizes and fonts only: the parts take their colours from the frame.
    let draws = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    let draw = |kind| ecad_drawing_style::text::fonts::text_draw_of(&draws, kind, input.unit);
    let g = o.sheets.strips.geometry;
    let heading = draw(TextKind::TableHeading);
    let lk = Draws {
        tag: TextDraw { mm: heading.mm * g.tag_scale, ..heading },
        table: draw(TextKind::Table),
        point: draw(TextKind::PointLabel),
        location: draw(TextKind::LocationLabel),
        reference: draw(TextKind::Reference),
        wire: draw(TextKind::WireLabel),
        cable: draw(TextKind::CableText),
        description: draw(TextKind::Description),
        cable_weight: draws.cable_weight,
    };
    // A short area scales the leads (texts keep their heights), and has its band in the middle: cables are on both sides.
    let short = t - b < SCALE_BELOW_MM;
    let f = if short { ((t - b) / FULL_AREA_MM).clamp(0.5, 1.0) } else { 1.0 };
    let yc = if short { (t + b) / 2.0 } else { t - g.band_y };
    let lead = g.lead * f;
    match sheet_at(doc, page, o, i) {
        Err(()) => {
            pen.rect((l, yc - g.body / 2.0), (l + g.tagbox, yc + g.body / 2.0));
            let (lo, hi) = (pen.p(l + 1.0, yc - 3.0), pen.p(l + g.tagbox - 1.0, yc + 3.0));
            pen.out.extend(crate::pages::generated::missing_mark(doc, lo, hi, pen.k, lk.table));
        }
        Ok(None) => pen.text((l, yc), lk.table, Language::of(doc).say(NO_STRIPS), HAlign::Left, false, Some(r - l)),
        Ok(Some((s, j, _))) => {
            let avail = page_avail(doc, page, o);
            let frame = Frame {
                l,
                b,
                t,
                yc,
                lead,
                target_mm: if short { SHORT_TARGET_MM } else { TARGET_MM },
                x_first: l + g.tagbox + TAG_GAP_MM,
                shows: shows_of(doc, page),
            };
            draw_strip(doc, &mut pen, s, j, avail, &g, &frame, &lk, &o.rows);
        }
    }
    (pen.out, pen.lines)
}

/// Where a strip sheet is drawn.
struct Frame {
    l: f64,
    b: f64,
    t: f64,
    /// The band's centre line.
    yc: f64,
    lead: f64,
    /// Room for a target's text at a lead's end.
    target_mm: f64,
    /// The left edge of the first column.
    x_first: f64,
    /// What the page shows besides the strip (its options, the page's own else the project's).
    shows: Shows,
}

/// A drawn column on this sheet.
struct Placed<'a> {
    col: Col<'a>,
    x: f64,
    w: f64,
}

impl Placed<'_> {
    fn cx(&self) -> f64 {
        self.x + self.w / 2.0
    }
}

/// The x of lead `k` of `n` in a column centred at `cx`.
fn lead_x(cx: f64, k: usize, n: usize) -> f64 {
    if n < 2 {
        cx
    } else if k == 0 {
        cx - LEAD_OFFSET_MM
    } else {
        cx + LEAD_OFFSET_MM
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_strip(doc: &Document, pen: &mut Pen, s: &StripData, j: usize, avail: f64, g: &Geometry, fr: &Frame, lk: &Draws, o: &ReportModels) {
    let (cols, blocks) = columns(s, g);
    let sheets = paginate(&blocks, avail);
    let (b0, b1) = sheets.get(j).copied().unwrap_or((0, 0));
    let c0 = blocks.get(b0).map_or(cols.len(), |b| b.first);
    let c1 = if b1 > b0 { blocks.get(b1 - 1).map_or(c0, |b| b.end) } else { c0 };
    let mut placed: Vec<Placed<'_>> = Vec::with_capacity(c1.saturating_sub(c0));
    let mut x = fr.x_first;
    let mut accessories = cols.iter().take(c0).filter(|(c, _)| matches!(c, Col::Gap(_))).count();
    for (col, w) in cols.get(c0..c1).unwrap_or_default() {
        // A terminal with the leads of both its sides; an accessory as high as the band.
        let (of, high) = match col {
            Col::Block(row, _) => (LineOf::Terminal { strip: s.component, row: *row }, g.body / 2.0 + fr.lead),
            Col::Gap(_) => {
                accessories += 1;
                (LineOf::Accessory { strip: s.component, nth: accessories - 1 }, g.body / 2.0)
            }
        };
        let (a, b) = (pen.p(x, fr.yc - high), pen.p(x + w, fr.yc + high));
        add_line(&mut pen.lines, of, a, b);
        placed.push(Placed { col: *col, x, w: *w });
        x += w;
    }
    let style = doc.settings().reference_style();
    let (half, yc) = (g.body / 2.0, fr.yc);
    // The strip tag box.
    tag_box(Language::of(doc), pen, s, g, fr, lk);
    let bridge_lines = s.bridge_lines();
    let lanes = BarLanes::of(s, &bridge_lines, g, yc);
    // Bodies, labels, leads.
    let mut in_leads: Vec<(f64, &SideCell)> = Vec::new();
    let mut out_leads: Vec<(f64, &SideCell)> = Vec::new();
    for p in &placed {
        match p.col {
            Col::Gap(acc) => gap(Language::of(doc), pen, acc, p, g, yc, s, lk),
            Col::Block(_, r) => {
                let up = ecad_electrical::terminal_strips::raise(r);
                let (bot, top) = (yc - half + up, yc + half + up);
                let cx = p.cx();
                if r.spare() {
                    pen.dashed_rect((p.x, bot), (p.x + p.w, top));
                } else {
                    pen.rect((p.x, bot), (p.x + p.w, top));
                }
                if r.pe {
                    pen.pe_stripes((p.x, bot), (p.x + p.w, top), (cx - 2.4, cx + 3.0));
                }
                // Label (with a fuse's rating) and the terminal's own place, rotated.
                let label = match (&r.rating, r.breaks()) {
                    (Some(rt), true) => format!("{} {rt}", r.shown),
                    _ => r.shown.clone(),
                };
                // Every level's label at one height, below the jumper bars.
                // A fuse stands under its number; with bars at its clamps, between them, its number beside it.
                let beside = lanes.between.filter(|_| r.breaks());
                let (mid, room) = match beside {
                    Some((lo, hi)) => ((lo + hi) / 2.0, hi - lo),
                    None if r.breaks() => (yc + up + g.body * 0.2, g.body * 0.55),
                    None => (yc, g.body * 0.9),
                };
                let (left, right) = if beside.is_some() { (BESIDE_BREAK_MM, BESIDE_BREAK_MM) } else { (1.2, 2.0) };
                pen.text((cx - left, mid), lk.point, &label, HAlign::Center, true, Some(room));
                if let Some(place) = &r.place {
                    pen.reference((cx + right, mid), lk.reference, &place.text(style), true, Some(room.min(g.body * 0.55)), r.go);
                }
                if r.breaks() {
                    // A fuse a 3 × 6 mm box on a line, a disconnect a slanted stroke. With bars, the line runs from
                    // clamp to clamp, so a bar's dot is on its own clamp's side of the break.
                    let (y0, y1) = if beside.is_some() { (mid - 5.0, mid + 5.0) } else { (bot + 1.0, yc + up - 1.0) };
                    if beside.is_some() {
                        pen.line((cx, bot), (cx, y0));
                        pen.line((cx, y1), (cx, top));
                    }
                    if r.ty.key == ecad_electrical::symbols::StarterKey::TerminalBlockFuse {
                        let m = (y0 + y1) / 2.0;
                        pen.line((cx, y0), (cx, y1));
                        pen.rect((cx - 1.5, m - 3.0), (cx + 1.5, m + 3.0));
                    } else {
                        pen.line((cx, y0), (cx, y0 + 2.0));
                        pen.line((cx - 1.5, y0 + 2.0), (cx + 1.5, y1 - 2.0));
                        pen.line((cx, y1 - 2.0), (cx, y1));
                    }
                }
                if s.acc.markers.contains(&r.label) && ecad_electrical::terminal_strips::first_of_label(s, r) {
                    pen.rect((cx - 1.5, top), (cx + 1.5, top + 1.5));
                }
                if r.free {
                    pen.text((cx, top + 2.0), lk.table, "\u{2014}", HAlign::Center, false, None);
                    pen.text((cx, bot - 2.0), lk.table, "\u{2014}", HAlign::Center, false, None);
                }
                if r.connection_point.is_none() {
                    continue;
                }
                side(doc, pen, &r.side(1), cx, top, fr.yc + half + fr.lead, true, fr, lk);
                side(doc, pen, &r.side(2), cx, bot, fr.yc - half - fr.lead, false, fr, lk);
                for (clamp, leads) in [(1, &mut in_leads), (2, &mut out_leads)] {
                    let on = r.side(clamp);
                    let n = on.len().min(MAX_LEADS_PER_SIDE);
                    for (k, c) in on.into_iter().take(MAX_LEADS_PER_SIDE).enumerate() {
                        if c.cable.is_some() {
                            leads.push((lead_x(cx, k, n), c));
                        }
                    }
                }
            }
        }
    }
    level_boxes(pen, &placed, g, yc);
    jumper_bars(pen, &placed, s, g, &lanes);
    potentials(pen, &placed, true, g, yc, lk);
    potentials(pen, &placed, false, g, yc, lk);
    bridges(pen, &placed, &bridge_lines, g, &lanes, lk);
    if fr.shows.end_devices {
        let cx = ecad_electrical::reports::PageCx::of(doc);
        for (clamp, up) in [(1, true), (2, false)] {
            // Each column's far device on this clamp, in drawing order (its first lead that reaches one); a column
            // with none, or a gap, breaks a run.
            let ends: Vec<(f64, Option<(DeviceId, WireId)>)> = placed
                .iter()
                .map(|p| match p.col {
                    Col::Block(_, r) => (p.cx(), r.side(clamp).iter().find_map(|c| c.far.zip(c.conductor))),
                    Col::Gap(_) => (p.cx(), None),
                })
                .collect();
            end_devices(doc, pen, &ends, up, g, fr, lk, o, &cx);
        }
    }
    if fr.shows.cable_box {
        cables(doc, pen, &cols, c0, &in_leads, true, g, fr, lk, o);
        cables(doc, pen, &cols, c0, &out_leads, false, g, fr, lk, o);
    }
}

/// The tag box left of the first column.
fn tag_box(lang: Language, pen: &mut Pen, s: &StripData, g: &Geometry, fr: &Frame, lk: &Draws) {
    let (x0, x1) = (fr.l, fr.l + g.tagbox);
    let (y0, y1) = (fr.yc - g.body / 2.0 - 4.0, fr.yc + g.body / 2.0 + 4.0);
    pen.rect((x0, y0), (x1, y1));
    let room = Some(y1 - y0 - 2.0);
    pen.text((x0 + g.tagbox * 0.3, fr.yc), lk.tag, &s.tag, HAlign::Center, true, room);
    let loc = s.location.clone().unwrap_or_else(|| MISSING.into());
    pen.text((x0 + g.tagbox * 0.62, fr.yc), lk.location, &loc, HAlign::Center, true, room);
    pen.text((x0 + g.tagbox * 0.85, fr.yc), lk.description, &lang.said(&s.counts()), HAlign::Center, true, room);
    // The lanes the band uses: jumper bars in its upper half and wire bridges in its lower; at a fuse, each in its clamp's.
    if !s.acc.jumper_bars.is_empty() {
        pen.text((x0, y1 + 2.0), lk.description, lang.say("jumper bars \u{25b8}"), HAlign::Left, false, Some(g.tagbox));
    }
    if s.rows.iter().any(|r| !r.bridges.is_empty()) {
        pen.text((x0, y0 - 2.0), lk.description, lang.say("bridges \u{25b8}"), HAlign::Left, false, Some(g.tagbox));
    }
}

/// A gap accessory's column.
fn gap(lang: Language, pen: &mut Pen, acc: &Acc, p: &Placed<'_>, g: &Geometry, yc: f64, s: &StripData, lk: &Draws) {
    let half = g.body / 2.0;
    match acc {
        Acc::Gap(GapItem::EndStop) => {
            let (y0, y1) = (yc - half - 2.0, yc + half + 2.0);
            pen.bar((p.x + 0.25, y0), (p.x + 1.25, y1));
            pen.bar((p.x + 1.75, y0), (p.x + 2.75, y1));
        }
        Acc::Gap(GapItem::EndPlate) => pen.bar((p.x + 0.25, yc - half), (p.x + p.w - 0.25, yc + half)),
        Acc::Gap(GapItem::Partition) => pen.bar((p.x + 0.4, yc - half - 3.0), (p.x + p.w - 0.4, yc + half + 3.0)),
        // Any other part says what it is.
        Acc::Gap(GapItem::TestPlug | GapItem::ShieldClamp | GapItem::Custom(_)) => {
            pen.rect((p.x + 0.4, yc - half), (p.x + p.w - 0.4, yc + half));
            pen.text((p.cx(), yc), lk.description, &lang.said(&acc.words()), HAlign::Center, true, Some(g.body - 2.0));
        }
        Acc::Gap(GapItem::StripLabel) | Acc::Marker => {
            pen.rect((p.x + 0.5, yc - half * 0.8), (p.x + p.w - 0.5, yc + half * 0.8));
            pen.text((p.cx(), yc), lk.description, &s.tag, HAlign::Center, true, Some(g.body * 0.75));
        }
    }
}

/// One clamp's leads of a column (`up`: clamp 1, drawn above the strip): lead, dot, wire number, a cable core's colour
/// (else its label), target. A cabled lead's target keeps clear of its cable's bar.
#[allow(clippy::too_many_arguments)]
fn side(doc: &Document, pen: &mut Pen, cells: &[&SideCell], cx: f64, from: f64, to: f64, up: bool, fr: &Frame, lk: &Draws) {
    let n = cells.len().min(MAX_LEADS_PER_SIDE);
    let lead = (to - from).abs();
    for (k, c) in cells.iter().take(MAX_LEADS_PER_SIDE).enumerate() {
        let x = lead_x(cx, k, n);
        pen.line((x, from), (x, to));
        pen.dot((x, from), DOT_MM);
        let core = c.colour.as_deref().or(c.core.as_deref());
        // A lead drawn on to its cable's bar: its target sits beside it; past the targets is the bar, or an end device.
        let cabled = c.cable.is_some() && fr.shows.cable_box;
        let named = c.cable.is_some() && fr.shows.core_colours;
        let short = cabled || fr.shows.end_devices;
        // A cable core the project does not number prints its colour only (no missing mark).
        let number = c.number_said().map(|t| Language::of(doc).said(&t));
        let numbered = number.as_deref() != Some("");
        if up {
            if numbered {
                pen.value(doc, (x - 1.0, from + 1.5), lk.wire, number.as_deref(), HAlign::Left, Some(lead * 0.45));
            }
            if named {
                pen.value(doc, (x + 1.0, from + lead * 0.55), lk.cable, core, HAlign::Left, Some(lead * 0.4));
            }
            let room = (fr.t - to - 2.0).clamp(5.0, if short { fr.target_mm } else { IN_TARGET_MM });
            let tx = if cabled { x - 1.0 } else { x };
            pen.value(doc, (tx, to + 1.0), lk.reference, c.target.as_deref(), HAlign::Left, Some(room));
        } else {
            if numbered {
                pen.value(doc, (x - 1.0, from - 1.5), lk.wire, number.as_deref(), HAlign::Right, Some(lead * 0.45));
            }
            if named {
                pen.value(doc, (x + 1.0, from - lead * 0.55), lk.cable, core, HAlign::Right, Some(lead * 0.4));
            }
            let tx = if cabled { x - 1.0 } else { x };
            pen.value(doc, (tx, to - 1.0), lk.reference, c.target.as_deref(), HAlign::Right, Some(fr.target_mm));
        }
    }
    if cells.len() > MAX_LEADS_PER_SIDE {
        let more = format!("+{}", cells.len() - MAX_LEADS_PER_SIDE);
        let y = if up { (to + 1.0 + IN_TARGET_MM).min(fr.t - 2.0) } else { to - 2.0 - fr.target_mm };
        pen.text((cx, y), lk.description, &more, HAlign::Center, false, None);
    }
}

/// One outline around the levels of a multi-level position (`ecad.level-box`), and the
/// internal bridges inside it.
fn level_boxes(pen: &mut Pen, placed: &[Placed<'_>], g: &Geometry, yc: f64) {
    let half = g.body / 2.0;
    let mut i = 0;
    while i < placed.len() {
        let Some(Col::Block(_, r)) = placed.get(i).map(|p| p.col) else {
            i += 1;
            continue;
        };
        let mut e = i + 1;
        while let Some(Col::Block(_, n)) = placed.get(e).map(|p| p.col) {
            if n.label != r.label {
                break;
            }
            e += 1;
        }
        if r.ty.multi()
            && let (Some(a), Some(z)) = (placed.get(i), placed.get(e - 1))
        {
            let top = placed
                .get(i..e)
                .unwrap_or_default()
                .iter()
                .filter_map(|p| if let Col::Block(_, x) = p.col { Some(ecad_electrical::terminal_strips::raise(x)) } else { None })
                .fold(0.0, f64::max);
            pen.rect((a.x - 0.5, yc - half - 0.8), (z.x + z.w + 0.5, yc + half + top + 0.8));
            // Internal bridges: levels of one group joined near the bottom.
            let mut groups: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
            for p in placed.get(i..e).unwrap_or_default() {
                if let Col::Block(_, x) = p.col
                    && let Some(gr) = x.internal_bridge
                {
                    groups.entry(gr).or_default().push(p.cx());
                }
            }
            for (k, xs) in groups.values().enumerate() {
                if let (Some(a), Some(z)) = (xs.first(), xs.last())
                    && xs.len() > 1
                {
                    let y = yc - half + 1.5 + k as f64 * 1.0;
                    pen.line_w((*a, y), (*z, y), BRIDGE_WEIGHT);
                }
            }
        }
        i = e;
    }
}

/// The heights a strip's jumper bars are drawn at, by side and lane.
struct BarLanes {
    clamp_1: Lanes,
    clamp_2: Lanes,
    /// The heights left between the two sides' bars, where a bar passes a terminal that breaks the net: its break and
    /// its number stand here.
    between: Option<(f64, f64)>,
    /// The wire bridges: in the band's lower half, or on a strip with `between` at their clamps, next inside the bars.
    bridges: BridgeLanes,
}

/// Where a strip's wire bridges are drawn.
enum BridgeLanes {
    /// All in the band's lower half.
    Lower(Lanes),
    /// Each at the clamps its wires land on.
    AtClamps { clamp_1: Lanes, clamp_2: Lanes },
}

/// One side's lanes: the first one's height, and each next one's from it.
struct Lanes {
    first: f64,
    pitch: f64,
}

impl BarLanes {
    /// One group in the band's upper half, clear of the numbers; on a strip with a bar or a wire bridge past a fuse or
    /// disconnect terminal, clamp 1's along the band's top edge and clamp 2's along its bottom edge.
    fn of(s: &StripData, bridge_lines: &[BridgeLine], g: &Geometry, yc: f64) -> BarLanes {
        let half = g.body / 2.0;
        let pitch = |lanes: usize, most: f64, room: f64| most.min(room / lanes.max(1) as f64);
        let breaks = |rows: Option<(usize, usize)>| rows.is_some_and(|(a, z)| s.rows.get(a..=z).unwrap_or_default().iter().any(BlockRow::breaks));
        let bridge_rows = |b: &BridgeLine| b.points.first().zip(b.points.last()).map(|(a, z)| (a.0, z.0));
        if !s.acc.jumper_bars.iter().any(|l| breaks(l.rows())) && !bridge_lines.iter().any(|b| breaks(bridge_rows(b))) {
            let lanes = s.acc.jumper_bars.iter().map(|l| l.lane).max().unwrap_or(0);
            let one =
                || Lanes { first: yc + JUMPER_BAR_FIRST_MM, pitch: pitch(lanes, g.jumper_bar_gap, (half - 1.0 - JUMPER_BAR_FIRST_MM).max(1.0)) };
            return BarLanes {
                clamp_1: one(),
                clamp_2: one(),
                between: None,
                bridges: BridgeLanes::Lower(Lanes { first: yc - JUMPER_BAR_FIRST_MM, pitch: -g.jumper_bar_gap }),
            };
        }
        // How many lanes each side's bars use, and its bridges.
        let on = |points: &[(usize, BarSide)], side: BarSide| points.iter().any(|p| p.1 == side);
        let bars = |side: BarSide| s.acc.jumper_bars.iter().filter(|l| on(&s.bar_points(l), side)).map(|l| l.lane + 1).max().unwrap_or(0);
        let bridges = |side: BarSide| bridge_lines.iter().filter(|b| on(&b.points, side)).map(|b| b.lane + 1).max().unwrap_or(0);
        // Levels stand higher than one another: clamp 2's bars are inside the highest one's body.
        let raised = s.rows.iter().map(ecad_electrical::terminal_strips::raise).fold(0.0, f64::max);
        let (top, bottom) = (yc + half - CLAMP_BAR_EDGE_MM, yc - half + raised + CLAMP_BAR_EDGE_MM);
        let lanes = |side: BarSide, first: f64, inwards: f64| {
            let room = ((first - yc).abs() - BREAK_HALF_MM).max(0.5);
            let (bars, bridges) = (bars(side), bridges(side));
            let last = (bars + bridges).checked_sub(1);
            let pitch = pitch(last.unwrap_or(0), CLAMP_BAR_LANE * g.jumper_bar_gap, room) * inwards;
            let inner = last.map_or(first - inwards * (CLAMP_BAR_EDGE_MM - 1.0), |n| first + n as f64 * pitch + inwards * (DOT_MM + 0.3));
            (Lanes { first, pitch }, Lanes { first: first + bars as f64 * pitch, pitch }, inner)
        };
        let (clamp_1, bridges_1, hi) = lanes(BarSide::Clamp1, top, -1.0);
        let (clamp_2, bridges_2, lo) = lanes(BarSide::Clamp2, bottom, 1.0);
        BarLanes { clamp_1, clamp_2, between: Some((lo, hi)), bridges: BridgeLanes::AtClamps { clamp_1: bridges_1, clamp_2: bridges_2 } }
    }

    fn y(&self, side: BarSide, lane: usize) -> f64 {
        let l = if side == BarSide::Clamp1 { &self.clamp_1 } else { &self.clamp_2 };
        l.first + lane as f64 * l.pitch
    }
}

/// Jumper bars, each on a line of its own with a dot on every terminal it joins, at the clamp it joins where the
/// terminal breaks the net: solid past other levels, dashed past a skipped terminal of a level it names, with a stub
/// where it runs on to another sheet. A bar that joins clamp 1 of one terminal and clamp 2 of another steps from one
/// side to the other between them.
fn jumper_bars(pen: &mut Pen, placed: &[Placed<'_>], s: &StripData, g: &Geometry, lanes: &BarLanes) {
    let blocks: Vec<(usize, u32, f64)> =
        placed.iter().filter_map(|p| if let Col::Block(i, r) = p.col { Some((i, r.level, p.cx())) } else { None }).collect();
    let (Some(lo), Some(hi)) = (blocks.first(), blocks.last()) else { return };
    for l in &s.acc.jumper_bars {
        let Some((first, last)) = l.rows().filter(|(first, last)| *last >= lo.0 && *first <= hi.0) else { continue };
        let points = s.bar_points(l);
        let side_from = |row: usize| points.iter().find(|(i, _)| *i >= row).map_or(BarSide::Clamp1, |p| p.1);
        let mut leg = |from: (f64, BarSide), to: (f64, BarSide), skips: bool| {
            let (a, b) = (lanes.y(from.1, l.lane), lanes.y(to.1, l.lane));
            step_run(pen, (from.0, a), (to.0, b), g, skips);
        };
        // Where the line has got to, and whether it has skipped a terminal since.
        let mut at = (first < lo.0).then(|| (lo.2 - JUMPER_BAR_STUB_MM, side_from(lo.0)));
        let mut skips = false;
        let mut dots = Vec::new();
        for (i, level, x) in blocks.iter().filter(|(i, ..)| first <= *i && *i <= last) {
            if l.joins(*i) {
                for (_, side) in points.iter().filter(|p| p.0 == *i) {
                    if let Some(from) = at {
                        leg(from, (*x, *side), skips);
                    }
                    dots.push((*x, lanes.y(*side, l.lane)));
                    (at, skips) = (Some((*x, *side)), false);
                }
            } else if l.names_level(*level) {
                skips = true;
            }
        }
        if last > hi.0
            && let Some(from) = at
        {
            let to = side_from(hi.0 + 1);
            let end = if to == from.1 { hi.2 + JUMPER_BAR_STUB_MM } else { hi.2 + g.bar_step() + JUMPER_BAR_STUB_MM / 2.0 };
            leg(from, (end, to), skips);
        }
        for d in dots {
            pen.dot(d, DOT_MM);
        }
    }
}

/// The potential's name over each run of neighbouring terminals that carry it (`up`: clamp 1's, above the band), a line
/// from the name to the run's last terminal. Below the band, only where clamp 2 carries another potential than clamp 1.
fn potentials(pen: &mut Pen, placed: &[Placed<'_>], up: bool, g: &Geometry, yc: f64, lk: &Draws) {
    let raise = |p: &Placed<'_>| if let Col::Block(_, r) = p.col { ecad_electrical::terminal_strips::raise(r) } else { 0.0 };
    let clear = lk.wire.mm / 2.0 + POTENTIAL_GAP_MM;
    let y = if up { yc + g.body / 2.0 + placed.iter().map(raise).fold(0.0, f64::max) + clear } else { yc - g.body / 2.0 - clear };
    let named = |p: &Placed<'_>| match p.col {
        Col::Block(_, r) if up => r.potentials[0].clone(),
        Col::Block(_, r) => r.potentials[1].clone().filter(|p| r.potentials[0].as_ref() != Some(p)),
        Col::Gap(_) => None,
    };
    // The space between a column's leads (with the wire number left of each) and the next column's.
    let leads = |p: &Placed<'_>| match p.col {
        Col::Block(_, r) if r.side(if up { 1 } else { 2 }).len() > 1 => LEAD_OFFSET_MM,
        _ => 0.0,
    };
    let after = |p: &Placed<'_>| p.cx() + leads(p) + 0.8;
    let before = |p: &Placed<'_>| p.cx() - leads(p) - 1.4 - lk.wire.mm / 2.0;
    let mut i = 0;
    while let Some(p) = placed.get(i) {
        let Some(name) = named(p) else {
            i += 1;
            continue;
        };
        let run = placed.get(i..).unwrap_or_default().iter().take_while(|q| named(q).as_ref() == Some(&name)).count();
        let room = (p.x + p.w).max(after(p) + 1.0) - after(p) + (p.cx() - p.x - 1.4 - lk.wire.mm / 2.0).max(0.0);
        pen.text((after(p), y), lk.wire, &name, HAlign::Left, false, Some(room));
        // The line on from the name, open at each lead so that it never reads as joined to one.
        let wide = (name.chars().count() as f64 * lk.wire.mm * ecad_electrical::pages::frames::CHAR_WIDTH).min(room);
        for (k, w) in placed.get(i..i + run).unwrap_or_default().windows(2).enumerate() {
            if let [a, b] = w {
                let from = if k == 0 { after(a) + wide + 0.6 } else { after(a) };
                if before(b) > from {
                    pen.line((from, y), (before(b), y));
                }
            }
        }
        if run > 1
            && let Some(z) = placed.get(i + run - 1)
        {
            // It ends in a tick past the last terminal's leads.
            let x = after(z) + 1.5;
            pen.line((after(z), y), (x, y));
            pen.line((x, y), (x, if up { y - 1.0 } else { y + 1.0 }));
        }
        i += run;
    }
}

/// A line on from `a` to `b`: straight at one height, else stepped just past `a`'s terminal.
fn step_run(pen: &mut Pen, a: (f64, f64), b: (f64, f64), g: &Geometry, skips: bool) {
    if a.1 == b.1 {
        return pen.run(a, b, skips);
    }
    let x = a.0 + g.bar_step();
    pen.run(a, (x, a.1), skips);
    pen.run((x, a.1), (x, b.1), skips);
    pen.run((x, b.1), b, skips);
}

/// The wire bridges, each on a line of its own with its group's number and a dot on every terminal it joins: in the band's
/// lower half, or at the clamps its wires land on where the strip's lines pass a terminal that breaks the net.
fn bridges(pen: &mut Pen, placed: &[Placed<'_>], lines: &[BridgeLine], g: &Geometry, lanes: &BarLanes, lk: &Draws) {
    let columns: BTreeMap<usize, f64> = placed.iter().filter_map(|p| if let Col::Block(i, _) = p.col { Some((i, p.cx())) } else { None }).collect();
    for l in lines {
        let height = |side: BarSide| match (&lanes.bridges, side) {
            (BridgeLanes::Lower(at), _) => at.first + (l.group.saturating_sub(1) % g.bridge_lanes()) as f64 * at.pitch,
            (BridgeLanes::AtClamps { clamp_1: at, .. }, BarSide::Clamp1) | (BridgeLanes::AtClamps { clamp_2: at, .. }, BarSide::Clamp2) => {
                at.first + l.lane as f64 * at.pitch
            }
        };
        let points: Vec<(f64, f64)> = l.points.iter().filter_map(|(i, side)| Some((*columns.get(i)?, height(*side)))).collect();
        for w in points.windows(2) {
            if let [a, b] = w {
                step_run(pen, *a, *b, g, false);
            }
        }
        if let Some((x, y)) = points.first() {
            pen.text((x - 0.8, *y), lk.description, &l.group.to_string(), HAlign::Right, false, None);
        }
        for at in points {
            pen.dot(at, DOT_MM);
        }
    }
}

/// End devices beyond one clamp's targets (`up`: clamp 1's, above the strip): one box per run of neighbouring columns
/// whose leads go to the same device, spanning them, with the device's tag and the place where that end is drawn.
#[allow(clippy::too_many_arguments)]
fn end_devices(
    doc: &Document, pen: &mut Pen, ends: &[(f64, Option<(DeviceId, WireId)>)], up: bool, g: &Geometry, fr: &Frame, lk: &Draws, o: &ReportModels,
    cx: &ecad_electrical::reports::PageCx,
) {
    let d = if up { 1.0 } else { -1.0 };
    let near = fr.yc + d * (g.body / 2.0 + fr.lead + 1.0 + fr.target_mm);
    let far = near + d * END_BOX_H_MM;
    let (lo, hi) = (near.min(far), near.max(far));
    let mut i = 0;
    while let Some((x_first, end)) = ends.get(i) {
        let Some((dev, w)) = end else {
            i += 1;
            continue;
        };
        let mut e = i + 1;
        while ends.get(e).is_some_and(|(_, n)| n.is_some_and(|(nd, _)| nd == *dev)) {
            e += 1;
        }
        let x_last = ends.get(e - 1).map_or(*x_first, |(x, _)| *x);
        let (x0, x1) = (x_first - g.pitch * 0.45, x_last + g.pitch * 0.45);
        pen.rect((x0, lo), (x1, hi));
        let room = Some((x1 - x0 - 1.0).max(1.0));
        let mid = (x0 + x1) / 2.0;
        let tag = o.device(*dev).map(|r| r.tag.clone());
        pen.value(doc, (mid, lo + (hi - lo) * 0.68), lk.cable, tag.as_deref(), HAlign::Center, room);
        if let Some((place, to)) = ecad_electrical::terminal_strips::pages::far_place(doc, *w, *dev, cx) {
            pen.reference((mid, lo + (hi - lo) * 0.3), lk.reference, &place, false, room, Some(to));
        }
        i = e;
    }
}

/// One clamp's cable bars (`up`: clamp 1's, above the strip; else clamp 2's, below it), in lanes past that side's
/// targets, one box per bar with the cable's tag, part number and description, and an arrow away from the strip to the
/// far devices, each with its tag, description and location. A cable is drawn on the side its cores land on.
#[allow(clippy::too_many_arguments)]
fn cables(
    doc: &Document, pen: &mut Pen, cols: &[(Col<'_>, f64)], c0: usize, leads: &[(f64, &SideCell)], up: bool, g: &Geometry, fr: &Frame, lk: &Draws,
    o: &ReportModels,
) {
    // Per cable on this sheet and side: first and last lead x, its far devices.
    let mut bars: BTreeMap<CableId, (f64, f64, Option<String>, BTreeSet<DeviceId>)> = BTreeMap::new();
    for (x, c) in leads {
        let Some((k, tag)) = &c.cable else { continue };
        let e = bars.entry(*k).or_insert((*x, *x, tag.clone(), BTreeSet::new()));
        e.0 = e.0.min(*x);
        e.1 = e.1.max(*x);
        e.3.extend(c.far);
    }
    if bars.is_empty() {
        return;
    }
    // Lanes: greedy by first lead, then tag (stable).
    let mut order: Vec<(CableId, f64, f64, Option<String>, BTreeSet<DeviceId>)> = bars.into_iter().map(|(k, (a, b, t, f))| (k, a, b, t, f)).collect();
    order.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.3.cmp(&b.3)).then(a.0.cmp(&b.0)));
    let mut lane_end: Vec<f64> = Vec::new();
    let mut lanes: Vec<usize> = Vec::with_capacity(order.len());
    for (_, a, b, _, _) in &order {
        let lane = match lane_end.iter().position(|e| *e < a - 0.1) {
            Some(i) => i,
            None if lane_end.len() < MAX_CABLE_LANES => {
                lane_end.push(f64::NEG_INFINITY);
                lane_end.len() - 1
            }
            None => MAX_CABLE_LANES - 1,
        };
        if let Some(e) = lane_end.get_mut(lane) {
            *e = e.max(*b);
        }
        lanes.push(lane);
    }
    // Away from the strip: up for clamp 1, down for clamp 2.
    let d = if up { 1.0 } else { -1.0 };
    let half = g.body / 2.0;
    let leads_end = fr.yc + d * (half + fr.lead);
    // Past the targets, and past the end devices' boxes when they are shown.
    let devices = if fr.shows.end_devices { END_BOX_H_MM + 1.0 } else { 0.0 };
    let bar0 = leads_end + d * (1.0 + fr.target_mm + devices + g.bar);
    let used = lane_end.len().max(1);
    // The box past the last lane, kept inside the area with the largest registry values.
    let keep = |y: f64, margin: f64| if up { y.min(fr.t - margin) } else { y.max(fr.b + margin) };
    let near = keep(bar0 + d * ((used - 1) as f64 * g.cable_gap + 3.0), 8.0);
    let far_edge = keep(near + d * g.cable_box.1, 4.0);
    let (box_lo, box_hi) = (near.min(far_edge), near.max(far_edge));
    // A cable already on an earlier sheet of this strip, on this side, says `(cont.)`.
    let clamp = if up { 1 } else { 2 };
    let earlier: BTreeSet<CableId> = cols
        .get(..c0)
        .unwrap_or_default()
        .iter()
        .filter_map(|(c, _)| if let Col::Block(_, r) = c { Some(r) } else { None })
        .flat_map(|r| r.side(clamp).into_iter().filter_map(|c| c.cable.as_ref().map(|(k, _)| *k)))
        .collect();
    for ((k, a, b, tag, far), lane) in order.iter().zip(&lanes) {
        let y = bar0 + d * *lane as f64 * g.cable_gap;
        // Each core's lead runs on past its target to the bar.
        for (x, _) in leads.iter().filter(|(_, c)| c.cable.as_ref().is_some_and(|(ck, _)| ck == k)) {
            pen.line((*x, leads_end), (*x, y));
        }
        pen.line_w((*a - 1.0, y), (*b + 1.0, y), lk.cable_weight.saturating_mul(2));
        // The box past the bar's first lead, joined to the bar.
        let (bx0, bx1) = (a - g.cable_box.0 / 2.0, a + g.cable_box.0 / 2.0);
        pen.line((*a, y), (*a, near));
        pen.rect((bx0, box_lo), (bx1, box_hi));
        let room = Some(box_hi - box_lo - 2.0);
        let mid = (box_hi + box_lo) / 2.0;
        let row = o.cable_row(*k);
        let tag_text = match tag.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) if earlier.contains(k) => Some(Language::of(doc).said(&continued(t.to_string()))),
            Some(t) => Some(t.to_string()),
            None => None,
        };
        pen.value(doc, (a - 2.5, mid), lk.cable, tag_text.as_deref(), HAlign::Center, room);
        let part = row.and_then(|r| r.manufacturer_part_no.as_deref());
        pen.value(doc, (*a, mid), lk.cable, part, HAlign::Center, room);
        // The cable's description (its own, else its type's), else its type's name when that says more than the part number.
        let said =
            clean(row.and_then(|r| r.description.as_deref())).or_else(|| clean(row.and_then(|r| r.kind.as_deref())).filter(|k| Some(*k) != part));
        if let Some(said) = said {
            pen.text((a + 2.5, mid), lk.cable, said, HAlign::Center, true, room);
        }
        // The arrow to the far devices, each with its tag, description and location.
        let ay = far_edge + d * 3.0;
        let fits = if up { ay + 2.0 < fr.t } else { ay - 2.0 > fr.b };
        if fits {
            pen.line((*a, far_edge), (*a, ay));
            pen.line((a - 0.8, ay - d * 1.2), (*a, ay));
            pen.line((a + 0.8, ay - d * 1.2), (*a, ay));
            let mut rows: Vec<&ecad_electrical::reports::DeviceRow> = far.iter().filter_map(|f| o.device(*f)).collect();
            rows.sort_by_key(|r| ecad_electrical::locations::natural_key(&r.tag));
            let room = Some((if up { fr.t - ay } else { ay - fr.b } - 1.0).max(2.0));
            let align = if up { HAlign::Left } else { HAlign::Right };
            // One line each for the tag, the description and the location, device after device, centred on the arrow.
            let mut lines: Vec<String> = Vec::new();
            for r in rows.iter().take(MAX_FAR_DEVICES) {
                lines.push(r.tag.clone());
                lines.extend(clean(r.description.as_deref()).map(String::from));
                lines.extend(ecad_electrical::terminal_strips::pages::far_location(doc, &r.location));
            }
            for (n, text) in lines.iter().enumerate() {
                let x = a + (n as f64 - (lines.len() as f64 - 1.0) / 2.0) * FAR_LINE_MM;
                pen.text((x, ay + d * 1.0), lk.cable, text, align, true, room);
            }
            if rows.len() > MAX_FAR_DEVICES {
                let x = a + (lines.len() as f64 / 2.0) * FAR_LINE_MM + 1.0;
                pen.text((x, ay + d * 1.0), lk.description, &format!("+{}", rows.len() - MAX_FAR_DEVICES), HAlign::Left, false, None);
            }
        }
    }
}

/// `s` trimmed, `None` when it is empty.
fn clean(s: Option<&str>) -> Option<&str> {
    s.map(str::trim).filter(|s| !s.is_empty())
}
