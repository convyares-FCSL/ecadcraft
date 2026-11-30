//! Placing a device: while Place Symbol runs, the inspector describes the
//! device about to be placed: its symbol, its next tag (from the tool's prompt), the page's
//! Function and Location it will take, and what the click changes. Read only: the picker and the
//! tool do the placing ([`crate::shell::placing`]); nothing here writes or reads the project.

use cadcraft_ui_egui::i18n;
use ecad_electrical::symbols;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, Stroke, pos2, vec2};

use crate::inspector::widgets as w;
use crate::shell::app::App;
use crate::shell::placing::{Shown, tag_in};

/// A change line's mark: the tick, its stroke, px, and the column it sits in.
const TICK: [egui::Vec2; 3] = [egui::vec2(-4.5, 0.0), egui::vec2(-1.5, 3.0), egui::vec2(4.5, -3.5)];
const MARK_PX: f32 = 1.6;
const MARK_COLUMN: f32 = 26.0;
/// The height of the pill at a row's right.
const PILL_H: f32 = 20.0;

/// Accessible names.
pub const CHANGES: &str = "ecad.inspector.placing.changes";
pub(crate) const NOT_PLACED: &str = "not placed yet";

/// What the inspector knows about the device being placed.
#[derive(Debug, Clone)]
pub(crate) struct Placing {
    /// `-K02` (a new device) or `-K01` (another symbol of it); `None` until the tool names it.
    pub tag: Option<String>,
    /// The symbol joins an existing device.
    pub joins: bool,
    pub symbol: Option<&'static symbols::Starter>,
}

impl Placing {
    /// The click makes (or adds to) a tagged device: the symbol is not tagless (a junction, a
    /// continuation) and the tool names its tag.
    pub(crate) fn makes_device(&self) -> bool {
        self.tag.is_some() && self.symbol.is_none_or(|s| s.kind != symbols::Kind::Tagless)
    }

    /// The header: the tag (or the symbol's name) and `Contactor coil · not placed yet`.
    pub(crate) fn head(&self) -> (String, String) {
        let name = self.symbol.map_or(i18n::t("Symbol"), |s| s.name);
        if !self.makes_device() {
            return (name.to_string(), i18n::t(NOT_PLACED).to_string());
        }
        let title = self.tag.clone().unwrap_or_else(|| name.to_string());
        let sub = match (&self.tag, self.joins) {
            (Some(t), true) => i18n::format(
                "{name} \u{b7} joins {t} \u{b7} {not_placed}",
                &[("name", name.to_string()), ("t", t.to_string()), ("not_placed", i18n::t(NOT_PLACED).to_string())],
            ),
            _ => format!("{name} \u{b7} {NOT_PLACED}"),
        };
        (title, sub)
    }

    /// What the click changes, as (mark, words): `ok`, `free` or `warning`.
    pub(crate) fn changes(&self) -> Vec<(&'static str, String)> {
        let mut out = Vec::new();
        let device = self.makes_device();
        let tag = self.tag.clone().unwrap_or_default();
        if !device {
            let name = self.symbol.map_or("symbol", |s| s.name).to_lowercase();
            out.push(("ok", i18n::format("Adds the {name} where you click.", &[("name", name.to_string())])));
        } else if self.joins {
            out.push(("ok", i18n::format("Adds this symbol to {tag} where you click.", &[("tag", tag.to_string())])));
        } else {
            out.push(("ok", i18n::format("Adds device {tag} where you click.", &[("tag", tag.to_string())])));
        }
        let labels = self.symbol.map(|s| s.labels()).unwrap_or_default();
        if !labels.is_empty() {
            let list = match labels.as_slice() {
                [one] => one.clone(),
                [rest @ .., last] => i18n::format("{rest} and {last}", &[("rest", rest.join(", ").to_string()), ("last", last.to_string())]),
                [] => String::new(),
            };
            let verb = if labels.len() == 1 { "joins" } else { "join" };
            out.push((
                "free",
                i18n::format(
                    "{list} {verb} a wire end they land on; otherwise they stay free connection points until you wire them.",
                    &[("list", list.to_string()), ("verb", verb.to_string())],
                ),
            ));
        }
        if device && !self.joins {
            out.push((
                "warning",
                i18n::format("Checks counts {tag} among the devices without a part number until you choose one.", &[("tag", tag.to_string())]),
            ));
        }
        out
    }
}

/// The device being placed, while Place Symbol runs and the picker or its chip shows.
pub(crate) fn of(t: &App) -> Option<Placing> {
    if t.picker_shown() == Shown::Nothing {
        return None;
    }
    let prompt = t.cad.session.current_prompt().map(|p| p.message.clone()).unwrap_or_default();
    let symbol = t.shell.tools.placing.symbol.map(symbols::catalogue::starter);
    Some(Placing { tag: tag_in(&prompt), joins: prompt.contains("joins "), symbol })
}

/// The body: Identity, Parts and What this click changes.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut crate::inspector::Cx<'_>, p: &Placing, standard: &str) {
    let full = cx.full;
    // The page's Function and Location, which the new device takes.
    let page = cx.sh.view.sections.iter().find(|s| s.kind == ecad_electrical::properties::SectionKind::Page);
    let from_page = |key: &str| {
        page.and_then(|s| s.rows.iter().find(|r| r.key == key))
            .map(|r| (r.value.clone(), if r.inherited { i18n::t("from project") } else { i18n::t("from page") }))
    };
    let (function, location) = (from_page("function"), from_page("location"));
    let mut folded = std::mem::take(&mut cx.insp.folded);
    let name = p.symbol.map_or(i18n::t("Symbol"), |s| s.name);
    let device = p.makes_device();
    let summary = if device { p.tag.as_deref().unwrap_or("") } else { "" };
    w::section(ui, &mut folded, full, "placing-identity", i18n::t("Identity"), summary, false, |ui| {
        // A junction or a continuation takes no tag.
        if let Some(tag) = p.tag.as_deref().filter(|_| device) {
            boxed(ui, i18n::t("Tag"), tag, if p.joins { "joins" } else { i18n::t("next free") }, "ecad.inspector.placing.tag");
        }
        for (label, v, key) in [(i18n::t("Function"), &function, "function"), (i18n::t("Location"), &location, "location")] {
            match v {
                Some((value, from)) if !value.is_empty() => boxed(ui, label, value, from, &format!("ecad.inspector.placing.{key}")),
                _ => boxed(ui, label, "", "none", &format!("ecad.inspector.placing.{key}")),
            }
        }
        // Read, not an input: the description is set once the device is placed.
        if device && !p.joins {
            w::read(ui, i18n::t("Description"), i18n::t("Set it once placed"), "ecad.inspector.placing.description")
                .on_hover_text(i18n::t("Type one in the Device tab after the click"));
        }
        // One label (the symbol and its standard), so it never reads as the picker's tile.
        w::row(ui, i18n::t("Symbol"), |ui| {
            let mut job = egui::text::LayoutJob::default();
            let fmt = |f, c| egui::TextFormat { font_id: f, color: c, ..Default::default() };
            job.append(name, 0.0, fmt(w::font(ui, ui_type::BODY), w::text()));
            job.append(&format!("  \u{b7} {standard}"), 0.0, fmt(w::font(ui, ui_type::SMALL), w::text_3()));
            ui.label(job);
        });
    });
    if device && !p.joins {
        w::section(ui, &mut folded, full, "placing-parts", i18n::t("Parts"), i18n::t("none yet"), false, |ui| {
            w::button(ui, i18n::t("From catalogue"), false, Some(i18n::t(crate::inspector::device::NOT_YET)));
            ui.add(egui::Label::new(w::rich(ui, i18n::t("Contacts offered follow the part set you choose."), ui_type::SMALL, w::text_3())).wrap());
        });
    }
    w::section(ui, &mut folded, full, "placing-changes", i18n::t("What this click changes"), "", false, |ui| {
        ui.scope(|ui| {
            for (mark, words) in p.changes() {
                change_line(ui, mark, &words);
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, CHANGES));
    });
    cx.insp.folded = folded;
}

/// A value read from the tool or the page, in a box with where it comes from at the right.
fn boxed(ui: &mut egui::Ui, label: &str, value: &str, hint: &str, name: &str) {
    w::row(ui, label, |ui| {
        let width = ui.available_width();
        let rect = w::field_box(ui, width);
        let r = ui.interact(rect, egui::Id::unique(name), Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
        let p = ui.painter();
        p.text(pos2(rect.left() + space::M, rect.center().y), egui::Align2::LEFT_CENTER, value, w::font(ui, ui_type::BODY), w::text_2());
        if !hint.is_empty() {
            let g = p.layout_no_wrap(hint.to_string(), w::font(ui, ui_type::SMALL), w::text_3());
            let pill = egui::Rect::from_min_size(
                pos2(rect.right() - space::S - g.size().x - ecad_widgets::tokens::space::L, rect.center().y - PILL_H / 2.0),
                vec2(g.size().x + ecad_widgets::tokens::space::L, PILL_H),
            );
            p.rect_stroke(
                pill,
                ecad_widgets::style::corner(ecad_widgets::tokens::radius::pill(pill.height())),
                Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong)),
                egui::StrokeKind::Inside,
            );
            p.galley(pill.center() - g.size() / 2.0, g, w::text_3());
        }
    });
}

/// One line of What this click changes: a tick, a ring (stays free) or a warning, then the words.
fn change_line(ui: &mut egui::Ui, mark: &str, words: &str) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::XS);
    let top = ui.cursor().top();
    let at = pos2(ui.cursor().left() + 8.0, top + 9.0);
    let p = ui.painter();
    match mark {
        "ok" => {
            let c = ecad_widgets::color(s.ok);
            p.line_segment([at + TICK[0], at + TICK[1]], Stroke::new(MARK_PX, c));
            p.line_segment([at + TICK[1], at + TICK[2]], Stroke::new(MARK_PX, c));
        }
        "free" => {
            p.circle_stroke(at, 4.5, Stroke::new(MARK_PX, ecad_widgets::color(s.connect)));
        }
        _ => w::severity_mark(p, at, ecad_electrical::checks::Severity::Warning),
    }
    let width = ui.available_width() - MARK_COLUMN;
    ui.horizontal(|ui| {
        ui.add_space(MARK_COLUMN);
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.add(egui::Label::new(w::rich(ui, words, ui_type::BODY, w::text())).wrap());
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_coil_says_what_the_click_adds_and_leaves() {
        let p = Placing { tag: Some("-K02".into()), joins: false, symbol: Some(symbols::catalogue::starter(symbols::StarterKey::Coil)) };
        let (title, sub) = p.head();
        assert_eq!(title, "-K02");
        assert!(sub.ends_with(NOT_PLACED), "{sub}");
        let c = p.changes();
        assert_eq!(c.first().map(|x| x.0), Some("ok"));
        assert!(c[0].1.contains("Adds device -K02"), "{c:?}");
        assert!(c.iter().any(|(m, w)| *m == "free" && w.contains("A1 and A2")), "{c:?}");
        assert!(c.iter().any(|(m, _)| *m == "warning"), "a new device has no part number yet");
    }

    #[test]
    fn a_symbol_joining_a_device_adds_no_device() {
        let p = Placing { tag: Some("-K01".into()), joins: true, symbol: Some(symbols::catalogue::starter(symbols::StarterKey::No)) };
        let c = p.changes();
        assert!(c[0].1.contains("to -K01"), "{c:?}");
        assert!(c.iter().all(|(m, _)| *m != "warning"), "{c:?}");
        assert!(p.head().1.contains("joins -K01"));
    }

    /// A continuation makes no device and takes no tag.
    #[test]
    fn a_tagless_symbol_announces_no_device() {
        let p = Placing { tag: None, joins: false, symbol: symbols::catalogue::by_key("continuation") };
        assert!(!p.makes_device());
        let c = p.changes();
        assert!(c.iter().all(|(m, w)| *m != "warning" && !w.contains("device")), "{c:?}");
        assert_eq!(p.head().1, NOT_PLACED);
    }
}
