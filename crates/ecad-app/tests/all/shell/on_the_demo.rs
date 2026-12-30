//! The hand test's steps, one by one, on the project it uses: the demo `ecad-demo` writes (the checked-in command
//! list, [`crate::checks::ui::demo_file`]), opened as a file, driven through the app's own commands and UI. Nothing is
//! added to the demo that would hide what the hand test saw.

use crate::common::ById;
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_model::CableId;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::pages::project_panel::{doc, head, new_app, ok};

pub(crate) type H = Harness<'static, App>;

/// Where the first symbol of the device tagged `tag` stands on the page called `title`.
pub(crate) fn symbol_at(d: &ecad_model::Document, title: &str, tag: &str) -> ecad_model::Pt {
    let device = d.components_tagged(tag).into_iter().next().unwrap_or_else(|| panic!("no {tag}"));
    let mut drawn = d.representations_of(ecad_model::Subject::Device(device)).filter(|(_, r)| d.pages()[&r.page].title == *title);
    let (_, symbol) = drawn.next().unwrap_or_else(|| panic!("{tag} is not on {title}"));
    ecad_electrical::devices::tags::rep_definition(d, symbol).expect("it is a symbol").1.origin
}

/// The demo, saved to a folder of its own (removed when it is dropped) and opened as the hand test opens it: the
/// folder, the harness and the path.
pub(crate) fn demo(tag: &str) -> (tempfile::TempDir, H, String) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-on-demo-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                let r = ui.ctx().content_rect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                });
            },
            new_app(),
        );
    h.run_steps(5);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    (tmp, h, path)
}

/// Give -W01, whose four cores are all in use, a type of five: its core 4 is on no wire.
pub(crate) fn open_core(h: &mut H) {
    let k = doc(h).cables_tagged("-W01")[0];
    h.state_mut().cad.run("cableedit", serde_json::json!({"cable": k.hex(), "set": {"cable_type": "H07RN-F 5G1.5"}})).unwrap();
    h.run_steps(3);
}

/// Wiring ▸ Cables with cable `tag` picked.
fn cables_with(h: &mut H, tag: &str) -> CableId {
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let k = doc(h).cables_tagged(tag)[0];
    let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
    h.run_steps(6);
    k
}

/// A click on the Cores row of core `core`.
fn core_row(h: &mut H, core: &str) {
    let row = h
        .query_all_by_role(Role::Row)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(core)))
        .unwrap_or_else(|| panic!("the core row {core}"));
    row.click();
    h.run_steps(4);
}

/// The button called `label`, with or without its key's words after it (`Delete (Del)`).
pub(crate) fn button<'a>(h: &'a H, label: &'a str) -> egui_kittest::Node<'a> {
    let named = |l: String| l.strip_prefix(label).is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("));
    h.query_all_by_role(Role::Button).find(|n| n.accesskit_node().label().is_some_and(named)).unwrap_or_else(|| panic!("{label}"))
}

pub(crate) fn ribbon(h: &mut H, label: &str) {
    button(h, label).click();
    h.run_steps(6);
}

/// A click on the ribbon's button `label` on Draw's tab `tab`.
pub(crate) fn on_tab(h: &mut H, tab: ecad_app::shell::Tab, label: &str) {
    h.state_mut().shell.state.set_tab(tab);
    h.run_steps(3);
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    let named = |l: String| l.split(" (").next() == Some(label);
    let here = |n: &egui_kittest::Node<'_>| ribbon.contains(n.rect().center()) && n.accesskit_node().label().is_some_and(named);
    h.query_all_by_role(Role::Button).find(here).unwrap_or_else(|| panic!("{tab:?} ▸ {label}")).click();
    h.run_steps(6);
}

/// The button `label` in the row of the ribbon's group `group`: several groups of a tab may have one of that name.
pub(crate) fn in_group<'a>(h: &'a H, group: &str, label: &'a str) -> egui_kittest::Node<'a> {
    let ribbon = h.state().shell.slots.expect("laid out").ribbon;
    let caption = h.get_by_label(&format!("{group} group")).rect();
    let named = |l: String| l.split(" (").next() == Some(label);
    let here = |n: &egui_kittest::Node<'_>| {
        let at = n.rect().center();
        ribbon.contains(at) && caption.x_range().contains(at.x) && n.accesskit_node().label().is_some_and(named)
    };
    h.query_all_by_role(Role::Button).find(here).unwrap_or_else(|| panic!("{group} ▸ {label}"))
}

/// A click on [`in_group`]'s button.
pub(crate) fn press_in(h: &mut H, group: &str, label: &str) {
    in_group(h, group, label).click();
    h.run_steps(6);
}

pub(crate) fn greyed_in(h: &H, group: &str, label: &str) -> bool {
    in_group(h, group, label).accesskit_node().is_disabled()
}

/// A click on `label` in the panel of the ribbon's group `group`.
pub(crate) fn from_panel(h: &mut H, group: &'static str, label: &str) {
    h.state_mut().ribbon.open = Some(group);
    h.run_steps(3);
    let row = h.query_all_by_role(Role::Button).rfind(|n| n.accesskit_node().label().is_some_and(|l| l.split(" (").next() == Some(label)));
    row.unwrap_or_else(|| panic!("{group} ▸ {label}")).click();
    h.run_steps(6);
}

/// A click on `label` of the group `Node`, or of `Slot` after it, on PLC's ribbon: the two have the same buttons.
pub(crate) fn in_plc(h: &mut H, group: &str, label: &str) {
    let named = |l: String| l.split(" (").next() == Some(label);
    let at: Vec<_> = h.query_all_by_role(Role::Button).filter(|n| n.accesskit_node().label().is_some_and(named)).collect();
    at.get(usize::from(group == "Slot")).unwrap_or_else(|| panic!("{group} ▸ {label}")).click();
    h.run_steps(6);
}

/// Whether `label` is greyed in the panel of the ribbon's group `group`.
pub(crate) fn greyed_in_panel(h: &mut H, group: &'static str, label: &str) -> bool {
    h.state_mut().ribbon.open = Some(group);
    h.run_steps(3);
    let greyed = ribbon_greyed(h, label);
    h.state_mut().ribbon.open = None;
    h.run_steps(3);
    greyed
}

pub(crate) fn ribbon_greyed(h: &H, label: &str) -> bool {
    button(h, label).accesskit_node().is_disabled()
}

fn refusal(h: &H) -> String {
    h.state().dialogs.reports.as_ref().unwrap().cables.core_refusal.clone().unwrap_or_default()
}

/// -W01's type is one thing: the demo's project cable type "H07RN-F 4G1.5", shown in the Cables table's Cable type
/// column and in Properties, and its cores are the type's; Mark spare follows it (Remove is greyed on its core).
/// `cableedit` with a name that is no cable type makes that type, its cores read from the name, and picks it.
#[test]
fn the_demo_cable_has_one_cable_type() {
    let (_tmp, mut h, _) = demo("s2");
    let w01 = cables_with(&mut h, "-W01");
    let d = doc(&mut h);
    let ty = d.cables()[&w01].cable_type.clone().expect("-W01 has a project cable type");
    assert_eq!(ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, &ty), "H07RN-F 4G1.5");
    assert!(ecad_model::registry::styles::rows(&d, &ecad_electrical::styles::cable::CATALOGUE).len() >= 3, "the demo ships cable types");
    let shown = h.state().dialogs.reports.as_ref().unwrap().cables.source.type_names.clone();
    assert!(shown.iter().any(|t| t == "H07RN-F 4G1.5"), "the Cable type column shows it: {shown:?}");
    core_row(&mut h, "2");
    assert!(!greyed_in_panel(&mut h, "Cable", "Mark spare") && ribbon_greyed(&h, "Remove"), "a typed cable's core is marked spare");
    // A name that is no cable type makes one, its cores read from the name, and picks it: one step.
    let n = head(&mut h);
    ok(&mut h, &format!(r#"cableedit {{"cable":"{}","set":{{"cable_type":"YSLY-JZ 7G1.5"}}}}"#, w01.hex()));
    assert_eq!(head(&mut h), n + 1, "one step");
    let d = doc(&mut h);
    let made = d.cables()[&w01].cable_type.clone().expect("the new type is picked");
    assert_ne!(Some(made.clone()), Some(ty));
    assert_eq!(ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, &made), "YSLY-JZ 7G1.5");
    assert_eq!(ecad_electrical::styles::cable::type_offer(&d, &made).map(|o| o.to_string()).as_deref(), Some("7G1.5"));
}

/// Mark spare on a core of -W01 that carries a wire is refused naming the core and its wire, in plain
/// words (not a list of cores and a count).
#[test]
fn a_wired_core_is_refused_naming_its_wire() {
    let (_tmp, mut h, _) = demo("s2w");
    cables_with(&mut h, "-W01");
    core_row(&mut h, "1");
    let n = head(&mut h);
    from_panel(&mut h, "Cable", "Mark spare");
    assert_eq!(head(&mut h), n, "nothing written");
    let said = refusal(&h);
    assert!(said.starts_with("Core 1 carries wire ") && !said.contains("cores"), "{said}");
}

/// a cable with no type and two cores: Remove on core 1 leaves core 2 (and core 2 works too), in one step each,
/// never nothing with no word.
#[test]
fn remove_takes_core_one_of_two() {
    let (_tmp, mut h, _) = demo("s3");
    ok(&mut h, r#"cablenew {"tag":"-W20","cores":"2"}"#);
    let k = cables_with(&mut h, "-W20");
    core_row(&mut h, "1");
    let n = head(&mut h);
    ribbon(&mut h, "Remove");
    assert_eq!(head(&mut h), n + 1, "one step: {}", refusal(&h));
    let labels = ecad_electrical::styles::cable::offer(&doc(&mut h), k).map(|o| o.0);
    assert_eq!(labels, Some(vec!["2".to_string()]), "core 2 stays");
}

/// `7G1.5` typed in a cable's Cores row gives 7 cores, one of them the green-yellow earth, each 1.5 mm².
#[test]
fn seven_g_one_point_five_makes_seven_cores_with_an_earth() {
    let (_tmp, mut h, _) = demo("e1");
    ok(&mut h, r#"cablenew {"tag":"-W21"}"#);
    let k = doc(&mut h).cables_tagged("-W21")[0];
    ok(&mut h, &format!(r#"setprop {{"cable":"{}","key":"cores","value":"7G1.5"}}"#, k.hex()));
    let d = doc(&mut h);
    let cab = &d.cables()[&k];
    assert_eq!(cab.offer.as_ref().map(ToString::to_string).as_deref(), Some("7G1.5"));
    assert_eq!(cab.cores.len(), 7, "{:?}", cab.cores);
    let gnye = ecad_model::objects::wire::Colours::parse("GNYE");
    assert_eq!(cab.cores.iter().filter(|c| c.colours.is_some() && c.colours == gnye).count(), 1, "one earth core");
    let size = ecad_model::objects::wire::WireSize::parse("1.5");
    assert!(cab.cores.iter().all(|c| ecad_electrical::styles::cable::core_size(&d, cab, c) == size), "each 1.5 mm²");
}

/// -W01's slash clicked in Draw: the panel is the one Wiring ▸ Cables shows (its Tag box and its Cores box), and the
/// slash carries the cable's tag with its type under it.
#[test]
fn the_demo_slash_shows_the_cable_panel_and_its_tag() {
    use ecad_electrical::cables::layout::{Role, Shape};
    let (_tmp, mut h, _) = demo("e1d");
    let d = doc(&mut h);
    let k = d.cables_tagged("-W01")[0];
    // The page with -W01's slash, and a point near its start, beyond the wires it crosses.
    let (page, mid) = d
        .page_order()
        .iter()
        .find_map(|p| {
            ecad_electrical::cables::slash::slashes_of(&d, *p, k).first().map(|(_, a, b)| (*p, (a.x + (b.x - a.x) * 0.03, a.y + (b.y - a.y) * 0.03)))
        })
        .expect("-W01 is drawn");
    let parts = ecad_electrical::cables::layout::cable_on_page(
        &d,
        page,
        k,
        false,
        1e-6,
        &ecad_engine::cables::draw::font_width,
        &ecad_engine::styles::draw::LOOK,
    )
    .parts;
    let tags: Vec<String> = parts
        .iter()
        .filter(|p| p.role == Role::TagAtSlash)
        .filter_map(|p| match &p.shape {
            Shape::Text { value, .. } => Some(value.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(tags, ["-W01", "H07RN-F 4G1.5"], "the tag, its type under it");
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.run_steps(4);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(6);
    let _ = h.state_mut().zoom_to_drawing();
    h.run_steps(4);
    let at = h.state().cad.canvas.xf.expect("canvas laid out").to_screen(ecad_canvas::geom::Vec2::new(mid.0, mid.1));
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
    }
    h.run_steps(10);
    // The Cables models are built on the background pool the first time: wait for them, up to 30 s.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < until {
        if h.query_by_id("ecad.project.detail.cable.tag").is_some() {
            break;
        }
        h.run_steps(2);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let shown = h.state().props.lock().map(|s| s.view.sections.iter().map(|x| x.title.clone()).collect::<Vec<_>>()).unwrap_or_default();
    assert!(h.query_by_id("ecad.project.detail.cable.tag").is_some(), "the cable panel's Tag box: {shown:?}");
    assert!(h.query_by_id("ecad.project.detail.cable.cores").is_some(), "its Cores box");
}

/// -X02:1 numbered `new_number`: the wire on its first clamp (top, the cable's) keeps its number and the wire on its
/// second clamp (bottom, to the motor) takes a new one from the same potential's sequence, in the same step; the
/// terminal plan shows the new number under the second clamp; `pass_through` joins them again.
#[test]
fn a_new_number_terminal_splits_the_wire_number_at_x02() {
    use ecad_model::connectivity::wiring::wire_number;
    use ecad_model::geometry::point::{Compass, PointKey};
    let (_tmp, mut h, _) = demo("b4");
    // -X02's first clamps carry the cable's cores: number them, so the split has a number to share.
    ok(&mut h, r#"setdefault {"key":"wiring.number_cores","value":"yes"}"#);
    ok(&mut h, r#"renumberwires {}"#);
    let d = doc(&mut h);
    let strip = d.devices().iter().find(|(_, x)| x.tag() == Some("-X02")).map(|(k, _)| *k).expect("-X02");
    // The wires at -X02:1's top and bottom points.
    let at = |d: &ecad_model::Document, side: Compass| {
        let p = d
            .connection_points_of(strip)
            .find(|(_, t)| t.label.as_ref().is_some_and(|l| l.as_str() == "1") && t.key == Some(PointKey::Edge(side)))
            .map(|(p, _)| p)
            .expect("an edge point");
        d.wires().iter().find(|(_, w)| w.ends.contains(&p)).map(|(k, _)| *k).expect("a wire there")
    };
    let (top, bottom) = (at(&d, Compass::N), at(&d, Compass::S));
    let before = wire_number(&d, top).expect("numbered");
    assert_eq!(wire_number(&d, bottom).as_deref(), Some(before.as_str()), "one net, one number");
    let n = head(&mut h);
    let set = |v: &str, key: &str| format!(r#"setprop {{"device":"{}","key":"{key}","value":"{v}"}}"#, strip.hex());
    ok(&mut h, &set("new_number", "numbering.1"));
    assert_eq!(head(&mut h), n + 1, "one step");
    let d = doc(&mut h);
    let (t, b) = (wire_number(&d, top).unwrap_or_default(), wire_number(&d, bottom).unwrap_or_default());
    assert_eq!(t, before, "the first clamp keeps it");
    assert_ne!(b, before, "the second clamp has its own");
    let prefix = before.rsplit_once('-').map(|(p, _)| p).unwrap_or_default();
    assert!(b.starts_with(prefix), "{b} from the {prefix} sequence");
    // The terminal plan: -X02:1 shows the new number under its second clamp, the kept one under its first.
    let plan = h.state_mut().cad.run("stripplan", serde_json::json!({})).unwrap();
    let row = plan["strips"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["tag"] == "-X02")
        .flat_map(|s| s["rows"].as_array().cloned().unwrap_or_default())
        .find(|r| r["position"] == "1")
        .expect("-X02:1 in the plan");
    let wires = |i: usize| {
        let clamp = row["clamps"][i].as_array().unwrap_or_else(|| panic!("clamp {} in {row}", i + 1));
        clamp.iter().filter_map(|x| x["wire_number"].as_str().map(str::to_string)).collect::<Vec<_>>()
    };
    assert_eq!(wires(1), [b], "{row}");
    assert_eq!(wires(0), [before], "{row}");
    ok(&mut h, &set("pass_through", "numbering.1"));
    let d = doc(&mut h);
    assert_eq!(wire_number(&d, top), wire_number(&d, bottom), "joined again: one number");
}

/// A two-level terminal placed across a wire between two coils on page 2: its level 1 has two clamps (`.1.1`, `.1.2`),
/// the wire is cut there and lands on both, one wire on each, and the terminal plan lists each wire under the clamp it lands on.
#[test]
fn a_two_level_terminal_lands_a_wire_on_its_two_clamps() {
    use ecad_model::PointKey;
    let (_tmp, mut h, _) = demo("clamps");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    // -K09:A2 at (170, 115) above, -K10:A1 at (170, 85) below.
    ok(&mut h, r#"place {"symbol":"coil","at":[170,120],"tag":"K09"}"#);
    ok(&mut h, r#"place {"symbol":"coil","at":[170,80],"tag":"K10"}"#);
    h.state_mut().cad.run("wire", serde_json::json!({"points": [[170, 115], [170, 85]]})).unwrap();
    let r = h.state_mut().cad.run("terminalblocks", serde_json::json!({"type": "x2", "level": "1", "from": [160, 100], "to": [180, 100]})).unwrap();
    let strip = ecad_model::DeviceId::parse(r["strip"].as_str().unwrap()).unwrap();
    let d = doc(&mut h);
    let points: Vec<(String, ecad_model::ConnectionPointId)> =
        d.connection_points_of(strip).map(|(t, x)| (x.key.as_ref().map(PointKey::to_string).unwrap_or_default(), t)).collect();
    let mut keys: Vec<&str> = points.iter().map(|(k, _)| k.as_str()).collect();
    keys.sort_unstable();
    assert_eq!(keys, [".1.1", ".1.2"], "level 1's two clamps");
    for (k, t) in &points {
        assert_eq!(d.wires().values().filter(|w| w.ends.contains(t)).count(), 1, "one wire on clamp {k}");
    }
    let plan = h.state_mut().cad.run("stripplan", serde_json::json!({"strip": strip.hex()})).unwrap();
    let row = plan["strips"][0]["rows"].as_array().unwrap().iter().find(|r| r["level"] == 1).cloned().expect("level 1's row");
    let clamps = row["clamps"].as_array().unwrap_or_else(|| panic!("clamps in {row}"));
    assert_eq!(clamps.len(), 2, "{row}");
    assert!(clamps.iter().all(|c| c.as_array().is_some_and(|v| v.len() == 1)), "one wire under each clamp: {row}");
    assert_eq!((clamps[0][0]["target"].as_str(), clamps[1][0]["target"].as_str()), (Some("-K09:A2"), Some("-K10:A1")), "{row}");
}

/// A terminal level with one connection point (a symbol drawn with one clamp) on -X02 is a Checks error that names the
/// level, never a guess at a second clamp.
#[test]
fn a_level_with_one_clamp_is_a_checks_error() {
    use ecad_model::{ConnectionPoint, ConnectionPointId, IdAllocator, Op, PointKey};
    let (_tmp, mut h, _) = demo("oneclamp");
    let d = doc(&mut h);
    let strip = d.devices().iter().find(|(_, x)| x.tag() == Some("-X02")).map(|(k, _)| *k).expect("-X02");
    let t: ConnectionPointId = IdAllocator::seeded(0xc1a).fresh();
    let point = ConnectionPoint {
        owner: strip.into(),
        label: Some("9".parse().unwrap()),
        key: Some(PointKey::parse(".1.1").unwrap()),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: None,
    };
    {
        let s = h.state_mut();
        let p = s.project().unwrap().clone();
        p.apply_ops(&mut s.cad.session, "One clamp", vec![Op::AddConnectionPoint { id: t, connection_point: point }]).unwrap();
    }
    let rows = h.state_mut().cad.run("checks", serde_json::json!({"kinds": ["level-one-clamp"]})).unwrap();
    let rows = rows["checks"].as_array().cloned().unwrap_or_default();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["severity"], "error", "{rows:?}");
    assert!(rows[0]["which"].as_str().is_some_and(|w| w.contains("-X02:9")), "{rows:?}");
}

/// A change, the file written by itself, then closing: the close writes nothing more (the file's bytes and time are
/// as they were).
#[test]
fn closing_when_the_file_has_everything_writes_nothing() {
    let (_tmp, mut h, path) = demo("s5");
    ok(&mut h, r#"projectprops {"title": "Re-check"}"#);
    h.state_mut().write_rest().unwrap();
    h.run_steps(4);
    let stamp = |p: &str| (std::fs::read(p).unwrap(), std::fs::metadata(p).unwrap().modified().unwrap());
    let saved = stamp(&path);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    h.state_mut().close_project();
    h.run_steps(4);
    assert!(!h.state().project_open(), "nothing to ask about");
    let after = stamp(&path);
    assert!(saved.0 == after.0, "the bytes are as they were");
    assert_eq!(saved.1, after.1, "and the time");
}

/// Panels ▸ Manage in French: the counts line shown is the catalog's message (an id, its English in the
/// pending file until it is translated), and each word he saw in English is a catalog id, not a literal.
#[test]
fn the_panels_words_are_catalog_ids() {
    use ecad_app::text;
    let (_tmp, mut h, _) = demo("s6");
    h.state_mut().shell.state.language = ecad_app::languages::Language::French;
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Panels);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::PanelsManager);
    h.run_steps(6);
    let d = doc(&mut h);
    let (locations, enclosures) = (d.project().locations.len() as u64, d.enclosures().len());
    let want = text::scope("fr", || {
        format!(
            "{} \u{b7} {}",
            text::plural_id("devices.structure.n_location", locations, &[("n", locations.to_string())]),
            text::format_id("panels.n_with_an_enclosure", &[("n", enclosures.to_string())])
        )
    });
    let heads: Vec<String> = h.query_all_by_role(Role::Button).filter_map(|n| n.accesskit_node().description()).collect();
    assert!(heads.contains(&want), "the counts line is the catalog's: {want:?} in {heads:?}");
    for w in ["Enclosures", "To place", "Rails", "Fullest rail", "Layout page", "no enclosure", "no size", "Contents"] {
        assert!(text::id_of(w).is_some(), "{w} is a catalog id");
    }
}

/// with Rev 1 open read-only, an edit of a Devices ▸ Structure cell is refused under the cell, whole: the reason is
/// drawn in full, never cut off with "…".
#[test]
fn a_table_refusal_is_shown_whole() {
    let (_tmp, mut h, _) = demo("s1");
    ok(&mut h, r#"revision {"description": "First issue", "drawn": "CVA"}"#);
    ok(&mut h, r#"issuerevision {}"#);
    ok(&mut h, r#"openrevision {"rev": "1"}"#);
    h.state_mut().open_structure(None);
    h.run_steps(6);
    let row = h.query_all_by_role(Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with('+'))).expect("a location row").rect();
    crate::common::click(&mut h, egui::pos2(row.left() + 24.0, row.center().y));
    h.key_press(Key::Enter);
    h.run_steps(3);
    let why = ecad_widgets::table::locked(&h.ctx).expect("the tables are locked");
    let mut drawn = Vec::new();
    for c in &h.output().shapes {
        texts(&c.shape, &mut drawn);
    }
    let note = drawn.iter().find(|(t, _)| *t == why).unwrap_or_else(|| panic!("the refusal is drawn: {why}"));
    assert!(!note.1, "whole, not cut off");
}

/// Each text drawn, and whether it was cut off to fit.
fn texts(shape: &egui::Shape, out: &mut Vec<(String, bool)>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
        egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.elided)),
        _ => {}
    }
}

/// Publish's switches turn the watermark and the print date on for the project, and its field gives the watermark's words:
/// the demo has nothing issued, so its pages carry the watermark then. Settings shows none of the three.
#[test]
fn publish_switches_the_watermark_and_the_print_date_of_the_demo() {
    use crate::canvas::mouse::{Deltas, harness_with, shot};
    let tmp = tempfile::Builder::new().prefix("ecad-on-demo-marks-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(6);
    let frame = |h: &mut H| -> Vec<String> {
        let d = h.state().cad.session.doc().unwrap();
        let on_frame = d.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::frames::LAYER);
        on_frame.filter_map(|e| if let ecad_canvas::doc::EntityKind::Text(t) = &e.kind { Some(t.value.clone()) } else { None }).collect()
    };
    let has = |h: &mut H, words: &str| frame(h).iter().any(|t| t.starts_with(words));
    assert!(!has(&mut h, "DRAFT") && !has(&mut h, "Printed "), "off until asked for");
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Release);
    h.run_steps(8);
    for id in ["publish.print.current_clouds", "publish.print.draft", "publish.print.date"] {
        crate::common::get_by_key(&h, id).click();
        h.run_steps(4);
    }
    assert!(has(&mut h, "DRAFT") && has(&mut h, "Printed "), "{:?}", frame(&mut h));
    use ecad_app::publish::WATERMARK_TEXT;
    let words = |h: &mut H, text: &str| {
        crate::common::get_by_key(h, WATERMARK_TEXT).focus();
        h.run_steps(2);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
        h.run_steps(1);
        if text.is_empty() {
            h.key_press(eframe::egui::Key::Delete);
        } else {
            crate::common::get_by_key(h, WATERMARK_TEXT).type_text(text);
        }
        h.run_steps(2);
        h.key_press(eframe::egui::Key::Enter);
        h.run_steps(6);
    };
    words(&mut h, "FOR COMMENT");
    assert!(has(&mut h, "FOR COMMENT") && !has(&mut h, "DRAFT"), "{:?}", frame(&mut h));
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = shot(&h, &deltas, &out.join("watermark-publish.png"));
        let pdf = out.join("watermark.pdf");
        h.state_mut().cad.run("printbook", serde_json::json!({"path": pdf.to_string_lossy(), "date": "2026-01-02"})).unwrap();
    }
    words(&mut h, "");
    assert!(has(&mut h, "DRAFT"), "emptied, it has its own word again");

    use ecad_app::settings::{Section, topic};
    h.state_mut().open_settings(Section::Sheet);
    h.run_steps(4);
    let row = |h: &H, key: &str| crate::common::ById::query_by_id(h, &format!("{}.{key}", topic::VALUE)).is_some();
    assert!(row(&h, "print.current_clouds"), "Sheet and frame shows its other defaults");
    h.state_mut().open_settings(Section::Standards);
    h.run_steps(4);
    for key in ["print.draft", "print.draft_text", "print.date"] {
        assert!(!row(&h, key) && !topic::entries(Section::Sheet).any(|e| e.key == key), "{key} is not on Sheet and frame");
        assert_eq!(h.state().settings.standards.defaults.key_of(key), None, "{key} is not in Standards");
    }
}

/// Publish on the demo: the PDF file and the DXF folder start in `export` beside the project; DXF files are named by the
/// project, the zero-padded sheet number and the title, with only safe characters, and sort in book order; the PDF file
/// name stays as typed after an export.
#[test]
fn the_demo_exports_with_project_names_in_its_export_folder() {
    let (tmp, mut h, _) = demo("out");
    let dir = tmp.path().to_path_buf();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Release);
    h.run_steps(4);
    let export = dir.join("export");
    let pdf = h.state().dialogs.print_book.as_ref().map(|d| d.path.clone()).unwrap_or_default();
    assert_eq!(std::path::PathBuf::from(&pdf), export.join("demo.pdf"), "the PDF starts in the export folder");
    assert_eq!(std::path::PathBuf::from(&h.state().publish.dxf_folder), export.join("DXF"), "so does the DXF folder");

    let v = h.state_mut().export_dxf_from_publish().unwrap();
    let names: Vec<String> = v.files.iter().map(|f| f.name.clone()).collect();
    assert!(names.len() > 3, "{names:?}");
    for n in &names {
        let rest = n.strip_prefix("demo ").unwrap_or_else(|| panic!("prefixed with the project: {n}"));
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        assert!(digits >= 2, "zero-padded: {n}");
        assert!(n.chars().all(|c| c.is_alphanumeric() || " -_.".contains(c)), "safe characters: {n}");
    }
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(sorted, names, "the files sort in book order");
    let written: Vec<String> =
        std::fs::read_dir(export.join("DXF")).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(written.len(), names.len(), "written to the default folder: {written:?}");

    let typed = dir.join("issued").join("demo for site.pdf").to_string_lossy().into_owned();
    if let Some(d) = h.state_mut().dialogs.print_book.as_mut() {
        d.path = typed.clone();
        d.scope = ecad_app::reports::panel::ScopeKind::Pages;
        d.pages = "1".into();
    }
    h.state_mut().print_from_dialog().unwrap();
    h.run_steps(3);
    assert!(std::fs::metadata(&typed).is_ok_and(|m| m.len() > 1000), "the PDF is written where typed");
    assert_eq!(h.state().dialogs.print_book.as_ref().map(|d| d.path.clone()), Some(typed), "the file name stays after the export");
}

/// The system's file dialogs, answered by a script in place of the person.
fn picker(h: &mut H, answers: Vec<craft_host::Picked>) -> std::sync::Arc<craft_host::ScriptedFiles> {
    let files = std::sync::Arc::new(craft_host::ScriptedFiles::answering(answers));
    h.state_mut().files.picker = files.clone();
    files
}

fn file_of(h: &mut H) -> Option<String> {
    h.state_mut().status().and_then(|s| s.file.path)
}

/// Open on the demo: the system's Open dialog asks first, and the demo stays open until a file is chosen;
/// Cancel keeps it. Choosing a file opens it.
#[test]
fn open_keeps_the_demo_until_a_file_is_chosen() {
    let (tmp, mut h, path) = demo("open");
    let dir = tmp.path().to_path_buf();
    let other_dir = dir.join("other");
    std::fs::create_dir_all(&other_dir).unwrap();
    let other = crate::checks::ui::demo_file(&other_dir);
    let asked = picker(&mut h, vec![craft_host::Picked::Cancelled]);
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::OpenProject);
    h.run_steps(4);
    assert_eq!(asked.requests().len(), 1, "the system's Open dialog was asked for");
    assert_eq!(file_of(&mut h), Some(path.clone()), "Cancel keeps the demo open");
    assert!(h.state().dialog().is_none(), "no path dialog of the app's own");

    picker(&mut h, vec![craft_host::Picked::Paths(vec![other.clone().into()])]);
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::OpenProject);
    assert!(crate::common::saved_and_opened(&mut h), "the chosen file opens");
    assert_eq!(file_of(&mut h), Some(other), "the chosen file is open");
}

/// Ctrl+N, Ctrl+O and Ctrl+, do what New project, Open project and the gear do, over the project and from Home; under Settings
/// the first two wait.
#[test]
fn new_open_and_settings_have_their_usual_keys() {
    use eframe::egui::Modifiers;
    let (_tmp, mut h, _) = demo("keys");
    let press = |h: &mut H, k: Key| {
        h.key_press_modifiers(Modifiers::COMMAND, k);
        h.run_steps(4);
    };
    for home in [false, true] {
        h.state_mut().set_home(home);
        h.run_steps(2);
        press(&mut h, Key::N);
        assert!(h.state().shell.home.new.is_some(), "New project asks, Home shown: {home}");
        h.state_mut().shell.home.new = None;
        h.run_steps(2);
        let asked = picker(&mut h, vec![craft_host::Picked::Cancelled]);
        press(&mut h, Key::O);
        assert_eq!(asked.requests().len(), 1, "the system's Open dialog, Home shown: {home}");
        press(&mut h, Key::Comma);
        assert!(h.state().shell.settings_open, "Settings, Home shown: {home}");
        let asked = picker(&mut h, vec![craft_host::Picked::Cancelled]);
        press(&mut h, Key::N);
        press(&mut h, Key::O);
        assert!(h.state().shell.home.new.is_none() && asked.requests().is_empty(), "not under Settings");
        h.state_mut().shell.settings_open = false;
        h.run_steps(2);
    }
}

/// A file dropped on the window.
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl eframe::egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// Drop `files` on the window in one go.
fn drop_files(h: &mut H, files: &[&str]) {
    for f in files {
        h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(f.into())));
    }
    crate::common::saved_and_opened(h);
}

/// A project file dropped on the demo opens in its place. What was just drawn is put in the demo's own file, and nothing is
/// asked. The project's own file dropped on it, and a file that is no project, change nothing.
#[test]
fn a_project_file_dropped_on_the_window_opens_and_asks_nothing() {
    let (tmp, mut h, path) = demo("drop");
    let other_dir = tmp.path().join("other");
    std::fs::create_dir_all(&other_dir).unwrap();
    let other = crate::checks::ui::demo_file(&other_dir);
    let picture = tmp.path().join("photo.png").to_string_lossy().into_owned();
    std::fs::write(&picture, "not a project").unwrap();

    let wires = |h: &mut H| doc(h).wires().len();
    let before = wires(&mut h);
    h.state_mut().cad.run("wire", serde_json::json!({"points": [[0, 500], [30, 500]], "join": false})).unwrap();
    h.run_steps(1);
    let drawn = wires(&mut h);
    let routes = doc(&mut h).routes().len();
    drop_files(&mut h, &[&path]);
    assert_eq!((file_of(&mut h), wires(&mut h)), (Some(path.clone()), drawn), "its own file: nothing closes");
    drop_files(&mut h, &[&picture]);
    assert_eq!(file_of(&mut h), Some(path.clone()));
    assert!(h.state().cad.session.log_since(0).iter().any(|l| l.contains("only an ECAD project file")), "it says so");

    drop_files(&mut h, &[&picture, &other]);
    assert_eq!(file_of(&mut h), Some(other), "the project among them is open");
    assert!(h.state().pending_close().is_none() && h.state().dialog().is_none(), "nothing is asked");
    assert_eq!(wires(&mut h), before);
    // On Home, with no project open.
    h.state_mut().close_project();
    h.run_steps(3);
    drop_files(&mut h, &[&path]);
    assert_eq!(file_of(&mut h), Some(path));
    assert_eq!(doc(&mut h).routes().len(), routes, "what was drawn last is in the file");
}

/// Save As on the demo through the system's Save dialog: the project is saved where chosen, the command line says
/// "Saved to <file>" (no transaction numbers), and the status bar says it was saved now.
#[test]
fn save_as_saves_the_demo_where_the_dialog_chose() {
    let (tmp, mut h, _) = demo("saveas");
    let dir = tmp.path().to_path_buf();
    let folder = dir.join("made by the dialog");
    std::fs::create_dir_all(&folder).unwrap();
    let target = folder.join("conveyor.ecadproj");
    let asked = picker(&mut h, vec![craft_host::Picked::Saved { path: target.clone(), file_type: None }]);
    h.state_mut().request_save_as();
    h.run_steps(6);
    let request = asked.requests().first().cloned().expect("the system's Save dialog was asked for");
    assert_eq!(request.kind, craft_host::PickKind::Save);
    assert_eq!(request.file_name.as_deref(), Some("demo.ecadproj"), "it suggests the current file's name");
    assert_eq!(file_of(&mut h), Some(target.to_string_lossy().into_owned()), "saved where chosen");
    assert!(std::fs::metadata(&target).is_ok_and(|m| m.len() > 0));
    let log: Vec<String> = h.state().cad.session.log.iter().rev().take(10).cloned().collect();
    assert!(log.iter().any(|l| l.starts_with("Saved to ") && l.contains("conveyor.ecadproj")), "{log:?}");
    assert!(log.iter().filter(|l| l.starts_with("Saved")).all(|l| !l.contains("transaction")), "{log:?}");
    assert!(matches!(h.state().shell.saved_at, Some((_, ecad_app::shell::status_bar::Since::Saved))), "the status bar says saved");
}

/// Publish's Choose… on the demo: the folder the system's dialog chose becomes the DXF folder, and Export DXF
/// writes there through `exportdxf` as a typed folder does.
#[test]
fn choose_fills_the_demo_dxf_folder() {
    let (tmp, mut h, _) = demo("choose");
    let dir = tmp.path().to_path_buf();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Release);
    h.run_steps(4);
    let chosen = dir.join("for the customer");
    std::fs::create_dir_all(&chosen).unwrap();
    let asked = picker(&mut h, vec![craft_host::Picked::Paths(vec![chosen.clone()])]);
    h.run_steps(2);
    h.get_by_id(ecad_app::publish::FORMAT_DXF).click();
    h.run_steps(2);
    // With the system's pickers the folder is a read value: it is chosen, never typed.
    let field = h.get_by_id(ecad_app::publish::DXF_FOLDER);
    assert!(field.accesskit_node().is_read_only(), "the DXF folder is chosen, not typed");
    let current = h.state().publish.dxf_folder.clone();
    ecad_app::shell::pick::ask_path(&h.ctx, ecad_app::publish::DXF_FOLDER, ecad_app::publish::DXF_FOLDER_SPEC, &current);
    h.run_steps(4);
    assert_eq!(asked.requests().first().map(|r| r.kind), Some(craft_host::PickKind::Folder), "the system's folder dialog");
    assert_eq!(std::path::PathBuf::from(&h.state().publish.dxf_folder), chosen);
    let v = h.state_mut().export_dxf_from_publish().unwrap();
    assert!(v.files.iter().all(|f| f.path.as_deref().is_some_and(|p| std::path::Path::new(p).starts_with(&chosen))), "{v:?}");
}

/// Opening the demo runs on the background pool: the window says "Opening…" (no project yet) until the read is done,
/// then the demo is open on its first page.
#[test]
fn the_demo_opens_on_the_background_pool() {
    let (tmp, mut h, path) = demo("pool");
    let dir = tmp.path().to_path_buf();
    h.state_mut().close_project();
    h.run_steps(2);
    assert!(file_of(&mut h).is_none(), "closed");
    h.state_mut().open_project_in_background(&path);
    assert_eq!(h.state().files.opening.as_deref(), Some(path.as_str()), "the window says what is opening");
    assert!(file_of(&mut h).is_none(), "not open until the read is done");
    assert!(h.state_mut().wait_opened(std::time::Duration::from_secs(20)), "then it opens");
    h.run_steps(2);
    assert!(h.state().files.opening.is_none());
    assert_eq!(file_of(&mut h), Some(path), "the demo is open");
    assert!(h.state().panel.active.is_some(), "on a page");

    // A file that is no project: nothing opens and a dialog says why.
    h.state_mut().close_project();
    h.run_steps(2);
    let not = dir.join("not a project.ecadproj");
    std::fs::write(&not, b"text").unwrap();
    h.state_mut().open_project_in_background(&not.to_string_lossy());
    assert!(!h.state_mut().wait_opened(std::time::Duration::from_secs(20)));
    assert!(h.state().files.opening.is_none());
    assert!(h.state().notice().is_some(), "the reason is shown");
}

/// Close on the demo goes back to Home.
#[test]
fn closing_the_demo_goes_back_to_home() {
    let (_tmp, mut h, _) = demo("home");
    assert!(!h.state().home_shown(), "the demo is shown");
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::CloseProject);
    h.run_steps(4);
    assert!(file_of(&mut h).is_none(), "closed");
    assert!(h.state().home_shown(), "Home shows");
}

/// New project copying the demo's standard: the new project starts on the demo's standard, not the built-in one.
#[test]
fn a_new_project_copies_the_demos_standard() {
    let (_tmp, mut h, path) = demo("standard");
    ok(&mut h, r#"standard {"new": "Panel shop"}"#);
    h.state_mut().write_rest().unwrap();
    h.run_steps(2);
    h.state_mut().ask_new_project();
    if let Some(d) = h.state_mut().shell.home.new.as_mut() {
        d.name = "copy".into();
        d.folder = String::new();
        d.standard = ecad_app::shell::home::StartStandard::FromProject;
        d.standard_from = path.clone();
    }
    h.state_mut().create_new_project();
    h.run_steps(6);
    let name = doc(&mut h).standard().map(|s| s.header.name.to_string());
    assert_eq!(name.as_deref(), Some("Panel shop"), "the new project's standard is the demo's");
}
