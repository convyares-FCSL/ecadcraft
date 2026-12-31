//! One device put to every reading of which of its points make a pole or a contact, to see where they part.
//!
//! | Reading | What it goes by | What it is for |
//! | --- | --- | --- |
//! | `offered` ([`usual`]) | The labels alone | The poles offered for a breaker or a fuse that has none marked |
//! | `sides` ([`trace::across_pole`]) | The sides of the points, then the numbers, then their order | What feeds an output, the line a load is on, a DC device the wrong way round |
//! | `numbers` ([`trace::contact_points`]) | The labels, as IEC 60947 pairs them | Where a contact leads on to |
//! | `trace` ([`dev::followed_from`]) | `numbers`, when the kind of the device or a drawn contact says it has one | What protects a wire, what a source feeds |
//! | `check` ([`dev::poles_checked`]) | The drawn symbol, by label; `numbers` for what no symbol says | A contact bypassed, a supply that goes nowhere |
//! | `drawn` ([`dev::contacts_drawn`]) | The drawn symbol, by point | How a test pulse goes on |
//! | `tried` ([`read`]) | What the symbol says of its device; `sides` for a breaker | The simulation |
//!
//! They do not all answer for every device ([`Reading::answers`]). Each that does is held to the pairs an electrician would name. Where
//! one parts from them it is in a list of [`Known`] differences with its reason: one that is new fails, and so does one that is gone.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::checks::dev;
use ecad_electrical::circuits::trace;
use ecad_electrical::devices::merge::label_of;
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::symbols::catalogue::{STARTERS, of_definition};
use ecad_electrical::symbols::poles::usual;
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::objects::devices::ProtectionKind;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document};
use ecad_simulation::read::{Read, read};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::Client;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Offered,
    Sides,
    Numbers,
    Trace,
    Check,
    Drawn,
    Tried,
}
use Reading::{Check, Drawn, Numbers, Offered, Sides, Trace, Tried};

const ALL: [Reading; 7] = [Offered, Sides, Numbers, Trace, Check, Drawn, Tried];

/// Pairs of points in words, such as `1-2`.
type Pairs = BTreeSet<String>;

/// A document with what the simulation reads of it.
struct Sheet {
    doc: Document,
    read: Read,
}

impl Sheet {
    fn of(doc: Document) -> Sheet {
        let read = read(&doc);
        Sheet { doc, read }
    }

    /// The pairs `reading` gives for device `c`; a change-over's common goes with each way out.
    fn pairs(&self, c: DeviceId, reading: Reading) -> Pairs {
        let doc = &self.doc;
        let points: Vec<ConnectionPointId> = doc.connection_points_of(c).map(|(t, _)| t).collect();
        let each = |to: &dyn Fn(ConnectionPointId) -> Vec<ConnectionPointId>| {
            points.iter().flat_map(|a| to(*a).into_iter().map(|b| (*a, b)).collect::<Vec<_>>()).collect::<Vec<_>>()
        };
        let found: Vec<(ConnectionPointId, ConnectionPointId)> = match reading {
            Offered => return self.offered(c),
            Sides => each(&|t| trace::across_pole(doc, c, t)),
            Numbers => each(&|t| trace::contact_points(doc, t)),
            Trace => each(&|t| dev::followed_from(doc, t)),
            Check => dev::poles_checked(doc, c).into_iter().flat_map(|(a, to)| to.into_iter().map(move |b| (a, b))).collect(),
            Drawn => {
                let ends = |x: Vec<ConnectionPointId>| x.iter().skip(1).map(|b| (x[0], *b)).collect::<Vec<_>>();
                dev::contacts_drawn(doc, c).into_iter().flat_map(ends).collect()
            }
            Tried => {
                let at = |p| points.iter().copied().find(|t| self.read.point_of(*t) == Some(p));
                let ways = self.read.devices_of(c).iter().flat_map(|i| &self.read.circuit.devices[*i].ways);
                ways.map(|w| (at(w.ends[0]).unwrap(), at(w.ends[1]).unwrap())).collect()
            }
        };
        found.into_iter().map(|(a, b)| pair(&label_of(doc, a), &label_of(doc, b))).collect()
    }

    /// The usual pairs of the labels that have a side; with none marked, of all.
    fn offered(&self, c: DeviceId) -> Pairs {
        let all: Vec<_> = self.doc.connection_points_of(c).map(|(t, _)| (label_of(&self.doc, t), self.doc.point_role(t).is_some())).collect();
        let marked = all.iter().any(|(_, side)| *side);
        let found = usual(all.iter().filter(|(_, side)| *side || !marked).map(|(l, _)| l.as_str()));
        found.into_iter().flat_map(|p| p.fed_at.into_iter().zip(p.feeds)).map(|(a, b)| pair(&a, &b)).collect()
    }

    fn type_of(&self, c: DeviceId) -> &DeviceType {
        &self.doc.devices()[&c].device_type
    }
}

/// Two labels as one pair, the same whichever way round.
fn pair(a: &str, b: &str) -> String {
    if ecad_electrical::locations::natural_key(a) <= ecad_electrical::locations::natural_key(b) { format!("{a}-{b}") } else { format!("{b}-{a}") }
}

/// Pairs given in words, `1-2 13-14`.
fn words(s: &str) -> Pairs {
    s.split_whitespace().map(str::to_string).collect()
}

impl Reading {
    /// Whether it is asked for the `main` poles, or else the contacts, of a device of type `ty`.
    fn answers(self, ty: &DeviceType, main: bool) -> bool {
        let trips = match ty {
            DeviceType::Protection(p) => !matches!(p.kind(), ProtectionKind::Rcd | ProtectionKind::Overload),
            _ => false,
        };
        // Its outputs are fed at one point: they are no poles of their own, and only the simulation has a way to each.
        if main && matches!(ty, DeviceType::Protection(p) if p.kind().by_output()) {
            return self == Tried;
        }
        match self {
            Offered | Sides => trips && main,
            // What protects a wire is found at the load side of such a pole, and never past it.
            Trace => !(trips && main),
            // A contact is what a test pulse goes on through; a breaker's, an RCD's and an overload relay's poles are none.
            Drawn => !(main && matches!(ty, DeviceType::Protection(_))),
            Numbers => matches!(ty, DeviceType::Protection(_) | DeviceType::Switching(_)),
            Check | Tried => true,
        }
    }
}

/// What parts from the right pairs: device, reading, pairs left out, pairs too many.
type Apart = (String, Reading, String, String);

/// Where the readings part from the right pairs of device `c`, called `name`: its main poles `main` and its contacts `aux`.
fn apart(sheet: &Sheet, name: &str, c: DeviceId, main: &str, aux: &str) -> Vec<Apart> {
    let join = |v: Vec<&String>| v.into_iter().cloned().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for r in ALL {
        let asked = |is_main| r.answers(sheet.type_of(c), is_main);
        if !asked(true) && !asked(false) {
            continue;
        }
        let right: Pairs = [(main, true), (aux, false)].into_iter().filter(|(_, m)| asked(*m)).flat_map(|(w, _)| words(w)).collect();
        if right.is_empty() && matches!(r, Offered | Sides) {
            continue;
        }
        let got = sheet.pairs(c, r);
        if got != right {
            out.push((name.to_string(), r, join(right.difference(&got).collect()), join(got.difference(&right).collect())));
        }
    }
    out
}

/// A place of its own for each symbol: 20 to a page.
struct Places(usize);

impl Places {
    fn next(&mut self, c: &mut Client) -> Value {
        if self.0 == 20 {
            self.turn(c, "Schematic");
        }
        let at = json!([40 + 60 * (self.0 % 5), 250 - 50 * (self.0 / 5)]);
        self.0 += 1;
        at
    }

    /// Goes on on a new page.
    fn turn(&mut self, c: &mut Client, page_type: &str) {
        c.exec("newpage", json!({"title": "Next", "type": page_type}));
        self.0 = 0;
    }
}

fn device_of(v: &Value) -> DeviceId {
    DeviceId::parse(v["device"].as_str().unwrap()).unwrap()
}

/// How a made-up device is drawn.
enum Draw {
    /// With this built-in symbol.
    Symbol(&'static str),
    /// The contact its list offers with these numbers.
    Listed(&'static str),
    /// With a copy of this built-in symbol, its points marked so.
    Own(&'static str, &'static [&'static str]),
    /// Its next symbols are on another page, of this type.
    Turn(&'static str),
    /// Its poles marked: fed at, feeds.
    Mark(&'static [&'static str], &'static [&'static str]),
}
use Draw::{Listed, Mark, Own, Symbol, Turn};

struct Made {
    name: &'static str,
    /// The contacts it lists.
    lists: &'static str,
    draw: &'static [Draw],
    main: &'static str,
    aux: &'static str,
}

const fn made(name: &'static str, lists: &'static str, draw: &'static [Draw], main: &'static str, aux: &'static str) -> Made {
    Made { name, lists, draw, main, aux }
}

const MADE: &[Made] = &[
    made("coil with 3 poles and 2 contacts", "", &[Symbol("coil"), Symbol("power3"), Symbol("no"), Symbol("nc")], "1-2 3-4 5-6", "13-14 21-22"),
    made("contactor of 1 pole", "", &[Symbol("coil"), Symbol("power1")], "1-2", ""),
    made("contactor of 2 poles", "", &[Symbol("coil"), Symbol("power2")], "1-2 3-4", ""),
    made("contactor of 4 poles", "", &[Symbol("coil"), Symbol("power4")], "1-2 3-4 5-6 7-8", ""),
    made(
        "contactor on two pages",
        "",
        &[Symbol("coil"), Turn("Schematic"), Symbol("power3"), Turn("Schematic"), Symbol("no")],
        "1-2 3-4 5-6",
        "13-14",
    ),
    made("contact on a Plain page", "", &[Symbol("coil"), Turn("Plain"), Symbol("no")], "", ""),
    made("L1/T1 L2/T2", "L1/T1 P, L2/T2 P", &[Symbol("coil"), Symbol("power2")], "L1-T1 L2-T2", ""),
    made("change-over", "", &[Symbol("coil"), Symbol("co"), Symbol("co")], "", "11-12 11-14 21-22 21-24"),
    made("change-over and a contact", "", &[Symbol("coil"), Symbol("co"), Symbol("no")], "", "11-12 11-14 23-24"),
    made("change-over 15/16/18", "15/16/18 CO", &[Symbol("co")], "", "15-16 15-18"),
    made("change-over 1/2/4", "1/2/4 CO", &[Symbol("co")], "", "1-2 1-4"),
    made("change-over 1/2/3", "1/2/3 CO", &[Symbol("co")], "", "1-2 1-3"),
    made("change-over in letters", "COM/NC/NO CO", &[Symbol("co")], "", "COM-NC COM-NO"),
    made("contact in letters", "A/B NO", &[Symbol("no")], "", "A-B"),
    made("contact 13/15", "13/15 NO", &[Symbol("no")], "", "13-15"),
    made("contact 9/10", "9/10 NO", &[Symbol("no")], "", "9-10"),
    made("contact 113/114", "113/114 NO", &[Symbol("no")], "", "113-114"),
    made("two crossed contacts", "13/24 NO, 23/14 NO", &[Symbol("no"), Listed("23/14")], "", "13-24 14-23"),
    made("breaker of 1 pole, contact", "", &[Symbol("mcb1"), Symbol("no")], "1-2", "13-14"),
    made("breaker of 3 poles, contacts", "", &[Symbol("mcb3"), Symbol("no"), Symbol("nc")], "1-2 3-4 5-6", "13-14 21-22"),
    made("breaker, change-over", "", &[Symbol("mcb1"), Symbol("co")], "1-2", "11-12 11-14"),
    made("breaker, change-over 15/16/18", "15/16/18 CO", &[Symbol("mcb2"), Listed("15/16/18")], "1-2 3-4", "15-16 15-18"),
    made("breaker, contact in letters", "A/B NO", &[Symbol("mcb1"), Symbol("no")], "1-2", "A-B"),
    made("breaker, contact 3/4", "3/4 NO", &[Symbol("mcb1"), Symbol("no")], "1-2", "3-4"),
    made("breaker, contact on another page", "", &[Symbol("mcb2"), Turn("Schematic"), Symbol("no")], "1-2 3-4", "13-14"),
    made("fuse with a contact", "", &[Symbol("fuse"), Symbol("nc")], "1-2", "11-12"),
    made("fuse bank with a contact", "", &[Symbol("fusebank4"), Symbol("no")], "1-L+ 2-L+ 3-L+ 4-L+", "13-14"),
    made("RCD with a contact", "", &[Symbol("rcd4"), Symbol("no")], "1-2 3-4 5-6 N1-N2", "13-14"),
    made("overload with contacts", "95/96 NC, 97/98 NO", &[Symbol("overload3"), Listed("95/96"), Listed("97/98")], "1-2 3-4 5-6", "95-96 97-98"),
    made("isolator with a contact", "", &[Symbol("isolator3"), Symbol("no")], "1-2 3-4 5-6", "13-14"),
    made("lamp with a contact", "", &[Symbol("lamp"), Symbol("no")], "", "13-14"),
    made("button with a lamp", "", &[Symbol("pbno"), Symbol("lamp")], "", "13-14"),
    made("supply with a contact", "", &[Symbol("psu"), Symbol("no")], "", "13-14"),
    made("breaker fed from below", "", &[Symbol("mcb2"), Mark(&["2", "4"], &["1", "3"])], "1-2 3-4", ""),
    made("breaker fed at 1 and 2", "", &[Symbol("mcb2"), Mark(&["1", "2"], &["3", "4"])], "1-3 2-4", ""),
    made("own breaker A B", "", &[Own("mcb1", &["A", "B"])], "A-B", ""),
    made("own breaker A B, marked", "", &[Own("mcb1", &["A", "B"]), Mark(&["A"], &["B"])], "A-B", ""),
    made(
        "own breaker IN OUT, marked",
        "",
        &[Own("mcb2", &["IN1", "OUT1", "IN2", "OUT2"]), Mark(&["IN1", "IN2"], &["OUT1", "OUT2"])],
        "IN1-OUT1 IN2-OUT2",
        "",
    ),
    made(
        "own breaker 1/L1 2/T1, marked",
        "",
        &[Own("mcb2", &["1/L1", "2/T1", "3/L2", "4/T2"]), Mark(&["1/L1", "3/L2"], &["2/T1", "4/T2"])],
        "1/L1-2/T1 3/L2-4/T2",
        "",
    ),
    made("own breaker R S T U V W", "", &[Own("mcb3", &["R", "U", "S", "V", "T", "W"])], "R-U S-V T-W", ""),
    made(
        "own breaker R S T U V W, marked",
        "",
        &[Own("mcb3", &["R", "U", "S", "V", "T", "W"]), Mark(&["R", "S", "T"], &["U", "V", "W"])],
        "R-U S-V T-W",
        "",
    ),
    made("own breaker 1 2 N N", "", &[Own("mcb2", &["1", "2", "N", "N"])], "1-2 N-N", ""),
    made("own isolator 1/L1 2/T1", "", &[Own("isolator3", &["1/L1", "2/T1", "3/L2", "4/T2", "5/L3", "6/T3"])], "1/L1-2/T1 3/L2-4/T2 5/L3-6/T3", ""),
    made("own contact A B", "", &[Own("no", &["A", "B"])], "", "A-B"),
    made("own contact 13 14", "", &[Own("no", &["13", "14"])], "", "13-14"),
    made("own change-over 11 12 14", "", &[Own("co", &["11", "12", "14"])], "", "11-12 11-14"),
    made("own poles 1 to 6", "", &[Own("power3", &["1", "2", "3", "4", "5", "6"])], "1-2 3-4 5-6", ""),
    made("own isolator 1 to 6", "", &[Own("isolator3", &["1", "2", "3", "4", "5", "6"])], "1-2 3-4 5-6", ""),
    made("own coil with a contact", "", &[Own("coil", &["A1", "A2", "13", "14"])], "", "13-14"),
];

impl Made {
    /// Draws it with symbol number `n` of the project's own, when it has one: the device.
    fn draw(&self, c: &mut Client, places: &mut Places, n: usize) -> DeviceId {
        let mut device: Option<DeviceId> = None;
        for step in self.draw {
            let (what, value) = match step {
                Symbol(key) => ("symbol", (*key).to_string()),
                Listed(pin) => ("pin", (*pin).to_string()),
                Own(like, labels) => ("symbol", own_symbol(c, places, n, like, labels)),
                Turn(page_type) => {
                    places.turn(c, page_type);
                    continue;
                }
                Mark(fed_at, feeds) => {
                    c.exec("poles", json!({"device": device.unwrap().hex(), "fed_at": fed_at, "feeds": feeds}));
                    continue;
                }
            };
            let mut p = json!({"at": places.next(c), what: value});
            match device {
                Some(d) => p["device"] = json!(d.hex()),
                None if !self.lists.is_empty() => p["contacts"] = json!(self.lists),
                None => {}
            }
            device = Some(device_of(&c.exec("place", p)));
        }
        if self.draw.iter().any(|d| matches!(d, Turn(_))) {
            places.turn(c, "Schematic");
        }
        device.unwrap()
    }
}

/// Symbol number `n` of the project's own, made from the built-in one `like` with points marked `labels`: its key.
fn own_symbol(c: &mut Client, places: &mut Places, n: usize, like: &str, labels: &[&str]) -> String {
    let key = format!("own{n}");
    let at = places.next(c);
    c.exec("place", json!({"symbol": like, "at": at}));
    let doc = c.doc();
    let from = doc.definitions().iter().find(|(_, d)| of_definition(d).is_some_and(|s| s.key.to_string() == like)).map(|(id, _)| *id).unwrap();
    // Marked anew, a point keeps its key, and with it what the built-in symbol says of it; one more point has a key of its own.
    let keys: Vec<String> = doc.definitions()[&from].connection_points.iter().map(|p| p.key.to_string()).collect();
    let key_of = |i: usize| keys.get(i).cloned().unwrap_or_else(|| format!("more{i}"));
    let point = |(i, l): (usize, &&str)| json!({"key": key_of(i), "label": l, "at": [10 * (i / 2), if i % 2 == 0 { 10 } else { -10 }]});
    let points: Vec<Value> = labels.iter().enumerate().map(point).collect();
    c.exec(
        "symbolnew",
        json!({"from": from.hex(), "name": key, "key": key, "points": points, "defaults": {"prefix": "Q"},
            "slots": [{"text": "tag", "at": [-6, 0], "h": "right", "v": "middle"}],
            "graphics": [{"kind": "line", "a": [0, 10], "b": [0, -10]}]}),
    );
    key
}

/// Differences that are known, all for one reason.
struct Known {
    devices: &'static [&'static str],
    readings: &'static [Reading],
    /// The pairs it leaves out, and those it has that are none.
    left_out: &'static str,
    added: &'static str,
    why: &'static str,
}

const fn known(
    devices: &'static [&'static str], readings: &'static [Reading], left_out: &'static str, added: &'static str, why: &'static str,
) -> Known {
    Known { devices, readings, left_out, added, why }
}

impl Known {
    /// Each of them, with its reason.
    fn each(&self) -> Vec<(Apart, &'static str)> {
        let of = |d: &str, r: Reading| ((d.to_string(), r, self.left_out.to_string(), self.added.to_string()), self.why);
        self.devices.iter().flat_map(|d| self.readings.iter().map(move |r| of(d, *r))).collect()
    }
}

/// The differences found are those that are known, and no other.
fn hold(found: Vec<Apart>, known: &[Known]) {
    let known: BTreeMap<Apart, &str> = known.iter().flat_map(Known::each).collect();
    let new: Vec<&Apart> = found.iter().filter(|x| !known.contains_key(x)).collect();
    let gone: Vec<_> = known.iter().filter(|(x, _)| !found.contains(x)).collect();
    assert!(new.is_empty() && gone.is_empty(), "device, reading, left out, added\nnew: {new:#?}\ngone: {gone:#?}");
}

const NO_DRAWN_CONTACT: &str = "Meant for a test pulse: the symbol has poles and no contact block, and a pulse does not go through a main switch.";
const NUMBERED_OUTPUTS: &str = "Wrong, and seen nowhere yet: the numbers of a fuse bank's outputs read as contacts from one output to the next.";
const ELECTRONIC: &str =
    "Meant: an electronic output, which only the simulation switches. It is no contact that a wire's protection is traced through.";
const NOT_FOLLOWED: &str = "Wrong: a real contact of a built-in symbol, tried in the simulation, that the trace ends at and no check looks at.";
const NOT_NUMBERED_SO: &str = "Wrong: the symbol draws the contact, and its numbers are no pair by IEC 60947, so the trace ends there.";

#[test]
fn the_built_in_symbols() {
    let mut c = writer(0x70_0001);
    let mut places = Places(0);
    let mut drawn = Vec::new();
    for s in STARTERS.iter().filter(|s| !s.key.is_continuation()) {
        let at = places.next(&mut c);
        drawn.push((s.key.to_string(), device_of(&c.exec("place", json!({"symbol": s.key.to_string(), "at": at})))));
    }
    let sheet = Sheet::of(c.doc());
    let found = drawn.iter().flat_map(|(name, d)| apart_from_tried(&sheet, name, *d)).collect();
    hold(
        found,
        &[
            known(&["isolator3"], &[Drawn], "1-2 3-4 5-6", "", NO_DRAWN_CONTACT),
            known(&["ecp2"], &[Numbers], "", "1-2", NUMBERED_OUTPUTS),
            known(&["ecp4", "fusebank4"], &[Numbers], "", "1-2 3-4", NUMBERED_OUTPUTS),
            known(&["fusebank6"], &[Numbers], "", "1-2 3-4 5-6", NUMBERED_OUTPUTS),
            known(&["ecp8", "fusebank8", "fusebank10"], &[Numbers], "", "1-2 3-4 5-6 7-8", NUMBERED_OUTPUTS),
            known(&["fusebank12"], &[Numbers], "", "1-2 11-12 3-4 5-6 7-8", NUMBERED_OUTPUTS),
            known(&["prox3", "photo3"], &[Trace, Check, Drawn], "1-4", "", ELECTRONIC),
            known(&["safetyhead"], &[Numbers, Trace, Check, Drawn], "A1-Y32", "", ELECTRONIC),
            known(&["safetyrelay"], &[Numbers], "A1-Y32", "", ELECTRONIC),
            known(&["safetyrelay"], &[Trace, Check, Drawn], "13-14 23-24 33-34 41-42 A1-Y32", "", NOT_FOLLOWED),
            known(&["psuok1", "psuok3"], &[Trace, Check, Drawn], "13-14", "", NOT_FOLLOWED),
        ],
    );
}

/// Where the readings part from what the simulation has, which goes by what each built-in symbol says of its device.
fn apart_from_tried(sheet: &Sheet, name: &str, c: DeviceId) -> Vec<Apart> {
    // Terminals, plugs and PLC channels have rules of their own.
    if matches!(sheet.type_of(c), DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::PlcSlot(_)) {
        return Vec::new();
    }
    let all: Vec<String> = sheet.pairs(c, Tried).into_iter().collect();
    // What a protective device has besides its drawn contacts are its poles.
    let contacts = sheet.pairs(c, Drawn);
    let trips = matches!(sheet.type_of(c), DeviceType::Protection(_));
    let (main, aux): (Vec<String>, Vec<String>) = all.into_iter().partition(|p| trips && !contacts.contains(p));
    apart(sheet, name, c, &main.join(" "), &aux.join(" "))
}

#[test]
fn the_devices_of_the_demo() {
    let (_folder, mut mcp) = crate::common::on_the_demo();
    let sheet = Sheet::of(mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone())).unwrap().unwrap());
    let found = sheet.doc.devices().keys().flat_map(|d| apart_from_tried(&sheet, &tag_words(&sheet.doc, *d), *d)).collect();
    hold(found, &[known(&["-Q01"], &[Drawn], "1-2 3-4 5-6", "", NO_DRAWN_CONTACT), known(&["-B01"], &[Trace, Check, Drawn], "1-4", "", ELECTRONIC)]);
}

#[test]
fn made_up_devices() {
    let mut c = writer(0x70_0002);
    let mut places = Places(0);
    let drawn: Vec<(&Made, DeviceId)> = MADE.iter().enumerate().map(|(n, m)| (m, m.draw(&mut c, &mut places, n))).collect();
    let sheet = Sheet::of(c.doc());
    let found = drawn.into_iter().flat_map(|(m, d)| apart(&sheet, m.name, d, m.main, m.aux)).collect();
    hold(found, KNOWN_OF_MADE);
}

const OWN_MARKS: &str = "Wrong: its poles are marked, and the check pairs numbers alone, so a wire round it or a pole left open has no row.";
const UNMARKED: &str = "Meant: nothing says which its poles are. A row in Checks says so and asks.";
const OWN_LETTERS: &str =
    "Wrong: a copy of a built-in symbol with marks of its own. The symbol still says which points are a pair, and only the simulation asks it.";
const OWN_COPY: &str = "Wrong: a copy of a built-in symbol with the same points is no built-in symbol, and what it draws is not asked.";

const KNOWN_OF_MADE: &[Known] = &[
    known(&["isolator with a contact", "own isolator 1 to 6"], &[Drawn], "1-2 3-4 5-6", "", NO_DRAWN_CONTACT),
    known(&["fuse bank with a contact"], &[Numbers], "", "1-2 3-4", NUMBERED_OUTPUTS),
    known(&["fuse bank with a contact"], &[Tried], "13-14", "", "Meant and said: which output works the contact is not stored."),
    known(&["lamp with a contact"], &[Tried], "13-14", "", "Meant and said: nothing says what moves a contact of a lamp."),
    known(
        &["contact on a Plain page"],
        &[Numbers, Trace, Check],
        "",
        "13-14",
        "Meant to be on no list; the trace and the check still read it by its numbers.",
    ),
    known(&["change-over 1/2/3"], &[Numbers, Trace], "1-3", "", NOT_NUMBERED_SO),
    known(&["change-over in letters"], &[Numbers, Trace], "COM-NC COM-NO", "", NOT_NUMBERED_SO),
    known(&["contact in letters", "breaker, contact in letters"], &[Numbers, Trace], "A-B", "", NOT_NUMBERED_SO),
    known(&["contact 13/15"], &[Numbers, Trace], "13-15", "", NOT_NUMBERED_SO),
    known(&["contact 9/10"], &[Numbers, Trace], "9-10", "", NOT_NUMBERED_SO),
    known(&["contact 113/114"], &[Numbers, Trace], "113-114", "", NOT_NUMBERED_SO),
    known(&["two crossed contacts"], &[Numbers, Trace], "13-24 14-23", "13-14 23-24", "Wrong: the numbers pair one contact with the other."),
    known(&["breaker fed at 1 and 2"], &[Offered], "1-3 2-4", "1-2 3-4", "Meant: a proposal, made before its poles are marked."),
    known(&["breaker fed at 1 and 2"], &[Numbers, Check], "1-3 2-4", "1-2 3-4", "Wrong: its poles are marked otherwise than its numbers pair."),
    known(&["own breaker A B"], &[Sides, Numbers, Check, Tried], "A-B", "", UNMARKED),
    known(&["own breaker R S T U V W"], &[Sides, Numbers, Check, Tried], "R-U S-V T-W", "", UNMARKED),
    known(
        &["own breaker 1 2 N N"],
        &[Offered, Sides, Numbers, Check, Tried],
        "N-N",
        "",
        "Wrong: a neutral marked N on both sides is left out, and with 1 and 2 told nothing asks for it.",
    ),
    known(&["own breaker A B, marked"], &[Numbers, Check], "A-B", "", OWN_MARKS),
    known(&["own breaker IN OUT, marked"], &[Numbers, Check], "IN1-OUT1 IN2-OUT2", "", OWN_MARKS),
    known(&["own breaker 1/L1 2/T1, marked"], &[Numbers, Check], "1/L1-2/T1 3/L2-4/T2", "", OWN_MARKS),
    known(&["own breaker R S T U V W, marked"], &[Numbers, Check], "R-U S-V T-W", "", OWN_MARKS),
    known(
        &["own breaker R S T U V W", "own breaker R S T U V W, marked"],
        &[Offered],
        "R-U S-V T-W",
        "R-S T-U V-W",
        "Wrong: the row in Checks proposes one phase as fed and the next as its load. A person who says yes marks them so.",
    ),
    known(&["own isolator 1/L1 2/T1"], &[Numbers, Trace, Check, Drawn], "1/L1-2/T1 3/L2-4/T2 5/L3-6/T3", "", OWN_LETTERS),
    known(&["own contact A B"], &[Numbers, Trace, Check], "A-B", "", OWN_LETTERS),
    known(&["own change-over 11 12 14"], &[Check], "11-14", "", OWN_COPY),
    known(&["own change-over 11 12 14"], &[Drawn], "11-12 11-14", "", OWN_COPY),
    known(&["own poles 1 to 6"], &[Trace, Check, Drawn], "1-2 3-4 5-6", "", OWN_COPY),
    known(
        &["own coil with a contact"],
        &[Trace, Check, Drawn, Tried],
        "13-14",
        "",
        "Meant for the simulation, which asks. Wrong for the trace: nothing says that it ends there.",
    ),
];

// ---------------------------------------------------------------- what a person sees of it

/// The first page of a project, on which things are placed and wired by where they are.
struct Page {
    c: Client,
}

impl Page {
    fn new(seed: u64) -> Page {
        Page { c: writer(seed) }
    }

    fn place(&mut self, symbol: &str, at: [i32; 2], more: Value) -> DeviceId {
        let mut p = json!({"symbol": symbol, "at": at});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        device_of(&self.c.exec("place", p))
    }

    fn wire(&mut self, from: [i32; 2], to: [i32; 2], potential: Option<&str>) {
        let mut p = json!({"points": [from, to], "join": false});
        if let Some(name) = potential {
            p["potential"] = json!(name);
        }
        self.c.exec("wire", p);
    }

    /// Breaker `tag` of 2 A at the top of column `x`, fed with 24 V, and a lamp of 1.5 A at the bottom.
    fn fed_lamp(&mut self, x: i32, tag: &str) {
        let q = self.place("mcb1", [x, 250], json!({"tag": tag}));
        self.c.exec("setprop", json!({"device": q.hex(), "key": "rating", "value": "C2"}));
        let h = self.place("lamp", [x, 100], json!({}));
        self.c.exec("setprop", json!({"device": h.hex(), "key": "rating.current", "value": "1.5 A"}));
        self.wire([x, 270], [x, 255], Some("24V"));
        self.wire([x, 95], [x, 80], Some("0V"));
    }

    /// What the loads of breaker `tag` draw.
    fn drawn_from(&mut self, tag: &str) -> f64 {
        self.c.exec("power", json!({"source": tag}))["sources"][0]["current_drawn"].as_f64().unwrap()
    }

    /// The rows of the check `kind`.
    fn rows(&mut self, kind: &str) -> usize {
        self.c.exec("checks", json!({"kinds": [kind]}))["checks"].as_array().unwrap().len()
    }
}

/// A breaker, a contact and a lamp in one line: where the trace does not follow the contact, the lamp draws nothing from the
/// breaker.
#[test]
fn a_lamp_behind_a_contact_the_trace_ends_at_draws_nothing() {
    for (symbol, contacts, points, counted) in [
        ("no", None, ["13", "14"], true),
        ("power3", None, ["1", "2"], true),
        ("no", Some("113/114 NO"), ["113", "114"], false),
        ("no", Some("A/B NO"), ["A", "B"], false),
        ("safetyrelay", None, ["13", "14"], false),
        ("psuok1", None, ["13", "14"], false),
        ("own1", None, ["1", "2"], false),
    ] {
        let mut page = Page::new(0x70_0003);
        if symbol == "own1" {
            own_symbol(&mut page.c, &mut Places(0), 1, "power3", &["1", "2", "3", "4", "5", "6"]);
        }
        page.fed_lamp(300, "Q01");
        let k = page.place(symbol, [300, 180], contacts.map_or(json!({}), |list| json!({"contacts": list})));
        let doc = page.c.doc();
        let at = points.map(|label| {
            let (t, _) = doc.connection_points_of(k).find(|(t, _)| label_of(&doc, *t) == label).unwrap();
            let p = connection_point_position(&doc, doc.page_order()[0], t).unwrap();
            [p.x as i32, p.y as i32]
        });
        page.wire([300, 245], at[0], None);
        page.wire(at[1], [300, 105], None);
        let amps = page.drawn_from("-Q01");
        assert_eq!(amps, if counted { 1.5 } else { 0.0 }, "{symbol} {contacts:?}");
    }
}

/// Two contact blocks marked alike, `1/2 NC, 1/2 NC`, as those of an emergency stop: the symbols tell the two apart and the
/// numbers do not.
#[test]
fn two_blocks_marked_alike() {
    let lists = json!({"contacts": "1/2 NC, 1/2 NC"});
    let mut bypassed = Vec::new();
    for seed in 0x70_0010..0x70_0015 {
        // Each block in the line of a breaker of its own.
        let mut page = Page::new(seed);
        page.fed_lamp(100, "Q01");
        page.fed_lamp(160, "Q02");
        let s = page.place("pbnc", [100, 180], lists.clone());
        page.place("nc", [160, 180], json!({"device": s.hex()}));
        for x in [100, 160] {
            page.wire([x, 245], [x, 185], None);
            page.wire([x, 175], [x, 105], None);
        }
        let sheet = Sheet::of(page.c.doc());
        let points: Vec<_> = sheet.doc.connection_points_of(s).map(|(t, _)| t).collect();
        assert_eq!(dev::contacts_drawn(&sheet.doc, s).len(), 2, "two contacts are drawn");
        assert_eq!(sheet.read.devices_of(s).iter().map(|i| sheet.read.circuit.devices[*i].ways.len()).sum::<usize>(), 2, "and tried");
        assert_eq!(dev::poles_checked(&sheet.doc, s).iter().map(|(a, _)| a).collect::<BTreeSet<_>>().len(), 1, "the check has one of them");
        assert!(points.iter().all(|t| dev::followed_from(&sheet.doc, *t).len() == 2), "the trace goes on into both");
        // So each breaker has the lamps of both, 3 A for its 2 A, and is told to be too small.
        assert_eq!((page.drawn_from("-Q01"), page.drawn_from("-Q02"), page.rows("power-over")), (3.0, 3.0, 2));

        // Both in one line: the check may take 1 of one block and 2 of the other for a contact, and they are joined.
        let mut page = Page::new(seed);
        page.fed_lamp(100, "Q01");
        let s = page.place("pbnc", [100, 200], lists.clone());
        page.place("nc", [100, 150], json!({"device": s.hex()}));
        for (from, to) in [(245, 205), (195, 155), (145, 105)] {
            page.wire([100, from], [100, to], None);
        }
        bypassed.push(page.rows("contact-bypassed") > 0);
    }
    assert!(bypassed.contains(&true) && bypassed.contains(&false), "it goes by which point has the lower id: {bypassed:?}");
}
