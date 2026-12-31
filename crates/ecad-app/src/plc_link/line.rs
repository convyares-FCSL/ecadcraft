//! What is said of the PLC over the page of a trial: its tile, with whether it is connected or live, its channels, and how long a round takes; and the rows
//! under it, for the channels that have no variable, what **Connect** matched, a PLC that runs far too slowly, and an end that left something in it. Manage ▸
//! **PLC** and the PLC workspace say the same in the same words, each in its own form.

use std::time::Duration;

use ecad_engine::simulation::plc::{LinkState, PlcStatus};
use ecad_plc_link::plc::Trouble;
use ecad_plc_link::session::{End, Standing};
use ecad_text_macros::tr;
use ecad_widgets::dialog::Dialog;
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText};

use super::matching::{Given, Notice};
use super::words::Place;
use super::{PlcLink, Tally, words};
use crate::commands::ribbon::PlcLinkRun;
use crate::shell::Tab;
use crate::shell::app::App;
use crate::simulation::bar::Does;
use crate::simulation::tile::{About, Figure, Need, Tile};

/// The stable id of what is told of the names that were matched.
const MATCHED: &str = "ecad.simulation.line.plc.matched";
/// Up to so many channels are named.
const NAMED: usize = 3;

/// What a row over the page does to the link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlcDoes {
    /// Goes to the names and opens the first list.
    MatchNames,
    MatchSpeed,
    /// Takes back what **Connect** matched.
    Undo,
    ShowMatched,
    /// What was matched was read.
    ReadMatched,
    /// How the last link ended was read.
    ReadEnd,
}

impl PlcLink {
    /// How the PLC stands. `is_going`: time passes for the trial, and no test drives it. `None`: there is no PLC to speak of.
    /// `lags`: how many times real time the circuit goes while it can't keep up.
    pub(super) fn stand(&self, is_going: bool, lags: Option<f64>) -> Option<Tile> {
        let place = Place::of(&self.kept);
        let address = self.kept.address().map(|address| address.to_string());
        if let Some(status) = &self.status {
            let is_ahead = lags.is_some_and(|goes| status.pace.is_none_or(|pace| pace.speed > goes));
            return Some(live(status, &self.not_joined, is_going, is_ahead, place, &address.unwrap_or_default()));
        }
        if self.is_there() {
            let names = self.seen.as_ref().and_then(|seen| seen.names.as_ref()).map_or(0, |names| names.len());
            let Tally { matched, of } = self.tally;
            let first = [tr!("simulation.tile.names", n = names), tr!("simulation.plc.matched_of", n = matched.to_string(), of = of.to_string())];
            let second = if self.is_held { tr!("simulation.tile.not_live_values_stay") } else { tr!("simulation.tile.not_live") };
            let figure = address.map(|address| Figure { strong: String::new(), small: address, room: "" });
            return Some(Tile { figure, ..tile(tr!("simulation.tile.connected"), Tone::Ok, &first.join(" \u{b7} "), second) });
        }
        if let Some(seen) = &self.seen {
            return Some(match &seen.standing {
                Standing::Broken(Trouble::NotRunning(state)) => {
                    let first = tr!("simulation.tile.no_program_runs");
                    tile(tr!("simulation.tile.stopped"), Tone::Warning, first, &words::state_words(*state, place))
                }
                Standing::Broken(why) if why.needs_a_person() => waits(why, place),
                Standing::Broken(why) if seen.names.is_some() => lost(why, seen.broken_for.unwrap_or_default(), place),
                Standing::Broken(why) => no_answer(why, place),
                Standing::Connecting | Standing::Working | Standing::Ended => {
                    tile(tr!("simulation.tile.connecting"), Tone::Neutral, tr!("simulation.tile.looks_up"), &address.unwrap_or_default())
                }
            });
        }
        if let Some(ending) = &self.ending {
            return Some(ended(ending.how().as_ref()));
        }
        address.map(|_| not_connected(Tone::Neutral, tr!("simulation.tile.press_connect")))
    }

    /// What is wrong with the end of the last link, and why. `None`: it put the inputs of the PLC back.
    pub(super) fn not_put_back(&self) -> Option<(&'static str, String)> {
        match self.ending.as_ref().filter(|_| !self.is_held)?.how()? {
            End::NotPutBack(why) => Some((tr!("simulation.need.not_put_back"), words::trouble(&why, Place::of(&self.kept)))),
            End::PutBack | End::LeftAsItWas => None,
        }
    }

    /// The channels that have no variable the PLC knows. Empty also where that is not known.
    pub(super) fn without_variable(&self) -> &[String] {
        match &self.status {
            Some(status) if matches!(status.state, LinkState::Working) => &self.not_joined,
            Some(_) => &[],
            None if self.is_there() => &self.missing,
            None => &[],
        }
    }
}

fn tile(word: &'static str, tone: Tone, first: &str, second: &str) -> Tile {
    Tile::new(tr!("shell.workspace.plc_tab"), word, tone, [first.to_owned(), second.to_owned()])
}

fn not_connected(tone: Tone, first: &str) -> Tile {
    tile(tr!("simulation.tile.not_connected"), tone, first, tr!("simulation.tile.connect_moves_nothing"))
}

/// How a trial that is joined stands. `not_joined`: what the channels are called that are missing.
fn live(status: &PlcStatus, not_joined: &[String], is_going: bool, is_ahead: bool, place: Place, address: &str) -> Tile {
    match &status.state {
        LinkState::Connecting { trouble: None } => {
            tile(tr!("simulation.tile.connecting"), Tone::Neutral, tr!("simulation.plc.line.going_live"), address)
        }
        LinkState::Connecting { trouble: Some(why) } | LinkState::Lost { trouble: why, .. } if why.needs_a_person() => waits(why, place),
        LinkState::Connecting { trouble: Some(why) } => no_answer(why, place),
        LinkState::Working if !is_going => {
            tile(tr!("simulation.tile.paused"), Tone::Neutral, tr!("simulation.tile.nothing_goes_over"), tr!("simulation.tile.goes_on_with"))
        }
        LinkState::Working => {
            let of = status.joined + not_joined.len();
            let first = match (status.joined, not_joined.len()) {
                (0, 0) => tr!("simulation.tile.all_switched_off").to_owned(),
                (all, 0) => tr!("simulation.tile.all_channels", n = all),
                (joined, _) => tr!("simulation.plc.line.channels", n = joined.to_string(), of = of.to_string()),
            };
            let is_slow = status.pace.is_some_and(|pace| pace.is_slow);
            let second = match () {
                () if status.joined == 0 => tr!("simulation.tile.nothing_joined").to_owned(),
                () if is_ahead => tr!("simulation.plc.line.ahead").to_owned(),
                () => tr!("simulation.tile.both_ways", address = address.to_owned()),
            };
            let figure = match (status.pace.filter(|pace| pace.is_slow), status.took) {
                (Some(pace), _) => {
                    let small = tr!("simulation.tile.of_real_time").to_owned();
                    Some(Figure { strong: format!("{:.0} %", pace.speed * 100.0), small, room: "00 %" })
                }
                (None, Some(took)) => {
                    let small = tr!("simulation.tile.a_round").to_owned();
                    Some(Figure { strong: format!("{} ms", took.as_millis()), small, room: "000 ms" })
                }
                (None, None) => None,
            };
            let is_whole = not_joined.is_empty() && status.joined > 0 && !is_slow && !is_ahead;
            let tone = if is_whole { Tone::Ok } else { Tone::Warning };
            Tile { figure, ..tile(tr!("simulation.plc.line.live"), tone, &first, &second) }
        }
        LinkState::Stopped(state) => {
            tile(tr!("simulation.tile.stopped"), Tone::Warning, tr!("simulation.tile.outputs_off"), &words::state_words(*state, place))
        }
        LinkState::Lost { trouble, since } => lost(trouble, *since, place),
        LinkState::Ended(end) => ended(end.as_ref()),
    }
}

/// Nothing was reached yet.
fn no_answer(why: &Trouble, place: Place) -> Tile {
    tile(tr!("simulation.tile.connecting"), Tone::Error, tr!("simulation.tile.no_answer"), &words::trouble(why, place))
}

/// It is not tried again before a person has settled what is wrong.
fn waits(why: &Trouble, place: Place) -> Tile {
    tile(tr!("simulation.tile.not_connected"), Tone::Error, tr!("simulation.tile.waits"), &words::trouble(why, place))
}

fn lost(why: &Trouble, since: Duration, place: Place) -> Tile {
    let first = tr!("simulation.tile.lost_for", seconds = since.as_secs().max(1).to_string());
    tile(tr!("simulation.tile.lost"), Tone::Error, &first, &words::trouble(why, place))
}

/// How a link ended. `None`: it is ending. What was not put back has a row of its own.
fn ended(end: Option<&End>) -> Tile {
    let (first, tone) = match end {
        None => (tr!("simulation.tile.end_pending"), Tone::Neutral),
        Some(End::PutBack) => (tr!("simulation.tile.end_put_back"), Tone::Neutral),
        Some(End::LeftAsItWas) => (tr!("simulation.tile.end_left"), Tone::Warning),
        Some(End::NotPutBack(_)) => (tr!("simulation.tile.press_connect"), Tone::Error),
    };
    not_connected(tone, first)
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

/// The state of `stand` where it is no tile. While live it stands on the colour of its tone, so that nobody can miss it.
pub(super) fn head(ui: &mut egui::Ui, stand: &Tile, is_live: bool) {
    let ink = ecad_widgets::color(stand.tone.text());
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
    if !is_live {
        ui.add(egui::Label::new(RichText::new(stand.word).font(font).color(ink)).truncate());
        return;
    }
    let ground = ecad_widgets::color(ecad_widgets::SHELL.panel);
    let frame = egui::Frame::new().fill(ink).corner_radius(ecad_widgets::style::corner(radius::TILE)).inner_margin(egui::Margin::symmetric(8, 1));
    frame.show(ui, |ui| ui.add(egui::Label::new(RichText::new(stand.word).font(font).color(ground)).truncate()));
}

/// The first of `names`, and how many more.
fn some_of(names: &[String]) -> String {
    let some = names.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    let more = names.len().saturating_sub(NAMED);
    if more > 0 { tr!("simulation.plc.lists.and_more", names = some, n = more) } else { some }
}

/// How many names **Connect** matched, and which. `undo`, `show` and `read`: what its buttons and its cross do.
fn matched<D: Clone>(notice: &Notice, undo: Option<D>, show: D, read: D) -> Need<D> {
    let given = notice.given.iter().map(|given: &Given| format!("{} {}", given.called, given.variable)).collect::<Vec<_>>();
    let (title, says) = (tr!("simulation.plc.matched_now", n = given.len()), tr!("simulation.plc.lists.filled_in", names = some_of(&given)));
    let undo = undo.map(|undo| (tr!("simulation.plc.undo"), undo));
    let buttons = undo.into_iter().chain([(tr!("simulation.plc.show"), show)]).collect();
    Need { buttons, cross: Some(read), whole: given.join("\n"), ..Need::new(About::PlcMatched, Tone::Neutral, title, says) }
}

impl App {
    /// How the PLC stands, for its tile over the page. `None`: there is no PLC to speak of.
    pub(crate) fn plc_tile(&self) -> Option<Tile> {
        self.plc_link.stand(self.is_trial_going(), self.trial_lags())
    }

    /// What of the PLC waits for the person.
    pub(crate) fn plc_needs(&self) -> Vec<Need<Does>> {
        let plc = &self.plc_link;
        let is_joined = plc.is_joined();
        let mut needs = Vec::new();
        if let Some((title, why)) = plc.not_put_back() {
            needs.push(Need { cross: Some(Does::Plc(PlcDoes::ReadEnd)), ..Need::new(About::PlcEnd, Tone::Error, title, why) });
        }
        let without = plc.without_variable();
        if !without.is_empty() {
            let title = tr!("simulation.need.no_variable", n = without.len());
            let names = some_of(without);
            let says = if is_joined { format!("{names}. {}", tr!("simulation.plc.line.live_off_to_match")) } else { names };
            let buttons = (!is_joined).then(|| (tr!("simulation.plc.match_names"), Does::Plc(PlcDoes::MatchNames))).into_iter().collect();
            needs.push(Need { buttons, whole: without.join("\n"), ..Need::new(About::PlcNames, Tone::Warning, title, says) });
        }
        let pace = plc.status.as_ref().filter(|status| !status.is_matching_speed).and_then(|status| status.pace);
        if pace.is_some_and(|pace| pace.is_slow) {
            let buttons = vec![(tr!("simulation.plc.match_speed"), Does::Plc(PlcDoes::MatchSpeed))];
            needs.push(Need { buttons, ..Need::new(About::PlcSlow, Tone::Warning, tr!("simulation.need.slow"), tr!("simulation.plc.slow_how")) });
        }
        if let Some(notice) = &plc.notice {
            // While it is live the names stay as they are.
            let undo = (!is_joined).then_some(Does::Plc(PlcDoes::Undo));
            needs.push(matched(notice, undo, Does::Plc(PlcDoes::ShowMatched), Does::Plc(PlcDoes::ReadMatched)));
        }
        needs
    }

    pub(crate) fn do_to_plc(&mut self, does: PlcDoes) {
        match does {
            PlcDoes::MatchNames => self.match_names_by_hand(None),
            PlcDoes::MatchSpeed => self.run_of_plc(PlcLinkRun::MatchSpeed),
            PlcDoes::Undo => self.undo_matching(),
            PlcDoes::ShowMatched => {
                self.plc_link.notice = None;
                self.show_plc_names();
            }
            PlcDoes::ReadMatched => self.plc_link.notice = None,
            PlcDoes::ReadEnd => self.plc_link.ending = None,
        }
    }
}

/// What a line over the lists of the PLC workspace does.
#[derive(Debug, Clone, Copy)]
enum InLists {
    NextWrong,
    ReadEnd,
    Undo,
    ShowNext,
    ReadMatched,
}

impl PlcLink {
    /// How the PLC stands for the lists of the PLC workspace. `None`: none is connected, and none was let go just now.
    fn stand_of_lists(&self) -> Option<Need<InLists>> {
        let need = |tone, title: &str, says: String| Need::new(About::Plc, tone, title, says);
        if let Some((title, why)) = self.not_put_back() {
            return Some(Need { cross: Some(InLists::ReadEnd), ..need(Tone::Error, title, why) });
        }
        let stand = self.stand(false, None).filter(|_| self.connection.is_some() || self.ending.is_some())?;
        if !self.is_there() {
            return Some(need(stand.tone, stand.word, stand.words()));
        }
        let names = self.seen.as_ref().and_then(|seen| seen.names.as_ref()).map_or(0, |names| names.len());
        let mut says = vec![tr!("simulation.tile.names", n = names)];
        // The names are made ready to look up in a moment.
        let Some(listed) = &self.listed else { return Some(need(Tone::Neutral, stand.word, says.concat())) };
        let super::listed::Tally { named, missing, unfit, constant, read_only } = listed.tally;
        if missing > 0 {
            says.push(tr!("simulation.plc.lists.missing", n = missing, of = named.to_string()));
        }
        if unfit > 0 {
            says.push(tr!("simulation.plc.lists.unfit", n = unfit));
        }
        if constant > 0 {
            says.push(tr!("simulation.plc.lists.constant", n = constant));
        }
        if read_only > 0 {
            says.push(tr!("simulation.plc.lists.read_only", n = read_only));
        }
        if named == 0 {
            says.push(tr!("simulation.plc.lists.none_named").to_owned());
        } else if says.len() == 1 {
            says.push(tr!("simulation.plc.lists.all_there", n = named));
        }
        if self.is_held {
            says.push(tr!("simulation.tile.values_stay").to_owned());
        }
        let tone = if missing + unfit + constant + read_only > 0 { Tone::Warning } else { Tone::Neutral };
        let buttons = if listed.next_wrong(None).is_some() { vec![(tr!("simulation.plc.match_names"), InLists::NextWrong)] } else { Vec::new() };
        Some(Need { buttons, ..need(tone, stand.word, says.join(" \u{b7} ")) })
    }
}

impl App {
    /// Over the lists of the PLC workspace, at the top of `room`: how the PLC stands and how many names it does not have, and what **Connect** matched.
    /// The room left under it, which is all of it while no PLC is connected.
    pub(crate) fn plc_lines_over_lists(&mut self, ui: &mut egui::Ui, room: Rect) -> Rect {
        let stand = self.plc_link.stand_of_lists();
        let notice = self.plc_link.notice.as_ref().map(|notice| matched(notice, Some(InLists::Undo), InLists::ShowNext, InLists::ReadMatched));
        if stand.is_none() && notice.is_none() {
            return room;
        }
        let line = room.with_max_y(room.top() + size::CONTROL + 2.0 * space::XS);
        // Side by side: the lists under them stay where they are when what was matched is read.
        let half = (line.width() - space::M) / 2.0;
        let place = if notice.is_some() { line.with_max_x(line.left() + half) } else { line };
        let mut pressed = stand.and_then(|stand| stand.show(ui, place, None));
        if let Some(need) = notice {
            ecad_widgets::live::announce_new(ui.ctx(), MATCHED, &format!("{}. {}", need.title, need.says));
            pressed = need.show(ui, line.with_min_x(line.right() - half), None).or(pressed);
        }
        match pressed {
            Some(InLists::NextWrong) => self.edit_next_wrong(),
            Some(InLists::ReadEnd) => self.plc_link.ending = None,
            Some(InLists::Undo) => self.undo_matching(),
            Some(InLists::ShowNext) => self.show_next_given(),
            Some(InLists::ReadMatched) => self.plc_link.notice = None,
            None => {}
        }
        room.with_min_y(line.bottom() + space::M)
    }

    /// Stores the variable that was picked or typed in the I/O list.
    pub(crate) fn name_in_list(&mut self, list: crate::shell::ListsView, named: crate::reports::plain_list::Named) {
        let done = self.name_channel_at(named.channel, &named.variable);
        if let (Err(why), Some(list)) = (done, self.dialogs.reports.as_mut().and_then(|r| r.plain_mut(list))) {
            list.refuse_named(named.row, why.to_string());
        }
    }

    /// Opens the list of the next channel whose variable is not right, after the one picked.
    fn edit_next_wrong(&mut self) {
        let picked = self.dialogs.reports.as_ref().and_then(|r| r.io.picked_channel()).map(|row| (row.slot, row.index));
        let Some((slot, index)) = self.plc_link.listed.as_ref().and_then(|listed| listed.next_wrong(picked)) else { return };
        self.shell.state.set_tab(Tab::Cards);
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.io.edit_variable(slot, index);
        }
    }

    /// Goes to the next channel that **Connect** gave a variable to.
    fn show_next_given(&mut self) {
        let Some(notice) = &mut self.plc_link.notice else { return };
        let given = notice.given.get(notice.next).and_then(|given| super::listed::key_of(&given.id));
        notice.next = (notice.next + 1).checked_rem(notice.given.len()).unwrap_or(0);
        let Some((slot, index)) = given else { return };
        self.shell.state.set_tab(Tab::Cards);
        if let Some(r) = self.dialogs.reports.as_mut() {
            r.io.show_channel(slot, index);
        }
    }
}
