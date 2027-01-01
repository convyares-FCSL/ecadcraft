//! **New page** on the demo: one box from every way in, with the number, description, type and folder of the page to come
//! filled in. The guide: docs/user/pages.md, "Add, rename, number and move pages".

use ecad_app::pages::new_page::{self, At, Makes, NewPage};
use ecad_app::pages::project_panel;
use ecad_app::shell::state::Tab;
use ecad_model::document::book::Book;
use ecad_model::{FolderId, PageId, PageKind};
use eframe::egui::{Event, Key, Modifiers, pos2};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::project_panel::{doc, head, ok, shots};
use crate::common::ById;
use crate::shell::on_the_demo::{H, button, demo};

/// The key S, with Draw ▸ Pages on the ribbon and the page clicked last, at its edge where nothing is drawn.
fn by_key(h: &mut H) {
    h.state_mut().shell.state.set_tab(Tab::Pages);
    h.run_steps(3);
    let main = h.state().shell.slots.unwrap().main;
    crate::common::click(h, pos2(main.center().x, main.bottom() - 60.0));
    press(h, Key::S);
}

pub(crate) fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_steps(4);
}

/// `text` typed over what the field `id` holds.
pub(crate) fn type_over(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).click();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.event(Event::Text(text.into()));
    h.run_steps(3);
}

/// Pick the line `words` of the list `id`.
pub(crate) fn pick(h: &mut H, id: &str, words: &str) {
    let left = h.get_by_id(id).rect().left();
    h.get_by_id(id).click();
    h.run_steps(3);
    // The list stands under its field: the same words elsewhere on the screen are not its line.
    let line = |h: &H| h.query_all_by_label(words).find(|n| (n.rect().left() - left).abs() < 20.0).map(|n| n.rect().center());
    h.query_all_by_label(words).find(|n| (n.rect().left() - left).abs() < 20.0).unwrap_or_else(|| panic!("{id}: {words}")).scroll_to_me();
    h.run_steps(20);
    let at = line(h).unwrap();
    crate::common::click(h, at);
    h.run_steps(3);
    if id == new_page::TYPE {
        let b = shown(h);
        assert_eq!(b.types[b.chosen].label, words);
    }
}

/// The open box's Create, or Open page.
pub(crate) fn create(h: &mut H) {
    h.get_by_id(new_page::CREATE).click();
    h.run_steps(4);
    assert!(h.state().dialogs.new_page.is_none(), "made: {:?}", h.state().dialogs.new_page);
}

/// A page of the type `words` last in the folder the Browser stands in, from the box.
pub(crate) fn make(h: &mut H, words: &str) {
    let folder = h.state().panel.target_folder();
    h.state_mut().open_new_page(At::Folder(folder));
    h.run_steps(3);
    pick(h, new_page::TYPE, words);
    create(h);
}

fn shown(h: &H) -> NewPage {
    h.state().dialogs.new_page.clone().expect("the box is open")
}

/// The number, title and folder of the page made since `before`.
fn made(h: &mut H, before: &[PageId]) -> (String, String, Option<FolderId>) {
    let d = doc(h);
    let new: Vec<PageId> = d.page_order().iter().copied().filter(|p| !before.contains(p)).collect();
    let [new] = new[..] else { panic!("one page made: {new:?}") };
    (Book::of(&d).number(&d, new), d.pages()[&new].title.to_string(), d.pages()[&new].folder)
}

pub(crate) fn folder(h: &mut H, name: &str, start: Option<&str>) -> FolderId {
    let v = h.state_mut().cad.run("newfolder", json!({"name": name})).unwrap();
    let id = v["folder"].as_str().unwrap().to_string();
    if let Some(start) = start {
        h.state_mut().cad.run("folderprops", json!({"folder": id, "start": start})).unwrap();
    }
    h.run_steps(3);
    FolderId::from(u128::from_str_radix(&id, 16).unwrap())
}

#[test]
fn a_page_made_with_no_folders_is_not_named_by_its_number() {
    let (_tmp, mut h, _) = demo("new-page-title");
    assert!(doc(&mut h).folders().is_empty());
    let before = doc(&mut h).page_order().to_vec();
    by_key(&mut h);
    let number = shown(&h).number;
    press(&mut h, Key::Enter);
    assert_eq!(made(&mut h, &before), (number, "Schematic".into(), None), "described by its type");

    // What is typed first is the description: it has the keyboard, picked to be typed over.
    let before = doc(&mut h).page_order().to_vec();
    by_key(&mut h);
    h.event(Event::Text("Emergency stop".into()));
    h.run_steps(2);
    press(&mut h, Key::Enter);
    assert_eq!(made(&mut h, &before).1, "Emergency stop");
}

#[test]
fn every_way_in_opens_the_same_box_and_esc_leaves_it() {
    let (_tmp, mut h, _) = demo("new-page-ways");
    let power = folder(&mut h, "Power", Some("100"));
    let first = doc(&mut h).page_order()[0];
    ok(&mut h, &format!(r#"movepage {{"page": "{}", "folder": "{}"}}"#, first.hex(), power.hex()));
    ok(&mut h, &format!(r#"openpage {{"page": "{}"}}"#, first.hex()));
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    let row = {
        let r = h.state().panel.rows().iter().find(|r| r.id == first).expect("its row");
        project_panel::row_label(&r.number, &r.title)
    };
    let menu = |h: &mut H, label: &str| {
        h.get_by_label_contains(label).click_secondary();
        h.run_steps(3);
        h.get_by_label("New page here").click();
    };
    let ways: [(&str, &dyn Fn(&mut H)); 7] = [
        ("the Browser's button", &|h| h.get_by_label(project_panel::NEW_PAGE).click()),
        ("a folder's +", &|h| h.get_by_label(&project_panel::add_in_label("Power")).click()),
        ("a folder's menu", &|h| menu(h, "Folder Power")),
        ("a page's menu", &|h| menu(h, &row)),
        ("the + of the bottom bar", &|h| button(h, ecad_app::shell::status_bar::ADD_PAGE).click()),
        ("the Pages tab", &|h| {
            h.state_mut().shell.state.set_tab(Tab::Pages);
            h.run_steps(3);
            button(h, "Page").click();
        }),
        ("S", &by_key),
    ];
    let head0 = head(&mut h);
    let mut first = None;
    for (way, open) in ways {
        open(&mut h);
        h.run_steps(4);
        for id in [new_page::NUMBER, new_page::DESCRIPTION, new_page::TYPE, new_page::FOLDER] {
            assert!(h.query_by_id(id).is_some(), "{way}: {id}");
        }
        let b = shown(&h);
        let holds = (b.number.clone(), b.description.clone(), b.types[b.chosen].label.clone(), b.folder);
        assert!(!holds.0.is_empty() && !holds.1.is_empty() && holds.3 > 0, "{way}: {holds:?}");
        assert_eq!(&holds, first.get_or_insert_with(|| holds.clone()), "{way}: filled in as the others");
        press(&mut h, Key::Escape);
        assert!(h.state().dialogs.new_page.is_none(), "{way}: Esc leaves it");
    }
    assert_eq!(head(&mut h), head0, "and nothing is made");
}

#[test]
fn the_number_follows_the_folder_until_one_is_typed() {
    let (_tmp, mut h, _) = demo("new-page-number");
    let (panels, lists) = (folder(&mut h, "Panels", Some("200")), folder(&mut h, "Lists", None));
    for title in ["Plate", "Door"] {
        ok(&mut h, &format!(r#"newpage {{"title": "{title}", "folder": "{}"}}"#, panels.hex()));
    }
    h.state_mut().open_new_page(At::Folder(None));
    h.run_steps(4);
    let loose = shown(&h).number;
    pick(&mut h, new_page::FOLDER, "Panels");
    assert_eq!(shown(&h).number, "202");
    // A folder with no start number goes on from the page before it, here the last of Panels.
    pick(&mut h, new_page::FOLDER, "Lists");
    assert_eq!(shown(&h).number, "202");
    pick(&mut h, new_page::FOLDER, "No folder");
    assert_eq!(shown(&h).number, loose);
    type_over(&mut h, new_page::NUMBER, "950");
    pick(&mut h, new_page::FOLDER, "Lists");
    assert_eq!(shown(&h).number, "950", "a number typed stays");
    // Emptied, it follows again.
    type_over(&mut h, new_page::NUMBER, " ");
    pick(&mut h, new_page::FOLDER, "Panels");
    assert_eq!(shown(&h).number, "202");
    pick(&mut h, new_page::FOLDER, "Lists");
    let before = doc(&mut h).page_order().to_vec();
    press(&mut h, Key::Enter);
    assert_eq!(made(&mut h, &before), ("202".into(), "Schematic".into(), Some(lists)), "Enter after a list makes the page");
    let renumbered = doc(&mut h);
    let book = Book::of(&renumbered);
    ok(&mut h, "renumberpages {}");
    let d = doc(&mut h);
    let last = *book.order.last().unwrap();
    assert_eq!(Book::of(&d).number(&d, last), "202", "and Renumber leaves it");
}

#[test]
fn a_number_in_use_is_said_before_the_page_is_made() {
    let (_tmp, mut h, _) = demo("new-page-taken");
    let d = doc(&mut h);
    let used = Book::of(&d).number(&d, d.page_order()[1]);
    let head0 = head(&mut h);
    by_key(&mut h);
    type_over(&mut h, new_page::NUMBER, &used);
    let said = shown(&h).taken.expect("said in the box");
    assert!(said.contains(&used), "{said}");
    assert!(h.query_by_label_contains(&said).is_some(), "on the screen");
    press(&mut h, Key::Enter);
    assert!(h.state().dialogs.new_page.is_some(), "Enter makes nothing");
    assert_eq!(head(&mut h), head0);
    // The number has the keyboard again, picked.
    h.event(Event::Text("77".into()));
    h.run_steps(3);
    assert_eq!((shown(&h).number.as_str(), shown(&h).taken), ("77", None));
    let before = d.page_order().to_vec();
    press(&mut h, Key::Enter);
    assert_eq!(made(&mut h, &before).0, "77");
}

/// Every kind of page is offered, and makes its page, titled as the box says, in one step. One type to draw on and one report stand
/// for the others.
#[test]
fn every_kind_offered_makes_its_page() {
    // A project of one page: every frame of it is quick.
    let mut h = super::project_panel::build(super::project_panel::new_app(), None);
    h.state_mut().open_new_page(At::Folder(None));
    h.run_steps(3);
    let types = shown(&h).types;
    for &kind in <ecad_model::GenKind as ecad_model::Word>::ALL {
        let there = types.iter().any(|t| match t.makes {
            Makes::Generated { kind: k, .. } => k == kind,
            Makes::Report(_) => kind == ecad_model::GenKind::Report,
            Makes::Drawn | Makes::PanelLayout => false,
        });
        assert!(there, "{kind:?} is offered");
    }
    press(&mut h, Key::Escape);
    let same = |a: &Makes, b: &Makes| match (a, b) {
        (Makes::Report(_), Makes::Report(_)) => true,
        _ => a == b,
    };
    let first = |i: usize| !types[..i].iter().any(|t| same(&t.makes, &types[i].makes));
    for t in types.iter().enumerate().filter(|(i, t)| t.makes != Makes::PanelLayout && first(*i)).map(|(_, t)| t) {
        let before = doc(&mut h).page_order().to_vec();
        let head0 = head(&mut h);
        h.state_mut().open_new_page(At::Folder(None));
        h.run_steps(3);
        pick(&mut h, new_page::TYPE, &t.label);
        let title = shown(&h).description;
        create(&mut h);
        assert_eq!(head(&mut h), head0 + 1, "{}: one step", t.label);
        assert_eq!(made(&mut h, &before).1, title, "{}", t.label);
        let d = doc(&mut h);
        let new = d.page_order().iter().find(|p| !before.contains(p)).unwrap();
        let kind = d.pages()[new].kind;
        match t.makes {
            Makes::Generated { kind: k, .. } => assert_eq!(kind.generated_kind(), Some(k), "{}", t.label),
            Makes::Report(id) => assert_eq!(kind.report(), Some(id), "{}", t.label),
            Makes::Drawn | Makes::PanelLayout => assert_eq!(kind, PageKind::Drawn, "{}", t.label),
        }
        ok(&mut h, "u");
    }
}

#[test]
fn a_terminal_plan_asks_its_strip_and_a_panel_layout_its_location() {
    let (_tmp, mut h, _) = demo("new-page-asks");
    by_key(&mut h);
    assert!(h.query_by_id(new_page::STRIP).is_none() && h.query_by_id(new_page::LOCATION).is_none(), "asked only for their types");
    pick(&mut h, new_page::TYPE, "Report: Terminal plan");
    assert!(h.query_by_id(new_page::STRIP).is_some());
    pick(&mut h, new_page::STRIP, "-X01");
    assert_eq!(shown(&h).description, "Terminal plan -X01");
    let before = doc(&mut h).page_order().to_vec();
    create(&mut h);
    let d = doc(&mut h);
    let new = d.page_order().iter().find(|p| !before.contains(p)).unwrap();
    assert!(matches!(d.pages()[new].kind, PageKind::TerminalStrip { .. }), "{:?}", d.pages()[new].kind);

    // A location that has its layout page shows that page, and opens it.
    h.state_mut().open_new_page(At::Folder(None));
    h.run_steps(3);
    pick(&mut h, new_page::TYPE, "Panel layout");
    let b = shown(&h);
    let (at, there) = b.locations.iter().enumerate().find_map(|(i, l)| Some((i, l.made.clone()?))).expect("a layout page in the demo");
    let label = {
        let l = &b.locations[at];
        let designations =
            ecad_electrical::locations::designations::entries(&doc(&mut h), ecad_electrical::locations::designations::Aspect::Location);
        let e = designations.into_iter().find(|e| e.designation == l.tag).unwrap();
        e.description.map_or(l.tag.clone(), |d| format!("{} \u{b7} {d}", l.tag))
    };
    if b.location != at {
        pick(&mut h, new_page::LOCATION, &label);
    }
    let head0 = head(&mut h);
    create(&mut h);
    assert_eq!(head(&mut h), head0, "nothing is made");
    let d = doc(&mut h);
    let open = h.state().panel.active.expect("a page");
    assert_eq!(Book::of(&d).number(&d, open), there.number);
}

/// The box at 1920 × 1080, dark, as pictures.
#[test]
fn look_check_new_page() {
    let Some(out) = shots() else { return };
    let tmp = tempfile::Builder::new().prefix("ecad-look-new-page-").tempdir().unwrap();
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = crate::shell::look::window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    let power = folder(&mut h, "Power", Some("100"));
    let order = doc(&mut h).page_order().to_vec();
    for p in &order[..3] {
        ok(&mut h, &format!(r#"movepage {{"page": "{}", "folder": "{}"}}"#, p.hex(), power.hex()));
    }
    ok(&mut h, "renumberpages {}");
    h.state_mut().show_page(order[0]).unwrap();
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    h.state_mut().fit_sheet();
    h.run_steps(8);
    let take = |h: &H, name: &str| drop(crate::canvas::mouse::shot(h, &deltas, &out.join(name)));
    h.get_by_label(project_panel::NEW_PAGE).click();
    h.run_steps(6);
    take(&h, "new-page-opens.png");
    h.get_by_id(new_page::TYPE).click();
    h.run_steps(6);
    take(&h, "new-page-types.png");
    press(&mut h, Key::Escape);
    if h.state().dialogs.new_page.is_none() {
        h.state_mut().open_new_page(At::Folder(Some(power)));
        h.run_steps(4);
    }
    pick(&mut h, new_page::TYPE, "Report: Terminal plan");
    take(&h, "new-page-strip.png");
    pick(&mut h, new_page::TYPE, "Panel layout");
    take(&h, "new-page-panel-layout.png");
    pick(&mut h, new_page::TYPE, "Schematic");
    type_over(&mut h, new_page::NUMBER, "101");
    take(&h, "new-page-taken.png");
}

/// The demo's panel with its rails in the box, opened as on its page in Panels (docs/user/panel-layout.md, "Pages of rails").
pub(crate) fn on_the_panel(h: &mut H) -> Vec<ecad_model::PanelItemId> {
    let d = doc(h);
    let overview = d.enclosures().keys().find_map(|e| ecad_electrical::panel::page_of(&d, *e)).expect("the demo's panel");
    h.state_mut().show_page(overview).unwrap();
    h.state_mut().shell.state.set_tab(Tab::Layout);
    h.run_steps(6);
    let folder = h.state().panel.target_folder();
    h.state_mut().open_new_page(At::Folder(folder));
    h.run_steps(4);
    let b = shown(h);
    assert_eq!(b.types[b.chosen].makes, Makes::PanelLayout);
    b.locations[b.location].rails.iter().map(|r| r.id).collect()
}

fn crop(h: &mut H, p: PageId) -> Option<ecad_model::objects::panel::Crop> {
    match doc(h).pages()[&p].kind {
        PageKind::PanelLayout { view, .. } => view.crop(),
        _ => panic!("no panel page"),
    }
}

#[test]
fn a_page_of_the_rails_ticked() {
    use ecad_model::objects::panel::Crop;
    let (_tmp, mut h, _) = demo("new-page-rails");
    let rails = on_the_panel(&mut h);
    assert!(rails.len() >= 2, "{rails:?}");
    let before = doc(&mut h).pages().len();
    for r in &rails[..2] {
        h.get_by_id(&format!("{}.{}", new_page::RAIL, r.hex())).click();
        h.run_steps(3);
    }
    create(&mut h);
    let page = h.state().panel.active.unwrap();
    assert_eq!(doc(&mut h).pages().len(), before + 1);
    assert_eq!(crop(&mut h, page), Some(Crop::Rails { first: rails[0], last: rails[1] }));
    // The same rails again: their page opens, and none is made.
    on_the_panel(&mut h);
    for r in &rails[..2] {
        h.get_by_id(&format!("{}.{}", new_page::RAIL, r.hex())).click();
        h.run_steps(3);
    }
    button(&h, "Open page");
    create(&mut h);
    assert_eq!((h.state().panel.active, doc(&mut h).pages().len()), (Some(page), before + 1));
}

#[test]
fn a_page_of_an_area_of_the_plate() {
    use ecad_model::objects::panel::{Crop, FacePt};
    let (_tmp, mut h, _) = demo("new-page-area");
    on_the_panel(&mut h);
    let before = doc(&mut h).pages().len();
    h.get_by_id(new_page::AREA).click();
    h.run_steps(3);
    let corner = |c: &str| format!("{}.{c}", new_page::AREA);
    type_over(&mut h, &corner("x1"), "99999");
    h.get_by_id(new_page::CREATE).click();
    h.run_steps(3);
    assert_eq!(doc(&mut h).pages().len(), before, "it runs off the plate");
    for (c, text) in [("x0", "10"), ("y0", "20"), ("x1", "110"), ("y1", "15 cm")] {
        type_over(&mut h, &corner(c), text);
    }
    h.get_by_id(new_page::CREATE).click();
    h.run_steps(3);
    assert_eq!(doc(&mut h).pages().len(), before, "that is no length here");
    type_over(&mut h, &corner("y1"), "150");
    create(&mut h);
    let page = h.state().panel.active.unwrap();
    assert_eq!(crop(&mut h, page), Some(Crop::Rect { lo: FacePt::new(10.0, 20.0), hi: FacePt::new(110.0, 150.0) }));
}
