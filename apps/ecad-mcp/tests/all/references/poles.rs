//! One device put to everything that asks which of its points make a pole or a contact: the answer is one, and it is right.
//!
//! | Reading | What it is for |
//! | --- | --- |
//! | `told` ([`Poles`]) | The one answer, which each of the others asks |
//! | `trace` ([`dev::followed_from`]) | What protects a wire, what a source feeds |
//! | `check` ([`dev::poles_checked`]) | A contact bypassed, a supply that goes nowhere |
//! | `pulse` ([`dev::contacts_followed`]) | How a test pulse goes on |
//! | `tried` ([`read`]) | The simulation |
//!
//! They do not all ask for every pole ([`Reading::asks`]). Each is held to the pairs an electrician would name.

use std::collections::BTreeSet;

use ecad_electrical::checks::dev;
use ecad_electrical::devices::merge::label_of;
use ecad_electrical::devices::poles::{Poles, Use};
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::symbols::catalogue::{STARTERS, of_definition};
use ecad_model::connectivity::derive::connection_point_position;
use ecad_model::document::sheet::page_checks;
use ecad_model::objects::devices::ProtectionKind;
use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document};
use ecad_simulation::model::Unknown;
use ecad_simulation::read::{Read, read};
use serde_json::{Value, json};

use crate::common::writer;
use crate::mcp_contracts::Client;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Reading {
    Told,
    Trace,
    Check,
    Pulse,
    Tried,
}
use Reading::{Check, Pulse, Told, Trace, Tried};

const ALL: [Reading; 5] = [Told, Trace, Check, Pulse, Tried];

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
        let ends = |x: Vec<ConnectionPointId>| x.iter().skip(1).map(|b| (x[0], *b)).collect::<Vec<_>>();
        let found: Vec<(ConnectionPointId, ConnectionPointId)> = match reading {
            Told => return [Use::Main, Use::Contact, Use::Electronic].into_iter().flat_map(|used| self.told(c, used)).collect(),
            Trace => points.iter().flat_map(|a| dev::followed_from(doc, *a).into_iter().map(|b| (*a, b)).collect::<Vec<_>>()).collect(),
            Check => dev::poles_checked(doc, c).into_iter().flat_map(|(a, to)| to.into_iter().map(move |b| (a, b))).collect(),
            Pulse => dev::contacts_followed(doc, c).into_iter().flat_map(ends).collect(),
            Tried => {
                let at = |p| points.iter().copied().find(|t| self.read.point_of(*t) == Some(p));
                let ways = self.read.devices_of(c).iter().flat_map(|i| &self.read.circuit.devices[*i].ways);
                ways.map(|w| (at(w.ends[0]).unwrap(), at(w.ends[1]).unwrap())).collect()
            }
        };
        found.into_iter().map(|(a, b)| pair(&label_of(doc, a), &label_of(doc, b))).collect()
    }

    /// The pairs of device `c` for `used`.
    fn told(&self, c: DeviceId, used: Use) -> Pairs {
        let words = |a, b| pair(&label_of(&self.doc, a), &label_of(&self.doc, b));
        let poles = Poles::of(&self.doc, c);
        poles.iter().filter(|p| p.used == used).flat_map(|p| p.others.iter().map(|b| words(p.a, *b)).collect::<Vec<_>>()).collect()
    }

    /// The pairs that `reading` leaves out: those drawn on a page whose type has checks off, and those the simulation says it does not
    /// know.
    fn left_out(&self, c: DeviceId, reading: Reading) -> Pairs {
        if !matches!(reading, Pulse | Tried) {
            return Pairs::new();
        }
        let says = reading == Tried
            && self
                .read
                .devices_of(c)
                .iter()
                .any(|i| self.read.circuit.devices[*i].unknown.iter().any(|u| matches!(u, Unknown::Contact | Unknown::Misfit)));
        let poles = Poles::of(&self.doc, c);
        let is_off = |rep| !page_checks(&self.doc, self.doc.representations()[&rep].page);
        let words = |a, b| pair(&label_of(&self.doc, a), &label_of(&self.doc, b));
        let out = poles.iter().filter(|p| says || p.drawn_by.is_some_and(is_off));
        out.flat_map(|p| p.others.iter().map(|b| words(p.a, *b)).collect::<Vec<_>>()).collect()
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
    /// Whether it asks for what a device of type `ty` has for `used`.
    fn asks(self, ty: &DeviceType, used: Use) -> bool {
        let protects = matches!(ty, DeviceType::Protection(_));
        let trips = matches!(ty, DeviceType::Protection(p) if !matches!(p.kind(), ProtectionKind::Rcd | ProtectionKind::Overload));
        match (self, used) {
            (Told | Tried, _) => true,
            // An output that electronics switch is no contact that anything is traced through.
            (Trace | Check | Pulse, Use::Electronic) => false,
            // What protects a wire is found at the load side of such a pole, and never past it.
            (Trace, Use::Main) => !trips,
            // A breaker's, an RCD's and an overload relay's poles are no contacts that a test pulse goes on through.
            (Pulse, Use::Main) => !protects,
            (Trace | Check | Pulse, _) => true,
        }
    }
}

/// What parts from the right pairs: device, reading, pairs left out, pairs too many.
type Apart = (String, Reading, String, String);

/// Where the readings part from the right pairs of device `c`, called `name`.
fn apart(sheet: &Sheet, name: &str, c: DeviceId, right: &[(Use, Pairs)]) -> Vec<Apart> {
    let join = |v: Vec<&String>| v.into_iter().cloned().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for r in ALL {
        let ty = sheet.type_of(c);
        let mut right: Pairs = right.iter().filter(|(used, _)| r.asks(ty, *used)).flat_map(|(_, pairs)| pairs.clone()).collect();
        let mut got = sheet.pairs(c, r);
        let left_out = sheet.left_out(c, r);
        right.retain(|p| got.contains(p) || !left_out.contains(p));
        if r == Tried {
            // What its stored type alone says: one feed for each output of a fuse bank, and the output of a fed sensor.
            if matches!(ty, DeviceType::Sensor(_)) || matches!(ty, DeviceType::Protection(p) if p.kind().by_output()) {
                got.retain(|p| right.contains(p));
            }
        }
        if got != right {
            out.push((name.to_string(), r, join(right.difference(&got).collect()), join(got.difference(&right).collect())));
        }
    }
    out
}

/// That every reading of each of `devices` is the one answer.
fn all_agree(sheet: &Sheet, devices: impl IntoIterator<Item = (String, DeviceId)>) {
    let uses = [Use::Main, Use::Contact, Use::Electronic];
    // Terminals, plugs and PLC channels have rules of their own.
    let is_other = |c| matches!(sheet.type_of(c), DeviceType::TerminalStrip(_) | DeviceType::Connector(_) | DeviceType::PlcSlot(_));
    let devices = devices.into_iter().filter(|(_, c)| !is_other(*c));
    let found = devices.flat_map(|(name, c)| apart(sheet, &name, c, &uses.map(|used| (used, sheet.told(c, used))))).collect::<Vec<_>>();
    assert!(found.is_empty(), "device, reading, left out, added\n{found:#?}");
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
    /// What its electronics switch.
    electronic: &'static str,
}

const fn made(name: &'static str, lists: &'static str, draw: &'static [Draw], main: &'static str, aux: &'static str) -> Made {
    Made { name, lists, draw, main, aux, electronic: "" }
}

const SAFETY_RELAY: &[&str] = &["A1", "A2", "S11", "S21", "S12", "S22", "S34", "Y32", "13", "14", "23", "24", "33", "34", "41", "42"];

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
    made("contact on a Plain page", "", &[Symbol("coil"), Turn("Plain"), Symbol("no")], "", "13-14"),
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
    made("fuse bank with a contact", "", &[Symbol("fusebank4"), Symbol("no")], "", "13-14"),
    made("RCD with a contact", "", &[Symbol("rcd4"), Symbol("no")], "1-2 3-4 5-6 N1-N2", "13-14"),
    made("overload with contacts", "95/96 NC, 97/98 NO", &[Symbol("overload3"), Listed("95/96"), Listed("97/98")], "1-2 3-4 5-6", "95-96 97-98"),
    made("isolator with a contact", "", &[Symbol("isolator3"), Symbol("no")], "1-2 3-4 5-6", "13-14"),
    made("lamp with a contact", "", &[Symbol("lamp"), Symbol("no")], "", "13-14"),
    made("button with a lamp", "", &[Symbol("pbno"), Symbol("lamp")], "", "13-14"),
    made("supply with a contact", "", &[Symbol("psu"), Symbol("no")], "", "13-14"),
    made("breaker fed from below", "", &[Symbol("mcb2"), Mark(&["2", "4"], &["1", "3"])], "1-2 3-4", ""),
    made("breaker fed at 1 and 2", "", &[Symbol("mcb2"), Mark(&["1", "2"], &["3", "4"])], "1-3 2-4", ""),
    // Nothing says which its poles are: a row in Checks says so and asks.
    made("own breaker A B", "", &[Own("mcb1", &["A", "B"])], "", ""),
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
    made("own breaker R S T U V W", "", &[Own("mcb3", &["R", "U", "S", "V", "T", "W"])], "", ""),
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
    made("own coil with a change-over", "", &[Own("coil", &["A1", "A2", "11", "12", "14"])], "", "11-12 11-14"),
    // A small plug-in relay: its coil is at 13 and 14.
    made("own coil at 13 and 14", "", &[Own("coil", &["13", "14", "9", "5"])], "", ""),
    Made { electronic: "A1-Y32", ..made("safety relay", "", &[Symbol("safetyrelay")], "", "13-14 23-24 33-34 41-42") },
    Made { electronic: "A1-Y32", ..made("own safety relay", "", &[Own("safetyrelay", SAFETY_RELAY)], "", "13-14 23-24 33-34 41-42") },
    made("supply with DC OK", "", &[Symbol("psuok1")], "", "13-14"),
    made("own supply with DC OK", "", &[Own("psu", &["L", "N", "PE", "+", "-", "13", "14"])], "", "13-14"),
    made("own box with numbers", "", &[Own("heater", &["1", "2", "13", "14"])], "", ""),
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

#[test]
fn the_built_in_symbols() {
    let mut c = writer(0x70_0001);
    let mut places = Places(0);
    let mut drawn = Vec::new();
    for s in STARTERS.iter().filter(|s| s.goes_on_a_page() && !s.key.is_continuation()) {
        let at = places.next(&mut c);
        drawn.push((s.key.to_string(), device_of(&c.exec("place", json!({"symbol": s.key.to_string(), "at": at})))));
    }
    let sheet = Sheet::of(c.doc());
    all_agree(&sheet, drawn);
}

#[test]
fn the_devices_of_the_demo() {
    let (_folder, mut mcp) = crate::common::on_the_demo();
    let sheet = Sheet::of(mcp.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone())).unwrap().unwrap());
    all_agree(&sheet, sheet.doc.devices().keys().map(|d| (tag_words(&sheet.doc, *d), *d)));
}

#[test]
fn made_up_devices() {
    let mut c = writer(0x70_0002);
    let mut places = Places(0);
    let drawn: Vec<(&Made, DeviceId)> = MADE.iter().enumerate().map(|(n, m)| (m, m.draw(&mut c, &mut places, n))).collect();
    let sheet = Sheet::of(c.doc());
    let right = |m: &Made| [(Use::Main, words(m.main)), (Use::Contact, words(m.aux)), (Use::Electronic, words(m.electronic))];
    let found: Vec<Apart> = drawn.iter().flat_map(|(m, d)| apart(&sheet, m.name, *d, &right(m))).collect();
    assert!(found.is_empty(), "device, reading, left out, added\n{found:#?}");
    for (m, d) in drawn {
        for (used, pairs) in right(m) {
            assert_eq!(sheet.told(d, used), pairs, "{}: {used:?}", m.name);
        }
    }
}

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

/// A breaker, a contact and a lamp in one line: the lamp draws its current from the breaker, whatever has the contact.
#[test]
fn a_lamp_behind_a_contact_draws_from_the_breaker() {
    for (symbol, contacts, points) in [
        ("no", None, ["13", "14"]),
        ("power3", None, ["1", "2"]),
        ("no", Some("113/114 NO"), ["113", "114"]),
        ("no", Some("A/B NO"), ["A", "B"]),
        ("safetyrelay", None, ["13", "14"]),
        ("psuok1", None, ["13", "14"]),
        ("own1", None, ["1", "2"]),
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
        assert_eq!(amps, 1.5, "{symbol} {contacts:?}");
    }
}

/// Two contact blocks marked alike, `1/2 NC, 1/2 NC`, as those of an emergency stop: every reading tells the two apart by their
/// symbols, as the numbers do not.
#[test]
fn two_blocks_marked_alike() {
    let lists = json!({"contacts": "1/2 NC, 1/2 NC"});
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
        let blocks: BTreeSet<Vec<ConnectionPointId>> = dev::contacts_followed(&sheet.doc, s).into_iter().collect();
        assert_eq!(blocks.len(), 2, "two contacts are followed");
        assert_eq!(sheet.read.devices_of(s).iter().map(|i| sheet.read.circuit.devices[*i].ways.len()).sum::<usize>(), 2, "and tried");
        let checked = dev::poles_checked(&sheet.doc, s).into_iter().map(|(a, to)| [vec![a], to].concat()).collect::<BTreeSet<_>>();
        assert_eq!(checked, blocks, "the check has both");
        for ends in &blocks {
            for (from, to) in [(ends[0], ends[1]), (ends[1], ends[0])] {
                assert_eq!(dev::followed_from(&sheet.doc, from), [to], "the trace goes on in the same block");
            }
        }
        // Each breaker has its own lamp, 1.5 A for its 2 A.
        assert_eq!((page.drawn_from("-Q01"), page.drawn_from("-Q02"), page.rows("power-over")), (1.5, 1.5, 0));

        // Both in one line, where 2 of the first is joined to 1 of the second: neither is bypassed.
        let mut page = Page::new(seed);
        page.fed_lamp(100, "Q01");
        let s = page.place("pbnc", [100, 200], lists.clone());
        page.place("nc", [100, 150], json!({"device": s.hex()}));
        for (from, to) in [(245, 205), (195, 155), (145, 105)] {
            page.wire([100, from], [100, to], None);
        }
        assert_eq!((page.rows("contact-bypassed"), page.drawn_from("-Q01")), (0, 1.5));
        // A wire round the second is still told.
        page.c.exec("wire", json!({"points": [[100, 170], [130, 170], [130, 120], [100, 120]], "join": true}));
        assert_eq!(page.rows("contact-bypassed"), 1);
    }
}

/// The contact 13/14 of a symbol of your own is one while its relay's coil is drawn: with the coil erased, and back again, the load
/// behind it goes from the breaker and comes back.
#[test]
fn a_coil_erased_tells_no_contact() {
    let mut page = Page::new(0x70_0020);
    own_symbol(&mut page.c, &mut Places(0), 1, "heater", &["13", "14"]);
    page.fed_lamp(300, "Q01");
    let handles = |page: &mut Page| -> BTreeSet<String> {
        let r = page.c.exec("entities", json!({}));
        r["entities"].as_array().unwrap().iter().filter_map(|e| e["handle"].as_str().map(str::to_string)).collect()
    };
    let before = handles(&mut page);
    let k = page.place("coil", [200, 180], json!({}));
    let coil: BTreeSet<String> = &handles(&mut page) - &before;
    page.place("own1", [300, 180], json!({"device": k.hex()}));
    page.wire([300, 245], [300, 190], None);
    page.wire([300, 170], [300, 105], None);
    let feeds = |page: &mut Page| {
        let doc = page.c.doc();
        let (t, _) = doc.connection_points_of(k).find(|(t, _)| label_of(&doc, *t) == "14").unwrap();
        let (w, _) = doc.ends_at(t)[0];
        page.c.exec("ratings", json!({"wire": w.hex()}))["ratings"][0]["device"]["tag"].as_str().map(str::to_string)
    };
    assert_eq!((page.drawn_from("-Q01"), feeds(&mut page)), (1.5, Some("-Q01".into())));
    page.c.exec("erase", json!({"handles": coil}));
    assert_eq!((page.drawn_from("-Q01"), feeds(&mut page)), (0.0, None));
    page.c.exec("undo", json!({}));
    assert_eq!((page.drawn_from("-Q01"), feeds(&mut page)), (1.5, Some("-Q01".into())));
}
