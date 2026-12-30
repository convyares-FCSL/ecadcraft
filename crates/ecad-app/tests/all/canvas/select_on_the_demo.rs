//! Selecting on the demo project, as the review did: after Fit (which keeps the sheet clear of the open Browser card),
//! one click on a symbol selects that one symbol, and Properties shows its one device; hiding a tag keeps its device
//! selected, and a tag dragged by its grip lands at an anchor.

use crate::canvas::mouse::{doc, screen};
use crate::common::ById;
use eframe::egui::{self, Modifiers};

#[test]
fn one_click_on_a_symbol_selects_one_object() {
    let tmp = tempfile::Builder::new().prefix("ecad-select-demo-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut ecad_app::shell::app::App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            crate::pages::project_panel::new_app(),
        );
    h.run_steps(5);
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let (coil, r) = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Head))
        .map(|(id, r)| (id, r.clone()))
        .unwrap();
    h.state_mut().show_page(r.page).unwrap();
    h.run_steps(3);
    h.run_steps(5);
    h.state_mut().fit_sheet();
    h.run_steps(5);
    // On the coil's body: halfway between its connection points (its point labels sit by the points).
    let pts: Vec<ecad_model::Pt> = ecad_model::connectivity::derive::connection_point_positions(&d, r.page)
        .into_iter()
        .filter(|(_, rep, _)| *rep == coil)
        .map(|(_, _, at)| at)
        .collect();
    assert_eq!(pts.len(), 2, "A1 and A2");
    let mid = ecad_model::Pt::new(pts[0].x + (pts[1].x - pts[0].x) * 0.5, pts[0].y + (pts[1].y - pts[0].y) * 0.5);
    let at = screen(&h, mid.x, mid.y);
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(1);
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    h.run_steps(3);
    let picked = h.state().cad.session.selection().len();
    assert_eq!(picked, 1, "one object selected");
    let shown = h.state().settings.inspector.device.as_ref().and_then(|x| x.component);
    assert_eq!(shown, Some(k01), "Properties shows -K01");
}

/// The demo opened at 1920 × 1080, on -K01's power contacts (page 2), fitted: its folder (removed when dropped), the harness and the contacts'
/// representation.
fn on_k01_contacts(tag: &str) -> (tempfile::TempDir, egui_kittest::Harness<'static, ecad_app::shell::app::App>, ecad_model::RepresentationId) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-select-demo-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut ecad_app::shell::app::App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            crate::pages::project_panel::new_app(),
        );
    h.run_steps(5);
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let (rep, r) = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Contact))
        .map(|(id, r)| (id, r.clone()))
        .expect("-K01's power contacts");
    h.state_mut().show_page(r.page).unwrap();
    h.run_steps(5);
    h.state_mut().fit_sheet();
    h.run_steps(5);
    (tmp, h, rep)
}

/// -K01's tag on the sheet: its grip (where the text is anchored) and its height.
fn k01_tag(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>) -> (ecad_model::Pt, f64) {
    let model = &h.state().cad.session.doc().unwrap().model;
    model
        .iter()
        .find_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) if e.common.layer == ecad_electrical::devices::TAG_LAYER && t.value.ends_with("K01") => {
                let at = t.align_pt.unwrap_or(t.insert);
                Some((ecad_model::Pt::new(at.x, at.y), t.height))
            }
            _ => None,
        })
        .expect("-K01's tag is drawn")
}

/// The box of the texts of symbol `rep` that move as one: its tag and the lines under it.
fn block_of(
    h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, rep: ecad_model::RepresentationId,
) -> (ecad_model::Pt, ecad_model::Pt) {
    use ecad_electrical::pages::printed_texts::{Of, on_page};
    let d = doc(h);
    let lines = on_page(&d, d.representations()[&rep].page, &ecad_engine::styles::draw::LOOK).into_iter();
    lines
        .filter(|t| matches!(t.of, Of::Symbol(r, of) if r == rep && of.in_tag_block()))
        .map(|t| t.bx)
        .reduce(|a, b| (ecad_model::Pt::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)), ecad_model::Pt::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y))))
        .expect("the symbol's texts are drawn")
}

/// The tag of symbol `rep` on the page shown: its grip (where the text is anchored), its height, and the centre of the block that
/// moves with it.
pub(crate) fn tag_of(
    h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, rep: ecad_model::RepresentationId,
) -> (ecad_model::Pt, f64, ecad_model::Pt) {
    let block = block_of(h, rep);
    let t = h.state_mut();
    let uid = t.cad.session.state().unwrap().uid;
    let p = t.project().unwrap().clone();
    let mine: Vec<ecad_canvas::doc::Handle> = p
        .read(&mut t.cad.session, |p, _| {
            p.page_of(uid)
                .and_then(|pg| p.pages.get(&pg))
                .map(|v| {
                    v.map
                        .tag_text_handles()
                        .filter(|h| v.map.tag_text_of(*h).is_some_and(|(r, of)| r == rep && of == ecad_electrical::devices::texts::TextOf::Tag))
                        .collect()
                })
                .unwrap_or_default()
        })
        .unwrap();
    let (lo, hi) = block;
    let block = ecad_model::Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let d = t.cad.session.doc().unwrap();
    d.model
        .iter()
        .find_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(x) if mine.contains(&e.handle) => {
                let at = x.align_pt.unwrap_or(x.insert);
                Some((ecad_model::Pt::new(at.x, at.y), x.height, block))
            }
            _ => None,
        })
        .expect("the symbol's tag is drawn")
}

/// Hiding -K01's tag in the Layout tab keeps -K01 selected: Properties still shows it.
#[test]
fn hiding_a_tag_keeps_its_device_selected() {
    let (_tmp, mut h, rep) = on_k01_contacts("hide");
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(5);
    // The other cards closed: the Symbol card's texts in view.
    for c in [ecad_app::shell::cards::Card::Page, ecad_app::shell::cards::Card::Device, ecad_app::shell::cards::Card::Checks] {
        h.state_mut().close_card(c);
    }
    h.run_steps(3);
    let k01 = h.state().settings.inspector.device.as_ref().and_then(|x| x.component);
    assert!(k01.is_some(), "Properties shows -K01");
    h.get_by_id("ecad.inspector.text.tag.show").click();
    h.run_steps(5);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().unwrap();
    assert_eq!(row.value, "Hidden", "the tag is hidden on this symbol");
    assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), k01, "-K01 stays selected");
    assert!(!h.state().cad.session.selection().is_empty(), "the selection is kept");
}

/// -K01's tag picked and dragged by its grip to the other side of the contacts lands at the anchor there: one
/// change, and the tag is drawn where it was dropped.
#[test]
fn dragging_k01s_tag_by_its_grip_moves_it_to_an_anchor() {
    let (_tmp, mut h, _) = on_k01_contacts("drag");
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    let tag_row = |h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>| {
        h.state().settings.inspector.texts.as_ref().and_then(|t| t.rows.first().cloned()).expect("the Texts section")
    };
    let stored = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, rep: ecad_model::RepresentationId| {
        doc(h).representations()[&rep].texts.tag.as_ref().and_then(|t| t.place)
    };
    let (grip, height) = k01_tag(&h);
    let before = crate::canvas::mouse::head(&mut h);
    // Pick the tag (a click on its text), then drag its grip well to the left: it is placed there, freely.
    let on_text = screen(&h, grip.x - height, grip.y + height / 2.0);
    crate::common::click(&mut h, on_text);
    assert!(!h.state().cad.session.selection().is_empty(), "the click picks the tag");
    let (from, to) = (screen(&h, grip.x, grip.y), screen(&h, grip.x - 40.0, grip.y));
    crate::common::drag(&mut h, from, to);
    h.run_steps(5);
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one change: the tag's place");
    let label = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|x| x.label.to_string())).unwrap().unwrap_or_default()
    };
    assert_eq!(label, "Move text: -K01", "History names the step for what it did");
    let (moved, height) = k01_tag(&h);
    assert!(moved.x < grip.x - 10.0, "the tag is drawn on the left now: {moved:?} from {grip:?}");
    let rep = h.state().settings.inspector.texts.as_ref().map(|t| t.rep).expect("the dragged tag's symbol");
    assert!(matches!(stored(&mut h, rep), Some(ecad_model::Place::At { .. })), "{:?}", stored(&mut h, rep));
    assert!(tag_row(&h).free && tag_row(&h).anchor.is_none(), "a tag placed freely reads no anchor: {:?}", tag_row(&h));
    // The symbol is selected after the drag, not the tag alone: Show Tag goes off and on again in the Symbol level.
    let symbol = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| ecad_engine::reports::device_list::symbol_target(p, rep).map(|(_, _, h)| h)).unwrap().unwrap()
    };
    assert_eq!(h.state().cad.session.selection(), symbol, "-K01's symbol is selected after the drag");
    assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), Some(k01));
    h.state_mut().open_inspector();
    h.run_steps(5);
    // The other cards closed: the Symbol card's texts in view.
    for c in [ecad_app::shell::cards::Card::Page, ecad_app::shell::cards::Card::Device, ecad_app::shell::cards::Card::Checks] {
        h.state_mut().close_card(c);
    }
    h.run_steps(3);
    for shown in [false, true] {
        h.get_by_id("ecad.inspector.text.tag.show").click();
        h.run_steps(5);
        assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), Some(k01), "-K01 stays selected");
        let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().expect("Show Tag");
        assert_eq!(row.value != "Hidden", shown, "Show Tag is {shown}: {}", row.value);
    }
    // At N, dragged to where NE puts it: it lands on NE, and its position reads NE.
    let place = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, a: &str| {
        crate::canvas::mouse::ok(h, &format!(r#"textplace {{"representation":"{}","anchor":"{a}"}}"#, rep.hex()));
        h.run_steps(5);
        tag_of(h, rep)
    };
    let (_, _, ne) = place(&mut h, "ne");
    let (grip, height_n, n) = place(&mut h, "n");
    assert_eq!(tag_row(&h).anchor, Some(ecad_model::Compass8::N));
    let _ = height;
    let on_text = screen(&h, grip.x, grip.y - height_n / 2.0);
    crate::common::click(&mut h, on_text);
    let (from, to) = (screen(&h, grip.x, grip.y), screen(&h, grip.x + (ne.x - n.x), grip.y + (ne.y - n.y)));
    crate::common::drag(&mut h, from, to);
    h.run_steps(5);
    assert_eq!(stored(&mut h, rep), Some(ecad_model::Place::Anchor(ecad_model::Compass8::Ne)), "dropped by NE");
    assert_eq!(tag_row(&h).anchor, Some(ecad_model::Compass8::Ne), "its position reads NE");
}

/// The wheel's Hide on -K01's picked tag hides it, and -K01's symbol is selected after it: Properties still
/// shows -K01.
#[test]
fn the_wheels_hide_on_a_tag_keeps_its_device_selected() {
    let (_tmp, mut h, _rep) = on_k01_contacts("wheel-hide");
    let (grip, height) = k01_tag(&h);
    let on_text = screen(&h, grip.x - height, grip.y + height / 2.0);
    crate::common::click(&mut h, on_text);
    let target = h.state_mut().target_from_selection().expect("the picked tag");
    let a = ecad_app::commands::actions::find("text.hide").expect("the wheel's Hide");
    h.state_mut().run_action(a, Some(&target), None).unwrap();
    h.run_steps(5);
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), Some(k01), "-K01 stays selected");
}

/// -K01's power contacts on the demo: the reference to its coil ("3/C1") sits clear of every connection point, so
/// it never covers a point's ring or the wire leaving it.
#[test]
fn the_contacts_reference_to_its_coil_is_clear_of_the_connection_points() {
    /// The least room between the reference and a connection point, mm.
    const CLEAR: f64 = 1.5;
    let (_tmp, mut h, rep) = on_k01_contacts("ref");
    let document = doc(&mut h);
    let page = document.representations()[&rep].page;
    let points: Vec<(f64, f64)> =
        ecad_model::connectivity::derive::connection_point_positions(&document, page).into_iter().map(|(_, _, p)| (p.x, p.y)).collect();
    assert!(!points.is_empty(), "the connection points are on the page");
    // The place of the coil, as it prints beside a contact.
    let places: std::collections::BTreeSet<String> =
        ecad_electrical::pages::printed_texts::on_page(&document, page, &ecad_engine::styles::draw::LOOK)
            .into_iter()
            .filter(|t| matches!(t.of, ecad_electrical::pages::printed_texts::Of::Part(r, _) if r == rep) && t.text.contains('/'))
            .map(|t| t.text)
            .collect();
    let d = h.state().cad.session.doc().unwrap();
    let refs: Vec<(String, ecad_canvas::doc::Entity)> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) if places.contains(&t.value) => Some((t.value.clone(), (**e).clone())),
            _ => None,
        })
        .collect();
    assert!(!refs.is_empty(), "-K01's contacts show the reference to their coil");
    for (r, re) in &refs {
        let a = ecad_canvas::doc::entity_bounds(d, re, 4);
        for (x, y) in &points {
            let apart = a.max.x + CLEAR <= *x || *x + CLEAR <= a.min.x || a.max.y + CLEAR <= *y || *y + CLEAR <= a.min.y;
            assert!(apart, "{r} {a:?} is on the connection point at ({x}, {y})");
        }
    }
}

/// -X02's tag on the demo sits clear of the edge of its location box (+JB1): wholly inside it or wholly outside.
#[test]
fn a_terminal_strips_tag_is_clear_of_its_location_box_edge() {
    const CLEAR: f64 = 0.5;
    let (_tmp, mut h, _rep) = on_k01_contacts("jb1");
    let document = doc(&mut h);
    let x02 = document.components_tagged("-X02")[0];
    let page = document.representations_of(ecad_model::Subject::Device(x02)).map(|(_, r)| r.page).next().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(5);
    let d = h.state().cad.session.doc().unwrap();
    let union = |a: ecad_canvas::doc::Entity, acc: Option<(f64, f64, f64, f64)>| {
        let b = ecad_canvas::doc::entity_bounds(d, &a, 4);
        let (x0, y0, x1, y1) = acc.unwrap_or((b.min.x, b.min.y, b.max.x, b.max.y));
        Some((x0.min(b.min.x), y0.min(b.min.y), x1.max(b.max.x), y1.max(b.max.y)))
    };
    let boxed = d
        .model
        .iter()
        .filter(|e| e.common.layer == ecad_electrical::locations::LAYER && !matches!(e.kind, ecad_canvas::doc::EntityKind::Text(_)))
        .fold(None, |acc, e| union((**e).clone(), acc))
        .expect("+JB1's box is drawn");
    let tag = d
        .model
        .iter()
        .find(|e| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if e.common.layer == ecad_electrical::devices::TAG_LAYER && t.value.ends_with("X02")))
        .map(|e| ecad_canvas::doc::entity_bounds(d, e, 4))
        .expect("-X02's tag is drawn");
    let (x0, y0, x1, y1) = boxed;
    let inside = tag.min.x >= x0 + CLEAR && tag.max.x <= x1 - CLEAR && tag.min.y >= y0 + CLEAR && tag.max.y <= y1 - CLEAR;
    let outside = tag.max.x <= x0 - CLEAR || tag.min.x >= x1 + CLEAR || tag.max.y <= y0 - CLEAR || tag.min.y >= y1 + CLEAR;
    assert!(inside || outside, "-X02's tag {tag:?} is on +JB1's edge {boxed:?}");
}

/// On the demo, as a hand does it: -K01's coil selected by a click on its body, then its tag's grip pressed and dragged to
/// the right of the symbol in one go. The tag lands on the east side, the Texts position reads it, and it keeps it
/// after Show Tag off and on.
#[test]
fn a_tag_dragged_by_its_grip_from_its_selected_symbol_reads_where_it_landed() {
    let tmp = tempfile::Builder::new().prefix("ecad-select-demo-grip-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = egui_kittest::Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut ecad_app::shell::app::App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            crate::pages::project_panel::new_app(),
        );
    h.run_steps(5);
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let (coil, r) = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Head))
        .map(|(id, r)| (id, r.clone()))
        .unwrap();
    h.state_mut().show_page(r.page).unwrap();
    h.run_steps(5);
    h.state_mut().fit_sheet();
    h.run_steps(5);
    // A click on the coil's body selects it.
    let pts: Vec<ecad_model::Pt> = ecad_model::connectivity::derive::connection_point_positions(&d, r.page)
        .into_iter()
        .filter(|(_, rep, _)| *rep == coil)
        .map(|(_, _, at)| at)
        .collect();
    let body = ecad_model::Pt::new((pts[0].x + pts[1].x) / 2.0, (pts[0].y + pts[1].y) / 2.0);
    let at = screen(&h, body.x, body.y);
    crate::common::click(&mut h, at);
    h.run_steps(3);
    assert_eq!(h.state().settings.inspector.device.as_ref().and_then(|x| x.component), Some(k01), "the click selects -K01");
    let on_coil = ecad_model::connectivity::derive::connection_point_positions(&d, r.page).into_iter().find(|(_, rep, _)| *rep == coil).unwrap().0;
    let (lo, hi) = ecad_electrical::wires::placing::body_of(&d, r.page, on_coil).unwrap();
    let _ = lo;
    // Press the tag's grip and drag it to the right of the symbol.
    let (grip, _, centre) = tag_of(&mut h, coil);
    let before = crate::canvas::mouse::head(&mut h);
    let block = block_of(&mut h, coil);
    let half = (block.1.x - block.0.x) / 2.0;
    let (from, to) = (screen(&h, grip.x, grip.y), screen(&h, grip.x + (hi.x + 1.5 + half - centre.x), grip.y + ((lo.y + hi.y) / 2.0 - centre.y)));
    crate::common::drag(&mut h, from, to);
    h.run_steps(5);
    let stored = doc(&mut h).representations()[&coil].texts.tag.as_ref().and_then(|t| t.place);
    let (_, _, now) = tag_of(&mut h, coil);
    let row = |h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>| {
        h.state().settings.inspector.texts.as_ref().and_then(|t| t.rows.first().cloned())
    };
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "the first press-and-drag moves the tag");
    assert_eq!(stored, Some(ecad_model::Place::Anchor(ecad_model::Compass8::E)), "it lands on the east side");
    assert!(now.x > hi.x, "it is drawn right of the symbol: {now:?}");
    assert_eq!(row(&h).map(|r| r.anchor), Some(Some(ecad_model::Compass8::E)), "its position reads E");
    // Show Tag off and on again keeps the side it is on.
    h.state_mut().open_inspector();
    h.run_steps(5);
    // The other cards closed: the Symbol card's texts in view.
    for c in [ecad_app::shell::cards::Card::Page, ecad_app::shell::cards::Card::Device, ecad_app::shell::cards::Card::Checks] {
        h.state_mut().close_card(c);
    }
    h.run_steps(3);
    for _ in 0..2 {
        h.get_by_id("ecad.inspector.text.tag.show").click();
        h.run_steps(5);
    }
    let stored = doc(&mut h).representations()[&coil].texts.tag.as_ref().map(|t| (t.place, t.shown));
    assert_eq!(stored, Some((Some(ecad_model::Place::Anchor(ecad_model::Compass8::E)), true)), "shown again, still at E");
    assert_eq!(row(&h).map(|r| r.anchor), Some(Some(ecad_model::Compass8::E)), "and its position still reads E");
}
