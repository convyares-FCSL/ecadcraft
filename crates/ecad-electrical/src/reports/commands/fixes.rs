//! The commands that carry out a check's fix.

use ecad_model::Document;

use crate::checks::Fix;
use crate::locations::BoxCache;
use crate::reports::{kept, repeats};

/// The JSON forms that carry out a fix, one per button: (button words, command,
/// params), each one transaction (**Split jumper bar at 4**,
/// **Remove partition**; **Drop missing positions**, **Delete jumper bar**). Empty when the strip or key is gone.
pub fn accessory_fix_commands(doc: &Document, plc: &crate::plc::kept::Plc, fix: Fix) -> Vec<(String, &'static str, serde_json::Value)> {
    use serde_json::json;
    match fix {
        Fix::JumperBarAcrossPartition(..)
        | Fix::JumperBarOrphan(..)
        | Fix::PlaceByRule(_)
        | Fix::MoveToNextFree(_)
        | Fix::MoveToNewPosition(_)
        | Fix::LevelMissing(..)
        | Fix::FuseDevices => crate::terminal_strips::checks::fix_commands(doc, fix),
        Fix::Plc(c, f) => plc.fix_commands(c, f),
        Fix::UseArticle(c, n) => {
            let o = kept::ReportModels::parts(doc);
            let Some(e) = o.entry(c, n) else { return Vec::new() };
            let Some(best) = o.article_values(c, n).into_iter().next() else { return Vec::new() };
            let mut params = json!({"manufacturer_part_no": e.manufacturer_part_no, "field": "supplier_part_no", "value": best.0});
            if let Some(m) = &e.manufacturer {
                params["manufacturer"] = json!(m);
            }
            vec![(format!("Use {} for all", best.0), "partfield", params)]
        }
        Fix::DropMissingFor(c, n) => {
            let read = kept::read::device(doc, c, &mut BoxCache::default());
            let Some(e) = read.iter().flat_map(|d| &d.entries).find(|e| e.line == n) else { return Vec::new() };
            let kept = if e.subs.is_empty() { serde_json::Value::Null } else { json!(e.subs.join(", ")) };
            vec![(format!("Remove {}", e.missing.join(", ")), "partline", json!({"device": c.hex(), "line": n, "set": {"for": kept}}))]
        }
        Fix::PartTwice(c, n, sum) => {
            let to = |what: repeats::Repeats| json!({"device": c.hex(), "line": n, "repeats": what});
            let merge = sum.map(|q| (format!("Merge, quantity {q}"), "partline", to(repeats::Repeats::Merge)));
            merge.into_iter().chain([("Remove the repeat".to_string(), "partline", to(repeats::Repeats::Remove))]).collect()
        }
        Fix::ConnectorNextPin(t) => vec![("Move to next free".to_string(), "pinlabel", json!({"connection_point": t.hex(), "to": "next"}))],
        Fix::MarkPoles(c) => {
            let Some(p) = crate::symbols::poles::offered(doc, c) else { return Vec::new() };
            let form = |fed_at: &[String], feeds: &[String]| {
                (format!("Fed at {}", fed_at.join(", ")), "poles", json!({"device": c.hex(), "fed_at": fed_at, "feeds": feeds}))
            };
            vec![form(&p.fed_at, &p.feeds), form(&p.feeds, &p.fed_at)]
        }
        Fix::SetPins(c, n) => {
            vec![(format!("Set pins to {n}"), "setprop", json!({"device": c.hex(), "key": crate::connectors::PINS_KEY, "value": n.to_string()}))]
        }
        _ => Vec::new(),
    }
}
