//! Settings ▸ Checks (docs/user/checks.md, "Required fields"): each control writes one `fieldrule` (one
//! transaction), Reset removes the project's rule, Apply company defaults asks first and then clears every
//! project rule in one step, and a read-only project disables every control.

use crate::common::ById;
use crate::pages::project_panel::{build, click, doc, head, new_app, ok};
use ecad_app::settings::{Section, checks};
use ecad_model::objects::fields::FieldId;
use eframe::egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};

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
    click(&mut h, "ecad.settings.checks.required.part.supplier_part_no");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(rule(&mut h, f).and_then(|r| r.required), Some(true));
    // Shown as: typed, Enter, one transaction.
    h.run_steps(3);
    h.get_by_id("ecad.settings.checks.name.part.supplier_part_no").focus();
    h.run_steps(1);
    h.get_by_id("ecad.settings.checks.name.part.supplier_part_no").type_text("Article No");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 2, "one transaction for the name");
    assert_eq!(rule(&mut h, f).and_then(|r| r.name).map(|n| n.to_string()), Some("Article No".into()));
    // The row now says the project set it, and Reset takes the rule away in one step.
    let row = h.state().settings.checks.snapshot.as_ref().and_then(|s| s.rows.iter().find(|r| r.field == f).cloned()).unwrap();
    assert!(row.project && row.row.shown_as == "Article No", "{row:?}");
    click(&mut h, "ecad.settings.checks.reset.part.supplier_part_no");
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

/// Require none is one step, and the ? beside it opens the check's Help.
#[test]
fn require_none_is_one_step_and_the_question_mark_opens_help() {
    let mut h = build(new_app(), None);
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    on_part(&mut h);
    let required = |h: &mut H| {
        let d = doc(h);
        FieldId::ALL.into_iter().filter(|f| ecad_electrical::required_fields::required(&d, *f).0).count()
    };
    let start = required(&mut h);
    assert!(start > 0);
    let before = head(&mut h);
    click(&mut h, checks::NONE);
    assert_eq!((required(&mut h), head(&mut h)), (0, before + 1), "none, in one transaction");
    h.run_steps(3);
    assert!(h.get_by_id(checks::NONE).accesskit_node().is_disabled(), "nothing left to turn off");
    ok(&mut h, "u");
    assert_eq!(required(&mut h), start, "one undo brings them back");
    click(&mut h, checks::HELP);
    h.run_steps(3);
    assert!(h.query_all_by_label("Required fields left blank").next().is_some(), "the check's own topic");
}

/// Read only (a revision open) disables every control.
#[test]
fn read_only_disables_every_checks_control() {
    let mut h = build(new_app(), None);
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    ok(&mut h, "fieldrule {\"field\": \"part.supplier_part_no\", \"name\": \"Article No\"}");
    ok(&mut h, "revision {\"description\": \"first\", \"drawn\": \"T\"}");
    ok(&mut h, "issuerevision {}");
    ok(&mut h, "openrevision {\"rev\": \"1\"}");
    on_part(&mut h);
    for id in ["required.part.supplier_part_no", "name.part.supplier_part_no", "reset.part.supplier_part_no"] {
        let id = format!("ecad.settings.checks.{id}");
        assert!(crate::common::get_by_key(&h, &id).accesskit_node().is_disabled(), "{id} disabled while read only");
    }
    for id in [checks::APPLY, checks::NONE] {
        assert!(crate::common::get_by_key(&h, id).accesskit_node().is_disabled(), "{id}");
    }
}

/// Every check there is has its switch under one of the groups, whatever is added to the list of checks.
#[test]
fn every_check_has_a_switch() {
    use ecad_model::objects::checks::{CheckGroup, CheckKind};
    let mut h = build(new_app(), None);
    // Tall, so no group's list is scrolled.
    h.set_size(eframe::egui::vec2(1920.0, 2400.0));
    h.state_mut().open_settings(Section::Checks);
    let mut missing: std::collections::BTreeSet<CheckKind> = CheckKind::ALL.iter().copied().collect();
    for g in CheckGroup::ALL {
        h.state_mut().settings.checks.picked = checks::Picked::Checks(g);
        h.run_steps(3);
        missing.retain(|k| h.query_by_id(&format!("ecad.settings.checks.on.{}", k.name())).is_none());
    }
    assert!(missing.is_empty(), "{missing:?}");
}

/// A switch changes the level chosen, the project standing over its standard, and Reset takes the level's choice away.
#[test]
fn a_switch_changes_the_project_or_its_standard() {
    use ecad_model::objects::checks::{CheckKind, CheckSwitches};
    let mut h = build(new_app(), None);
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    ok(&mut h, r#"standard {"new": "Works standard"}"#);
    h.state_mut().open_settings(Section::Checks);
    h.run_steps(4);
    let k = CheckKind::LoadShorted;
    let (switch, reset) = (format!("ecad.settings.checks.on.{}", k.name()), format!("ecad.settings.checks.on.reset.{}", k.name()));
    let at = |h: &mut H| {
        let d = doc(h);
        (d.standard().unwrap().checks.clone(), d.settings().checks.clone())
    };
    let only = |on: bool| CheckSwitches::from([(k, on)]);
    let before = head(&mut h);
    h.state_mut().settings.checks.at_standard = true;
    h.run_steps(2);
    click(&mut h, &switch);
    assert_eq!(at(&mut h), (only(false), CheckSwitches::new()));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    h.state_mut().settings.checks.at_standard = false;
    h.run_steps(2);
    click(&mut h, &switch);
    assert_eq!(at(&mut h), (only(false), only(true)), "on here, over the standard's off");
    click(&mut h, &reset);
    assert_eq!(at(&mut h), (only(false), CheckSwitches::new()));
    ok(&mut h, "u");
    assert_eq!(at(&mut h), (only(false), only(true)));
}
