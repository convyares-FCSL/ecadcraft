//! The Page card on the demo: a page's own fields first, its type and folder changed there, then its defaults in groups. The guide:
//! docs/user/properties.md, "A page".

use ecad_app::inspector::{page_fields, section_name};
use ecad_app::pages::project_panel::Action;
use ecad_app::shell::cards::Card;
use ecad_app::shell::sure::{DIALOG, NO, YES};
use ecad_model::document::book::{Book, folder_of};
use ecad_model::{Document, PageId, PageKind};
use eframe::egui::{Key, vec2};
use egui_kittest::kittest::NodeT;

use super::tabs::only;
use crate::common::{ById, has_key};
use crate::pages::new_page_on_the_demo::{folder, pick, press, type_over};
use crate::pages::project_panel::{doc, head, ok, shots};
use crate::shell::on_the_demo::{H, demo};

/// The ids of This page's rows, top to bottom.
const ROWS: [&str; 7] = [
    "ecad.props.page.number",
    "ecad.props.page.title",
    "ecad.props.page.location",
    "ecad.props.page.function",
    "ecad.props.page.sheet",
    page_fields::TYPE,
    page_fields::FOLDER,
];

fn page_of(d: &Document, is: impl Fn(PageKind) -> bool) -> PageId {
    d.page_order().iter().copied().find(|p| is(d.pages()[p].kind)).expect("such a page in the demo")
}

/// A page to draw on with wires on it.
fn schematic(d: &Document) -> PageId {
    d.page_order().iter().copied().find(|p| d.pages()[p].kind == PageKind::Drawn && d.routes_on(*p).next().is_some()).expect("a drawn page")
}

/// `page` on screen with nothing selected, only the Page card open and its sections as they start (Auto-collapse folds the
/// others when one is opened).
fn show(h: &mut H, page: PageId) {
    h.state_mut().show_page(page).unwrap();
    h.state_mut().cad.session.set_selection(Vec::new());
    h.state_mut().settings.inspector.folded = Default::default();
    h.run_steps(4);
    only(h, Card::Page);
}

/// Where each of `ids` stands, all of them shown.
fn tops(h: &H, ids: &[&str]) -> Vec<f32> {
    ids.iter().map(|id| h.query_by_id(id).unwrap_or_else(|| panic!("{id} is shown")).rect().top()).collect()
}

fn in_order(h: &H, ids: &[&str]) {
    let at = tops(h, ids);
    assert!(at.windows(2).all(|w| w[0] < w[1]), "{ids:?}: {at:?}");
}

fn section(h: &H, id: &str) -> bool {
    has_key(h, &section_name(id))
}

/// The words of the box or value `id`.
fn value(h: &H, id: &str) -> String {
    let n = h.get_by_id(id);
    let n = n.accesskit_node();
    n.value().or_else(|| n.label()).unwrap_or_default()
}

fn type_in(h: &mut H, id: &str, text: &str) {
    type_over(h, id, text);
    press(h, Key::Enter);
}

#[test]
fn every_page_says_what_it_is_first_and_its_defaults_in_groups_last() {
    let (_tmp, mut h, _) = demo("page-card");
    h.set_size(vec2(1920.0, 1400.0));
    let d = doc(&mut h);
    show(&mut h, schematic(&d));
    let groups = ["page-texts", "page-wires", "page-tables", "page-frame"].map(section_name);
    in_order(&h, &ROWS.into_iter().chain(groups.iter().map(String::as_str)).collect::<Vec<_>>());
    assert!(!section(&h, "page-plan"), "a terminal plan's defaults are on a terminal plan");
    // The type stands once, and each default in one group.
    for id in ["page-wires", "page-tables", "page-frame"] {
        h.get_by_id(&section_name(id)).click();
        h.run_steps(3);
        assert!(!has_key(&h, "ecad.inspector.style.page.type") && !has_key(&h, "ecad.inspector.text.tag.show"), "{id}");
        let own = match id {
            "page-wires" => "ecad.inspector.text.wire_label.show",
            "page-tables" => "ecad.inspector.text.table_header.show",
            _ => "ecad.inspector.style.print.frame.style",
        };
        assert!(has_key(&h, own), "{id}: {own}");
        h.get_by_id(&section_name(id)).click();
        h.run_steps(3);
    }

    show(&mut h, page_of(&d, |k| matches!(k, PageKind::PanelLayout { .. })));
    in_order(&h, &ROWS.into_iter().chain([section_name("page-frame").as_str()]).collect::<Vec<_>>());
    let place = h.state().settings.inspector.page_place.clone().unwrap();
    assert!(place.types.iter().all(|(_, words)| words == "Panel layout"), "{:?}", place.types);
    assert!(!section(&h, "page-texts") && !section(&h, "page-wires"), "nothing is drawn on it by hand");

    show(&mut h, page_of(&d, |k| k.report().is_some()));
    in_order(&h, &ROWS.into_iter().chain([section_name("page-frame").as_str()]).collect::<Vec<_>>());
    assert!(section(&h, "page.report") && !section(&h, "page.sheet"), "what the report shows, and the type nowhere else");
    let place = h.state().settings.inspector.page_place.clone().unwrap();
    assert!(place.types.iter().all(|(_, words)| words.starts_with("Report: ")), "{:?}", place.types);

    show(&mut h, page_of(&d, |k| k.generated_kind() == Some(ecad_model::GenKind::TerminalBlocks)));
    assert!(section(&h, "page-plan"));
}

/// docs/user/pages.md, "Texts of a page": a tick is the page's own and says so, Reset gives the project's value back.
#[test]
fn a_pages_ticks_turn_its_texts_off_and_say_where_that_comes_from() {
    let (_tmp, mut h, _) = demo("page-ticks");
    h.set_size(vec2(1920.0, 1400.0));
    let page = schematic(&doc(&mut h));
    show(&mut h, page);
    h.get_by_id(&section_name("page-texts")).click();
    h.run_steps(3);
    let set = |h: &mut H, key: &str| {
        let row = h.state().settings.inspector.rows.iter().find(|r| r.key == key).unwrap();
        row.from == ecad_model::registry::Source::Page
    };
    for kind in ["tag", "description", "reference", "manufacturer", "manufacturer_part_no", "device_location", "function", "point_label"] {
        let key = format!("text.{kind}.show");
        let (tick, reset) = (format!("ecad.inspector.{key}"), format!("ecad.inspector.reset.{key}"));
        assert!(has_key(&h, &format!("ecad.origin.{key}")) && !has_key(&h, &reset), "{key}");
        h.get_by_id(&tick).click();
        h.run_steps(4);
        assert!(set(&mut h, &key) && has_key(&h, &reset), "{key} is the page's own");
        let row = h.state().settings.inspector.rows.iter().find(|r| r.key == key).cloned().unwrap();
        assert!(!row.on, "{key}: {row:?}");
        h.get_by_id(&reset).click();
        h.run_steps(4);
        assert!(!set(&mut h, &key), "{key} is the project's again");
    }
    h.get_by_id("ecad.inspector.text.tag.form.full tag").click();
    h.run_steps(4);
    assert!(set(&mut h, "text.tag.form"));
}

#[test]
fn a_pages_number_and_description_are_typed_on_every_kind_of_page() {
    let (_tmp, mut h, _) = demo("page-card-typed");
    h.set_size(vec2(1920.0, 1400.0));
    let d = doc(&mut h);
    let pages = [
        schematic(&d),
        page_of(&d, |k| matches!(k, PageKind::PanelLayout { .. })),
        page_of(&d, |k| k.report().is_some()),
        page_of(&d, |k| k.generated_kind() == Some(ecad_model::GenKind::TerminalBlocks)),
    ];
    for (i, page) in pages.into_iter().enumerate() {
        show(&mut h, page);
        let (number, words) = (format!("9{i}0"), format!("Described {i}"));
        let before = head(&mut h);
        type_in(&mut h, ROWS[0], &number);
        type_in(&mut h, ROWS[1], &words);
        let d = doc(&mut h);
        assert_eq!((Book::of(&d).number(&d, page), d.pages()[&page].title.to_string()), (number, words));
        assert_eq!(head(&mut h), before + 2, "one step each");
    }
}

#[test]
fn a_folder_picked_is_the_move_the_browser_makes() {
    let (_tmp, mut h, _) = demo("page-card-folder");
    let motors = folder(&mut h, "Motors", Some("300"));
    let page = schematic(&doc(&mut h));
    show(&mut h, page);
    let state = |h: &mut H| {
        let d = doc(h);
        (d.page_order().to_vec(), folder_of(&d, page), Book::of(&d).number(&d, page))
    };
    let (was, before) = (state(&mut h), head(&mut h));
    pick(&mut h, page_fields::FOLDER, "Motors");
    let moved = state(&mut h);
    assert_eq!((moved.1, head(&mut h)), (Some(motors), before + 1), "one step");
    assert_eq!(value(&h, page_fields::FOLDER), "Motors");
    ok(&mut h, "u");
    assert_eq!(state(&mut h), was);
    h.state_mut().panel_action(Action::MoveInto { pages: vec![page], folder: Some(motors), index: None });
    assert_eq!(state(&mut h), moved, "the Browser's move leaves the same");
}

#[test]
fn a_type_is_one_the_page_can_be_and_a_loss_is_said_first() {
    let (_tmp, mut h, _) = demo("page-card-type");
    let page = schematic(&doc(&mut h));
    show(&mut h, page);
    let types: Vec<String> = h.state().settings.inspector.page_place.as_ref().unwrap().types.iter().map(|t| t.1.clone()).collect();
    assert_eq!(types, ["Schematic", "Network", "Single-line", "Plain"]);
    let stored = |h: &mut H| doc(h).pages()[&page].page_type.as_ref().map(|t| t.text());
    let before = head(&mut h);
    pick(&mut h, page_fields::TYPE, "Single-line");
    assert!(!has_key(&h, DIALOG), "nothing is lost, so nothing is asked");
    assert_eq!((stored(&mut h).as_deref(), head(&mut h)), (Some("singleline"), before + 1));
    // The type its kind gives is kept as no type of its own.
    pick(&mut h, page_fields::TYPE, "Schematic");
    assert_eq!((stored(&mut h), head(&mut h)), (None, before + 2));

    pick(&mut h, page_fields::TYPE, "Plain");
    assert!(has_key(&h, DIALOG), "Plain leaves its devices and wires out");
    assert_eq!((stored(&mut h), head(&mut h)), (None, before + 2), "said before it is made");
    h.get_by_id(NO).click();
    h.run_steps(4);
    assert_eq!((stored(&mut h), value(&h, page_fields::TYPE).as_str()), (None, "Schematic"));
    pick(&mut h, page_fields::TYPE, "Plain");
    h.get_by_id(YES).click();
    h.run_steps(4);
    assert_eq!((stored(&mut h).as_deref(), head(&mut h)), (Some("plain"), before + 3));

    // An empty page has nothing to lose.
    ok(&mut h, r#"newpage {"title": "Notes"}"#);
    let empty = h.state().panel.active.unwrap();
    show(&mut h, empty);
    pick(&mut h, page_fields::TYPE, "Plain");
    assert!(!has_key(&h, DIALOG));
    assert_eq!(doc(&mut h).pages()[&empty].page_type.as_ref().map(|t| t.text()).as_deref(), Some("plain"));
}

/// With more rows than the card has room for, its scroll bar stands clear of the rows at the smallest window: right of each.
#[test]
fn the_scroll_bar_stands_clear_of_the_page_s_rows() {
    let (_tmp, mut h, _) = demo("page-scroll-bar");
    h.set_size(vec2(1366.0, 768.0));
    let page = schematic(&doc(&mut h));
    show(&mut h, page);
    h.get_by_id(&section_name("page-wires")).click();
    // The pointer over the card, where the bar shows.
    let at = h.get_by_id(&section_name("page-wires")).rect().center();
    h.event(eframe::egui::Event::PointerMoved(at));
    h.run_steps(20);
    // What is painted at the card's rows: right of where their names start.
    let left = h.get_by_id(&section_name("page-wires")).rect().left();
    let painted: Vec<eframe::egui::Rect> = h
        .output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            eframe::egui::Shape::Rect(r) if r.rect.left() > left && c.clip_rect.contains(r.rect.center()) => Some(r.rect),
            _ => None,
        })
        .collect();
    let bar = painted.iter().filter(|r| r.width() < 10.0 && r.height() > 100.0).map(|r| r.left()).fold(f32::INFINITY, f32::min);
    assert!(bar.is_finite(), "the rows run on below the card, so it has a scroll bar");
    let right = painted.iter().filter(|r| r.width() > 20.0 && r.height() < 40.0).map(|r| r.right()).fold(0.0, f32::max);
    assert!(right > at.x, "the rows' boxes");
    assert!(bar >= right + 1.0, "the bar starts at {bar}, a box ends at {right}");
}

/// The card on a drawn page, a panel layout page and a report page, its groups shut and one open, dark, as pictures.
#[test]
fn look_check_page_properties() {
    let Some(out) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (w, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let tmp = tempfile::Builder::new().prefix("ecad-look-page-card-").tempdir().unwrap();
        let path = crate::checks::ui::demo_file(tmp.path());
        let deltas = crate::canvas::mouse::Deltas::default();
        let mut h = crate::shell::look::window(w, high, deltas.clone());
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(4);
        let page = schematic(&doc(&mut h));
        let power = folder(&mut h, "Power", None);
        ok(&mut h, &format!(r#"movepage {{"page": "{}", "folder": "{}"}}"#, page.hex(), power.hex()));
        let d = doc(&mut h);
        for (name, page, group) in [
            ("drawn", page, "page-wires"),
            ("panel-layout", page_of(&d, |k| matches!(k, PageKind::PanelLayout { .. })), "page-frame"),
            ("report", page_of(&d, |k| k.report().is_some()), "page-frame"),
        ] {
            show(&mut h, page);
            h.state_mut().fit_sheet();
            h.run_steps(8);
            let take = |h: &H, what: &str| drop(crate::canvas::mouse::shot(h, &deltas, &out.join(format!("{name}-{what}-{high}.png"))));
            take(&h, "shut");
            // Room for the group under them.
            if name == "report" {
                for above in ["page", "page.report"] {
                    h.get_by_id(&section_name(above)).click();
                    h.run_steps(4);
                }
            }
            h.get_by_id(&section_name(group)).click();
            h.run_steps(8);
            take(&h, "open");
        }
        if high > 1000.0 {
            show(&mut h, page);
            h.get_by_id(page_fields::TYPE).click();
            h.run_steps(6);
            drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("type-list.png")));
            press(&mut h, Key::Escape);
            pick(&mut h, page_fields::TYPE, "Plain");
            h.run_steps(4);
            drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("type-plain-asks.png")));
        }
    }
}
