//! The engine half of [`ecad_electrical::pages::front`]: the cover's blocks drawn as parts in paper millimetres, in
//! the places [`ecad_electrical::pages::front::layout`] works out.

use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{EntityKind, Fill, FillPattern, HAlign};
use ecad_model::geometry::colour::ColourTable;
use ecad_model::{DefinitionId, Document, Primitive, Pt};

use crate::convert::kind_for_primitive;
use crate::pages::frame::{FrameInput, Part};
use ecad_electrical::checks::Sentence;
use ecad_electrical::defaults::cover::Block;
use ecad_electrical::defaults::pages as look;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::frames::LABEL_ACI;
use ecad_electrical::pages::front::*;
use ecad_model::look::TextDraw;
use ecad_model::registry::{Entry, Scope, resolve};
use {crate::pages::generated::Draw, ecad_electrical::pages::generated::LAYER};
use {crate::styles::draw::DrawStyles, ecad_model::look::TextKind};

/// The layer the screen-only outlines are drawn on (not printed).
const OVERLAY: &str = crate::convert::MARKER_LAYER;
/// `ecad.front.derived` and `ecad.front.typed` in ACI (blue, orange).
const DERIVED_ACI: u8 = 5;
const TYPED_ACI: u8 = 30;

/// A block's rectangle in paper millimetres: left, bottom, right, top.
type R = (f64, f64, f64, f64);

/// Dashed outline of `r` on the overlay layer, and its caption at the top right.
fn outline(d: &mut Draw, r: R, aci: u8, caption: &str, draw: TextDraw) {
    let (l, b, rr, t) = r;
    let dash = 3.0;
    let gap = 2.0;
    let mut seg = |a: (f64, f64), z: (f64, f64)| {
        let len = ((z.0 - a.0).powi(2) + (z.1 - a.1).powi(2)).sqrt();
        if !(len.is_finite() && len > 0.0) {
            return;
        }
        let n = ((len / (dash + gap)).ceil() as usize).min(2_000);
        for i in 0..n {
            let s0 = i as f64 * (dash + gap) / len;
            let s1 = ((i as f64 * (dash + gap) + dash) / len).min(1.0);
            let p = |s: f64| (a.0 + (z.0 - a.0) * s, a.1 + (z.1 - a.1) * s);
            let kind = kind_for_primitive(&Primitive::Line { a: d.p(p(s0).0, p(s0).1), b: d.p(p(s1).0, p(s1).1) });
            d.out.push(Part::new(kind, Some(d.thin), Some(aci), OVERLAY));
        }
    };
    seg((l, t), (rr, t));
    seg((rr, t), (rr, b));
    seg((rr, b), (l, b));
    seg((l, b), (l, t));
    if !caption.is_empty() {
        let before = d.out.len();
        d.text((rr - 2.0, t - 2.0), draw, caption, HAlign::Right, Some(aci), Some(rr - l - 4.0));
        for p in d.out.iter_mut().skip(before) {
            p.layer = OVERLAY;
        }
    }
}

/// A block's title and the thin rule under it; returns the y the block's content starts at.
fn title(d: &mut Draw, r: R, text: &str, draw: TextDraw, s: f64) -> f64 {
    let (l, _, rr, t) = r;
    let y = t - 6.5 * s;
    d.text((l + 4.0 * s, y), draw, text, HAlign::Left, None, Some(rr - l - 8.0 * s));
    let rule = y - 4.5 * s;
    d.line((l + 4.0 * s, rule), (rr - 4.0 * s, rule));
    rule - 5.5 * s
}

/// A swatch of the insulation colour in a thin ink outline; two colours as halves. The colour is a fill, which a colour
/// print keeps and a black and white one prints as its grey.
fn swatch(d: &mut Draw, table: &ColourTable, at: (f64, f64), w: f64, h: f64, colours: Option<&ecad_model::objects::wire::Colours>) {
    let colours = colours.map(|c| c.list()).unwrap_or_default();
    let share = w / colours.len().max(1) as f64;
    for i in 0..colours.len().max(1) {
        let x = at.0 + share * i as f64;
        d.rect((x, at.1 - h / 2.0), (x + share, at.1 + h / 2.0), ecad_electrical::cables::words::WIRE_WEIGHT, None);
        if let (Some(c), Some(part)) = (colours.get(i), d.out.last_mut()) {
            let shown = ecad_electrical::cables::words::drawn(table, *c, &ecad_model::palette::sheet::PAPER);
            part.kind.set_fill(Some(Fill { pattern: FillPattern::Solid, color: Color::True(crate::cables::draw::rgb(shown)), in_place: false }));
        }
    }
}

/// A definition's graphics fitted into the box `cell` (paper millimetres, centred).
fn symbol(d: &mut Draw, doc: &Document, def: DefinitionId, cell: R) {
    let Some(def) = doc.definitions().get(&def) else { return };
    let mut lo = (f64::INFINITY, f64::INFINITY);
    let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut grow = |p: Pt, r: f64| {
        if p.x.is_finite() && p.y.is_finite() && r.is_finite() {
            lo = (lo.0.min(p.x - r), lo.1.min(p.y - r));
            hi = (hi.0.max(p.x + r), hi.1.max(p.y + r));
        }
    };
    let graphics: Vec<&Primitive> = def.graphics.iter().map(|g| &g.shape).take(500).collect();
    for g in &graphics {
        match g {
            Primitive::Line { a, b } => {
                grow(*a, 0.0);
                grow(*b, 0.0);
            }
            Primitive::Polyline { vertices, .. } => vertices.iter().take(500).for_each(|v| grow(*v, 0.0)),
            Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius } => grow(*center, radius.abs()),
            _ => {}
        }
    }
    let (w, h) = (hi.0 - lo.0, hi.1 - lo.1);
    if !(w.is_finite() && h.is_finite()) || (w <= 0.0 && h <= 0.0) {
        return;
    }
    let (cl, cb, cr, ct) = cell;
    let k = ((cr - cl) / w.max(1e-9)).min((ct - cb) / h.max(1e-9));
    let k = if k.is_finite() { k } else { 1.0 };
    let (ox, oy) = ((cl + cr) / 2.0 - (lo.0 + w / 2.0) * k, (cb + ct) / 2.0 - (lo.1 + h / 2.0) * k);
    let map = |p: &Pt| Pt::new(p.x * k + ox, p.y * k + oy);
    for g in graphics {
        let mapped = match g {
            Primitive::Line { a, b } => {
                let (a, b) = (map(a), map(b));
                Primitive::Line { a: d.p(a.x, a.y), b: d.p(b.x, b.y) }
            }
            Primitive::Polyline { vertices, closed, bulges } => {
                // A uniform scale and shift: the arcs keep their bulges.
                let vertices = vertices.iter().take(500).map(&map).map(|v| d.p(v.x, v.y)).collect();
                Primitive::Polyline { vertices, closed: *closed, bulges: bulges.clone() }
            }
            Primitive::Arc { center, radius, start, end } => {
                let c = map(center);
                Primitive::Arc { center: d.p(c.x, c.y), radius: radius.abs() * k * d.k, start: *start, end: *end }
            }
            Primitive::Circle { center, radius } => {
                let c = map(center);
                Primitive::Circle { center: d.p(c.x, c.y), radius: radius.abs() * k * d.k }
            }
            _ => continue,
        };
        d.out.push(Part::new(kind_for_primitive(&mapped), Some(d.thin), None, LAYER));
    }
}

/// A drawn mark's cell glyph: a cable's slash, a continuation's arrow.
fn mark(d: &mut Draw, cell: &Cell, r: R) {
    let (l, b, rr, t) = r;
    let (cx, cy) = ((l + rr) / 2.0, (b + t) / 2.0);
    match cell {
        Cell::Cable => {
            d.line((l, cy), (rr, cy));
            d.line((cx - 3.0, b + 1.0), (cx + 3.0, t - 1.0));
        }
        Cell::Continuation => {
            d.line((l, cy), (rr - 3.0, cy));
            d.line((rr - 3.0, cy + 2.0), (rr, cy));
            d.line((rr - 3.0, cy - 2.0), (rr, cy));
            d.line((rr - 3.0, cy - 2.0), (rr - 3.0, cy + 2.0));
        }
        Cell::Symbol(..) => {}
    }
}

/// The cover as it is drawn.
pub(crate) struct Cover {
    pub(crate) parts: Vec<Part>,
    /// Where each block that is on is, in paper millimetres: left, bottom, right, top.
    pub(crate) blocks: Vec<(Block, [f64; 4])>,
}

impl Cover {
    /// Its parts that print: all but the dashed lines on the screen and their words.
    pub(crate) fn printed(&self) -> impl Iterator<Item = &Part> {
        self.parts.iter().filter(|p| p.layer != OVERLAY)
    }
}

/// The cover's content inside the frame `input` (paper millimetres, sheet origin at `x0`).
pub(crate) fn cover(doc: &Document, input: &FrameInput, x0: f64) -> Cover {
    let k = ecad_model::document::sheet::unit_scale(input.unit);
    let mut d = Draw::new(doc, k, x0);
    // Sizes and fonts only: the parts take their colours from the frame.
    let draws = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    let draw = |kind| ecad_drawing_style::text::fonts::text_draw_of(&draws, kind, input.unit);
    let cover_draw = draw(TextKind::Cover);
    let Layout {
        area: (l, _, r, _),
        logo,
        logo_at_right,
        s,
        heading_y,
        customer_y,
        blocks_y,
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
        fit: _,
    } = layout(doc, input, cover_draw.mm);
    let cover = draw(TextKind::Cover);
    // Block titles, body text, column heads and the customer line, as multiples of the cover's text.
    let sized = |e: &Entry| TextDraw { mm: cover.mm * resolve(doc, e, Scope::project()).number() * s, ..cover };
    let heading_draw = sized(&look::COVER_BLOCK_TITLE);
    let small = sized(&look::COVER_BODY);
    let caption = sized(&look::COVER_COLUMN_HEAD);
    let on = |b: Block| b.on(doc);
    let lang = Language::of(doc);
    let prop = |k: &str| ecad_electrical::pages::frames::project_text(doc, k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());

    // Heading and customer line, centred.
    let title_text = prop(ecad_electrical::pages::frames::TITLE).unwrap_or_default();
    let heading = lang.own(doc, &ecad_electrical::defaults::pages::HEADING);
    let heading = heading.trim();
    let heading = if heading.eq_ignore_ascii_case(ecad_electrical::defaults::pages::NO_HEADING) { "" } else { heading };
    let line = match (title_text.is_empty(), heading.is_empty()) {
        (false, false) => format!("{title_text} · {heading}"),
        (false, true) => title_text,
        (true, _) => heading.to_string(),
    };
    let mid = (l + r) / 2.0;
    // The heading keeps clear of the logo, and stays in the middle of the page.
    let mut heading_room = r - l;
    if let Some(image) = ecad_electrical::pages::frames::project_logo(doc) {
        let (ll, lb, lr, lt) = logo;
        let [w, h] = ecad_electrical::images::fitted(image, lr - ll, lt - lb);
        let middle = if logo_at_right { lr - w / 2.0 } else { ll + w / 2.0 };
        let at = d.p(middle, (lb + lt) / 2.0);
        let picture = crate::images::draw::picture(image, None, at, [w * k, h * k], ecad_model::objects::panel::QuarterTurn::R0);
        d.out.push(Part::new(EntityKind::Picture(picture), None, None, LAYER));
        heading_room -= 2.0 * (bl + w + gap - l);
    }
    d.text((mid, heading_y), cover_draw, &line, HAlign::Center, None, Some(heading_room));
    if on(Block::CustomerSite) {
        let cs: Vec<String> =
            [prop(ecad_electrical::pages::frames::CUSTOMER), prop(ecad_electrical::pages::frames::SITE)].into_iter().flatten().collect();
        if !cs.is_empty() {
            d.text((mid, customer_y), sized(&look::COVER_CUSTOMER), &cs.join(" · "), HAlign::Center, Some(LABEL_ACI), Some(heading_room));
        }
    }
    let mut places = Vec::new();
    let mut y = blocks_y;
    for line in &lines {
        let (top, bottom) = (y, y - line.height);
        for (block, x0, x1) in &line.blocks {
            let rect = (*x0, bottom, *x1, top);
            let (left, room) = (x0 + 4.0 * s, x1 - x0 - 8.0 * s);
            let mut said = |what: &str| title(&mut d, rect, lang.say(what), heading_draw, s);
            match block {
                Block::Notes => {
                    let mut yy = said("Notes");
                    for (i, n) in notes_list.iter().enumerate() {
                        if yy < bottom + 2.0 * s {
                            break;
                        }
                        d.text((left, yy), small, &format!("{}. {n}", i + 1), HAlign::Left, None, Some(room));
                        yy -= line_h;
                    }
                    outline(&mut d, rect, TYPED_ACI, "", caption);
                }
                Block::WireColours => {
                    let mut yy = said("Wire colours");
                    if wires.is_empty() {
                        d.text((left, yy), small, lang.say("No wires yet."), HAlign::Left, Some(LABEL_ACI), Some(room));
                    }
                    for w in &wires {
                        if yy < bottom + 2.0 * s {
                            break;
                        }
                        swatch(&mut d, doc.colours(), (left, yy), 9.0 * s, 3.0 * s, w.colour.as_ref());
                        d.text((left + 13.0 * s, yy), small, &w.text(lang), HAlign::Left, None, Some(room - 13.0 * s));
                        yy -= line_h;
                    }
                    outline(&mut d, rect, DERIVED_ACI, lang.say("from wire types"), caption);
                }
                Block::SymbolLegend => {
                    let used = cells.iter().filter(|c| matches!(c, Cell::Symbol(..))).count();
                    let yy = said("Symbol legend");
                    if cells.is_empty() {
                        d.text((left, yy), small, lang.say("No symbols yet."), HAlign::Left, Some(LABEL_ACI), Some(x1 - x0));
                    }
                    let col_w = room / columns as f64;
                    let place = |i: usize| (left + col_w * (i % columns) as f64, yy + line_h / 2.0 - row_h * (i / columns) as f64 - row_h / 2.0);
                    for (i, c) in cells.iter().take(take).enumerate() {
                        let (cx, cy) = place(i);
                        let cell = (cx, cy - ch / 2.0, cx + cw, cy + ch / 2.0);
                        match c {
                            Cell::Symbol(id, _) => symbol(&mut d, doc, *id, cell),
                            m => mark(&mut d, m, cell),
                        }
                        let name = legend.get(i).map_or_else(|| c.name(lang), |(_, r)| r.label.clone());
                        d.text((cx + cw + 4.0 * s, cy), small, &name, HAlign::Left, None, Some(col_w - cw - 6.0 * s));
                    }
                    if take < cells.len() {
                        let more = lang.said(&Sentence::new("and {n} more").with("n", cells.len() - take));
                        d.text(place(take), small, &more, HAlign::Left, Some(LABEL_ACI), Some(col_w));
                    }
                    outline(&mut d, rect, DERIVED_ACI, &lang.said(&Sentence::new("symbols used in this project · {n}").with("n", used)), caption);
                }
                Block::Revisions => {
                    let mut yy = said("Revisions");
                    let right = left + room;
                    // Rev 15, Description 120, By 40, Date 40 on A3, the description taking what is left. In a narrow block all four share it.
                    let fixed = [15.0 * s, 0.0, 40.0 * s, 40.0 * s];
                    let taken = fixed.iter().sum::<f64>();
                    let widths = if room - taken >= 40.0 * s {
                        [fixed[0], room - taken, fixed[2], fixed[3]]
                    } else {
                        [0.12, 0.4, 0.2, 0.28].map(|part| part * room)
                    };
                    let heads = ["Rev", "Description", "By", "Date"];
                    let mut x = left;
                    for (h, w) in heads.iter().zip(widths) {
                        d.text((x + 1.0 * s, yy), caption, lang.say(h), HAlign::Left, Some(LABEL_ACI), Some(w - 2.0 * s));
                        x += w;
                    }
                    yy -= 3.0 * s;
                    d.line((left, yy), (right, yy));
                    yy -= line_h / 2.0;
                    if revs.is_empty() {
                        d.text((left + 1.0 * s, yy), small, lang.say("No revisions issued yet."), HAlign::Left, Some(LABEL_ACI), Some(room));
                    }
                    // Oldest first, ending at the newest.
                    for rv in revs.iter().rev() {
                        let cells =
                            [rv.rev().to_string(), rv.get("description").to_string(), rv.get("drawn").to_string(), rv.get("date").to_string()];
                        let mut x = left;
                        for (c, w) in cells.iter().zip(widths) {
                            d.text((x + 1.0 * s, yy), small, c, HAlign::Left, None, Some(w - 2.0 * s));
                            x += w;
                        }
                        d.line((left, yy - line_h / 2.0), (right, yy - line_h / 2.0));
                        yy -= line_h;
                    }
                    outline(&mut d, rect, DERIVED_ACI, lang.say("from History"), caption);
                }
                Block::StructureTags => {
                    let yy = said("Structure tags");
                    let cw = room / 2.0;
                    for (j, list) in [&tags.0, &tags.1].into_iter().enumerate() {
                        let x = left + cw * j as f64;
                        for (i, c) in list.iter().take(8).enumerate() {
                            d.text((x, yy - line_h * i as f64), small, c, HAlign::Left, None, Some(cw - 2.0 * s));
                        }
                    }
                    outline(&mut d, rect, DERIVED_ACI, lang.say("from functions and locations"), caption);
                }
                // Under the heading.
                Block::CustomerSite => {}
            }
            places.push((*block, [rect.0, rect.1, rect.2, rect.3]));
        }
        y = bottom - gap;
    }
    Cover { parts: d.out, blocks: places }
}
