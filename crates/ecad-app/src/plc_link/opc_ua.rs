//! The part of **Setup** for the OPC UA server of a PLC: its address, how the connection is protected and who logs in, whether a person knows the server,
//! and whether the server knows ECADCraft.
//!
//! # Semantics
//! - It is there only where the program was built with OPC UA ([`App::has_opc_ua`]).
//! - **A server that nobody has said yes to is asked about first,** with its name, who made its certificate and its fingerprint. Nothing of ECADCraft is
//!   shown to it before.
//! - **A server that does not know ECADCraft** needs its certificate: its name to look for is there, and the certificate as a file.
//! - A password stays in memory, for the project it was typed in, and is typed again at each start. With a connection that is not encrypted there is no login.
//! - OPC UA has no word for whether the program of a PLC runs. A variable that the program keeps changing can be picked to tell.
//! - Any change of these lets go of what is connected.

use chrono::NaiveDate;
use ecad_engine::simulation::plc::channels::is_of_system;
use ecad_engine::simulation::tests::write_bytes;
use ecad_plc_link::access::{NotKept, Password, ServerCertificate};
use ecad_plc_link::plc::{Trouble, VariableKind};
use ecad_plc_link::session::Standing;
use ecad_plc_link::watch::Seen;
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, TreeItem, TreePick, ValueBox};
use ecad_widgets::prim::{self, Button, Kind, Segmented, Tone};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui;

use super::PlcLink;
use super::kept::{Kept, Lacks, Protection};
use super::setup::{Asked as InSetup, Setup, Step, framed, numbered, result, text};
use super::way::OwnCertificate;
use super::words::{self, Place};
use crate::shell::app::App;
use crate::shell::pick::PickFor;

/// The room of the words before a choice.
const LABEL_W: f32 = 92.0;
/// The narrowest an address is.
const URL_W: f32 = 200.0;
/// What an address looks like.
const EXAMPLE: &str = "opc.tcp://192.168.0.10:4840";

/// What a person asked for in it.
pub(super) enum Asked {
    Url,
    Protection(Protection),
    HasLogin(bool),
    User,
    Password(String),
    /// The variable that shows that the program runs.
    ShowsRun(Option<String>),
    Trust(Box<ServerCertificate>),
    SaveCertificate,
}

/// What is known of the server in this frame.
pub(super) struct Server {
    kept: Kept,
    seen: Option<Seen>,
    own: Option<Result<OwnCertificate, NotKept>>,
    /// The address of the server that answers on this computer.
    found: Option<String>,
    password: String,
    /// What the login lacks.
    lacks: Option<Lacks>,
    is_joined: bool,
    is_connected: bool,
}

impl Server {
    pub(super) fn of(plc: &PlcLink, kept: &Kept) -> Server {
        let password = plc.password.as_ref().map(|(_, password)| password.clone()).unwrap_or_default();
        Server {
            seen: plc.seen.clone(),
            own: plc.looking.own.clone(),
            found: plc.looking.server.clone(),
            lacks: kept.access(password.clone()).err(),
            password: password.reveal().to_owned(),
            is_joined: plc.is_joined(),
            is_connected: plc.is_connected(),
            kept: kept.clone(),
        }
    }

    /// The certificate that a person is asked about.
    fn unknown(&self) -> Option<&ServerCertificate> {
        match &self.seen.as_ref()?.standing {
            Standing::Broken(Trouble::UnknownServer(shown)) if self.is_connected => Some(shown),
            _ => None,
        }
    }

    /// The steps, at the left.
    pub(super) fn steps(&self, ui: &mut egui::Ui, setup: &mut Setup, is_for_names: bool) -> Option<InSetup> {
        let mut asked = None;
        let on = Step { title: tr!("simulation.plc.opcua.switch_on"), how: tr!("simulation.plc.opcua.switch_on_how"), important: None };
        let known = [Some(on), (!is_for_names).then(Step::cards)];
        let mut number = 0;
        for step in known.iter().flatten() {
            number += 1;
            numbered(ui, number, |ui| step.show(ui));
        }
        numbered(ui, number + 1, |ui| {
            text(ui, tr!("simulation.plc.opcua.where"), ui_type::BODY_EMPHASIS, ecad_widgets::SHELL.text);
            asked = self.place(ui, setup);
        });
        numbered(ui, number + 2, |ui| {
            text(ui, tr!("simulation.plc.opcua.how_safe"), ui_type::BODY_EMPHASIS, ecad_widgets::SHELL.text);
            asked = self.safety(ui, setup).map(InSetup::OpcUa).or(asked.take());
            ui.add_space(space::S);
            asked = self.connect(ui).or(asked.take());
        });
        asked
    }

    /// The address.
    fn place(&self, ui: &mut egui::Ui, setup: &mut Setup) -> Option<InSetup> {
        let mut asked = None;
        let is_whole = self.kept.address().is_some();
        from_right(ui, |ui| {
            // While it is joined the address is only shown.
            if self.is_joined {
                let copy = ui.add(Button::new(tr!("commands.actions.copy")));
                prim::author_id(&copy, "ecad.simulation.plc.setup.copy.url");
                if copy.clicked() {
                    ui.ctx().copy_text(setup.url.trim().to_owned());
                }
            }
            let wrong = (!setup.url.trim().is_empty() && !is_whole).then(|| tr!("simulation.plc.opcua.no_such_url"));
            let width = ui.available_width().max(URL_W);
            let url = TextEntry::new(&mut setup.url, tr!("simulation.plc.opcua.where")).code(true).placeholder(EXAMPLE).width(width);
            if url.author_id("ecad.simulation.plc.setup.url").read_only(self.is_joined).invalid(wrong).show(ui).changed() {
                asked = Some(InSetup::OpcUa(Asked::Url));
            }
        });
        if self.is_joined {
            prim::note(ui, tr!("simulation.plc.setup.disconnect_first"), Tone::Neutral);
        } else {
            // Its room is kept: a server found later, or an address typed, moves nothing under the pointer.
            from_right(ui, |ui| {
                ui.set_min_height(size::CONTROL);
                let Some(found) = self.found.as_ref().filter(|_| setup.url.trim().is_empty()) else { return };
                let take = ui.add(Button::new(tr!("simulation.plc.opcua.use_found")));
                prim::author_id(&take, "ecad.simulation.plc.setup.use_found");
                if take.clicked() {
                    setup.url.clone_from(found);
                    asked = Some(InSetup::OpcUa(Asked::Url));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    text(ui, &tr!("simulation.plc.opcua.found_here", address = found.clone()), ui_type::BODY, ecad_widgets::SHELL.text);
                });
            });
        }
        asked
    }

    /// The button that connects, or ends the connection. It comes last, as it needs all that is asked over it.
    fn connect(&self, ui: &mut egui::Ui) -> Option<InSetup> {
        let is_whole = self.kept.address().is_some();
        let connecting = matches!(self.seen.as_ref().map(|seen| &seen.standing), Some(Standing::Connecting));
        let (waits, connect) = (tr!("simulation.plc.opcua.connecting"), tr!("commands.actions.connect"));
        let (button, id) = if self.unknown().is_some() {
            (Button::new(waits).disabled(tr!("simulation.plc.opcua.answer_first")), "waits")
        } else if self.is_connected && connecting {
            (Button::new(waits).disabled(tr!("simulation.plc.testing")), "waits")
        } else if self.is_connected {
            (Button::new(tr!("agent.banner.disconnect")), "disconnect")
        } else {
            let why = if is_whole { self.lacks.map(words::lacks) } else { Some(tr!("simulation.plc.opcua.no_such_url")) };
            let button = Button::new(connect).kind(Kind::Primary);
            (if let Some(why) = why { button.disabled(why) } else { button }, "connect")
        };
        let mut asked = None;
        from_right(ui, |ui| {
            let is_ready = is_whole && self.lacks.is_none();
            let r = ui.add(button);
            prim::author_id(&r, &format!("ecad.simulation.plc.setup.{id}"));
            if r.clicked() {
                asked = match id {
                    "connect" if is_ready => Some(InSetup::Connect),
                    "disconnect" => Some(InSetup::Disconnect),
                    _ => None,
                };
            }
        });
        asked
    }

    /// How the connection is protected, and who logs in.
    fn safety(&self, ui: &mut egui::Ui, setup: &mut Setup) -> Option<Asked> {
        let mut asked = None;
        let of = &self.kept.opc_ua;
        ui.spacing_mut().item_spacing.y = space::S;
        let label = tr!("simulation.plc.opcua.connection");
        labelled(ui, label, |ui| {
            let options = Protection::ALL.map(|of| words::security(of.into()));
            let now = Protection::ALL.iter().position(|protection| *protection == of.protection).unwrap_or_default();
            let mut at = now;
            let width = ui.available_width();
            Select::new(&mut at, &options, label).author_id("ecad.simulation.plc.setup.protection").read_only(self.is_joined).width(width).show(ui);
            asked = Protection::ALL.get(at).filter(|_| at != now).map(|picked| Asked::Protection(*picked));
        });
        let label = tr!("simulation.plc.opcua.log_in");
        labelled(ui, label, |ui| {
            let mut at = usize::from(of.has_login);
            let items = [tr!("simulation.plc.opcua.no_login"), tr!("simulation.plc.opcua.user")];
            Segmented::new(&mut at, &items).name(label).read_only(self.is_joined).show(ui);
            if (at == 1) != of.has_login {
                asked = Some(Asked::HasLogin(at == 1));
            }
        });
        if of.has_login {
            labelled(ui, "", |ui| {
                let width = (ui.available_width() - space::M) / 2.0;
                let user = TextEntry::new(&mut setup.user, tr!("simulation.plc.opcua.user")).code(true).width(width);
                if user.author_id("ecad.simulation.plc.setup.user").read_only(self.is_joined).show(ui).changed() {
                    asked = Some(Asked::User);
                }
                ui.add_space(space::M);
                let mut typed = self.password.clone();
                let label = tr!("simulation.plc.opcua.password");
                let password = TextEntry::new(&mut typed, label).secret(true).placeholder(label).width(width);
                if password.author_id("ecad.simulation.plc.setup.password").read_only(self.is_joined).show(ui).changed() {
                    asked = Some(Asked::Password(typed));
                }
            });
        }
        if self.lacks == Some(Lacks::Encryption) {
            prim::note(ui, words::lacks(Lacks::Encryption), Tone::Warning);
        } else if of.has_login {
            text(ui, tr!("simulation.plc.opcua.password_how"), ui_type::BODY, ecad_widgets::SHELL.text_2);
        } else if of.protection == Protection::Open {
            prim::note(ui, tr!("simulation.plc.opcua.open_how"), Tone::Warning);
        }
        asked
    }

    /// What was found, or what a person has to settle, at the right.
    pub(super) fn beside(&self, ui: &mut egui::Ui, is_untouched: bool) -> Option<InSetup> {
        if let Some(shown) = self.unknown() {
            return do_you_know(ui, shown);
        }
        let standing = self.seen.as_ref().map(|seen| &seen.standing);
        if matches!(standing, Some(Standing::Broken(Trouble::NotTrustedThere))) {
            return self.not_known_there(ui).map(InSetup::OpcUa);
        }
        let shows_run = self.kept.opc_ua.shows_run.as_deref();
        let works = |n| {
            let title = match self.kept.opc_ua.protection {
                Protection::SignedAndEncrypted => tr!("simulation.plc.opcua.connected_encrypted"),
                Protection::Signed => tr!("simulation.plc.opcua.connected_signed"),
                Protection::Open => tr!("simulation.plc.opcua.connected_open"),
            };
            // Without a variable that tells, only the server is known to run.
            let finds = if shows_run.is_some() { tr!("simulation.plc.setup.runs", n = n) } else { tr!("simulation.plc.opcua.answers", n = n) };
            [title.to_owned(), finds]
        };
        result(ui, self.seen.as_ref(), is_untouched, Place::OpcUa, works);
        let has_names = self.seen.as_ref().is_some_and(|seen| seen.names.is_some());
        (has_names || shows_run.is_some()).then(|| self.does_it_run(ui, shows_run)).flatten().map(InSetup::OpcUa)
    }

    /// The server does not trust ECADCraft: what to look for there, and the certificate to give to it.
    fn not_known_there(&self, ui: &mut egui::Ui) -> Option<Asked> {
        let s = ecad_widgets::SHELL;
        let mut asked = None;
        framed(ui, Tone::Warning, |ui| {
            let title = tr!("simulation.plc.opcua.not_known_there");
            let shown = text(ui, title, ui_type::BODY_EMPHASIS, Tone::Warning.text());
            text(ui, tr!("simulation.plc.opcua.not_known_there_how"), ui_type::BODY, s.text);
            ecad_widgets::live::announce_new(&shown.ctx, "ecad.simulation.plc.setup.result", title);
            ui.add_space(space::XS);
            let own = match &self.own {
                Some(Ok(own)) => own,
                Some(Err(why)) => {
                    prim::note(ui, &tr!("simulation.plc.trouble.no_certificate", why = why.to_string()), Tone::Error);
                    return;
                }
                None => {
                    prim::body(ui, tr!("simulation.plc.setup.reading"), true);
                    return;
                }
            };
            prim::body(ui, tr!("simulation.plc.opcua.look_for"), true);
            from_right(ui, |ui| {
                let copy = ui.add(Button::new(tr!("commands.actions.copy")));
                prim::author_id(&copy, "ecad.simulation.plc.setup.copy_certificate_name");
                if copy.clicked() {
                    ui.ctx().copy_text(own.name.clone());
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    letters(ui, &own.name);
                });
            });
            ui.add_space(space::XS);
            prim::body(ui, tr!("simulation.plc.opcua.or_as_file"), true);
            let save = ui.add(Button::new(tr!("simulation.plc.opcua.save")));
            prim::author_id(&save, "ecad.simulation.plc.setup.save_certificate");
            if save.clicked() {
                asked = Some(Asked::SaveCertificate);
            }
        });
        asked
    }

    /// The variable by which the program is seen to run.
    fn does_it_run(&self, ui: &mut egui::Ui, now: Option<&str>) -> Option<Asked> {
        let s = ecad_widgets::SHELL;
        let mut asked = None;
        framed(ui, Tone::Neutral, |ui| {
            let title = tr!("simulation.plc.opcua.does_it_run");
            text(ui, title, ui_type::BODY_EMPHASIS, s.text);
            text(ui, tr!("simulation.plc.opcua.does_it_run_how"), ui_type::BODY, s.text_2);
            let none = tr!("simulation.plc.opcua.none_picked");
            let id = "ecad.simulation.plc.setup.shows_run";
            let width = ui.available_width();
            ui.add_enabled_ui(!self.is_joined, |ui| {
                let r = ValueBox::new(now.unwrap_or(none), title).author_id(id).chevron(true).width(width).show(ui);
                let picked = egui::Popup::menu(&r).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                    let items = self.usable();
                    let find = tr!("simulation.plc.opcua.find_variable");
                    let picked = TreePick::new(&items, now.unwrap_or_default(), id).placeholder(find).none(Some(none)).show(ui);
                    if picked.is_some() {
                        ui.close();
                    }
                    picked
                });
                asked = picked.and_then(|shown| shown.inner).map(|name| Asked::ShowsRun((!name.is_empty()).then_some(name)));
            });
            let names = self.seen.as_ref().and_then(|seen| seen.names.as_ref());
            if let (Some(now), Some(names)) = (now, names)
                && !names.iter().any(|variable| variable.name == now)
            {
                prim::note(ui, &tr!("simulation.plc.trouble.no_name", name = now.to_owned()), Tone::Warning);
            }
        });
        asked
    }

    /// The variables that can tell that the program runs: all with a value that can be read.
    fn usable(&self) -> Vec<TreeItem> {
        let names = self.seen.as_ref().and_then(|seen| seen.names.as_ref());
        let usable = names
            .into_iter()
            .flat_map(|names| names.iter())
            .filter(|v| !v.constant && !is_of_system(&v.name) && matches!(v.kind, VariableKind::Usable(_)));
        let item = |name: &str| {
            let own = words::short(name);
            let above = name.strip_suffix(own).unwrap_or_default().to_owned();
            TreeItem { above, tag: own.to_owned(), ..TreeItem::default() }
        };
        usable.map(|variable| item(&variable.name)).collect()
    }
}

/// A row whose parts `add` adds from its right end on.
fn from_right(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    let room = egui::vec2(ui.available_width(), size::CONTROL);
    ui.allocate_ui_with_layout(room, egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = space::M;
        add(ui);
    });
}

/// What is compared letter by letter with what another program shows.
fn letters(ui: &mut egui::Ui, of: &str) {
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text);
    ui.add(egui::Label::new(egui::RichText::new(of).monospace().size(ui_type::BODY.size).color(ink)).selectable(true));
}

/// `label`, and beside it what `add` adds.
fn labelled(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        ui.spacing_mut().item_spacing.x = space::M;
        ui.allocate_ui_with_layout(egui::vec2(LABEL_W, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(LABEL_W);
            if !label.is_empty() {
                prim::body(ui, label, false);
            }
        });
        add(ui);
    });
}

/// Asks whether the person knows the server that shows `shown`.
fn do_you_know(ui: &mut egui::Ui, shown: &ServerCertificate) -> Option<InSetup> {
    let s = ecad_widgets::SHELL;
    let mut asked = None;
    framed(ui, Tone::Warning, |ui| {
        let title = tr!("simulation.plc.opcua.do_you_know");
        let r = text(ui, title, ui_type::BODY_EMPHASIS, Tone::Warning.text());
        text(ui, tr!("simulation.plc.opcua.do_you_know_how"), ui_type::BODY, s.text);
        ecad_widgets::live::announce_new(&r.ctx, "ecad.simulation.plc.setup.result", title);
        let mut fact = |label: &str, value: &str| {
            ui.add_space(space::XS);
            prim::body(ui, label, true);
            text(ui, value, ui_type::BODY, s.text);
        };
        fact(tr!("devices.network.name"), &shown.name);
        let by = shown.made_by.clone().unwrap_or_else(|| tr!("simulation.plc.opcua.itself").to_owned());
        let valid_to = shown.valid_to.and_then(|(year, month, day)| NaiveDate::from_ymd_opt(year, month, day));
        let made = match valid_to {
            Some(day) => tr!("simulation.plc.opcua.valid_to", by = by, date = crate::history::days::date_words(day)),
            None => by,
        };
        fact(tr!("simulation.plc.opcua.made_by"), &made);
        ui.add_space(space::XS);
        prim::body(ui, tr!("simulation.plc.opcua.fingerprint"), true);
        shown.fingerprint_lines().iter().for_each(|line| letters(ui, line));
        from_right(ui, |ui| {
            let trust = ui.add(Button::new(tr!("simulation.plc.opcua.trust")).kind(Kind::Primary));
            prim::author_id(&trust, "ecad.simulation.plc.setup.trust");
            let no = ui.add(Button::new(tr!("sure.no")));
            prim::author_id(&no, "ecad.simulation.plc.setup.not_trusted");
            if trust.clicked() {
                asked = Some(InSetup::OpcUa(Asked::Trust(Box::new(shown.clone()))));
            } else if no.clicked() {
                asked = Some(InSetup::Disconnect);
            }
        });
    });
    asked
}

impl App {
    /// Does what a person asked for in the part of Setup for an OPC UA server.
    pub(super) fn do_with_server(&mut self, asked: Asked, setup: &Setup) {
        match asked {
            Asked::Url => self.change_plc(|kept| kept.set_url(&setup.url)),
            Asked::Protection(of) => self.change_plc(|kept| kept.opc_ua.protection = of),
            Asked::HasLogin(has_login) => {
                self.change_plc(|kept| kept.opc_ua.has_login = has_login);
                if !has_login {
                    self.plc_link.password = None;
                }
            }
            Asked::User => self.change_plc(|kept| kept.opc_ua.user.clone_from(&setup.user)),
            Asked::Password(typed) => {
                // A project that is busy does not say which it is, and a password goes with no other.
                let Some(of) = self.project_key() else { return };
                self.plc_link.password = Some((of, Password::new(typed)));
                if self.plc_link.connection.is_some() {
                    self.disconnect_plc();
                }
            }
            Asked::ShowsRun(name) => {
                let was_connected = self.is_plc_connected();
                self.change_plc(|kept| kept.opc_ua.shows_run = name);
                if was_connected {
                    self.connect_plc();
                    // The names were matched when a person connected.
                    if let Some(connection) = &mut self.plc_link.connection {
                        connection.is_to_match = false;
                    }
                }
            }
            Asked::Trust(shown) => self.trust_server(&shown),
            Asked::SaveCertificate => self.choose_file(PickFor::SaveCertificate),
        }
    }

    /// Asks for ECADCraft's own certificate where a server does not know it.
    pub(super) fn follow_own_certificate(&mut self) {
        let is_wanted = self.plc_link.seen.as_ref().is_some_and(|seen| seen.standing == Standing::Broken(Trouble::NotTrustedThere));
        if is_wanted {
            self.ask_own_certificate();
        }
    }

    /// Writes ECADCraft's own certificate to `path`, to give it to a PLC. The key stays where it is.
    pub(crate) fn save_certificate(&mut self, path: &str) {
        let Some(Ok(own)) = &self.plc_link.looking.own else { return };
        if let Err(why) = write_bytes(path, &own.der) {
            self.refuse(tr!("simulation.plc.link"), why.to_string(), None);
        }
    }
}
