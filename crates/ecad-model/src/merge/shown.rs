//! How each stored value reads in a merge conflict ([`Shown`]), and the field-specific readings that
//! `#[merge(show = …)]` names where one type reads differently in two places (a page's unset location is the
//! project's; a folder's unset parent is the top level).

use super::fields::Shown;
use super::state::{Obj, name_of, shown_value};
use crate::Document;
use crate::geometry::units::{Amps, Celsius, Mm, Mm2, Watts};
use crate::naming::id::{ConnectionPointId, DefinitionId, DeviceId, FolderId, FunctionId, LocationId, NetId, PageId};
use crate::naming::text::Text;
use crate::naming::words::Word;
use crate::objects::panel::{CutOutShape, DeviceSize, Mounting};
use crate::objects::power::{Climate, ClimateFigure, Derating, HeatTransfer, HeaterNeed, Installation, OtherLoad};
use crate::objects::route::RouteEnd;
use crate::objects::styles::StyleRef;
use crate::objects::wire::{CableInputs, Colours, FuseOf, ProtectedBy, WireInputs, WireNumber, WireSize};

/// A value shown as written.
macro_rules! as_written {
    ($($t:ty),* $(,)?) => {
        $(impl Shown for $t {
            fn shown(&self, _: &[&Document]) -> String {
                self.to_string()
            }
        })*
    };
}
as_written!(
    crate::naming::web::WebAddress,
    NetId,
    u16,
    f64,
    WireSize,
    Colours,
    Amps,
    Mm2,
    Watts,
    Mm,
    Celsius,
    crate::connectivity::supply::Supply,
    crate::objects::loose_part::Qty,
    crate::objects::wire_range::WireRange
);

impl<const N: usize> Shown for Text<N> {
    fn shown(&self, _: &[&Document]) -> String {
        self.to_string()
    }
}

/// A value shown by its word.
macro_rules! by_word {
    ($($t:ty),* $(,)?) => {
        $(impl Shown for $t {
            fn shown(&self, _: &[&Document]) -> String {
                self.word().to_string()
            }
        })*
    };
}
by_word!(
    crate::connectivity::wiring::LabelForm,
    crate::objects::styles::cable::Shield,
    crate::objects::styles::cable::Supplied,
    crate::CableForm,
    Mounting,
    crate::connectivity::wiring::PotentialKind,
    crate::objects::loose_part::ItemUnit,
    crate::objects::parts::Half,
    crate::objects::parts::OnBom,
    crate::objects::styles::wire::LineType,
    crate::objects::styles::wire::RouteLabels,
    crate::objects::styles::wire::RouteLabelForm
);

impl Shown for crate::objects::styles::wire::LineColour {
    fn shown(&self, _: &[&Document]) -> String {
        self.word().to_string()
    }
}

impl Shown for crate::objects::test_pulse::TestPulse {
    /// The pulse with the device that sends it: `T1 from -K3`.
    fn shown(&self, docs: &[&Document]) -> String {
        self.from.map_or_else(|| self.name.to_string(), |d| format!("{} from {}", self.name, name_of(docs, Obj::Device(d))))
    }
}

impl Shown for crate::objects::test_pulse::PointPulse {
    /// What the point does with the pulse: `gives T1`.
    fn shown(&self, docs: &[&Document]) -> String {
        let pulse = crate::objects::test_pulse::TestPulse { name: self.name.clone(), from: self.from };
        format!("{} {}", self.pulse_use.word(), pulse.shown(docs))
    }
}

impl Shown for bool {
    fn shown(&self, _: &[&Document]) -> String {
        if *self { "yes" } else { "no" }.into()
    }
}

impl Shown for crate::document::doc::cable::Purpose {
    fn shown(&self, _: &[&Document]) -> String {
        match self {
            Self::InUse => "in use",
            Self::Spare => "spare",
            Self::Drain => "drain",
        }
        .into()
    }
}

impl Shown for crate::objects::bom::PackSizes {
    /// The sizes, or `(none)`.
    fn shown(&self, _: &[&Document]) -> String {
        if self.is_empty() { "(none)".into() } else { self.to_string() }
    }
}

impl Shown for crate::objects::devices::ContactSet {
    /// The contacts as typed (`3P+1NO`), or `(none)`.
    fn shown(&self, _: &[&Document]) -> String {
        if self.is_empty() { "(none)".into() } else { self.to_string() }
    }
}

impl Shown for crate::objects::parts::PartType {
    /// Its name: a type on the project's list by the list's.
    fn shown(&self, docs: &[&Document]) -> String {
        use crate::objects::parts::PartType;
        let listed = |id: &StyleRef| {
            let of = |d: &&Document| d.styles.get(&crate::objects::styles::StyleCatalogue::PartType)?.get(id)?.name.as_ref().map(ToString::to_string);
            docs.iter().find_map(of).unwrap_or_else(|| id.text())
        };
        match self {
            PartType::Listed(id) => listed(id),
            PartType::Custom(name) => name.to_string(),
            built_in => built_in.label().unwrap_or_default().to_string(),
        }
    }
}

impl Shown for Vec<crate::objects::parts::SubName> {
    /// The sub-items an accessory is bought for: `1, 3`, or `(none)`.
    fn shown(&self, _: &[&Document]) -> String {
        if self.is_empty() { "(none)".into() } else { self.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ") }
    }
}

impl Shown for crate::naming::tag::TagSlot {
    /// The tag as drawn, or `(none)`.
    fn shown(&self, _: &[&Document]) -> String {
        super::conflicts::tag_text(self)
    }
}

impl Shown for crate::document::book::Place<LocationId> {
    fn shown(&self, docs: &[&Document]) -> String {
        super::conflicts::place_text(self, |l| super::conflicts::location_text(docs, l))
    }
}

impl Shown for crate::document::book::Place<FunctionId> {
    fn shown(&self, docs: &[&Document]) -> String {
        super::conflicts::place_text(self, |f| super::conflicts::function_text(docs, f))
    }
}

impl Shown for DefinitionId {
    /// The symbol's name.
    fn shown(&self, docs: &[&Document]) -> String {
        name_of(docs, Obj::Definition(*self))
    }
}

impl Shown for DeviceId {
    /// The device's tag.
    fn shown(&self, docs: &[&Document]) -> String {
        name_of(docs, Obj::Device(*self))
    }
}

impl Shown for PageId {
    /// The page's name.
    fn shown(&self, docs: &[&Document]) -> String {
        name_of(docs, Obj::Page(*self))
    }
}

impl Shown for [ConnectionPointId; 2] {
    /// The two connection points a wire joins: `-K01:A1 – -X01:1`.
    fn shown(&self, docs: &[&Document]) -> String {
        format!("{} – {}", name_of(docs, Obj::ConnectionPoint(self[0])), name_of(docs, Obj::ConnectionPoint(self[1])))
    }
}

impl Shown for crate::objects::wire::End {
    fn shown(&self, _: &[&Document]) -> String {
        match self {
            Self::A => "end A".into(),
            Self::B => "end B".into(),
        }
    }
}

impl Shown for StyleRef {
    fn shown(&self, _: &[&Document]) -> String {
        self.text()
    }
}

impl Shown for WireNumber {
    /// The number, with `(fixed)` when it is.
    fn shown(&self, _: &[&Document]) -> String {
        if self.fixed() { format!("{} (fixed)", self.text) } else { self.text.to_string() }
    }
}

impl Shown for WireInputs {
    fn shown(&self, _: &[&Document]) -> String {
        in_words(&self.values())
    }
}

impl Shown for CableInputs {
    fn shown(&self, _: &[&Document]) -> String {
        in_words(&self.values())
    }
}

/// Values with their names: `rating basis manual, rating manual 10 A`.
fn in_words(values: &[(&'static str, String)]) -> String {
    values.iter().map(|(name, v)| format!("{name} {v}")).collect::<Vec<_>>().join(", ")
}

impl Shown for ProtectedBy {
    /// The protecting device's tag, and its fuse: `-F01:3`.
    fn shown(&self, docs: &[&Document]) -> String {
        let device = name_of(docs, Obj::Device(self.device));
        let fuse = self.fuse.map(|f| match f {
            FuseOf::Output(n) => n.to_string(),
            FuseOf::Terminal(_) => docs.iter().find_map(|d| f.label(d.devices().get(&self.device)?)).unwrap_or_else(|| "?".into()),
        });
        fuse.map_or_else(|| device.clone(), |f| format!("{device}:{f}"))
    }
}

impl Shown for Vec<crate::geometry::geom::Pt> {
    /// How many points a route has.
    fn shown(&self, _: &[&Document]) -> String {
        format!("{} points", self.len())
    }
}

impl Shown for [RouteEnd; 2] {
    fn shown(&self, _: &[&Document]) -> String {
        format!("{self:?}")
    }
}

impl Shown for crate::PageKind {
    /// Its name.
    fn shown(&self, _: &[&Document]) -> String {
        self.name().to_string()
    }
}

impl Shown for DeviceSize {
    /// `45 × 90 × 75`, a depth not known `—`.
    fn shown(&self, _: &[&Document]) -> String {
        self.words()
    }
}

impl Shown for crate::objects::styles::cable::CoreOffer {
    /// As typed: `7G1.5`.
    fn shown(&self, _: &[&Document]) -> String {
        self.to_string()
    }
}

impl Shown for CutOutShape {
    fn shown(&self, _: &[&Document]) -> String {
        match self {
            CutOutShape::Rect { width, height } => format!("{width} × {height}"),
            CutOutShape::Round { diameter } => format!("⌀ {diameter}"),
        }
    }
}

impl Shown for crate::objects::device_front::DeviceShape {
    fn shown(&self, _: &[&Document]) -> String {
        use crate::objects::device_front::DeviceShape;
        let n = |v: &Option<crate::geometry::units::Mm>| v.map_or_else(|| "\u{2014}".to_string(), |v| v.to_string());
        match self {
            DeviceShape::Round => self.kind().label().to_string(),
            DeviceShape::Stepped { nose, shoulder } => format!("{}: {} / {}", self.kind().label(), n(nose), n(shoulder)),
            DeviceShape::Custom { blocks } => blocks.iter().map(|b| b.typed()).collect::<Vec<_>>().join("; "),
        }
    }
}

impl Shown for Derating {
    fn shown(&self, _: &[&Document]) -> String {
        format!("{} {}/K", self.from, self.slope)
    }
}

impl Shown for Climate {
    fn shown(&self, _: &[&Document]) -> String {
        let name = match self {
            Climate::Custom { name: Some(name), .. } => name.to_string(),
            c => c.kind().label().to_lowercase(),
        };
        let figures = self.figures().iter().filter_map(|f| {
            let v = self.figure(*f)?;
            Some(match f {
                ClimateFigure::CoolingInside => format!("at {v} °C inside"),
                ClimateFigure::CoolingAmbient => format!("at {v} °C ambient"),
                f => format!("{v} {}", f.unit()),
            })
        });
        std::iter::once(name).chain(figures).collect::<Vec<_>>().join(" ")
    }
}

impl Shown for Installation {
    fn shown(&self, _: &[&Document]) -> String {
        format!("{}, left {}, right {}", self.stand.word(), self.left.word(), self.right.word())
    }
}

impl Shown for HeatTransfer {
    fn shown(&self, _: &[&Document]) -> String {
        match self {
            HeatTransfer::Entry(r) => r.text(),
            HeatTransfer::Typed(w) => format!("{w} W/K"),
        }
    }
}

impl Shown for Vec<OtherLoad> {
    fn shown(&self, _: &[&Document]) -> String {
        let one = |l: &OtherLoad| match &l.what {
            Some(what) => format!("{what} {}", l.heat_loss),
            None => l.heat_loss.to_string(),
        };
        self.iter().map(one).collect::<Vec<_>>().join(", ")
    }
}

impl Shown for HeaterNeed {
    fn shown(&self, _: &[&Document]) -> String {
        format!("{} outside, {} inside", self.min_ambient, self.min_inside)
    }
}

/// A sub-part's parent and name (`-B07 X01`), or `(none)`.
pub(crate) fn part_of_text(v: &Option<Box<crate::objects::sub_part::PartOf>>, docs: &[&Document]) -> String {
    v.as_ref().map_or_else(|| "(none)".to_string(), |p| format!("{} {}", name_of(docs, Obj::Device(p.device)), p.name))
}

/// A value in quotes, or `(none)`: a page's number, type and title block, a folder's start number.
pub(crate) fn quoted<T: std::fmt::Display>(v: &Option<T>, _: &[&Document]) -> String {
    shown_value(v.as_ref())
}

/// A name in quotes: a page's title, a folder's name.
pub(crate) fn quoted_name<T: std::fmt::Display>(v: &T, _: &[&Document]) -> String {
    format!("\"{v}\"")
}

/// A page's folder: its name, or `(top level)`.
pub(crate) fn page_folder(v: &Option<FolderId>, docs: &[&Document]) -> String {
    v.map_or_else(|| "(top level)".to_string(), |f| name_of(docs, Obj::Folder(f)))
}

/// A folder's parent: its name, or `the top level`.
pub(crate) fn folder_parent(v: &Option<FolderId>, docs: &[&Document]) -> String {
    v.map_or_else(|| "the top level".into(), |f| name_of(docs, Obj::Folder(f)))
}

/// A page's sheet: as written, or `(project's)`.
pub(crate) fn page_sheet(v: &Option<crate::SheetSpec>, _: &[&Document]) -> String {
    v.map_or_else(|| "(project's)".to_string(), |s| s.text())
}

/// A page's location: its full designation, or `(project's)`.
pub(crate) fn page_location(v: &Option<LocationId>, docs: &[&Document]) -> String {
    v.map_or_else(|| "(project's)".to_string(), |x| super::conflicts::location_text(docs, x))
}

/// A page's function: its full designation, or `(project's)`.
pub(crate) fn page_function(v: &Option<FunctionId>, docs: &[&Document]) -> String {
    v.map_or_else(|| "(project's)".to_string(), |x| super::conflicts::function_text(docs, x))
}

/// A wire's or cable's length with its unit (`"12.5 m"`), else `(none)`.
pub(crate) fn metres(v: &Option<crate::objects::loose_part::Qty>, _: &[&Document]) -> String {
    v.map_or_else(|| "(none)".into(), |q| format!("\"{q} m\""))
}

/// A wire's or route's potential by its name in the first state that has the row (`"24V"`), else `(none)`.
pub(crate) fn potential(v: &Option<crate::naming::id::PotentialId>, docs: &[&Document]) -> String {
    match v {
        None => "(none)".into(),
        Some(id) => {
            let name = docs.iter().find_map(|d| d.settings().wiring.by_id(*id).map(|p| p.name.as_str().to_string()));
            format!("\"{}\"", name.unwrap_or_else(|| "?".into()))
        }
    }
}

impl Shown for Vec<crate::ImageId> {
    /// The images' names.
    fn shown(&self, docs: &[&Document]) -> String {
        if self.is_empty() { "(none)".into() } else { self.iter().map(|i| name_of(docs, Obj::Image(*i))).collect::<Vec<_>>().join(", ") }
    }
}

impl Shown for Vec<crate::objects::symbol_link::SymbolLink> {
    /// A device's symbol links: how many symbols each joins (`2 + 3 symbols`), or `(none)`.
    fn shown(&self, _: &[&Document]) -> String {
        if self.is_empty() {
            return "(none)".to_string();
        }
        let counts: Vec<String> = self.iter().map(|l| l.symbols.len().to_string()).collect();
        format!("{} symbols", counts.join(" + "))
    }
}

impl Shown for Box<crate::objects::behaviour::Said> {
    fn shown(&self, _: &[&Document]) -> String {
        self.to_string()
    }
}

impl Shown for Vec<f64> {
    /// A route's wire label places along it, in millimetres (`12.5 mm, 40.0 mm`), else `(automatic)`.
    fn shown(&self, _: &[&Document]) -> String {
        if self.is_empty() {
            return "(automatic)".to_string();
        }
        self.iter().map(|s| format!("{s:.1} mm")).collect::<Vec<_>>().join(", ")
    }
}
