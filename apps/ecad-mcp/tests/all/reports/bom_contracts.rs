//! MCP contract: `partline` (add, kit, edit, remove),
//! `bomitem` (add, edit, delete) and `partfield` each record one transaction by
//! `Author::Agent(<client>)` and are refused with writes off; a `for` naming a fuse the bank lacks
//! is refused in words and writes nothing; `bom` works with writes off and records nothing;
//! hostile values are errors in words.

use ecad_engine::agent::policy;
use serde_json::{Value, json};

use crate::common::{assert_one_labelled, writer};

const WRITER_SEED: u64 = 47;

fn component(v: &Value) -> String {
    v["device"].as_str().unwrap().to_string()
}

#[test]
fn partline_bomitem_and_article_by_the_agent() {
    let mut c = writer(WRITER_SEED);
    let k = component(&c.exec("place", json!({"symbol": "coil", "at": [100, 100]})));
    let f = component(&c.exec("place", json!({"symbol": "fusebank8", "at": [200, 100]})));

    let n = c.log().len();
    let v =
        c.exec("partline", json!({"device": k, "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "description": "Aux block"}}));
    assert_eq!(v["lines"], json!([1]));
    assert_one_labelled(&mut c, n, "Add part line");

    let n = c.log().len();
    c.exec("partline", json!({"device": k, "kit": "Starter set", "add": [{"manufacturer_part_no": "SUP-1"}, {"manufacturer_part_no": "LBL-1"}]}));
    assert_one_labelled(&mut c, n, "Add kit Starter set");

    let n = c.log().len();
    c.exec("partline", json!({"device": k, "line": 2, "set": {"qty": 2}}));
    assert_one_labelled(&mut c, n, "Edit part line");

    let n = c.log().len();
    c.exec("partline", json!({"device": k, "line": 3, "remove": true}));
    assert_one_labelled(&mut c, n, "Remove part line");

    // A fuse the bank lacks: refused in words, nothing written.
    let n = c.log().len();
    let m = c.refused("execute", json!({"command": "partline", "params": {"device": f, "add": {"manufacturer_part_no": "FU", "for": "13"}}}));
    assert!(m.contains("has no fuse 13. Its fuses are 1-8."), "{m}");
    assert_eq!(c.log().len(), n);

    let n = c.log().len();
    let item = c.exec("bomitem", json!({"description": "DIN rail 35x7.5", "qty": 2, "unit": "m"}))["item"].as_str().unwrap().to_string();
    assert_one_labelled(&mut c, n, "Add item");
    let n = c.log().len();
    c.exec("bomitem", json!({"item": item, "set": {"manufacturer_part_no": "DR-35"}}));
    assert_one_labelled(&mut c, n, "Edit item");

    let n = c.log().len();
    let v = c.exec("partfield", json!({"manufacturer_part_no": "AB-1NO", "field": "supplier_part_no", "value": "A-0110"}));
    assert_eq!(v["message"], "Set Supplier Part No A-0110 on 1 part (1 line).");
    assert_one_labelled(&mut c, n, "Set Supplier Part No");

    // `bom` reads the new fields, with the article column for this call only.
    let n = c.log().len();
    let rows = c.exec("bom", json!({"columns": ["supplier_part_no"]}))["rows"].as_array().unwrap().clone();
    let aux = rows.iter().find(|r| r["manufacturer_part_no"] == "AB-1NO").unwrap();
    assert_eq!(aux["supplier_part_no"], "A-0110");
    let rail = rows.iter().find(|r| r["manufacturer_part_no"] == "DR-35").unwrap();
    assert_eq!((rail["qty"].clone(), rail["unit"].clone(), rail["entries"][0]["item"].clone()), (json!(2), json!("m"), json!(item)));
    assert_eq!(c.log().len(), n, "reading records nothing");

    let n = c.log().len();
    c.exec("bomitem", json!({"item": item, "delete": true}));
    assert_one_labelled(&mut c, n, "Delete item");

    // Hostile values: errors in words, never a panic, nothing written.
    let n = c.log().len();
    for q in [json!("NaN"), json!(-1), json!(1e308), json!("0.0001"), json!("9".repeat(10_000))] {
        let m = c.refused("execute", json!({"command": "partline", "params": {"device": k, "add": {"manufacturer_part_no": "P", "qty": q}}}));
        assert!(m.contains("is not a quantity") || m.contains("decimals"), "{m}");
    }
    let m = c.refused("execute", json!({"command": "partline", "params": {"device": f, "add": {"manufacturer_part_no": "P", "for": "1-99999"}}}));
    assert!(m.contains("at most 999"), "{m}");
    for key in ["part.0.manufacturer", "part.007.manufacturer", "part.100.manufacturer"] {
        let m = c.refused("execute", json!({"command": "setprop", "params": {"device": k, "key": key, "value": "X"}}));
        assert!(m.contains("is not a part line key"), "{key}: {m}");
    }
    assert_eq!(c.log().len(), n);
}

#[test]
fn writes_are_refused_with_writes_off_and_bom_still_reads() {
    let mut r = crate::mcp_contracts::reader();
    let log = r.log();
    let any = "0123456789abcdef0123456789abcdef";
    for (command, params) in [
        ("partline", json!({"device": any, "add": {"manufacturer_part_no": "AB-1NO"}})),
        ("bomitem", json!({"description": "DIN rail"})),
        ("partfield", json!({"manufacturer_part_no": "AB-1NO", "field": "supplier_part_no", "value": "A-0110"})),
    ] {
        let m = r.refused("execute", json!({"command": command, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{command}");
    }
    let v = r.exec("bom", json!({"columns": ["supplier_part_no"], "lines": "nested"}));
    assert!(v["rows"].is_array(), "{v}");
    assert_eq!(r.log(), log, "nothing recorded with writes off");
}
