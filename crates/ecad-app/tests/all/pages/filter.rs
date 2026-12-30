//! The selection filter and zoom to selection on the demo: what a click, a window and Ctrl+A take, and Shift+F.

use std::collections::BTreeSet;

use ecad_canvas::doc::Handle;
use ecad_canvas::geom::Vec2;
use ecad_engine::pointer::filter::{Class, Filter};
use ecad_engine::project::Mapped;
use ecad_model::{ItemKind, PageId, Subject};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::{doc, key, pointer, take};
use crate::pages::texts::{at, click, demo};
use crate::shell::on_the_demo::H;

/// What is selected, as `wire`, `symbol` or `other`.
fn kinds(h: &mut H, page: PageId) -> BTreeSet<&'static str> {
    let d = doc(h);
    let picked = h.state().cad.session.selection();
    let app = h.state_mut();
    let p = app.project().cloned().unwrap();
    let kind = |m: Option<Mapped>| match m {
        Some(Mapped::Tee(_)) => "wire",
        Some(Mapped::Item(i)) => match d.representation_of_item(i).map(|(_, r)| r.subject) {
            Some(Subject::Wire(_) | Subject::Route(_)) => "wire",
            Some(Subject::Device(_)) => "symbol",
            _ => "other",
        },
        _ => "other",
    };
    p.read(&mut app.cad.session, |p, _| picked.iter().map(|x| kind(p.pages[&page].map.get(*x))).collect()).unwrap()
}

/// The middle of a symbol of `page` that no card covers.
fn symbol(h: &mut H, page: PageId) -> Vec2 {
    let d = doc(h);
    let clear = h.state().shell.slots.unwrap().clear();
    let xf = h.state().cad.canvas.xf.unwrap();
    let app = h.state_mut();
    let p = app.project().cloned().unwrap();
    let symbols = d.items_on(page).filter(|(_, i)| matches!(i.kind, ItemKind::Symbol(_))).map(|(id, _)| id);
    let handles: Vec<_> = p.read(&mut app.cad.session, |p, _| symbols.filter_map(|i| p.pages[&page].map.item(i)).collect()).unwrap();
    let d = app.cad.session.doc().unwrap();
    let middle = |h: &Handle| {
        let b = ecad_canvas::doc::entity_bounds(d, d.entity(*h).unwrap(), 0);
        Vec2::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0)
    };
    handles.iter().map(middle).find(|m| clear.shrink(20.0).contains(xf.to_screen(*m))).unwrap()
}

fn selection(h: &H) -> Vec<Handle> {
    h.state().cad.session.selection()
}

fn window(h: &mut H, from: (f64, f64), to: (f64, f64)) {
    let (from, to) = (at(h, from.0, from.1), at(h, to.0, to.1));
    pointer(h, from, None);
    pointer(h, from, Some(true));
    pointer(h, to, None);
    pointer(h, to, Some(false));
    h.run_steps(3);
}

/// A symbol's own body is its own: a click there takes the symbol also where another symbol's text prints over it. Beside the
/// body the click takes the text.
#[test]
fn a_click_on_a_body_takes_the_symbol_under_another_ones_text() {
    let (_tmp, mut h, page) = demo(Deltas::default(), 2);
    // Two contacts so near that the description of the right one runs over the left one.
    for (x, tag, says) in [(270, "-S91", "Start"), (290, "-K91", "Pump contactor")] {
        for (command, params) in
            [("place", json!({"symbol": "no", "at": [x, 205], "tag": tag})), ("setprop", json!({"device": tag, "key": "description", "value": says}))]
        {
            h.state_mut().cad.run(command, params).unwrap();
        }
    }
    h.run_steps(3);
    let d = doc(&mut h);
    let app = h.state_mut();
    let p = app.project().cloned().unwrap();
    let symbols = d.items_on(page).filter(|(_, i)| matches!(i.kind, ItemKind::Symbol(_))).map(|(id, _)| id);
    let handles: Vec<_> = p.read(&mut app.cad.session, |p, _| symbols.filter_map(|i| p.pages[&page].map.item(i)).collect()).unwrap();
    let bounds = |h: &H, x: Handle| {
        let d = h.state().cad.session.doc().unwrap();
        ecad_canvas::doc::entity_bounds(d, d.entity(x).unwrap(), 0)
    };
    // A symbol with the text of another across its middle, and that text.
    let (symbol, middle, text) = handles
        .iter()
        .find_map(|x| {
            let b = bounds(&h, *x);
            let middle = Vec2::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0);
            let first = *h.state().cad.session.pick_candidates(middle).first()?;
            let session = &h.state().cad.session;
            session.doc().unwrap().entity(first)?.kind.text().is_some().then_some((*x, middle, first))
        })
        .expect("the description of -K91 is over -S91");
    let on = at(&h, middle.x, middle.y);
    click(&mut h, on);
    assert_eq!(selection(&h), [symbol]);
    key(&mut h, Key::Escape, Modifiers::NONE);
    let (body, words) = (bounds(&h, symbol), bounds(&h, text));
    let beside = if words.max.x > body.max.x { (body.max.x + words.max.x) / 2.0 } else { (words.min.x + body.min.x) / 2.0 };
    let on = at(&h, beside, (words.min.y + words.max.y) / 2.0);
    click(&mut h, on);
    assert_eq!(selection(&h), [text]);
}

#[test]
fn only_the_kinds_ticked_are_taken() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h, page) = demo(deltas.clone(), 2);
    let middle = symbol(&mut h, page);
    let on_symbol = at(&h, middle.x, middle.y);
    click(&mut h, on_symbol);
    assert!(kinds(&mut h, page).contains("symbol"));
    key(&mut h, Key::Escape, Modifiers::NONE);
    window(&mut h, (150.0, 260.0), (40.0, 75.0));
    let all = kinds(&mut h, page);
    assert!(all.contains("symbol") && all.contains("wire"), "a window takes every kind: {all:?}");
    key(&mut h, Key::Escape, Modifiers::NONE);

    // Only wires, by the menu.
    let button = h.get_by_label("Filters").rect().center();
    click(&mut h, button);
    h.get_by_label("Only: Wires").click();
    h.run_steps(3);
    let _ = take(&h, &deltas, "filter-1-menu.png");
    assert!(Class::ALL.into_iter().all(|c| h.state().shell.filter.takes(c) == (c == Class::Wires)));
    click(&mut h, button);
    window(&mut h, (150.0, 260.0), (40.0, 75.0));
    assert_eq!(kinds(&mut h, page), BTreeSet::from(["wire"]), "a window");
    let by_window: BTreeSet<_> = selection(&h).into_iter().collect();
    let _ = take(&h, &deltas, "filter-2-only-wires.png");
    key(&mut h, Key::Escape, Modifiers::NONE);
    key(&mut h, Key::A, Modifiers::COMMAND);
    assert_eq!(kinds(&mut h, page), BTreeSet::from(["wire"]), "select all");
    assert!(selection(&h).len() >= by_window.len());
    key(&mut h, Key::Escape, Modifiers::NONE);
    click(&mut h, on_symbol);
    assert!(!kinds(&mut h, page).contains("symbol"), "a click goes through the symbol");
    key(&mut h, Key::Escape, Modifiers::NONE);

    // Everything again.
    h.state_mut().shell.filter = Filter::default();
    h.run_steps(2);
    click(&mut h, on_symbol);
    assert!(kinds(&mut h, page).contains("symbol"));

    // View ▸ Filters opens the same menu.
    assert!(h.query_by_label("Only: Wires").is_none());
    h.get_by_label("View").click();
    h.run_steps(3);
    let above = |h: &H| h.get_all_by_label("Filters").map(|n| n.rect()).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap().center();
    let ribbon = above(&h);
    click(&mut h, ribbon);
    assert!(h.query_by_label("Only: Wires").is_some());
}

#[test]
fn shift_f_fits_what_is_selected() {
    let (_tmp, mut h, page) = demo(std::sync::Arc::default(), 2);
    let s = symbol(&mut h, page);
    let height = |h: &H| h.state().cad.session.state().unwrap().view().height;
    let whole = height(&h);
    key(&mut h, Key::F, Modifiers::SHIFT);
    assert_eq!(height(&h), whole, "nothing selected: the view stays");
    let p = at(&h, s.x, s.y);
    click(&mut h, p);
    assert!(!selection(&h).is_empty());
    key(&mut h, Key::F, Modifiers::SHIFT);
    h.run_steps(3);
    assert!(height(&h) < whole / 2.0, "{} of {whole}", height(&h));
    let clear = h.state().shell.slots.unwrap().clear();
    let xf = h.state().cad.canvas.xf.unwrap();
    let st = h.state().cad.session.state().unwrap();
    for x in selection(&h) {
        let b = ecad_canvas::doc::entity_bounds(&st.doc, st.doc.entity(x).unwrap(), 0);
        for c in [b.min, b.max] {
            assert!(clear.contains(xf.to_screen(Vec2::new(c.x, c.y))), "clear of the cards");
        }
    }
}
