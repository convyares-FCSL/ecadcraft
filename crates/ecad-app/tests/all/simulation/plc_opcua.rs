//! Setup for the OPC UA server of a PLC, as "Connect" in `docs/user/opc-ua.md` has it: a server that is not known, one that does not know ECADCraft, and one that is
//! connected; the login; and a program that was built without it, which offers nothing of it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ecad_app::commands::ribbon::PlcLinkRun;
use ecad_app::plc_link::kept::Protocol;
use ecad_app::plc_link::way::{OpcUaWay, OwnCertificate};
use ecad_app::shell::home::View;
use ecad_engine::simulation::plc::Join;
use ecad_plc_link::access::{Access, Login, NotKept, Security, ServerCertificate};
use ecad_plc_link::address::{Address, Approved};
use ecad_plc_link::fake::{FakePlc, FakeTime};
use ecad_plc_link::plan::Timing;
use ecad_plc_link::plc::{PlcConnection, PlcDriver, PlcReader, PlcState, Trouble};
use ecad_plc_link::session::NoThread;
use ecad_plc_link::value::Value;
use ecad_plc_link::watch::Watch;
use ecad_widgets::Theme;
use egui_kittest::kittest::{NodeT, Queryable};

use super::plc_link::Rig;
use crate::common::{ById, shots};

const URL: &str = "opc.tcp://192.168.0.10:4840";
const URL_FIELD: &str = "ecad.simulation.plc.setup.url";
const USER: &str = "ecad.simulation.plc.setup.user";
const PASSWORD: &str = "ecad.simulation.plc.setup.password";
const PROTECTION: &str = "ecad.simulation.plc.setup.protection";
const CONNECT: &str = "ecad.simulation.plc.setup.connect";
const TRUST: &str = "ecad.simulation.plc.setup.trust";
const SHOWS_RUN: &str = "ecad.simulation.plc.setup.shows_run";
const SECRET: &str = "only-in-memory";

fn certificate() -> ServerCertificate {
    let mut fingerprint = [0x3f; 20];
    fingerprint[19] = 0x39;
    ServerCertificate { name: "PLC_1 OPC UA Server".into(), made_by: None, valid_to: Some((2031, 3, 12)), fingerprint, sha256: [7; 32] }
}

/// A server in memory, which has certificates to look at.
#[derive(Clone)]
struct Server {
    plc: FakePlc,
    time: FakeTime,
    looks: FakeTime,
    /// A person trusts it.
    trusted: Arc<Mutex<Vec<[u8; 32]>>>,
    /// It trusts ECADCraft.
    trusts: Arc<Mutex<bool>>,
    /// How it was connected to.
    asked: Arc<Mutex<Vec<Access>>>,
}

struct Driver(Server, Access);

impl Driver {
    fn may(&self) -> Result<(), Trouble> {
        self.0.asked.lock().unwrap().push(self.1.clone());
        if self.1.security() == Security::Open {
            return Ok(());
        }
        if !self.0.trusted.lock().unwrap().contains(&certificate().sha256) {
            return Err(Trouble::UnknownServer(Box::new(certificate())));
        }
        if !*self.0.trusts.lock().unwrap() {
            return Err(Trouble::NotTrustedThere);
        }
        match self.1.login() {
            Login::User { password, .. } if password.reveal() != SECRET => Err(Trouble::LoginRefused),
            Login::User { .. } | Login::Nobody => Ok(()),
        }
    }
}

impl PlcDriver for Driver {
    fn connect(&mut self, to: &Approved) -> Result<Box<dyn PlcConnection>, Trouble> {
        self.may()?;
        self.0.plc.connect(to)
    }

    fn look(&mut self, at: Address) -> Result<Box<dyn PlcReader>, Trouble> {
        self.may()?;
        self.0.plc.look(at)
    }
}

/// Where a server answers on this computer.
const HERE: &str = "opc.tcp://localhost:4840";

impl OpcUaWay for Server {
    fn here(&self) -> Option<String> {
        Some(HERE.to_owned())
    }

    fn driver(&self, access: Access) -> Box<dyn PlcDriver> {
        Box::new(Driver(self.clone(), access))
    }

    fn own_certificate(&self) -> Result<OwnCertificate, NotKept> {
        Ok(OwnCertificate { name: "ECADCraft on WORKSHOP-PC".into(), der: vec![1, 2, 3] })
    }

    fn trust(&self, shown: &ServerCertificate) -> Result<(), NotKept> {
        self.trusted.lock().unwrap().push(shown.sha256);
        Ok(())
    }

    fn watch(&self, at: Address, access: Access) -> Result<Watch, NoThread> {
        let each = Duration::from_millis(100);
        Watch::start(self.driver(access), at, Timing { round: each, state: each, again: each }, Box::new(self.looks.clone()))
    }

    fn join(&self, to: Approved, access: Access) -> Join {
        let each = Duration::from_millis(100);
        let timing = Timing { round: each, state: each, again: each };
        Join { timing, time: Box::new(self.time.clone()), ..Join::new(self.driver(access), to) }
    }
}

struct ByOpcUa {
    rig: Rig,
    server: Server,
}

impl ByOpcUa {
    /// Setup open in a program that was built with OPC UA, which is picked, and the address typed.
    fn new(theme: Theme) -> ByOpcUa {
        let mut by = ByOpcUa::with_no_address(theme);
        by.type_in(URL_FIELD, URL);
        by
    }

    fn with_no_address(theme: Theme) -> ByOpcUa {
        let mut rig = Rig::new(theme);
        let (time, looks) = (FakeTime::new(), FakeTime::new());
        let plc = FakePlc::new(&time);
        for name in ["diPumpRuns", "diMotorBreakerOn", "diAutoSelected", "doPumpOn"] {
            plc.add(&format!("PLC_1.GVL_IO.{name}"), Value::Bool(false));
        }
        plc.add("PLC_1.GVL_IO.nCycles", Value::Udint(0));
        let server = Server { plc, time, looks, trusted: Arc::default(), trusts: Arc::default(), asked: Arc::default() };
        rig.s.h.state_mut().set_opc_ua_way(Arc::new(server.clone()));
        rig.run(PlcLinkRun::Setup);
        rig.s.h.get_by_label("OPC UA").click();
        rig.s.wait(1);
        ByOpcUa { rig, server }
    }

    fn type_in(&mut self, field: &str, text: &str) {
        self.rig.id(field).click();
        self.rig.s.wait(1);
        self.rig.id(field).type_text(text);
        self.rig.s.wait(1);
    }

    fn click(&mut self, id: &str) {
        self.rig.id(id).click();
        self.rig.s.wait(1);
    }

    /// Picks how the connection is protected.
    fn protect(&mut self, how: &str) {
        self.click(PROTECTION);
        self.rig.press(how);
    }

    fn log_in(&mut self, password: &str) {
        self.rig.s.h.get_by_label("User name").click();
        self.rig.s.wait(1);
        self.type_in(USER, "operator");
        self.type_in(PASSWORD, password);
    }

    fn has(&self, id: &str) -> bool {
        self.rig.s.h.query_by_id(id).is_some()
    }

    fn asked(&self) -> usize {
        self.server.asked.lock().unwrap().len()
    }

    /// Connected, with trust on both sides.
    fn connected(theme: Theme) -> ByOpcUa {
        let mut by = ByOpcUa::new(theme);
        by.server.trust(&certificate()).unwrap();
        *by.server.trusts.lock().unwrap() = true;
        by.log_in(SECRET);
        by.click(CONNECT);
        by.rig.until("The server answers, 5 variables found");
        by
    }
}

/// The address of a server on this computer is a click, and of one elsewhere its number is enough. Connect stands under all that it needs.
#[test]
fn an_address_is_found_here_and_a_number_is_enough_elsewhere() {
    const USE: &str = "ecad.simulation.plc.setup.use_found";
    let mut by = ByOpcUa::with_no_address(Theme::DARK);
    by.rig.s.wait(3);
    assert!(by.rig.says("An OPC UA server answers on this computer") && by.rig.says(HERE));
    let high = |by: &ByOpcUa, id: &str| by.rig.id(id).rect().center().y;
    by.log_in(SECRET);
    assert!(high(&by, CONNECT) > high(&by, PASSWORD) && high(&by, PASSWORD) > high(&by, URL_FIELD));
    let asked = by.asked();
    by.click(CONNECT);
    assert_eq!(by.asked(), asked, "there is no address yet");
    let (field, connect) = (high(&by, URL_FIELD), high(&by, CONNECT));
    by.click(USE);
    assert!(!by.has(USE), "it is filled in");
    assert_eq!((high(&by, URL_FIELD), high(&by, CONNECT)), (field, connect), "nothing moves under the pointer");
    by.server.trust(&certificate()).unwrap();
    *by.server.trusts.lock().unwrap() = true;
    by.click(CONNECT);
    by.rig.until("The server answers, 5 variables found");
    by.click("ecad.simulation.plc.setup.disconnect");

    let mut by = ByOpcUa::with_no_address(Theme::DARK);
    by.type_in(URL_FIELD, "192.168.0.10");
    assert!(!by.has(USE), "a person types another");
    by.server.trust(&certificate()).unwrap();
    *by.server.trusts.lock().unwrap() = true;
    by.click(CONNECT);
    by.rig.until("The server answers, 5 variables found");
    assert!(by.rig.s.h.state().is_plc_connected());
}

/// The three pictures that were agreed, one after the other as a person meets them.
#[test]
fn a_person_trusts_the_server_then_is_told_to_have_it_trust_ecadcraft_and_is_connected() {
    let mut by = ByOpcUa::new(Theme::DARK);
    by.log_in(SECRET);
    by.click(CONNECT);
    by.rig.until("Do you know this server?");
    for says in ["PLC_1 OPC UA Server", "itself, valid to 12 March 2031", "Connecting\u{2026}"] {
        assert!(by.rig.says(says), "{says}");
    }
    // What a person compares, whole.
    assert!(certificate().fingerprint_lines().iter().all(|line| by.rig.says(line)));
    by.rig.s.wait(5);
    assert_eq!(by.asked(), 1, "it waits for the answer");
    // No is the end of it, and it is asked again.
    by.rig.press("No");
    assert!(!by.rig.says("Do you know this server?") && !by.rig.s.h.state().is_plc_connected());
    by.click(CONNECT);
    by.rig.until("Do you know this server?");
    by.click(TRUST);
    by.rig.until("The PLC does not know ECADCraft yet");
    by.rig.s.wait(1);
    assert_eq!(by.server.trusted.lock().unwrap().len(), 1);
    assert!(by.rig.says("ECADCraft on WORKSHOP-PC"), "what to look for there");
    assert!(by.has(CONNECT) && !by.rig.s.h.state().is_plc_connected() && !by.rig.says("trying again"));
    assert!(by.rig.says("Not tried again before this is settled"), "the tile over the page");
    let asked = by.asked();
    by.rig.s.wait(5);
    assert_eq!(by.asked(), asked, "only a person can go on");

    *by.server.trusts.lock().unwrap() = true;
    by.click(CONNECT);
    by.rig.until("The server answers, 5 variables found");
    assert!(by.rig.says("Connected, signed and encrypted") && by.rig.says("No value was read or written") && by.rig.says("Does the program run?"));
    assert!(!by.rig.s.h.state().is_plc_live() && by.server.plc.written().is_empty());

    // From here on it is the same link.
    by.rig.allow();
    by.click("ecad.simulation.plc.setup.live");
    for _ in 0..4 {
        assert!(by.server.time.step());
        by.rig.s.wait(1);
    }
    assert!(by.rig.s.h.state().is_plc_live());
    assert_eq!(by.server.plc.value("PLC_1.GVL_IO.diMotorBreakerOn"), Some(Value::Bool(true)));
    let _ = by.server.time.let_go();
}

#[test]
fn a_password_is_asked_for_kept_nowhere_and_sent_only_where_nobody_can_read_it() {
    let mut by = ByOpcUa::connected(Theme::DARK);
    let shown = by.rig.id(PASSWORD).accesskit_node().value().unwrap();
    assert_eq!(shown, "\u{2022}".repeat(SECRET.len()));
    by.rig.s.keep(|view| {
        let kept = serde_json::to_string(&view.plc).unwrap();
        assert!(kept.contains("operator") && !kept.contains(SECRET), "{kept}");
    });
    // Another protection lets go of the connection, and there is no login over it.
    by.protect("Signed, not encrypted (Basic256Sha256)");
    assert!(!by.rig.s.h.state().is_plc_connected());
    assert!(by.rig.says("A password is sent only over a signed and encrypted connection."));
    let asked = by.asked();
    by.click(CONNECT);
    assert_eq!(by.asked(), asked);
    by.protect("Signed and encrypted (Basic256Sha256)");

    // A wrong one is tried once.
    by.type_in(PASSWORD, "x");
    by.click(CONNECT);
    by.rig.until("The server did not take the login.");
    let asked = by.asked();
    by.rig.s.wait(5);
    assert_eq!((by.asked(), by.has(CONNECT)), (asked, true));

    // The next start knows the user, and asks for the password.
    by.rig.close();
    by.rig.s.restart();
    by.rig.s.h.state_mut().set_opc_ua_way(Arc::new(by.server.clone()));
    by.rig.s.enter();
    by.rig.run(PlcLinkRun::Setup);
    assert_eq!(by.rig.id(USER).accesskit_node().value().as_deref(), Some("operator"));
    assert_eq!(by.rig.id(PASSWORD).accesskit_node().value().unwrap_or_default(), "");
    let asked = by.asked();
    by.click(CONNECT);
    assert_eq!(by.asked(), asked);
}

#[test]
fn a_variable_shows_that_the_program_runs_and_no_speed_is_offered() {
    let mut by = ByOpcUa::connected(Theme::DARK);
    by.click(SHOWS_RUN);
    by.rig.pick("PLC_1.GVL_IO.nCycles");
    by.rig.until("The program runs, 5 variables found");
    assert_eq!(by.server.asked.lock().unwrap().last().unwrap().shows_run(), Some("PLC_1.GVL_IO.nCycles"));
    by.server.plc.set_state(PlcState::Stopped);
    by.click("ecad.simulation.plc.setup.disconnect");
    by.click(CONNECT);
    by.rig.until("the variable that shows it stands still");
    by.rig.close();
    by.rig.run(PlcLinkRun::MatchSpeed);
    assert!(!by.rig.s.h.state().is_plc_live());
}

#[test]
fn a_wrong_address_and_another_way_are_said_and_the_yes_ends_with_them() {
    let mut by = ByOpcUa::connected(Theme::DARK);
    by.rig.allow();
    assert!(by.rig.is_allowed());
    by.rig.s.h.get_by_label("TwinCAT (ADS)").click();
    by.rig.s.wait(1);
    assert!(!by.rig.s.h.state().is_plc_connected() && by.rig.says("Where does the PLC program run?"));
    by.rig.s.h.get_by_label("OPC UA").click();
    by.rig.s.wait(1);
    assert!(!by.rig.is_allowed());
    by.type_in(URL_FIELD, " x");
    assert!(!by.rig.s.h.state().is_plc_connected());
    let asked = by.asked();
    by.click(CONNECT);
    assert_eq!(by.asked(), asked);
}

/// The program that people get: what it shows is as if there was no OPC UA, and only an address that was kept by another build is named.
#[test]
fn a_program_without_opc_ua_offers_none_and_says_so_of_a_kept_address() {
    let mut rig = Rig::new(Theme::DARK);
    assert!(!rig.s.h.state().has_opc_ua());
    rig.run(PlcLinkRun::Setup);
    assert!(rig.says("Where does the PLC program run?") && !rig.says("OPC UA") && !rig.says("How is it reached?"));
    rig.close();
    rig.s.keep(|view| {
        (view.plc.protocol, view.plc.opc_ua.url) = (Protocol::OpcUa, URL.into());
    });
    rig.s.wait(1);
    rig.run(PlcLinkRun::Setup);
    assert!(rig.says("The PLC of this project is reached over OPC UA, at opc.tcp://192.168.0.10:4840. This build of ECADCraft can't do that."));
    assert!(rig.s.h.query_by_id(URL_FIELD).is_none() && !rig.says("How is it reached?"));
    rig.id(CONNECT).click();
    rig.s.wait(1);
    assert!(!rig.s.h.state().is_plc_connected() && !rig.is_allowed());
    // An address of a TwinCAT takes its place.
    rig.type_address();
    assert!(!rig.says("OPC UA"));
    rig.id(CONNECT).click();
    rig.until("The program runs, 13 variables found");
}

#[test]
fn about_says_what_is_built_in() {
    for is_built_in in [false, true] {
        let mut by = ByOpcUa::new(Theme::DARK);
        by.rig.close();
        if !is_built_in {
            by.rig = Rig::new(Theme::DARK);
        }
        by.rig.s.h.state_mut().open_home_at(View::About);
        by.rig.s.wait(2);
        assert_eq!(by.rig.says("OPC UA, for PLCs other than TwinCAT"), is_built_in);
    }
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_setup_for_opc_ua() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, word) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let take = |rig: &mut Rig, name: &str| {
            rig.s.aside();
            rig.s.wait(2);
            rig.s.take(&to, &format!("{name}-{word}"));
        };
        let mut by = ByOpcUa::with_no_address(theme);
        by.rig.s.wait(3);
        take(&mut by.rig, "0-opcua-found-here");
        by.type_in(URL_FIELD, URL);
        take(&mut by.rig, "0-opcua-address");
        by.log_in(SECRET);
        by.click(CONNECT);
        by.rig.until("Do you know this server?");
        take(&mut by.rig, "1-opcua-unknown");
        by.click(TRUST);
        by.rig.until("The PLC does not know ECADCraft yet");
        take(&mut by.rig, "2-opcua-not-trusted-there");
        *by.server.trusts.lock().unwrap() = true;
        by.click(CONNECT);
        by.rig.until("The server answers");
        take(&mut by.rig, "3-opcua-connected");
        by.click(SHOWS_RUN);
        take(&mut by.rig, "4-opcua-pick-variable");
        by.rig.pick("PLC_1.GVL_IO.nCycles");
        by.rig.until("The program runs");
        by.protect("Not protected");
        take(&mut by.rig, "5-opcua-login-in-the-open");
        by.rig.s.h.get_by_label("TwinCAT (ADS)").click();
        by.rig.s.wait(1);
        take(&mut by.rig, "6-ads-beside-opcua");
        let mut rig = Rig::new(theme);
        rig.s.keep(|view| {
            (view.plc.protocol, view.plc.opc_ua.url) = (Protocol::OpcUa, URL.into());
        });
        rig.s.wait(1);
        rig.run(PlcLinkRun::Setup);
        take(&mut rig, "7-without-opcua-kept-address");
    }
}
