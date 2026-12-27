//! A function or location that only an item of the BOM uses (a part bought with no device): counted, not removed while
//! the item has it, and moved with a merge.

use serde_json::json;

use crate::common::H;

#[test]
fn an_item_uses_the_function_and_location_it_is_given() {
    let mut h = H::new(0x4e9_2601);
    let mut only = Vec::new();
    for (aspect, tag, other) in [("location", "+CP7", "+CP8"), ("function", "=F7", "=F8")] {
        h.run("designationadd", json!({"aspect": aspect, "tag": tag})).unwrap();
        h.run("designationadd", json!({"aspect": aspect, "tag": other})).unwrap();
        let mut item = json!({"description": "Label set", "qty": 2});
        item[aspect] = json!(tag);
        only.push((aspect, tag, other, h.run("bomitem", item).unwrap()["item"].clone()));
    }
    let row = |h: &mut H, aspect: &str, tag: &str| {
        let v = h.run("designations", json!({"aspect": aspect})).unwrap();
        let list = v[format!("{aspect}s")]["entries"].as_array().unwrap().clone();
        list.into_iter().find(|r| r["tag"] == tag)
    };
    for (aspect, tag, other, item) in only {
        let used = row(&mut h, aspect, tag).unwrap();
        assert_eq!((used["items"].as_u64(), used["unused"].as_bool(), used["uses"].as_str()), (Some(1), Some(false), Some("1 item")), "{used}");
        let e = h.run("designationremove", json!({"aspect": aspect, "tag": tag})).unwrap_err().to_string();
        assert!(e.contains(&format!("{tag} is used by 1 item")), "{e}");
        let head = h.head();
        h.run("designationmerge", json!({"aspect": aspect, "from": tag, "into": other})).unwrap();
        assert_eq!(h.head(), head + 1, "one step");
        assert!(row(&mut h, aspect, tag).is_none());
        assert_eq!(row(&mut h, aspect, other).unwrap()["items"], 1, "the item is in {other} now");
        // One undo gives it back, and the count with it.
        h.cmdline("u");
        assert_eq!(row(&mut h, aspect, tag).unwrap()["items"], 1);
        assert_eq!(row(&mut h, aspect, other).unwrap()["items"], 0);
        // An item taken off the BOM leaves its entry unused.
        h.run("bomitem", json!({"item": item, "delete": true})).unwrap();
        assert_eq!(row(&mut h, aspect, tag).unwrap()["unused"], true);
        h.run("designationremove", json!({"aspect": aspect, "tag": tag})).unwrap();
    }
}
