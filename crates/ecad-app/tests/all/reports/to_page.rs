//! Add to project and Update page from Wiring ▸ Wires on the demo (docs/user/reports.md, "From a list to its page"): what is
//! chosen on the list goes on the page when it is put there, and never by itself. Pictures are written when
//! `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::cables::list as cables;
use ecad_app::reports::report_choices as choices;
use ecad_app::reports::to_page::{Aspect, CANCEL, GO, NOTE, PUSH};
use ecad_app::shell::{ListsView, Workspace};
use ecad_app::wires::list as wires;
use ecad_electrical::reports::kept::{ReportModels, RowsOf};
use ecad_model::objects::report::{CABLE_LIST, CableColumn, Lists, Place, Test, WIRE_LIST, WireColumn, report};
use ecad_model::{Document, PageId, WireId};
use ecad_widgets::table::{ColumnId, Dir};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use crate::pages::project_workspace::{H, harness, show};
use crate::shell::on_the_demo::{ribbon, ribbon_greyed};

/// The demo, with the Wires list shown.
fn wires_list(dir: &std::path::Path, deltas: &Deltas) -> H {
    let mut h = harness(deltas.clone());
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    show(&mut h, ListsView::Wires);
    h
}

/// The demo with the Cables list shown, and three more cables: two of them with a length, and one from +CP1 to +CP8.
fn cables_list(dir: &std::path::Path, deltas: &Deltas) -> H {
    let mut h = wires_list(dir, deltas);
    run(&mut h, "designationadd", json!({"aspect": "location", "tag": "+CP8", "description": "Pump house"}));
    for (tag, maker, length, to) in
        [("-W50", "Copperline", Some(9), "+CP8"), ("-W51", "Copperline", Some(70), "+CP1"), ("-W52", "Fieldbus Co", None, "+CP1")]
    {
        run(&mut h, "cablenew", json!({"tag": tag, "manufacturer": maker, "from": {"location": "+CP1"}, "to": {"location": to}}));
        if let Some(m) = length {
            run(&mut h, "cableedit", json!({"cable": tag, "set": {"length": m}}));
        }
    }
    // The demo has a page of the cable schedule: without it, to start with none.
    let d = doc(&mut h);
    for p in d.page_order().iter().filter(|p| d.pages()[p].kind.report().is_some()) {
        run(&mut h, "deletepage", json!({"page": p.hex()}));
    }
    show(&mut h, ListsView::Cables);
    h.run_steps(4);
    h
}

fn cables_view(h: &mut H) -> &mut cables::CablesView {
    &mut h.state_mut().dialogs.reports.as_mut().unwrap().cables
}

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(3);
    r
}

fn view(h: &mut H) -> &mut wires::WiresView {
    &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires
}

fn search(h: &mut H, words: &str) {
    view(h).table.query = words.into();
    h.run_steps(4);
}

fn sort(h: &mut H, by: ColumnId, dir: Dir) {
    let v = view(h);
    v.table.view.set_sort(&v.source, Some((by, dir)));
    h.run_steps(2);
}

fn group(h: &mut H, by: &str) {
    let n = wires::GROUPS.iter().position(|g| *g == by).unwrap();
    view(h).set_group(n);
    h.run_steps(2);
}

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(20);
    h.get_by_id(id).click();
    h.run_steps(4);
    if id == GO {
        let left = h.state().dialogs.to_page.as_ref().map(|d| d.error.clone());
        assert_eq!(left, None, "the box closes");
    }
}

/// The wires the list shows, in order, but for a busbar's runs, which are no wires to connect.
fn on_screen(h: &mut H) -> Vec<WireId> {
    let d = doc(h);
    let v = view(h);
    let keys = v.table.view.visible_keys();
    keys.into_iter().map(|k| v.source.ids[k]).filter(|w| d.wires()[w].busbar.is_none()).collect()
}

/// The wires page `page` lists, in order.
fn on_page(d: &Document, page: PageId) -> Vec<WireId> {
    let o = ReportModels::build_with(d, &ecad_engine::styles::draw::LOOK);
    let RowsOf::Wires(_, wires) = o.listed(d, d.pages()[&page].kind.report().unwrap()).unwrap().of.clone() else { panic!("a list of wires") };
    wires
}

/// The pages of the book that show a wire list.
fn list_pages(d: &Document) -> Vec<PageId> {
    let wires = |p: &PageId| d.pages()[p].kind.report().and_then(|id| report(d, id)).is_some_and(|r| matches!(r.lists, Lists::Wires(_)));
    d.page_order().iter().copied().filter(wires).collect()
}

fn steps(h: &mut H) -> usize {
    let p = h.state().project().cloned().unwrap();
    p.read(&mut h.state_mut().cad.session, |p, _| p.change_count()).unwrap() as usize
}

/// The list as chosen and the page it is added to show the same wires in the same order, whatever is chosen: a search of any
/// column (a cable's name finds its cores), a sort by a length or a size as numbers with the blanks last, and each grouping.
#[test]
fn what_is_on_screen_is_what_the_page_shows() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-same-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    let loose: Vec<WireId> = {
        let d = doc(&mut h);
        d.wires().iter().filter(|(w, x)| x.busbar.is_none() && d.cables_of(**w).is_empty()).map(|(w, _)| *w).take(3).collect()
    };
    for (w, m) in loose.iter().zip(["0.8", "0.75", "12"]) {
        run(&mut h, "setprop", json!({"wire": w.hex(), "key": "length", "value": m}));
    }
    h.run_steps(5);
    let choices = [
        ("", wires::LENGTH, Dir::Asc, "None"),
        ("", wires::LENGTH, Dir::Desc, "Page"),
        ("W01", wires::SIZE, Dir::Asc, "Cable"),
        ("k01", wires::FROM, Dir::Desc, "Potential"),
    ];
    for (words, by, dir, under) in choices {
        search(&mut h, words);
        sort(&mut h, by, dir);
        group(&mut h, under);
        let shown = on_screen(&mut h);
        assert!(shown.len() > 1, "{words} finds wires");
        h.state_mut().open_to_page(false);
        h.run_steps(3);
        click(&mut h, GO);
        assert!(h.state().dialogs.to_page.is_none(), "{:?}", h.state().dialogs.to_page);
        let d = doc(&mut h);
        let page = *list_pages(&d).last().unwrap();
        assert_eq!(on_page(&d, page), shown, "{words} by {by:?} under {under}");
        show(&mut h, ListsView::Wires);
    }
    // The three lengths typed come first, as numbers.
    search(&mut h, "");
    sort(&mut h, wires::LENGTH, Dir::Asc);
    group(&mut h, "None");
    assert_eq!(on_screen(&mut h)[..3], [loose[1], loose[0], loose[2]]);
}

/// With nothing chosen the page is added at once and is the ready-made list; the search, the sort and the group change no
/// page, and a column hidden here stays on it.
#[test]
fn nothing_chosen_adds_the_page_at_once_and_the_list_changes_no_page() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-plain-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    group(&mut h, "None");
    assert!(h.query_by_id(NOTE).is_none());
    click(&mut h, PUSH);
    assert!(h.state().dialogs.to_page.is_none(), "no box");
    let d = doc(&mut h);
    let page = *list_pages(&d).first().unwrap();
    assert_eq!(d.pages()[&page].kind.report(), Some(WIRE_LIST));
    assert!(d.reports().is_empty());
    show(&mut h, ListsView::Wires);
    assert!(h.query_by_id(NOTE).is_none(), "the page shows the list as it is");
    let (before, all) = (steps(&mut h), on_page(&d, page));
    search(&mut h, "K01");
    sort(&mut h, wires::SIZE, Dir::Desc);
    group(&mut h, "Cable");
    assert_eq!(steps(&mut h), before, "nothing is recorded");
    let d = doc(&mut h);
    assert_eq!(on_page(&d, page), all);
    assert!(h.query_by_id(NOTE).is_some(), "the page shows other choices, and the list says so");
}

/// Update page: one step, for the page picked alone. Its place stays, a choice whose tick is off stays as the page has it, and
/// the ready-made list and every other page are as they were.
#[test]
fn update_page_changes_the_page_picked_and_no_other() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-update-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    let page = |h: &mut H, params: Value| PageId::parse(run(h, "newpage", params)["page"].as_str().unwrap()).unwrap();
    let one = page(&mut h, json!({"report": "Wire list"}));
    let two = page(&mut h, json!({"new_report": {"where": {"location": "+CP1"}, "sort": [{"field": "to"}]}}));
    show(&mut h, ListsView::Wires);
    search(&mut h, "K01");
    sort(&mut h, wires::SIZE, Dir::Asc);
    group(&mut h, "Potential");
    h.state_mut().open_to_page(true);
    h.run_steps(3);
    // Both are offered; the second is picked, and its sort is kept.
    let d = h.state_mut().dialogs.to_page.as_mut().unwrap();
    assert_eq!(d.pages.pages.iter().map(|p| p.page).collect::<Vec<_>>(), [one, two]);
    d.page = 1;
    h.run_steps(2);
    click(&mut h, Aspect::Sort.tick());
    let before = doc(&mut h);
    click(&mut h, GO);
    let d = doc(&mut h);
    assert_eq!(on_page(&d, one), on_page(&before, one));
    assert_eq!(d.pages()[&one].kind.report(), Some(WIRE_LIST));
    let of = |d: &Document, page: PageId| d.reports()[&d.pages()[&page].kind.report().unwrap()].clone();
    let after = of(&d, two);
    assert!(matches!(after.place, Place::Location(_)), "the place is the page's own");
    let Lists::Wires(c) = &after.lists else { panic!("a list of wires") };
    assert_eq!(c.sort.iter().map(|s| s.field).collect::<Vec<_>>(), [WireColumn::To]);
    assert_eq!((c.filter.len(), c.group.as_ref().map(|g| g.field)), (1, Some(WireColumn::Potential)));
    // A page of the ready-made list gets a report of its own.
    h.state_mut().open_to_page(true);
    h.run_steps(3);
    h.state_mut().dialogs.to_page.as_mut().unwrap().page = 0;
    h.run_steps(2);
    click(&mut h, GO);
    let d = doc(&mut h);
    assert!(d.pages()[&one].kind.report() != Some(WIRE_LIST) && !d.reports().contains_key(&WIRE_LIST));
    assert_eq!(on_page(&d, one), on_screen(&mut h));
    // One undo takes back the page's report and its choices.
    run(&mut h, "undo", json!({}));
    let d = doc(&mut h);
    assert_eq!((d.pages()[&one].kind.report(), d.reports().len()), (Some(WIRE_LIST), 1));
}

/// The note names the page and what differs, opens the page, and goes once they agree. The grouping the list opens with is not
/// a choice of the person's.
#[test]
fn the_note_goes_once_the_page_and_the_list_agree() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-note-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    let page = run(&mut h, "newpage", json!({"report": "Wire list"}));
    show(&mut h, ListsView::Wires);
    assert!(h.query_by_id(NOTE).is_none());
    sort(&mut h, wires::SIZE, Dir::Asc);
    let words = h.get_by_id(NOTE).accesskit_node().label().unwrap_or_default();
    assert_eq!(words, format!("Page {} shows a different sort", page["number"].as_str().unwrap()));
    click(&mut h, NOTE);
    assert_eq!(h.state().panel.active.map(|p| p.hex()).as_deref(), page["page"].as_str());
    show(&mut h, ListsView::Wires);
    click(&mut h, PUSH);
    click(&mut h, GO);
    show(&mut h, ListsView::Wires);
    assert!(h.query_by_id(NOTE).is_none());
}

/// A sort or a search that only the screen has is said in the box and left out of the page.
#[test]
fn what_only_the_screen_has_is_said_and_left_out() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-status-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    group(&mut h, "None");
    sort(&mut h, ecad_app::checks::column::CHECKS, Dir::Asc);
    click(&mut h, PUSH);
    let d = h.state().dialogs.to_page.as_ref().expect("the box says it");
    assert!(d.lines().is_empty() && d.left_out.len() == 1 && d.left_out[0].contains("Checks"), "{:?}", d.left_out);
    click(&mut h, CANCEL);
    let v = view(&mut h);
    v.table.view.set_sort(&v.source, None);
    search(&mut h, "\u{2713}");
    assert!(on_screen(&mut h).len() > 1, "the tick of a wire that is fine");
    click(&mut h, PUSH);
    let d = h.state().dialogs.to_page.as_ref().unwrap();
    assert!(d.left_out.len() == 1 && d.left_out[0].contains("Rating"), "{:?}", d.left_out);
}

/// Properties of the page: a new place, a filter line, a sort and a group, each one change of the page alone; the list keeps
/// its own.
#[test]
fn the_pages_properties_change_the_page_and_not_the_list() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-properties-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    sort(&mut h, wires::SIZE, Dir::Asc);
    let chosen = view(&mut h).chosen();
    let page = PageId::parse(run(&mut h, "newpage", json!({"new_report": {}}))["page"].as_str().unwrap()).unwrap();
    show(&mut h, ListsView::Wires);
    click(&mut h, NOTE);
    click(&mut h, choices::FILTER_VALUE);
    h.get_by_id(choices::FILTER_VALUE).type_text("K1");
    h.run_steps(2);
    click(&mut h, choices::FILTER_ADD);
    let now = |h: &mut H| {
        let d = doc(h);
        let Lists::Wires(c) = d.reports()[&d.pages()[&page].kind.report().unwrap()].lists.clone() else { panic!("a list of wires") };
        c
    };
    assert_eq!(now(&mut h).filter.len(), 1);
    click(&mut h, &format!("{}.0", choices::REVERSED));
    assert!(now(&mut h).sort[0].descending);
    click(&mut h, &format!("{}.0", choices::FILTER_REMOVE));
    assert!(now(&mut h).filter.is_empty());
    assert_eq!(view(&mut h).chosen(), chosen);
}

/// On a wire list page the ribbon's Columns, Group and Filter go to their line in the page's Properties, unfolded; a line
/// that asks for blanks needs no value. A page of another list has them greyed.
#[test]
fn the_ribbon_goes_to_the_pages_choices() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-ribbon-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    let page = PageId::parse(run(&mut h, "newpage", json!({"new_report": {}}))["page"].as_str().unwrap()).unwrap();
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    for (button, line) in [("Columns", choices::COLUMNS), ("Group", choices::GROUP), ("Filter", choices::FILTER_COLUMN)] {
        h.state_mut().settings.inspector.folded.set_folded("page.report", false, true);
        ribbon(&mut h, button);
        assert!(h.get_by_id(line).accesskit_node().is_focused(), "{button}");
    }
    click(&mut h, choices::FILTER_TEST);
    h.get_by_label("is blank").click();
    h.run_steps(4);
    click(&mut h, choices::FILTER_ADD);
    let d = doc(&mut h);
    let Lists::Wires(c) = &d.reports()[&d.pages()[&page].kind.report().unwrap()].lists else { panic!("a list of wires") };
    assert_eq!(c.filter.iter().map(|l| &l.test).collect::<Vec<_>>(), [&Test::IsBlank]);
    run(&mut h, "newpage", json!({"generated": "network"}));
    assert!(ribbon_greyed(&h, "Columns") && ribbon_greyed(&h, "Group") && ribbon_greyed(&h, "Filter"));
}

/// The head says how many of the wires a search shows, the first page is titled as the list is, and a choice the list has not
/// but the page has is said as what the page will do.
#[test]
fn the_count_the_title_and_the_choices_taken_off_are_said() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-words-").tempdir().unwrap();
    let mut h = wires_list(tmp.path(), &Deltas::default());
    let all = view(&mut h).counts().0;
    search(&mut h, "K01");
    let shown = view(&mut h).table.view.item_count();
    assert!(shown < all && h.query_by_label(&format!("{shown} of {all} wires")).is_some());
    group(&mut h, "Potential");
    let title = |h: &mut H| {
        let d = doc(h);
        d.pages()[list_pages(&d).last().unwrap()].title.to_string()
    };
    for wanted in ["Wire list", "Wire list 2"] {
        h.state_mut().open_to_page(false);
        h.run_steps(3);
        click(&mut h, GO);
        assert_eq!(title(&mut h), wanted);
        show(&mut h, ListsView::Wires);
    }
    search(&mut h, "");
    assert!(h.query_by_label(&format!("{all} wires")).is_some());
    group(&mut h, "None");
    click(&mut h, PUSH);
    let lines = h.state().dialogs.to_page.as_ref().unwrap().lines();
    let said = |a| lines.iter().find(|(x, _)| *x == a).map(|(_, w)| w.as_str());
    assert_eq!(said(Aspect::Search), Some("none, the page shows all of them"));
    assert_eq!(said(Aspect::Group), Some("none, the page has no headings"));
}

/// The pictures of the box, of Update page on the ribbon with the note, and of the page's Properties.
#[test]
fn pictures_of_the_list_and_its_page() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-shots-").tempdir().unwrap();
    let deltas = Deltas::default();
    let mut h = wires_list(tmp.path(), &deltas);
    search(&mut h, "K01");
    sort(&mut h, wires::FROM, Dir::Asc);
    click(&mut h, PUSH);
    take(&h, &deltas, "rep10-box.png");
    click(&mut h, GO);
    show(&mut h, ListsView::Wires);
    search(&mut h, "");
    take(&h, &deltas, "rep10-note.png");
    click(&mut h, PUSH);
    take(&h, &deltas, "rep10-update-box.png");
    click(&mut h, CANCEL);
    click(&mut h, NOTE);
    take(&h, &deltas, "rep10-page-properties.png");
    // The Cables list, with a search, and its box.
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-shots-").tempdir().unwrap();
    let mut h = cables_list(tmp.path(), &deltas);
    h.get_by_id(cables::FILTER).click();
    h.run_steps(2);
    h.get_by_id(cables::FILTER).type_text("copperline");
    h.run_steps(4);
    click(&mut h, PUSH);
    take(&h, &deltas, "rep10-cables-box.png");
    click(&mut h, GO);
    show(&mut h, ListsView::Cables);
    h.run_steps(4);
    take(&h, &deltas, "rep10-cables-list.png");
}

/// The Cables list goes to its page as the Wires list does: added at once with nothing chosen, a note when the list shows
/// other choices, and Update page. The search finds a cable by its manufacturer, a column the list has not; the columns the
/// list has not stay on the page.
#[test]
fn the_cable_list_goes_to_its_page() {
    let tmp = tempfile::Builder::new().prefix("ecad-to-page-cables-").tempdir().unwrap();
    let mut h = cables_list(tmp.path(), &Deltas::default());
    assert!(h.query_by_id(NOTE).is_none());
    click(&mut h, PUSH);
    assert!(h.state().dialogs.to_page.is_none(), "nothing is chosen, so there is no box");
    let d = doc(&mut h);
    let page = *d.page_order().last().unwrap();
    assert_eq!(d.pages()[&page].kind.report(), Some(CABLE_LIST));
    show(&mut h, ListsView::Cables);
    assert!(h.query_by_id(NOTE).is_none(), "the page shows the list as it is");
    h.get_by_id(cables::FILTER).click();
    h.run_steps(2);
    h.get_by_id(cables::FILTER).type_text("copperline");
    h.run_steps(4);
    let v = cables_view(&mut h);
    v.table.view.set_sort(&v.source, Some((cables::LENGTH, Dir::Desc)));
    v.table.columns_open = true;
    h.run_steps(3);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Cores").click();
    h.run_steps(2);
    cables_view(&mut h).table.columns_open = false;
    h.run_steps(3);
    let shown = |h: &mut H| {
        let v = cables_view(h);
        v.table.view.visible_keys().into_iter().map(|k| v.ids[k]).collect::<Vec<_>>()
    };
    let on_list = shown(&mut h);
    assert_eq!(on_list.len(), 2);
    let words = h.get_by_id(NOTE).accesskit_node().label().unwrap_or_default();
    assert!(words.ends_with("shows a different search, sort, columns"), "{words}");
    click(&mut h, PUSH);
    let lines = h.state().dialogs.to_page.as_ref().unwrap().lines();
    assert_eq!(lines.iter().map(|l| l.0).collect::<Vec<_>>(), [Aspect::Search, Aspect::Sort, Aspect::Columns]);
    click(&mut h, GO);
    let d = doc(&mut h);
    let o = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let RowsOf::Cables(columns, listed) = o.listed(&d, d.pages()[&page].kind.report().unwrap()).unwrap().of.clone() else {
        panic!("a list of cables")
    };
    assert_eq!(listed, on_list);
    assert!(!columns.contains(&CableColumn::Cores) && columns.contains(&CableColumn::Description) && columns.contains(&CableColumn::Spare));
    show(&mut h, ListsView::Cables);
    assert!(h.query_by_id(NOTE).is_none(), "they agree");
    // A page of one place, from the box: the cable to +CP8 alone.
    h.state_mut().open_to_page(false);
    h.run_steps(3);
    let b = h.state_mut().dialogs.to_page.as_mut().unwrap();
    assert!(b.places.iter().all(|(p, _)| *p != ecad_electrical::reports::commands::report::PlaceParam::BetweenCabinets));
    b.place = b.places.iter().position(|(_, words)| words == "+CP8").unwrap();
    h.run_steps(2);
    click(&mut h, GO);
    let d = doc(&mut h);
    let of_place = d.pages()[d.page_order().last().unwrap()].kind.report().unwrap();
    let o = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    assert_eq!(o.listed(&d, of_place).unwrap().table.rows.len(), 1);
}
