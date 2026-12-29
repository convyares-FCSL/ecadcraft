//! Headless in the app: the demo's locations in Properties, its
//! location box and the prefix, the Checks fix, the Reports window with Export, generated pages
//! and Print Book. Screenshots are written when `ECAD_TESTER_SHOTS` names a folder and a wgpu
//! adapter exists (with the printed demo); they are never
//! committed.

use ecad_electrical::reports::kept::WireColumn;
use std::path::PathBuf;
use std::sync::Arc;

use ecad_app::pages::project_panel;
use ecad_electrical::checks::Kind;
use ecad_model::PageId;
use egui_kittest::Harness;

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};
use crate::checks::ui::demo_file;

type H = Harness<'static, ecad_app::shell::app::App>;

fn out() -> Option<PathBuf> {
    let dir = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from)?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn save(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = out()
        && shot(h, deltas, &dir.join(name)).is_none()
    {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn page(h: &mut H, n: usize) -> PageId {
    doc(h).page_order()[n]
}

fn show(h: &mut H, p: PageId) {
    h.state_mut().show_page(p).unwrap();
    h.run_steps(2);
    ok(h, "zoom e");
    h.run_steps(3);
}

fn view(h: &mut H, x0: f64, y0: f64, x1: f64, y1: f64) {
    let height = (y1 - y0).max((x1 - x0) * 800.0 / 520.0);
    let per_px = height / 800.0;
    if let Ok(st) = h.state_mut().cad.session.state_mut() {
        let centre = ecad_canvas::geom::Vec2::new((x0 + x1) / 2.0 - 70.0 * per_px, (y0 + y1) / 2.0);
        let _ = st.set_view(ecad_canvas::View { center: centre, height });
    }
    h.run_steps(3);
}

fn main_symbol(h: &mut H, tag: &str) -> ecad_model::RepresentationId {
    let d = doc(h);
    let c = d.components_tagged(tag)[0];
    ecad_electrical::symbols::reps::goto(&d, c, None).unwrap()
}

#[test]
fn the_demo_locations_reports_generated_pages_and_print_book() {
    let tmp = tempfile::Builder::new().prefix("ecad-024-ui-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);

    // 1. -K01's coil took the project's +CP1 when it was placed (a proposal, then stored on the
    // device); nothing is inherited, so no proposal is offered for it.
    let k1 = main_symbol(&mut h, "-K01");
    h.state_mut().goto_symbol(k1).unwrap();
    h.run_steps(4);
    let rows = h.state().props.lock().unwrap().view.sections.clone();
    let loc = rows.iter().flat_map(|s| s.rows.iter()).find(|r| r.key == "location").unwrap().clone();
    assert_eq!((loc.value.as_str(), loc.inherited), ("+CP1", false), "{loc:?}");
    assert_eq!(loc.proposal, None, "{loc:?}");
    save(&h, &deltas, "024-props-location.png");
    // Take every device's proposal (its go-to symbol's context), as the user would, so the rest
    // of the demo has its locations stored.
    let d = doc(&mut h);
    let mut proposed: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    for c in d.devices().keys().copied().filter(|c| ecad_electrical::locations::is_device(&d, *c)) {
        let Some(r) = ecad_electrical::symbols::reps::goto(&d, c, None) else { continue };
        let ctx = ecad_electrical::locations::rep_context(&d, &d.representations()[&r], &mut ecad_electrical::locations::BoxCache::default());
        if let Some(v) = ctx.value {
            proposed.entry(v).or_default().push(c.hex());
        }
    }
    assert!(proposed.contains_key("+CP1"), "{proposed:?}");
    for (v, cs) in proposed {
        ok(&mut h, &format!(r#"setlocation {{"devices":{},"value":"{v}"}}"#, serde_json::json!(cs)));
    }

    // 2. Page 4 (Field): the box +JB1 round -X02, a polyline box added round the motor, and -K01's NC contact
    // prefixed.
    let p4 = page(&mut h, 3);
    show(&mut h, p4);
    ok(&mut h, r#"locationbox {"location":"+JB2","points":[[30,155],[70,155],[80,175],[70,195],[30,195]]}"#);
    let d = doc(&mut h);
    let m1 = d.components_tagged("-M01")[0];
    // The new box proposes +JB2 for -M01; its stored location does not change.
    let m1_rep = ecad_electrical::symbols::reps::goto(&d, m1, None).unwrap();
    let m1_ctx = ecad_electrical::locations::rep_context(&d, &d.representations()[&m1_rep], &mut ecad_electrical::locations::BoxCache::default());
    assert_eq!(m1_ctx.value.as_deref(), Some("+JB2"));
    assert_ne!(ecad_electrical::locations::resolve(&d, m1).value.as_deref(), Some("+JB2"), "a box gives nothing");
    let texts: Vec<String> = h
        .state()
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    // -K01's stored function =PUMP differs from the page's (none),
    // so it shows after the location, under the bare tag; -M01 keeps its stored +FIELD inside the new +JB2 box: once more than in
    // the title block.
    assert!(texts.contains(&"-K01".to_string()) && texts.contains(&"+CP1 =PUMP".to_string()), "{texts:?}");
    assert!(texts.contains(&"-M01".to_string()) && texts.iter().filter(|t| *t == "+FIELD").count() == 2, "{texts:?}");
    assert!(texts.contains(&"+JB1".to_string()) && texts.contains(&"+JB2".to_string()), "box labels");
    view(&mut h, 20.0, 150.0, 170.0, 280.0);
    save(&h, &deltas, "024-location-box.png");
    save(&h, &deltas, "024-prefix.png");

    // 3. A stored location none of its symbols is in: Checks warns; Use it sets the
    // box's in one step.
    let x2 = doc(&mut h).components_tagged("-X02")[0];
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"location","value":"+CP9"}}"#, x2.hex()));
    h.state_mut().panel.tab = project_panel::Tab::Checks;
    h.run_steps(4);
    let rows = h.state().panel.checks.rows().to_vec();
    assert!(rows.iter().any(|r| r.check.kind == Kind::LocationUnused), "{rows:?}");
    save(&h, &deltas, "024-check-own-location.png");
    let before = doc(&mut h);
    h.state_mut().panel_action(project_panel::Action::UseContext(x2, ecad_electrical::locations::designations::Aspect::Location));
    h.run_steps(3);
    assert_ne!(doc(&mut h), before, "one step");
    let d = doc(&mut h);
    assert_eq!(ecad_electrical::locations::resolve(&d, x2).source.word(), "device");

    // 4. Reports: the BOM lists what is bought (the devices with a part, and the strips' terminals with one), no wire;
    // -S01 has no part, so it is a Checks row and not a BOM row.
    h.state_mut().panel_action(project_panel::Action::Reports);
    h.run_steps(4);
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let bom = r.table().clone();
    let at = |n: &str| bom.headers.iter().position(|h| *h == n).unwrap_or_else(|| panic!("{n}: {:?}", bom.headers));
    assert_eq!(bom.headers[..2], ["Location", "Item"]);
    let (tags, count) = (at("Tags"), at("Qty"));
    // The panel layout's enclosure, rail and trunking are rows with no tag.
    let qty: usize = bom.rows.iter().filter(|row| !row[tags].text.is_empty()).map(|row| row[count].text.parse::<usize>().unwrap()).sum();
    let d = doc(&mut h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let bought = d.devices().values().filter(|x| x.main.as_deref().is_some_and(ecad_model::objects::parts::PartLine::is_bought)).count();
    let terminals: usize = o.strips.strips.values().flat_map(|s| s.types.iter()).filter(|t| t.on_bom()).map(|t| t.qty()).sum();
    assert_eq!(qty, bought + terminals, "the demo's bought devices and terminals, no wire");
    assert!(!bom.rows.iter().any(|row| row[tags].text == "-S01"), "-S01 has no part");
    save(&h, &deltas, "024-reports-bom.png");
    // Export CSV, Excel-safe.
    let csv = dir.join("demo-bom.csv");
    h.state_mut().export_report(&csv.to_string_lossy());
    let text = std::fs::read_to_string(&csv).unwrap();
    assert!(text.contains("'-K01") && text.contains("'+CP1"), "{text}");
    // The wire and cable reports are Wiring's tables.
    h.state_mut().show_list(ecad_app::shell::ListsView::Wires);
    h.run_steps(4);
    let wires = &h.state().dialogs.reports.as_ref().unwrap().wires.source.rows;
    // -W01 continues on page 4: each core is one wire, from -F11, or for the earth from -X01, to -X02, listed with its cable.
    let shows = |k: usize, c: WireColumn| wires.text(k, c.header());
    let cored = (0..wires.rows.len()).filter(|k| shows(*k, WireColumn::Cable) == "-W01" && !shows(*k, WireColumn::Core).is_empty()).count();
    assert_eq!(cored, 4, "the four cores with their cable");
    save(&h, &deltas, "024-reports-wires.png");
    h.state_mut().show_list(ecad_app::shell::ListsView::Cables);
    h.run_steps(4);
    {
        use ecad_widgets::table::TableSource;
        let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
        let k = v.source.keys()[0];
        let words = ecad_widgets::table::Words::default();
        let row: Vec<String> = v.source.columns().iter().map(|c| v.source.cell(k, c.id).text(&words).to_string()).collect();
        // Cores is the offer read from the type. -W01 continues on page 4, so its ends read +CP1 (-F11 -X01) and
        // +JB1 (-X02); all 4 cores used.
        for want in ["-W01", "H07RN-F 4G1.5", "4", "4 of 4"] {
            assert!(row.iter().any(|t| t == want), "{want} in {row:?}");
        }
        for end in ["+CP1", "+JB1"] {
            assert!(row.iter().any(|t| t.starts_with(end)), "the {end} end in {row:?}");
        }
    }
    h.state_mut().dialogs.reports = None;

    // 5. Generated pages: a cover and contents, the BOM page.
    for page in ["Cover sheet: Cover", "Cover sheet: Contents"] {
        crate::pages::new_page_on_the_demo::make(&mut h, page);
    }
    let n = doc(&mut h).page_order().len();
    let cover = page(&mut h, n - 2);
    let contents = page(&mut h, n - 1);
    show(&mut h, cover);
    save(&h, &deltas, "024-cover.png");
    show(&mut h, contents);
    save(&h, &deltas, "024-contents.png");
    let d = doc(&mut h);
    let bom_page = d
        .page_order()
        .iter()
        .position(|p| d.pages()[p].kind.report() == Some(ecad_model::objects::report::PARTS_LIST))
        .map(|i| page(&mut h, i))
        .expect("the BOM page");
    show(&mut h, bom_page);
    save(&h, &deltas, "024-bom-page.png");
    let e = h.state_mut().cad.cmdline(r#"place {"symbol":"coil","at":[100,100]}"#).unwrap_or_default();
    assert!(e.contains("is generated (Parts list)"), "{e}");

    // 6. Print Book: one PDF of every page.
    h.state_mut().panel_action(project_panel::Action::PrintBook(None));
    h.run_steps(4);
    let pdf = dir.join("demo.pdf");
    h.state_mut().dialogs.print_book.as_mut().unwrap().path = pdf.to_string_lossy().into_owned();
    h.run_steps(3);
    // Every page, with the cover and contents; a generated page that runs on (the terminal plan) prints its sheets.
    let d = doc(&mut h);
    let o = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let book: usize = d.page_order().iter().map(|p| ecad_electrical::pages::generated::sheets_of(&d, *p, Some(&o)).max(1)).sum();
    assert!(book > d.page_order().len(), "the terminal plan runs to two sheets");
    assert_eq!(h.state().dialogs.print_book.as_ref().unwrap().sheets, book, "every page, a cover and contents");
    save(&h, &deltas, "024-printbook.png");
    let v = h.state_mut().print_from_dialog().unwrap();
    assert_eq!(v.sheets, book, "{v:?}");
    assert!(std::fs::metadata(&pdf).unwrap().len() > 1000);
    if let Some(shots) = out() {
        let _ = std::fs::copy(&pdf, shots.join("024-demo.pdf"));
    }
}
