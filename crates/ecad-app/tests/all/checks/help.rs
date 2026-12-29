//! The **?** of a row on the Checks screen, on the demo: Help opens at what that check means (docs/user/checks.md, "Where
//! to see them").

use ecad_electrical::checks::Kind;
use egui_kittest::kittest::Queryable;

use super::miswired::Drawn;
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{build, new_app, take};
use crate::shell::on_the_demo::H;

/// Whether the heading of check `k` is at the top of Help's text, beside the list.
fn at_the_top(h: &H, k: Kind) -> bool {
    let mut tops = h.query_all_by_label(k.words()).filter(|n| n.rect().left() > 500.0).map(|n| n.rect().top());
    tops.any(|y| (0.0..250.0).contains(&y))
}

/// A lamp with nothing typed has the row; its button and its menu both open the topic, with its heading at the top.
#[test]
fn a_rows_question_mark_opens_help_at_its_check() {
    const NAME: &str = "Help on this check";
    let mut d = Drawn::new("help");
    d.place("lamp", "H91", [150.0, 200.0]);
    // The one row: the demo's own are of other checks, or of other devices.
    let others = Kind::ALL.iter().copied().filter(|k| *k != Kind::NoRating);
    d.h.state_mut().panel.checks.hidden.extend(others);
    d.h.state_mut().panel.checks.table.query = "H91".into();
    d.h.state_mut().show_checks();
    d.h.run_steps(8);
    for by_menu in [false, true] {
        if by_menu {
            d.h.query_all_by_label_contains("-H91 has no rating").next().expect("the row").click_secondary();
            d.h.run_steps(3);
            // The menu's item comes after the row's button.
            let items: Vec<_> = d.h.query_all_by_label(NAME).collect();
            assert_eq!(items.len(), 2, "the row's button and the menu's item");
            items[1].click();
        } else {
            d.h.query_all_by_label(NAME).next().expect("a ? on the row").click();
        }
        d.h.run_steps(6);
        assert!(d.h.state().shell.home.open, "by its menu: {by_menu}");
        assert!(d.h.query_by_id(&format!("ecad.help.check.{}", Kind::NoRating.name())).is_some(), "it is picked in the list");
        assert!(at_the_top(&d.h, Kind::NoRating));
        d.h.state_mut().set_home(false);
        d.h.run_steps(4);
    }
    // One far down its page is scrolled to.
    d.h.state_mut().open_help_on(Kind::VoltdropOver);
    d.h.run_steps(6);
    assert!(at_the_top(&d.h, Kind::VoltdropOver));
}

/// A check opens at its own topic, on its group's page (pictures of some topics when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn help_opens_at_the_topic_of_a_check_of_each_group() {
    let deltas = Deltas::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    for (kind, picture) in [
        (Kind::Reversed, Some("help-reversed.png")),
        (Kind::JumperBarAcrossPartition, None),
        (Kind::CableEndPlaces, Some("help-cable-places.png")),
        (Kind::ConnectorSize, None),
        (Kind::NetworkPortGone, None),
        (Kind::PartTwice, None),
        (Kind::AddressOverlap, Some("help-plc-address.png")),
        (Kind::TitleValueCut, None),
        (Kind::TextOver, None),
        (Kind::RailFull, Some("help-rail-full.png")),
    ] {
        h.state_mut().open_help_on(kind);
        h.run_steps(6);
        assert!(at_the_top(&h, kind), "{}", kind.name());
        if let Some(name) = picture {
            let _ = take(&h, &deltas, name);
        }
    }
}
