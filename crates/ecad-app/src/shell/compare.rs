//! Compare revisions, the layout only: a header over the canvas naming the
//! revisions compared, with Close compare, and the list of changes under the canvas with the
//! columns. The changes, their numbered clouds and the selected change's command come with
//! Compare itself; until then the list says so, and nothing here
//! reads the history.
//!
//! It opens from History ([`App::open_compare`]) and shows in Draw only.

use ecad_text_macros::tr;
use ecad_widgets::prim::Button;
use ecad_widgets::tokens::{line, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{Slots, bar};

/// The header's Close compare button.
pub const CLOSE: &str = "Close compare";
/// The list's columns and their widths, px; the change takes the rest.
pub const COLUMNS: [Column; 4] = [
    Column { head: "Cloud", width: 56.0, since: false },
    Column { head: "Zone", width: 70.0, since: false },
    Column { head: "Change since", width: 0.0, since: true },
    Column { head: "By", width: 96.0, since: false },
];

/// One column of the Compare list: its head, its width (`0.0` takes what is left) and whether the
/// head names the revision compared from after its words.
#[derive(Debug, Clone, Copy)]
pub struct Column {
    pub head: &'static str,
    pub width: f32,
    pub since: bool,
}
/// What the list says until Compare is built.
pub const NOT_YET: &str = "The changes since the last revision, with their clouds on the page, will list here when Compare comes.";

impl App {
    /// Open Compare revisions over the canvas (Draw).
    pub fn open_compare(&mut self) {
        self.shell.state.set_workspace(crate::shell::Workspace::Draw);
        self.shell.state.compare = true;
    }

    /// Close Compare revisions.
    pub fn close_compare(&mut self) {
        self.shell.state.compare = false;
    }
}

/// `Rev C → Now, D*`: the last issued revision and the pending one, from the bottom bar's facts.
fn title(t: &App) -> (String, String) {
    match &t.shell.well.rev {
        Some((last, pending, dirty)) => {
            let from =
                if last.is_empty() { tr!("shell.compare.the_start").to_string() } else { tr!("shell.compare.rev_last", last = last.to_string()) };
            let star = if *dirty { "*" } else { "" };
            (from, tr!("shell.compare.now_pending_star", pending = pending.to_string(), star = star.to_string()))
        }
        None => (tr!("shell.compare.rev").to_string(), tr!("shell.compare.now").to_string()),
    }
}

/// Draw the header and the list, while Compare is open.
pub fn show(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    let Some((head, list)) = slots.compare else { return };
    let s = ecad_widgets::SHELL;
    let hair = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line));
    let (from, to) = title(t);
    // Header: `Rev C → Now, D*`, then Close compare at the right.
    crate::shell::fill(ui, head, s.panel);
    ui.painter().hline(head.x_range(), head.bottom() - 0.5, hair);
    let y = head.center().y;
    let mut x = bar::text_at(ui, head.left() + space::M, y, &from, ui_type::BODY, ecad_widgets::color(s.text));
    x = bar::text_at(ui, x, y, "  →  ", ui_type::BODY, ecad_widgets::color(s.text_3));
    x = bar::text_at(ui, x, y, &to, ui_type::BODY, ecad_widgets::color(s.text));
    bar::text_at(ui, x, y, tr!("shell.compare.the_changes_are_listed_once_compare"), ui_type::SMALL, ecad_widgets::color(s.text_3));
    let close_w = bar::text_width(ui, crate::text::label(CLOSE), ui_type::BODY) + 2.0 * space::M;
    let close_r = Rect::from_center_size(pos2(head.right() - space::M - close_w / 2.0, y), vec2(close_w, ecad_widgets::tokens::size::CONTROL));
    let close = crate::shell::in_rect(ui, close_r, "ecad.compare.close", |ui| ui.add(Button::new(crate::text::label(CLOSE)))).clicked();

    // The list: its column heads, then the placeholder line.
    crate::shell::fill(ui, list, s.panel);
    ui.painter().hline(list.x_range(), list.top() + 0.5, hair);
    let row_h = 28.0;
    let heads = Rect::from_min_size(list.min, vec2(list.width(), row_h));
    let fixed: f32 = COLUMNS.iter().map(|c| c.width).sum();
    let mut cx = heads.left() + space::M;
    for c in COLUMNS {
        let w = if c.width == 0.0 { (heads.width() - 2.0 * space::M - fixed).max(0.0) } else { c.width };
        let head = crate::text::label(c.head);
        let text = if c.since { format!("{head} {from}") } else { head.to_string() };
        bar::text_at(ui, cx, heads.center().y, &text, ui_type::SMALL, ecad_widgets::color(s.text_3));
        cx += w;
    }
    ui.painter().hline(heads.x_range(), heads.bottom() - 0.5, hair);
    let r = ui.interact(heads, egui::Id::unique("ecad.compare.list"), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, crate::text::label(NOT_YET)));
    bar::text_at(ui, list.left() + space::M, heads.bottom() + row_h / 2.0, crate::text::label(NOT_YET), ui_type::BODY, ecad_widgets::color(s.text_2));

    if close {
        t.close_compare();
    }
}
