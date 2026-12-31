//! Help's start page: a few large topics, each with its guides.

use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use super::{GUIDES, Page};
use crate::shell::bar;

/// What a guide is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Topic {
    Start,
    Draw,
    Cables,
    Plc,
    Panels,
    Checks,
    Release,
    Projects,
    Words,
}

impl Topic {
    pub(super) const ALL: [Topic; 9] =
        [Topic::Start, Topic::Draw, Topic::Cables, Topic::Plc, Topic::Panels, Topic::Checks, Topic::Release, Topic::Projects, Topic::Words];

    pub(super) fn name(self) -> &'static str {
        match self {
            Topic::Start => tr!("shell.help.topic.start"),
            Topic::Draw => tr!("commands.actions.draw"),
            Topic::Cables => tr!("shell.help.topic.cables"),
            Topic::Plc => tr!("shell.workspace.plc_tab"),
            Topic::Panels => tr!("shell.workspace.panels"),
            Topic::Checks => tr!("cables.list.checks"),
            Topic::Release => tr!("shell.workspace.release"),
            Topic::Projects => tr!("shell.help.topic.projects"),
            Topic::Words => tr!("shell.help.topic.words"),
        }
    }

    /// What is in it, in one line.
    fn about(self) -> &'static str {
        match self {
            Topic::Start => tr!("shell.help.topic.start_about"),
            Topic::Draw => tr!("shell.help.topic.draw_about"),
            Topic::Cables => tr!("shell.help.topic.cables_about"),
            Topic::Plc => tr!("shell.help.topic.plc_about"),
            Topic::Panels => tr!("shell.help.topic.panels_about"),
            Topic::Checks => tr!("shell.help.topic.checks_about"),
            Topic::Release => tr!("shell.help.topic.release_about"),
            Topic::Projects => tr!("shell.help.topic.projects_about"),
            Topic::Words => tr!("shell.help.topic.words_about"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Topic::Start => Icon::Book,
            Topic::Draw => Icon::Pencil,
            Topic::Cables => Icon::CableBundle,
            Topic::Plc => Icon::Plc,
            Topic::Panels => Icon::Cube,
            Topic::Checks => Icon::Checks,
            Topic::Release => Icon::Share,
            Topic::Projects => Icon::Folder,
            Topic::Words => Icon::Help,
        }
    }

    /// The last part of its card's stable id.
    fn id(self) -> &'static str {
        match self {
            Topic::Start => "start",
            Topic::Draw => "draw",
            Topic::Cables => "cables",
            Topic::Plc => "plc",
            Topic::Panels => "panels",
            Topic::Checks => "checks",
            Topic::Release => "release",
            Topic::Projects => "projects",
            Topic::Words => "words",
        }
    }

    /// Its pages, in the order listed; the first is the one its card opens. The guide about OPC UA only where the program has it.
    pub(super) fn pages(self, has_opc_ua: bool) -> impl Iterator<Item = Page> {
        let guides = GUIDES.iter().enumerate().filter(move |(_, g)| g.topic == self && g.group.is_none() && g.is_here(has_opc_ua));
        (self == Topic::Checks).then_some(Page::Checks).into_iter().chain(guides.map(|(i, _)| Page::Guide(i)))
    }
}

/// A card is at least this wide, and as many stand side by side, up to three.
const CARD_W: f32 = 240.0;
const CARD_H: f32 = 132.0;
/// The widest the cards are together.
const ALL_W: f32 = 1200.0;

/// The start page. Returns the page a card opens.
pub(super) fn show(ui: &mut egui::Ui, has_opc_ua: bool) -> Option<Page> {
    let mut picked = None;
    egui::ScrollArea::vertical().id_salt("ecad.help.start.scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(space::L);
        // Clear of the scroll bar.
        let wide = (ui.available_width() - space::L).min(ALL_W);
        let across = ((wide + space::L) / (CARD_W + space::L)).floor().clamp(1.0, 3.0);
        let card = vec2((wide - (across - 1.0) * space::L) / across, CARD_H);
        let down = (Topic::ALL.len() as f32 / across).ceil();
        let (all, _) = ui.allocate_exact_size(vec2(wide, down * (card.y + space::L)), Sense::hover());
        for (i, topic) in Topic::ALL.into_iter().enumerate() {
            let (x, y) = (i as f32 % across, (i as f32 / across).floor());
            let at = all.min + vec2(x * (card.x + space::L), y * (card.y + space::L));
            if show_card(ui, Rect::from_min_size(at, card), topic, has_opc_ua) {
                picked = topic.pages(has_opc_ua).next();
            }
        }
    });
    picked
}

/// One topic: its icon and name, what is in it, and the names of its pages.
fn show_card(ui: &egui::Ui, rect: Rect, topic: Topic, has_opc_ua: bool) -> bool {
    let (s, col) = (ecad_widgets::SHELL, ecad_widgets::color);
    let r = ui.interact(rect, egui::Id::unique(("ecad.help.topic", topic.id())), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}: {}", topic.name(), topic.about())));
    ecad_widgets::prim::author_id(&r, &format!("ecad.help.topic.{}", topic.id()));
    let round = ecad_widgets::style::corner(radius::TILE);
    let hot = r.hovered() || r.has_focus();
    let edge = if r.has_focus() {
        s.accent
    } else if hot {
        s.line_strong
    } else {
        s.line
    };
    ui.painter().rect(rect, round, col(if hot { s.hover } else { s.raised }), Stroke::new(line::HAIRLINE_PX, col(edge)), StrokeKind::Inside);
    let inner = rect.shrink(space::XL);
    let mark = Rect::from_min_size(inner.min, vec2(size::ICON, size::ICON)).translate(vec2(0.0, (ui_type::TITLE.line - size::ICON) / 2.0));
    ecad_widgets::icons::paint(ui.painter(), mark, topic.icon(), col(s.accent_text));
    let p = ui.painter().with_clip_rect(inner.expand(space::XS).intersect(ui.clip_rect()));
    let name = p.layout_no_wrap(topic.name().to_string(), bar::font(ui, ui_type::TITLE), col(s.text));
    p.galley(pos2(mark.right() + space::M, inner.top()), name, col(s.text));
    let mut y = inner.top() + ui_type::TITLE.line + space::S;
    let pages: Vec<String> = topic.pages(has_opc_ua).map(|page| page.title()).collect();
    for (text, style, ink) in [(topic.about().to_string(), ui_type::BODY, s.text_2), (pages.join(" \u{b7} "), ui_type::SMALL, s.text_3)] {
        let g = p.layout(text, bar::font(ui, style), col(ink), inner.width());
        let high = g.size().y;
        p.galley(pos2(inner.left(), y), g, col(ink));
        y += high + space::S;
    }
    r.clicked()
}
