//! Required fields on the demo (docs/user/checks.md, "Required fields"): a field the project requires and an
//! object leaves blank is one `required-blank` count row, worded with the field's display name; a field not
//! required lists nothing, though blanks stay valid; the kept rows follow each rule change as a fresh build
//! does; `applyfielddefaults` takes the company's values again.

use ecad_electrical::checks::{Check, Kind};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The required-blank rows' words, kept (the report models updated commit by commit) and from scratch.
fn rows(h: &mut H) -> (Vec<String>, Vec<String>) {
    let p = h.state().project().cloned().unwrap();
    let kept = p
        .configure(&mut h.state_mut().cad.session, |p| {
            p.reports();
            p.kept_reports().map(|o| o.required_checks()).unwrap_or_default()
        })
        .unwrap();
    let fresh: Vec<Check> = ecad_engine::checks::all(&doc(h), 0.01).into_iter().filter(|c| c.kind == Kind::RequiredBlank).collect();
    let words = |v: Vec<Check>| -> Vec<String> {
        let mut w: Vec<String> = v.iter().map(Check::which).collect();
        w.sort();
        w
    };
    (words(kept), words(fresh))
}

#[test]
fn a_required_field_left_blank_is_one_row_named_as_the_project_shows_it() {
    let (_tmp, mut h, _) = demo("required-fields");
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    // Built in, a supplier part number is not required: nothing about it is listed.
    assert!(!kept.iter().any(|w| w.contains("Supplier Part No")), "{kept:?}");

    // Required and renamed in the project: one row, in the project's word.
    let r = run(&mut h, "fieldrule", json!({"field": "part.order_code", "required": "yes", "name": "Article No"}));
    assert_eq!((r["required"].clone(), r["required_from"].clone(), r["shown_as"].clone()), (json!(true), json!("project"), json!("Article No")));
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    let row: Vec<&String> = kept.iter().filter(|w| w.ends_with("no Article No")).collect();
    assert_eq!(row.len(), 1, "{kept:?}");

    // Typing the field on one part line lowers the count by one.
    let n = |w: &str| w.split_whitespace().next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(1);
    let before = n(row[0]);
    run(&mut h, "partset", json!({"device": "-K01", "bought_from": {"company": "Example Supplies", "part_number": "ES-1"}}));
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    let after = kept.iter().find(|w| w.ends_with("no Article No")).map_or(0, |w| n(w));
    assert_eq!(after + 1, before, "{kept:?}");

    // The company's values again: the project's rule is gone, and so is the row.
    let r = run(&mut h, "applyfielddefaults", json!({}));
    assert_eq!(r["cleared"], json!(["part.order_code"]));
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    assert!(!kept.iter().any(|w| w.contains("Article No")), "{kept:?}");
}

#[test]
fn a_field_rule_is_refused_in_plain_words() {
    let (_tmp, mut h, _) = demo("required-refusals");
    for (p, says) in [
        (json!({"field": "part.colour", "required": "yes"}), "No field"),
        (json!({"field": "part.supplier", "name": "x".repeat(41)}), "1 to 40"),
        (json!({"field": "part.supplier", "required": "maybe"}), "yes, no or inherit"),
        (json!({"field": "part.supplier", "level": "standard", "required": "yes"}), "no standard"),
        (json!({"field": "part.supplier"}), "Give"),
    ] {
        let e = h.state_mut().cad.run("fieldrule", p.clone()).expect_err(&p.to_string()).to_string();
        assert!(e.contains(says), "{p}: {e}");
    }
}

/// The headings of the kept BOM table, its CSV's first line and the generated BOM page's columns.
fn bom_headings(h: &mut H) -> (Vec<String>, String, Vec<String>) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
        p.reports();
        let d = p.ledger.document().clone();
        let o = p.kept_reports().unwrap();
        let table = o.bom_table(ecad_electrical::reports::Group::Location);
        let heads = (0..table.headers.len()).map(|i| table.heading(i).to_string()).collect();
        let csv = ecad_electrical::reports::csv(&table, true).lines().next().unwrap_or_default().to_string();
        let page =
            *d.page_order().iter().find(|x| ecad_electrical::pages::generated::kind_of(&d, **x) == Some(ecad_model::GenKind::BomLocation)).unwrap();
        let laid = ecad_electrical::pages::generated::Laid::of(&d, page, ecad_model::GenKind::BomLocation, Some(o));
        (heads, csv, laid.cols.iter().map(|(n, _)| n.clone()).collect())
    })
    .unwrap()
}

#[test]
fn a_renamed_field_heads_the_bom_its_csv_and_its_page_until_reset() {
    let (_tmp, mut h, _) = demo("required-names");
    let (heads, csv, page) = bom_headings(&mut h);
    assert!(
        heads.iter().any(|x| x == "Manufacturer") && csv.contains("Manufacturer") && page.iter().any(|x| x == "Manufacturer"),
        "{heads:?} {csv} {page:?}"
    );
    run(&mut h, "fieldrule", json!({"field": "part.maker", "name": "Brand"}));
    let (heads, csv, page) = bom_headings(&mut h);
    for (what, has) in [("table", heads.iter().any(|x| x == "Brand")), ("csv", csv.contains("Brand")), ("page", page.iter().any(|x| x == "Brand"))] {
        assert!(has, "the {what} is headed by the project's name: {heads:?} {csv} {page:?}");
    }
    assert!(!heads.iter().any(|x| x == "Manufacturer") && !csv.split(',').any(|x| x == "Manufacturer"), "the own heading is gone: {heads:?} {csv}");
    run(&mut h, "fieldrule", json!({"field": "part.maker", "reset": true}));
    let (heads, _, page) = bom_headings(&mut h);
    assert!(heads.iter().any(|x| x == "Manufacturer") && page.iter().any(|x| x == "Manufacturer"), "reset: its own heading again");
}

/// The count a required-blank row gives (`7 parts have no X`: 7; `1 part has no X`: 1), or 0 when no row says `words`.
fn count_of(rows: &[String], words: &[&str]) -> usize {
    rows.iter().find(|w| words.iter().all(|x| w.contains(x))).and_then(|w| w.split_whitespace().next()?.parse().ok()).unwrap_or(0)
}

#[test]
fn every_object_type_counts_its_required_blanks_and_follows_each_edit() {
    use ecad_model::objects::fields::{FieldId, Object};
    let (_tmp, mut h, _) = demo("required-every-type");
    run(&mut h, "newpage", json!({"title": "PLC"}));
    run(&mut h, "place", json!({"symbol": "plccpu", "at": [100, 200]}));
    let card = run(&mut h, "place", json!({"symbol": "plcdi", "at": [200, 200]}))["device"].as_str().unwrap().to_string();
    // A slot in no node, and a channel with a PLC variable and nothing else: both are missing something.
    run(&mut h, "plcslot", json!({"card": card, "rack": null}));
    run(&mut h, "plcchannel", json!({"card": card, "channel": 0, "tag": "Door_Closed"}));
    run(&mut h, "designationadd", json!({"aspect": "location", "code": "+QA9"}));
    let types = [Object::CableType, Object::Strip, Object::Connector, Object::Plc, Object::Designation];
    for f in FieldId::ALL.into_iter().filter(|f| types.contains(&f.object()) && ecad_electrical::required_fields::offered(*f)) {
        run(&mut h, "fieldrule", json!({"field": f.word(), "required": "yes"}));
    }
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    // Each type with a blank says so in its own words.
    for words in ["cable type", "terminal strip", "PLC slot", "PLC channel", "location"] {
        assert!(kept.iter().any(|w| w.contains(words)), "{words}: {kept:?}");
    }
    // A field that always holds a value lists nothing.
    for f in FieldId::ALL.into_iter().filter(|f| ecad_electrical::required_fields::blanks::never_blank(*f)) {
        assert!(!kept.iter().any(|w| w.ends_with(&format!("no {}", f.label()))), "{f:?}: {kept:?}");
    }

    // Typing a blank field on one object lowers its count by one, clearing one raises it, kept as a fresh build
    // counts it.
    let (w01_type, connector) = {
        let d = doc(&mut h);
        let connector = d.devices().iter().find(|(_, x)| x.device_type.as_connector().is_some()).map(|(k, _)| k.hex()).unwrap();
        let w01 = d.cables_tagged("-W01")[0];
        (ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, d.cables()[&w01].cable_type.as_ref().unwrap()), connector)
    };
    let edits = [
        ("plcchannel", json!({"card": card, "channel": 0, "text": "Door closed"}), ["PLC channel", "no Channel text"], -1),
        ("designationedit", json!({"aspect": "location", "code": "+QA9", "description": "Field"}), ["location", "no Description"], -1),
        ("setstyle", json!({"catalogue": "cable", "name": w01_type, "fields": {"outer_diameter": "9.5"}}), ["cable type", "no Outer diameter"], -1),
        ("setprop", json!({"device": connector, "key": "pins", "value": ""}), ["connector", "no Size"], 1),
    ];
    for (id, p, words, by) in edits {
        let before = count_of(&rows(&mut h).0, &words);
        run(&mut h, id, p);
        let (kept, fresh) = rows(&mut h);
        assert_eq!(kept, fresh, "{id}");
        assert_eq!(count_of(&kept, &words).cast_signed() - before.cast_signed(), by, "{id}: {kept:?}");
    }
}

#[test]
fn required_plc_fields_list_only_what_is_missing_where_it_is_needed() {
    let (_tmp, mut h, _) = demo("required-plc");
    let id = |v: Value| v["device"].as_str().unwrap().to_string();
    let node = id(run(&mut h, "plcadd", json!({"symbol": "plccpu"})));
    let di = id(run(&mut h, "plcadd", json!({"symbol": "plcdi", "rack": node, "channels": 8})));
    run(&mut h, "plcadd", json!({"symbol": "plcps", "rack": node}));
    run(&mut h, "plcchannel", json!({"card": di, "channel": 1, "text": "Door closed"}));
    run(&mut h, "plcchannel", json!({"card": di, "channel": 2, "tag": "Pump_Run"}));
    // Every PLC field there is, required; a slot's supply is not one, since nothing sets it.
    let listed = run(&mut h, "fieldrules", json!({"object": "plc"}));
    let fields: Vec<String> = listed["fields"].as_array().unwrap().iter().map(|f| f["field"].as_str().unwrap().to_string()).collect();
    assert!(!fields.is_empty() && !fields.iter().any(|f| f.contains("supply")), "{fields:?}");
    let e = h.state_mut().cad.run("fieldrule", json!({"field": "plc.card_supply", "required": "yes"})).unwrap_err().to_string();
    assert!(e.contains("No field"), "{e}");
    for f in &fields {
        run(&mut h, "fieldrule", json!({"field": f, "required": "yes"}));
    }
    let gaps = |h: &mut H| {
        let (kept, fresh) = rows(h);
        assert_eq!(kept, fresh);
        kept.into_iter().filter(|w| w.contains("PLC ")).collect::<Vec<_>>()
    };
    // One channel has no description and one no PLC variable. The rule gives every address, an input has no safe state,
    // a power supply needs no address and the spare channels are missing nothing.
    let now = gaps(&mut h);
    assert_eq!(now.len(), 2, "{now:?}");
    assert_eq!((count_of(&now, &["Channel text"]), count_of(&now, &["PLC variable"])), (1, 1), "{now:?}");

    // The node gives no addresses: the two channels in use have none, until one is typed or the rule is back.
    run(&mut h, "plcaddress", json!({"rack": node, "style": "none"}));
    let now = gaps(&mut h);
    assert_eq!(count_of(&now, &["Channel address"]), 2, "{now:?}");
    run(&mut h, "plcchannel", json!({"card": di, "channel": 1, "address": "I0.1"}));
    let now = gaps(&mut h);
    assert_eq!(count_of(&now, &["Channel address"]), 1, "{now:?}");
    run(&mut h, "plcaddress", json!({"rack": node, "style": "iec"}));
    let now = gaps(&mut h);
    assert_eq!(count_of(&now, &["Channel address"]), 0, "{now:?}");

    // Taken out of its node it has no place and no start of its own.
    run(&mut h, "plcslot", json!({"card": di, "rack": null}));
    let now = gaps(&mut h);
    assert_eq!((count_of(&now, &["Node and slot number"]), count_of(&now, &["Slot address"])), (1, 1), "{now:?}");
}
