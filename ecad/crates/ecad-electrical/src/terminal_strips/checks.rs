//! A terminal strip's checks: orphan accessory places, jumper bars across partitions and jumper bars
//! naming missing positions, and the commands that fix them and the other strip checks (position
//! clashes, missing levels, fuse devices off a strip).

use crate::checks::{Check, Fill, Fix, Kind, Object, Sentence};
use crate::reports::kept;

/// Whether the position before gap `gap` of strip `s` is PE (the end gap: the last position).
pub(crate) fn gap_pe(s: &crate::terminal_strips::strip_model::StripData, gap: &str) -> bool {
    match gap {
        "start" => false,
        "end" => s.rows.last().is_some_and(|r| r.pe),
        l => s.rows.iter().rev().find(|r| r.label == l).is_some_and(|r| r.pe),
    }
}

/// Checks rows of one strip: orphan places, jumper bars across partitions, jumper bars naming
/// missing positions. The go-to is the strip's last terminal block, or the jumper bar's first drawn
/// terminal block.
pub(crate) fn accessory_checks(s: &crate::terminal_strips::strip_model::StripData) -> Vec<Check> {
    let mut out = Vec::new();
    let last = s.highest().and_then(|r| r.go);
    let obj = |r: Option<&crate::terminal_strips::strip_model::BlockRow>| {
        r.and_then(|r| r.connection_point).map_or(Object::Device(s.component), Object::ConnectionPoint)
    };
    for (i, (spot, items)) in s.acc.orphans.iter().enumerate() {
        let label = spot.label().unwrap_or("?");
        let words: Vec<&str> = items.iter().map(|a| a.words()).collect();
        let on = spot.is_on();
        out.push(Check {
            kind: Kind::AccessoryOrphan,
            page: last.map(|(p, _)| p),
            at: last.map(|(_, a)| a),
            object: obj(s.highest()),
            said: if on {
                Sentence::new("{strip}: {accessories} on {label}, but {strip} has no position {label}")
            } else {
                Sentence::new("{strip}: {accessories} after {label}, but {strip} has no position {label}")
            }
            .with("strip", Fill::own(s.tag.clone()))
            .with("accessories", Fill::Words(words))
            .with("label", label),
            fix: Some(Fix::AccessoryOrphan(s.component, u16::try_from(i).unwrap_or(u16::MAX))),
        });
    }
    for l in &s.acc.jumper_bars {
        let first = l.labels.iter().find_map(|x| s.rows.iter().find(|r| r.label == *x && !r.spare()));
        let go = first.and_then(|r| r.go).or(last);
        let n = u16::try_from(l.n).unwrap_or(u16::MAX);
        for at in &l.crosses {
            let i = s.rows.iter().position(|r| r.label == *at).unwrap_or(0);
            out.push(Check {
                kind: Kind::JumperBarAcrossPartition,
                page: go.map(|(p, _)| p),
                at: go.map(|(_, a)| a),
                object: obj(first),
                said: Sentence::new("{strip}: jumper bar {bar} crosses the partition after {at}")
                    .with("strip", Fill::own(s.tag.clone()))
                    .with("bar", l.text.clone())
                    .with("at", at.clone()),
                fix: Some(Fix::JumperBarAcrossPartition(s.component, n, u16::try_from(i).unwrap_or(u16::MAX))),
            });
        }
        if !l.missing.is_empty() {
            out.push(Check {
                kind: Kind::JumperBarOrphan,
                page: go.map(|(p, _)| p),
                at: go.map(|(_, a)| a),
                object: obj(first),
                said: Sentence::new("{strip}: jumper bar {bar} names {names}, which {strip} does not have")
                    .with("strip", Fill::own(s.tag.clone()))
                    .with("bar", l.text.clone())
                    .with("names", l.missing.join(", ")),
                fix: Some(Fix::JumperBarOrphan(s.component, n)),
            });
        }
    }
    out
}

/// The JSON forms that carry out a strip check's fix, one per button: (button words, command,
/// params), each one transaction (**Move to end**, **Remove**; **Split jumper bar at 4**,
/// **Remove partition**; **Drop missing positions**, **Delete jumper bar**; **Move to next free**;
/// **Drop missing levels**; **Make -F01 a strip position**). Empty when the strip or key is gone, or
/// for a fix that is not a strip's.
pub(crate) fn fix_commands(o: &kept::ReportModels, fix: Fix) -> Vec<(String, &'static str, serde_json::Value)> {
    use serde_json::json;
    match fix {
        Fix::AccessoryOrphan(c, i) => {
            let Some((spot, items)) = o.strips.get(c).and_then(|s| s.acc.orphans.get(usize::from(i))) else { return Vec::new() };
            let Some(label) = spot.label() else { return Vec::new() };
            let mut out = Vec::new();
            if spot.is_on() {
                out.push(("Remove".to_string(), "accessory", json!({"strip": c.hex(), "on": true, "clear": [label]})));
            } else {
                let words: Vec<&str> = items.iter().map(|a| a.key()).collect();
                out.push(("Move to end".to_string(), "accessory", json!({"strip": c.hex(), "at": "end", "add": words, "clear": [label]})));
                out.push(("Remove".to_string(), "accessory", json!({"strip": c.hex(), "clear": [label]})));
            }
            out
        }
        Fix::JumperBarAcrossPartition(c, n, i) => {
            let Some(label) = o.strips.get(c).and_then(|s| s.rows.get(usize::from(i))).map(|r| r.label.clone()) else { return Vec::new() };
            vec![
                (format!("Split jumper bar at {label}"), "jumper", json!({"jumper_bar": {"strip": c.hex(), "n": n}, "split_at": label})),
                ("Remove partition".to_string(), "accessory", json!({"strip": c.hex(), "at": label, "remove": ["partition"]})),
            ]
        }
        Fix::JumperBarOrphan(c, n) => vec![
            ("Drop missing positions".to_string(), "jumper", json!({"jumper_bar": {"strip": c.hex(), "n": n}, "drop_missing": true})),
            ("Delete jumper bar".to_string(), "jumper", json!({"jumper_bar": {"strip": c.hex(), "n": n}, "delete": true})),
        ],
        Fix::MoveToNextFree(t) => {
            vec![("Move to next free".to_string(), "terminalblocklabel", json!({"connection_point": t.hex(), "move_to": "next"}))]
        }
        Fix::MoveToNewPosition(t) => {
            vec![("Move to new position".to_string(), "terminalblocklabel", json!({"connection_point": t.hex(), "move_to": "new"}))]
        }
        Fix::LevelMissing(c, n) => {
            let Some(s) = o.strips.get(c) else { return Vec::new() };
            let kept = s.level_missing.iter().find(|(m, _)| *m == u32::from(n)).map(|(_, items)| items.clone()).unwrap_or_default();
            let after = s
                .acc
                .jumper_bars
                .iter()
                .find(|l| l.n == u32::from(n))
                .and_then(|l| ecad_model::connectivity::jumper_bars::parse(&l.text).ok())
                .map(|p| crate::terminal_strips::accessories::drop_items(&p, &kept));
            let mut out = Vec::new();
            if let Some(v) = after
                && !v.0.is_empty()
            {
                let at = json!({"strip": c.hex(), "n": n});
                out.push(("Drop missing levels".to_string(), "jumper", json!({"jumper_bar": at, "positions": v.text()})));
            }
            out.push(("Delete jumper bar".to_string(), "jumper", json!({"jumper_bar": {"strip": c.hex(), "n": n}, "delete": true})));
            out
        }
        Fix::FuseDevices => o
            .strips
            .fuse_devices
            .iter()
            .map(|d| {
                let tag = o.device(*d).map_or_else(|| "?".to_string(), |x| x.tag.clone());
                (format!("Make {tag} a strip position"), "toposition", json!({"device": d.hex()}))
            })
            .collect(),
        _ => Vec::new(),
    }
}
