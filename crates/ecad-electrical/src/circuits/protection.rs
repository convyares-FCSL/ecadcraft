//! The protection side of the rating checks: the protective device (or, with none between, the power supply or the
//! transformer, or a supply on no page that says what it is protected at) a rated subject is checked against, named by `protected_by` or found by the trace, with its In.

use crate::circuits::*;

use super::upstream::Upstream;

/// The device upstream of a subject.
#[derive(Debug, Clone, PartialEq)]
pub struct Device {
    pub of: Upstream,
    /// The fuse of a bank, or a strip's fuse position.
    pub fuse: Option<String>,
    /// `-Q01`, `-F01:3`.
    pub tag: String,
    /// In, when its rating reads.
    pub amps: Option<f64>,
    pub how: How,
}

/// The device of subject `s`: its `protected_by`, else the trace's.
pub(super) fn device_of(doc: &Document, s: RatedSubject, found: &Found, issues: &mut Vec<Issue>) -> Option<Device> {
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
                Some(Device { of: Upstream::of(doc, c), fuse, tag, amps, how: How::Named })
            }
            None => {
                issues.push(Issue::DeviceMissing(named.device.hex()));
                None
            }
        };
    }
    let mut devs: Vec<Device> = found
        .devices
        .iter()
        .map(|(c, fuse)| Device {
            of: Upstream::of(doc, *c),
            fuse: fuse.clone(),
            tag: trace::device_words(doc, *c, fuse.as_deref()),
            amps: trace::amps_of(doc, *c, fuse.as_deref()),
            how: How::Traced,
        })
        .collect();
    if let Some(of) = found.supply {
        let name = |id| doc.settings().wiring.potentials.iter().find(|p| p.id == id).map(|p| p.name.to_string());
        let tag = match of {
            Upstream::Potential(id) => name(id).unwrap_or_default(),
            _ => super::upstream::INCOMING.to_string(),
        };
        devs.push(Device { of, fuse: None, tag, amps: Some(trace::protected_at(doc, of)), how: How::Traced });
    }
    for (c, d) in devs.iter().filter_map(|d| Some((d.of.device()?, d))) {
        if d.amps.is_none() {
            issues.push(Issue::DeviceUnread(c, trace::rating_text(doc, c, d.fuse.as_deref())));
        }
    }
    devs.sort_by(|a, b| b.amps.unwrap_or(0.0).total_cmp(&a.amps.unwrap_or(0.0)).then(a.tag.cmp(&b.tag)));
    if devs.is_empty() {
        issues.push(Issue::NoDevice(found.bounded));
        return None;
    }
    if let [first, second, ..] = devs.as_slice()
        && let (Some(a), Some(b)) = (first.of.device(), second.of.device())
    {
        issues.push(Issue::TwoDevices((a, first.tag.clone()), (b, second.tag.clone())));
    }
    let first = devs.into_iter().next()?;
    // A transformer limits nothing, so nothing protects what comes from it.
    if matches!(first.of, Upstream::Transformer(_)) {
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
        assert_eq!(device_of(&doc, RatedSubject::Wire(c), &Found::default(), &mut issues), None);
        assert_eq!(issues, vec![Issue::DeviceMissing(gone.hex())]);
    }
}
