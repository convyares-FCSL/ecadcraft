//! The question before a command that changes a lot at once, on the demo: Renumber pages and deleting pages ask it, No and
//! Esc change nothing, Yes and Enter do it in one step, and an agent's command does not wait on it.

use ecad_app::pages::project_panel::{self, Action};
use ecad_app::shell::sure::{DIALOG, NO, YES};
use ecad_model::PageId;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::project_panel::{click, doc, head, key, ok};
use crate::common::{ById, has_key};
use crate::shell::on_the_demo::{H, demo};

fn answer(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

fn numbers(h: &mut H) -> Vec<String> {
    let d = doc(h);
    d.page_order().iter().map(|p| ecad_electrical::references::cables::page_number(&d, *p)).collect()
}

/// **Renumber pages**, as the Pages tab's Renumber asks for it.
fn renumber(h: &mut H) {
    h.state_mut().panel_action(Action::RenumberPages(None));
}

/// **Delete…** in the menu of `page`'s row.
fn delete(h: &mut H, page: PageId) {
    let row = h.state().panel.rows().iter().find(|r| r.id == page).map(|r| project_panel::row_label(&r.number, &r.title)).unwrap();
    h.get_by_label(&row).click_secondary();
    h.run_steps(3);
    click(h, project_panel::DELETE_PAGES);
}

/// The demo with its first page numbered 40.
fn out_of_order(tag: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(tag);
    let first = doc(&mut h).page_order()[0];
    ok(&mut h, &format!("pageprops {}", json!({"page": first, "number": "40"})));
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    (tmp, h)
}

#[test]
fn renumber_pages_asks_first() {
    let (_tmp, mut h) = out_of_order("sure-renumber");
    let (was, before) = (numbers(&mut h), head(&mut h));
    for no in [true, false] {
        renumber(&mut h);
        h.run_steps(3);
        assert!(has_key(&h, DIALOG) && h.query_all_by_label("Are you sure?").next().is_some(), "it asks");
        assert_eq!(head(&mut h), before, "asking records nothing");
        if no {
            answer(&mut h, NO)
        } else {
            key(&mut h, Key::Escape, Modifiers::NONE)
        }
        h.run_steps(3);
        assert!(!has_key(&h, DIALOG));
        assert_eq!((numbers(&mut h), head(&mut h)), (was.clone(), before));
    }
    renumber(&mut h);
    h.run_steps(3);
    key(&mut h, Key::Enter, Modifiers::NONE);
    h.run_steps(4);
    assert!(!has_key(&h, DIALOG));
    assert_eq!((numbers(&mut h)[0].as_str(), head(&mut h)), ("1", before + 1), "Enter is Yes, one step");
}

#[test]
fn deleting_pages_asks_and_keeps_them_picked_until_yes() {
    let (_tmp, mut h, _) = demo("sure-delete");
    let pages: Vec<PageId> = {
        let d = doc(&mut h);
        d.page_order().iter().filter(|p| d.pages()[p].kind.enclosure().is_none()).take(2).copied().collect()
    };
    crate::pages::project_panel::open_panel(&mut h, ecad_app::shell::LeftTab::Pages);
    h.state_mut().panel.picked.set(pages.iter().copied());
    h.run_steps(3);
    let before = head(&mut h);
    delete(&mut h, pages[0]);
    h.run_steps(3);
    let first = ecad_electrical::references::cables::page_number(&doc(&mut h), pages[0]);
    assert!(h.query_by_label_contains(&format!("Pages {first} ")).is_some(), "it names the pages");
    answer(&mut h, NO);
    assert_eq!((head(&mut h), h.state().panel.picked.keys().len()), (before, 2), "nothing changed, the pages are still picked");
    delete(&mut h, pages[0]);
    h.run_steps(3);
    answer(&mut h, YES);
    let d = doc(&mut h);
    assert!(pages.iter().all(|p| !d.pages().contains_key(p)));
    assert_eq!((head(&mut h), h.state().panel.picked.keys().len()), (before + 1, 0), "one step");
}

#[test]
fn an_agents_command_does_not_wait_on_the_question() {
    let (_tmp, mut h) = out_of_order("sure-agent");
    let before = head(&mut h);
    h.state_mut().panel_action(Action::RenumberPages(None));
    h.run_steps(3);
    assert!(has_key(&h, DIALOG));
    let ctx = h.ctx.clone();
    assert!(h.state().agent_busy(&ctx).is_none(), "nothing holds its writes");
    h.state_mut().cad.run("renumberpages", json!({})).unwrap();
    assert_eq!(head(&mut h), before + 1, "run at once");
}
