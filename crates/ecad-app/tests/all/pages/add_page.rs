//! Add to project: the Project tab's one dialog for generated pages. Placing the first node adds
//! no page; Add to project in Project ▸ PLC opens on the PLC nodes page with the number it will
//! get; each kind is added with the number chosen; a new folder takes the start offered (the next
//! free hundred), and the page is its first page.

use crate::common::ById;
use ecad_app::pages::add_page;
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_app::workspace::frame;
use ecad_model::GenKind;
use eframe::egui::vec2;
use egui_kittest::Harness;

use crate::pages::project_panel::{doc, ok, rev3_app as new_app};

type H = Harness<'static, App>;

// Wide enough that no group of the ribbon is folded with the font of the tests, which is wider than the app's.
fn harness() -> H {
    // Wide enough that no group of the ribbon is folded with the font of the tests, which is wider than the app's.
    let mut h = Harness::builder().with_size(vec2(2560.0, 1080.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        new_app(),
    );
    h.run_steps(5);
    h
}

fn kinds(h: &mut H, kind: GenKind) -> Vec<(String, Option<ecad_model::FolderId>)> {
    let d = doc(h);
    d.page_order()
        .iter()
        .filter(|p| ecad_electrical::pages::generated::kind_of(&d, **p) == Some(kind))
        .map(|p| (ecad_electrical::references::cables::page_number(&d, *p), d.pages()[p].folder))
        .collect()
}

fn open_plc(h: &mut H) {
    h.state_mut().show_list(ListsView::Plc);
    h.run_steps(4);
    crate::shell::on_the_demo::in_plc(h, "Node", frame::ADD_TO_PROJECT);
}

#[test]
fn the_first_node_adds_no_page_and_project_plc_adds_it_with_the_number_shown() {
    let mut h = harness();
    let pages = doc(&mut h).page_order().len();
    ok(&mut h, r#"place {"symbol":"plccpu","at":[30,250]}"#);
    assert_eq!(doc(&mut h).page_order().len(), pages, "no page added by itself");
    open_plc(&mut h);
    let d = h.state().dialogs.add_page.clone().expect("Add to project is open");
    assert_eq!(d.chosen().kind, GenKind::PlcNodes, "Project ▸ PLC opens on the PLC nodes page");
    assert_eq!(d.number, "2", "the number it will get is shown before adding");
    h.state_mut().dialogs.add_page.as_mut().unwrap().number = "900".into();
    h.run_steps(2);
    h.get_by_id(add_page::ADD).click();
    h.run_steps(4);
    assert!(h.state().dialogs.add_page.is_none());
    assert_eq!(kinds(&mut h, GenKind::PlcNodes), vec![("900".to_string(), None)], "the number chosen");
}

#[test]
fn every_kind_is_added_with_the_number_chosen() {
    let mut h = harness();
    open_plc(&mut h);
    let offers = h.state().dialogs.add_page.as_ref().unwrap().offers.clone();
    h.get_by_id(add_page::CANCEL).click();
    h.run_steps(3);
    assert_eq!(offers.iter().filter(|o| o.label() == "Fuses").count(), 1, "the fuse list is offered");
    for (i, o) in offers.iter().enumerate() {
        open_plc(&mut h);
        let n = format!("{}", 500 + i);
        {
            let d = h.state_mut().dialogs.add_page.as_mut().expect("open");
            d.offer = i;
            d.number = n.clone();
        }
        h.run_steps(2);
        h.get_by_id(add_page::ADD).click();
        h.run_steps(4);
        assert!(h.state().dialogs.add_page.is_none(), "{o:?}: {:?}", h.state().dialogs.add_page.as_ref().and_then(|d| d.error.clone()));
        let d = doc(&mut h);
        let page = d.page_order().iter().copied().find(|p| ecad_electrical::references::cables::page_number(&d, *p) == n).expect("added");
        assert_eq!(ecad_electrical::pages::generated::kind_of(&d, page), Some(o.kind), "{o:?}");
    }
}

#[test]
fn a_new_folder_takes_the_start_offered_and_the_page_is_its_first() {
    let mut h = harness();
    ok(&mut h, r#"newpage {"title":"Motors","number":"150"}"#);
    open_plc(&mut h);
    let n = h.state().dialogs.add_page.as_ref().unwrap().book.folders.len();
    assert_eq!(h.state().dialogs.add_page.as_ref().unwrap().book.next_start, "200", "the next free hundred");
    {
        let d = h.state_mut().dialogs.add_page.as_mut().unwrap();
        d.place = n + 1;
        d.folder_name = "Reports".into();
    }
    // The place changed: the number is worked out again, the folder's start.
    h.state_mut().dialogs.add_page.as_mut().unwrap().number.clear();
    h.run_steps(2);
    h.get_by_id(add_page::ADD).click();
    h.run_steps(4);
    assert!(h.state().dialogs.add_page.is_none(), "{:?}", h.state().dialogs.add_page.as_ref().and_then(|d| d.error.clone()));
    let d = doc(&mut h);
    let (number, folder) = kinds(&mut h, GenKind::PlcNodes).pop().expect("added");
    let folder = folder.expect("in the new folder");
    assert_eq!(d.folders()[&folder].name.to_string(), "Reports");
    assert_eq!(ecad_electrical::pages::page_types::start_of(&d, folder).as_deref(), Some("200"));
    assert_eq!(number, "200", "the folder's first page takes its start");
    // It was added in PLC and the page is shown in Draw now: Undo says so first, and nothing has changed.
    let _ = h.state_mut().submit_command("u");
    assert!(h.state().cad.session.log.last().is_some_and(|l| l.contains("200, in PLC")), "{:?}", h.state().cad.session.log.last());
    assert!(doc(&mut h).folders().contains_key(&folder));
    // The folder and its page are one step: one undo removes both.
    ok(&mut h, "u");
    let d = doc(&mut h);
    assert!(!d.folders().contains_key(&folder), "the folder is gone");
    assert!(kinds(&mut h, GenKind::PlcNodes).is_empty(), "and its page");
}

/// On the demo, Project ▸ Terminal strips ▸ Add to project makes a table and a drawn plan, each for all strips or one,
/// all in one book.
#[test]
fn a_terminal_plan_is_added_as_a_table_and_as_drawn_strips_for_all_or_one() {
    let (_tmp, mut h, _) = crate::shell::on_the_demo::demo("add-plan");
    let before: std::collections::BTreeSet<_> = doc(&mut h).page_order().iter().copied().collect();
    let x02 = doc(&mut h).components_tagged("-X02")[0];
    let mut made = Vec::new();
    for graphic in [false, true] {
        for one in [false, true] {
            h.state_mut().open_add_page(ListsView::TerminalBlocks);
            h.run_steps(3);
            let d = h.state_mut().dialogs.add_page.as_mut().expect("open");
            d.offer = d.offers.iter().position(|o| o.kind == GenKind::TerminalBlocks && o.graphic == graphic).unwrap();
            if one {
                d.strip = 1 + d.book.strips.iter().position(|(c, _)| *c == x02).expect("the strip is offered");
            }
            h.run_steps(3);
            h.get_by_id(add_page::STRIP);
            h.get_by_id(add_page::ADD).click();
            h.run_steps(4);
            assert!(h.state().dialogs.add_page.is_none(), "{:?}", h.state().dialogs.add_page.as_ref().and_then(|d| d.error.clone()));
            made.push((graphic, one));
        }
    }
    let d = doc(&mut h);
    let pages: Vec<_> = d.page_order().iter().copied().filter(|p| !before.contains(p)).collect();
    let got: Vec<_> = pages
        .iter()
        .map(|p| {
            let strip = ecad_electrical::pages::generated::strip_of(&d, *p);
            assert!(strip.is_none_or(|s| s == x02));
            (ecad_electrical::terminal_strips::pages::is_graphic(&d, *p), strip.is_some())
        })
        .collect();
    assert_eq!(got, made, "each page as it was asked for");
    // Each page of one strip is titled by it, in the Book and the title block; no two pages read alike.
    let titles: Vec<String> = pages.iter().map(|p| d.pages()[p].title.to_string()).collect();
    for ((title, page), (_, one)) in titles.iter().zip(&pages).zip(&made) {
        assert_eq!(title.ends_with(" -X02"), *one, "{titles:?}");
        assert!(h.state().panel.rows().iter().any(|r| r.id == *page && r.title == *title), "the Book lists {title:?}");
    }
    assert_eq!(titles.iter().collect::<std::collections::BTreeSet<_>>().len(), titles.len(), "{titles:?}");
    let printed = ecad_engine::pages::generated::parts_of(&d, pages[1], None);
    assert!(
        printed.iter().any(|p| matches!(&p.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == "Terminal plan -X02")),
        "the title block of the plan of -X02 names it"
    );
    // A page of another kind asks for no strip.
    h.state_mut().open_add_page(ListsView::Cables);
    h.run_steps(3);
    assert!(h.query_by_id(add_page::STRIP).is_none());
}
