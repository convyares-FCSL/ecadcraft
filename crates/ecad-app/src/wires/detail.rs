//! Project ▸ Wires: the workspace's right panel for the selected wire.

use ecad_electrical::reports::kept::WireColumn;
use ecad_text_macros::tr;
use ecad_widgets::prim::Tone;

use crate::shell::app::App;
use crate::wires::list::{COLOUR, POTENTIAL, SIZE, WIRE, WIRE_TYPE, WiresView};
use crate::wires::set::Panel;
use crate::workspace::detail::*;

pub(crate) fn wire(t: &App, k: usize) -> Option<Detail> {
    let r = t.dialogs.reports.as_ref()?;
    let v = &r.wires;
    let rows = &v.source.rows;
    let number = rows.text(k, WireColumn::WireNumber.header());
    let (from, to, page) = (rows.text(k, WireColumn::From.header()), rows.text(k, WireColumn::To.header()), rows.text(k, WireColumn::Page.header()));
    let says = rows.rows.get(k).map(|r| r.iter().filter_map(|c| c.flag.clone()).map(|f| (f, Tone::Warning)).collect()).unwrap_or_default();
    // What is set here is drawn as boxes; what is not is read text.
    let s = &v.source;
    let unless = |col, prop: Prop| (!s.takes(k, col)).then_some(prop);
    let made = unless(WIRE_TYPE, read(tr!("settings.potentials.wire_type"), nonempty(&s.shown(k, WIRE_TYPE)))).filter(|_| s.core(k).is_none());
    Some(Detail {
        group: false,
        title: number.clone(),
        provisional: v.source.provisional(k),
        subtitle: kind_line(tr!("cables.list.wire"), &[&rows.text(k, WireColumn::Potential.header()), &format!("{from} \u{2192} {to}")]),
        go: v.gos.get(k).copied().flatten().map(|(pg, at)| (page.clone(), Go::Place(pg, at))),
        about: v.source.ids.get(k).copied().map(About::Wire).into_iter().collect(),
        says,
        editor: false,
        slot: false,
        cable_editor: None,
        core_fixes: Vec::new(),
        page_first: false,
        sections: vec![
            Section {
                title: tr!("cables.editor.identity"),
                wire: Panel::of(v, k, &[WIRE, POTENTIAL]),
                props: [
                    unless(WIRE, read(tr!("wires.detail.number"), nonempty(&number)).hint_text(v.number_hint(k)).bold())
                        .filter(|_| !s.writable || !number.trim().is_empty()),
                    unless(POTENTIAL, read(tr!("wires.detail.potential"), nonempty(&s.potential(k)))),
                    Some(read(tr!("cables.list.from"), nonempty(&from))),
                    Some(read(tr!("cables.list.to"), nonempty(&to))),
                ]
                .into_iter()
                .flatten()
                .collect(),
                ..Section::default()
            },
            Section {
                title: tr!("wires.detail.made_as"),
                wire: Panel::of(v, k, &[WIRE_TYPE, COLOUR, SIZE]),
                props: [
                    made,
                    unless(COLOUR, read(tr!("cables.list.colour"), nonempty(&s.shown(k, COLOUR))).swatch(&s.colour(k))),
                    unless(SIZE, read(tr!("checks.which.field_size"), nonempty(&s.shown(k, SIZE)))),
                    s.core(k).is_none().then(|| read(tr!("cables.list.cable"), nonempty(&rows.text(k, WireColumn::Cable.header())))),
                ]
                .into_iter()
                .flatten()
                .collect(),
                ..Section::default()
            },
            rating_section(v.source.rating(k), &v.source.rating),
            Section {
                title: tr!("cables.editor.ends"),
                props: vec![read(tr!("wires.detail.ferrules"), nonempty(v.source.ferrules.get(k).and_then(Option::as_deref).unwrap_or_default()))],
                ..Section::default()
            },
        ],
    })
}

impl WiresView {
    /// How row `k`'s wire has its number, and how many wires show it: `auto · on 3 wires`.
    pub(crate) fn number_hint(&self, k: usize) -> String {
        if self.source.number(k).trim().is_empty() {
            return String::new();
        }
        let how = match (self.source.provisional(k), self.said.fixed) {
            (true, _) => tr!("wires.set.provisional"),
            (false, true) => tr!("cables.editor.set_here"),
            (false, false) => tr!("wires.set.automatic"),
        };
        match self.said.on {
            0 | 1 => how.to_string(),
            n => format!("{how} \u{b7} {}", tr!("wires.set.on_wires", n = n as u64)),
        }
    }
}
