//! The card **Check**: what is wrong in the circuit that is tried, and what was, on every page.
//!
//! # Semantics
//! - The newest is first. What is over stays, paler, with from when to when, until **Clear** or the next Run, so that a short that tripped
//!   its breaker at once can still be read. After Stop it is there still.
//! - What the drawing does not say is there too: a device nothing is known of with what is dead behind it, a line nothing feeds, and one that
//!   could be fed in more than one way, with what it was taken for and the way to settle it. So is a line whose way back is not known, one that meets earth
//!   with nothing that leads back from there, a name that stands behind two breakers, and lines of one phase each with something between them.
//! - The breakers and fuses whose rated current is not typed are one row, so that a person knows before a trial of them that they never trip.
//! - While the trial is joined to a PLC each input that its program does not get is there once, with the reason.
//! - It is about the circuit at work, not the project's own checks ([`crate::checks`]), and nothing of it goes there.

use ecad_electrical::checks::Severity;
use ecad_engine::Project;
use ecad_engine::simulation::Trial;
use ecad_engine::simulation::wrongs::{Cause, Wrong};
use ecad_model::{DeviceId, PageId, Pt};
use ecad_simulation::model::{Kind, Part, Thing, Unknown};
use ecad_simulation::read::{Doubt, Is};
use ecad_simulation::run::{Act, Fault, Source, State};
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Button};
use ecad_widgets::tokens::{line, size, space, ui_type};
use eframe::egui::{self, RichText, pos2, vec2};

use super::{bar, words};
use crate::plc_link::Unmatched;
use crate::shell::app::App;
use crate::text::said;

/// Room for the mark at the left of a row.
const MARK_W: f32 = 22.0;
/// How strong what is over is drawn.
const OVER: f32 = 0.55;
/// The most breakers with no rated current that are named: the rest are counted.
const NAMED: usize = 20;
/// The most rows drawn: the rest are counted.
const DRAWN: usize = 100;

/// What the button of a row does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Help {
    Reset(Act),
    Mend(Act),
    Why(Thing),
    Give(DeviceId),
    Supply,
    /// The table of the potentials, at what feeds this one.
    FedBy(String),
}

/// A row, in words.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Said {
    pub(crate) severity: Severity,
    pub(crate) name: String,
    pub(crate) says: String,
    /// From when, and to when where it is over, in milliseconds of the circuit.
    pub(crate) from_ms: u64,
    pub(crate) to_ms: Option<u64>,
    /// The person did it.
    pub(crate) yours: bool,
    pub(crate) place: Option<(PageId, Pt)>,
    pub(crate) page: Option<String>,
    pub(crate) help: Option<Help>,
}

/// The rows, and what they were read for: the trial, its count of changes and that of the link to a PLC.
#[derive(Debug, Default)]
pub(crate) struct Check {
    pub(super) of: Option<(u64, u64, u64)>,
    pub(crate) rows: Vec<Said>,
}

/// What a person did in the card.
enum Did {
    GoTo(Option<(PageId, Pt)>),
    Help(Help, egui::Pos2),
}

/// What went wrong, in words.
pub(super) fn cause(cause: &Cause) -> String {
    match cause {
        Cause::ByItself(what) => said(&what.sentence()),
        Cause::TooMuch { amps, rated } => {
            tr!("simulation.check.too_much", amps = words::amps(*amps, true), rated = words::amps(*rated, true))
        }
        Cause::Tripped => tr!("simulation.trouble.by_hand").into(),
        Cause::Cut => tr!("simulation.check.cut").into(),
        Cause::Lost => tr!("simulation.check.lost").into(),
        Cause::Fault(Fault::Welded) => tr!("simulation.check.welded").into(),
        Cause::Fault(Fault::CoilStuck) => tr!("simulation.check.stuck").into(),
        Cause::Fault(Fault::Jammed) => tr!("simulation.state.jammed").into(),
        Cause::Fault(Fault::BurntOut) => tr!("simulation.trouble.burnt_out").into(),
        Cause::Fault(Fault::Under) => tr!("simulation.check.fails_under").into(),
        Cause::Fault(Fault::Over) => tr!("simulation.check.fails_over").into(),
    }
}

/// What helps against `w` as the circuit stands.
fn help(t: &Trial, w: &Wrong) -> Option<Help> {
    if w.to_ms.is_some() {
        return None;
    }
    match (&w.cause, w.thing) {
        (Cause::Cut, Thing::Wire(wire)) => return Some(Help::Mend(Act::MendWire(wire))),
        (Cause::Fault(_), thing) => return Some(Help::Mend(Act::Mend(thing))),
        (_, Thing::Mains(mains)) => return (!t.run().has_mains(mains)).then_some(Help::Mend(Act::GiveBack(Source::Mains(mains)))),
        (Cause::Lost, Thing::Part(part)) => return Some(Help::Mend(Act::GiveBack(Source::Supply(part)))),
        (_, Thing::Part(_) | Thing::Wire(_) | Thing::Output(..) | Thing::Input(..)) => {}
    }
    let Thing::Part(part) = w.thing else { return None };
    let is_supply = |part: Part| matches!(t.run().circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()), Some(Kind::Supply(_)));
    match t.run().state(part)? {
        State::Tripped if is_supply(part) => Some(Help::Mend(Act::GiveBack(Source::Supply(part)))),
        State::Tripped => Some(Help::Reset(Act::Reset(part))),
        State::Broken => Some(Help::Mend(Act::Mend(w.thing))),
        State::Unknown
        | State::Joined
        | State::Off
        | State::On
        | State::PulledIn
        | State::Lit
        | State::Working
        | State::Turning { .. }
        | State::Jammed
        | State::At { .. }
        | State::WaitsForReset
        | State::WaitsForFeedback
        | State::WaitsForChannel
        // Its row says why itself.
        | State::InFault => t.run().why_off(part).map(|_| Help::Why(w.thing)),
    }
}

/// Every row of the trial `t`, the newest first.
fn rows(p: &Project, t: &Trial, unmatched: &[Unmatched]) -> Vec<Said> {
    let number = |place: &Option<(PageId, Pt)>| place.map(|(page, _)| ecad_model::document::book::page_number(p.ledger.document(), page));
    let wrong = |w: &Wrong| {
        let place = p.trial_place(t, w.thing, None);
        Said {
            severity: w.cause.severity(),
            name: t.name(w.thing),
            says: cause(&w.cause),
            from_ms: w.from_ms,
            to_ms: w.to_ms,
            yours: w.cause.by_hand() && !t.is_testing(),
            page: number(&place),
            place,
            help: help(t, w),
        }
    };
    let still = |severity, name: String, says: String, place, help| Said {
        severity,
        name,
        says,
        from_ms: 0,
        to_ms: None,
        yours: false,
        page: number(&place),
        place,
        help,
    };
    let mut out: Vec<Said> = t.wrongs().iter().rev().map(wrong).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.from_ms));
    out.extend(bar::dead(p, t).into_iter().map(|d| {
        let says = tr!("simulation.check.not_known", dead = bar::named(&d.behind));
        still(Severity::Warning, d.name, says, p.symbol_place(d.device, None), d.can_give.then_some(Help::Give(d.device)))
    }));
    out.extend(unmatched.iter().map(|of| {
        let name = format!("{}  {}", t.name(of.thing), p.trial_words(t, of.thing));
        still(Severity::Warning, name.trim_end().to_owned(), of.says.clone(), p.trial_place(t, of.thing, None), None)
    }));
    let wiring = &p.ledger.document().settings().wiring;
    let unfed = t.read().unfed.iter().map(|line| wiring.potential_name(*line));
    out.extend(unfed.map(|name| still(Severity::Warning, name, tr!("simulation.check.not_fed").into(), None, Some(Help::Supply))));
    out.extend(t.read().supposed.iter().map(|s| {
        let by = Thing::Part(s.by);
        let line = wiring.potential_name(s.line);
        let at = s.at.map(|at| at.words(|t| p.trial_point_name(t))).unwrap_or_default();
        let says = said(&s.sentence(&line, &t.name(by), &at));
        still(Severity::Note, line.clone(), says, p.trial_place(t, by, None), Some(Help::FedBy(line)))
    }));
    let no_rating: Vec<Thing> = {
        let devices = t.run().circuit().devices.iter().enumerate();
        let has_none = devices.filter(|(_, d)| matches!(d.kind, Some(Kind::Breaker(_))) && d.unknown.contains(&Unknown::Rating));
        has_none.map(|(i, _)| Thing::Part(Part(i))).collect()
    };
    if let Some(first) = no_rating.first() {
        let mut devices = no_rating.iter().take(NAMED).map(|thing| t.name(*thing)).collect::<Vec<_>>().join(", ");
        if no_rating.len() > NAMED {
            devices += &format!(" +{}", no_rating.len() - NAMED);
        }
        let (title, says) = (tr!("simulation.check.no_rating_title"), tr!("simulation.check.no_rating", devices = devices));
        out.push(still(Severity::Note, title.into(), says, p.trial_place(t, *first, None), None));
    }
    let name = |is: Is| match is {
        Is::Point(at) => p.trial_point_name(at),
        Is::Potential(line) => wiring.potential_name(line),
    };
    out.extend(t.read().doubts.iter().map(|doubt| {
        let (line, says) = (name(doubt.line()), said(&doubt.sentence(name)));
        match doubt {
            Doubt::SeveralReturns { .. } => still(Severity::Note, line.clone(), says, None, Some(Help::FedBy(line))),
            Doubt::AnothersReturn { .. } => still(Severity::Note, line, says, None, None),
            Doubt::Joined { at: [at, _] } | Doubt::BehindTwo { at: [at, _], .. } => {
                let device = p.ledger.document().connection_points().get(at).and_then(|point| point.device());
                still(Severity::Note, line, says, device.and_then(|device| p.symbol_place(device, None)), None)
            }
            Doubt::OnEarth { at, .. } | Doubt::OnePhase { at: [at, _], .. } => {
                let device = p.ledger.document().connection_points().get(at).and_then(|point| point.device());
                still(Severity::Warning, line, says, device.and_then(|device| p.symbol_place(device, None)), None)
            }
        }
    }));
    out
}

/// `1.25 s`, `0.40 – 1.25 s`.
fn times(from_ms: u64, to_ms: Option<u64>) -> String {
    let s = |ms: u64| ms as f64 / 1000.0;
    match to_ms {
        Some(to) => format!("{:.2} \u{2013} {:.2} s", s(from_ms), s(to)),
        None => format!("{:.2} s", s(from_ms)),
    }
}

/// Draws a row. `button`: the words of the one at its end. Whether the row was clicked, and the button.
pub(super) fn row(ui: &mut egui::Ui, said: &Said, button: Option<&str>) -> (bool, Option<egui::Pos2>) {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let font = |ui: &egui::Ui, style| ecad_widgets::fonts::font(ui.ctx(), style);
    let (mut is_clicked, mut pressed) = (false, None);
    ui.scope(|ui| {
        if said.to_ms.is_some() {
            ui.multiply_opacity(OVER);
        }
        ui.spacing_mut().item_spacing = vec2(space::S, space::XXS);
        ui.add_space(space::S);
        let top = ui.cursor().min;
        crate::inspector::widgets::severity_mark(ui.painter(), top + vec2(MARK_W / 2.0 - space::XXS, size::ROW_LIST / 2.0), said.severity);
        ui.horizontal(|ui| {
            ui.set_min_height(size::ROW_LIST);
            ui.add_space(MARK_W);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let when = times(said.from_ms, said.to_ms);
                ui.add(egui::Label::new(RichText::new(when).font(font(ui, ui_type::SMALL)).color(c32(s.text_3))));
                if said.yours {
                    ecad_widgets::panel::status_pill(ui, prim::Tone::Neutral, tr!("simulation.check.yours"), tr!("simulation.check.yours"));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let ink = if said.place.is_some() { s.accent_text } else { s.text };
                    let name = RichText::new(&said.name).font(font(ui, ui_type::BODY_EMPHASIS)).color(c32(ink));
                    is_clicked |= ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click())).clicked();
                    if let Some(page) = &said.page {
                        let page = tr!("simulation.page", page = page.clone());
                        ui.add(egui::Label::new(RichText::new(page).font(font(ui, ui_type::SMALL)).color(c32(s.text_3))));
                    }
                });
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(MARK_W);
            ui.vertical(|ui| {
                let says = RichText::new(&said.says).font(font(ui, ui_type::BODY)).color(c32(s.text));
                is_clicked |= ui.add(egui::Label::new(says).wrap().sense(egui::Sense::click())).clicked();
                if let Some(words) = button {
                    let b = ui.add(Button::new(words).small());
                    if b.clicked() {
                        pressed = Some(b.rect.left_bottom());
                    }
                }
            });
        });
        ui.add_space(space::S);
        let y = ui.cursor().top();
        ui.painter().line_segment([pos2(top.x, y), pos2(top.x + ui.available_width(), y)], egui::Stroke::new(line::HAIRLINE_PX, c32(s.line)));
    });
    (is_clicked, pressed)
}

impl App {
    /// Reads the rows again, where something went wrong or right.
    pub(super) fn read_check(&mut self) {
        let serial = self.simulation.serial;
        let was = self.simulation.check.of;
        let (unmatched, of_plc) = (self.plc_link.unmatched.clone(), self.plc_link.changes);
        let read = self.trial(|p, t| {
            let of = Some((serial, t.wrongs_changed(), of_plc));
            (of != was).then(|| (of, rows(p, t, &unmatched)))
        });
        if let Some(Some((of, rows))) = read {
            self.simulation.check = Check { of, rows };
        }
    }

    /// Forgets what is over; with no circuit running, all.
    pub(super) fn clear_check(&mut self) {
        if self.simulation.is_on {
            self.trial_mut(|p| p.trial_mut().map(Trial::clear_wrongs));
            self.read_check();
        } else {
            self.simulation.check.rows.clear();
        }
    }

    /// What the header of the card says: how many of the worst there are now.
    pub(super) fn check_says(&self) -> String {
        let rows = &self.simulation.check.rows;
        let of = |severity| rows.iter().filter(|r| r.to_ms.is_none() && r.severity == severity).count();
        let worst = [Severity::Error, Severity::Warning, Severity::Note].into_iter().map(|s| (s, of(s))).find(|(_, n)| *n > 0);
        match worst {
            Some((severity, n)) => crate::inspector::check_card::severity_count(severity, n),
            None if !rows.is_empty() => tr!("simulation.check.over", n = rows.len()),
            None => String::new(),
        }
    }

    /// The body of the card.
    pub(super) fn check_body(&mut self, ui: &mut egui::Ui) {
        let is_on = self.simulation.is_on;
        let rows = &self.simulation.check.rows;
        if rows.is_empty() {
            prim::body(ui, if is_on { tr!("simulation.check.none") } else { tr!("simulation.check.at_rest") }, true);
            return;
        }
        if !is_on {
            prim::body(ui, tr!("simulation.check.last"), true);
        }
        let mut did = None;
        for (i, said) in rows.iter().enumerate().take(DRAWN) {
            let help = said.help.as_ref().filter(|help| is_on || matches!(help, Help::Give(_) | Help::FedBy(_)));
            let words = help.map(|help| match help {
                Help::Reset(_) => tr!("inspector.reset"),
                Help::Mend(_) => tr!("simulation.offer.mend"),
                Help::Why(_) => tr!("simulation.why_off"),
                Help::Give(_) => tr!("simulation.kind.give"),
                Help::Supply => tr!("simulation.check.use_supply"),
                Help::FedBy(_) => tr!("simulation.check.fed_by"),
            });
            let (is_clicked, pressed) = ui.push_id(i, |ui| row(ui, said, words)).inner;
            if is_clicked {
                did = Some(Did::GoTo(said.place));
            }
            if let (Some(help), Some(at)) = (help, pressed) {
                did = Some(Did::Help(help.clone(), at));
            }
        }
        if rows.len() > DRAWN {
            prim::body(ui, &tr!("simulation.line.more", n = rows.len() - DRAWN), true);
        }
        match did {
            Some(Did::GoTo(place)) => self.go_to_simulated(place),
            Some(Did::Help(Help::Reset(act) | Help::Mend(act), _)) => {
                self.simulate_act(act);
                self.read_simulation();
            }
            Some(Did::Help(Help::Why(thing), at)) => self.ask_why_off(thing, at),
            Some(Did::Help(Help::Give(device), _)) => self.open_kind(device),
            Some(Did::Help(Help::Supply, _)) => self.simulation.bar.change_supply(),
            Some(Did::Help(Help::FedBy(line), _)) => self.open_potentials_at_fed_by(line),
            None => {}
        }
    }
}
