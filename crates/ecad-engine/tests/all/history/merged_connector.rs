//! A connector a merge leaves on no page is on the BOM still.

use ecad_electrical::checks::{Kind, Object};
use ecad_electrical::connectors::half_goto;
use ecad_electrical::reports::{Group, kept::ReportModels};
use ecad_electrical::symbols::Side;
use ecad_model::{DeviceId, Subject};
use serde_json::json;

use super::branches_and_versions::{TempDir, raw, saved};
use crate::common::{H, close_all, id};

/// How many `pn` the BOM lists, in all rows, as kept and as built from scratch.
fn listed(h: &mut H, pn: &str) -> Vec<String> {
    h.cfg(|p| {
        let of = |r: &ReportModels| -> Vec<String> {
            r.bom_with(Group::Location, false).iter().filter(|r| r.manufacturer_part_no.as_deref() == Some(pn)).map(|r| r.qty.to_string()).collect()
        };
        let kept = of(p.reports());
        assert_eq!(kept, of(&ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
        kept
    })
}

/// Erases connector `x`'s symbol of half `side`, with the handle it has in the drawing as it is loaded now.
fn erase_half(h: &mut H, x: DeviceId, side: Side) {
    let rep = half_goto(&h.doc(), x, side).expect("the half is drawn");
    let item = h.doc().representations()[&rep].items[0];
    let page = h.first_page();
    let handle = h.handle_of(page, item).hex();
    raw(h, "erase", json!({"handles": [handle]})).unwrap();
    assert!(half_goto(&h.doc(), x, side).is_none(), "the half is erased");
}

/// A connector is bought whether or not it is on a page, as every other device is: where two branches each erased one half
/// of it, the merge keeps it with neither drawn, and its halves' parts are listed. One with no part is named in Checks.
#[test]
fn a_connector_on_no_page_is_bought_too() {
    let dir = TempDir::new("no-page");
    let (mut h, _) = saved(&dir, 43);
    let x = raw(&mut h, "connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [900, 60]})).unwrap();
    let x: DeviceId = id(&x, "device");
    for (half, pn) in [("s", "SOCKET-2"), ("p", "PLUG-2")] {
        raw(&mut h, "setprop", json!({"device": x.hex(), "key": format!("half.{half}.manufacturer_part_no"), "value": pn})).unwrap();
    }
    raw(&mut h, "branch", json!({"name": "B"})).unwrap();
    erase_half(&mut h, x, Side::Socket);
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    erase_half(&mut h, x, Side::Plug);
    let m = raw(&mut h, "merge", json!({"from": "B"})).unwrap();
    assert_eq!(m["merged"], json!(true), "{m}");
    let doc = h.doc();
    assert!(doc.devices().contains_key(&x), "the connector stays in the project");
    assert_eq!(doc.representations_of(Subject::Device(x)).count(), 0, "on no page");
    for pn in ["SOCKET-2", "PLUG-2"] {
        assert_eq!(listed(&mut h, pn), ["1"], "{pn}");
    }
    for half in ["s", "p"] {
        raw(&mut h, "setprop", json!({"device": x.hex(), "key": format!("half.{half}.manufacturer_part_no"), "value": null})).unwrap();
    }
    assert!(listed(&mut h, "PLUG-2").is_empty());
    let named = h.cfg(|p| p.checks().rows().any(|c| c.kind == Kind::NoPart && c.object == Object::Device(x)));
    assert!(named, "one with nothing bought is named in Checks");
    close_all(&mut h.s);
}
