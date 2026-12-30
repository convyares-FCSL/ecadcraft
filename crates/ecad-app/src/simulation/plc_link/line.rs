//! What the line over the page says of the PLC link: that it connects, works, stands with a stopped PLC, is lost or has ended; and under it,
//! while the PLC runs far too slowly, why that is and what helps.

use ecad_engine::simulation::plc::{LinkState, PlcStatus};
use ecad_plc_link::session::{End, Ending};
use ecad_text_macros::tr;
use ecad_widgets::dialog::Dialog;
use ecad_widgets::prim::{self, Button, IconButton, Tone};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, vec2};

use super::words;
use crate::commands::ribbon::PlcLinkRun;
use crate::shell::app::App;

/// The stable ids of what is said, and of the strip under the line.
const SAID: &str = "ecad.simulation.line.plc";
const SLOW: &str = "ecad.simulation.line.plc.slow";

/// How the link stands, in words with their tone. `address`: that of the PLC.
pub(super) fn says(status: &PlcStatus, address: Option<&str>, is_elsewhere: bool) -> (String, Tone) {
    match &status.state {
        LinkState::Connecting { trouble: None } => (tr!("simulation.plc.line.connecting").into(), Tone::Neutral),
        LinkState::Connecting { trouble: Some(why) } => {
            (tr!("simulation.plc.line.no_connection", why = words::trouble(why, is_elsewhere)), Tone::Error)
        }
        LinkState::Working => {
            let port = address.and_then(|address| address.rsplit_once(':')).map_or("", |(_, port)| port);
            let took = status.took.unwrap_or_default().as_millis();
            let works = tr!("simulation.plc.line.works", port = port.to_owned(), channels = status.joined.to_string(), ms = took.to_string());
            (works, Tone::Ok)
        }
        LinkState::Stopped(state) => (tr!("simulation.plc.line.stopped", why = words::state_words(*state)), Tone::Warning),
        LinkState::Lost { trouble, since } => {
            let why = words::trouble(trouble, is_elsewhere);
            (tr!("simulation.plc.line.lost", seconds = since.as_secs().to_string(), why = why), Tone::Error)
        }
        LinkState::Ended(end) => ended(end.as_ref(), is_elsewhere),
    }
}

/// How a link ended. `None`: it is ending.
fn ended(end: Option<&End>, is_elsewhere: bool) -> (String, Tone) {
    match end {
        None => (tr!("simulation.plc.end.pending").into(), Tone::Neutral),
        Some(End::PutBack) => (tr!("simulation.plc.end.put_back").into(), Tone::Ok),
        Some(End::LeftAsItWas) => (tr!("simulation.plc.end.left").into(), Tone::Warning),
        Some(End::NotPutBack(why)) => (tr!("simulation.plc.end.not_put_back", why = words::trouble(why, is_elsewhere)), Tone::Error),
    }
}

/// Says that a window that is to close waits for the PLC.
pub(super) fn closing(ctx: &egui::Context) {
    let title = tr!("simulation.plc.closing.title");
    ecad_widgets::live::announce_new(ctx, "ecad.simulation.plc.closing", title);
    Dialog::new(egui::Id::unique("ecad.simulation.plc.closing"), title, "ecad.simulation.plc.closing").small().required().show(
        ctx,
        |ui| prim::body(ui, tr!("simulation.plc.closing.how"), false),
        |_| {},
    );
}

impl App {
    /// Says in the line over the page how the link stands, or how the last one ended. `most`: the width it may take. Whether it said something.
    pub(in crate::simulation) fn plc_words(&mut self, ui: &mut egui::Ui, most: f32) -> bool {
        let plc = &self.simulation.plc;
        let elsewhere = plc.kept.is_elsewhere;
        let (text, tone) = if let Some(status) = &plc.status {
            says(status, plc.kept.address().map(|address| address.to_string()).as_deref(), elsewhere)
        } else if let Some(ending) = &plc.ending {
            ended(ending.how().as_ref(), elsewhere)
        } else {
            return false;
        };
        let has_failed = plc.status.is_none() && matches!(plc.ending.as_ref().and_then(Ending::how), Some(End::NotPutBack(_)));
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
        let label = egui::Label::new(RichText::new(&text).font(font).color(ecad_widgets::color(tone.text()))).truncate();
        let shown = ui.scope(|ui| {
            ui.set_max_width(most);
            ui.add(label)
        });
        let shown = shown.inner.on_hover_text(&text);
        // Not each second that it is lost longer, and not each round.
        let news = format!("{tone:?} {}", plc.status.is_some());
        let was = shown.ctx.data(|d| d.get_temp::<String>(egui::Id::unique(SAID)));
        if was.as_ref() != Some(&news) {
            shown.ctx.data_mut(|d| d.insert_temp(egui::Id::unique(SAID), news));
            ecad_widgets::live::announce(&shown.ctx, &text);
        }
        if has_failed && ui.add(IconButton::new(Icon::Close, tr!("simulation.line.dead_read"))).clicked() {
            self.simulation.plc.ending = None;
        }
        true
    }

    /// Under the line over the page at `line`: that the PLC runs far too slowly, until the person matches it or has read it.
    pub(in crate::simulation) fn plc_slow_strip(&mut self, ui: &egui::Ui, line: Rect) {
        let plc = &self.simulation.plc;
        let slow = plc.status.as_ref().filter(|status| !status.is_matching_speed && !plc.read_slow).and_then(|status| status.pace);
        let Some(pace) = slow.filter(|pace| pace.is_slow) else { return };
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let place = Rect::from_min_size(line.left_bottom() + vec2(0.0, space::XS), line.size());
        let (mut is_matched, mut is_read) = (false, false);
        egui::Area::new(egui::Id::unique(SLOW)).order(egui::Order::Middle).fixed_pos(place.min).constrain(false).show(ui.ctx(), |ui| {
            let corner = ecad_widgets::style::corner(radius::TILE);
            ui.painter().add(ecad_widgets::style::shadow().as_shape(place, corner));
            let edge = egui::Stroke::new(line::HAIRLINE_PX, c32(s.warning));
            ui.painter().rect(place, corner, c32(s.warning.at_percent(s.pill_percent).over(s.panel)), edge, egui::StrokeKind::Inside);
            ui.allocate_rect(place, egui::Sense::hover());
            let row = place.shrink2(vec2(space::L, space::XXS));
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
            ui.set_clip_rect(place);
            ui.spacing_mut().item_spacing.x = space::M;
            is_read = ui.add(IconButton::new(Icon::Close, tr!("simulation.line.dead_read"))).clicked();
            is_matched = ui.add(Button::new(tr!("simulation.plc.match_speed")).small()).clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let font = |ui: &egui::Ui, style| ecad_widgets::fonts::font(ui.ctx(), style);
                let percent = (pace.speed * 100.0).round();
                let slow = tr!("simulation.plc.slow", percent = percent.to_string());
                let says = RichText::new(&slow).font(font(ui, ui_type::BODY_EMPHASIS)).color(c32(s.warning));
                ui.add(egui::Label::new(says));
                let how = RichText::new(tr!("simulation.plc.slow_how")).font(font(ui, ui_type::BODY)).color(c32(s.text));
                ui.add(egui::Label::new(how).truncate());
                ecad_widgets::live::announce_new(ui.ctx(), SLOW, tr!("simulation.plc.slow_how"));
            });
        });
        if is_matched {
            self.run_of_plc(PlcLinkRun::MatchSpeed);
        }
        self.simulation.plc.read_slow |= is_read;
    }
}

/// The least room that the words of the link leave to what else the line says.
pub(in crate::simulation) const LEAVES: f32 = 12.0 * size::CONTROL;
