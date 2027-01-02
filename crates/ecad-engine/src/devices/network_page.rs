//! Drawing the network page: the boxes, cables and texts [`ecad_electrical::devices::network_page`] lays out, as the generated
//! page's parts, in paper millimetres.

use ecad_canvas::doc::HAlign;
use ecad_electrical::checks::Sentence;
use ecad_electrical::devices::network_page::{self, NO_NETWORKS};
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::frames::LABEL_ACI;
use ecad_electrical::pages::generated::{Goes, LineOf};
use ecad_electrical::plc::sheets::Area;
use ecad_model::look::TextKind;
use ecad_model::{Document, LengthUnit};

use crate::pages::generated::Draw;
use crate::styles::draw::DrawStyles;

/// Sheet `i` of the `network` page.
pub(crate) fn sheet(doc: &Document, d: &mut Draw, draws: &DrawStyles, unit: LengthUnit, a: Area, i: usize) {
    let draw = |k| ecad_drawing_style::text::fonts::text_draw_of(draws, k, unit);
    let lang = Language::of(doc);
    let sheets = network_page::sheets(doc, a.r - a.l, a.t - a.b);
    let Some(s) = sheets.get(i) else { return };
    let at = |(x, y): (f64, f64)| (a.l + x, a.t - y);
    if s.texts.is_empty() && s.boxes.is_empty() {
        d.text(at((1.0, 4.0)), draw(TextKind::Table), lang.say(NO_NETWORKS), HAlign::Left, None, Some(a.r - a.l - 2.0));
        return;
    }
    for (y, words, heading) in &s.texts {
        let (kind, down) = if *heading { (TextKind::TableHeading, network_page::HEAD) } else { (TextKind::Table, network_page::NOTE) };
        d.text(at((0.0, y + down / 2.0)), draw(kind), words, HAlign::Left, None, Some(a.r - a.l));
    }
    for b in &s.boxes {
        let from = d.out.len();
        let ((x, y), (w, h)) = (b.at, b.size);
        d.rect(at((x, y + h)), at((x + w, y)), d.rule_weight, None);
        d.line_of(Some(LineOf::OnNetwork(b.node.device)), at((x, y + h)), at((x + w, y)));
        let room = Some(w - 3.0);
        let tag = if b.continued { lang.said(&Sentence::new("{what} (continued)").with("what", b.node.tag.clone())) } else { b.node.tag.clone() };
        d.text(at((x + 1.5, y + 3.5)), draw(TextKind::PanelTag), &tag, HAlign::Left, None, room);
        d.text(at((x + 1.5, y + 7.5)), draw(TextKind::Table), &lang.said(&b.node.what), HAlign::Left, None, room);
        d.text(at((x + 1.5, y + 11.3)), draw(TextKind::Table), &b.node.connected(lang), HAlign::Left, None, room);
        if !b.free.is_empty() {
            let free = lang.said(&Sentence::new("Free: {ports}").with("ports", b.free.join(", ")));
            d.text(at((x + 1.5, y + 15.1)), draw(TextKind::TableHeader), &free, HAlign::Left, Some(LABEL_ACI), room);
        }
        let goes = ecad_electrical::symbols::reps::goto_place(doc, b.node.device).and_then(|(page, at)| Some(Goes::spot((page, at?))));
        d.go(from, goes.as_ref());
    }
    let wide = network_page::Sizes::of(doc).box_width;
    let (port, tag, what) = (draw(TextKind::Reference), draw(TextKind::PanelTag), draw(TextKind::Reference));
    for l in &s.lines {
        let ((x0, y0), (x1, y1)) = (l.from, l.to);
        d.line(at(l.from), at(l.to));
        let half = Some(wide / 2.0 - 2.0);
        if x0 == x1 {
            // Down from one row to the next: the ports just inside the boxes, right of the line's ends.
            d.text(at((x0 + 1.0, y0 - 2.0)), port, &l.ports[0], HAlign::Left, None, half);
            d.text(at((x1 + 1.0, y1 + 2.0)), port, &l.ports[1], HAlign::Left, None, half);
            let words = [l.tag.as_str(), l.what.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
            d.text(at((x0 + 1.5, (y0 + y1) / 2.0)), what, &words, HAlign::Left, None, Some(wide));
            continue;
        }
        let (room, middle) = (Some(x1 - x0 - 2.0), (x0 + x1) / 2.0);
        d.text(at((x0 - 1.0, y0)), port, &l.ports[0], HAlign::Right, None, half);
        d.text(at((x1 + 1.0, y1)), port, &l.ports[1], HAlign::Left, None, half);
        d.text(at((middle, y0 - 2.5)), tag, &l.tag, HAlign::Center, None, room);
        d.text(at((middle, y0 + 2.2)), what, &l.what, HAlign::Center, None, room);
    }
}
