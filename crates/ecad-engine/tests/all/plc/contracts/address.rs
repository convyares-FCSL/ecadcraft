//! PLC addressing (`address-*`, `no-address`).
//!
//! Addresses are read where a person reads them: the `Address` text on each drawn cell
//! (`pagetexts`), and `plcnodes`' per-slot `inputs`/`outputs` (an IO-Link port's cell shows its
//! input address only). The I/O list is not used here.

use std::collections::BTreeSet;

use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::plc::contracts::*;

/// Fixture P with check F's fence on `-N01S02` and every channel of every slot drawn (rest), so each
/// slot's addresses are on a page.
fn all_drawn(seed: u64) -> (P, BTreeMap<&'static str, DeviceId>) {
    let (mut p, c) = with_slots(seed);
    fence_inputs(&mut p, c["-N01S02"]);
    p.h.run("plcchannels", json!({"slot": c["-N01S02"].hex(), "rest": true})).unwrap();
    p.h.run("plcchannels", json!({"slot": c["-N01S03"].hex(), "rest": true, "at": [100, 50]})).unwrap();
    p.h.activate(p.analogue);
    p.h.run("plcchannels", json!({"slot": c["-N01S04"].hex(), "rest": true, "at": [100, 200]})).unwrap();
    p.h.activate(p.iolink);
    p.h.run("plcchannels", json!({"slot": c["-N01S05"].hex(), "rest": true, "at": [100, 200]})).unwrap();
    p.h.activate(p.outputs);
    p.h.run("plcchannels", json!({"slot": c["-N01S06"].hex(), "rest": true, "at": [100, 50]})).unwrap();
    (p, c)
}

/// Every shown text on every page.
fn all_texts(p: &mut P) -> BTreeSet<String> {
    let pages = p.h.doc().page_order().to_vec();
    pages.into_iter().flat_map(|pg| text_values(&mut p.h, pg)).collect()
}

/// The address texts only (`I0.0`, `QW4`, `%IX2.3`, `I:2/00`, `O:6/00`), not captions or pins.
fn addresses(t: &BTreeSet<String>) -> BTreeSet<String> {
    t.iter()
        .filter(|x| {
            let b = x.as_bytes();
            let body = if b.first() == Some(&b'%') { &b[1..] } else { b };
            matches!(body.first(), Some(b'I' | b'Q' | b'O')) && body.get(1).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'W' | b'X' | b':'))
        })
        .cloned()
        .collect()
}

fn has_all(t: &BTreeSet<String>, want: &[String], what: &str) {
    let missing: Vec<&String> = want.iter().filter(|w| !t.contains(*w)).collect();
    assert!(missing.is_empty(), "{what}: missing {missing:?}");
}

fn digital(prefix: &str, bytes: std::ops::RangeInclusive<u32>) -> Vec<String> {
    bytes.flat_map(|b| (0..8).map(move |i| format!("{prefix}{b}.{i}"))).collect()
}

fn words(prefix: &str, at: &[u32]) -> Vec<String> {
    at.iter().map(|b| format!("{prefix}{b}")).collect()
}

/// The first whole number in `v` (`QW0` → 0, `Q8.0` → 8, `%QX8.0` → 8, `8` → 8).
fn first_number(v: &Value) -> Option<u64> {
    let t = s(v);
    let d: String = t.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    d.parse().ok()
}

/// The byte where a slot's inputs or outputs start, per `plcnodes`.
fn block_start(p: &mut P, slot: &str, dir: &str) -> Option<u64> {
    let r = slot_row(&mut p.h, slot)?;
    first_number(&r[dir][0])
}

// ------------------------------------------------------------------------------- addresses by style

/// `byte.bit` (built-in): `-N01S02` I0.0–I1.7, `-N01S03` I2.0–I3.7, `-N01S04` IW4…IW10, `-N01S05` inputs
/// IW12…IW18 and outputs from QW0, `-N01S06` Q8.0–Q9.7; the CM takes no address.
#[test]
fn byte_bit_addresses() {
    let (mut p, _) = all_drawn(0x7045_3e001);
    let t = all_texts(&mut p);
    has_all(&t, &digital("I", 0..=1), "-N01S02");
    has_all(&t, &digital("I", 2..=3), "-N01S03");
    has_all(&t, &words("IW", &[4, 6, 8, 10]), "-N01S04");
    has_all(&t, &words("IW", &[12, 14, 16, 18]), "-N01S05 inputs");
    has_all(&t, &digital("Q", 8..=9), "-N01S06");
    assert!(!t.contains("IW20") && !t.contains("Q10.0") && !t.contains("I4.0"), "nothing beyond the blocks");
    assert_eq!(block_start(&mut p, "-N01S05", "outputs"), Some(0), "IO-Link outputs QW0");
    assert_eq!(block_start(&mut p, "-N01S06", "outputs"), Some(8));
    assert_eq!(block_start(&mut p, "-N01S04", "inputs"), Some(4));
    p.h.check();
}

/// `iec` and `slot` styles, then `none`, each one transaction by `plcaddress {node, style}`;
/// every drawn address follows (live, never stored).
#[test]
fn each_address_style() {
    let (mut p, c) = all_drawn(0x7045_3e002);
    let node = p.node.hex();
    step(&mut p.h, "plcaddress", json!({"node": node, "style": "iec"}));
    let t = all_texts(&mut p);
    has_all(&t, &digital("%IX", 0..=3), "iec digital inputs");
    has_all(&t, &words("%IW", &[4, 6, 8, 10, 12, 14, 16, 18]), "iec words");
    has_all(&t, &digital("%QX", 8..=9), "iec digital outputs");
    assert!(!t.contains("I0.0"), "byte.bit gone");
    step(&mut p.h, "plcaddress", json!({"node": node, "style": "slot"}));
    let t = all_texts(&mut p);
    let a03: Vec<String> = (0..16).map(|n| format!("I:2/{n:02}")).collect();
    let a05: Vec<String> = (0..4).map(|n| format!("I:4/{n:02}")).collect();
    let a07: Vec<String> = (0..16).map(|n| format!("O:6/{n:02}")).collect();
    has_all(&t, &a03, "slot -N01S02");
    has_all(&t, &a05, "slot -N01S04 (analogue: the same)");
    has_all(&t, &a07, "slot -N01S06");
    assert!(t.contains("I:5/00"), "slot -N01S05");
    // `n` is the channel number shown: plc.channel.first 1 on -N01S02.
    p.h.run("setprop", json!({"device": c["-N01S02"].hex(), "key": "plc.channel.first", "value": "1"})).unwrap();
    let t = all_texts(&mut p);
    assert!(t.contains("I:2/16") && !t.contains("I:2/00"), "slot numbers follow the shown channel number");
    step(&mut p.h, "plcaddress", json!({"node": node, "style": "none"}));
    let t = all_texts(&mut p);
    assert!(!t.iter().any(|x| x.starts_with("I:") || x.starts_with("%I") || x == "I0.0"), "style none: typed addresses only");
    // The style is the node's own field.
    let st = crate::common::plc_node(&p.h.doc(), p.node).address_style;
    assert_eq!(st, Some(ecad_model::objects::plc::AddressStyle::None));
    p.h.check();
}

/// The node's input and output starts move every block (`plcaddress {node, input_start,
/// output_start}`).
#[test]
fn node_starts() {
    let (mut p, _) = all_drawn(0x7045_3e003);
    step(&mut p.h, "plcaddress", json!({"node": p.node.hex(), "input_start": 100, "output_start": 200}));
    let t = all_texts(&mut p);
    has_all(&t, &digital("I", 100..=101), "-N01S02 from 100");
    has_all(&t, &words("IW", &[104]), "-N01S04 from 104");
    has_all(&t, &digital("Q", 208..=209), "-N01S06 after the IOL outputs from 200");
}

/// A slot's size override (`plcaddress {slot, size}`) moves the slots after it.
#[test]
fn size_override() {
    let (mut p, c) = all_drawn(0x7045_3e004);
    step(&mut p.h, "plcaddress", json!({"slot": c["-N01S02"].hex(), "size": 4}));
    let t = all_texts(&mut p);
    has_all(&t, &digital("I", 4..=5), "-N01S03 after a 4-byte -N01S02");
    assert_eq!(doc_prop(&p.h.doc(), c["-N01S02"], "plc.addr.size").as_deref(), Some("4"), "the address size");
}

/// A slot's own bytes a channel (`setprop plc.address.analog.bytes`) widens its block and moves the slot after
/// it; it is the slot's typed field, so the IO-Link key on an analogue slot, a node's key on a slot and
/// `setdefault` at object level are refused with the way to set it.
#[test]
fn own_bytes_a_channel() {
    let (mut p, c) = all_drawn(0x7045_3e005);
    let a05 = c["-N01S04"].hex();
    let before = block_start(&mut p, "-N01S05", "inputs").expect("-N01S05 inputs");
    step(&mut p.h, "setprop", json!({"device": a05, "key": "plc.address.analog.bytes", "value": "4"}));
    let after = block_start(&mut p, "-N01S05", "inputs").expect("-N01S05 inputs");
    assert!(after > before, "-N01S05 moves after a wider -N01S04: {before} -> {after}");
    let own = match &p.h.doc().devices()[&c["-N01S04"]].device_type {
        ecad_model::DeviceType::PlcSlot(m) => m.channel_bytes,
        _ => None,
    };
    assert!(own.is_some(), "the slot's own field holds it");
    assert!(!p.h.doc().devices()[&c["-N01S04"]].properties.contains_key("plc.address.analog.bytes"), "never the property bag");
    let e = p.h.run("setprop", json!({"device": a05, "key": "plc.address.iol.bytes", "value": "4"})).unwrap_err().to_string();
    assert!(e.contains("plc.address.analog.bytes"), "{e}");
    let e = p.h.run("setprop", json!({"device": a05, "key": "plc.slots", "value": "4"})).unwrap_err().to_string();
    assert!(e.contains("PLC node's field"), "{e}");
    let e = p.h.run("setdefault", json!({"key": "plc.address.analog.bytes", "level": "object", "device": a05, "value": 2})).unwrap_err().to_string();
    assert!(e.contains("setprop"), "{e}");
    p.h.check();
}

// ------------------------------------------------------------------------------- slot moves

/// Moving `-N01S02` to slot 9 shifts every later input slot and the echo counts the 4 slots whose
/// addresses change; after `plcaddress fix` the same move changes no address; `clear` makes them
/// automatic again.
#[test]
fn live_addresses_fix_and_clear() {
    let (mut p, c) = all_drawn(0x7045_4e001);
    let node = p.node.hex();
    let before = all_texts(&mut p);
    p.h.run("plcslot", json!({"slot": c["-N01S02"].hex(), "slot_number": 9})).unwrap();
    let e = echo(&p.h, 3);
    // As built the count leaves out the moved slot itself (-N01S03, -N01S04, -N01S05; -N01S06's outputs stay).
    assert!(e.contains("addresses of 3 slots change"), "{e}");
    let t = all_texts(&mut p);
    has_all(&t, &digital("I", 0..=1), "-N01S03 now first");
    has_all(&t, &digital("I", 18..=19), "-N01S02 after -N01S05 (bytes 2–17)");
    has_all(&t, &digital("Q", 8..=9), "-N01S06 unchanged");
    p.h.cmdline("u");
    assert_eq!(all_texts(&mut p), before, "u puts every address back");
    // Fix: one transaction, a pinned start on each slot.
    step(&mut p.h, "plcaddress", json!({"node": node, "fix": true}));
    let e = echo(&p.h, 3);
    assert!(e.contains("slots pinned at their current addresses"), "{e}");
    let d = p.h.doc();
    assert_eq!(doc_prop(&d, c["-N01S03"], "plc.addr.start.input").as_deref(), Some("2"));
    assert_eq!(doc_prop(&d, c["-N01S04"], "plc.addr.start.input").as_deref(), Some("4"));
    p.h.run("plcslot", json!({"slot": c["-N01S02"].hex(), "slot_number": 9})).unwrap();
    assert_eq!(addresses(&all_texts(&mut p)), addresses(&before), "pinned: a slot move changes no address");
    // Clear: automatic again, -N01S02 now after -N01S05.
    step(&mut p.h, "plcaddress", json!({"node": node, "clear": true}));
    let d = p.h.doc();
    assert!(c.values().all(|x| doc_prop(&d, *x, "plc.addr.start.input").is_none()), "every pin removed");
    has_all(&all_texts(&mut p), &digital("I", 18..=19), "automatic again");
    p.h.check();
}

/// A pinned start keeps a slot's addresses and the slots after it follow it; `null` unpins.
#[test]
fn pinned_start_on_one_slot() {
    let (mut p, c) = all_drawn(0x7045_4e002);
    step(&mut p.h, "plcaddress", json!({"slot": c["-N01S04"].hex(), "input_start": 20}));
    let e = echo(&p.h, 3);
    // The echo reads "-N01S04: addresses of n slots change.".
    assert!(e.contains("-N01S04") && e.contains("slots change"), "{e}");
    let t = all_texts(&mut p);
    has_all(&t, &words("IW", &[20, 22, 24, 26]), "-N01S04 at 20");
    has_all(&t, &words("IW", &[28, 30, 32, 34]), "-N01S05 follows it");
    has_all(&t, &digital("I", 0..=3), "slots before it stay");
    // Moving an earlier slot does not move the pinned one.
    p.h.run("plcslot", json!({"slot": c["-N01S02"].hex(), "slot_number": 10})).unwrap();
    has_all(&all_texts(&mut p), &words("IW", &[20]), "-N01S04 keeps its start");
    step(&mut p.h, "plcaddress", json!({"slot": c["-N01S04"].hex(), "input_start": null}));
    assert_eq!(doc_prop(&p.h.doc(), c["-N01S04"], "plc.addr.start.input"), None);
}

// ------------------------------------------------------------------------------- typed and pinned addresses, address rows

/// A typed address equal to another channel's automatic address in the same node is `address-twice`
/// (go-to the typed one); **Clear the typed address** clears it; the same address in another node
/// raises nothing.
#[test]
fn address_twice_within_a_node_only() {
    let (mut p, c) = all_drawn(0x7045_5e101);
    p.h.run("plcchannel", json!({"slot": c["-N01S02"].hex(), "channel": 3, "address": "I2.3"})).unwrap();
    let rows = checks_of(&mut p.h, "address-twice");
    assert_eq!(rows.len(), 1, "{rows:?}");
    let t = rows[0].to_string();
    assert!(t.contains("I2.3 is the address of") && t.contains("(typed)"), "{t}");
    assert_eq!(rows[0]["severity"], "warning");
    rows_have_a_way_out(&mut p.h, "address-twice");
    step(&mut p.h, "plcchannel", json!({"slot": c["-N01S02"].hex(), "channel": 3, "address": null}));
    assert!(checks_of(&mut p.h, "address-twice").is_empty());
    // A second node: its own I0.0 does not clash with -N01's.
    p.h.activate(p.cpu_page);
    let im = p.h.run("place", json!({"symbol": "plcim", "at": [600, 200]})).unwrap();
    let slot = place_slot(&mut p.h, "plcdi", 640.0, json!({"node": im["node"].clone(), "slot_number": 1}));
    p.h.run("plcchannels", json!({"slot": slot["device"].clone(), "rest": true, "at": [600, 50]})).unwrap();
    assert!(checks_of(&mut p.h, "address-twice").is_empty(), "nodes are separate nodes");
}

/// `address-overlap`: `-N01S04` pinned at 0 overlaps `-N01S02`; **Unpin -N01S04** clears it.
#[test]
fn address_overlap_and_unpin() {
    let (mut p, c) = all_drawn(0x7045_7e401);
    p.h.run("plcaddress", json!({"slot": c["-N01S04"].hex(), "input_start": 0})).unwrap();
    let rows = checks_of(&mut p.h, "address-overlap");
    assert!(!rows.is_empty());
    assert!(rows.iter().any(|r| r.to_string().contains("-N01S04 inputs") && r.to_string().contains("overlap -N01S02 inputs")), "{rows:?}");
    assert!(rows.iter().all(|r| !r["object"].to_string().contains(&p.node.hex())), "{rows:?}");
    rows_have_a_way_out(&mut p.h, "address-overlap");
    step(&mut p.h, "plcaddress", json!({"slot": c["-N01S04"].hex(), "input_start": null}));
    assert!(checks_of(&mut p.h, "address-overlap").is_empty());
}

/// A block passing byte 65535 gets no address and an `address-overflow` row; **Unpin** clears it;
/// never a panic.
#[test]
fn address_overflow() {
    let (mut p, c) = all_drawn(0x7045_7e402);
    p.h.run("plcaddress", json!({"slot": c["-N01S03"].hex(), "input_start": 65535, "size": 4096})).unwrap();
    let rows = checks_of(&mut p.h, "address-overflow");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("-N01S03's block passes byte 65535"), "{}", rows[0]);
    rows_have_a_way_out(&mut p.h, "address-overflow");
    read_everything(&mut p.h);
    let t = all_texts(&mut p);
    assert!(!t.iter().any(|x| x.starts_with("I65535.") || x.starts_with("I65536")), "no address past the limit: {t:?}");
    p.h.run("plcaddress", json!({"slot": c["-N01S03"].hex(), "input_start": null})).unwrap();
    assert!(checks_of(&mut p.h, "address-overflow").is_empty());
    p.h.check();
}

/// `no-address`: style `none` with used channels: one Note count row.
#[test]
fn no_address_count_row() {
    let (mut p, _) = all_drawn(0x7045_7e403);
    p.h.run("plcaddress", json!({"node": p.node.hex(), "style": "none"})).unwrap();
    let rows = checks_of(&mut p.h, "no-address");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("8 used channels have no address"), "{}", rows[0]);
    assert_eq!(rows[0]["severity"], "note");
    // Spare channels raise nothing.
    assert!(checks_of(&mut p.h, "address-twice").is_empty() && checks_of(&mut p.h, "address-overlap").is_empty());
}

/// A project that gives no addresses on purpose has no row for them; a node that gives some anyway has one for what is missing.
#[test]
fn a_project_without_addresses_has_no_row_for_them() {
    let (mut p, c) = all_drawn(0x7045_7e404);
    p.h.run("setdefault", json!({"key": "plc.address.style", "level": "project", "value": "none"})).unwrap();
    assert!(checks_of(&mut p.h, "no-address").is_empty(), "{:?}", checks_of(&mut p.h, "no-address"));
    p.h.run("plcaddress", json!({"node": p.node.hex(), "style": "none"})).unwrap();
    assert!(checks_of(&mut p.h, "no-address").is_empty());
    p.h.run("plcaddress", json!({"node": p.node.hex(), "style": "byte.bit"})).unwrap();
    assert!(checks_of(&mut p.h, "no-address").is_empty(), "each has one");
    p.h.run("plcaddress", json!({"slot": c["-N01S02"].hex(), "input_start": 65535, "size": 4096})).unwrap();
    assert_eq!(checks_of(&mut p.h, "no-address").len(), 1, "its block has none to give");
}

// ------------------------------------------------------------------------------- hostile addresses

/// Hostile address params and stored values: refusal or row, never a panic.
#[test]
fn hostile_addresses() {
    let (mut p, c) = all_drawn(0x7045_ae401);
    let a03 = c["-N01S02"].hex();
    let node = p.node.hex();
    for v in [json!(-1), json!(65536), json!(1e300), json!("x"), json!(u64::MAX)] {
        survives(&mut p.h, "plcaddress", json!({"slot": a03, "input_start": v}));
        survives(&mut p.h, "plcaddress", json!({"slot": a03, "size": v}));
        survives(&mut p.h, "plcaddress", json!({"node": node, "input_start": v}));
    }
    survives(&mut p.h, "plcaddress", json!({"node": node, "style": "vendor"}));
    survives(&mut p.h, "plcaddress", json!({"node": node, "fix": true, "clear": true}));
    survives(&mut p.h, "plcaddress", json!({"node": a03, "fix": true}));
    survives(&mut p.h, "plcaddress", json!({"slot": node, "input_start": 1}));
    survives(&mut p.h, "plcaddress", json!({}));
    for v in ["0", "4097", "99999999999999999999", "-3"] {
        survives(&mut p.h, "setprop", json!({"device": a03, "key": "plc.addr.size", "value": v}));
        survives(&mut p.h, "setprop", json!({"device": a03, "key": "plc.addr.start.input", "value": v}));
    }
    raw_setprop(&mut p.h, p.node, "plc.address.start.input", Some("65535"));
    let mut h = reload(p.h, "hostile addresses", 0x7045_ae402);
    read_everything(&mut h);
    h.check();
}
