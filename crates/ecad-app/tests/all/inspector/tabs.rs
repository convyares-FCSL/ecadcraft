//! The selection cards on the demo project's contactor coil -K01: Page, Device, Symbol and Checks, the
//! Symbol's placement and texts, the checks about the selection, and the screenshots (written only when
//! `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists).

use crate::common::ById;
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::inspector;
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_model::{RepresentationId, Subject};
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

/// One demo project open at a time: the demo's copies are one project to the store's lock.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn harness(deltas: Option<crate::canvas::mouse::Deltas>) -> (tempfile::TempDir, H, std::sync::MutexGuard<'static, ()>) {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    ecad_app::canvas::register_sheet_faces();
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3-b-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut b = Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(1920.0, 1080.0));
    if let Some(d) = deltas {
        b = b.renderer(crate::canvas::mouse::Collect(d));
    }
    // The whole window, as the app's root `Ui` (the harness keeps an 8 px margin round its own).
    let mut h = b.build_ui_state(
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
    h.run_steps(4);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    crate::pages::project_panel::open_right(h.state_mut());
    h.run_steps(4);
    (tmp, h, guard)
}

/// The demo's -K01 coil (page 2).
pub(crate) fn coil(h: &mut H) -> RepresentationId {
    let d = doc(h);
    let k1 = d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.ends_with("K01"))).map(|(id, _)| *id).expect("-K01");
    d.representations_of(Subject::Device(k1))
        .find(|(_, r)| ecad_electrical::devices::tags::rep_starter(&d, r).is_some_and(|s| s.key == ecad_electrical::symbols::StarterKey::Coil))
        .map(|(id, _)| id)
        .expect("its coil")
}

fn select_coil(h: &mut H) {
    let rep = coil(h);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(5);
}

/// Leave only `card` of the selection cards open, so its sections have the column's room.
pub(crate) fn only(h: &mut H, card: Card) {
    for c in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == card;
    }
    h.run_steps(3);
}

#[test]
fn the_selection_cards_show_the_page_the_device_and_the_symbol() {
    let (_tmp, mut h, _one) = harness(None);
    // Tall enough that one card shows its sections without scrolling.
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    h.run_steps(2);
    select_coil(&mut h);
    let d = h.state().settings.inspector.device.clone().expect("the device's details");
    assert_eq!(d.tag, "-K01");
    // Four cards, top to bottom in the right column; with a device selected the Page card folds to its header.
    let band = |h: &H, c: Card| h.state().shell.slots.map(|s| s.card_heads[c.index()].top()).expect("the card's header");
    let ys = Card::SELECTION.map(|c| band(&h, c));
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "Page, Device, Symbol, Checks: {ys:?}");
    assert!(h.query_by_id("ecad.props.page.number").is_none(), "the Page card is folded while a device is selected");
    // Device: what is true of every symbol of it; no symbol's own controls.
    only(&mut h, Card::Device);
    for id in ["parts", "rating", "panel", "drawn"] {
        assert!(h.query_by_id(&inspector::section_name(id)).is_some(), "{id}");
    }
    assert!(h.query_by_id(&inspector::section_name("placement")).is_none(), "no symbol's own controls");
    // Symbol: its placement, texts, contact table and connection points, in its card (the others closed to make the room).
    only(&mut h, Card::Symbol);
    assert!(h.query_by_id(&inspector::section_name("parts")).is_none(), "the Device card closed");
    for id in ["placement", "texts", "contacts", "points"] {
        let top = h.query_by_id(&inspector::section_name(id)).map(|n| n.rect().top());
        assert!(top.is_some_and(|y| y > band(&h, Card::Symbol)), "{id} is the symbol's: {top:?}");
    }
    only(&mut h, Card::Device);
    // Connection points: A1 and A2, on this symbol. The contacts' points are on other symbols.
    assert_eq!(d.points.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["A1", "A2"]);
    assert!(d.connection_points.len() > d.on_symbol.len(), "{:?}", d.connection_points);
    // A folded section shows only its summary: Parts folded hides its fields.
    let number = "ecad.props.device.manufacturer_part_no";
    assert!(h.query_by_id(number).is_some());
    h.get_by_id(&inspector::section_name("parts")).click();
    h.run_steps(3);
    assert!(h.query_by_id(number).is_none(), "folded");
    h.get_by_id(&inspector::section_name("parts")).click();
    h.run_steps(3);
    assert!(h.query_by_id(number).is_some(), "open again");
    // Reopening Parts folded the others (Auto-collapse); opening Symbols folds Parts again. The tag and the
    // description are in view whichever is open.
    assert!(h.query_by_id(&format!("{}.0", inspector::DRAWN_ROW)).is_none(), "Symbols folded when Parts opened");
    h.get_by_id(&inspector::section_name("drawn")).click();
    h.run_steps(3);
    assert!(h.query_by_id(number).is_none(), "Parts folded when Symbols opened");
    assert!(h.query_by_id("ecad.props.device.description").is_some(), "always in view");
    // A row of Symbols goes to that symbol (a contact on another page: the page turns first).
    let contact = d.drawn.iter().position(|r| !r.this && r.rep.is_some() && !r.pins.is_empty()).expect("a drawn contact");
    h.get_by_id(&format!("{}.{contact}", inspector::DRAWN_ROW)).click();
    h.run_steps(8);
    let now = h.state().settings.inspector.device.clone().expect("still a device");
    assert_eq!(now.rep, d.drawn[contact].rep, "the contact is selected");
}

/// Nothing selected: the Page card opens, and the Device and Symbol cards each say so in one line.
#[test]
fn with_nothing_selected_each_level_says_so() {
    let (_tmp, mut h, _one) = harness(None);
    select_coil(&mut h);
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(6);
    assert!(h.query_by_id("ecad.props.page.number").is_some(), "the page's own fields");
    assert!(h.query_by_label("No device selected").is_some() && h.query_by_label("No symbol selected").is_some());
}

#[test]
fn the_symbol_reads_the_placement_and_sets_the_texts_and_contact_table() {
    let (_tmp, mut h, _one) = harness(None);
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    h.run_steps(2);
    select_coil(&mut h);
    // Only the Symbol card open: the symbol's controls in view.
    only(&mut h, Card::Symbol);
    h.run_steps(3);
    // Rotation is read from the drawing (not set here).
    let rot_name = format!("{}.0\u{b0}", inspector::ROTATION);
    let rot = h.get_by_id(&rot_name);
    let n = rot.accesskit_node();
    assert!(
        n.is_disabled() && (n.is_selected() == Some(true) || n.toggled() == Some(egui::accesskit::Toggled::True)),
        "0° read from the drawing: {:?} {:?} {:?}",
        n.is_disabled(),
        n.is_selected(),
        n.toggled()
    );
    // Texts: the tag's shown box, its position box (one control, naming where it is) and its size list.
    assert!(h.query_by_id("ecad.inspector.text.tag.show").is_some());
    assert!(h.query_by_id("ecad.inspector.style.text.tag.style").is_some());
    let position = h.get_by_id(&format!("{}.0", inspector::POSITION)).accesskit_node().value().unwrap_or_default();
    assert!(!position.is_empty(), "the tag's position box names where it is");
    // The tag's shown box hides the tag on this symbol (one `setdefault`), Reset brings it back.
    h.get_by_id("ecad.inspector.text.tag.show").click();
    h.run_steps(4);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().unwrap();
    assert_eq!(row.value, "Hidden");
    h.get_by_id("ecad.inspector.reset.text.tag.show").click();
    h.run_steps(4);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().unwrap();
    assert_ne!(row.value, "Hidden");
    // Every other text of the symbol has a tick, and the tag its form; a coil has no place of a coil to show.
    for kind in ["description", "manufacturer", "manufacturer_part_no", "device_location", "function", "point_label"] {
        assert!(h.query_by_id(&format!("ecad.inspector.text.{kind}.show")).is_some(), "{kind}");
    }
    assert!(h.query_by_id("ecad.inspector.text.reference.show").is_none());
    h.get_by_id("ecad.inspector.text.tag.form.full tag").click();
    h.run_steps(4);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.form").cloned().unwrap();
    assert_eq!((row.value.as_ref(), row.from), ("Full tag", ecad_model::registry::Source::Symbol));
    // The contact table under the coil: Right sets it on the device.
    h.get_by_id(&format!("{}.right", ecad_app::inspector::CONTACT_TABLE)).click();
    h.run_steps(4);
    let k1 = h.state().settings.inspector.device.as_ref().and_then(|d| d.component).unwrap();
    assert_eq!(
        ecad_electrical::references::devices::parse::placement_of(&doc(&mut h), k1),
        (ecad_electrical::references::devices::parse::Placement::Right, true)
    );
}

/// Properties shows only the checks about what is selected, each once; the project's checks are the Checks
/// screen, where a check's go-to shows it.
#[test]
fn the_selection_shows_its_own_checks_and_the_checks_screen_shows_every_one() {
    let (_tmp, mut h, _one) = harness(None);
    select_coil(&mut h);
    let rows = h.state().panel.checks.rows().to_vec();
    let k1 = h.state().settings.inspector.device.as_ref().and_then(|d| d.component).unwrap();
    let mine = |r: &&ecad_app::checks::panel::Row| matches!(r.check.object, ecad_electrical::checks::Object::Device(x) if x == k1);
    let other =
        rows.iter().find(|r| !mine(r) && !matches!(r.check.object, ecad_electrical::checks::Object::ConnectionPoint(_))).expect("another check");
    for r in rows.iter().filter(mine) {
        let label = ecad_app::checks::panel::row_label(r);
        assert_eq!(h.query_all_by_label(&label).count(), 1, "{label}: once, under Device");
    }
    assert!(h.query_by_label(&ecad_app::checks::panel::row_label(other)).is_none(), "another object's check is not here");
    // The Checks screen: every check, a row each.
    h.state_mut().show_checks();
    h.run_steps(6);
    assert!(h.state().checks_shown());
    let other = other.clone();
    crate::checks::notes::open_notes_of(&mut h, &other);
    assert!(h.query_all_by_label(&ecad_app::checks::panel::row_label(&other)).next().is_some(), "the screen lists it");
}

/// Board 1.05 (now the Properties card) at 1920 × 1080 for the side-by-side; nothing is asserted about the
/// pictures.
#[test]
fn screenshots_of_the_properties_card() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_tmp, mut h, _one) = harness(Some(deltas.clone()));
    select_coil(&mut h);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    h.state_mut().open_inspector();
    h.run_steps(6);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-B-1.05-ours.png"));
    // 1.11: placing a contactor coil.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.state_mut().open_inspector();
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Coil)).unwrap();
    h.run_steps(4);
    h.event(egui::Event::PointerMoved(egui::pos2(1100.0, 420.0)));
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-B-1.11-ours.png"));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    // Nothing selected: the page.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.state_mut().open_inspector();
    h.run_steps(6);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-B-nothing-selected-ours.png"));
}

/// While Place Symbol runs, Device describes the device about to be placed: its next
/// tag in the header, its symbol, and what the click changes. Placing it ends that.
#[test]
fn placing_a_coil_shows_the_device_about_to_be_placed() {
    let (_tmp, mut h, _one) = harness(None);
    h.state_mut().open_inspector();
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Coil)).unwrap();
    h.run_steps(4);
    assert_eq!(h.state().placing_step(), ecad_app::shell::placing::Step::Point);
    let sub = h.query_by_id(inspector::HEAD_SUB).is_some();
    assert!(sub, "the symbol and 'not placed yet'");
    assert!(h.query_by_id(inspector::CHANGES).is_some(), "what this click changes");
    assert!(h.query_by_id("ecad.inspector.placing.tag").is_some());
    // Esc ends the tool: the inspector goes back to the selection.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_id(inspector::CHANGES).is_none());
}

/// While an old revision is shown read-only, a check's fix would write the live
/// project behind it, so the fix buttons are off (the guard the drawer's list had).
#[test]
fn check_fixes_are_off_while_an_old_revision_is_shown() {
    let (_tmp, mut h, _one) = harness(None);
    h.state_mut().show_checks();
    h.run_steps(4);
    let rows = h.state().panel.checks.rows().to_vec();
    let (fixable, which) = rows.iter().find_map(|r| r.check.fix.map(|f| (f, r.check.which()))).expect("the demo has a check with a fix");
    // The screen's table, filtered to that check's object (it draws the rows in view).
    h.state_mut().panel.checks.table.query = which;
    h.run_steps(3);
    let name = ecad_app::checks::list::fix_names(fixable).first().cloned().unwrap();
    assert!(!h.get_all_by_label(&name).next().unwrap().accesskit_node().is_disabled(), "live: the fix runs");
    h.state_mut().panel.revision = Some("Rev A, 2026-11-14: read-only".into());
    h.run_steps(3);
    // The screen hides a fix it cannot run; any still shown is off.
    assert!(h.query_all_by_label(&name).all(|n| n.accesskit_node().is_disabled()), "a revision is shown: no fix runs");
}

/// Every text the Device tab draws stays inside the inspector: check lines wrap, buttons go to a
/// next line, and the section summaries are cut short with `…`. Nothing runs past its right edge.
#[test]
fn the_device_tab_keeps_every_text_inside_the_inspector() {
    let (_tmp, mut h, _one) = harness(None);
    // The demo's -K01: its own checks name pages (`2/E1`), and its rows are right-aligned.
    select_coil(&mut h);
    let right = h.state().shell.slots.expect("laid out").right;
    assert!(right.width() > 0.0, "the inspector is open");
    let mut past = Vec::new();
    for c in &h.output().shapes {
        if !right.contains(c.clip_rect.center()) {
            continue;
        }
        let mut stack = vec![&c.shape];
        while let Some(s) = stack.pop() {
            match s {
                egui::Shape::Vec(v) => stack.extend(v.iter()),
                // Cut by the panel's own clip (not by a box of its own, as a text entry scrolls).
                egui::Shape::Text(t) if t.visual_bounding_rect().right() > c.clip_rect.right() + 0.5 && c.clip_rect.width() > right.width() * 0.8 => {
                    past.push(format!("{} (clip {:?})", t.galley.job.text, c.clip_rect))
                }
                _ => {}
            }
        }
    }
    assert!(past.is_empty(), "texts running past the inspector's right edge: {past:?}");
}

/// The Location box's chevron opens the project's locations with a search: typing narrows them and a
/// click sets the device's location.
#[test]
fn the_location_drop_down_searches_and_sets_the_location() {
    use ecad_electrical::locations::designations::{self, Aspect};
    let (_tmp, mut h, _one) = harness(None);
    let d = doc(&mut h);
    let k1 = d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.ends_with("K01"))).map(|(id, _)| *id).expect("-K01");
    let now = ecad_electrical::locations::resolve(&d, k1).value;
    let other = designations::entries(&d, Aspect::Location).into_iter().map(|e| e.tag).find(|c| Some(c) != now.as_ref()).expect("another location");
    select_coil(&mut h);
    let field = h.get_by_id("ecad.props.device.location").rect();
    let chevron = h
        .query_all_by_label("Choose")
        .min_by(|a, b| (a.rect().center().y - field.center().y).abs().total_cmp(&(b.rect().center().y - field.center().y).abs()))
        .expect("the Location chevron");
    chevron.click();
    h.run_steps(3);
    h.get_by_id("ecad.props.device.location.find").type_text(&other);
    h.run_steps(3);
    h.get_by_label(&other).click();
    h.run_steps(5);
    assert_eq!(ecad_electrical::locations::resolve(&doc(&mut h), k1).value, Some(other));
}

/// Inside a card, opening a section folds the other unpinned sections; a pinned one stays open.
#[test]
fn opening_a_section_folds_the_others_unless_pinned() {
    let (_tmp, mut h, _one) = harness(None);
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    h.run_steps(2);
    select_coil(&mut h);
    only(&mut h, Card::Device);
    let open = |h: &H| h.query_by_id("ecad.props.device.manufacturer_part_no").is_some();
    assert!(open(&h), "Parts is open");
    // On the panel starts folded: opening it folds Parts.
    h.get_by_id(&inspector::section_name("panel")).click();
    h.run_steps(3);
    assert!(!open(&h), "Parts folded");
    // Parts opened again and pinned: opening On the panel leaves it open.
    h.get_by_id(&inspector::section_name("parts")).click();
    h.run_steps(3);
    h.get_by_id(&format!("{}.pin", inspector::section_name("parts"))).click();
    h.run_steps(2);
    h.get_by_id(&inspector::section_name("panel")).click();
    h.run_steps(3);
    h.get_by_id(&inspector::section_name("panel")).click();
    h.run_steps(3);
    assert!(open(&h), "pinned: stays open");
}

/// The handles of `rep`'s contact table on its page.
fn table_handles(h: &mut H, rep: RepresentationId) -> Vec<ecad_canvas::doc::Handle> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let page = p.ledger.document().representations()[&rep].page;
        (0u32..).map_while(|i| p.pages[&page].map.reference(rep, i)).collect::<Vec<_>>()
    })
    .unwrap()
}

#[test]
fn the_contact_table_selected_shows_its_own_settings_in_the_symbol_card() {
    let (_tmp, mut h, _one) = harness(None);
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    h.run_steps(2);
    select_coil(&mut h);
    only(&mut h, Card::Symbol);
    let rep = coil(&mut h);
    let parts = table_handles(&mut h, rep);
    assert!(parts.len() > 2, "-K01 draws a table");
    h.state_mut().cad.session.set_selection(parts);
    h.run_steps(5);
    assert!(h.state().settings.inspector.table, "the selection is the table");
    // Its own settings, not the coil's placement or texts.
    assert!(h.query_by_id("ecad.inspector.table.offset_x").is_some() && h.query_by_id("ecad.inspector.table.offset_y").is_some());
    assert!(h.query_by_id("ecad.inspector.text.tag.show").is_none(), "no symbol texts for a table");
    // Hidden descriptions, set on the device.
    h.get_by_id("ecad.inspector.table.descriptions.hidden").click();
    h.run_steps(4);
    let k1 = h.state().settings.inspector.device.as_ref().and_then(|d| d.component).unwrap();
    assert!(!ecad_electrical::references::devices::parse::descriptions_shown(&doc(&mut h), k1));
}

/// Pictures of the ticks in Symbol properties, Page properties and Settings, in the folder `ECAD_TICKS_SHOTS` names.
#[test]
#[ignore = "run by hand with ECAD_TICKS_SHOTS set: writes pictures"]
fn child_pictures_of_the_ticks() {
    let Some(out) = std::env::var_os("ECAD_TICKS_SHOTS").map(std::path::PathBuf::from) else { return };
    let deltas = crate::canvas::mouse::Deltas::default();
    let (_tmp, mut h, _one) = harness(Some(deltas.clone()));
    h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(vec2(w, tall));
        let take = |h: &mut H, name: &str| {
            h.run_steps(6);
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(format!("ticks-{name}-{w}x{tall}.png")));
        };
        select_coil(&mut h);
        only(&mut h, Card::Symbol);
        crate::reports::part_lines::run(&mut h, "fieldrule", serde_json::json!({"field": "device.user_1", "name": "Panel row"}));
        take(&mut h, "symbol");
        // A contact with its coil elsewhere, and the symbol with the most connection points, its table open and folded.
        let d = doc(&mut h);
        let k1 = d.components_tagged("-K01")[0];
        let coil = coil(&mut h);
        let placed = || d.representations().iter().filter(|(_, r)| d.pages().contains_key(&r.page) && r.form.footprint().is_none());
        let labels = |r: &ecad_model::Representation| {
            r.connection_points.keys().filter_map(|t| d.connection_points().get(t)?.label.as_ref()).collect::<std::collections::BTreeSet<_>>().len()
        };
        let many = placed().max_by_key(|(_, r)| labels(r)).map(|(id, _)| *id).expect("a symbol");
        let contact = placed().find(|(id, r)| r.subject == Subject::Device(k1) && **id != coil && !r.connection_points.is_empty());
        let contact = contact.map(|(id, _)| *id).expect("a contact");
        let g1 = d.components_tagged("-G01")[0];
        let supply = placed().find(|(_, r)| r.subject == Subject::Device(g1)).map(|(id, _)| *id).expect("a supply");
        let shots = [
            (coil, "coil-points", false),
            (contact, "contact", false),
            (supply, "supply", false),
            (many, "many", false),
            (many, "many-folded", true),
        ];
        for (rep, name, folded) in shots {
            h.state_mut().goto_symbols(&[rep]).unwrap();
            h.run_steps(4);
            only(&mut h, Card::Symbol);
            for (id, folds) in [("placement", true), ("contacts", true), ("texts", name != "contact"), ("points", folded)] {
                h.state_mut().settings.inspector.folded.set_folded(id, false, folds);
            }
            take(&mut h, name);
        }
        h.state_mut().cad.session.set_selection(Vec::new());
        h.state_mut().settings.inspector.folded = Default::default();
        h.run_steps(4);
        only(&mut h, Card::Page);
        h.get_by_id(&ecad_app::inspector::section_name("page-texts")).click();
        take(&mut h, "page");
        h.state_mut().settings.inspector.folded = Default::default();
        for (section, name) in [(ecad_app::settings::Section::TextStyles, "settings"), (ecad_app::settings::Section::References, "contacts")] {
            crate::pages::project_panel::project_settings(&mut h, section);
            take(&mut h, name);
            h.state_mut().close_settings();
            h.run_steps(2);
        }
    }
}
