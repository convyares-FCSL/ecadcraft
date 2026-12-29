//! What is hard to read on the drawn pages of the demo and on pages of PLC slots, counted ([`ecad_engine::dev::page_faults`]).

use ecad_engine::dev::page_faults::{Fault, Found, Whose, counts, faults_on};
use ecad_model::PageId;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

pub(crate) fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

pub(crate) fn faults(h: &mut H, page: PageId) -> Vec<Found> {
    let t = h.state_mut();
    t.show_page(page).unwrap();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, pages| faults_on(p, pages, page)).unwrap()
}

/// The pages a person draws on.
pub(crate) fn drawn_pages(h: &mut H) -> Vec<PageId> {
    let d = doc(h);
    d.page_order()
        .iter()
        .copied()
        .filter(|p| ecad_electrical::pages::generated::kind_of(&d, *p).is_none() && d.routes_on(*p).next().is_some())
        .collect()
}

fn new_page(h: &mut H, title: &str) -> PageId {
    let v = run(h, "newpage", json!({"title": title}));
    let page = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    page
}

/// Pages as a pack draws its slots: sensors over terminals over a slot, the wires numbered, at the pitches they are drawn at.
pub(crate) fn plc_pages(h: &mut H) -> Vec<PageId> {
    let mut out = Vec::new();
    for (title, ty, count, pitch) in [("DI, 20 mm", "DI", 16, 20.0), ("DQ, 25 mm", "DQ", 8, 25.0)] {
        out.push(new_page(h, title));
        for i in 0..count {
            let x = 50.0 + pitch * f64::from(i);
            run(h, "place", json!({"symbol": "lamp", "at": [x, 230]}));
            run(h, "place", json!({"symbol": "terminal_block", "at": [x, 170], "tag": format!("X{}", 60 + out.len())}));
            run(h, "wire", json!({"points": [[x, 225], [x, 170]]}));
            run(h, "wire", json!({"points": [[x, 170], [x, 90]]}));
        }
        run(h, "plcchannels", json!({"plc_type": ty, "from": [45, 120], "to": [50.0 + pitch * f64::from(count), 120]}));
    }
    out.push(new_page(h, "AI"));
    for k in 0..4 {
        let x = 60.0 + 90.0 * f64::from(k);
        run(h, "wire", json!({"points": [[x, 200], [x, 40]]}));
    }
    run(h, "plcchannels", json!({"plc_type": "AI", "from": [50, 100], "to": [360, 100]}));
    out
}

/// A page of relay logic as crowded as one is drawn: circuits side by side between two rails, each with two contacts of other
/// relays, a branch round one of them, a terminal and a coil. The second is the same with symbols moved aside, their wires
/// drawn after them by ECAD.
pub(crate) fn crowded_pages(h: &mut H) -> Vec<PageId> {
    let mut out = Vec::new();
    for (title, first, moved) in [("Relays", 70, false), ("Relays, moved", 80, true)] {
        let page = new_page(h, title);
        out.push(page);
        run(h, "place", json!({"symbol": "continuation", "at": [20, 260], "rotation": 90, "name": "24V"}));
        run(h, "place", json!({"symbol": "continuation", "at": [20, 80], "rotation": 270, "name": "0V"}));
        run(h, "wire", json!({"points": [[20, 260], [380, 260]], "potential": "24V"}));
        run(h, "wire", json!({"points": [[20, 80], [380, 80]], "potential": "0V"}));
        let mut contacts = Vec::new();
        for i in 0..9 {
            let x = 50 + 35 * i;
            let relay = |k: i32| format!("K{}", first + (i + k) % 9);
            run(h, "place", json!({"symbol": "coil", "at": [x, 105], "tag": relay(0)}));
            contacts.push(run(h, "place", json!({"symbol": "no", "at": [x, 225], "tag": relay(1)})));
            contacts.push(run(h, "place", json!({"symbol": "nc", "at": [x, 190], "tag": relay(2)})));
            run(h, "place", json!({"symbol": "no", "at": [x + 15, 225], "tag": relay(3)}));
            run(h, "place", json!({"symbol": "terminal_block", "at": [x, 150], "tag": format!("X{first}")}));
            for points in [
                json!([[x, 260], [x, 230]]),
                json!([[x, 220], [x, 195]]),
                json!([[x, 185], [x, 150]]),
                json!([[x, 150], [x, 110]]),
                json!([[x, 100], [x, 80]]),
                json!([[x, 240], [x + 15, 240], [x + 15, 230]]),
                json!([[x + 15, 220], [x + 15, 210], [x, 210]]),
            ] {
                run(h, "wire", json!({"points": points}));
            }
        }
        for (i, c) in contacts.iter().enumerate().filter(|(i, _)| moved && i % 2 == 1) {
            let d = doc(h);
            let rep = ecad_model::RepresentationId::parse(c["representation"].as_str().unwrap()).unwrap();
            let handle = symbol_handle(h, page, &d, rep);
            let by = [[10.0, 0.0], [-7.5, 5.0], [7.5, -10.0], [-10.0, -5.0]][(i / 2) % 4];
            run(h, "grab", json!({"handles": [handle], "delta": by}));
        }
    }
    out
}

fn symbol_handle(h: &mut H, page: PageId, d: &ecad_model::Document, rep: ecad_model::RepresentationId) -> String {
    let item = d.representations()[&rep].items[0];
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().unwrap().hex()
}

/// One row a page: its number, its title and how many of each fault.
pub(crate) fn table(h: &mut H, pages: &[PageId], each: bool) -> [usize; 9] {
    let d = doc(h);
    let mut total = [0; 9];
    println!("{:<34} {}", "page", Fault::ALL.map(|f| format!("{f:?}")).join(" "));
    for page in pages {
        let found = faults(h, *page);
        let n = counts(&found);
        let title = d.pages()[page].title.clone();
        let place = d.page_order().iter().position(|p| p == page).unwrap() + 1;
        println!("{:<34} {n:?}", format!("{place} {title:?}"));
        if each {
            found.iter().for_each(|f| println!("    {:?} at {:.1}, {:.1}: {}", f.fault, f.at.x, f.at.y, f.what));
        }
        total.iter_mut().zip(n).for_each(|(t, k)| *t += k);
    }
    println!("{:<34} {total:?}", "all");
    total
}

/// The table for the project `ECAD_COUNT_FILE` names, when it names one.
#[test]
fn faults_of_a_given_project() {
    let Some(file) = std::env::var_os("ECAD_COUNT_FILE") else { return };
    let (_t, mut h, _) = demo("faults-given");
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&file.to_string_lossy()).unwrap();
    h.run_steps(3);
    let mut pages = drawn_pages(&mut h);
    let most = std::env::var("ECAD_COUNT_PAGES").ok().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
    pages.truncate(most);
    table(&mut h, &pages, std::env::var_os("ECAD_COUNT_EACH").is_some());
}

/// The settings the pages are counted with: as they come, numbers on the wires, and everything shown beside them.
const LOOKS: [(&str, &[(&str, &str)]); 3] = [
    ("as it comes", &[]),
    ("numbers inline", &[("wiring.label_form", "inline")]),
    ("all shown", &[("wiring.label_form", "above"), ("wiring.label_ends", "yes"), ("text.description.show", "on")]),
];

pub(crate) fn sample_pages(h: &mut H) -> Vec<PageId> {
    let mut pages = drawn_pages(h);
    pages.extend(crowded_pages(h));
    pages.extend(plc_pages(h));
    let d = doc(h);
    let tag = |c| ecad_electrical::devices::tags::tag_words(&d, c);
    let relays: std::collections::BTreeMap<_, _> = d.devices().keys().filter(|c| tag(**c).contains("K7")).map(|c| (tag(*c), *c)).collect();
    for (i, c) in relays.into_values().enumerate() {
        run(h, "setprop", json!({"device": c.hex(), "key": "description", "value": format!("Pump {} running", i + 1)}));
    }
    pages
}

/// What is written at a fixed place and cannot be read on `pages` is what the Checks list says, no more and no fewer, by its
/// words; the rest, what ECAD places itself, is what is left.
pub(crate) fn but_what_checks_lists(h: &mut H, pages: &[PageId]) -> Vec<Found> {
    let rows = crate::checks::text_over::rows(h);
    let mut placed = Vec::new();
    for page in pages {
        let (fixed, mine): (Vec<_>, Vec<_>) = faults(h, *page).into_iter().partition(|f| f.whose == Whose::Fixed);
        let said: Vec<String> = rows.iter().filter(|r| r.page == Some(*page)).map(|r| r.which()).collect();
        for f in &fixed {
            let listed = said.iter().any(|s| {
                f.texts.iter().any(|t| s.starts_with(t.as_str())) && (s.ends_with("more") || f.texts.iter().all(|t| s.contains(t.as_str())))
            });
            assert!(listed, "Checks leaves out {f:?} of {said:#?}");
        }
        for s in &said {
            assert!(
                fixed.iter().chain(&mine).any(|f| f.texts.iter().any(|t| s.starts_with(t.as_str()))),
                "Checks lists {s:?}, which is none of {fixed:#?}"
            );
        }
        placed.extend(mine);
    }
    assert!(rows.iter().all(|r| r.page.is_some_and(|p| pages.contains(&p))), "{:#?}", crate::checks::text_over::said(&rows));
    placed
}

/// No label ECAD places lies on another, on a symbol, on a wire not its own or past the frame, and no wire it draws goes through a
/// symbol, along or close beside another wire, or with a bend or jog it needs not have. A text at a fixed place that lies on
/// something is a row in Checks (docs/user/checks/pages.md, "Text prints over something else, or past the frame").
#[test]
fn faults_of_the_sample_pages() {
    let (_t, mut h, _) = demo("faults");
    let pages = sample_pages(&mut h);
    for (name, settings) in LOOKS {
        for (key, value) in settings {
            run(&mut h, "setdefault", json!({"key": key, "value": value}));
        }
        println!("-- {name}");
        table(&mut h, &pages, true);
        let placed = but_what_checks_lists(&mut h, &pages);
        // With the far end of every wire written too, one of the demo's names two devices on a wire that three rows cross: no
        // stretch between them is as long as the text.
        let long = |f: &&Found| name == "all shown" && f.fault == Fault::LabelOnWire && f.texts == ["-Q01:2, -Q11:1"];
        let (no_room, placed): (Vec<_>, Vec<_>) = placed.iter().partition(long);
        assert!(placed.is_empty(), "{name}: {} {placed:#?}", placed.len());
        let said = crate::checks::text_over::said(&crate::checks::text_over::rows(&mut h));
        assert_eq!(!no_room.is_empty(), said.iter().any(|s| s.starts_with("-Q01:2, -Q11:1 ")), "{name}: {no_room:#?} {said:#?}");
        if let Some(dir) = crate::pages::project_panel::shots() {
            let path = dir.join(format!("{name}.pdf"));
            run(&mut h, "printbook", json!({"path": path.to_string_lossy()}));
        }
    }
}

/// A page of wires as they are left by a hurried hand: round a corner for nothing, with a jog, close beside another, through a
/// symbol, and a line with branches on it.
fn untidy_page(h: &mut H) -> PageId {
    let page = new_page(h, "Untidy");
    for (x, points) in [
        (60, json!([[60, 145], [60, 130], [80, 130], [80, 115], [60, 115], [60, 105]])),
        (100, json!([[100, 145], [100, 125], [101, 125], [101, 115], [100, 115], [100, 105]])),
    ] {
        run(h, "place", json!({"symbol": "coil", "at": [x, 150]}));
        run(h, "place", json!({"symbol": "coil", "at": [x, 100]}));
        run(h, "wire", json!({"points": points}));
    }
    // Two wires from one row to the next 1 mm apart across the middle, with room above and below.
    for (x, y) in [(140, 125), (160, 126)] {
        run(h, "place", json!({"symbol": "coil", "at": [x, 150]}));
        run(h, "place", json!({"symbol": "coil", "at": [x + 60, 100]}));
        run(h, "wire", json!({"points": [[x, 145], [x, y], [x + 60, y], [x + 60, 105]]}));
    }
    // A symbol put on a wire's way that it does not end on.
    run(h, "wire", json!({"points": [[260, 150], [260, 100]]}));
    run(h, "wire", json!({"points": [[60, 200], [200, 200]]}));
    run(h, "wire", json!({"points": [[80, 200], [80, 180], [90, 180], [90, 170]]}));
    // Three wires round a corner for nothing, each with a third coil's wire on it: on the way round, where it holds the wire; before
    // it, where it doesn't; and after it, nearer to the far end only while the wire goes round.
    for (at, points, branch) in [
        ([300, 340], json!([[300, 145], [300, 130], [320, 130], [320, 90], [300, 90], [300, 65]]), json!([[320, 110], [340, 110], [340, 65]])),
        ([360, 385], json!([[360, 145], [360, 125], [375, 125], [375, 105], [360, 105], [360, 65]]), json!([[360, 140], [385, 140], [385, 65]])),
        ([240, 280], json!([[240, 245], [240, 240], [265, 240], [265, 230], [240, 230], [240, 195]]), json!([[240, 225], [280, 225], [280, 195]])),
    ] {
        let (top, foot) = if at[0] == 240 { (250, 190) } else { (150, 60) };
        for (x, y) in [(at[0], top), (at[0], foot), (at[1], foot)] {
            run(h, "place", json!({"symbol": "coil", "at": [x, y]}));
        }
        run(h, "wire", json!({"points": points}));
        run(h, "wire", json!({"points": branch}));
    }
    page
}

/// Tidying every wire of every sample page at once: no wire, order, number or landing changes on any of them, no page is
/// harder to read than it was, one undo takes a page back, and a second time finds nothing to do.
#[test]
fn tidying_every_wire_of_a_page_leaves_its_circuit_as_it_was() {
    use crate::wires::grab::{landings, wires};
    let (_t, mut h, _) = demo("tidy-pages");
    let mut pages = sample_pages(&mut h);
    let untidy = untidy_page(&mut h);
    pages.push(untidy);
    for page in pages {
        let was = counts(&faults(&mut h, page));
        let before = doc(&mut h);
        let title = before.pages()[&page].title.clone();
        let routes: Vec<String> = before.routes_on(page).map(|r| r.hex()).collect();
        let v = run(&mut h, "tidywires", json!({"routes": routes}));
        let after = doc(&mut h);
        println!("{title:?}: {} lines, {v}", routes.len());
        let (now, then) = (wires(&after), wires(&before));
        let differs: Vec<_> = now.iter().filter(|(k, v)| then.get(k) != Some(v)).collect();
        assert!(differs.is_empty(), "{title:?}: {differs:#?}");
        assert_eq!(landings(&after), landings(&before), "{title:?}");
        for (id, r) in after.routes() {
            assert_eq!(r.end_points(), before.routes()[id].end_points(), "{title:?}: the ends stay");
            let drawn = ecad_electrical::wires::routes::route_item(&after, *id).map(|(_, _, i)| i.kind.clone());
            if let Some(ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, .. })) = drawn {
                assert_eq!(vertices, r.points, "{title:?}: the line is drawn where it runs");
            }
        }
        let n = counts(&faults(&mut h, page));
        println!("    {was:?} -> {n:?}");
        for (fault, (n, was)) in Fault::ALL.iter().zip(n.iter().zip(was)).filter(|(f, _)| !f.is_label()) {
            assert!(*n <= was, "{title:?}: {fault:?} {was} -> {n}");
        }
        // What a person laid well, such as five wires in their order, is not laid again.
        assert!(page == untidy || v["changed"] == 0, "{title:?}: {v}");
        if page == untidy {
            assert_eq!(v["message"], "Tidied 5 wires; 7 were tidy already. Left 1 wire as drawn: a better run would change the wire order.");
            assert!(n[4..].iter().all(|n| *n == 0), "{n:?}");
        }
        if let Some(dir) = crate::pages::project_panel::shots().filter(|_| v["changed"] != 0) {
            let number = ecad_electrical::references::cables::page_number(&after, page);
            for (d, name) in [(true, "after"), (false, "before")] {
                if !d {
                    run(&mut h, "undo", json!({}));
                }
                let path = dir.join(format!("tidy {number} {name}.pdf"));
                run(&mut h, "printbook", json!({"scope": {"pages": number}, "path": path.to_string_lossy()}));
            }
            run(&mut h, "redo", json!({}));
        }
        let again = run(&mut h, "tidywires", json!({"routes": routes}));
        assert_eq!(again["changed"], 0, "{title:?}: {again}");
        if v["changed"] != 0 {
            run(&mut h, "undo", json!({}));
            assert!(doc(&mut h) == before, "{title:?}: one undo takes it back");
        }
    }
}

/// **Tidy wires**, on the ribbon's Wire tab, tidies the wires selected, in one step, and says so.
#[test]
fn the_wire_tab_tidies_the_selected_wires() {
    use eframe::egui::accesskit::Role;
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    untidy_page(&mut h);
    h.state_mut().submit_command("zoom {\"mode\":\"extents\"}");
    h.state_mut().submit_command("selectall");
    h.run_steps(3);
    let before = crate::pages::project_panel::head(&mut h);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Wire);
    h.run_steps(3);
    let _ = crate::pages::project_panel::take(&h, &deltas, "tidy-1-the-tab.png");
    h.get_by_role_and_label(Role::Button, "Tidy wires").click();
    h.run_steps(4);
    let _ = crate::pages::project_panel::take(&h, &deltas, "tidy-2-done.png");
    assert_eq!(crate::pages::project_panel::head(&mut h), before + 1, "one step");
    let said = &h.state().shell.tools.intent.note;
    assert!(said.as_ref().is_some_and(|l| l.starts_with("Tidied 5 wires;")), "the line over the page says it: {said:?}");
    assert!(h.state().cad.session.running.is_none(), "with wires selected it asks nothing");
}
