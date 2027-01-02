//! Contract tests for nets kept incrementally and the numbering
//! pass. Table-driven where a table states the rule.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring::{self, Scheme};
use ecad_model::objects::aid::ContinuationName;
use ecad_model::{
    Aid, AidId, Author, ConnectionPoint, ConnectionPointDef, ConnectionPointId, Connectivity, Definition, DefinitionId, Device, DeviceId, Document,
    IdAllocator, Ledger, Op, Page, PageId, Wire, WireId,
};

/// The op turning the numbering property `key` on in a project that has never set it.
fn on(key: &str) -> Op {
    Op::SetProperty {
        object: ecad_model::ObjectRef::Project,
        key: key.into(),
        before: None,
        after: Some(ecad_model::naming::words::flag_word(true).to_string()),
    }
}

/// A small project driven through the ledger, with the numbering pass as ECAD commits run it.
struct P {
    ledger: Ledger,
    ids: IdAllocator,
}

impl P {
    /// A project numbering its wires as they are drawn: the pass's rules below are written for it.
    fn new() -> Self {
        let mut p = P::new_project();
        p.commit(vec![on(wiring::NUMBER_AUTO_KEY)]);
        p
    }

    /// A project as new projects start: automatic numbering off.
    fn new_project() -> Self {
        let mut p = P { ledger: Ledger::new(7), ids: IdAllocator::seeded(11) };
        let page: PageId = p.ids.fresh();
        p.commit(vec![Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 }]);
        p
    }

    fn doc(&self) -> &Document {
        self.ledger.document()
    }

    /// Commit with the numbering pass, as `apply_edit` does.
    fn commit(&mut self, ops: Vec<Op>) {
        self.ledger.commit_extended(Author::User, "t", ops, None, ecad_model::Passes::last(&wiring::assign)).unwrap();
    }

    fn try_commit(&mut self, ops: Vec<Op>) -> ecad_model::Result<()> {
        self.ledger.commit_extended(Author::User, "t", ops, None, ecad_model::Passes::last(&wiring::assign)).map(|_| ())
    }

    /// A device with `n` terminals keyed `1`..`n`.
    fn device(&mut self, n: usize) -> (DeviceId, Vec<ConnectionPointId>) {
        self.device_with(n, Device::default())
    }

    /// A terminal strip with `n` terminals keyed and labelled `1`..`n`.
    fn strip(&mut self, n: usize) -> (DeviceId, Vec<ConnectionPointId>) {
        let d = Device { device_type: ecad_model::DeviceType::TerminalStrip(Default::default()), ..Device::default() };
        self.device_with(n, d)
    }

    /// Strip `strip`'s jumper bar `n` set to the positions `text` names (`None`: deleted), in one `ModifyDevice`.
    fn jumper(&mut self, strip: DeviceId, n: u32, text: Option<&str>) {
        let before = self.doc().devices()[&strip].clone();
        let mut after = before.clone();
        let ecad_model::DeviceType::TerminalStrip(s) = &mut after.device_type else { panic!("a strip") };
        match text {
            Some(t) => {
                let bar = super::bar(s, t);
                s.jumper_bars.insert(n, bar);
            }
            None => {
                s.jumper_bars.remove(&n);
            }
        }
        self.commit(vec![Op::ModifyDevice { id: strip, before, after }]);
    }

    fn device_with(&mut self, n: usize, component: Device) -> (DeviceId, Vec<ConnectionPointId>) {
        let c: DeviceId = self.ids.fresh();
        let mut ops = vec![Op::CreateDevice { id: c, device: component }];
        let mut ts = Vec::new();
        for k in 1..=n {
            let t: ConnectionPointId = self.ids.fresh();
            ops.push(Op::AddConnectionPoint {
                id: t,
                connection_point: ConnectionPoint {
                    owner: c.into(),
                    label: Some(k.to_string().parse().unwrap()),
                    key: Some(k.to_string().parse().unwrap()),
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            });
            ts.push(t);
        }
        self.commit(ops);
        (c, ts)
    }

    /// A continuation named `name`, with its one point.
    fn continuation(&mut self, name: &str) -> (AidId, ConnectionPointId) {
        let a: AidId = self.ids.fresh();
        let t: ConnectionPointId = self.ids.fresh();
        let aid = Aid::Continuation { name: Some(ContinuationName::new(name).unwrap()), caption: None, direction: None, link: None };
        let connection_point = ConnectionPoint {
            owner: a.into(),
            label: None,
            key: None,
            accepts: Default::default(),
            polarity: None,
            protective_earth: false,
            not_used: false,
            heading: None,
            seat: None,
            test_pulse: None,
            role: None,
        };
        self.commit(vec![Op::CreateAid { id: a, aid }, Op::AddConnectionPoint { id: t, connection_point }]);
        (a, t)
    }

    /// A connection point of its own (a one-terminal device), joined to nothing: where a wire
    /// that goes nowhere else ends.
    fn point(&mut self) -> ConnectionPointId {
        self.device(1).1[0]
    }

    /// A wire whose bare ends are given connection points: the wire is one commit.
    fn bare(&mut self, a: ConnectionPointId, b: ConnectionPointId) -> Wire {
        Wire::new(self.ids.fresh(), self.ids.fresh(), a, b)
    }

    fn wire(&mut self, a: ConnectionPointId, b: ConnectionPointId) -> WireId {
        self.wire_props(a, b, &[])
    }

    fn wire_props(&mut self, a: ConnectionPointId, b: ConnectionPointId, props: &[(&str, &str)]) -> WireId {
        let w: WireId = self.ids.fresh();
        let mut wire = self.bare(a, b);
        for (k, v) in props {
            put(&mut wire, k, Some(v));
        }
        self.commit(vec![Op::CreateWire { id: w, wire }]);
        w
    }

    /// A wire from `a` to a point of its own.
    fn loose(&mut self, a: ConnectionPointId) -> WireId {
        let b = self.point();
        self.wire(a, b)
    }

    /// A wire between two points of its own.
    fn free_props(&mut self, props: &[(&str, &str)]) -> WireId {
        let (a, b) = (self.point(), self.point());
        self.wire_props(a, b, props)
    }

    fn delete(&mut self, w: WireId) {
        let wire = self.doc().wires().get(&w).unwrap().clone();
        self.commit(vec![Op::DeleteWire { id: w, wire }]);
    }

    fn number(&self, w: WireId) -> Option<String> {
        self.doc().wires().get(&w)?.number_text().map(str::to_string)
    }

    fn fixed(&self, w: WireId) -> bool {
        self.doc().wires().get(&w).is_some_and(Wire::number_fixed)
    }

    fn same_net(&self, a: WireId, b: WireId) -> bool {
        let c = self.doc().connectivity();
        c.net_of_conductor(a).is_some() && c.net_of_conductor(a) == c.net_of_conductor(b)
    }

    fn set(&mut self, w: WireId, key: &str, value: Option<&str>) {
        let before = self.doc().wires().get(&w).unwrap().clone();
        let mut after = before.clone();
        put(&mut after, key, value);
        self.commit(vec![Op::ModifyWire { id: w, before, after }]);
    }

    /// Fix `value` on the whole net of `w`, as `wirenumber` does.
    fn fix(&mut self, w: WireId, value: &str) {
        let doc = self.doc();
        let id = doc.connectivity().net_of_conductor(w).unwrap();
        let ops = wiring::write_ops(doc, doc.connectivity().net(id).unwrap(), value, true);
        self.commit(ops);
    }

    fn check(&self) {
        let fresh = Connectivity::build(self.doc());
        assert_eq!(self.doc().connectivity().differs_from(&fresh), None);
    }
}

/// What joins and what does not.
#[test]
fn nets_join_through_attachments_continuations_and_bridges_only() {
    let mut p = P::new();
    // Two ends on one connection point: one net.
    let (_, k) = p.device(2);
    let a = p.loose(k[0]);
    let b = p.loose(k[0]);
    assert!(p.same_net(a, b));
    // An end merely lying on another wire: two nets.
    let c = p.free_props(&[]);
    assert!(!p.same_net(a, c));
    // Both ends on one shared point: one net.
    let (_, jt) = p.device_with(1, Device::default());
    let d = p.wire(jt[0], k[1]);
    let e = p.loose(jt[0]);
    assert!(p.same_net(d, e));
    // A crossing never connects: two wires with no shared point.
    let (_, x) = p.device(4);
    let h = p.wire(x[0], x[1]);
    let v = p.wire(x[2], x[3]);
    assert!(!p.same_net(h, v));
    // Continuations with the same name (any case, trimmed) are one net, on any page.
    let (_, c1) = p.continuation("24V");
    let (_, c2) = p.continuation(" 24v ");
    let w1 = p.loose(c1);
    let w2 = p.loose(c2);
    assert!(p.same_net(w1, w2));
    let (_, c3) = p.continuation("0V");
    let w3 = p.loose(c3);
    assert!(!p.same_net(w1, w3));
    // A definition's bridge joins a device's terminals.
    let def: DefinitionId = p.ids.fresh();
    let definition = Definition {
        name: "bridged".parse().unwrap(),
        origin: None,
        graphics: vec![],
        connection_points: ["1", "2", "3"]
            .iter()
            .map(|k| ConnectionPointDef {
                key: k.parse().unwrap(),
                label: None,
                at: ecad_model::Pt::new(0.0, 0.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            })
            .collect(),
        bridges: vec![vec!["1".parse().unwrap(), "2".parse().unwrap()]],
        ..Definition::new("d".parse().unwrap())
    };
    p.commit(vec![Op::EmbedDefinition { id: def, definition }]);
    let (_, bt) = p.device_with(3, Device { definition: Some(def), ..Device::default() });
    let b1 = p.loose(bt[0]);
    let b2 = p.loose(bt[1]);
    let b3 = p.loose(bt[2]);
    assert!(p.same_net(b1, b2));
    assert!(!p.same_net(b1, b3));
    p.check();
}

/// `derive::nets` joins conductor ends only; [`Connectivity`] also joins definition bridges, jumper
/// bars and continuations of one name (on any page). Each simpler net lies inside one kept net, and
/// on a project with one of each join the kept nets are the simpler ones with exactly those joins.
#[test]
fn derived_nets_join_wire_ends_only_and_the_kept_nets_add_bridges_links_and_continuations() {
    use ecad_model::connectivity::derive;
    let mut p = P::new();
    // Plain wires: the same nets either way.
    let (_, k) = p.device(3);
    let plain = [p.wire(k[0], k[1]), p.loose(k[1]), p.loose(k[2])];
    // A jumper bar between strip points 1 and 2.
    let (strip, t) = p.strip(2);
    let jumped = [p.loose(t[0]), p.loose(t[1])];
    p.jumper(strip, 1, Some("1-2"));
    // A definition bridge between points 1 and 2.
    let def: DefinitionId = p.ids.fresh();
    let definition = Definition {
        name: "bridged".parse().unwrap(),
        origin: None,
        graphics: vec![],
        connection_points: ["1", "2"]
            .iter()
            .map(|k| ConnectionPointDef {
                key: k.parse().unwrap(),
                label: None,
                at: ecad_model::Pt::new(0.0, 0.0),
                accepts: Default::default(),
                polarity: None,
                role: None,
                earth: None,
            })
            .collect(),
        bridges: vec![vec!["1".parse().unwrap(), "2".parse().unwrap()]],
        ..Definition::new("d".parse().unwrap())
    };
    p.commit(vec![Op::EmbedDefinition { id: def, definition }]);
    let (_, b) = p.device_with(2, Device { definition: Some(def), ..Device::default() });
    let bridged = [p.loose(b[0]), p.loose(b[1])];
    // A continuation pair: joined by name, whichever pages they are drawn on.
    let (_, c1) = p.continuation("L1");
    let (_, c2) = p.continuation("L1");
    let continued = [p.loose(c1), p.loose(c2)];
    p.check();

    let doc = p.doc();
    let conn = doc.connectivity();
    let simple = derive::nets(doc);
    let kept: Vec<_> = conn.nets().map(|(_, n)| n).filter(|n| !n.wires.is_empty()).collect();
    for n in &simple {
        let inside: Vec<_> = kept
            .iter()
            .filter(|k| n.wires.iter().all(|w| k.wires.contains(w)) && n.connection_points.iter().all(|t| k.connection_points.contains(t)))
            .collect();
        assert_eq!(inside.len(), 1, "a derived net lies inside one kept net: {n:?}");
    }
    let joined = |ws: &[WireId]| {
        let simple_one = simple.iter().filter(|n| ws.iter().any(|w| n.wires.contains(w))).count();
        (simple_one, ws.windows(2).all(|w| p.same_net(w[0], w[1])))
    };
    assert_eq!(joined(&plain[..2]), (1, true), "wire ends join either way");
    assert!(!p.same_net(plain[0], plain[2]));
    for (what, ws) in [("jumper bar", jumped), ("bridge", bridged), ("continuation pair", continued)] {
        assert_eq!(joined(&ws), (2, true), "{what}: two derived nets, one kept net");
    }
    assert_eq!(kept.len(), simple.len() - 3, "the kept nets are the derived ones with the three joins");
}

/// A cable core is an ordinary conductor: a cable continued on another page keeps one net per
/// core, and the wire on the same terminal is in it.
#[test]
fn a_cable_core_runs_its_net_through() {
    let mut p = P::new();
    // Cores numbered: the core shows its net's number.
    p.commit(vec![on(wiring::NUMBER_CORES_KEY)]);
    let (_, x) = p.device(2);
    let (_, m) = p.device(2);
    let core1 = p.wire(x[0], m[0]);
    let core2 = p.wire(x[1], m[1]);
    let cable: ecad_model::CableId = p.ids.fresh();
    p.commit(vec![Op::CreateCable {
        id: cable,
        cable: ecad_model::Cable {
            properties: BTreeMap::new(),
            cores: vec![
                ecad_model::Core::on_wire(core1, ecad_model::CoreLabel::new("1").ok()),
                ecad_model::Core::on_wire(core2, ecad_model::CoreLabel::new("2").ok()),
            ],
            ..Default::default()
        },
    }]);
    let field = p.loose(x[0]);
    assert!(p.same_net(core1, field));
    assert!(!p.same_net(core1, core2));
    assert_eq!(p.number(core1), p.number(field));
}

/// Every row of the joining rules table.
#[test]
fn the_numbering_rules() {
    let mut p = P::new();
    let (_, k) = p.device(6);
    // New net: next free number of its scope; with no potential the prefix is empty.
    let a = p.wire(k[0], k[1]);
    assert_eq!(p.number(a).as_deref(), Some("01"));
    // Another new net: the next one; adding a wire never renumbers the first.
    let b = p.wire(k[2], k[3]);
    assert_eq!(p.number(b).as_deref(), Some("02"));
    assert_eq!(p.number(a).as_deref(), Some("01"));
    // A conductor added to a numbered net gets its number.
    let a2 = p.loose(k[1]);
    assert_eq!(p.number(a2).as_deref(), Some("01"));
    // Merge, both automatic: the lower number is kept.
    let bridge = p.wire(k[1], k[2]);
    for w in [a, a2, b, bridge] {
        assert_eq!(p.number(w).as_deref(), Some("01"), "{w}");
    }
    // Split, automatic: the part with more conductors keeps it, the other gets the next free.
    p.delete(bridge);
    assert_eq!(p.number(a).as_deref(), Some("01"));
    assert_eq!(p.number(a2).as_deref(), Some("01"));
    // Next free is the highest used plus one: 02 is no longer carried, so it returns.
    assert_eq!(p.number(b).as_deref(), Some("02"));
    // Merge, one fixed: the fixed number wins and is written fixed on all.
    p.fix(b, "24V-99");
    let join = p.wire(k[1], k[3]);
    for w in [a, a2, b, join] {
        assert_eq!(p.number(w).as_deref(), Some("24V-99"));
        assert!(p.fixed(w));
    }
    // Split, fixed: both keep it (a Checks error).
    p.delete(join);
    assert_eq!(p.number(a).as_deref(), Some("24V-99"));
    assert_eq!(p.number(b).as_deref(), Some("24V-99"));
    assert_eq!(wiring::sharing(p.doc(), "24V-99").len(), 2);
    // Merge, two different fixed: nothing rewritten.
    p.fix(b, "24V-98");
    let join = p.wire(k[1], k[3]);
    assert_eq!(p.number(a).as_deref(), Some("24V-99"));
    assert_eq!(p.number(b).as_deref(), Some("24V-98"));
    let net = p.doc().connectivity().net_of_conductor(join).unwrap();
    assert_eq!(p.doc().connectivity().net(net).unwrap().fixed.len(), 2);
    p.check();
}

/// The number a join keeps does not depend on which wire was made first or on how many wires each net has: a fixed
/// number over an automatic one, else the lower. Two fixed numbers both stay, and the net shows the lower.
#[test]
fn joining_two_numbered_nets_keeps_the_same_number_whichever_came_first() {
    // (one net's number, fixed; the other's, fixed; the number kept)
    let cases = [
        ("7", false, "12", false, "7"),
        ("7", false, "12", true, "12"),
        ("7", true, "12", true, "7"),
        ("9", true, "10", true, "9"),
        ("F2", true, "F10", true, "F2"),
    ];
    for (low, low_fixed, high, high_fixed, kept) in cases {
        for low_first in [true, false] {
            for wires_on_high in [1, 3] {
                let mut p = P::new_project();
                let (_, k) = p.device(4);
                let (first, second) = if low_first { ((k[0], k[1]), (k[2], k[3])) } else { ((k[2], k[3]), (k[0], k[1])) };
                let (x, y) = (p.wire(first.0, first.1), p.wire(second.0, second.1));
                let (l, h) = if low_first { (x, y) } else { (y, x) };
                for _ in 1..wires_on_high {
                    p.loose(k[3]);
                }
                for (w, number, fixed) in [(l, low, low_fixed), (h, high, high_fixed)] {
                    let doc = p.doc();
                    let net = doc.connectivity().net(doc.connectivity().net_of_conductor(w).unwrap()).unwrap();
                    let ops = wiring::write_ops(doc, net, number, fixed);
                    p.commit(ops);
                }
                let join = p.wire(k[1], k[2]);
                if low_fixed && high_fixed {
                    assert_eq!([l, h].map(|w| p.number(w)), [low, high].map(|n| Some(n.to_string())), "both stay");
                    assert!(p.fixed(l) && p.fixed(h));
                    assert_eq!(wiring::wire_number(p.doc(), join).as_deref(), Some(kept), "the net shows the lower");
                    p.check();
                    continue;
                }
                for w in [l, h, join] {
                    assert_eq!(p.number(w).as_deref(), Some(kept), "{low} ({low_fixed}) with {high} ({high_fixed}), low first: {low_first}");
                }
                p.check();
            }
        }
    }
}

/// A wire moved from one numbered net to another takes the number of the net it lands on: the net it left still has
/// its own.
#[test]
fn a_wire_moved_to_another_net_does_not_bring_its_old_number() {
    let mut p = P::new();
    let (_, k) = p.device(5);
    let left = p.wire(k[0], k[1]);
    let moving = p.wire(k[1], k[2]);
    let other = p.wire(k[3], k[4]);
    assert_eq!((p.number(moving).as_deref(), p.number(other).as_deref()), (Some("01"), Some("02")));
    let old = p.doc().wires()[&moving].clone();
    let id: WireId = p.ids.fresh();
    let wire = old.values_onto(&p.bare(k[2], k[3]));
    p.commit(vec![Op::DeleteWire { id: moving, wire: old }, Op::CreateWire { id, wire }]);
    assert_eq!([left, id, other].map(|w| p.number(w)), ["01", "02", "02"].map(|n| Some(n.to_string())));
}

#[test]
fn a_potential_sets_the_prefix_and_a_potential_change_renumbers_an_automatic_number() {
    let mut p = P::new();
    let (_, k) = p.device(4);
    let a = p.wire_props(k[0], k[1], &[("potential", "24V")]);
    assert_eq!(p.number(a).as_deref(), Some("24V-01"));
    let b = {
        let f = p.point();
        p.wire_props(k[2], f, &[("potential", "24V")])
    };
    assert_eq!(p.number(b).as_deref(), Some("24V-02"));
    // PE is unnumbered: every net shows the prefix alone, and sharing it is no error.
    let pe1 = p.free_props(&[("potential", "PE")]);
    let pe2 = p.free_props(&[("potential", "PE")]);
    assert_eq!(p.number(pe1).as_deref(), Some("PE"));
    assert_eq!(p.number(pe2).as_deref(), Some("PE"));
    assert!(wiring::sharing(p.doc(), "PE").is_empty());
    // Changing the potential renumbers to the next free of the new prefix...
    p.set(b, "potential", Some("0V"));
    assert_eq!(p.number(b).as_deref(), Some("0V-01"));
    // ...but a fixed number stays.
    p.fix(a, "X-1");
    p.set(a, "potential", Some("0V"));
    assert_eq!(p.number(a).as_deref(), Some("X-1"));
    // A continuation named for a potential gives a net with none its prefix.
    let (_, c) = p.continuation("N");
    let n = p.loose(c);
    assert_eq!(p.number(n).as_deref(), Some("N-01"));
    p.check();
}

#[test]
fn settings_changes_never_renumber_until_renumber_wires() {
    let mut p = P::new();
    let a = p.free_props(&[("potential", "24V")]);
    assert_eq!(p.number(a).as_deref(), Some("24V-01"));
    let before = p.doc().settings().clone();
    let mut after = before.clone();
    after.wiring.scheme = Scheme::Page;
    after.wiring.digits = Some(3);
    p.commit(vec![Op::SetProjectSettings { before, after }]);
    assert_eq!(p.number(a).as_deref(), Some("24V-01"));
    let b = p.free_props(&[("potential", "24V")]);
    // No route: page 1 column 1.
    assert_eq!(p.number(b).as_deref(), Some("24V-1.001"));
    let ops = wiring::renumber(p.doc(), true, None);
    p.commit(ops);
    let mut got: Vec<String> = [a, b].iter().filter_map(|w| p.number(*w)).collect();
    got.sort();
    assert_eq!(got, vec!["24V-1.001", "24V-1.002"]);
}

#[test]
fn renumber_unnumbered_numbers_only_nets_without_a_number() {
    let mut p = P::new();
    // A conductor created without the pass.
    let (a, b) = (p.point(), p.point());
    let w: WireId = p.ids.fresh();
    let wire = p.bare(a, b);
    p.ledger.commit(Author::User, "old", vec![Op::CreateWire { id: w, wire }]).unwrap();
    assert_eq!(p.number(w), None);
    assert_eq!(wiring::unnumbered_nets(p.doc()), 1);
    let numbered = p.free_props(&[]);
    assert_eq!(p.number(numbered).as_deref(), Some("01"));
    let ops = wiring::renumber(p.doc(), false, None);
    p.commit(ops);
    assert_eq!(p.number(w).as_deref(), Some("02"));
    assert_eq!(p.number(numbered).as_deref(), Some("01"));
    assert_eq!(wiring::unnumbered_nets(p.doc()), 0);
}

/// Automatic numbering off (how a project starts): drawing numbers nothing until a numbering run, and after it a wire
/// joining a numbered net takes that net's number while a new net stays unnumbered.
#[test]
fn with_automatic_numbering_off_only_a_numbering_run_gives_numbers() {
    let mut p = P::new_project();
    let (_, k) = p.device(4);
    let a = p.wire(k[0], k[1]);
    assert_eq!(p.number(a), None);
    assert_eq!(wiring::unnumbered_nets(p.doc()), 1);
    let ops = wiring::renumber(p.doc(), false, None);
    p.commit(ops);
    let given = p.number(a);
    assert!(given.is_some());
    let joined = p.loose(k[1]);
    assert_eq!(p.number(joined), given);
    let new = p.wire(k[2], k[3]);
    assert_eq!(p.number(new), None);
    assert_eq!(p.number(a), given);
}

/// Cores not numbered (the default): a wire that becomes a core gives its number up, the plain wire of its net keeps
/// one, and no run numbers the core.
#[test]
fn cable_cores_carry_no_number_unless_cores_are_numbered() {
    let mut p = P::new();
    let (_, x) = p.device(2);
    let (_, m) = p.device(2);
    let core = p.wire(x[0], m[0]);
    assert!(p.number(core).is_some(), "a plain wire is numbered");
    let cable: ecad_model::CableId = p.ids.fresh();
    p.commit(vec![Op::CreateCable {
        id: cable,
        cable: ecad_model::Cable { cores: vec![ecad_model::Core::on_wire(core, None)], ..Default::default() },
    }]);
    let field = p.loose(x[0]);
    assert!(p.same_net(core, field));
    assert_eq!(p.number(core), None);
    assert!(p.number(field).is_some());
    let ops = wiring::renumber(p.doc(), true, None);
    p.commit(ops);
    assert_eq!(p.number(core), None);
    assert!(p.number(field).is_some());
}

/// Renumber all keeps a typed number; clear and renumber takes it off and numbers every net anew.
#[test]
fn clear_and_renumber_takes_typed_numbers_off_too() {
    let mut p = P::new();
    let (_, k) = p.device(4);
    let a = p.wire(k[0], k[1]);
    let b = p.wire(k[2], k[3]);
    p.fix(a, "50");
    let ops = wiring::renumber(p.doc(), true, None);
    p.commit(ops);
    assert_eq!(p.number(a).as_deref(), Some("50"));
    assert!(p.fixed(a));
    let ops = wiring::renumber_cleared(p.doc());
    p.commit(ops);
    assert!(!p.fixed(a) && !p.fixed(b));
    assert!(p.number(a).is_some() && p.number(b).is_some());
    assert_ne!(p.number(a), p.number(b));
    assert_ne!(p.number(a).as_deref(), Some("50"));
}

#[test]
fn undo_restores_numbers_exactly_and_the_pass_is_one_transaction_with_the_edit() {
    let mut p = P::new();
    let (_, k) = p.device(2);
    let a = p.loose(k[0]);
    let f = p.point();
    let head = p.ledger.head();
    let b = p.wire(k[1], f);
    assert_eq!(p.ledger.head(), head + 1, "the wire and its number are one transaction");
    assert_eq!(p.number(b).as_deref(), Some("02"));
    p.ledger.undo(Author::User).unwrap();
    assert!(!p.doc().wires().contains_key(&b));
    p.ledger.redo(Author::User).unwrap();
    assert_eq!(p.number(b).as_deref(), Some("02"));
    assert_eq!(p.number(a).as_deref(), Some("01"));
    p.check();
}

#[test]
fn a_refused_transaction_leaves_nets_as_they_were() {
    let mut p = P::new();
    let (_, k) = p.device(2);
    let a = p.wire(k[0], k[1]);
    let before = Connectivity::build(p.doc());
    // The second op fails its precondition: the first (a delete) is rolled back.
    let wire = p.doc().wires()[&a].clone();
    let bad = vec![Op::DeleteWire { id: a, wire: wire.clone() }, Op::DeleteWire { id: a, wire }];
    assert!(p.try_commit(bad).is_err());
    assert_eq!(p.doc().connectivity().differs_from(&before), None);
}

/// A long random op sequence; after every step the kept nets equal a fresh build.
#[test]
fn random_ops_keep_nets_equal_to_a_fresh_build() {
    random_ops(0x2545_f491_4f6c_dd1d, 600);
}

/// The same over more seeds and longer sequences.
#[test]
#[ignore = "slow: 3 seeds of 1,500 random steps, verified after each, about 30 s"]
fn random_ops_over_many_seeds_keep_nets_equal_to_a_fresh_build() {
    for seed in [0x9E37_79B9_7F4A_7C15_u64, 0xD1B5_4A32_D192_ED03, 0xFEED_FACE_CAFE_BEEF] {
        random_ops(seed, 1_500);
    }
}

fn random_ops(seed: u64, steps: usize) {
    let mut p = P::new();
    let mut rng = seed;
    let mut next = move |n: usize| {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng % n.max(1) as u64) as usize
    };
    let names = ["24V", "0V", "L1"];
    for step in 0..steps {
        let doc = p.doc();
        let connection_points: Vec<ConnectionPointId> = doc.connection_points().keys().copied().collect();
        let conductors: Vec<WireId> = doc.wires().keys().copied().collect();
        let comps: Vec<DeviceId> = doc.devices().keys().copied().collect();
        let aids: Vec<AidId> = doc.aids().keys().copied().collect();
        let pick_t = |i: usize| connection_points.get(i % connection_points.len().max(1)).copied();
        match next(10) {
            0 | 1 => {
                let n = 1 + next(3);
                p.device(n);
            }
            2 => {
                let name = names[next(names.len())];
                p.continuation(name);
            }
            3 | 4 => {
                // An end that goes nowhere else lands on a point of its own.
                let a = if next(4) == 0 { None } else { pick_t(next(97)) };
                let b = if next(4) == 0 { None } else { pick_t(next(89)) };
                let a = a.unwrap_or_else(|| p.point());
                let b = b.unwrap_or_else(|| p.point());
                if a != b {
                    p.wire(a, b);
                }
            }
            5 if !conductors.is_empty() => {
                let w = conductors[next(conductors.len())];
                p.delete(w);
            }
            6 if !conductors.is_empty() => {
                // Move one end: the wire between other points is another wire (Delete + Create).
                let w = conductors[next(conductors.len())];
                let old = p.doc().wires().get(&w).unwrap().clone();
                let end = next(2);
                let to = if next(3) == 0 { p.point() } else { pick_t(next(101)).unwrap_or_else(|| p.point()) };
                let mut ends = old.ends;
                ends[end] = to;
                if ends[0] != ends[1] && ends != old.ends {
                    let id: WireId = p.ids.fresh();
                    let wire = old.values_onto(&p.bare(ends[0], ends[1]));
                    p.commit(vec![Op::DeleteWire { id: w, wire: old }, Op::CreateWire { id, wire }]);
                }
            }
            7 if !aids.is_empty() => {
                // Rename a continuation.
                let a = aids[next(aids.len())];
                let before = p.doc().aids().get(&a).unwrap().clone();
                let after = Aid::Continuation {
                    name: Some(ContinuationName::new(names[next(names.len())]).unwrap()),
                    caption: None,
                    direction: None,
                    link: None,
                };
                if before != after {
                    p.commit(vec![Op::ModifyAid { id: a, before, after }]);
                }
            }
            8 if !comps.is_empty() => {
                // Remove a device whose terminals are free, with its terminals.
                let c = comps[next(comps.len())];
                let doc = p.doc();
                let ts: Vec<(ConnectionPointId, ConnectionPoint)> = doc.connection_points_of(c).map(|(t, x)| (t, x.clone())).collect();
                if ts.iter().all(|(t, _)| doc.ends_at(*t).is_empty()) {
                    let mut ops: Vec<Op> = ts.into_iter().map(|(id, connection_point)| Op::RemoveConnectionPoint { id, connection_point }).collect();
                    ops.push(Op::DeleteDevice { id: c, device: doc.devices().get(&c).unwrap().clone() });
                    p.commit(ops);
                }
            }
            9 => {
                if next(2) == 0 {
                    let _ = p.ledger.undo(Author::User);
                } else {
                    let _ = p.ledger.redo(Author::User);
                }
            }
            _ => {}
        }
        let fresh = Connectivity::build(p.doc());
        assert_eq!(p.doc().connectivity().differs_from(&fresh), None, "step {step}");
    }
    // Invariant W after edits (undo may restore older states, which hold it too).
    for (_, net) in p.doc().connectivity().nets() {
        let fixed: BTreeSet<&String> = net.fixed.keys().collect();
        if fixed.len() <= 1 {
            assert!(net.numbers.len() <= 1, "one net, one number: {:?}", net.numbers);
        }
    }
}

/// An unrelated edit leaves every net untouched: the kept
/// nets are the same object values, and the pass writes nothing.
#[test]
fn unrelated_ops_change_no_net_and_number_nothing() {
    let mut p = P::new();
    let (c, k) = p.device(2);
    p.wire(k[0], k[1]);
    let before = p.doc().connectivity().clone();
    let d = p.doc().devices()[&c].clone();
    let tag = Op::ModifyDevice { id: c, before: d.clone(), after: d.with_tag(Some("-K1"), ecad_model::naming::tag::TagState::Automatic) };
    let page: PageId = p.ids.fresh();
    let ops = vec![tag, Op::AddPage { id: page, page: Page::titled("2").unwrap(), index: 1 }];
    let head = p.ledger.head();
    p.commit(ops.clone());
    let tx = &p.ledger.log()[head as usize];
    assert_eq!(tx.ops.len(), ops.len(), "the pass added nothing");
    assert_eq!(p.doc().connectivity().differs_from(&before), None);
}

/// A strip's jumper bars join the nets of the terminals they
/// name, in the same transaction as the numbering pass; changing or deleting one splits them;
/// relabelling a terminal keeps the jumper bar on its label; the kept nets match a rebuild; a jumper bar that is not
/// well formed is refused.
#[test]
fn links_join_connection_points_by_label_and_number_in_the_same_transaction() {
    let mut p = P::new();
    let (strip, t) = p.strip(6);
    let w: Vec<WireId> = t.iter().map(|x| p.loose(*x)).collect();
    assert!(!p.same_net(w[0], w[3]));
    p.jumper(strip, 1, Some("1-4"));
    assert!(p.same_net(w[0], w[3]) && p.same_net(w[1], w[2]));
    assert!(!p.same_net(w[0], w[4]));
    assert_eq!(p.number(w[0]), p.number(w[3]), "one wire number for the linked net");
    let ops = &p.ledger.log().last().unwrap().ops;
    assert!(ops.len() > 1, "the numbering pass's ops are in the link's transaction");
    p.check();
    // A skip link beside it, then shortening link 1 splits 3-4 off.
    p.jumper(strip, 2, Some("5, 6"));
    assert!(p.same_net(w[4], w[5]) && !p.same_net(w[3], w[4]));
    p.jumper(strip, 1, Some("1-2"));
    assert!(p.same_net(w[0], w[1]) && !p.same_net(w[0], w[2]) && !p.same_net(w[2], w[3]));
    assert_ne!(p.number(w[0]), p.number(w[2]));
    p.check();
    // Relabelling 1 as 9 (Remove + Add of the same ID, as the planner does) takes it out of 1-2.
    let old = p.doc().connection_points().get(&t[0]).unwrap().clone();
    let mut new = old.clone();
    new.label = Some("9".parse().unwrap());
    p.commit(vec![Op::RemoveConnectionPoint { id: t[0], connection_point: old }, Op::AddConnectionPoint { id: t[0], connection_point: new }]);
    assert!(!p.same_net(w[0], w[1]));
    p.check();
    // Deleting a jumper bar splits its net.
    p.jumper(strip, 2, None);
    assert!(!p.same_net(w[4], w[5]));
    p.check();
    // A jumper bar numbered 0 is not well formed: refused, nothing joined.
    let before = p.doc().devices()[&strip].clone();
    let mut after = before.clone();
    if let ecad_model::DeviceType::TerminalStrip(s) = &mut after.device_type {
        let bar = super::bar(s, "5-6");
        s.jumper_bars.insert(0, bar);
    }
    assert!(p.try_commit(vec![Op::ModifyDevice { id: strip, before, after }]).is_err());
    assert!(!p.same_net(w[4], w[5]));
    p.check();
}

/// A 999-position strip with a long skip link and a full range builds its
/// nets in normal time, and the kept nets match a rebuild after an edit.
#[test]
#[ignore = "slow: 999 terminals, two incremental link commits (the build itself is timed below 5 s)"]
fn a_999_terminal_strip_with_long_links_builds_quickly() {
    let mut p = P::new();
    let (strip, t) = p.strip(999);
    let skip: Vec<String> = (1..=999).step_by(2).map(|n| n.to_string()).collect();
    p.jumper(strip, 1, Some(&skip.join(", ")));
    p.jumper(strip, 2, Some("2-998"));
    let start = std::time::Instant::now();
    let built = Connectivity::build(p.doc());
    let took = start.elapsed();
    assert!(took.as_secs_f64() < 5.0, "build took {took:?}");
    let c = p.doc().connectivity();
    assert_eq!(c.net_of(&ecad_model::Node::ConnectionPoint(t[0])), c.net_of(&ecad_model::Node::ConnectionPoint(t[998])));
    assert_eq!(c.net_of(&ecad_model::Node::ConnectionPoint(t[0])), c.net_of(&ecad_model::Node::ConnectionPoint(t[1])), "joined through 3");
    eprintln!("999-terminal build: {took:?}");
    assert_eq!(p.doc().connectivity().differs_from(&built), None);
}

/// Set a wire's value by its old property name (the tests' own words): `wire_number`,
/// `wire_number_fixed`, `potential`.
fn put(w: &mut Wire, key: &str, value: Option<&str>) {
    use ecad_model::naming::text::Text;
    use ecad_model::objects::wire::{NumberKind, WireNumber};
    match key {
        "wire_number" => {
            let kind = w.number.as_ref().map(|n| n.kind.clone()).unwrap_or_default();
            w.number = value.and_then(|v| Text::new(v).ok()).map(|text| WireNumber { text, kind });
        }
        "wire_number_fixed" => {
            if let Some(n) = &mut w.number {
                n.kind = if value.is_some() { NumberKind::Fixed } else { NumberKind::Auto };
            }
        }
        "potential" => w.potential = value.map(ecad_model::connectivity::wiring::default_potential_id),
        other => panic!("no wire value {other}"),
    }
}
