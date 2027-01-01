//! What leads where across the devices of a document, each strip, connector and net read once.
//!
//! # Semantics
//! - A [`Paths`] is the document, for as long as something is worked out from it, with what was read of it so far. Of a net it
//!   keeps the points that lead somewhere only: a net with a hundred breakers on it is looked through once, not once for
//!   every load that is traced back to it.
//!
//! Excludes: what a trace makes of it ([`super::trace`], [`super::load_tree`], [`super::supply`]).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::sync::Arc;

use ecad_model::{ConnectionPointId, DeviceId, DeviceType, Document, NetKey};

use super::trace::{Step, step};
use crate::devices::poles::Poles;

/// A document and what was read of it so far. It reads as the [`Document`] itself; whoever works out several things from one
/// document makes it once and hands it to each, so that no net is looked through twice.
pub struct Paths<'d> {
    doc: &'d Document,
    strips: RefCell<BTreeMap<DeviceId, Arc<Strip>>>,
    connectors: RefCell<BTreeMap<DeviceId, Arc<crate::connectors::Drawn>>>,
    poles: RefCell<BTreeMap<DeviceId, Arc<Poles>>>,
    nets: RefCell<BTreeMap<NetKey, Arc<Leads>>>,
    not_walked: RefCell<BTreeMap<NetKey, bool>>,
    /// How many times a point was looked at to follow the nets.
    looked_at: Cell<usize>,
}

impl std::ops::Deref for Paths<'_> {
    type Target = Document;
    fn deref(&self) -> &Document {
        self.doc
    }
}

/// The points of a net that lead somewhere, by what a trace does there ([`step`]).
#[derive(Debug, Default)]
pub(crate) struct Leads {
    pub(crate) found: Vec<(ConnectionPointId, DeviceId, Option<String>)>,
    pub(crate) cross: Vec<(ConnectionPointId, Vec<ConnectionPointId>)>,
    /// Those a trace stops at.
    pub(crate) stop: Vec<ConnectionPointId>,
}

/// A strip's points by its terminals and its jumper bars.
#[derive(Debug, Default)]
pub(crate) struct Strip {
    /// The clamps joined at each point: those of its terminal's level.
    pub(crate) levels: BTreeMap<ConnectionPointId, Arc<[ConnectionPointId]>>,
    /// The points of its fuse terminals: the position, and whether it is the side the fuse protects.
    pub(crate) fuses: BTreeMap<ConnectionPointId, (String, bool)>,
    /// Every point of the terminal each point is on.
    pub(crate) terminals: BTreeMap<ConnectionPointId, Arc<[ConnectionPointId]>>,
    /// The points of each fuse terminal, by its position, and whether each is the side the fuse protects.
    pub(crate) positions: BTreeMap<String, Vec<(ConnectionPointId, bool)>>,
    pub(crate) bars: Vec<Vec<ConnectionPointId>>,
    /// The bars at each point.
    pub(crate) on: BTreeMap<ConnectionPointId, Vec<usize>>,
}

impl Strip {
    fn read(doc: &Document, c: DeviceId, d: &ecad_model::Device) -> Strip {
        use crate::terminal_strips::terminal_blocks::{level_of, positions};
        let mut s = Strip::default();
        for p in positions(doc, c) {
            let all: Arc<[ConnectionPointId]> = p.connection_points().collect();
            s.terminals.extend(all.iter().map(|t| (*t, all.clone())));
            let fuse = p.ty.key == crate::symbols::StarterKey::TerminalBlockFuse;
            for points in p.levels.into_values() {
                if fuse {
                    let sides: Vec<_> = points.into_iter().map(|t| (t, level_of(doc, t).1 >= 2)).collect();
                    s.fuses.extend(sides.iter().map(|(t, out)| (*t, (p.label.clone(), *out))));
                    s.positions.entry(p.label.clone()).or_default().extend(sides);
                    continue;
                }
                let points: Arc<[ConnectionPointId]> = points.into();
                s.levels.extend(points.iter().map(|t| (*t, points.clone())));
            }
        }
        s.bars = ecad_model::connectivity::jumper_bars::joined(doc, c, d);
        for (i, points) in s.bars.iter().enumerate() {
            points.iter().for_each(|t| s.on.entry(*t).or_default().push(i));
        }
        s
    }
}

impl<'d> Paths<'d> {
    /// `doc` with nothing read of it yet.
    pub fn new(doc: &'d Document) -> Paths<'d> {
        Paths {
            doc,
            strips: RefCell::default(),
            connectors: RefCell::default(),
            poles: RefCell::default(),
            nets: RefCell::default(),
            not_walked: RefCell::default(),
            looked_at: Cell::new(0),
        }
    }

    /// Every net: for what goes by all of them.
    pub(crate) fn every_net(&self) -> impl Iterator<Item = (NetKey, &ecad_model::NetData)> {
        self.doc.connectivity().nets().inspect(|_| {
            #[cfg(feature = "test-counts")]
            crate::dev::count(crate::dev::Counted::Net);
        })
    }

    /// Every device: for what goes by all of them.
    pub(crate) fn every_device(&self) -> impl Iterator<Item = (DeviceId, &ecad_model::Device)> {
        self.doc.devices().iter().map(|(c, d)| (*c, d)).inspect(|_| {
            #[cfg(feature = "test-counts")]
            crate::dev::count(crate::dev::Counted::Device);
        })
    }

    /// Every wire: for what goes by all of them.
    pub(crate) fn every_wire(&self) -> impl Iterator<Item = (ecad_model::WireId, &ecad_model::Wire)> {
        self.doc.wires().iter().map(|(w, x)| (*w, x)).inspect(|_| {
            #[cfg(feature = "test-counts")]
            crate::dev::count(crate::dev::Counted::Wire);
        })
    }

    /// Strip `c`; none for any other device.
    pub(crate) fn strip(&self, c: DeviceId) -> Option<Arc<Strip>> {
        let d = self.doc.devices().get(&c).filter(|d| matches!(d.device_type, DeviceType::TerminalStrip(_)))?;
        Some(self.strips.borrow_mut().entry(c).or_insert_with(|| Arc::new(Strip::read(self.doc, c, d))).clone())
    }

    /// The pins drawn on connector `c`.
    pub(crate) fn connector(&self, c: DeviceId) -> Arc<crate::connectors::Drawn> {
        self.connectors.borrow_mut().entry(c).or_insert_with(|| Arc::new(crate::connectors::drawn(self.doc, c))).clone()
    }

    /// The poles and contacts of device `c`.
    pub(crate) fn poles(&self, c: DeviceId) -> Arc<Poles> {
        self.poles.borrow_mut().entry(c).or_insert_with(|| Arc::new(Poles::of(self.doc, c))).clone()
    }

    /// Where the points of net `n` lead.
    pub(crate) fn leads(&self, n: NetKey) -> Arc<Leads> {
        if let Some(l) = self.nets.borrow().get(&n) {
            return l.clone();
        }
        let mut l = Leads::default();
        for t in self.doc.connectivity().net(n).into_iter().flat_map(|net| &net.connection_points) {
            self.look(1);
            match step(self, *t) {
                Step::Found(c, output) => l.found.push((*t, c, output)),
                Step::Cross(to) => l.cross.push((*t, to)),
                Step::Stop => l.stop.push(*t),
            }
        }
        let l = Arc::new(l);
        self.nets.borrow_mut().insert(n, l.clone());
        l
    }

    /// Whether no walk goes on over net `n` ([`super::load_tree::not_walked`]).
    pub(crate) fn not_walked(&self, n: NetKey) -> bool {
        *self.not_walked.borrow_mut().entry(n).or_insert_with(|| {
            self.look(self.doc.connectivity().net(n).map_or(0, |net| net.connection_points.len()));
            super::load_tree::not_walked(self.doc, n)
        })
    }

    /// Count `points` looked at.
    pub(crate) fn look(&self, points: usize) {
        self.looked_at.set(self.looked_at.get() + points);
        #[cfg(feature = "test-counts")]
        (0..points).for_each(|_| crate::dev::count(crate::dev::Counted::Point));
    }

    /// How many times a point was looked at to follow the nets.
    pub(crate) fn looked_at(&self) -> usize {
        self.looked_at.get()
    }
}
