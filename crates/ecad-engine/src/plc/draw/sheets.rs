//! Drawing the PLC sheets: the I/O tables and the node overview as the
//! generated page's parts ([`crate::pages::generated::Draw`]), in paper millimetres. Packing and the
//! sheet counts are [`ecad_electrical::plc::sheets`].

use ecad_canvas::doc::HAlign;
use ecad_model::look::TextDraw;
use ecad_model::{Document, LengthUnit, PageId};

use ecad_electrical::checks::Sentence;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::frames::LABEL_ACI;
use ecad_electrical::pages::frames::THIN_WEIGHT;
use ecad_electrical::pages::generated::Goes;
use ecad_electrical::plc::ChannelState;
use ecad_electrical::plc::iolist::{self, IoColumn};
use ecad_electrical::plc::kept::Plc;
use ecad_electrical::plc::overview::{self, Tile, TileKind};
use ecad_electrical::plc::sheets::*;
use ecad_electrical::plc::testsheet::{self, TestColumn};
use {
    crate::pages::generated::Draw,
    ecad_electrical::pages::generated::{narrow, row_mm},
};
use {crate::styles::draw::DrawStyles, ecad_model::look::TextKind};

/// A heading said again on the sheet its rows go on to.
fn carried_on(what: String) -> Sentence {
    Sentence::new("{what} (continued)").with("what", what)
}

/// Sheet `i` of the I/O list page.
pub(crate) fn io_sheet(doc: &Document, page: PageId, plc: Option<&Plc>, d: &mut Draw, draws: &DrawStyles, unit: LengthUnit, a: Area, i: usize) {
    let draw = |k| ecad_drawing_style::text::fonts::text_draw_of(draws, k, unit);
    let lang = Language::of(doc);
    let (heading, header, cell) = (draw(TextKind::TableHeading), draw(TextKind::TableHeader), draw(TextKind::Table));
    let slots = plc.map(iolist::slots_in_order).unwrap_or_default();
    let Some(plc) = plc.filter(|_| !slots.is_empty()) else {
        d.text((a.l + 1.0, a.t - row_mm() / 2.0), cell, lang.say(iolist::NO_SLOTS), HAlign::Left, None, Some(a.r - a.l - 2.0));
        return;
    };
    let fitted = plc.io_fitted(doc, narrow(doc, page));
    let sheets = io_pack(plc, ecad_electrical::pages::generated::rows_per_sheet(doc, page), fitted.as_deref());
    let Some(segs) = sheets.get(i) else { return };
    let line = row_mm();
    let mut y = a.t;
    for (k, seg) in segs.iter().enumerate() {
        let Some(slot) = slots.get(seg.group) else { continue };
        if k > 0 {
            y -= line;
        }
        let own = fitted.as_ref().and_then(|f| f.get(&slot.id)).map_or_else(|| IoColumn::of(slot), |f| f.columns.clone());
        // Folded at the widths on the sheet, but on one wider than A3, where a line holds what it holds on A3.
        let folds: Vec<(IoColumn, f64)> = own.iter().map(|(c, w)| (*c, w * a.scale.min(1.0))).collect();
        let columns: Vec<(IoColumn, f64)> = own.iter().map(|(c, w)| (*c, w * a.scale)).collect();
        let total: f64 = columns.iter().map(|(_, w)| w).sum();
        let said = |words: String, again: bool| if again { lang.said(&carried_on(words)) } else { words };
        if heads_node(&slots, seg.group, k == 0) {
            // Said again at the top of a sheet its node began before.
            let again = seg.continued || !heads_node(&slots, seg.group, false);
            d.text((a.l, y - line / 2.0), heading, &said(node_heading(lang, plc.node_of(slot)), again), HAlign::Left, None, Some(a.r - a.l));
            y -= line;
        }
        d.text((a.l, y - line / 2.0), heading, &said(slot_heading(lang, plc, slot), seg.continued), HAlign::Left, None, Some(a.r - a.l));
        y -= line;
        let top = y;
        let mut x = a.l;
        for (c, w) in &columns {
            d.text((x + 1.0, y - line / 2.0), header, &c.shown(doc), HAlign::Left, Some(LABEL_ACI), Some(w - 2.0));
            x += w;
        }
        y -= line;
        d.line((a.l, y), (a.l + total, y));
        for r in iolist::rows_of(doc, plc, slot).get(seg.start..seg.end).unwrap_or_default() {
            let mut x = a.l;
            let mut high = 1;
            for ((c, w), lines) in columns.iter().zip(iolist::printed(r, &folds, lang)) {
                let from = d.out.len();
                for (i, v) in (0u32..).zip(&lines).filter(|(_, v)| !v.is_empty()) {
                    d.text((x + 1.0, y - line * (f64::from(i) * iolist::LINE_PITCH + 0.5)), cell, v, HAlign::Left, None, Some(w - 2.0));
                }
                if *c == IoColumn::Page {
                    d.go(from, r.page.map(|page| Goes::Page { page, sheet: 0, at: r.at }).as_ref());
                }
                high = high.max(lines.len());
                x += w;
            }
            y -= line * iolist::row_height(high);
            d.line((a.l, y), (a.l + total, y));
        }
        // The box: its top, and every column line from top to bottom.
        d.line((a.l, top), (a.l + total, top));
        let mut x = a.l;
        d.line((x, top), (x, y));
        for (_, w) in &columns {
            x += w;
            d.line((x, top), (x, y));
        }
    }
}

/// The side of a box to tick, mm.
const TICK: f64 = 3.5;

/// The lines of a ruled table from `top` down to `y`: its top and foot, and every column's.
fn ruled(d: &mut Draw, l: f64, top: f64, y: f64, widths: impl Iterator<Item = f64>) {
    let mut x = l;
    d.line((x, top), (x, y));
    for w in widths {
        x += w;
        d.line((x, top), (x, y));
    }
    d.line((l, top), (x, top));
    d.line((l, y), (x, y));
}

/// Sheet `i` of the I/O test sheet page.
#[allow(clippy::too_many_arguments)]
pub(crate) fn test_sheet(doc: &Document, page: PageId, plc: Option<&Plc>, d: &mut Draw, draws: &DrawStyles, unit: LengthUnit, a: Area, i: usize) {
    let draw = |k| ecad_drawing_style::text::fonts::text_draw_of(draws, k, unit);
    let lang = Language::of(doc);
    let (heading, header, cell) = (draw(TextKind::TableHeading), draw(TextKind::TableHeader), draw(TextKind::Table));
    let line = row_mm();
    let made = plc.map(|p| p.test_groups(doc, narrow(doc, page))).unwrap_or_default();
    let groups = made.as_slice();
    let Some(plc) = plc.filter(|_| !groups.is_empty()) else {
        let words = if plc.is_none_or(|p| iolist::slots_in_order(p).is_empty()) { iolist::NO_SLOTS } else { testsheet::NO_CHANNELS };
        d.text((a.l + 1.0, a.t - line / 2.0), cell, lang.say(words), HAlign::Left, None, Some(a.r - a.l - 2.0));
        return;
    };
    let slots = testsheet::slots(plc, groups);
    let sheets = testsheet::pack(plc, groups, ecad_electrical::pages::generated::rows_per_sheet(doc, page));
    let Some(segs) = sheets.get(i) else { return };
    let room = Some(a.r - a.l);
    let mut y = a.t;
    for (k, seg) in segs.iter().enumerate() {
        if k > 0 {
            y -= line;
        }
        let (Some(group), Some(slot)) = (groups.get(seg.group), slots.get(seg.group)) else {
            signatures(d, a, y, lang, (heading, header, cell));
            continue;
        };
        let said = |words: String, again: bool| if again { lang.said(&carried_on(words)) } else { words };
        if heads_node(&slots, seg.group, k == 0) {
            let again = seg.continued || !heads_node(&slots, seg.group, false);
            d.text((a.l, y - line / 2.0), heading, &said(node_heading(lang, plc.node_of(slot)), again), HAlign::Left, None, room);
            y -= line;
        }
        d.text((a.l, y - line / 2.0), heading, &said(slot_heading(lang, plc, slot), seg.continued), HAlign::Left, None, room);
        y -= line;
        let columns: Vec<(TestColumn, f64)> = group.columns.iter().map(|(c, w)| (*c, w * a.scale)).collect();
        let total: f64 = columns.iter().map(|(_, w)| w).sum();
        let top = y;
        let mut x = a.l;
        for (c, w) in &columns {
            d.text((x + 1.0, y - line / 2.0), header, &c.shown(doc), HAlign::Left, Some(LABEL_ACI), Some(w - 2.0));
            x += w;
        }
        y -= line;
        for at in seg.start..seg.end {
            d.line((a.l, y), (a.l + total, y));
            let high = line * group.height(at);
            let mut x = a.l;
            for ((c, w), lines) in columns.iter().zip(group.lines.get(at).into_iter().flatten()) {
                for (i, v) in (0u32..).zip(lines).filter(|(_, v)| !v.is_empty()) {
                    d.text((x + 1.0, y - line * (f64::from(i) * iolist::LINE_PITCH + 0.5)), cell, v, HAlign::Left, None, Some(w - 2.0));
                }
                if *c == TestColumn::Tested {
                    let (cx, cy) = (x + w / 2.0, y - high / 2.0);
                    d.rect((cx - TICK / 2.0, cy - TICK / 2.0), (cx + TICK / 2.0, cy + TICK / 2.0), THIN_WEIGHT, None);
                }
                x += w;
            }
            y -= high;
        }
        ruled(d, a.l, top, y, columns.iter().map(|(_, w)| *w));
    }
}

/// The signatures at the end of the test sheet, from `y` down: who, their name, signature and date.
fn signatures(d: &mut Draw, a: Area, mut y: f64, lang: Language, (heading, header, cell): (TextDraw, TextDraw, TextDraw)) {
    let line = row_mm();
    let widths: Vec<f64> = testsheet::SIGN_COLUMNS.iter().map(|(_, w)| w * a.scale).collect();
    let total: f64 = widths.iter().sum();
    d.text((a.l, y - line / 2.0), heading, lang.say(testsheet::SIGNATURES), HAlign::Left, None, Some(total));
    y -= line;
    let top = y;
    let mut x = a.l;
    for ((name, _), w) in testsheet::SIGN_COLUMNS.iter().zip(&widths) {
        if !name.is_empty() {
            d.text((x + 1.0, y - line / 2.0), header, lang.say(name), HAlign::Left, Some(LABEL_ACI), Some(w - 2.0));
        }
        x += w;
    }
    y -= line;
    for who in testsheet::SIGNED_BY {
        d.line((a.l, y), (a.l + total, y));
        let high = line * testsheet::SIGN_ROW;
        d.text((a.l + 1.0, y - high / 2.0), cell, lang.say(who), HAlign::Left, None, widths.first().map(|w| w - 2.0));
        y -= high;
    }
    ruled(d, a.l, top, y, widths.into_iter());
}

/// A dashed rectangle (drawn as dashes).
fn dashed_rect(d: &mut Draw, (x0, y0): (f64, f64), (x1, y1): (f64, f64)) {
    let (dash, gap) = (2.0, 1.5);
    let mut side = |a: (f64, f64), b: (f64, f64)| {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        if !(len.is_finite() && len > 0.0) {
            return;
        }
        let (ux, uy) = ((b.0 - a.0) / len, (b.1 - a.1) / len);
        let mut s = 0.0;
        // Bounded: a tile's side is 46 mm at most.
        for _ in 0..64 {
            if s >= len {
                break;
            }
            let e = (s + dash).min(len);
            d.line((a.0 + ux * s, a.1 + uy * s), (a.0 + ux * e, a.1 + uy * e));
            s = e + gap;
        }
    };
    side((x0, y0), (x1, y0));
    side((x1, y0), (x1, y1));
    side((x1, y1), (x0, y1));
    side((x0, y1), (x0, y0));
}

/// One square in ink at (x, y) its lower left: used filled (hatched), spare open, reserved half
/// filled on the diagonal.
fn square(d: &mut Draw, x: f64, y: f64, s: ChannelState) {
    d.rect((x, y), (x + SQUARE, y + SQUARE), THIN_WEIGHT, None);
    let step = SQUARE / 6.0;
    match s {
        ChannelState::Used => {
            for k in 1..6 {
                let yy = y + step * k as f64;
                d.line((x, yy), (x + SQUARE, yy));
            }
        }
        ChannelState::Reserved => {
            // The lower-left triangle, hatched.
            for k in 1..6 {
                let yy = y + step * k as f64;
                d.line((x, yy), (x + SQUARE - step * k as f64, yy));
            }
            d.line((x, y + SQUARE), (x + SQUARE, y));
        }
        ChannelState::Spare => {}
        // Struck out: nothing is to be wired there.
        ChannelState::NotUsed => {
            d.line((x, y), (x + SQUARE, y + SQUARE));
            d.line((x, y + SQUARE), (x + SQUARE, y));
        }
    }
}

/// One tile with its top-left corner at (x, y): its outline, and its tag under it.
fn tile(doc: &Document, d: &mut Draw, draws: &DrawStyles, unit: LengthUnit, t: &Tile, (x, y): (f64, f64)) {
    let draw = |k| ecad_drawing_style::text::fonts::text_draw_of(draws, k, unit);
    let room = Some(TILE_W - 3.0);
    let at = |dy: f64| (x + 1.5, y - dy);
    let foot_y = y - TILE_H + TILE_TAG;
    if t.kind == TileKind::Free {
        dashed_rect(d, (x, foot_y), (x + TILE_W, y));
        d.text(at(4.0), draw(TextKind::TableHeader), &t.head, HAlign::Left, Some(LABEL_ACI), room);
        d.text(at(10.0), draw(TextKind::Tag), &t.tag, HAlign::Left, None, room);
        return;
    }
    d.rect((x, foot_y), (x + TILE_W, y), THIN_WEIGHT, None);
    d.text((x + TILE_W / 2.0, foot_y - TILE_TAG / 2.0), draw(TextKind::Tag), &t.tag, HAlign::Center, None, Some(TILE_W));
    // `Slot 2` and the kind words, the description (else the
    // type name), the squares, the range, then `9 of 16 used` and the place of the first run.
    let half = Some(TILE_W / 2.0 - 2.0);
    d.text(at(4.0), draw(TextKind::TableHeader), &t.head, HAlign::Left, Some(LABEL_ACI), half);
    d.text((x + TILE_W - 1.5, y - 4.0), draw(TextKind::TableHeader), &t.kind_words, HAlign::Right, Some(LABEL_ACI), half);
    let title = if t.title.is_empty() { &t.what } else { &t.title };
    d.text(at(10.0), draw(TextKind::Table), title, HAlign::Left, None, room);
    let shown = SQUARES_PER_ROW * SQUARE_ROWS;
    for (k, s) in t.squares.iter().take(shown).enumerate() {
        let (row, col) = (k / SQUARES_PER_ROW, k % SQUARES_PER_ROW);
        let sx = x + 1.5 + col as f64 * (SQUARE + SQUARE_GAP);
        let sy = y - 13.0 - SQUARE - row as f64 * (SQUARE + SQUARE_GAP);
        square(d, sx, sy, s.state);
    }
    if t.squares.len() > shown {
        let more = format!("+{}", t.squares.len() - shown);
        d.text((x + TILE_W - 1.5, y - 13.0 - SQUARE / 2.0), draw(TextKind::Table), &more, HAlign::Right, None, Some(8.0));
    }
    let rows = t.squares.len().min(shown).div_ceil(SQUARES_PER_ROW) as f64;
    let range_at = if t.squares.is_empty() { 15.0 } else { 13.0 + rows * (SQUARE + SQUARE_GAP) + 3.0 };
    d.text(at(range_at), draw(TextKind::Table), &t.range, HAlign::Left, None, room);
    let foot = match (&t.place, t.kind) {
        (_, TileKind::Slot(_)) if !t.drawn => Language::of(doc).say("not drawn").into(),
        (Some(p), _) => format!("\u{2192}{p}"),
        (None, _) => String::new(),
    };
    let used = Language::of(doc).said(&t.used_words());
    if !used.is_empty() {
        d.text((x + 1.5, foot_y + 3.0), draw(TextKind::Table), &used, HAlign::Left, None, half);
    }
    let from = d.out.len();
    d.text((x + TILE_W - 1.5, foot_y + 3.0), draw(TextKind::Reference), &foot, HAlign::Right, None, half);
    d.go(from, t.go.map(Goes::spot).as_ref());
}

/// Sheet `i` of the `plcnodes` page.
pub(crate) fn node_sheet(doc: &Document, plc: Option<&Plc>, d: &mut Draw, draws: &DrawStyles, unit: LengthUnit, a: Area, i: usize) {
    let draw = |k| ecad_drawing_style::text::fonts::text_draw_of(draws, k, unit);
    let lang = Language::of(doc);
    let Some(plc) = plc.filter(|p| !p.nodes.is_empty() || !p.slots.is_empty()) else {
        d.text((a.l + 1.0, a.t - row_mm() / 2.0), draw(TextKind::Table), lang.say(NO_NODES), HAlign::Left, None, Some(a.r - a.l - 2.0));
        return;
    };
    let (groups, sheets, per) = node_pack(plc, a.r - a.l, a.t - a.b);
    let Some(segs) = sheets.get(i) else { return };
    let mut y = a.t;
    for (k, seg) in segs.iter().enumerate() {
        let Some((node, _)) = groups.get(seg.group) else { continue };
        if k > 0 {
            y -= TILE_ROW_GAP;
        }
        let node = node.and_then(|r| plc.nodes.get(&r));
        let (words, tiles) = match node {
            Some(r) => (node_sheet_heading(lang, plc, r), overview::node_tiles(doc, plc, r)),
            None => (lang.say("No node").to_string(), overview::no_node_tiles(doc, plc)),
        };
        let words = if seg.continued { lang.said(&carried_on(words)) } else { words };
        d.text((a.l, y - NODE_HEAD / 2.0), draw(TextKind::TableHeading), &words, HAlign::Left, None, Some(a.r - a.l));
        y -= NODE_HEAD;
        for s in node.map(|r| r.supplies.as_slice()).unwrap_or_default() {
            d.text((a.l, y - SUPPLY_LINE / 2.0), draw(TextKind::Table), &s.words(lang), HAlign::Left, None, Some(a.r - a.l));
            y -= SUPPLY_LINE;
        }
        for row in seg.start..seg.end {
            for (c, t) in tiles.iter().skip(row * per).take(per).enumerate() {
                tile(doc, d, draws, unit, &t.clone().printed(plc, lang), (a.l + c as f64 * (TILE_W + TILE_GAP), y));
            }
            y -= TILE_H + TILE_ROW_GAP;
        }
        y += TILE_ROW_GAP;
    }
}
