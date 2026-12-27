//! Records, the hash chain seeds, embedded definitions and what is left out while it holds its
//! defaults.

use crate::common;

use common::*;
use ecad_file::chain::{self, ChainKind};
use ecad_model::*;

#[test]
fn records_round_trip_exactly() {
    let mut f = fixture();
    let opened = reopened(&mut f.ledger);
    assert!(opened.report.damage.is_none());
    assert!(opened.project.read_only().is_none());
    assert_eq!(opened.ledger.full_log().unwrap(), f.ledger.full_log().unwrap(), "every transaction, ID, label, author and time");
    assert_eq!(opened.ledger.document(), f.ledger.document());
    assert_eq!(opened.ledger.head(), f.ledger.head());
    assert_eq!(opened.ledger.persisted(), f.ledger.head());
}

#[test]
fn records_are_deterministic() {
    let a = fixture().ledger;
    let b = fixture().ledger;
    let prev = [0; 32];
    for (x, y) in a.log().iter().zip(b.log()) {
        let (vx, vy) = (ecad_file::record::tx_value(x, &prev).unwrap(), ecad_file::record::tx_value(y, &prev).unwrap());
        assert_eq!(
            ecad_file::canonical::canonical(&vx).unwrap(),
            ecad_file::canonical::canonical(&vy).unwrap(),
            "identical records give identical bytes"
        );
    }
}

#[test]
fn chain_seeds_are_separated_by_kind_and_id() {
    let p = chain::seed(ChainKind::Project, 7);
    assert_ne!(p, chain::seed(ChainKind::Library, 7), "a library and a project with the same ID differ");
    assert_ne!(p, chain::seed(ChainKind::Project, 8));
    assert_eq!(p, chain::seed(ChainKind::Project, 7));
}

#[test]
fn embedded_definitions_follow_the_owner_requirements() {
    let mut f = fixture();
    let doc = f.ledger.document().clone();
    // Embed once, many instances: c1 and c2 share d1; every terminal has its own ID.
    assert_eq!(doc.devices()[&f.c1].definition, Some(f.d1));
    assert_eq!(doc.devices()[&f.c2].definition, Some(f.d1));
    let ids: std::collections::BTreeSet<_> = f.t.iter().collect();
    assert_eq!(ids.len(), 6);
    // Versions coexist: d1 (library version 7) and d2 (version 9), different content hashes.
    let (o1, o2) = (doc.definitions()[&f.d1].origin.clone().unwrap(), doc.definitions()[&f.d2].origin.clone().unwrap());
    assert_eq!((o1.library_seq, o2.library_seq), (7, 9));
    assert_eq!(o1.definition, o2.definition);
    assert_ne!(o1.content_hash, o2.content_hash);
    // The content hash ignores the origin it is recorded in.
    assert_eq!(ecad_file::definition_hash(&doc.definitions()[&f.d1]).unwrap(), o1.content_hash);
    // A referenced definition cannot be removed.
    let d2 = doc.definitions()[&f.d2].clone();
    assert!(f.ledger.commit(Author::User, "remove", vec![Op::RemoveDefinition { id: f.d2, definition: d2 }]).is_err());
    // Remove the d1 instances, then d1 itself: earlier revisions keep the original content.
    let before = f.ledger.head();
    let mut ops = Vec::new();
    // Each cable's cores once the wires go, written as one ModifyCable per cable at the end.
    let mut cables = std::collections::BTreeMap::new();
    for c in [f.c1, f.c2] {
        let doc = f.ledger.document();
        // Every drawing of it (c1 is also drawn as an additional main symbol).
        let reps: Vec<_> = doc.representations_of(Subject::Device(c)).map(|(i, r)| (i, r.clone())).collect();
        // Its routes go with their drawings, and the wires to its points with their cable cores.
        for (r, route) in doc.routes().iter() {
            let gone = ops.iter().any(|o| matches!(o, Op::RemoveRoute { id, .. } if id == r));
            if !gone && route.ends.iter().any(|e| e.point().is_some_and(|t| doc.connection_points()[&t].device() == Some(c))) {
                for (rid, rep) in doc.representations_of(Subject::Route(*r)) {
                    ops.push(Op::UnlinkRepresentation { id: rid, rep: rep.clone() });
                    for i in &rep.items {
                        ops.push(Op::RemoveItem { id: *i, item: doc.items()[i].clone() });
                    }
                }
                ops.push(Op::RemoveRoute { id: *r, route: route.clone() });
            }
        }
        for (w, wire) in doc.wires().iter() {
            if wire.ends.iter().any(|t| doc.connection_points()[t].device() == Some(c))
                && !ops.iter().any(|o| matches!(o, Op::DeleteWire { id, .. } if id == w))
            {
                for (cable, cv) in doc.cables().iter() {
                    if cv.cores.iter().any(|m| m.wire() == Some(*w)) {
                        let (_, after): &mut (ecad_model::Cable, ecad_model::Cable) =
                            cables.entry(*cable).or_insert_with(|| (cv.clone(), cv.clone()));
                        after.cores.retain(|m| m.wire() != Some(*w));
                    }
                }
                ops.push(Op::DeleteWire { id: *w, wire: wire.clone() });
            }
        }
        for (rid, rep) in &reps {
            ops.push(Op::UnlinkRepresentation { id: *rid, rep: rep.clone() });
            ops.push(Op::RemoveItem { id: rep.items[0], item: doc.items()[&rep.items[0]].clone() });
        }
        for (t, term) in doc.connection_points_of(c) {
            ops.push(Op::RemoveConnectionPoint { id: t, connection_point: term.clone() });
        }
        ops.push(Op::DeleteDevice { id: c, device: doc.devices()[&c].clone() });
    }
    ops.push(Op::RemoveDefinition { id: f.d1, definition: doc.definitions()[&f.d1].clone() });
    ops.extend(cables.into_iter().filter_map(|(id, (before, after))| Op::modify_cable(id, &before, after)));
    f.commit("Remove old version", ops);
    let opened = reopened(&mut f.ledger);
    assert!(!opened.ledger.document().definitions().contains_key(&f.d1));
    let past = opened.ledger.state_at(before).unwrap();
    assert_eq!(past.definitions()[&f.d1], doc.definitions()[&f.d1], "history keeps the original definition");
    assert_eq!(opened.ledger.document().definitions()[&f.d2], doc.definitions()[&f.d2]);
}

/// The tag settings are left out of a record while they
/// hold their defaults, so files that never set them are unchanged; set, they round-trip.
#[test]
fn tag_settings_are_written_only_when_set_and_round_trip() {
    let defaults = ProjectSettings::default();
    let plain = serde_json::to_string(&ecad_file::records::ProjectSettings::from(&defaults)).unwrap();
    assert!(!plain.contains("tag_padding") && !plain.contains("tag_prefixes"), "{plain}");

    let mut f = fixture();
    let before = f.ledger.document().settings().clone();
    let mut after = before.clone();
    after.tag_padding = Some(3);
    let coil = ecad_model::naming::prefix::SymbolId { library: ecad_model::LibraryId(0x18), definition: ecad_model::DefinitionId(0x1) };
    after.tag_prefixes.insert(coil, ecad_model::naming::prefix::TagPrefix::typed("KA").unwrap());
    let op = Op::SetProjectSettings { before, after: after.clone() };
    let row = serde_json::json!({"definition": format!("{:032x}", 0x1), "library": format!("{:032x}", 0x18), "prefix": "KA"});
    let changes = serde_json::json!([{"field": ["tag_padding"], "to": 3}, {"field": ["tag_prefixes"], "to": [row]}]);
    assert_eq!(ecad_file::record::op_value(&op).unwrap()["changes"], changes);
    f.ledger.commit(Author::User, "Tag settings", vec![op]).unwrap();
    let opened = reopened(&mut f.ledger);
    assert!(opened.report.damage.is_none());
    assert_eq!(*opened.ledger.document().settings(), after);
    assert_eq!(opened.ledger.full_log().unwrap(), f.ledger.full_log().unwrap());
}

/// The wiring settings and a definition's bridges are left out while they
/// hold their defaults, so files and content hashes are unchanged; set, they round-trip.
#[test]
fn wiring_settings_and_bridges_are_written_only_when_set_and_round_trip() {
    let defaults = ProjectSettings::default();
    let plain = serde_json::to_string(&ecad_file::records::ProjectSettings::from(&defaults)).unwrap();
    assert!(!plain.contains("wiring"), "{plain}");

    let mut f = fixture();
    let before = f.ledger.document().settings().clone();
    let mut after = before.clone();
    after.wiring.scheme = ecad_model::connectivity::wiring::Scheme::PageColumn;
    after.wiring.digits = Some(3);
    after.wiring.colour_style = Some(ecad_model::geometry::colour::ColourWords::Code3);
    after.wiring.label_height = Some(2.5);
    // The label rule and the shortest labelled wire.
    after.wiring.label_rule = Some(ecad_model::connectivity::wiring::LabelRule::Each);
    after.wiring.label_min_length = Some(10.0);
    after.wiring.potentials.retain(|p| p.name != "PE");
    let op = Op::SetProjectSettings { before, after: after.clone() };
    let line = ecad_file::record::op_value(&op).unwrap().to_string();
    assert!(line.contains("\"page-column\"") && line.contains("\"code3\""), "{line}");
    f.ledger.commit(Author::User, "Wire settings", vec![op]).unwrap();

    let bare = ecad_model::Definition {
        name: "t".parse().unwrap(),
        origin: None,
        graphics: vec![],
        connection_points: vec![],
        bridges: vec![],
        ..ecad_model::Definition::new("d".parse().unwrap())
    };
    // A bridge names keys the definition has terminals for.
    let points = ["1", "2"]
        .iter()
        .map(|k| ecad_model::ConnectionPointDef {
            key: k.parse().unwrap(),
            label: None,
            at: ecad_model::Pt::new(0.0, 0.0),
            accepts: Default::default(),
            polarity: None,
            role: None,
        })
        .collect();
    let bridged =
        ecad_model::Definition { connection_points: points, bridges: vec![vec!["1".parse().unwrap(), "2".parse().unwrap()]], ..bare.clone() };
    let bare_line = serde_json::to_string(&ecad_file::records::Definition::from(&bare)).unwrap();
    assert!(!bare_line.contains("bridges"), "{bare_line}");
    assert_ne!(ecad_file::definition_hash(&bare).unwrap(), ecad_file::definition_hash(&bridged).unwrap());
    let id: ecad_model::DefinitionId = ecad_model::DefinitionId(0xb1d9e);
    f.ledger.commit(Author::User, "Bridge", vec![Op::EmbedDefinition { id, definition: bridged.clone() }]).unwrap();

    let opened = reopened(&mut f.ledger);
    assert!(opened.report.damage.is_none());
    assert_eq!(*opened.ledger.document().settings(), after);
    assert_eq!(opened.ledger.document().definitions().get(&id), Some(&bridged));
    assert_eq!(opened.ledger.full_log().unwrap(), f.ledger.full_log().unwrap());
}

/// Page and project properties, folders and sheet settings are written and
/// read back exactly; a page without properties and default settings are written as before.
#[test]
fn sheet_records_round_trip_and_defaults_are_left_out() {
    let plain = ecad_file::record::op_value(&Op::AddPage { id: PageId(1), page: Page::titled("1").unwrap(), index: 0 }).unwrap().to_string();
    assert!(!plain.contains("properties"), "{plain}");
    let defaults = ProjectSettings::default();
    let line = serde_json::to_string(&ecad_file::records::ProjectSettings::from(&defaults)).unwrap();
    for k in ["sheet", "page_number_step", "reference_style"] {
        assert!(!line.contains(k), "{k} in {line}");
    }

    let mut f = fixture();
    let folder: FolderId = f.ids.fresh();
    let before = f.ledger.document().settings().clone();
    let mut after = before.clone();
    after.sheet = Some(SheetSpec::parse("A2 12x8 numbers letters").unwrap());
    after.page_number_step = Some(5);
    after.reference_style = Some(ReferenceStyle::PageColumn);
    let page = f.ledger.document().pages()[&f.page].clone();
    let project = f.ledger.document().project().clone();
    let ops = vec![
        Op::AddFolder { id: folder, folder: Folder { name: "Layouts".parse().unwrap(), parent: None, start: None }, index: 0 },
        Op::ModifyPage { id: f.page, before: page.clone(), after: ecad_model::Page { folder: Some(folder), ..page } },
        Op::ModifyProject {
            before: project.clone(),
            after: ecad_model::Project {
                info: ecad_model::ProjectInfo { title: ecad_model::naming::text::Text::new("P7").ok(), ..Default::default() },
                ..project
            },
        },
        Op::SetProjectSettings { before, after: after.clone() },
    ];
    f.ledger.commit(Author::User, "Sheets", ops).unwrap();
    let renamed = Folder { name: "Schematics".parse().unwrap(), parent: None, start: None };
    let modify =
        Op::ModifyFolder { id: folder, before: Folder { name: "Layouts".parse().unwrap(), parent: None, start: None }, after: renamed.clone() };
    f.ledger.commit(Author::User, "Rename folder", vec![modify]).unwrap();
    let opened = reopened(&mut f.ledger);
    assert!(opened.report.damage.is_none());
    assert_eq!(opened.ledger.full_log().unwrap(), f.ledger.full_log().unwrap());
    assert_eq!(opened.ledger.document(), f.ledger.document());
    assert_eq!(*opened.ledger.document().settings(), after);
    assert_eq!(opened.ledger.document().folders()[&folder], renamed);
}

/// Wiring settings written before the label rule existed read with its
/// defaults.
#[test]
fn wiring_settings_without_the_label_rule_read_with_its_defaults() {
    // Not chosen, the fields are left out; such a record reads back not chosen.
    let v = serde_json::to_value(ecad_file::records::WiringSettings::from(&ecad_model::connectivity::wiring::WiringSettings::default())).unwrap();
    let o = v.as_object().unwrap();
    assert!(!o.contains_key("label_rule") && !o.contains_key("label_min_length"), "{v}");
    let read: ecad_file::records::WiringSettings = serde_json::from_value(v).unwrap();
    let w = ecad_model::connectivity::wiring::WiringSettings::from(read);
    // Absent is "not chosen", which follows the built-in.
    assert_eq!((w.label_rule, w.label_min_length, w.label_height), (None, None, None));
}

/// The golden project (`tests/golden/project.ecad`, written by this build from the fixture) opens to
/// the same history and document. When the format changes,
/// regenerate it with `ECAD_UPDATE_GOLDEN=1` in the same commit.
#[test]
fn the_golden_project_opens() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/project.ecad");
    let mut f = fixture();
    if std::env::var_os("ECAD_UPDATE_GOLDEN").is_some() {
        std::fs::write(path, written(&mut f.ledger)).unwrap();
    }
    let golden = std::fs::read(path).expect("golden file (regenerate with ECAD_UPDATE_GOLDEN=1)");
    let o = ecad_file::Project::open(ecad_file::Store::from_bytes(golden).unwrap(), SEED, WRITER).unwrap();
    assert!(o.report.damage.is_none(), "{:?}", o.report);
    assert_eq!(o.project.project_id(), PROJECT);
    assert_eq!(o.ledger.full_log().unwrap(), f.ledger.full_log().unwrap());
    assert_eq!(o.ledger.document(), f.ledger.document());
}

/// The op names a file may hold are the op enum's own variants: every op the golden fixture
/// writes reads back by its name, and a name the enum lacks is an unknown op, not a parse error.
#[test]
fn op_names_come_from_the_op_enum() {
    use ecad_file::record::{DecodeError, decode_tx, tx_value};
    let f = fixture();
    let mut prev = chain::seed(ChainKind::Project, PROJECT.0);
    let mut seen = std::collections::BTreeSet::new();
    let mut doc = ecad_model::Document::default();
    for tx in f.ledger.log() {
        let v = tx_value(tx, &prev).unwrap();
        for op in v["ops"].as_array().unwrap() {
            seen.insert(op["op"].as_str().unwrap().to_string());
        }
        assert_eq!(decode_tx(&v).unwrap().apply(&mut doc).unwrap(), *tx, "{}", tx.label);
        prev = chain::tx_hash(&ecad_file::canonical::canonical(&v).unwrap());
    }
    assert!(seen.len() > 10, "{seen:?}");
    let mut v = tx_value(&f.ledger.log()[0], &chain::seed(ChainKind::Project, PROJECT.0)).unwrap();
    v["ops"][0]["op"] = "NoSuchOp".into();
    assert_eq!(decode_tx(&v).unwrap_err(), DecodeError::UnknownOp("op \"NoSuchOp\" is not known to this build".into()));
}

/// A checkpoint record is refused in plain words.
#[test]
fn a_checkpoint_record_is_refused_in_plain_words() {
    let v = serde_json::json!({"type": "checkpoint"});
    assert_eq!(
        ecad_file::record::decode_tx(&v).unwrap_err(),
        ecad_file::record::DecodeError::RecordType("this file holds a checkpoint record, which this version of ECAD does not read".into())
    );
}

/// The golden fixture holds a device of every group and of every power-supply, protection and switching kind, so a
/// new group or kind (a change to what the file stores) moves the pinned hashes. Each kind is numbered by a match
/// with no wildcard: a new kind does not compile until it is numbered here, and is then missing from the fixture
/// until a device of it is added.
#[test]
fn the_fixture_holds_every_device_group_and_kind() {
    use ecad_model::objects::devices::*;
    use std::collections::BTreeSet;
    fn supply(p: &PowerSupply) -> usize {
        match p {
            PowerSupply::Psu(_) => 0,
            PowerSupply::Transformer(_) => 1,
        }
    }
    fn protection(k: ProtectionKind) -> usize {
        match k {
            ProtectionKind::Fuse => 0,
            ProtectionKind::FuseTerminalBlock => 1,
            ProtectionKind::Mcb => 2,
            ProtectionKind::Rcd => 3,
            ProtectionKind::Rcbo => 4,
            ProtectionKind::FuseBank => 5,
            ProtectionKind::MotorBreaker => 6,
            ProtectionKind::Overload => 7,
            ProtectionKind::ElectronicProtector => 8,
        }
    }
    fn operator(o: &Operator) -> usize {
        match o {
            Operator::Coil(_) => 0,
            Operator::SolidState(_) => 1,
            Operator::Manual => 2,
        }
    }
    let f = fixture();
    let types: Vec<&DeviceType> = f.ledger.document().devices().values().map(|d| &d.device_type).collect();
    let groups: BTreeSet<DeviceGroup> = types.iter().map(|t| t.group()).collect();
    assert_eq!(groups, <DeviceGroup as Word>::ALL.iter().copied().collect(), "every device group");
    let (mut supplies, mut protections, mut operators) = (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
    for t in &types {
        match t {
            DeviceType::PowerSupply(p) => supplies.insert(supply(p)),
            DeviceType::Protection(p) => protections.insert(protection(p.kind())),
            DeviceType::Switching(s) => operators.insert(operator(&s.operator)),
            _ => false,
        };
    }
    assert_eq!(supplies, (0..2).collect(), "every power-supply kind");
    assert_eq!(protections, (0..9).collect(), "every protection kind");
    assert_eq!(operators, (0..3).collect(), "every switching kind");
}
