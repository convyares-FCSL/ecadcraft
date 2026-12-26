//! The protection side of the rating checks: the protective device (or, with none between, the power supply or the
//! transformer, or a supply on no page that says what it is protected at) a rated subject is checked against, named by `protected_by` or found by the trace, with its In.

use crate::circuits::*;

use super::at_once::Fed;
use super::upstream::Upstream;

/// The device upstream of a subject.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub of: Upstream,
    /// The fuse of a bank, or a strip's fuse position.
    pub fuse: Option<String>,
    /// `-Q01`, `-F01:3`; of several at once all of them (`-Q01, -Q02`).
    pub tag: String,
    /// In, when its rating reads; of several at once theirs added up, of those that read.
    pub amps: Option<f64>,
    pub how: How,
    /// The devices that feed the subject at once, when it is more than one: `of` is the first of them.
    pub together: Vec<Part>,
}

/// One of several devices that feed a subject at once.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub device: DeviceId,
    pub fuse: Option<String>,
    pub tag: String,
    pub amps: Option<f64>,
}

impl Device {
    /// Device `c`, or its fuse `fuse`, as the trace finds it.
    fn traced(doc: &Document, c: DeviceId, fuse: Option<&str>) -> Device {
        Device {
            of: Upstream::of(doc, c),
            fuse: fuse.map(str::to_string),
            tag: trace::device_words(doc, c, fuse),
            amps: trace::amps_of(doc, c, fuse),
            how: How::Traced,
            together: Vec::new(),
        }
    }

    /// The devices it stands for, each with its fuse and its In.
    fn parts(&self) -> Vec<(DeviceId, Option<String>, Option<f64>)> {
        if self.together.is_empty() {
            return self.of.device().map(|c| (c, self.fuse.clone(), self.amps)).into_iter().collect();
        }
        self.together.iter().map(|p| (p.device, p.fuse.clone(), p.amps)).collect()
    }
}

/// The most devices a row names.
const NAMED: usize = 6;

/// What the devices `fed` are together: one for each potential their line sides are on, with those on no named one in each, as
/// two potentials can't be joined.
fn together(doc: &Document, fed: &[Fed]) -> Vec<Device> {
    let potentials: BTreeSet<_> = fed.iter().flat_map(|f| &f.on).copied().map(Some).collect();
    let potentials = if potentials.is_empty() { BTreeSet::from([None]) } else { potentials };
    let on = |p: Option<ecad_model::PotentialId>| {
        let of = fed.iter().filter(|f| f.on.is_empty() || p.is_some_and(|p| f.on.contains(&p)));
        let mut all: Vec<Device> = of.map(|f| Device::traced(doc, f.by.device, f.by.output.as_deref())).collect();
        all.sort_by(|a, b| crate::locations::natural_cmp(&a.tag, &b.tag));
        let first = all.first()?.clone();
        if all.len() < 2 {
            return Some(first);
        }
        let mut tag = all.iter().take(NAMED).map(|d| d.tag.as_str()).collect::<Vec<_>>().join(", ");
        if all.len() > NAMED {
            tag.push_str(", \u{2026}");
        }
        let amps = all.iter().filter_map(|d| d.amps).reduce(|a, b| a + b).map(super::upstream::exact);
        let part = |d: Device| Some(Part { device: d.of.device()?, fuse: d.fuse, tag: d.tag, amps: d.amps });
        Some(Device { tag, amps, together: all.into_iter().filter_map(part).collect(), ..first })
    };
    potentials.into_iter().filter_map(on).collect()
}

/// The wires subject `s` is: itself, or a cable's cores.
fn wires_of(doc: &Document, s: RatedSubject) -> Vec<WireId> {
    match s {
        RatedSubject::Wire(w) => vec![w],
        RatedSubject::Cable(k) => doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect(),
    }
}

/// Every device that feeds a part of subject `s` at once with others.
pub(super) fn fed_by(doc: &Document, s: RatedSubject, power: &NetLoads) -> BTreeSet<DeviceId> {
    wires_of(doc, s).into_iter().filter_map(|w| power.at_once(w)).flatten().map(|f| f.by.device).collect()
}

/// The device of subject `s`: its `protected_by`, else what feeds it at once by `power`, else the trace's.
pub(super) fn device_of(doc: &Document, s: RatedSubject, found: &Found, power: &NetLoads, issues: &mut Vec<Issue>) -> Option<Device> {
    if let Some(named) = s.circuit(doc).and_then(|c| c.protected_by()) {
        // The device, and its fuse when it names one: none when either is not there.
        let there = doc.devices().get(&named.device).and_then(|d| match named.fuse {
            None => Some(None),
            Some(f) => f.label(d).map(Some),
        });
        return match there {
            Some(fuse) => {
                let c = named.device;
                let amps = trace::amps_of(doc, c, fuse.as_deref());
                let tag = trace::device_words(doc, c, fuse.as_deref());
                if amps.is_none() {
                    issues.push(Issue::DeviceUnread(c, trace::rating_text(doc, c, fuse.as_deref())));
                }
                if !trace::is_protective_component(doc, c) && !trace::is_power_supply(doc, c) && fuse.is_none() {
                    issues.push(Issue::NamedDevice(c, tag.clone()));
                }
                Some(Device { of: Upstream::of(doc, c), fuse, tag, amps, how: How::Named, together: Vec::new() })
            }
            None => {
                issues.push(Issue::DeviceMissing(named.device.hex()));
                None
            }
        };
    }
    // What feeds each conductor at once, where that is known; else each device the trace found by itself.
    let wires = wires_of(doc, s);
    let known: Vec<&[Fed]> = wires.iter().filter_map(|w| power.at_once(*w)).collect();
    let mut devs: Vec<Device> = Vec::new();
    if !found.devices.is_empty() {
        let mut done: BTreeSet<&[Fed]> = BTreeSet::new();
        devs.extend(known.iter().filter(|fed| done.insert(**fed)).flat_map(|fed| together(doc, fed)));
    }
    if known.len() < wires.len() {
        let there = |c: DeviceId, fuse: &Option<String>| known.iter().any(|fed| fed.iter().any(|f| f.by.device == c && f.by.output == *fuse));
        devs.extend(found.devices.iter().filter(|(c, fuse)| !there(*c, fuse)).map(|(c, fuse)| Device::traced(doc, *c, fuse.as_deref())));
    }
    if let Some(of) = found.supply {
        let name = |id| doc.settings().wiring.potentials.iter().find(|p| p.id == id).map(|p| p.name.to_string());
        let tag = match of {
            Upstream::Potential(id) => name(id).unwrap_or_default(),
            _ => super::upstream::INCOMING.to_string(),
        };
        devs.push(Device { of, fuse: None, tag, amps: Some(trace::protected_at(doc, of)), how: How::Traced, together: Vec::new() });
    }
    let unread: BTreeSet<_> = devs.iter().flat_map(Device::parts).filter(|(.., amps)| amps.is_none()).map(|(c, fuse, _)| (c, fuse)).collect();
    issues.extend(unread.into_iter().map(|(c, fuse)| Issue::DeviceUnread(c, trace::rating_text(doc, c, fuse.as_deref()))));
    devs.sort_by(|a, b| b.amps.unwrap_or(0.0).total_cmp(&a.amps.unwrap_or(0.0)).then(a.tag.cmp(&b.tag)));
    devs.dedup();
    if devs.is_empty() {
        issues.push(Issue::NoDevice(found.bounded));
        return None;
    }
    if let [first, second, ..] = devs.as_slice()
        && first.together.is_empty()
        && let (Some(a), Some(b)) = (first.of.device(), second.of.device())
    {
        issues.push(Issue::TwoDevices((a, first.tag.clone()), (b, second.tag.clone())));
    }
    let first = devs.into_iter().next()?;
    if !first.together.is_empty() {
        issues.push(Issue::AtOnce);
    }
    // A transformer limits nothing, so nothing protects what comes from it.
    let transformer = |of: Upstream| matches!(of, Upstream::Transformer(_));
    if transformer(first.of) && first.together.iter().all(|p| transformer(Upstream::of(doc, p.device))) {
        issues.push(Issue::NoDevice(false));
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::IdAllocator;
    use ecad_model::objects::wire::{FuseOf, ProtectedBy, Wire};

    /// A `protected_by` read from a file that names no device: a device-missing row, no device.
    #[test]
    fn a_protected_by_naming_no_device_is_a_device_missing_issue() {
        let mut ids = IdAllocator::seeded(72);
        let (c, gone): (WireId, DeviceId) = (ids.fresh(), ids.fresh());
        let mut w = Wire::new(ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
        w.protected_by = Some(ProtectedBy { device: gone, fuse: Some(FuseOf::Output(std::num::NonZeroU8::MIN)) });
        let mut doc = Document::default();
        doc.edit_parts(|parts| {
            parts.wires.insert(c, w);
        });
        let mut issues = Vec::new();
        assert_eq!(device_of(&doc, RatedSubject::Wire(c), &Found::default(), &NetLoads::default(), &mut issues), None);
        assert_eq!(issues, vec![Issue::DeviceMissing(gone.hex())]);
    }
}
