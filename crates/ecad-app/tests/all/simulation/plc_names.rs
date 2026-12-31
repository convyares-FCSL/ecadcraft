//! The demo and a PLC in memory in the PLC workspace, as "The names of your own PLC" in `docs/user/plc.md` has it: connected there, the names picked in
//! its lists, those the PLC lacks marked, and what Connect filled in.

use ecad_app::commands::ribbon::{PlcLinkRun, SimulationRun};
use ecad_app::shell::{Tab, Workspace};
use ecad_plc_link::value::Value;
use ecad_simulation::held::Kept;
use ecad_widgets::Theme;
use eframe::egui::{self, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::plc_link::Rig;
use crate::common::{ById, doc, head, shots};

const SETUP_CONNECT: &str = "ecad.simulation.plc.setup.connect";
const ALLOW: &str = "ecad.simulation.plc.setup.allow";
const GO_LIVE: &str = "ecad.simulation.plc.setup.live";
const ARROW: &str = "\u{25be}";

impl Rig {
    /// The demo in the PLC workspace, and the PLC of the link's tests.
    fn in_plc(theme: Theme) -> Rig {
        let mut rig = Rig::new(theme);
        rig.workspace(Workspace::Plc);
        rig
    }

    fn workspace(&mut self, workspace: Workspace) {
        self.s.h.state_mut().choose_workspace(workspace);
        self.s.wait(2);
    }

    /// A button of the ribbon, by its label.
    fn ribbon(&mut self, label: &str) {
        let at = self.ribbon_button(label).unwrap_or_else(|| panic!("no {label}"));
        self.click_at(at);
        self.s.wait(2);
    }

    fn ribbon_button(&self, label: &str) -> Option<egui::Pos2> {
        let mut all = self.s.h.query_all_by_role_and_label(Role::Button, label).map(|n| n.rect().center());
        all.rfind(|at| at.y < 200.0)
    }

    /// Shows the slot that has the channel of that address, and gives the row of the channel.
    fn slot_of(&mut self, address: &str) -> (Kept, String) {
        let id = self.channel(address);
        let (Kept::Input { device, channel } | Kept::Output { device, channel }) = id.clone() else { panic!("a channel") };
        let io = &mut self.s.h.state_mut().dialogs.reports.as_mut().unwrap().io;
        let at = io.tiles.iter().position(|t| t.slot() == Some(device)).unwrap();
        io.select(at);
        self.s.wait(2);
        let io = &self.s.h.state().dialogs.reports.as_ref().unwrap().io;
        let row = io.source.row((device, channel)).unwrap();
        (id, format!("Channel {} {}", row.slot_tag, row.channel))
    }

    /// What the row of a channel says to a screen reader, and the middle of its field.
    fn listed(&mut self, address: &str) -> (String, egui::Pos2) {
        let (_, label) = self.slot_of(address);
        let row = self.s.h.query_all_by_role(Role::Row).find_map(|n| {
            let says = n.accesskit_node().label()?;
            (says == label || says.starts_with(&format!("{label}. "))).then(|| (says, n.rect().center().y))
        });
        let (says, y) = row.unwrap_or_else(|| panic!("no row {label}"));
        (says, egui::pos2(self.heading().center().x, y))
    }

    /// The middle of the field for the variable of a channel in the I/O list.
    fn io_list_field(&self, address: &str) -> egui::Pos2 {
        let is_it = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.split(", ").any(|part| part == address));
        let row = self.s.h.query_all_by_role(Role::Row).find(is_it).unwrap_or_else(|| panic!("no row {address}"));
        egui::pos2(self.heading().center().x, row.rect().center().y)
    }

    fn heading(&self) -> egui::Rect {
        self.s.h.query_all_by_label("PLC variable").map(|n| n.rect()).max_by(|a, b| a.center().y.total_cmp(&b.center().y)).unwrap()
    }

    fn arrow_at(&self, y: f32) -> Option<egui::Pos2> {
        self.s.h.query_all_by_role_and_label(Role::Button, ARROW).map(|n| n.rect().center()).find(|at| (at.y - y).abs() < 6.0)
    }

    /// Setup as a person fills it in, from the ribbon of the PLC workspace.
    fn connect_here(&mut self) {
        self.ribbon("Setup");
        self.type_address();
        self.id(SETUP_CONNECT).click();
        self.s.wait(1);
        self.close();
        self.connected();
    }

    /// Waits until the names of the PLC are there and looked up. Both are done on threads of their own.
    fn connected(&mut self) {
        let is_told = |rig: &Rig| rig.says("Connected: ") && (rig.says("in the PLC.") || rig.says("No channel has a PLC variable yet."));
        for _ in 0..500 {
            if is_told(self) {
                return self.s.wait(4);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
            self.s.wait(1);
        }
        panic!("the names are not told");
    }

    fn variable(&mut self, address: &str) -> Option<String> {
        let (Kept::Input { device, channel } | Kept::Output { device, channel }) = self.channel(address) else { panic!("a channel") };
        let d = doc(&mut self.s.h);
        let slot = ecad_electrical::plc::edit::slot_of(&d, device).unwrap();
        slot.channel(channel).and_then(|c| c.plc_variable.as_ref()).map(ToString::to_string)
    }

    fn checks(&mut self) -> usize {
        self.s.run("checks", json!({}))["checks"].as_array().unwrap().len()
    }
}

#[test]
fn one_connection_is_shared_by_the_plc_workspace_and_simulation() {
    let mut rig = Rig::in_plc(Theme::DARK);
    assert!(rig.ribbon_button("Connect").is_some() && rig.ribbon_button("Disconnect").is_none());
    // No address yet: Connect leads to Setup, which is for the names alone here.
    rig.ribbon("Connect");
    assert!(rig.says("Set up the PLC link") && rig.s.h.state().shell.state.workspace == Workspace::Plc);
    assert!(rig.s.h.query_by_id(ALLOW).is_none() && rig.s.h.query_by_id(GO_LIVE).is_none() && !rig.says("Switch the real I/O off"));
    rig.close();
    rig.connect_here();
    assert!(rig.s.h.state().is_plc_connected() && rig.says("Connected: 13 names"));
    assert!(rig.ribbon_button("Disconnect").is_some() && rig.ribbon_button("Connect").is_none());
    assert!(rig.plc.written().is_empty() && rig.plc.read_count() == 0, "no value goes over");

    for workspace in [Workspace::Draw, Workspace::Simulation] {
        rig.workspace(workspace);
        assert!(rig.s.h.state().is_plc_connected(), "{workspace:?}");
    }
    assert!(rig.says("PLC connected, not live"));
    rig.run(PlcLinkRun::Disconnect);
    rig.workspace(Workspace::Plc);
    assert!(rig.ribbon_button("Connect").is_some() && !rig.says("Connected: "));
    // And the other way round.
    rig.workspace(Workspace::Simulation);
    rig.run(PlcLinkRun::Connect);
    rig.workspace(Workspace::Plc);
    rig.connected();
    assert!(rig.says("Connected: 13 names"));
    rig.ribbon("Disconnect");
    rig.workspace(Workspace::Simulation);
    assert!(!rig.s.h.state().is_plc_connected() && rig.says("PLC not connected"));
}

#[test]
fn a_variable_is_picked_from_the_names_of_the_plc_while_it_is_connected() {
    let mut rig = Rig::in_plc(Theme::DARK);
    let (_, field) = rig.listed("Q0.1");
    rig.click_at(field);
    rig.s.wait(5);
    assert!(rig.list().is_empty() && rig.arrow_at(field.y).is_none(), "not connected it is as it was");
    rig.connect_here();
    let (_, field) = rig.listed("Q0.1");
    let arrow = rig.arrow_at(field.y).expect("the arrow shows");
    for (at, clicks) in [(field, 1), (field, 2), (arrow, 1), (arrow, 2)] {
        for _ in 0..clicks {
            rig.click_at(at);
        }
        rig.s.wait(8);
        assert_eq!(rig.list().first().map(String::as_str), Some("GVL_IO.doAlarmLamp"), "{clicks} clicks at {at:?}: {:?}", rig.list());
        rig.s.h.key_press(egui::Key::Escape);
        rig.s.wait(8);
        assert!(rig.list().is_empty());
    }
    // What another channel has is grey, with its address, and can't be picked.
    rig.click_at(field);
    rig.s.wait(8);
    assert!(rig.list().iter().any(|l| l.starts_with("GVL_IO.doPumpOn") && l.ends_with("Q0.0")), "{:?}", rig.list());
    let before = head(&mut rig.s.h);
    rig.pick("GVL_IO.doPumpOn");
    assert_eq!(head(&mut rig.s.h), before);
    rig.pick("GVL_IO.doAlarmLamp");
    assert_eq!((head(&mut rig.s.h), rig.variable("Q0.1").as_deref()), (before + 1, Some("GVL_IO.doAlarmLamp")));
    // What Connect matched is told no more, and the lists stay where they were.
    assert!(!rig.says("9 names matched"));
    assert_eq!(rig.listed("Q0.1").1, field);
    // Another name can always be typed.
    rig.click_at(field);
    rig.s.wait(2);
    rig.s.h.event(egui::Event::Text("GVL_IO.doNew".into()));
    rig.s.wait(1);
    rig.s.h.key_press(egui::Key::Enter);
    rig.s.wait(8);
    assert_eq!(rig.variable("Q0.1").as_deref(), Some("GVL_IO.doNew"));
    // The export has no column for the arrow.
    let io = &rig.s.h.state().dialogs.reports.as_ref().unwrap().io;
    let csv = io.table.csv(&io.source);
    assert!(!csv.lines().next().unwrap().split(',').any(str::is_empty), "{csv}");

    rig.ribbon("Disconnect");
    assert!(rig.arrow_at(field.y).is_none());
    rig.click_at(field);
    rig.s.wait(5);
    assert!(rig.list().is_empty());
}

#[test]
fn a_name_the_plc_does_not_have_is_marked_in_words_and_is_no_check() {
    let mut rig = Rig::in_plc(Theme::DARK);
    rig.connect_here();
    rig.name("Q0.1", "GVL_IO.doGone");
    rig.name("IW4", "MAIN.bStep");
    rig.plc.add("MAIN.bStep", Value::Bool(false));
    rig.plc.add_constant("GVL_IO.cOn", Value::Bool(true));
    rig.ribbon("Disconnect");
    let (checks, before) = (rig.checks(), head(&mut rig.s.h));
    assert!(!rig.listed("Q0.1").0.contains("no such variable"), "it is not known now");
    rig.ribbon("Connect");
    rig.connected();
    // Q0.1 "Alarm" has no name that is clearly its own, so it stays as it is.
    assert_eq!(head(&mut rig.s.h), before);
    assert!(
        rig.says("Connected: 15 names") && rig.says("1 of 11 channels is not in the PLC.") && rig.says("1 channel has a variable of the wrong type.")
    );
    let (says, field) = rig.listed("Q0.1");
    assert!(says.contains("The PLC has no such variable."), "{says}");
    rig.s.hover(field);
    rig.s.wait(10);
    assert!(rig.says("The PLC has no such variable."), "under the pointer");
    assert!(rig.listed("IW4").0.contains("It is BOOL in the PLC, which does not fit this channel."));
    assert!(!rig.listed("Q0.0").0.contains("PLC"));
    assert_eq!(rig.checks(), checks);

    // A constant is said as what it is.
    let was = rig.variable("Q0.0").unwrap();
    rig.name("Q0.0", "GVL_IO.cOn");
    rig.s.wait(5);
    assert!(rig.says("1 channel has a constant as its variable.") && rig.says("1 channel has a variable of the wrong type."));
    rig.name("Q0.0", &was);
    rig.s.wait(5);
    assert!(!rig.says("a constant as its variable"));

    // Match names goes from one to the next, with its list open.
    rig.slot_of("I0.0");
    rig.press("Match names");
    rig.s.wait(8);
    assert!(!rig.list().is_empty());
    let first = rig.list()[0].clone();
    rig.s.h.key_press(egui::Key::Escape);
    rig.s.wait(8);
    rig.press("Match names");
    rig.s.wait(8);
    let second = rig.list()[0].clone();
    let mut both = [first, second];
    both.sort();
    assert_eq!(both, ["GVL_IO.aiSpeedFeedback", "GVL_IO.doAlarmLamp"]);
    rig.pick(if rig.list()[0].contains("aiSpeed") { "GVL_IO.aiSpeedFeedback" } else { "GVL_IO.doAlarmLamp" });
    assert!(rig.says("1 of 11 channels is not in the PLC.") != rig.says("1 channel has a variable of the wrong type."));
}

#[test]
fn connect_says_what_it_filled_in_and_all_of_it_is_undone_at_once() {
    let mut rig = Rig::in_plc(Theme::DARK);
    let (was, before) = (rig.variables(), head(&mut rig.s.h));
    rig.connect_here();
    assert_eq!(head(&mut rig.s.h), before + 1, "one step");
    assert!(rig.says("9 names matched to the program") && rig.says("Filled in: ") && rig.says("and 6 more"));
    // Show goes from one to the next, and Undo stays.
    rig.press("Show");
    let picked = |rig: &Rig| rig.s.h.state().dialogs.reports.as_ref().unwrap().io.table.selection.cursor();
    let first = picked(&rig);
    rig.press("Show");
    assert!(first.is_some() && picked(&rig).is_some() && picked(&rig) != first);
    rig.press("Undo");
    rig.s.wait(1);
    assert_eq!(rig.variables(), was);
    assert!(!rig.says("9 names matched") && rig.s.h.state().is_plc_connected());
}

#[test]
fn live_ends_with_the_simulation_and_no_name_changes_while_it_lasts() {
    let mut rig = Rig::live(Theme::DARK);
    let before = head(&mut rig.s.h);
    let Kept::Output { device, channel } = rig.channel("Q0.1") else { panic!("an output") };
    let params = json!({"slot": device.hex(), "index": channel, "plc_variable": "GVL_IO.doAlarmLamp"});
    assert!(rig.s.h.state_mut().cad.run("plcchannel", params).is_err());
    assert_eq!(head(&mut rig.s.h), before);
    rig.workspace(Workspace::Plc);
    assert!(!rig.s.h.state().is_plc_live() && !rig.s.h.state().is_simulating() && rig.s.h.state().is_plc_connected());
    assert!(rig.says("Connected: 13 names") && rig.says("The last values stay."));
    let (_, field) = rig.listed("Q0.1");
    rig.click_at(field);
    rig.s.wait(8);
    rig.pick("GVL_IO.doAlarmLamp");
    assert_eq!(head(&mut rig.s.h), before + 1);
    // Disconnect here puts back what was written there, and says so.
    rig.ribbon("Disconnect");
    rig.settles("GVL_IO.diMotorBreakerOn", Value::Bool(false));
    rig.s.wait(2);
    assert!(rig.says("Its inputs are 0 again."));
}

#[test]
fn the_io_list_offers_and_marks_the_names_too() {
    let mut rig = Rig::in_plc(Theme::DARK);
    rig.connect_here();
    rig.name("IW4", "GVL_IO.aiSpeedFeedback");
    rig.name("Q0.1", "GVL_IO.doGone");
    rig.s.tab(Tab::IoList);
    rig.s.wait(4);
    assert!(rig.says("1 of 11 channels is not in the PLC."));
    let field = rig.io_list_field("Q0.1");
    rig.s.hover(field);
    rig.s.wait(10);
    assert!(rig.says("The PLC has no such variable."));
    assert!(rig.arrow_at(field.y).is_some());
    rig.click_at(field);
    rig.s.wait(8);
    assert_eq!(rig.list().first().map(String::as_str), Some("GVL_IO.doAlarmLamp"));
    rig.pick("GVL_IO.doAlarmLamp");
    rig.s.wait(3);
    assert_eq!(rig.variable("Q0.1").as_deref(), Some("GVL_IO.doAlarmLamp"));
    assert!(rig.says("The variables of all 11 channels that have one are in the PLC."));
    // Two quick clicks on the arrow open the list, and do not go to the page of the channel.
    let arrow = rig.arrow_at(field.y).unwrap();
    rig.click_at(arrow);
    rig.click_at(arrow);
    rig.s.wait(8);
    assert!(!rig.list().is_empty() && rig.s.h.state().shell.state.workspace == Workspace::Plc);
    rig.s.h.key_press(egui::Key::Escape);
    rig.s.wait(8);
    rig.s.press_ribbon(SimulationRun::Plc(PlcLinkRun::Disconnect));
    rig.s.wait(2);
    assert_eq!((rig.s.h.state().shell.state.workspace, rig.arrow_at(field.y)), (Workspace::Plc, None));
    rig.click_at(field);
    rig.s.wait(5);
    assert!(rig.list().is_empty(), "read only again");
}

#[test]
fn the_headings_of_the_io_list_stay_whole_beside_the_arrow() {
    let mut rig = Rig::in_plc(Theme::DARK);
    rig.s.tab(Tab::IoList);
    rig.s.wait(4);
    let widths = |rig: &Rig| {
        let of = |title| rig.s.h.get_by_role_and_label(Role::ColumnHeader, title).rect().width();
        ["Checks", "Page", "Output address", "Terminal"].map(of)
    };
    let before = widths(&rig);
    // Setup is on the first tab.
    rig.s.tab(Tab::Cards);
    rig.s.wait(2);
    rig.connect_here();
    rig.s.tab(Tab::IoList);
    rig.s.wait(4);
    assert!(rig.arrow_at(rig.io_list_field("Q0.0").y).is_some());
    let now = widths(&rig);
    assert_eq!(now[0], before[0], "Checks is as wide as without a connection: {before:?}, {now:?}");
    assert!(now[1] > 60.0 && now[2..] == before[2..], "{before:?}, {now:?}");
}

#[test]
fn connect_and_disconnect_mean_the_plc_in_every_tab_of_the_workspace() {
    let mut rig = Rig::in_plc(Theme::DARK);
    for (tab, is_there) in [(Tab::Cards, true), (Tab::IoList, false), (Tab::Network, false)] {
        rig.s.tab(tab);
        rig.s.wait(2);
        assert_eq!(rig.ribbon_button("Connect").is_some(), is_there, "{tab:?}");
        assert!(rig.ribbon_button("Disconnect").is_none(), "{tab:?}");
    }
    assert!(rig.ribbon_button("Network cable").is_some());
}

#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_names_in_the_plc_workspace() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, word) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut rig = Rig::in_plc(theme);
        let take = |rig: &mut Rig, name: &str| {
            rig.s.aside();
            rig.s.wait(2);
            rig.s.take(&to, &format!("{name}-{word}"));
        };
        rig.slot_of("Q0.1");
        take(&mut rig, "1-not-connected");
        rig.ribbon("Setup");
        take(&mut rig, "2-setup");
        rig.type_address();
        rig.id(SETUP_CONNECT).click();
        rig.s.wait(5);
        take(&mut rig, "2-setup-connected");
        rig.close();
        take(&mut rig, "3-connected");
        let (_, field) = rig.listed("Q0.1");
        rig.click_at(field);
        rig.s.wait(5);
        take(&mut rig, "4-list-open");
        rig.s.h.key_press(egui::Key::Escape);
        rig.s.wait(3);
        rig.name("Q0.1", "GVL_IO.doGone");
        rig.name("IW4", "GVL_IO.doAlarmLamp");
        let (_, field) = rig.listed("Q0.1");
        rig.s.hover(field);
        rig.s.wait(10);
        rig.s.take(&to, &format!("5-marked-{word}"));
        rig.s.tab(Tab::IoList);
        take(&mut rig, "6-io-list");
        let field = rig.io_list_field("Q0.1");
        rig.click_at(field);
        rig.s.wait(5);
        take(&mut rig, "6-io-list-open");
        rig.s.h.key_press(egui::Key::Escape);
        rig.s.wait(3);
        rig.s.tab(Tab::Network);
        take(&mut rig, "7-network");
    }
}
