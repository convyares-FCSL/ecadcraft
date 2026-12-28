//! What a panel layout draws on the BOM: the enclosure by its part, rails and trunking by part in metres of
//! their cut length; a loose part with a drawn part number is `loose-and-drawn`; the kept report model equals
//! a rebuild after every step.

use crate::common::H;

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomRow, Group};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Axis, CutOutShape, Enclosure, Face, FacePt, PanelItem, PanelItemKind, RailProfile, Size2, Size3, TrunkingType};
use ecad_model::objects::parts::PartLine;
use ecad_model::{EnclosureId, LocationId, Op, PanelItemId};
use serde_json::json;

const ENC: EnclosureId = EnclosureId(0x5e_01);

fn part(pn: &str) -> PartLine {
    PartLine::one(Some("Generic".parse().unwrap()), Some(pn.parse().unwrap()))
}

fn rail(length: f64, pn: Option<&str>) -> PanelItem {
    PanelItem {
        enclosure: ENC,
        face: Face::Plate,
        note: None,
        kind: PanelItemKind::Rail {
            from: FacePt::new(20.0, 600.0),
            length: Mm(length),
            axis: Axis::Horizontal,
            profile: RailProfile::Ts35x7_5,
            part: pn.map(part).unwrap_or_default(),
        },
        plate: None,
        in_3d: None,
    }
}

fn trunking(length: f64) -> PanelItem {
    PanelItem {
        enclosure: ENC,
        face: Face::Plate,
        note: None,
        kind: PanelItemKind::Trunking {
            from: FacePt::new(20.0, 100.0),
            length: Mm(length),
            axis: Axis::Horizontal,
            width: Mm(60.0),
            depth: Mm(80.0),
            trunking_type: TrunkingType::Slotted,
            // A maker and no part number: bought, added up by what it is.
            part: PartLine::one(Some("Generic".parse().unwrap()), None),
        },
        plate: None,
        in_3d: None,
    }
}

/// +CP1 with an enclosure (part ENC-1), two rails of part RAIL-35 (500 and 412.5 mm), two 60 × 80 trunking runs
/// with a maker and no part number (640 and 100 mm) and a cut-out.
fn fixture(seed: u64) -> H {
    let mut h = H::new(seed);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    let loc: LocationId = h.doc().project().locations.iter().find(|l| l.tag.as_str() == "+CP1").map(|l| l.id).unwrap();
    let enclosure = Enclosure { part: part("ENC-1"), ..Enclosure::new(loc, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)) };
    let cut = PanelItem {
        enclosure: ENC,
        face: Face::DoorOutside,
        note: None,
        kind: PanelItemKind::CutOut { at: FacePt::new(100.0, 100.0), shape: CutOutShape::Round { diameter: Mm(22.5) } },
        plate: None,
        in_3d: None,
    };
    let ops = vec![
        Op::CreateEnclosure { id: ENC, enclosure },
        Op::CreatePanelItem { id: PanelItemId(0x5e_10), item: rail(500.0, Some("RAIL-35")) },
        Op::CreatePanelItem { id: PanelItemId(0x5e_11), item: rail(412.5, Some("RAIL-35")) },
        Op::CreatePanelItem { id: PanelItemId(0x5e_12), item: trunking(640.0) },
        Op::CreatePanelItem { id: PanelItemId(0x5e_13), item: trunking(100.0) },
        Op::CreatePanelItem { id: PanelItemId(0x5e_14), item: cut },
    ];
    h.project.apply_ops(&mut h.s, "Panel", ops).unwrap();
    h
}

/// The kept BOM rows (asking for the report builds the model first).
fn bom(h: &mut H, g: Group) -> Vec<BomRow> {
    h.run("bom", json!({})).unwrap();
    h.cfg(|p| p.reports().bom_with(g, false))
}

fn described<'a>(rows: &'a [BomRow], d: &str) -> Vec<&'a BomRow> {
    rows.iter().filter(|r| r.description.as_deref() == Some(d)).collect()
}

fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
    for g in [Group::Location, Group::Part] {
        assert_eq!(kept.bom_with(g, false), built.bom_with(g, false), "{g:?}");
        assert_eq!(kept.bom_with(g, true), built.bom_with(g, true), "{g:?} nested");
    }
    h.checks_as_built("panel");
}

fn kinds(h: &mut H, kind: &str) -> Vec<String> {
    let v = h.run("checks", json!({})).unwrap();
    let rows = v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default();
    rows.into_iter().filter(|r| r["kind"] == kind).map(|r| r.to_string()).collect()
}

/// The enclosure is one piece by its part; runs of one part add up in metres; runs with a maker and no
/// part number add up by what they are; a cut-out is not on the BOM.
#[test]
fn drawn_runs_and_the_enclosure_are_bom_rows() {
    let mut h = fixture(0x5e_01);
    for g in [Group::Location, Group::Part] {
        let rows = bom(&mut h, g);
        let enc = described(&rows, "Enclosure 600 \u{d7} 800 \u{d7} 250");
        assert_eq!(enc.len(), 1, "{rows:#?}");
        assert_eq!((enc[0].qty_text(), enc[0].manufacturer_part_no.as_deref()), ("1".to_string(), Some("ENC-1")));
        let rails = described(&rows, "DIN rail TS35 \u{d7} 7.5");
        assert_eq!(rails.len(), 1, "{rows:#?}");
        assert_eq!(rails[0].qty_text(), "0.913 m", "500 + 412.5 mm, to the mm");
        assert_eq!(rails[0].entries.len(), 2);
        let ducts = described(&rows, "Trunking 60 \u{d7} 80 slotted");
        assert_eq!(ducts.len(), 1, "{rows:#?}");
        assert_eq!(ducts[0].qty_text(), "0.74 m");
        assert!(rows.iter().all(|r| !r.description.as_deref().unwrap_or("").contains("ut-out")));
    }
    assert_eq!(
        bom(&mut h, Group::Location).iter().find(|r| r.manufacturer_part_no.as_deref() == Some("ENC-1")).unwrap().location.as_deref(),
        Some("+CP1")
    );
    let v = h.run("bom", json!({"group": "part"})).unwrap();
    let r = v["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == "ENC-1").cloned().unwrap();
    assert_eq!(r["entries"][0]["enclosure"], json!(ENC.hex()), "{r}");
    same_as_built(&mut h);
}

/// A changed length moves the row's metres; deleting a run takes it off; undo puts it back. The kept model
/// equals a rebuild after each step.
#[test]
fn run_edits_follow_on_the_bom_and_undo() {
    let mut h = fixture(0x5e_02);
    let before = rail(412.5, Some("RAIL-35"));
    let after = rail(1000.0, Some("RAIL-35"));
    h.project.apply_ops(&mut h.s, "Longer rail", vec![Op::ModifyPanelItem { id: PanelItemId(0x5e_11), before: before.clone(), after }]).unwrap();
    assert_eq!(described(&bom(&mut h, Group::Part), "DIN rail TS35 \u{d7} 7.5")[0].qty_text(), "1.5 m");
    same_as_built(&mut h);
    h.project.apply_ops(&mut h.s, "No rail", vec![Op::DeletePanelItem { id: PanelItemId(0x5e_10), item: rail(500.0, Some("RAIL-35")) }]).unwrap();
    assert_eq!(described(&bom(&mut h, Group::Part), "DIN rail TS35 \u{d7} 7.5")[0].qty_text(), "1 m");
    same_as_built(&mut h);
    h.cmdline("u");
    h.cmdline("u");
    assert_eq!(described(&bom(&mut h, Group::Part), "DIN rail TS35 \u{d7} 7.5")[0].qty_text(), "0.913 m");
    same_as_built(&mut h);
}

/// A loose part with a drawn run's part number is `loose-and-drawn` (info); it goes when the item does.
#[test]
fn a_loose_part_with_a_drawn_part_number_is_checked() {
    let mut h = fixture(0x5e_03);
    assert!(kinds(&mut h, "loose-and-drawn").is_empty());
    h.run("bomitem", json!({"description": "DIN rail", "qty": 2, "unit": "m", "manufacturer_part_no": "Rail-35"})).unwrap();
    let rows = kinds(&mut h, "loose-and-drawn");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("rail 1 on +CP1"), "{}", rows[0]);
    same_as_built(&mut h);
    h.cmdline("u");
    assert!(kinds(&mut h, "loose-and-drawn").is_empty());
}

/// A type of one's own and an IP rating are words on the BOM; a type or a rating that does not read is refused.
#[test]
fn a_trunking_type_and_an_ip_rating_are_on_the_bom() {
    let mut h = fixture(0x5e_04);
    let duct = PanelItemId(0x5e_12).hex();
    h.run("trunking", json!({"item": duct, "type": "custom:Halogen-free"})).unwrap();
    h.run("enclosure", json!({"location": "+CP1", "ip_rating": "ip 65"})).unwrap();
    let rows = bom(&mut h, Group::Part);
    assert_eq!(described(&rows, "Trunking 60 \u{d7} 80 Halogen-free")[0].qty_text(), "0.64 m", "{rows:#?}");
    assert_eq!(described(&rows, "Trunking 60 \u{d7} 80 slotted")[0].qty_text(), "0.1 m");
    assert_eq!(described(&rows, "Enclosure 600 \u{d7} 800 \u{d7} 250 IP65").len(), 1);
    same_as_built(&mut h);
    // A name of one's own says that it is one, so a slip of the keys is not taken for a type.
    for wrong in ["halogen-free", "custom:", "round"] {
        let e = h.run("trunking", json!({"item": duct, "type": wrong})).unwrap_err();
        assert!(e.to_string().contains("slotted, closed, tray, or custom:"), "{wrong}: {e}");
    }
    let e = h.run("enclosure", json!({"location": "+CP1", "ip_rating": "65"})).unwrap_err();
    assert!(e.to_string().contains("IP65"), "{e}");
    h.run("trunking", json!({"item": duct, "type": "Tray"})).unwrap();
    h.run("enclosure", json!({"location": "+CP1", "ip_rating": null})).unwrap();
    let rows = bom(&mut h, Group::Part);
    assert_eq!((described(&rows, "Trunking 60 \u{d7} 80 tray").len(), described(&rows, "Enclosure 600 \u{d7} 800 \u{d7} 250").len()), (1, 1));
}
