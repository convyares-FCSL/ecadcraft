//! What the line over the page says of the PLC: that it is not connected; connected, with nothing going over; live, with how many of the channels, and
//! which are missing, and that its program runs ahead of a circuit that lags; paused, stopped, lost or ended. Under it: what **Connect** matched, once; and while the PLC runs far too slowly, why that is and
//! what helps.

use std::time::Duration;

use ecad_engine::simulation::plc::{LinkState, PlcStatus};
use ecad_plc_link::plc::Trouble;
use ecad_plc_link::session::{End, Ending, Standing};
use ecad_text_macros::tr;
use ecad_widgets::dialog::Dialog;
use ecad_widgets::prim::{self, Button, IconButton, Tone};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, vec2};

use super::{PlcLink, Tally, words};
use crate::commands::ribbon::PlcLinkRun;
use crate::shell::app::App;

/// The stable ids of what is said, and of the strips under the line.
const SAID: &str = "ecad.simulation.line.plc";
const SLOW: &str = "ecad.simulation.line.plc.slow";
const MATCHED: &str = "ecad.simulation.line.plc.matched";
/// Up to so many channels that are missing are named.
const NAMED: usize = 3;
/// The room a button at the end of the words takes.
const BUTTON_W: f32 = 130.0;

/// How the PLC stands, in words.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Stand {
    /// What matters most: whether it is connected, and whether it is live.
    pub(super) head: String,
    pub(super) more: String,
    pub(super) tone: Tone,
    /// The values go both ways now.
    is_live: bool,
    /// There are channels to be matched, and they can be now.
    can_match: bool,
}

impl Stand {
    fn new(head: impl Into<String>, tone: Tone) -> Stand {
        Stand { head: head.into(), more: String::new(), tone, is_live: false, can_match: false }
    }

    /// It with the program ahead of the circuit.
    fn ahead(self) -> Stand {
        let more = format!("{}  {}", tr!("simulation.plc.line.ahead"), self.more).trim_end().to_owned();
        Stand { more, tone: Tone::Warning, ..self }
    }

    /// All it says, in one line.
    pub(super) fn whole(&self) -> String {
        format!("{}  {}", self.head, self.more).trim_end().to_owned()
    }
}

impl PlcLink {
    /// How the PLC stands. `is_going`: time passes for the trial, and no test drives it. `None`: there is no PLC to speak of.
    /// `lags`: how many times real time the circuit goes while it can't keep up.
    pub(super) fn stand(&self, is_going: bool, lags: Option<f64>) -> Option<Stand> {
        let elsewhere = self.kept.is_elsewhere;
        if let Some(status) = &self.status {
            let stand = live(status, &self.not_joined, is_going, elsewhere);
            let is_ahead = lags.is_some_and(|goes| status.pace.is_none_or(|pace| pace.speed > goes));
            return Some(if stand.is_live && is_ahead { stand.ahead() } else { stand });
        }
        if self.is_there() {
            let address = self.kept.address().map(|address| address.to_string()).unwrap_or_default();
            let names = self.seen.as_ref().and_then(|seen| seen.names.as_ref()).map_or(0, |names| names.len());
            let Tally { matched, of } = self.tally;
            let more = tr!("simulation.plc.line.names", address = address, names = names.to_string(), n = matched.to_string(), of = of.to_string());
            let more = if self.is_held { format!("{more}  {}", tr!("simulation.plc.line.values_stay")) } else { more };
            let can_match = !self.missing.is_empty();
            let more = if can_match { format!("{more}  {}", missing(&self.missing)) } else { more };
            return Some(Stand { more, can_match, ..Stand::new(tr!("simulation.plc.line.connected"), Tone::Neutral) });
        }
        if let Some(seen) = &self.seen {
            return Some(match &seen.standing {
                Standing::Broken(Trouble::NotRunning(state)) => {
                    Stand { more: words::state_words(*state), ..Stand::new(tr!("simulation.plc.line.no_program_runs"), Tone::Warning) }
                }
                Standing::Broken(why) if seen.names.is_some() => lost(why, seen.broken_for.unwrap_or_default(), elsewhere),
                Standing::Broken(why) => Stand::new(tr!("simulation.plc.line.no_connection", why = words::trouble(why, elsewhere)), Tone::Error),
                Standing::Connecting | Standing::Working | Standing::Ended => Stand::new(tr!("simulation.plc.line.connecting"), Tone::Neutral),
            });
        }
        if let Some(ending) = &self.ending {
            let (says, tone) = ended(ending.how().as_ref(), elsewhere);
            return Some(Stand::new(says, tone));
        }
        self.kept.address().map(|_| Stand::new(tr!("simulation.plc.line.not_connected"), Tone::Neutral))
    }
}

/// How a trial that is joined stands. `not_joined`: what the channels are called that are missing.
fn live(status: &PlcStatus, not_joined: &[String], is_going: bool, is_elsewhere: bool) -> Stand {
    match &status.state {
        LinkState::Connecting { trouble: None } => Stand::new(tr!("simulation.plc.line.going_live"), Tone::Neutral),
        LinkState::Connecting { trouble: Some(why) } => {
            Stand::new(tr!("simulation.plc.line.no_connection", why = words::trouble(why, is_elsewhere)), Tone::Error)
        }
        LinkState::Working if !is_going => Stand::new(tr!("simulation.plc.line.paused"), Tone::Neutral),
        LinkState::Working if status.joined == 0 => {
            // With every channel switched off there is nothing to match.
            let more = if not_joined.is_empty() { String::new() } else { tr!("simulation.plc.line.live_off_to_match").to_owned() };
            Stand { more, is_live: true, ..Stand::new(tr!("simulation.plc.line.nothing_joined"), Tone::Warning) }
        }
        LinkState::Working => {
            let of = status.joined + not_joined.len();
            let channels = tr!("simulation.plc.line.channels", n = status.joined.to_string(), of = of.to_string());
            let head = tr!("simulation.plc.line.live").to_owned();
            if not_joined.is_empty() {
                let ms = status.took.unwrap_or_default().as_millis();
                return Stand { more: format!("{channels}  {ms} ms"), is_live: true, ..Stand::new(head, Tone::Ok) };
            }
            let more = format!("{channels}  {}  {}", missing(not_joined), tr!("simulation.plc.line.live_off_to_match"));
            Stand { more, is_live: true, ..Stand::new(head, Tone::Warning) }
        }
        LinkState::Stopped(state) => Stand::new(tr!("simulation.plc.line.stopped", why = words::state_words(*state)), Tone::Warning),
        LinkState::Lost { trouble, since } => lost(trouble, *since, is_elsewhere),
        LinkState::Ended(end) => {
            let (says, tone) = ended(end.as_ref(), is_elsewhere);
            Stand::new(says, tone)
        }
    }
}

/// Which channels are not joined, or how many.
fn missing(names: &[String]) -> String {
    if names.len() <= NAMED {
        tr!("simulation.plc.line.missing", names = names.join(", "))
    } else {
        tr!("simulation.plc.line.missing_n", n = names.len())
    }
}

fn lost(why: &Trouble, since: Duration, is_elsewhere: bool) -> Stand {
    let why = words::trouble(why, is_elsewhere);
    Stand::new(tr!("simulation.plc.line.lost", seconds = since.as_secs().to_string(), why = why), Tone::Error)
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

/// The head of what is said. While live it stands on the colour of its tone, so that nobody can miss it.
pub(super) fn head(ui: &mut egui::Ui, stand: &Stand) -> egui::Response {
    let ink = ecad_widgets::color(stand.tone.text());
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
    if !stand.is_live {
        return ui.add(egui::Label::new(RichText::new(&stand.head).font(font).color(ink)).truncate());
    }
    let ground = ecad_widgets::color(ecad_widgets::SHELL.panel);
    let frame = egui::Frame::new().fill(ink).corner_radius(ecad_widgets::style::corner(radius::TILE)).inner_margin(egui::Margin::symmetric(8, 1));
    frame.show(ui, |ui| ui.add(egui::Label::new(RichText::new(&stand.head).font(font).color(ground)).truncate())).inner
}

/// A strip in `tone` at `place`, with `says` and after it `how`. Which of `buttons` was pressed, and the cross after them.
fn strip(ctx: &egui::Context, id: &'static str, place: Rect, tone: Tone, [says, how]: [&str; 2], buttons: &[&str]) -> Option<usize> {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let mut pressed = None;
    egui::Area::new(egui::Id::unique(id)).order(egui::Order::Middle).fixed_pos(place.min).constrain(false).show(ctx, |ui| {
        let corner = ecad_widgets::style::corner(radius::TILE);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(place, corner));
        let edge = egui::Stroke::new(line::HAIRLINE_PX, c32(tone.text()));
        ui.painter().rect(place, corner, c32(tone.ground().over(s.panel)), edge, egui::StrokeKind::Inside);
        ui.allocate_rect(place, egui::Sense::hover());
        let row = place.shrink2(vec2(space::L, space::XXS));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::right_to_left(egui::Align::Center)));
        ui.set_clip_rect(place);
        ui.spacing_mut().item_spacing.x = space::M;
        if ui.add(IconButton::new(Icon::Close, tr!("simulation.line.dead_read"))).clicked() {
            pressed = Some(buttons.len());
        }
        for (at, words) in buttons.iter().enumerate().rev() {
            if ui.add(Button::new(words).small()).clicked() {
                pressed = Some(at);
            }
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let font = |ui: &egui::Ui, style| ecad_widgets::fonts::font(ui.ctx(), style);
            let says = RichText::new(says).font(font(ui, ui_type::BODY_EMPHASIS)).color(c32(tone.text()));
            ui.add(egui::Label::new(says));
            let how = RichText::new(how).font(font(ui, ui_type::BODY)).color(c32(s.text));
            ui.add(egui::Label::new(how).truncate());
        });
    });
    pressed
}

impl App {
    /// Whether what goes on in the trial goes over a link.
    pub(super) fn is_trial_going(&self) -> bool {
        self.simulation.now.is_running && !self.simulation.now.is_testing
    }

    /// Says in the line over the page how the PLC stands. `most`: the width it may take. Whether it said something.
    pub(in crate::simulation) fn plc_words(&mut self, ui: &mut egui::Ui, most: f32) -> bool {
        let plc = &self.simulation.plc;
        let Some(stand) = plc.stand(self.is_trial_going(), self.simulation.now.lags) else { return false };
        let has_failed = !plc.is_held && matches!(plc.ending.as_ref().and_then(Ending::how), Some(End::NotPutBack(_)));
        let whole = stand.whole();
        let most = if stand.can_match { (most - BUTTON_W).max(0.0) } else { most };
        let shown = ui.scope(|ui| {
            ui.set_max_width(most);
            let shown = head(ui, &stand);
            if !stand.more.is_empty() {
                let ink = if stand.tone == Tone::Warning { stand.tone.text() } else { ecad_widgets::SHELL.text };
                let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY);
                ui.add(egui::Label::new(RichText::new(&stand.more).font(font).color(ecad_widgets::color(ink))).truncate()).on_hover_text(&whole);
            }
            shown
        });
        let shown = shown.inner.on_hover_text(&whole);
        // Not each second that it is lost longer, and not each round.
        let news = format!("{:?} {} {}", stand.tone, stand.is_live, stand.head.split_once(' ').map_or(stand.head.as_str(), |(first, _)| first));
        let was = shown.ctx.data(|d| d.get_temp::<String>(egui::Id::unique(SAID)));
        if was.as_ref() != Some(&news) {
            shown.ctx.data_mut(|d| d.insert_temp(egui::Id::unique(SAID), news));
            ecad_widgets::live::announce(&shown.ctx, &whole);
        }
        if stand.can_match && ui.add(Button::new(tr!("simulation.plc.match_names")).small()).clicked() {
            self.match_names_by_hand(None);
        }
        if has_failed && ui.add(IconButton::new(Icon::Close, tr!("simulation.line.dead_read"))).clicked() {
            self.simulation.plc.ending = None;
        }
        true
    }

    /// Under the line over the page at `line`: what **Connect** matched, and that the PLC runs far too slowly, each until the person has read it.
    pub(in crate::simulation) fn plc_strips(&mut self, ctx: &egui::Context, line: Rect) {
        let mut place = line.translate(vec2(0.0, line.height() + space::XS));
        // What was refused stands there first.
        let refused = ctx.memory(|m| m.area_rect(egui::Id::unique("ecad.shell.intent")));
        if let Some(refused) = refused.filter(|refused| self.shell.tools.intent.refusal.is_some() && refused.top() < place.bottom() + place.height())
        {
            place = place.translate(vec2(0.0, refused.bottom() + space::S - place.top()));
        }
        if let Some(count) = self.simulation.plc.notice.as_ref().map(|notice| notice.count) {
            let says = tr!("simulation.plc.matched_now", n = count);
            // While it is live the names stay as they are.
            let undo = (!self.simulation.plc.is_joined()).then(|| tr!("simulation.plc.undo"));
            let buttons: Vec<&str> = undo.into_iter().chain([tr!("simulation.plc.show")]).collect();
            let show = buttons.len() - 1;
            match strip(ctx, MATCHED, place, Tone::Neutral, [&says, ""], &buttons) {
                Some(at) if at < show => self.undo_matching(),
                Some(at) if at == show => {
                    self.simulation.plc.notice = None;
                    self.show_plc_names();
                }
                Some(_) => self.simulation.plc.notice = None,
                None => {}
            }
            ecad_widgets::live::announce_new(ctx, MATCHED, &says);
            place = place.translate(vec2(0.0, place.height() + space::XS));
        }
        let plc = &self.simulation.plc;
        let slow = plc.status.as_ref().filter(|status| !status.is_matching_speed && !plc.read_slow).and_then(|status| status.pace);
        let Some(pace) = slow.filter(|pace| pace.is_slow) else { return };
        let percent = (pace.speed * 100.0).round();
        let says = tr!("simulation.plc.slow", percent = percent.to_string());
        match strip(ctx, SLOW, place, Tone::Warning, [&says, tr!("simulation.plc.slow_how")], &[tr!("simulation.plc.match_speed")]) {
            Some(0) => self.run_of_plc(PlcLinkRun::MatchSpeed),
            Some(_) => self.simulation.plc.read_slow = true,
            None => {}
        }
        ecad_widgets::live::announce_new(ctx, SLOW, tr!("simulation.plc.slow_how"));
    }
}

/// The least room that the words of the link leave to what else the line says.
pub(in crate::simulation) const LEAVES: f32 = 12.0 * size::CONTROL;
