//! Settings ▸ Checks (docs/user/checks.md, "Required fields"): each control writes one `fieldrule` (one
//! transaction), Reset removes the project's rule, Apply company defaults asks first and then clears every
//! project rule in one step, and a read-only project disables every control.

use crate::common::ById;
use crate::pages::project_panel::{build, click, doc, head, new_app, ok};
use ecad_app::settings::{Section, checks};
use ecad_model::objects::fields::FieldId;
use eframe::egui::Key;
use egui_kittest::kittest::NodeT;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn on_part(h: &mut H) {
    h.state_mut().open_settings(Section::Checks);
    h.run_steps(4);
    click(h, "ecad.settings.checks.object.part");
    h.run_steps(3);
}

fn rule(h: &mut H, f: FieldId) -> Option<ecad_model::objects::fields::FieldRule> {
    doc(h).settings().fields.get(&f).cloned()
}

#[test]
fn each_checks_control_writes_one_field_rule_and_apply_asks_first() {
    let mut h = build(new_app(), None);
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    on_part(&mut h);
    let f = FieldId::PartOrderCode;
    assert!(h.query_by_id(checks::TABLE).is_some());
    // Required: one transaction, the project's rule.
    let before = head(&mut h);
    click(&mut h, "ecad.settings.checks.required.part.order_code");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(rule(&mut h, f).and_then(|r| r.required), Some(true));
    // Shown as: typed, Enter, one transaction.
    h.run_steps(3);
    h.get_by_id("ecad.settings.checks.name.part.order_code").focus();
    h.run_steps(1);
    h.get_by_id("ecad.settings.checks.name.part.order_code").type_text("Article No");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 2, "one transaction for the name");
    assert_eq!(rule(&mut h, f).and_then(|r| r.name).map(|n| n.to_string()), Some("Article No".into()));
    // The row now says the project set it, and Reset takes the rule away in one step.
    let row = h.state().settings.checks.snapshot.as_ref().and_then(|s| s.rows.iter().find(|r| r.field == f).cloned()).unwrap();
    assert!(row.project && row.row.shown_as == "Article No", "{row:?}");
    click(&mut h, "ecad.settings.checks.reset.part.order_code");
    assert_eq!(head(&mut h), before + 3);
    assert!(rule(&mut h, f).is_none(), "the project's rule is gone");
    // Apply company defaults asks first: the first click writes nothing.
    click(&mut h, "ecad.settings.checks.required.part.supplier");
    let n = head(&mut h);
    click(&mut h, checks::APPLY);
    assert_eq!(head(&mut h), n, "asking writes nothing");
    click(&mut h, checks::APPLY_CONFIRM);
    assert_eq!(head(&mut h), n + 1, "one transaction");
    assert!(doc(&mut h).settings().fields.is_empty(), "every project rule removed");
    ok(&mut h, "u");
    assert!(!doc(&mut h).settings().fields.is_empty(), "one undo brings them back");
}

/// Read only (a revision open) disables every control.
#[test]
fn read_only_disables_every_checks_control() {
    let mut h = build(new_app(), None);
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    ok(&mut h, "fieldrule {\"field\": \"part.order_code\", \"name\": \"Article No\"}");
    ok(&mut h, "revision {\"description\": \"first\", \"drawn\": \"T\"}");
    ok(&mut h, "issuerevision {}");
    ok(&mut h, "openrevision {\"rev\": \"1\"}");
    on_part(&mut h);
    for id in ["required.part.order_code", "name.part.order_code", "reset.part.order_code"] {
        let id = format!("ecad.settings.checks.{id}");
        assert!(crate::common::get_by_key(&h, &id).accesskit_node().is_disabled(), "{id} disabled while read only");
    }
    assert!(crate::common::get_by_key(&h, checks::APPLY).accesskit_node().is_disabled());
}
