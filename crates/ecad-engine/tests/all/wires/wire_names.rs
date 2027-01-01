//! What a wire is called (docs/user/wires.md, "Wire numbers"): the number its line shows is the one that every list, check, lens and
//! message names it by, however many numbers are stored on its net.

use ecad_electrical::wires::words;
use ecad_electrical::{circuits::RatedSubject, wires::hover};
use ecad_model::connectivity::wiring;
use ecad_model::{PageId, WireId};
use serde_json::json;

use crate::common::{H, id};

/// The places that name wire `w`, by what they say of it.
struct Said {
    /// On its line, without its potential, size and colour.
    label: Option<String>,
    list: Option<String>,
    called: String,
    name: String,
    words: String,
    rated: String,
    /// The lens of the wire: its first line, and that of its number.
    lens: [String; 2],
    /// Properties: its number, and whether that is fixed.
    properties: [String; 2],
}

fn said(h: &mut H, w: WireId, page: PageId) -> Said {
    h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let lens: Vec<String> = hover::wire_lines(&doc, Some(w), None, page).into_iter().map(|l| l.text).collect();
        let number = lens.iter().find(|l| l.starts_with("Wire number") || *l == "Unnumbered").cloned();
        let rows = ecad_electrical::properties::wire_section(&doc, w);
        let row = |key: &str| rows.rows.iter().find(|r| r.key == key).map(|r| r.value.clone()).unwrap_or_default();
        Said {
            label: wiring::label(&doc, w).map(|l| l.number),
            list: p.reports().wire(w).and_then(|r| r.wire_number.clone()),
            called: words::wire_called(&doc, w),
            name: words::wire_name(&doc, w),
            words: words::wire_words(&doc, w),
            rated: RatedSubject::Wire(w).words(&doc),
            lens: [lens[0].clone(), number.unwrap_or_default()],
            properties: [row("wire_number"), row("wire_number_fixed")],
        }
    })
}

/// That every place names `w` by `number`, or by none and by where it runs, `ends`.
fn is_called(h: &mut H, what: &str, w: WireId, number: Option<&str>, ends: &str) {
    let page = h.first_page();
    let s = said(h, w, page);
    let n = |with: &str, without: &str| number.map_or_else(|| without.to_string(), |n| with.replace('#', n));
    assert_eq!((s.label.as_deref(), s.list.as_deref()), (number, number), "{what}: its label and the wire list");
    assert_eq!(s.called, n("wire #", "a wire with no number"), "{what}: pointed at");
    assert_eq!(s.name, n("#", &format!("wire {ends}")), "{what}: its name");
    assert_eq!(s.words, n("#", ends), "{what}: after the word wire");
    assert_eq!(s.rated, n("#", "wire"), "{what}: a row of its rating");
    assert_eq!(s.lens, [n("Wire #", "Wire (no number)"), n("Wire number # (fixed)", "Unnumbered")], "{what}: its lens");
    assert_eq!(s.properties, [n("#", "?"), n("yes", "no")], "{what}: Properties");
    h.checks_as_built(what);
}

/// Five terminals in a row, 60 mm apart, in a project that numbers `by` net or by conductor.
fn five_terminals(by: &str) -> H {
    let mut h = H::new(0x41_0070);
    h.run("wiresettings", json!({"number_by": by})).unwrap();
    for (x, tag) in [(0, "-X01"), (60, "-X02"), (120, "-X03"), (180, "-X04"), (240, "-X05")] {
        h.run("place", json!({"symbol": "terminal_block", "at": [x, 0], "tag": tag})).unwrap();
    }
    h
}

fn wire(h: &mut H, a: i32, b: i32) -> WireId {
    id(&h.run("wire", json!({"points": [[a, 0], [b, 0]]})).unwrap(), "wire")
}

fn number(h: &mut H, w: WireId, value: &str) {
    h.run("wirenumber", json!({"wire": w.hex(), "value": value})).unwrap();
}

/// A wire that joins two numbered nets makes one net with two numbers stored on its wires. Numbered by net, every wire of it is
/// called by the one number its line shows; numbered by wire, each by its own, and one with none by no other's.
#[test]
fn a_wire_is_called_by_the_number_its_line_shows() {
    for by in ["net", "conductor"] {
        let mut h = five_terminals(by);
        let per_net = by == "net";
        let one = wire(&mut h, 0, 60);
        is_called(&mut h, "no number", one, None, "-X01:1 to -X02:1");
        number(&mut h, one, "N7");
        let two = wire(&mut h, 60, 120);
        is_called(&mut h, "on a numbered net", two, per_net.then_some("N7"), "-X02:1 to -X03:1");
        let far = wire(&mut h, 180, 240);
        number(&mut h, far, "N3");
        let join = wire(&mut h, 120, 180);
        let shown = |own: Option<&'static str>| if per_net { Some("N3") } else { own };
        is_called(&mut h, "joined, N7 stored", one, shown(Some("N7")), "");
        is_called(&mut h, "joined, N3 stored", far, shown(Some("N3")), "");
        is_called(&mut h, "joined, none stored", two, shown(None), "-X02:1 to -X03:1");
        is_called(&mut h, "the one that joins them", join, shown(None), "-X03:1 to -X04:1");

        // What a person reads when a command names it, as a core that is numbered like any wire.
        h.run("setdefault", json!({"key": "wiring.number_cores", "value": "yes"})).unwrap();
        let name = if per_net { "N3" } else { "-X03:1 to -X04:1" };
        h.run("cableslash", json!({"from": [150, -5], "to": [150, 5], "tag": "-W01"})).unwrap();
        let again = h.run("cableslash", json!({"from": [150, -5], "to": [150, 5], "tag": "-W02"})).unwrap_err();
        assert!(again.starts_with(&format!("Wire {name} is already in cable -W01")), "{by}: {again}");
    }
}

/// A point's lens says each wire on it by the number the wire shows.
#[test]
fn a_points_lens_calls_a_wire_by_the_number_it_shows() {
    let mut h = five_terminals("net");
    let one = wire(&mut h, 0, 60);
    number(&mut h, one, "N7");
    let far = wire(&mut h, 180, 240);
    number(&mut h, far, "N3");
    wire(&mut h, 60, 180);
    let doc = h.doc();
    let t = doc.wires()[&one].ends[0];
    assert_eq!(wiring::wire_number(&doc, one).as_deref(), Some("N3"));
    let lens: Vec<String> = ecad_electrical::devices::hover::connection_point_lines(&doc, t).into_iter().map(|l| l.text).collect();
    assert!(lens.iter().any(|l| l.trim() == "wire N3") && !lens.iter().any(|l| l.contains("N7")), "{lens:?}");
}
