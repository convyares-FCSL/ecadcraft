//! The labels a panel is marked with, one row for each label to print: the wires' and cable cores' ends, the cables' ends,
//! the terminals, the strips and the devices. A label printer's program reads the rows from a CSV file.
//!
//! # Semantics
//! - The rows come from the report models: the wire list, the cable list, the terminal plans and the devices.
//! - A wire, a core and a cable have a label at each end; the labels of wires and cores are in the order a person wires in:
//!   by location, then device, then connection point. An end on no device has no place for a label.
//! - A run of a busbar is no wire, and a spare core has no end.
//! - What has no number or tag has no label. It is counted ([`Labels::unnamed`]), so nobody misses it.

use std::borrow::Cow;
use std::collections::BTreeSet;

use ecad_model::objects::fields::FieldId;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, Subject, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::kept::ReportModels;
use super::{Cell, EndCell, ReportColumn, Table, WireRow, size_and_colour};
use crate::cables::Side;
use crate::error::CmdError;
use crate::locations::designations::{self, Aspect};
use crate::locations::natural_key;

ecad_model::word_enum! {
    /// What the labels of a file go on.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum LabelKind {
        Wires,
        CableCores,
        Cables,
        Terminals,
        TerminalStrips,
        Devices,
    }
}

ecad_model::word_enum! {
    /// What the label of a wire's or core's end says.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum WireLabel {
        /// Its number alone.
        #[default]
        Number,
        /// Its number, then the connection point this end goes on.
        NumberAndTarget,
    }
}

ecad_model::word_enum! {
    /// A column of a label file. Its word is its key in the agent's rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LabelColumn {
        Label,
        ThisEnd,
        OtherEnd,
        Size,
        Colour,
        Cable,
        Core,
        Type,
        From,
        To,
        Strip,
        Description,
        Location,
        Quantity,
    }
}

impl LabelKind {
    /// The columns of its file.
    pub fn columns(self) -> &'static [LabelColumn] {
        use LabelColumn as C;
        match self {
            LabelKind::Wires => &[C::Label, C::ThisEnd, C::OtherEnd, C::Size, C::Colour, C::Location, C::Quantity],
            LabelKind::CableCores => &[C::Label, C::ThisEnd, C::OtherEnd, C::Cable, C::Core, C::Size, C::Colour, C::Location, C::Quantity],
            LabelKind::Cables => &[C::Label, C::Type, C::From, C::To, C::Location, C::Quantity],
            LabelKind::Terminals => &[C::Label, C::Strip, C::Location, C::Quantity],
            LabelKind::TerminalStrips | LabelKind::Devices => &[C::Label, C::Description, C::Location, C::Quantity],
        }
    }

    /// What its file's name ends with, before `.csv`.
    pub fn file(self) -> &'static str {
        match self {
            LabelKind::Wires => "wire labels",
            LabelKind::CableCores => "cable core labels",
            LabelKind::Cables => "cable labels",
            LabelKind::Terminals => "terminal labels",
            LabelKind::TerminalStrips => "terminal strip labels",
            LabelKind::Devices => "device labels",
        }
    }
}

impl ReportColumn for LabelColumn {
    fn header(self) -> &'static str {
        match self {
            LabelColumn::Label => "Label",
            LabelColumn::ThisEnd => "This end",
            LabelColumn::OtherEnd => "Other end",
            LabelColumn::Size => FieldId::WireSize.label(),
            LabelColumn::Colour => "Colour",
            LabelColumn::Cable => "Cable",
            LabelColumn::Core => "Core",
            LabelColumn::Type => FieldId::CableType.label(),
            LabelColumn::From => "From",
            LabelColumn::To => "To",
            LabelColumn::Strip => "Strip",
            LabelColumn::Description => "Description",
            LabelColumn::Location => "Location",
            LabelColumn::Quantity => "Quantity",
        }
    }
    fn field(self) -> Option<FieldId> {
        match self {
            LabelColumn::Size => Some(FieldId::WireSize),
            LabelColumn::Colour => Some(FieldId::WireColours),
            LabelColumn::Type => Some(FieldId::CableType),
            _ => None,
        }
    }
    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(ecad_model::Word::word(self))
    }
    fn number(self) -> bool {
        self == LabelColumn::Quantity
    }
}

/// `t`, a table of labels, as its file: the CSV of every export ([`super::csv`]), but a cell that would read as a formula and is
/// only letters, digits, spaces and `- + = . : / _ ,` is written as it is, so a tag (`-K01:A1`) prints clean. A formula of
/// those alone can call nothing; any other gets the leading `'`.
pub fn csv(t: &Table) -> String {
    let plain = |s: &str| s.chars().all(|c| c.is_alphanumeric() || " -+=.:/_,".contains(c));
    super::csv_guarding(t, |s| super::reads_as_formula(s) && !plain(s))
}

/// What a label goes on.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum LabelOf {
    /// One end of a cable's core.
    Core {
        /// The cable.
        cable: CableId,
        /// The core's wire.
        wire: WireId,
        /// The device it lands on.
        device: DeviceId,
    },
    /// One end of a wire.
    Wire {
        /// The wire.
        wire: WireId,
        /// The device it lands on.
        device: DeviceId,
    },
    /// One end of a cable.
    Cable {
        /// The cable.
        cable: CableId,
        /// Its end: `from` or `to`.
        end: String,
    },
    /// A terminal.
    Terminal {
        /// Its strip.
        strip: DeviceId,
        /// Its connection point; absent for a terminal that is not drawn.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        connection_point: Option<ConnectionPointId>,
    },
    /// A terminal strip or a device.
    Device {
        /// The strip or device.
        device: DeviceId,
    },
}

/// One label: its text and what its file says beside it. What is not known, or does not apply, is empty.
#[derive(Debug, Clone, PartialEq)]
pub struct LabelRow {
    pub of: LabelOf,
    pub label: String,
    pub this_end: String,
    pub other_end: String,
    pub size: String,
    /// In the project's colour words.
    pub colour: String,
    pub cable: String,
    pub core: String,
    pub cable_type: String,
    pub from: String,
    pub to: String,
    pub strip: String,
    pub description: String,
    pub location: String,
}

impl LabelRow {
    fn new(of: LabelOf, label: String, location: Option<&str>) -> LabelRow {
        let e = String::new;
        LabelRow {
            of,
            label,
            this_end: e(),
            other_end: e(),
            size: e(),
            colour: e(),
            cable: e(),
            core: e(),
            cable_type: e(),
            from: e(),
            to: e(),
            strip: e(),
            description: e(),
            location: location.unwrap_or_default().to_string(),
        }
    }

    fn cell(&self, c: LabelColumn, quantity: u32) -> Cell {
        Cell::ok(match c {
            LabelColumn::Label => &self.label,
            LabelColumn::ThisEnd => &self.this_end,
            LabelColumn::OtherEnd => &self.other_end,
            LabelColumn::Size => &self.size,
            LabelColumn::Colour => return Cell::said(crate::language::colour(&self.colour)),
            LabelColumn::Cable => &self.cable,
            LabelColumn::Core => &self.core,
            LabelColumn::Type => &self.cable_type,
            LabelColumn::From => &self.from,
            LabelColumn::To => &self.to,
            LabelColumn::Strip => &self.strip,
            LabelColumn::Description => &self.description,
            LabelColumn::Location => &self.location,
            LabelColumn::Quantity => return Cell::ok(quantity.to_string()),
        })
    }
}

/// The labels of one kind.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Labels {
    pub rows: Vec<LabelRow>,
    /// How many wires, cores, cables, terminals, strips or devices have no number or tag, and so no label.
    pub unnamed: usize,
}

/// Which labels: of the whole project or of one location, and what a wire's label says.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scope {
    /// The full designation of the location; what is in a location inside it counts too.
    location: Option<String>,
    wire_label: WireLabel,
}

impl Scope {
    /// The labels of location `location` (its designation or its id; `None`: the whole project).
    ///
    /// # Errors
    /// The project has no such location, or several are called so.
    pub fn of(doc: &Document, location: Option<&str>, wire_label: WireLabel) -> Result<Scope, CmdError> {
        let location = match location.map(str::trim).filter(|t| !t.is_empty()) {
            None => None,
            Some(t) => {
                let entry = designations::lookup(doc, Aspect::Location, t)?;
                Some(entry.ok_or_else(|| CmdError::refused(format!("{t} is not in the project's list of locations.")))?.designation)
            }
        };
        Ok(Scope { location, wire_label })
    }

    fn has(&self, location: Option<&str>) -> bool {
        match &self.location {
            None => true,
            Some(top) => location.is_some_and(|l| designations::levels(l).contains(&top.as_str())),
        }
    }
}

/// What orders the ends of wires: the location (none last), the device, then the connection point.
type EndOrder = (bool, Vec<Vec<(String, u64)>>, Vec<(String, u64)>, DeviceId, Vec<(String, u64)>, String);

fn end_order(o: &ReportModels, end: &EndCell, device: DeviceId, label: &str) -> EndOrder {
    let tag = o.device(device).map(|d| natural_key(&d.tag)).unwrap_or_default();
    let place = end.location.as_deref();
    (
        place.is_none(),
        place.map(designations::tree_key).unwrap_or_default(),
        tag,
        device,
        natural_key(end.name.as_deref().unwrap_or_default()),
        label.to_string(),
    )
}

/// The ends of `r` that land on a device in `scope`, each with that device and the other end.
fn ends<'a>(r: &'a WireRow, scope: &'a Scope) -> impl Iterator<Item = (&'a EndCell, DeviceId, &'a EndCell)> {
    [(&r.from, &r.to), (&r.to, &r.from)]
        .into_iter()
        .filter_map(|(here, there)| Some((here, here.device?, there)))
        .filter(|(here, ..)| scope.has(here.location.as_deref()))
}

/// The rows in the order of `keyed`.
fn in_order(mut keyed: Vec<(EndOrder, LabelRow)>, unnamed: usize) -> Labels {
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    Labels { rows: keyed.into_iter().map(|(_, r)| r).collect(), unnamed }
}

impl ReportModels {
    /// The labels of `kind` in `scope`, in the order they are used in.
    pub fn labels(&self, doc: &Document, kind: LabelKind, scope: &Scope) -> Labels {
        match kind {
            LabelKind::Wires => self.wire_labels(doc, scope),
            LabelKind::CableCores => self.core_labels(doc, scope),
            LabelKind::Cables => self.cable_labels(doc, scope),
            LabelKind::Terminals => self.terminal_labels(scope),
            LabelKind::TerminalStrips => self.strip_labels(doc, scope),
            LabelKind::Devices => self.device_labels(doc, scope),
        }
    }

    /// `rows`, labels of `kind`, as the table their file holds, `quantity` of each.
    pub fn label_table(&self, kind: LabelKind, rows: &[LabelRow], quantity: u32) -> Table {
        Table::of_columns(kind.columns(), rows, |c, r| r.cell(c, quantity)).with_names(kind.columns(), self.field_names())
    }

    /// The label at the end `here` of a wire or core called `number`.
    fn end_label(
        doc: &Document, scope: &Scope, number: &str, of: LabelOf, (here, there): (&EndCell, &EndCell), (size, colour): (Option<&str>, Option<&str>),
    ) -> LabelRow {
        let (this_end, other_end) = (here.name.clone().unwrap_or_default(), there.name.clone().unwrap_or_default());
        let label = match scope.wire_label {
            WireLabel::NumberAndTarget if !this_end.is_empty() => format!("{number} {this_end}"),
            WireLabel::Number | WireLabel::NumberAndTarget => number.to_string(),
        };
        let words = doc.settings().wiring.colour_style();
        LabelRow {
            this_end,
            other_end,
            size: size.unwrap_or_default().to_string(),
            colour: colour.map(|c| ecad_model::connectivity::wiring::colour_text(words, c)).unwrap_or_default(),
            ..LabelRow::new(of, label, here.location.as_deref())
        }
    }

    fn wire_labels(&self, doc: &Document, scope: &Scope) -> Labels {
        let (mut rows, mut unnamed) = (Vec::new(), 0);
        for r in self.wires_unordered().filter(|r| super::wire_types::is_cut(doc, r.conductor)) {
            let Some(number) = &r.wire_number else {
                unnamed += usize::from(ends(r, scope).next().is_some());
                continue;
            };
            let look = (r.cross_section.as_deref(), r.colour.as_deref());
            for (here, device, there) in ends(r, scope) {
                let of = LabelOf::Wire { wire: r.conductor, device };
                let row = ReportModels::end_label(doc, scope, number, of, (here, there), look);
                rows.push((end_order(self, here, device, number), row));
            }
        }
        in_order(rows, unnamed)
    }

    fn core_labels(&self, doc: &Document, scope: &Scope) -> Labels {
        let (mut rows, mut unnamed) = (Vec::new(), 0);
        for (k, cable) in doc.cables() {
            let tag = cable.tag_shown();
            for (i, core) in cable.cores.iter().enumerate() {
                let Some(r) = core.wire().and_then(|w| self.wire(w)) else { continue };
                let mark = core.label_str().map(str::trim).filter(|m| !m.is_empty());
                // A core the project does not number is named by its cable and its core.
                let named = || Some(format!("{}:{}", tag.as_ref()?, mark?));
                let number = if r.takes_number { r.wire_number.clone() } else { named() };
                let Some(number) = number else {
                    unnamed += usize::from(ends(r, scope).next().is_some());
                    continue;
                };
                let (size, colour) = size_and_colour(doc, r, Some((*k, cable, i, core)));
                for (here, device, there) in ends(r, scope) {
                    let of = LabelOf::Core { cable: *k, wire: r.conductor, device };
                    let row = LabelRow {
                        cable: tag.clone().unwrap_or_default(),
                        core: mark.unwrap_or_default().to_string(),
                        ..ReportModels::end_label(doc, scope, &number, of, (here, there), (size.as_deref(), colour.as_deref()))
                    };
                    rows.push((end_order(self, here, device, &number), row));
                }
            }
        }
        in_order(rows, unnamed)
    }

    fn cable_labels(&self, doc: &Document, scope: &Scope) -> Labels {
        let mut out = Labels::default();
        for r in self.cables() {
            let drawn = crate::cables::ends(doc, r.cable);
            // Where each end is: at its devices, else where it was planned to go.
            let places = Side::BOTH.map(|side| {
                let at = drawn.places(doc, side);
                if at.is_empty() { crate::cables::planned(doc, r.cable, side, Aspect::Location).into_iter().collect::<BTreeSet<_>>() } else { at }
            });
            let here = |at: &BTreeSet<String>| if at.is_empty() { scope.has(None) } else { at.iter().any(|l| scope.has(Some(l))) };
            let Some(tag) = &r.tag else {
                out.unnamed += usize::from(places.iter().any(here));
                continue;
            };
            let location = places.each_ref().map(|at| at.iter().map(String::as_str).collect::<Vec<_>>().join(", "));
            let [from, to] = [(&location[0], &r.from_devices), (&location[1], &r.to_devices)]
                .map(|(l, devices)| super::ends_text(&Some(l.clone()).filter(|l| !l.is_empty()), devices));
            for ((side, _), location) in Side::BOTH.into_iter().zip(&places).zip(&location).filter(|((_, at), _)| here(at)) {
                out.rows.push(LabelRow {
                    cable_type: r.kind.clone().unwrap_or_default(),
                    from: from.clone(),
                    to: to.clone(),
                    ..LabelRow::new(LabelOf::Cable { cable: r.cable, end: side.word().to_string() }, tag.clone(), Some(location))
                });
            }
        }
        out
    }

    fn terminal_labels(&self, scope: &Scope) -> Labels {
        let mut out = Labels::default();
        for s in self.strips.sorted().into_iter().filter(|s| scope.has(s.location.as_deref())) {
            for r in &s.rows {
                if r.shown.trim().is_empty() {
                    out.unnamed += 1;
                    continue;
                }
                let of = LabelOf::Terminal { strip: s.component, connection_point: r.connection_point };
                out.rows.push(LabelRow { strip: s.tag.clone(), ..LabelRow::new(of, r.shown.clone(), s.location.as_deref()) });
            }
        }
        out
    }

    fn strip_labels(&self, doc: &Document, scope: &Scope) -> Labels {
        let mut out = Labels::default();
        for s in self.strips.sorted().into_iter().filter(|s| scope.has(s.location.as_deref())) {
            match self.device(s.component).filter(|_| s.tagged) {
                Some(d) => out.rows.push(tag_label(doc, d)),
                None => out.unnamed += 1,
            }
        }
        out
    }

    fn device_labels(&self, doc: &Document, scope: &Scope) -> Labels {
        let mut keyed = Vec::new();
        let mut unnamed = 0;
        for (id, d) in doc.devices().iter().filter(|(id, _)| self.strips.get(**id).is_none()) {
            if !crate::locations::is_device(doc, *id) {
                // One with neither a tag nor a symbol only holds parts.
                let drawn = d.tag().is_none() && doc.representations_of(Subject::Device(*id)).next().is_some();
                unnamed += usize::from(drawn && scope.has(crate::locations::resolve(doc, *id).value.as_deref()));
            } else if let Some(r) = self.device(*id).filter(|r| scope.has(r.location.value.as_deref())) {
                let place = r.location.value.as_deref();
                keyed.push(((place.is_none(), place.map(designations::tree_key), natural_key(&r.tag), *id), tag_label(doc, r)));
            }
        }
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        Labels { rows: keyed.into_iter().map(|(_, r)| r).collect(), unnamed }
    }
}

/// The label of strip or device `d`: its tag, with its function and location as the project shows them on its tags.
fn tag_label(doc: &Document, d: &super::DeviceRow) -> LabelRow {
    let label = crate::locations::tag_alone(doc, &d.function, &d.location, &d.tag);
    LabelRow {
        description: d.description.clone().unwrap_or_default(),
        ..LabelRow::new(LabelOf::Device { device: d.component }, label, d.location.value.as_deref())
    }
}
