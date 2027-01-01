//! **Setup** of the PLC link: where the program runs, what to do there, whether it answers, and the person's yes to write to it.
//!
//! # Semantics
//! - The steps are those for where the program runs. On this computer there is no route to make; the window of the runtime has to stay in sight.
//! - **Connect** needs no yes, and neither reads nor writes a value ([`super::connect`]). What it found stands beside it. Another address ends it.
//! - **The tick is the only way to approve an address,** and only a person can set it: no command does. It stands beside what was found, and any
//!   change of the address takes it away. While it is live the address stays as it is, and taking the tick off disconnects.
//! - In the PLC workspace it is for the names alone: neither the tick nor **Go live** is there, nor a word of the real I/O.
//! - **Where the program was built with OPC UA,** it is asked first how the PLC is reached. An OPC UA server has steps of its own ([`super::opc_ua`]).
//! - **Go live** is the last step. Where a person pressed **PLC live** before the tick was there, setting it goes on with that.

use ecad_plc_link::plc::Trouble;
use ecad_plc_link::session::Standing;
use ecad_plc_link::watch::Seen;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Button, Kind, Segmented, Tone};
use ecad_widgets::tokens::{line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, vec2};

use super::kept::{Kept, Protocol};
use super::opc_ua;
use super::way::ThisComputer;
use super::words::{self, Place};
use crate::commands::ribbon::PlcLinkRun;
use crate::shell::app::App;
use crate::workspace::panels::Stack;

const DIALOG: &str = "ecad.simulation.plc.setup";
/// The room an answer of four lines takes. It is kept before there is one, so that nothing moves when it comes.
const ANSWER_H: f32 = 80.0;
/// The widest it is, and the part of that which the steps have.
const WIDTH: f32 = 1020.0;
const STEPS_PART: f32 = 0.56;
const NUMBER_W: f32 = 26.0;
/// The room that a question at the top takes, so that the answers stand under each other.
const QUESTION_W: f32 = 210.0;
const NET_ID_W: f32 = 190.0;
const PORT_W: f32 = 76.0;
const LABEL_W: f32 = 104.0;

/// The window while it is open: the address as it is typed.
pub(super) struct Setup {
    net_id: String,
    port: String,
    pub(super) url: String,
    pub(super) user: String,
    /// Live was pressed, and goes on once the tick is set.
    is_for_live: bool,
}

/// What a person asked for in it.
pub(super) enum Asked {
    /// How the PLC is reached.
    By(Protocol),
    /// Something of an OPC UA server.
    OpcUa(opc_ua::Asked),
    Elsewhere(bool),
    /// The address was typed.
    Address,
    /// A runtime on this computer was picked.
    Runtime([u8; 6]),
    Connect,
    Disconnect,
    Allow(bool),
}

/// A step: its title, what to do, and whether that is a warning.
pub(super) struct Step {
    pub(super) title: &'static str,
    pub(super) how: &'static str,
    pub(super) important: Option<&'static str>,
}

impl Step {
    /// To switch the real I/O off.
    pub(super) fn cards() -> Step {
        Step {
            title: tr!("simulation.plc.setup.cards"),
            how: tr!("simulation.plc.setup.cards_how"),
            important: Some(tr!("simulation.plc.setup.important")),
        }
    }

    pub(super) fn show(&self, ui: &mut egui::Ui) {
        let s = ecad_widgets::SHELL;
        text(ui, self.title, ui_type::BODY_EMPHASIS, s.text);
        if let Some(important) = self.important {
            text(ui, important, ui_type::BODY_EMPHASIS, s.warning);
        }
        if !self.how.is_empty() {
            text(ui, self.how, ui_type::BODY, s.text_2);
        }
    }
}

/// `is_for_names`: no value is to go over, so nothing is said of the real I/O.
fn steps(is_elsewhere: bool, is_for_names: bool) -> Vec<Step> {
    let plain = |title, how| Step { title, how, important: None };
    let first = if is_elsewhere {
        plain(tr!("simulation.plc.setup.route"), tr!("simulation.plc.setup.route_how"))
    } else {
        plain(tr!("simulation.plc.setup.runtime"), tr!("simulation.plc.setup.runtime_how"))
    };
    let mut steps = vec![first, plain(tr!("simulation.plc.setup.list"), tr!("simulation.plc.setup.list_how"))];
    steps.extend((!is_for_names).then(Step::cards));
    steps.push(plain(tr!("simulation.plc.setup.start"), tr!("simulation.plc.setup.start_how")));
    steps.push(plain(tr!("simulation.plc.setup.which"), ""));
    steps
}

pub(super) fn text(
    ui: &mut egui::Ui, words: &str, style: ecad_widgets::tokens::ui_type::TypeStyle, ink: ecad_model::palette::Color,
) -> egui::Response {
    let font = ecad_widgets::fonts::font(ui.ctx(), style);
    ui.add(egui::Label::new(RichText::new(words).font(font).color(ecad_widgets::color(ink))).wrap())
}

/// The number of a step in a disc, and `add` beside it.
pub(super) fn numbered(ui: &mut egui::Ui, number: usize, add: impl FnOnce(&mut egui::Ui)) {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let top = ui.cursor().min;
    let disc = Rect::from_min_size(top, vec2(NUMBER_W, NUMBER_W));
    ui.painter().circle_filled(disc.center(), NUMBER_W / 2.0, c32(s.accent_soft));
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
    ui.painter().text(disc.center(), egui::Align2::CENTER_CENTER, number.to_string(), font, c32(s.accent_text));
    ui.horizontal(|ui| {
        ui.add_space(NUMBER_W + space::L);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            add(ui);
        });
    });
    ui.add_space(space::S);
    let y = ui.cursor().top();
    ui.painter().hline(top.x..=ui.max_rect().right(), y, egui::Stroke::new(line::HAIRLINE_PX, c32(s.line)));
    ui.add_space(space::M);
}

/// A part of the right side in a frame, on the ground of its tone.
pub(super) fn framed(ui: &mut egui::Ui, tone: Tone, add: impl FnOnce(&mut egui::Ui)) {
    let inside = Stack::inside(ui);
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let (ground, edge) = if tone == Tone::Neutral { (s.panel, s.line_strong) } else { (tone.ground().over(s.panel), tone.text()) };
    let frame = Stack::frame().fill(c32(ground)).stroke(egui::Stroke::new(line::HAIRLINE_PX, c32(edge)));
    frame.corner_radius(ecad_widgets::style::corner(radius::TILE)).show(ui, |ui| {
        ui.set_width(inside);
        ui.spacing_mut().item_spacing.y = space::XS;
        add(ui);
    });
    ui.add_space(space::L);
}

/// What a route in the PLC needs to know of this computer, each to copy.
fn this_computer(ui: &mut egui::Ui, here: Option<&ThisComputer>) {
    let s = ecad_widgets::SHELL;
    text(ui, tr!("settings.group.this_computer"), ui_type::BODY_EMPHASIS, s.text);
    text(ui, tr!("simulation.plc.setup.into_the_route"), ui_type::BODY, s.text_2);
    let Some(here) = here else {
        prim::body(ui, tr!("simulation.plc.setup.reading"), true);
        return;
    };
    let ip = here.ips.first().copied().map(words::dotted);
    let net_id = here.net_id.as_ref().ok().map(|id| words::dotted(*id));
    let rows =
        [(tr!("simulation.plc.setup.name"), here.name.clone()), (tr!("simulation.plc.setup.ip"), ip), (tr!("simulation.plc.setup.net_id"), net_id)];
    for (label, value) in &rows {
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.allocate_ui_with_layout(vec2(LABEL_W, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(LABEL_W);
                prim::body(ui, label, true);
            });
            let mut shown = value.clone().unwrap_or_else(|| tr!("publish.revisions.not_found").to_string());
            TextEntry::new(&mut shown, label).code(true).read_only(true).width(NET_ID_W).show(ui);
            let copy = tr!("commands.actions.copy");
            let button = Button::new(copy);
            let button = if value.is_some() { button } else { button.disabled(tr!("publish.revisions.not_found")) };
            let r = ui.add(button).on_hover_text(format!("{copy}: {label}"));
            prim::author_id(&r, &format!("ecad.simulation.plc.setup.copy.{label}"));
            if let Some(value) = value.as_ref().filter(|_| r.clicked()) {
                ui.ctx().copy_text(value.clone());
            }
        });
    }
    if let Some(more) = here.ips.get(1..).filter(|more| !more.is_empty()) {
        let more = more.iter().copied().map(words::dotted).collect::<Vec<_>>().join(", ");
        prim::note(ui, &tr!("simulation.plc.setup.more_ips", ips = more), Tone::Neutral);
    }
    if let Err(why) = &here.net_id {
        prim::note(ui, &words::trouble(why, Place::Elsewhere), Tone::Warning);
    }
    ui.with_layout(egui::Layout::top_down(egui::Align::Max), |ui| {
        if ui.add(Button::new(tr!("simulation.plc.setup.copy_all"))).clicked() {
            let known = rows.iter().filter_map(|(label, value)| Some(format!("{label}: {}", value.as_ref()?)));
            ui.ctx().copy_text(known.collect::<Vec<_>>().join("\n"));
        }
    });
}

/// The runtimes on this computer, to pick one.
fn runtimes(ui: &mut egui::Ui, here: Option<&ThisComputer>, net_id: &str, is_joined: bool) -> Option<Asked> {
    let s = ecad_widgets::SHELL;
    text(ui, tr!("simulation.plc.setup.runtimes"), ui_type::BODY_EMPHASIS, s.text);
    let Some(here) = here else {
        prim::body(ui, tr!("simulation.plc.setup.reading"), true);
        return None;
    };
    if here.runtimes.is_empty() {
        prim::body(ui, tr!("simulation.plc.setup.no_runtimes"), true);
        return None;
    }
    text(ui, tr!("simulation.plc.setup.runtimes_how"), ui_type::BODY, s.text_2);
    let mut asked = None;
    for runtime in &here.runtimes {
        let id = words::dotted(runtime.net_id);
        let words = format!("{}   {id}", runtime.name);
        ui.add_enabled_ui(!is_joined, |ui| {
            if prim::Radio::new(net_id.trim() == id, &words).show(ui).clicked() {
                asked = Some(Asked::Runtime(runtime.net_id));
            }
        });
    }
    asked
}

/// What connecting found. `seen`, `None`: it is not connected. `is_untouched`: no value went over since. `works`: what is said while it works, with
/// how many variables there are.
pub(super) fn result(ui: &mut egui::Ui, seen: Option<&Seen>, is_untouched: bool, place: Place, works: impl FnOnce(usize) -> [String; 2]) {
    let s = ecad_widgets::SHELL;
    let waits = |ui: &mut egui::Ui, words: &str| {
        framed(ui, Tone::Neutral, |ui| {
            ui.set_min_height(ANSWER_H);
            prim::body(ui, words, true);
        });
    };
    let Some(seen) = seen else { return waits(ui, tr!("simulation.plc.setup.not_connected_yet")) };
    let nothing = tr!("simulation.plc.setup.nothing_written");
    let (tone, title, says) = match &seen.standing {
        Standing::Connecting | Standing::Ended => return waits(ui, tr!("simulation.plc.testing")),
        Standing::Working => {
            let count = seen.names.as_ref().map_or(0, |names| names.len());
            let [title, finds] = works(count);
            let mut says = vec![finds];
            says.extend(seen.took.map(|took| tr!("simulation.plc.setup.answers_in", ms = took.as_millis().max(1).to_string())));
            (Tone::Ok, title, says)
        }
        Standing::Broken(Trouble::NotRunning(state)) => {
            (Tone::Warning, tr!("simulation.plc.setup.answers").to_owned(), vec![words::state_words(*state, place)])
        }
        Standing::Broken(why) => {
            let mut says = vec![words::trouble(why, place)];
            if let Trouble::NotInstalled { looked_for } = why {
                says.push(tr!("simulation.plc.setup.looked_for", what = looked_for.clone()));
            }
            (Tone::Error, tr!("simulation.plc.setup.not_connected").to_owned(), says)
        }
    };
    framed(ui, tone, |ui| {
        ui.set_min_height(ANSWER_H);
        let shown = text(ui, &title, ui_type::BODY_EMPHASIS, tone.text());
        for line in &says {
            text(ui, line, ui_type::BODY, s.text);
        }
        if is_untouched {
            text(ui, nothing, ui_type::BODY, s.text_2);
        }
        ecad_widgets::live::announce_new(&shown.ctx, "ecad.simulation.plc.setup.result", &format!("{title}. {}", says.join(" ")));
    });
}

impl App {
    /// Opens Setup. `is_for_live`: to set the tick, and then go live.
    pub(super) fn open_plc_setup(&mut self, is_for_live: bool) {
        let Kept { net_id, port, opc_ua, .. } = self.plc_kept();
        self.plc_link.setup = Some(Setup { net_id, port, url: opc_ua.url, user: opc_ua.user, is_for_live });
    }

    /// Setup, while it is open.
    pub(super) fn plc_setup(&mut self, ctx: &egui::Context) {
        let Some(mut setup) = self.plc_link.setup.take() else { return };
        self.ask_this_computer();
        self.ask_server_here(self.plc_link.kept.protocol == Protocol::OpcUa && setup.url.trim().is_empty());
        self.follow_own_certificate();
        // Values are Simulation's alone, and so is the yes to write them.
        let is_for_names = !self.simulation_shown();
        let plc = &self.plc_link;
        let kept = plc.kept.clone();
        // Without OPC UA in the program there is nothing to choose, and the steps are those of TwinCAT.
        let has_opc_ua = plc.opc_ua.is_some();
        let by_opc_ua = has_opc_ua && kept.protocol == Protocol::OpcUa;
        let out_of_reach = kept.address().filter(|_| !has_opc_ua && kept.protocol == Protocol::OpcUa);
        let (has_way, is_joined, is_connected) = (by_opc_ua || plc.way.is_some(), plc.is_joined(), plc.is_connected());
        let is_whole = kept.address().is_some() && out_of_reach.is_none();
        let server = by_opc_ua.then(|| opc_ua::Server::of(plc, &kept));
        let here = plc.looking.here.as_ref();
        let (seen, is_untouched) = (plc.seen.clone(), !plc.is_held);
        let live = self.plc_run_enabled(PlcLinkRun::Live).err().map(|why| why.0);
        let mut asked = None;
        let screen = ctx.content_rect().size();
        let width = WIDTH.min(screen.x - 4.0 * space::XXL);
        let title = tr!("commands.actions.plc_link_setup");
        let shown = Dialog::new(egui::Id::unique(DIALOG), title, DIALOG).width(width).show(
            ctx,
            |ui| {
                if has_opc_ua {
                    let items = [tr!("simulation.plc.opcua.ads"), tr!("simulation.plc.opcua.opcua")];
                    let at = question(ui, tr!("simulation.plc.opcua.how_reached"), &items, usize::from(by_opc_ua), is_joined, true);
                    asked = at.map(|at| Asked::By(if at == 1 { Protocol::OpcUa } else { Protocol::Ads }));
                    ui.add_space(space::S);
                }
                if !by_opc_ua {
                    let items = [tr!("simulation.plc.setup.here"), tr!("simulation.plc.setup.elsewhere")];
                    let at = question(ui, tr!("simulation.plc.setup.where"), &items, usize::from(kept.is_elsewhere), is_joined, has_opc_ua);
                    asked = at.map(|at| Asked::Elsewhere(at == 1)).or(asked.take());
                }
                ui.add_space(space::L);
                if let Some(address) = &out_of_reach {
                    framed(ui, Tone::Warning, |ui| {
                        let says = tr!("simulation.plc.setup.kept_opcua", address = address.to_string());
                        text(ui, &says, ui_type::BODY_EMPHASIS, ecad_widgets::SHELL.text);
                    });
                }
                if !has_way {
                    framed(ui, Tone::Warning, |ui| {
                        let says = if has_opc_ua { tr!("simulation.plc.no_ads") } else { tr!("simulation.plc.no_way") };
                        text(ui, says, ui_type::BODY_EMPHASIS, ecad_widgets::SHELL.text);
                    });
                }
                let top = ui.cursor().min;
                let left = (width - space::XXL) * STEPS_PART;
                let column = |ui: &mut egui::Ui, x: f32, w: f32, id: &str| {
                    let rect = Rect::from_min_size(egui::pos2(top.x + x, top.y), vec2(w, f32::INFINITY));
                    ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)))
                };
                let mut first = column(ui, 0.0, left, "steps");
                if let Some(server) = &server {
                    asked = server.steps(&mut first, &mut setup, is_for_names).or(asked.take());
                } else {
                    for (at, step) in steps(kept.is_elsewhere, is_for_names).iter().enumerate() {
                        numbered(&mut first, at + 1, |ui| {
                            step.show(ui);
                            if step.how.is_empty() {
                                asked = which(ui, &mut setup, (has_way, is_whole, is_joined, is_connected)).or(asked.take());
                            }
                        });
                    }
                }
                let mut second = column(ui, left + space::XXL, width - left - space::XXL, "beside");
                if let Some(server) = &server {
                    asked = server.beside(&mut second, is_untouched).or(asked.take());
                } else if has_way {
                    framed(&mut second, Tone::Neutral, |ui| {
                        if kept.is_elsewhere {
                            this_computer(ui, here);
                        } else {
                            asked = runtimes(ui, here, &setup.net_id, is_joined).or(asked.take());
                        }
                    });
                    let runs = |n| [tr!("simulation.plc.setup.connected").to_owned(), tr!("simulation.plc.setup.runs", n = n)];
                    result(&mut second, seen.as_ref(), is_untouched, if kept.is_elsewhere { Place::Elsewhere } else { Place::Here }, runs);
                }
                // Live waits for it.
                let is_asked = setup.is_for_live && kept.approved().is_none();
                let allow = |ui: &mut egui::Ui| {
                    let mut allows = kept.approved().is_some();
                    ui.add_enabled_ui(is_whole, |ui| {
                        let r = prim::Checkbox::new(&mut allows, tr!("simulation.plc.setup.allow")).show(ui);
                        prim::author_id(&r, "ecad.simulation.plc.setup.allow");
                        if r.changed() {
                            asked = Some(Asked::Allow(allows));
                        }
                    });
                    prim::body(ui, tr!("simulation.plc.setup.allow_how"), true);
                    if is_asked {
                        prim::note(ui, tr!("simulation.plc.setup.tick_to_go_live"), Tone::Warning);
                    }
                };
                if !is_for_names {
                    framed(&mut second, if is_asked { Tone::Warning } else { Tone::Neutral }, allow);
                }
                let bottom = first.min_rect().bottom().max(second.min_rect().bottom());
                ui.allocate_rect(Rect::from_min_max(top, egui::pos2(top.x + width, bottom)), egui::Sense::hover());
            },
            |ui| {
                let not_allowed = kept.approved().is_none().then(|| tr!("simulation.plc.setup.allow_first"));
                let why = live.as_deref().or(not_allowed).filter(|_| !is_joined);
                let live = !is_for_names
                    && action(ui, tr!("simulation.plc.go_live"), Kind::Primary, "ecad.simulation.plc.setup.live", why).clicked()
                    && why.is_none();
                let close = action(ui, tr!("developer.debugger.close"), Kind::Secondary, "ecad.simulation.plc.setup.close", None).clicked();
                (live, close)
            },
        );
        match asked {
            Some(Asked::By(protocol)) => self.change_plc(|kept| kept.set_protocol(protocol)),
            Some(Asked::OpcUa(what)) => self.do_with_server(what, &setup),
            Some(Asked::Elsewhere(is_elsewhere)) => self.keep_plc(|kept| kept.is_elsewhere = is_elsewhere),
            Some(Asked::Address) => self.set_plc_address(&setup.net_id, &setup.port),
            Some(Asked::Runtime(id)) => {
                setup.net_id = words::dotted(id);
                self.set_plc_address(&setup.net_id, &setup.port);
            }
            Some(Asked::Connect) => self.run_of_plc(PlcLinkRun::Connect),
            Some(Asked::Disconnect) => self.run_of_plc(PlcLinkRun::Disconnect),
            Some(Asked::Allow(is_allowed)) => {
                self.keep_plc(|kept| kept.approve(is_allowed));
                if !is_allowed && self.plc_link.is_held {
                    self.disconnect_plc();
                }
                if is_allowed && setup.is_for_live {
                    self.go_live();
                    return;
                }
            }
            None => {}
        }
        match shown.footer {
            (true, _) if is_joined => {}
            (true, _) => self.run_of_plc(PlcLinkRun::Live),
            (false, true) => {}
            (false, false) if shown.closed => {}
            (false, false) => self.plc_link.setup = Some(setup),
        }
    }
}

impl App {
    /// Sets the address as it is typed. Whatever is connected at another is let go.
    fn set_plc_address(&mut self, net_id: &str, port: &str) {
        self.change_plc(|kept| kept.set_address(net_id, port));
    }

    /// Changes which PLC it is or how it is connected to. Whatever is connected otherwise is let go.
    pub(super) fn change_plc(&mut self, change: impl FnOnce(&mut Kept)) {
        let of = |kept: &Kept| (kept.protocol, kept.address(), (kept.protocol == Protocol::OpcUa).then(|| kept.opc_ua.clone()));
        let was = of(&self.plc_kept());
        self.keep_plc(change);
        if of(&self.plc_link.kept) != was && self.plc_link.connection.is_some() {
            self.disconnect_plc();
        }
    }
}

/// A question at the top with its answers beside it. The answer that was picked now. `in_line`: the answers of several stand under each other.
fn question(ui: &mut egui::Ui, asks: &str, items: &[&str], now: usize, is_fixed: bool, in_line: bool) -> Option<usize> {
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        ui.spacing_mut().item_spacing.x = space::L;
        let from = ui.cursor().left();
        prim::body(ui, asks, true);
        if in_line {
            ui.add_space((from + QUESTION_W - ui.cursor().left()).max(0.0));
        }
        let mut at = now;
        Segmented::new(&mut at, items).name(asks).read_only(is_fixed).show(ui);
        (at != now).then_some(at)
    })
    .inner
}

/// The address, with the button that connects to it.
fn which(ui: &mut egui::Ui, setup: &mut Setup, (has_way, is_whole, is_joined, is_connected): (bool, bool, bool, bool)) -> Option<Asked> {
    let mut asked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = space::M;
        let is_typed = !setup.net_id.trim().is_empty();
        let wrong = (is_typed && !is_whole).then(|| tr!("simulation.plc.setup.no_such_address"));
        let id = TextEntry::new(&mut setup.net_id, tr!("simulation.plc.setup.plc_net_id")).code(true).placeholder("10.0.0.1.1.1");
        let id = id.author_id("ecad.simulation.plc.setup.net_id").width(NET_ID_W).read_only(is_joined).invalid(wrong).show(ui);
        ui.add_space(space::M);
        let port = TextEntry::new(&mut setup.port, tr!("simulation.plc.setup.port")).code(true).author_id("ecad.simulation.plc.setup.port");
        let port = port.width(PORT_W).read_only(is_joined).show(ui);
        if id.changed() || port.changed() {
            asked = Some(Asked::Address);
        }
        ui.add_space(space::M);
        if is_connected {
            let r = ui.add(Button::new(tr!("agent.banner.disconnect")));
            prim::author_id(&r, "ecad.simulation.plc.setup.disconnect");
            if r.clicked() {
                asked = Some(Asked::Disconnect);
            }
            return;
        }
        let button = Button::new(tr!("commands.actions.connect")).kind(Kind::Primary);
        let button = if !has_way {
            button.disabled(tr!("simulation.plc.no_way"))
        } else if !is_whole {
            button.disabled(tr!("simulation.plc.no_address"))
        } else {
            button
        };
        let r = ui.add(button);
        prim::author_id(&r, "ecad.simulation.plc.setup.connect");
        if r.clicked() && has_way && is_whole {
            asked = Some(Asked::Connect);
        }
    });
    if is_joined {
        prim::note(ui, tr!("simulation.plc.setup.disconnect_first"), Tone::Neutral);
    }
    asked
}
