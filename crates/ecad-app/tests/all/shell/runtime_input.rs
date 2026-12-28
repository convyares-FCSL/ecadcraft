//! Input under the page view's UI runtime, driven by real key and pointer events through `App::ui` with the runtime
//! installed headless: what an update of the interface library could break in how keys reach ECAD.
//!
//! - Esc closes ECAD's dialogs (the name box, Renumber, Merge into main…) with nothing focused and from a text
//!   field. The wheel's own case is `shell::wheel::esc_with_nothing_focused_…`.
//! - W, Del, Enter, Space and Esc over the page, after a click on the page and after a panel button; P reopens
//!   the picker after a click on the page. Each key acts once.
//! - Esc in a device's Tag field cancels the edit and leaves the running command alone.
//! - A device copied with Ctrl+C / Ctrl+V and with COPY lands; no group change is refused.
//! - A drawing dropped on the window is not opened, and Ctrl+Tab keeps the ECAD page on the canvas.
//! - Theme and interface-language switches keep ECAD's font set, with the language's script fallbacks.
//! - The window's close button asks about unsaved work and holds the window; with nothing unsaved it closes at once.
//! - The window is resized from its sides and corners when ECAD draws its frame.

use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_canvas::geom::Vec2;
use ecad_model::DeviceId;
use eframe::egui::{self, Event, FontFamily, Key, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::pages::project_panel::{doc, head, new_app};

type H = Harness<'static, App>;

fn shell() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h
}

/// A folder of its own for one test, removed when it is dropped.
fn temp(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("ecad-runtime-input-{name}-")).tempdir().unwrap()
}

/// The shell with the demo project (`cargo xtask demo`) open from `dir`, page 1 shown and fitted.
fn demo(dir: &std::path::Path) -> H {
    let path = crate::checks::ui::demo_file(dir);
    let mut h = shell();
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    fit(&mut h);
    h
}

/// The shell with `-K01`'s coil on page 1, fitted; the coil's body (on its A2 lead).
fn coil() -> (H, DeviceId, Vec2) {
    let mut h = shell();
    let t = h.state_mut();
    t.cad.session.viewport_px = (1280.0, 800.0);
    let k1 = t.cad.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap()["device"].as_str().unwrap().to_string();
    let k1 = DeviceId(u128::from_str_radix(&k1, 16).unwrap());
    let d = doc(&mut h);
    let page1 = d.page_order()[0];
    let (t, _) = d.connection_points_of(k1).find(|(_, x)| x.label.as_deref() == Some("A2")).unwrap();
    let a2 = ecad_model::connectivity::derive::connection_point_positions(&d, page1).into_iter().find(|(x, _, _)| *x == t).unwrap().2;
    fit(&mut h);
    let at = Vec2::new(a2.x + (100.0 - a2.x) * 0.15, a2.y + (100.0 - a2.y) * 0.15);
    (h, k1, at)
}

fn fit(h: &mut H) {
    h.run_steps(3);
    h.state_mut().zoom_to_drawing();
    h.run_steps(3);
}

fn running(h: &H) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.clone())
}

fn keys(h: &mut H, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(3);
}

fn to_screen(h: &H, p: Vec2) -> Pos2 {
    h.state().cad.canvas.xf.expect("the page is drawn").to_screen(p)
}

fn click_at(h: &mut H, at: Pos2, button: PointerButton) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button, pressed: true, modifiers: Modifiers::NONE });
    h.run_steps(1);
    h.event(Event::PointerButton { pos: at, button, pressed: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// A point on the page shown, up and left of its middle: on the paper, clear of the coil and the title block.
fn blank(h: &H) -> Pos2 {
    let m = h.state().shell.slots.expect("laid out").main;
    egui::pos2(m.left() + m.width() * 0.3, m.top() + m.height() * 0.35)
}

/// Drops the keyboard focus, wherever it is, so the next key reaches no widget (as after a click on a blank part
/// of a dialog).
fn nothing_focused(h: &mut H) {
    h.ctx.memory_mut(|m| {
        if let Some(id) = m.focused() {
            m.surrender_focus(id);
        }
    });
}

/// How many commands started since `mark` (each start writes `Command: NAME` to the command history).
fn started(h: &H, mark: u64) -> usize {
    h.state().cad.session.log_since(mark).iter().filter(|l| l.starts_with("Command: ")).count()
}

fn cancels(h: &H, mark: u64) -> usize {
    h.state().cad.session.log_since(mark).iter().filter(|l| l.contains("*Cancel*")).count()
}

/// A real click on the ribbon's control named `label` (a card's head may have the same name).
fn click_ribbon(h: &mut H, label: &str) {
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    let at = crate::common::all_by_key(h, label)
        .into_iter()
        .map(|n| n.rect())
        .find(|r| ribbon.contains(r.center()))
        .unwrap_or_else(|| panic!("the ribbon's {label}"))
        .center();
    click_at(h, at, PointerButton::Primary);
}

/// A real click on the row of `card` in View ▸ Panels' list.
fn click_row(h: &mut H, card: Card) {
    use egui_kittest::kittest::NodeT;
    let at = h
        .query_all_by_role(egui::accesskit::Role::CheckBox)
        .find(|n| n.accesskit_node().label().as_deref() == Some(card.name()))
        .unwrap_or_else(|| panic!("{card:?} in the list"))
        .rect()
        .center();
    click_at(h, at, PointerButton::Primary);
}

fn over_main(h: &mut H) {
    let main = h.state().shell.slots.expect("laid out").main.center();
    h.event(Event::PointerMoved(main));
    h.run_steps(2);
}

/// A real click on the centre of the widget labelled `label`.
fn click_label(h: &mut H, label: &str) {
    let at = crate::common::get_by_key(h, label).rect().center();
    click_at(h, at, PointerButton::Primary);
}

/// Esc closes the dialog `open` opens, both with nothing focused and from its text field `field`; the command
/// line hears neither Esc.
fn esc_closes(h: &mut H, what: &str, field: &str, open: impl Fn(&mut H), shown: impl Fn(&H) -> bool) {
    for focus in [false, true] {
        open(h);
        assert!(shown(h), "{what} opens");
        let mark = h.state().cad.session.log_mark();
        if focus {
            click_label(h, field);
            assert!(h.ctx.memory(|m| m.focused()).is_some(), "{what}: the field has the keyboard");
        } else {
            nothing_focused(h);
        }
        keys(h, Modifiers::NONE, Key::Escape);
        let how = if focus { "from its text field" } else { "with nothing focused" };
        assert!(!shown(h), "{what}: Esc {how} closes it");
        assert_eq!(cancels(h, mark), 0, "{what}: the command line heard no Esc {how}");
    }
}

#[test]
fn esc_closes_the_name_box_and_renumber_with_nothing_focused_and_from_a_text_field() {
    let mut h = shell();
    let open_name_box = |h: &mut H| {
        let row = h.get_by_label_contains("Page 1:").rect().center();
        click_at(h, row, PointerButton::Secondary);
        let at = {
            let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).expect("the page row's wheel");
            let r = ecad_widgets::tokens::wheel::OUTER_RADIUS;
            h.get_all_by_label("Rename").find(|n| (n.rect().center() - c).length() <= r).expect("Rename on the wheel").rect().center()
        };
        click_at(h, at, PointerButton::Primary);
    };
    esc_closes(&mut h, "the name box", "Page title", open_name_box, |h| h.state().dialogs.name_box.is_some());

    let dir = temp("renumber");
    let mut h = demo(dir.path());
    let open_renumber = |h: &mut H| {
        h.state_mut().tool("ecad.renumber").unwrap();
        h.run_steps(3);
    };
    esc_closes(&mut h, "Renumber", "ecad.renumber.start", open_renumber, |h| h.state().dialogs.renumber.is_some());
    drop(h);
}

#[test]
fn esc_closes_merge_into_main_with_nothing_focused_and_from_a_text_field() {
    let dir = temp("merge");
    let mut h = demo(dir.path());
    let ok = |h: &mut H, line: &str| {
        let e = h.state_mut().submit_command(line);
        assert!(e.is_none(), "{line}: {e:?}");
        h.run_steps(2);
    };
    // A device's description changed on the branch and on main: the dialog has a conflict with an Edit field.
    let device = doc(&mut h).devices().keys().next().copied().expect("a device in the demo").hex();
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    ok(&mut h, &format!(r#"setprop {{"device":"{device}","key":"description","value":"Branch pump"}}"#));
    ok(&mut h, r#"switchbranch {"branch":"main"}"#);
    ok(&mut h, &format!(r#"setprop {{"device":"{device}","key":"description","value":"Main pump"}}"#));
    let open = |h: &mut H| {
        h.state_mut().ask_merge(ecad_app::history::merge_dialog::MergeTarget::new("Option B", None));
        h.run_steps(3);
    };
    open(&mut h);
    let d = h.state().dialogs.merge.clone().expect("the merge dialog is open");
    let id =
        d.preview.conflicts.iter().find(|k| k.kind == ecad_model::merge::state::ConflictKind::Value).map(|k| k.id.clone()).expect("a value conflict");
    h.state_mut().dialogs.merge = None;
    h.run_steps(2);
    esc_closes(&mut h, "Merge into main…", &format!("ecad.merge.conflict.{id}.value"), open, |h| h.state().dialogs.merge.is_some());
    drop(h);
}

#[test]
fn page_keys_act_once_after_a_click_on_the_page_and_after_a_panel_button() {
    let (mut h, k1, at) = coil();
    let coil_at = to_screen(&h, at);
    // A click on the page selects the coil and leaves the drawing focused.
    click_at(&mut h, coil_at, PointerButton::Primary);
    assert!(!h.state().cad.session.selection().is_empty(), "the click selected the coil");
    let mark = h.state().cad.session.log_mark();
    keys(&mut h, Modifiers::NONE, Key::W);
    assert_eq!((running(&h).as_deref(), started(&h, mark)), (Some("wire"), 1), "W starts Wire once");
    // Esc ends the tool first, then clears the selection.
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(running(&h).is_none(), "the first Esc ends Wire");
    assert!(!h.state().cad.session.selection().is_empty(), "the first Esc keeps the selection");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(h.state().cad.session.selection().is_empty(), "the second Esc clears the selection");
    // Enter and Space while a tool prompts reach it once: each ends Wire, and neither starts it again.
    for (k, text) in [(Key::Enter, None), (Key::Space, Some(" "))] {
        let mark = h.state().cad.session.log_mark();
        keys(&mut h, Modifiers::NONE, Key::W);
        if let Some(t) = text {
            h.event(Event::Text(t.into()));
        }
        keys(&mut h, Modifiers::NONE, k);
        assert!(running(&h).is_none(), "{k:?} ends Wire");
        assert_eq!(started(&h, mark), 1, "{k:?} starts nothing again");
        // Idle, they start nothing: the shell has no idle typing, so the page view's repeat of the last command stays off.
        let mark = h.state().cad.session.log_mark();
        if let Some(t) = text {
            h.event(Event::Text(t.into()));
        }
        keys(&mut h, Modifiers::NONE, k);
        assert_eq!((running(&h), started(&h, mark)), (None, 0), "idle {k:?} starts nothing");
    }
    // Del deletes the selected coil in one transaction.
    click_at(&mut h, coil_at, PointerButton::Primary);
    let before = head(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Delete);
    assert!(!doc(&mut h).devices().contains_key(&k1), "Del deleted -K01");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    keys(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(doc(&mut h).devices().contains_key(&k1), "Ctrl+Z brings it back");
    // After a click on a panel button and back over the page: W and Del act once.
    click_label(&mut h, "View");
    click_ribbon(&mut h, "Panels");
    h.run_steps(2);
    click_row(&mut h, Card::Devices);
    assert!(!h.state().card_is_open(Card::Devices), "its row turned Devices off");
    click_row(&mut h, Card::Devices);
    click_ribbon(&mut h, "Panels");
    over_main(&mut h);
    let mark = h.state().cad.session.log_mark();
    keys(&mut h, Modifiers::NONE, Key::W);
    assert_eq!((running(&h).as_deref(), started(&h, mark)), (Some("wire"), 1), "W after a panel button");
    keys(&mut h, Modifiers::NONE, Key::Escape);
    assert!(running(&h).is_none());
    click_at(&mut h, coil_at, PointerButton::Primary);
    let before = head(&mut h);
    keys(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(head(&mut h), before + 1, "Del after a panel button: one transaction");
}

#[test]
fn the_picker_key_reopens_the_picker_after_a_click_on_the_page() {
    use ecad_app::shell::placing::Shown;
    let dir = temp("picker");
    let mut h = demo(dir.path());
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Open);
    let tile = {
        use egui_kittest::kittest::NodeT;
        h.get_all_by_label("Contactor / relay coil")
            .find(|n| n.accesskit_node().role() == egui::accesskit::Role::Button)
            .expect("its tile in the picker")
    }
    .rect()
    .center();
    click_at(&mut h, tile, PointerButton::Primary);
    assert_eq!((running(&h).as_deref(), h.state().picker_shown()), (Some("place"), Shown::Chip));
    // A click on the page places the coil; the tool goes on with the chip.
    let devices = doc(&mut h).devices().len();
    let b = blank(&h);
    click_at(&mut h, b, PointerButton::Primary);
    assert_eq!(doc(&mut h).devices().len(), devices + 1, "the click placed a coil");
    assert_eq!((running(&h).as_deref(), h.state().picker_shown()), (Some("place"), Shown::Chip));
    keys(&mut h, Modifiers::NONE, Key::P);
    assert_eq!(h.state().picker_shown(), Shown::Open, "P opens the picker again");
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    drop(h);
}

/// Esc in the Tag field `field` cancels the edit, records nothing and leaves Wire running; the command line hears
/// no Esc.
fn esc_cancels_the_tag_edit(h: &mut H, k1: DeviceId, field: &str, where_: &str) {
    assert_eq!(running(h).as_deref(), Some("wire"), "{where_}: Wire runs");
    let before = head(h);
    let mark = h.state().cad.session.log_mark();
    click_label(h, field);
    assert_eq!(running(h).as_deref(), Some("wire"), "{where_}: a click in the field leaves Wire running");
    h.event(Event::Text("9".into()));
    h.run_steps(2);
    keys(h, Modifiers::NONE, Key::Escape);
    assert_eq!(doc(h).devices()[&k1].tag(), Some("-K01"), "{where_}: the edit is cancelled");
    assert_eq!(head(h), before, "{where_}: nothing recorded");
    assert_eq!(running(h).as_deref(), Some("wire"), "{where_}: the running command goes on");
    assert_eq!(cancels(h, mark), 0, "{where_}: the command line heard no Esc");
}

#[test]
fn esc_in_a_device_tag_field_cancels_the_edit_and_not_the_running_command() {
    let (mut h, k1, at) = coil();
    let coil_at = to_screen(&h, at);
    // The inspector's Device tab, beside the page.
    click_at(&mut h, coil_at, PointerButton::Primary);
    h.state_mut().open_inspector(ecad_app::shell::RightTab::Device);
    h.run_steps(3);
    over_main(&mut h);
    keys(&mut h, Modifiers::NONE, Key::W);
    esc_cancels_the_tag_edit(&mut h, k1, "ecad.props.device.tag", "the inspector");
    // Lists ▸ Devices with the page beside it (a command goes on while its page is shown): the device list's Tag
    // field.
    h.state_mut().shell.state.companion = Some(ecad_app::shell::state::Companion::default());
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.state_mut().panel.devices.selected = Some(k1);
    h.state_mut().panel.devices.table.selection.set([k1]);
    h.run_steps(6);
    esc_cancels_the_tag_edit(&mut h, k1, "Tag field", "the device list");
}

#[test]
fn a_device_copied_with_ctrl_c_ctrl_v_and_with_copy_lands() {
    let (mut h, _k1, at) = coil();
    let coil_at = to_screen(&h, at);
    let mark = h.state().cad.session.log_mark();
    let refused = |h: &H| h.state().cad.session.log_since(mark).iter().any(|l| l.contains("not recorded on ECAD pages"));
    // Ctrl+C, Ctrl+V and a click where it goes.
    click_at(&mut h, coil_at, PointerButton::Primary);
    keys(&mut h, Modifiers::COMMAND, Key::C);
    keys(&mut h, Modifiers::COMMAND, Key::V);
    assert_eq!(running(&h).as_deref(), Some("pasteclip"));
    let before = head(&mut h);
    let b = blank(&h);
    click_at(&mut h, b, PointerButton::Primary);
    assert_eq!(doc(&mut h).devices().len(), 2, "the pasted coil landed: {:?}", h.state().cad.session.log_since(mark));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(!refused(&h), "no group change refused");
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    // COPY (Ctrl+D): the base point on the coil, then the second point.
    click_at(&mut h, coil_at, PointerButton::Primary);
    keys(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(running(&h).as_deref(), Some("copy"));
    let before = head(&mut h);
    click_at(&mut h, coil_at, PointerButton::Primary);
    let to = coil_at - vec2(300.0, 250.0);
    click_at(&mut h, to, PointerButton::Primary);
    // COPY goes on making copies until Enter ends it; the copies are recorded then.
    keys(&mut h, Modifiers::NONE, Key::Enter);
    assert!(running(&h).is_none(), "Enter ends COPY");
    let prompt = h.state().cad.session.current_prompt().map(|p| p.display());
    assert_eq!(doc(&mut h).devices().len(), 3, "the copy landed: {:?}, prompt {prompt:?}", h.state().cad.session.log_since(mark));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(!refused(&h), "no group change refused");
}

/// A file dropped on the window, as the windowing layer hands it to egui.
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

#[test]
fn a_dropped_drawing_and_ctrl_tab_leave_the_page_on_the_canvas() {
    let dir = temp("drop");
    let dxf = dir.path().join("dropped.dxf");
    std::fs::write(&dxf, "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n0\nENDSEC\n0\nEOF\n").unwrap();
    let (mut h, _, _) = coil();
    let owned = |h: &H| {
        let s = &h.state().cad.session;
        s.state().ok().map(|st| st.uid).filter(|uid| s.ext.owner_of(*uid).is_some())
    };
    let page = owned(&h).expect("the canvas shows the ECAD page");
    h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(dxf.clone())));
    h.run_steps(10);
    assert_eq!(h.state().cad.session.docs.len(), 1, "the dropped drawing is not opened");
    assert_eq!(owned(&h), Some(page), "the dropped drawing does not take the page's place");
    over_main(&mut h);
    keys(&mut h, Modifiers::CTRL, Key::Tab);
    assert_eq!(owned(&h), Some(page), "Ctrl+Tab keeps the page");
    keys(&mut h, Modifiers::CTRL | Modifiers::SHIFT, Key::Tab);
    assert_eq!(owned(&h), Some(page), "Ctrl+Shift+Tab keeps the page");
    drop(h);
}

#[test]
fn theme_and_language_switches_keep_ecads_fonts_and_the_script_fallbacks() {
    let mut h = shell();
    let installed = |h: &H| h.ctx.fonts(|f| f.definitions().families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    let expected = || {
        ecad_widgets::fonts::with_ecad_faces(ecad_canvas::view::theme::font_definitions())
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default()
    };
    let check = |h: &mut H, what: &str| {
        h.run_steps(4);
        let chain = installed(h);
        assert_eq!(chain.first().map(String::as_str), Some("ecad-ibm-plex-sans-400"), "{what}: IBM Plex Sans first");
        assert_eq!(chain, expected(), "{what}: ECAD's faces before the others");
        let ui = h.ctx.fonts(|f| f.definitions().families.get(&FontFamily::Name(ecad_widgets::fonts::UI.into())).cloned().unwrap_or_default());
        assert_eq!(ui.first().map(String::as_str), Some("ecad-ibm-plex-sans-400"), "{what}: the ui family");
        chain
    };
    let en = check(&mut h, "at start");
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::LIGHT);
    check(&mut h, "light theme");
    h.state_mut().shell.state.language = ecad_app::languages::Language::German;
    assert_eq!(check(&mut h, "German"), en, "one set of faces for every language");
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
    h.state_mut().shell.state.language = ecad_app::languages::Language::English;
    assert_eq!(check(&mut h, "back to English, dark"), en);
}

/// Ask the window to close as its close button does, then run one frame.
fn press_close(h: &mut H) {
    h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
    h.step();
    // The harness keeps a window's events; a window system sends each once.
    h.input_mut().viewports.entry(egui::ViewportId::ROOT).or_default().events.clear();
}

/// Whether the last frame sent the root window `cmd`.
fn sent(h: &H, cmd: &egui::ViewportCommand) -> bool {
    h.output().viewport_output.get(&egui::ViewportId::ROOT).is_some_and(|v| v.commands.contains(cmd))
}

/// Press the window's close button, and follow it until the window may go: on a busy disk it waits for the file.
fn close_when_saved(h: &mut H) {
    press_close(h);
    let start = std::time::Instant::now();
    while sent(h, &egui::ViewportCommand::CancelClose) {
        while !sent(h, &egui::ViewportCommand::Close) {
            assert!(start.elapsed() < std::time::Duration::from_secs(300), "the window never went");
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.step();
        }
        press_close(h);
    }
}

/// While the disk keeps the file waiting the window goes on, says that it is saving, and closes by itself afterwards.
#[test]
fn a_close_that_waits_for_the_file_says_so_and_can_be_cancelled() {
    use ecad_store::dev::drive::{Drive, Held};
    let dir = temp("close-waits");
    let work = dir.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    let drive = Drive::at(&work);
    let mut h = demo(dir.path());
    let file = work.join("busy.ecadproj");
    h.state_mut().save_as(&file.to_string_lossy()).unwrap();
    h.run_steps(2);
    // The dialog, not what a screen reader was told last.
    let saving = |h: &H| h.query_all_by_label_contains("Saving busy").next().is_some() && h.query_by_label("Cancel").is_some();
    for close in [false, true] {
        h.state_mut().cad.run("wire", json!({"points": [[0, 0], [40, 0]], "join": false})).unwrap();
        let busy = drive.hold(Held::DatabaseFlushes);
        press_close(&mut h);
        assert!(sent(&h, &egui::ViewportCommand::CancelClose));
        h.run_steps(5);
        assert!(saving(&h) && !sent(&h, &egui::ViewportCommand::Close), "it says why it is still there");
        if !close {
            h.get_by_label("Cancel").click();
            h.run_steps(3);
            assert!(!saving(&h));
        }
        drop(busy);
        if !close {
            h.state_mut().write_rest().unwrap();
            h.run_steps(5);
            assert!(!sent(&h, &egui::ViewportCommand::Close) && h.state().project_open(), "cancelled for good");
        }
    }
    let start = std::time::Instant::now();
    while !sent(&h, &egui::ViewportCommand::Close) {
        assert!(start.elapsed() < std::time::Duration::from_secs(300), "the window never went");
        std::thread::sleep(std::time::Duration::from_millis(5));
        h.step();
    }
    press_close(&mut h);
    assert!(!sent(&h, &egui::ViewportCommand::CancelClose), "nothing left to wait for");
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let live = p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    t.on_exit();
    drop(h);
    assert!(!ecad_store::disk::sibling(&file, ecad_file::journal::SUFFIX).exists());
    let o = ecad_file::disk::DiskProject::open(&file, 1, "test").unwrap();
    assert_eq!(o.ledger.document(), &live);
}

/// The window's close button with a change still on its way to the file: nothing asks, the change is in the file, and the
/// lock file and the recovery journal are gone.
#[test]
fn the_close_button_writes_what_is_left_and_asks_nothing() {
    let dir = temp("close-button");
    let mut h = demo(dir.path());
    let file = std::path::PathBuf::from(h.state_mut().status().unwrap().file.path.clone().unwrap());
    h.state_mut().cad.run("wire", json!({"points": [[0, 0], [40, 0]], "join": false})).unwrap();
    h.run_steps(2);
    let journal = ecad_store::disk::sibling(&file, ecad_file::journal::SUFFIX);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let live = p.configure(&mut t.cad.session, |p| (p.journal_flush(), p.ledger.document().clone()).1).unwrap();
    assert!(journal.exists(), "the change is in the recovery journal");
    close_when_saved(&mut h);
    assert!(h.state().pending_close().is_none(), "nothing asks");
    // The window goes, and the app with it.
    h.state_mut().on_exit();
    drop(h);
    assert!(!ecad_store::disk::lock_path(&file).exists(), "the clean close deletes the lock file");
    assert!(!journal.exists(), "the project's recovery journal is deleted with the close: {}", journal.display());
    let again = ecad_store::disk::WriterLock::try_acquire(&file, "test").unwrap();
    assert!(matches!(again, ecad_store::disk::LockAttempt::Acquired { .. }), "the writer lock is let go");
    drop(again);
    let mut t = App::with_file(None, &file.display().to_string()).unwrap();
    let p = t.project().unwrap().clone();
    assert_eq!(p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap(), live);
}

/// With nothing unsaved the close button closes at once: nothing asks and nothing holds the window.
#[test]
fn the_close_button_with_nothing_unsaved_closes_at_once() {
    let dir = temp("close-saved");
    let mut h = demo(dir.path());
    press_close(&mut h);
    assert!(!sent(&h, &egui::ViewportCommand::CancelClose), "nothing holds the window");
    assert!(h.state().pending_close().is_none(), "nothing asks");
}

/// Every menu, list and box of the window by the name of what opens it, and what is typed in it, if it is a box.
fn menus() -> Vec<(ecad_app::shell::Tab, String, Option<&'static str>)> {
    use ecad_app::commands::ribbon;
    use ecad_app::shell::{Tab, Workspace, status_bar, title_bar};
    let mut all: Vec<_> = [
        (title_bar::FILE_MENU.to_string(), None),
        (title_bar::HELP.to_string(), None),
        (format!("{} {}", ecad_app::shell::ribbon::TILE, Workspace::Draw.label()), None),
        (ecad_app::shell::ribbon::SEARCH.to_string(), None),
        (ecad_app::shell::ribbon::SEARCH.to_string(), Some("coil")),
        (status_bar::theme_button(ecad_app::shell::theme::Choice::default()), None),
        ("Zoom".to_string(), None),
        (ecad_app::shell::filter::FILTERS.to_string(), None),
        (status_bar::ADD_PAGE.to_string(), None),
    ]
    .into_iter()
    .map(|(name, typed)| (Tab::Page, name, typed))
    .collect();
    for tab in Workspace::Draw.tabs() {
        let groups = ribbon::groups(Workspace::Draw, *tab, Default::default());
        all.extend(
            groups.iter().filter(|g| g.buttons.len() > 1 || !g.tools.is_empty()).map(|g| (*tab, ecad_app::shell::ribbon::group_name(g), None)),
        );
    }
    all
}

/// What `name` opens: the bars' control of that name, or whose name starts with it (the zoom says its value).
fn opener(h: &H, name: &str) -> Pos2 {
    use egui_kittest::kittest::NodeT;
    let s = h.state().shell.slots.expect("laid out");
    let main = s.main;
    let said = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l == name || l.starts_with(&format!("{name}: ")));
    let bars = |r: egui::Rect| r.center().y < main.top() || s.ribbon.contains(r.center()) || s.status.contains(r.center());
    let found = h.query_all_by_label_contains(name).filter(said).map(|n| n.rect()).find(|r| bars(*r));
    found.unwrap_or_else(|| panic!("{name} is on a bar")).center()
}

/// Esc in any menu, list or box of the window gives the keys back to the page, with the pointer left where it opened
/// it: W starts a wire, and two clicks and Enter draw it.
#[test]
fn after_esc_in_any_menu_or_box_the_next_key_is_the_pages() {
    let mut h = shell();
    fit(&mut h);
    let mut failed = Vec::new();
    for (tab, name, typed) in menus() {
        h.state_mut().shell.state.set_tab(tab);
        h.run_steps(3);
        let what = format!("{name}{}", typed.map(|t| format!(" ({t} typed)")).unwrap_or_default());
        let at = opener(&h, &name);
        click_at(&mut h, at, PointerButton::Primary);
        if let Some(t) = typed {
            h.event(Event::Text(t.into()));
        }
        h.run_steps(3);
        keys(&mut h, Modifiers::NONE, Key::Escape);
        assert!(running(&h).is_none(), "{what}: Esc starts nothing");
        if std::mem::take(&mut h.state_mut().search.open) {
            failed.push(format!("{what}: the search stays open"));
        }
        let before = head(&mut h);
        h.event(Event::Text("w".into()));
        keys(&mut h, Modifiers::NONE, Key::W);
        if running(&h).as_deref() != Some("wire") {
            failed.push(what);
            continue;
        }
        let from = blank(&h);
        click_at(&mut h, from, PointerButton::Primary);
        click_at(&mut h, from + vec2(120.0, 0.0), PointerButton::Primary);
        keys(&mut h, Modifiers::NONE, Key::Enter);
        if head(&mut h) != before + 1 {
            failed.push(format!("{what}: no wire"));
        }
        keys(&mut h, Modifiers::NONE, Key::Escape);
        keys(&mut h, Modifiers::COMMAND, Key::Z);
    }
    assert!(failed.is_empty(), "the keys are not the page's after Esc in: {failed:#?}");
}

/// Enter in New project's name creates the project, as its Create does.
#[test]
fn enter_in_a_new_project_s_name_creates_it() {
    let dir = temp("new");
    let mut h = shell();
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().ask_new_project();
    h.state_mut().shell.home.new.as_mut().unwrap().folder = dir.path().to_string_lossy().into_owned();
    h.run_steps(3);
    keys(&mut h, Modifiers::COMMAND, Key::A);
    h.event(Event::Text("Pump station".into()));
    h.run_steps(2);
    keys(&mut h, Modifiers::NONE, Key::Enter);
    assert!(h.state().shell.home.new.is_none(), "Enter closes the box");
    h.run_steps(5);
    assert!(dir.path().join("Pump station.ecadproj").exists(), "the project is made in its folder");
}

/// Opens a message box: a second project beside the open one.
fn message(h: &mut H) {
    h.state_mut().open_project_in_background("another.ecadproj");
    h.run_steps(3);
    assert!(h.query_by_label("OK").is_some(), "the message box is open");
}

/// While ECAD draws the window's frame, a press on a side or a corner resizes the window from there. Inside the edges, and in a
/// window with the desktop's own frame, a press resizes nothing.
#[test]
fn the_window_is_resized_from_every_side_and_corner_when_ecad_draws_its_frame() {
    use egui::viewport::ResizeDirection as To;
    let mut h = shell();
    let (w, y) = (1920.0, 1080.0);
    let places = [
        (egui::pos2(w / 2.0, 1.0), To::North),
        (egui::pos2(w / 2.0, y - 1.0), To::South),
        (egui::pos2(1.0, y / 2.0), To::West),
        (egui::pos2(w - 1.0, y / 2.0), To::East),
        (egui::pos2(1.0, 1.0), To::NorthWest),
        (egui::pos2(w - 1.0, 1.0), To::NorthEast),
        (egui::pos2(1.0, y - 1.0), To::SouthWest),
        (egui::pos2(w - 1.0, y - 1.0), To::SouthEast),
    ];
    // What a drag that starts at `at` asks of the window.
    let drag = |h: &mut H, at: Pos2| {
        let mut asked = Vec::new();
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        let to = at + (egui::pos2(w / 2.0, y / 2.0) - at).normalized() * 40.0;
        for event in [Event::PointerMoved(at), button(at, true), Event::PointerMoved(to), button(to, false)] {
            h.input_mut().events.push(event);
            h.step();
            if let Some(v) = h.output().viewport_output.get(&egui::ViewportId::ROOT) {
                asked.extend(v.commands.iter().filter_map(|c| if let egui::ViewportCommand::BeginResize(d) = c { Some(*d) } else { None }));
            }
        }
        asked
    };
    for (at, _) in places {
        assert_eq!(drag(&mut h, at), [], "the desktop's frame resizes the window, at {at:?}");
    }
    h.state_mut().shell.window_buttons = true;
    h.run_steps(2);
    for (at, direction) in places {
        assert_eq!(drag(&mut h, at), [direction], "at {at:?}");
    }
    assert_eq!(drag(&mut h, egui::pos2(w / 2.0, y / 2.0)), [], "inside the window");
    // A dialog stops the program's work, not its window.
    message(&mut h);
    for (at, direction) in places {
        assert_eq!(drag(&mut h, at), [direction], "with a dialog open, at {at:?}");
    }
    assert!(h.query_by_label("OK").is_some(), "a press on an edge leaves the dialog open");
}

/// The window is moved by its bar, and minimized and maximized, with a dialog open as without one.
#[test]
fn a_dialog_leaves_the_window_its_bar() {
    let mut h = shell();
    h.state_mut().shell.window_buttons = true;
    h.run_steps(3);
    let asked = |h: &mut H, events: &[Event]| {
        let mut asked = Vec::new();
        for event in events {
            h.input_mut().events.push(event.clone());
            h.step();
            if let Some(v) = h.output().viewport_output.get(&egui::ViewportId::ROOT) {
                asked.extend(
                    v.commands
                        .iter()
                        .filter(|c| {
                            use egui::ViewportCommand as C;
                            matches!(c, C::StartDrag | C::Minimized(_) | C::Maximized(_))
                        })
                        .cloned(),
                );
            }
        }
        asked
    };
    let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
    for dialog in [false, true] {
        if dialog {
            message(&mut h);
        }
        let free = egui::pos2(1500.0, 17.0);
        let to = free + vec2(60.0, 60.0);
        let moved = asked(&mut h, &[Event::PointerMoved(free), button(free, true), Event::PointerMoved(to), button(to, false)]);
        assert_eq!(moved, [egui::ViewportCommand::StartDrag], "dialog: {dialog}");
        for (name, wanted) in [("Minimize", egui::ViewportCommand::Minimized(true)), ("Maximize", egui::ViewportCommand::Maximized(true))] {
            let at = h.get_by_label(name).rect().center();
            assert_eq!(asked(&mut h, &[Event::PointerMoved(at), button(at, true), button(at, false)]), [wanted], "{name}, dialog: {dialog}");
        }
        assert_eq!(h.query_by_label("OK").is_some(), dialog, "the dialog stays");
    }
}
