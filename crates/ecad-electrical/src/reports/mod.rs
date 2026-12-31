//! The report models: the BOM, the wire report and the cable
//! report, the device locations they show, and the location rows of the Checks list.
//!
//! # Semantics
//! - `ReportModels` keeps one row per device (a component with a tag and no `kind`), per conductor
//!   and per cable, and the BOM groups. It is built whole
//!   (`kept::ReportModels::build_with`) when a list or a report page is read, printed or released; an edit does no work on
//!   it ([`crate::views::Views::reports`]). Nothing here is stored or recorded.
//! - Cable cores are conductors and appear on the wire report with their cable. A terminal device counts once.
//! - **Wires and cables** are a section of the BOM for the whole project, after the parts: whether one is listed is its
//!   own tick, else its type's, else the BOM's setup (`bom.cables`, `bom.wires`; [`supply`]).
//! - What a row's Qty is says what the design needs. Its **Order qty** is what to buy: the one typed on the row, else whole
//!   packs of one size, as many as cover the Qty. The size is the one picked on the row, else the smallest the part comes
//!   in; 1, or no size known, is the Qty itself.
//! - What a panel layout draws is on the BOM as items: each enclosure by its part (one piece), and
//!   each rail and trunking run by its part in metres (its cut length; runs of one part add up).
//! - **Consumables**, what is cut or used up, are a group of their own after everything else that is bought, whichever
//!   way the BOM is grouped: rails, trunking runs and busbars, and any part line or item ticked so (the tick, on or
//!   off, wins over what the thing is).
//! - A part counted by its length that has a stock length is bought in whole pieces ([`cuts`]): the row's quantity is
//!   the pieces, with the cut lengths beside it.
//! - A missing value is `None` and shown as `?`; it is flagged and counted, never refused.
//!
//! This module reads the document; it changes nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::bom::{BomGroup, BomRowId, OrderAmount, OrderQty, PackSizes, RowCounts, RowOwner, RowPart, Section, Total, TypedOrder};
use ecad_model::objects::devices::StripPart;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::loose_part::Pack;
use ecad_model::objects::parts::{ACCESSORY, DATASHEET, LINK, MAIN_PART, OnBom, PartType};
use ecad_model::objects::report::NOT_APPLICABLE;
use ecad_model::{CableId, DeviceId, Document, EnclosureId, LoosePartId, PageId, PanelItemId, Pt, RepresentationId, Subject, UserValues, WireId};

use crate::cables::cores::CoreState;
use crate::checks::{Check, Fix, Kind, Object, Sentence};
use crate::error::CmdError;
use crate::locations::{self, BoxCache, Located};
use crate::reports::bom::Qty;

pub mod accessories;
pub mod bom;
pub mod cable_list;
pub mod cable_types;
pub mod commands;
pub mod connector_plan;
pub mod cuts;
pub mod device_list;
pub mod fuses;
pub mod kept;
pub mod labels;
mod main_part;
pub mod parts_list;
pub mod repeats;
pub mod supply;
pub mod terminal_list;
pub mod wire_types;

/// Default and largest `limit` of `bom`, `wirelist`, `cablelist`.
pub const DEFAULT_LIMIT: usize = 500;
pub const MAX_LIMIT: usize = 5000;

fn clean(v: Option<impl AsRef<str>>) -> Option<String> {
    v.map(|s| s.as_ref().trim().to_string()).filter(|s| !s.is_empty())
}

/// Each page's position in the book and shown number, and the project's wire types, worked
/// out once per build or update (O(pages + wire types)), so a wire's row never reads the book
/// order or the wire type table again.
pub struct PageCx {
    pages: std::collections::HashMap<PageId, (usize, String)>,
    pub(crate) draws: crate::styles::wire::WireDraws,
}

impl PageCx {
    pub fn of(doc: &Document) -> PageCx {
        let b = ecad_model::document::book::Book::of(doc);
        PageCx {
            pages: b.order.iter().enumerate().map(|(i, p)| (*p, (i, b.number(doc, *p)))).collect(),
            draws: crate::styles::wire::WireDraws::new(doc),
        }
    }
    fn pos(&self, p: PageId) -> usize {
        self.pages.get(&p).map_or(usize::MAX, |x| x.0)
    }
    fn place(&self, doc: &Document, p: PageId, at: Pt) -> Option<ecad_model::connectivity::derive::Place> {
        let number = self.pages.get(&p)?.1.as_str();
        ecad_model::connectivity::derive::place_on(&ecad_model::document::sheet::Grid::of(doc, p), number, at)
    }

    /// The number page `p` is shown with (a connection point's Place, with its grid kept by
    /// the caller).
    pub(crate) fn number(&self, p: PageId) -> Option<&str> {
        self.pages.get(&p).map(|x| x.1.as_str())
    }
}

/// Where conductor `w`'s two ends are drawn: each at the first (in book order) route end landing
/// on its connection point.
pub fn end_points(doc: &Document, w: WireId, cx: &PageCx) -> [Option<(PageId, Pt)>; 2] {
    let Some(wire) = doc.wires().get(&w) else { return [None, None] };
    wire.ends.map(|t| crate::wires::routes::drawn_ends_at(doc, t).into_iter().min_by_key(|(p, _)| cx.pos(*p)))
}

/// One device as the reports see it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub component: DeviceId,
    pub tag: String,
    pub description: Option<String>,
    pub manufacturer: Option<String>,
    pub manufacturer_part_no: Option<String>,
    /// Its main part's supplier part number.
    pub supplier_part_no: Option<String>,
    /// Its stored location (never derived from boxes or pages).
    pub location: Located,
    /// Its stored function.
    pub function: Located,
    /// Its values of its user fields, and whose fields they are.
    pub user: UserValues,
    pub fields_of: ecad_model::objects::fields::Object,
    /// Where go-to lands ([`crate::symbols::reps::goto`]: its head, else its first symbol in drawing
    /// order): the symbol, its page and its anchor. Display only: it is in no scope.
    pub goto: Option<(RepresentationId, PageId, Option<Pt>)>,
}

/// Sort key of a tag: prefix, number, text.
fn tag_key(t: &str) -> (String, u64, String) {
    let (p, n) = ecad_model::naming::tag::parse(t).unwrap_or_else(|| (ecad_model::naming::tag::key(t), 0));
    (p, n, t.to_string())
}

/// What a BOM entry belongs to: a device (or strip), a loose part (an
/// item), or what a panel layout draws (an enclosure, a rail or trunking run). Devices sort first;
/// everything else is an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    /// A device's main part (line 0) or one of its part lines.
    Device(DeviceId),
    /// An item: a loose part, always line 0.
    Loose(LoosePartId),
    /// An enclosure, by its own part, one piece.
    Enclosure(EnclosureId),
    /// A drawn rail or trunking run, by its part, its cut length in metres.
    PanelItem(PanelItemId),
    /// The gland at one end of a cable, by its gland type's part, one piece.
    Gland(CableId, crate::cables::Side),
    /// The ferrules on the wires of one wire type, or of one size, by the first of those wires.
    Ferrules(WireId),
}

impl Owner {
    /// The device, when it is one.
    pub fn device(self) -> Option<DeviceId> {
        match self {
            Owner::Device(c) => Some(c),
            Owner::Loose(_) | Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) | Owner::Ferrules(_) => None,
        }
    }

    /// The loose part, when it is one.
    pub fn loose(self) -> Option<LoosePartId> {
        match self {
            Owner::Loose(l) => Some(l),
            Owner::Device(_) | Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) | Owner::Ferrules(_) => None,
        }
    }
}

/// What the words about a device with no tag call it, as [`crate::devices::tags::tag_words`] does.
pub(crate) const UNTAGGED: &str = "(no tag)";

/// The key a BOM row is grouped by: one part is one manufacturer's one part number, in upper or lower case, whatever each
/// device calls it, and one unit (pieces and metres never add up). With no manufacturer to tell two
/// parts with one number apart, the description must agree too; an entry with no part number is a group of its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PartKey(String, String, String, Option<(Owner, u8)>, Counts, Section);

/// What a quantity counts: pieces, metres, or pieces of one stock length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Counts {
    Pieces,
    Metres,
    Stock(Qty),
}

impl PartKey {
    /// The same part, but a row of its own for entry `own` (the nested layout's device rows).
    fn alone(&self, own: (Owner, u8)) -> PartKey {
        PartKey(self.0.clone(), self.1.clone(), self.2.clone(), Some(own), self.4, self.5)
    }

    /// The key of what `manufacturer` sells as `manufacturer_part_no`, in `section`; `None` with no part number.
    fn of(
        manufacturer: &Option<String>, manufacturer_part_no: &Option<String>, description: &Option<String>, counts: Counts, section: Section,
    ) -> Option<PartKey> {
        let number = same_text(Some(manufacturer_part_no.as_deref()?));
        let manufacturer = same_text(manufacturer.as_deref());
        let described = if manufacturer.is_empty() { lower(description) } else { String::new() };
        Some(PartKey(manufacturer, number, described, None, counts, section))
    }
}

impl Counts {
    fn of(metres: bool, stock: Option<Qty>) -> Counts {
        match (stock, metres) {
            (Some(length), _) => Counts::Stock(length),
            (None, true) => Counts::Metres,
            (None, false) => Counts::Pieces,
        }
    }
}

/// The section of the BOM a part listed so is in; `None` when it is on none.
fn section_of(on: OnBom) -> Option<Section> {
    match on {
        OnBom::Listed => Some(Section::Parts),
        OnBom::Consumables => Some(Section::Consumables),
        OnBom::LeftOut => None,
    }
}

/// How a manufacturer, a part number or a description is compared, everywhere a part is: `P-1` and `p-1` are one.
pub(crate) fn same_text(v: Option<&str>) -> String {
    v.unwrap_or("").trim().to_lowercase()
}

fn lower(v: &Option<String>) -> String {
    same_text(v.as_deref())
}

/// One BOM entry, a line of a part set or an item.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What the part is on its device; `None` for what is on none (an item, an enclosure, a drawn run).
    pub role: Option<Role>,
    /// The device or the loose part it lists.
    pub owner: Owner,
    /// 0 for a device's main part or an item, else the part line.
    pub line: u8,
    /// The device's tag (empty for an item, and for a device that has none).
    pub tag: String,
    /// An item's tags: a loose item's own, or the cable it is on (a gland's); empty for anything else.
    pub spans: Vec<String>,
    pub location: Option<String>,
    pub description: Option<String>,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not its device's or its symbol's.
    pub described: bool,
    pub manufacturer: Option<String>,
    pub manufacturer_part_no: Option<String>,
    pub supplier_part_no: Option<String>,
    pub supplier: Option<String>,
    /// The web address of its datasheet, and of the company's own place for it.
    pub datasheet: Option<String>,
    pub link: Option<String>,
    /// The sizes it is sold in.
    pub pack_size: PackSizes,
    /// A device's main part: its set rating fields as shown, by field word.
    pub ratings: Vec<(&'static str, String)>,
    /// Per device, or per sub-item when `for` names some.
    pub qty: Qty,
    pub metres: bool,
    /// The section of the BOM it is listed in.
    pub section: Section,
    /// The length one piece is sold in: `qty`, a length, is one cut from it.
    pub stock: Option<Qty>,
    pub kit: Option<String>,
    /// The sub-items `for` names that the device has, in `for` order.
    pub subs: Vec<String>,
    /// The sub-items `for` names that the device does not have (counted 0).
    pub missing: Vec<String>,
}

/// What a part is on its device: which of its lines, and what an accessory is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// The device's main part, a terminal, or a connector half's own part.
    Main,
    /// An accessory, and its type when one was chosen.
    Accessory(Option<PartType>),
}

impl Role {
    /// Its words: a built-in's are translated when shown, a name somebody typed is not.
    pub fn said(&self) -> Sentence {
        match self {
            Role::Main => Sentence::new(MAIN_PART),
            Role::Accessory(None) => Sentence::new(ACCESSORY),
            Role::Accessory(Some(PartType::Custom(name))) => Sentence::subject(name.as_str()),
            Role::Accessory(Some(kind)) => Sentence::new(kind.label().unwrap_or(ACCESSORY)),
        }
    }
}

/// An entry's place in its row: tagged entries by tag, then items by description and part number.
pub(crate) type EntrySort = (bool, (String, u64, String), Owner, u8);

impl Entry {
    /// Whether it is an item (anything but a device: a loose part, an enclosure, a drawn run).
    pub fn is_item(&self) -> bool {
        !matches!(self.owner, Owner::Device(_))
    }
    /// Its grouping key. Drawn runs and enclosures with no part number group by their manufacturer and description
    /// (`DIN rail TS35 × 7.5`), so their lengths still add up, and so do glands of one manufacturer and size, and ferrules; any other entry
    /// with none is alone.
    pub(crate) fn part_key(&self) -> PartKey {
        let counts = Counts::of(self.metres, self.stock);
        PartKey::of(&self.manufacturer, &self.manufacturer_part_no, &self.description, counts, self.section).unwrap_or_else(|| {
            let own = match self.owner {
                Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) | Owner::Ferrules(_) => None,
                Owner::Device(_) | Owner::Loose(_) => Some((self.owner, self.line)),
            };
            PartKey(lower(&self.manufacturer), String::new(), lower(&self.description), own, counts, self.section)
        })
    }
    fn loc_key(&self) -> LocKey {
        LocKey { section: self.section, ..loc_key(self.location.as_deref()) }
    }
    /// The cuts it makes from its stock length: one per sub-item named, or one.
    fn cuts(&self) -> impl Iterator<Item = Qty> {
        std::iter::repeat_n(self.qty, if self.per_sub() { self.subs.len() } else { 1 })
    }
    pub(crate) fn sort(&self) -> EntrySort {
        if self.is_item() {
            (true, (lower(&self.description), 0, lower(&self.manufacturer_part_no)), self.owner, self.line)
        } else {
            (false, tag_key(&self.tag), self.owner, self.line)
        }
    }
    /// Whether it is listed with the Consumables.
    pub fn consumable(&self) -> bool {
        self.section == Section::Consumables
    }
    /// Whether its `for` names sub-items (its quantity is per sub-item).
    fn per_sub(&self) -> bool {
        !self.subs.is_empty() || !self.missing.is_empty()
    }
    /// The quantity it adds to its row: per sub-item named (only those the device has), or once;
    /// `None` on overflow.
    pub fn total(&self) -> Option<Qty> {
        if self.per_sub() { self.qty.checked_mul(self.subs.len()) } else { Some(self.qty) }
    }
    /// The tags it shows: `-K03`, or `-F01:1, -F01:2` for a `for` line; for an item, those of [`Entry::spans`].
    pub fn tags(&self) -> Vec<String> {
        if self.is_item() {
            return self.spans.clone();
        }
        if !self.per_sub() {
            return if self.tag.is_empty() { Vec::new() } else { vec![self.tag.clone()] };
        }
        self.subs.iter().map(|s| if self.tag.is_empty() { s.clone() } else { format!("{}:{s}", self.tag) }).collect()
    }
    /// The device it is for, in words: its tag, or that it has none.
    pub(crate) fn device_words(&self) -> String {
        if self.tag.is_empty() { UNTAGGED.to_string() } else { self.tag.clone() }
    }
}

/// A heading of the BOM by location, in order: the locations in tree order, no location (`?`) last, then the wires and
/// cables, then the Consumables' locations likewise.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LocKey {
    section: Section,
    unknown: bool,
    natural: Vec<Vec<(String, u64)>>,
    text: String,
}

impl LocKey {
    /// The location, when it has one.
    fn location(&self) -> Option<String> {
        (!self.unknown).then(|| self.text.clone())
    }
}

fn loc_key(v: Option<&str>) -> LocKey {
    match v {
        Some(t) => LocKey { section: Section::Parts, unknown: false, natural: locations::designations::tree_key(t), text: t.to_string() },
        None => LocKey { section: Section::Parts, unknown: true, natural: Vec::new(), text: String::new() },
    }
}

/// What orders wires by their number and cables by their tag: naturally, those with none last.
fn name_key(v: Option<&str>) -> (bool, Vec<(String, u64)>, &str) {
    (v.is_none(), v.map(locations::natural_key).unwrap_or_default(), v.unwrap_or_default())
}

/// One end of a wire as the report shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EndCell {
    /// `-K01:A1`, `24V >`; `None` for a loose end.
    pub name: Option<String>,
    /// The device's location; `None` with `device` set means the device has none.
    pub location: Option<String>,
    pub device: Option<DeviceId>,
    /// (page position, column, row) of the end, for the From/To order.
    pub order: (usize, u32, u32),
    /// The end is a continuation (a core chain's inner end).
    pub continuation: bool,
}

impl EndCell {
    /// The end as shown, in reference style `style`.
    pub fn text(&self, _style: ecad_model::ReferenceStyle) -> Option<String> {
        self.name.clone()
    }
}

/// One conductor as the wire report shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRow {
    pub conductor: WireId,
    pub wire_number: Option<String>,
    /// Whether it is given a wire number: false for a cable core while the project does not number cores
    /// (`wiring.number_cores`), which is named by its cable and core instead.
    pub takes_number: bool,
    /// Its two ends in the list's order (the end that sorts first is `from`).
    pub from: EndCell,
    pub to: EndCell,
    /// Whether `from` is the wire's end B (the ends were put in list order).
    pub ends_swapped: bool,
    pub cross_section: Option<String>,
    /// The colour as stored (IEC code or free text); the table writes it in the colour style.
    pub colour: Option<String>,
    pub potential: Option<String>,
    /// Its wire type (ID and name).
    pub wire_type: Option<(ecad_model::StyleRef, String)>,
    /// Where its type, its colour and its cross-section come from; none for one it does not have, and for a cable's core.
    pub taken: [Option<crate::styles::wire::WireFrom>; 3],
    /// What it buys, when its wire type has part numbers; none for a cable's core.
    pub part: Option<supply::WirePart>,
    /// Its run length as typed.
    pub length: Option<Qty>,
    /// The ferrule its wire type gives its size, by its part number, else what else is known of it; none for a cable's core.
    pub ferrule: Option<String>,
    /// The cable it is a core of, the terminal strip it is a wire bridge of or the busbar it is a run of.
    pub cable: String,
    /// Whether it is a core of a cable, which has its type, its ferrules and its number from no wire type.
    pub is_core: bool,
    /// What it is as a core of that cable; empty for any other wire.
    pub as_core: CoreCells,
    /// Its values of a wire's user fields.
    pub user: UserValues,
    /// The busbar it is a run of: no wire number, size, colour or cut length is asked of it.
    pub busbar: Option<DeviceId>,
    /// Where its first route's midpoint is; the table writes it in the reference style.
    pub page: Option<ecad_model::connectivity::derive::Place>,
    /// Where to go: the midpoint of its first route.
    pub go: Option<(PageId, Pt)>,
}

/// What a wire has as a core of its cable.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoreCells {
    /// The core, by its mark or its place in the cable.
    pub core: String,
    /// The core's cross-section and colour, where the cable gives them.
    pub size: Option<String>,
    pub colour: Option<String>,
    /// The cable's length in metres.
    pub length: Option<String>,
}

/// One cable as the cable report shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct CableRow {
    pub cable: CableId,
    pub tag: Option<String>,
    pub kind: Option<String>,
    /// Its type is values typed for it alone (**Custom**): nothing asks for the ones left blank.
    pub custom: bool,
    pub cores: usize,
    /// Each end's locations; none while a device there has none.
    pub from_location: Option<String>,
    pub to_location: Option<String>,
    /// Why one of them is `?`, if it is.
    pub location_reason: Option<String>,
    pub manufacturer: Option<String>,
    /// Its own description, else its part line's (its own or its cable type's).
    pub description: Option<String>,
    /// Its part number (the cable's own `manufacturer_part_no`).
    pub manufacturer_part_no: Option<String>,
    /// Its part line's words, its own or its cable type's.
    pub type_description: Option<String>,
    /// How the BOM counts it.
    pub buys: supply::CableBuys,
    pub length: Option<String>,
    pub go: Option<(PageId, Pt)>,
    /// How its members meet its core offer.
    pub count: crate::cables::cores::CoreCount,
    /// The first member of each core chain (one member per chain without
    /// continuations), in member order, for the over and twice go-tos.
    pub members: Vec<WireId>,
    /// Their stored core labels, in member order.
    pub member_cores: Vec<Option<String>>,
    /// The size of each of its cores that has a label and a size known, by the label in capitals.
    pub core_sizes: BTreeMap<String, String>,
    /// The last member of each core chain (its To), aligned with `members`.
    pub tails: Vec<WireId>,
    /// Per member, whether its wire runs From-last (its end B is the cable's From end).
    pub reversed: Vec<bool>,
    /// The devices and strips at its cores' From and To ends, with or without a location.
    pub from_devices: Vec<String>,
    pub to_devices: Vec<String>,
    /// Whether it is drawn (it has members or a representation); a cable built in
    /// Project ▸ Cables is not drawn until assigned.
    pub drawn: bool,
    /// Each end's planned function and location as shown (`=PUMP +CAB1`), from, to.
    pub planned: [Option<String>; 2],
    /// Each end's gland size, picked or chosen by the rule, from, to.
    pub glands: [Option<String>; 2],
    /// Its shield word, its own or its cable type's (`none` shown as absent).
    pub shield: Option<String>,
    pub user: UserValues,
}

impl CableRow {
    /// Whether no core of it ends at a device: it shows the ends it was planned with.
    pub(crate) fn is_planned(&self) -> bool {
        self.from_location.is_none() && self.to_location.is_none() && self.from_devices.is_empty() && self.to_devices.is_empty()
    }
}

impl CableRow {
    /// The Cores cell: the offered count, else the member count (a drain is no core of the count).
    pub fn core_total(&self) -> usize {
        self.count.offer.as_ref().map_or(self.cores.saturating_sub(self.drains().count()), Vec::len)
    }

    /// The members that are its drain.
    fn drains(&self) -> impl Iterator<Item = usize> {
        self.count.drains.iter().copied().filter(|i| *i < self.members.len())
    }

    /// Its cores as every list of them has them: the offer's, in order, the drain, then those over the offer; every member
    /// where the offer is unknown. Each with the member on it (none: spare), its label and what it is.
    pub fn core_list(&self) -> Vec<(Option<usize>, Option<String>, CoreState)> {
        let stored = |i: usize| self.member_cores.get(i).cloned().flatten();
        let Some(offer) = &self.count.offer else {
            let state = |i| if self.count.drains.contains(&i) { CoreState::Drain } else { CoreState::Used };
            return (0..self.members.len()).map(|i| (Some(i), stored(i), state(i))).collect();
        };
        let at: BTreeMap<&str, usize> = self.count.matched.iter().enumerate().filter_map(|(i, m)| Some((m.as_deref()?, i))).collect();
        let drains: BTreeSet<String> = self.drains().filter_map(stored).map(|l| l.trim().to_ascii_uppercase()).collect();
        let offered = offer.iter().filter_map(|label| match at.get(label.as_str()) {
            Some(i) => Some((Some(*i), Some(label.clone()), CoreState::Used)),
            // One of the offer's own ticked as the drain is listed once.
            None if drains.contains(&label.to_ascii_uppercase()) => None,
            None => Some((None, Some(label.clone()), CoreState::Spare)),
        });
        let drain = self.drains().map(|i| (Some(i), stored(i), CoreState::Drain));
        let over = self.count.over.iter().map(|i| (Some(*i), stored(*i), CoreState::Over));
        offered.chain(drain).chain(over).collect()
    }
}

ecad_model::word_enum! {
    /// BOM grouping.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Group {
        #[default]
        Location,
        Part,
    }
}

/// A value of a BOM row whose entries each give their own: shown only when they all agree.
#[derive(Debug, Clone, PartialEq)]
pub enum Agreed {
    /// Every entry of the row has this value.
    All(String),
    /// The entries differ (another value, or none): which entry has which, in words, such as
    /// `Article numbers differ: A-0110 (-K03, -K04), A-0111 (-K05).`
    Differ(String),
}

impl Agreed {
    /// The cell's text: the shared value, or `?` when the entries differ.
    pub fn text(&self) -> &str {
        match self {
            Agreed::All(v) => v,
            Agreed::Differ(_) => "?",
        }
    }

    /// The value `values` share, each with whose it is; which have which when they differ, `label` naming the field.
    pub(crate) fn of<'v>(values: impl Iterator<Item = (Option<&'v str>, String)>, label: &str) -> Option<Agreed> {
        /// Most names said for one value.
        const NAMED: usize = 4;
        let mut groups: Vec<(Option<&str>, Vec<String>)> = Vec::new();
        for (v, who) in values {
            match groups.iter_mut().find(|(x, _)| *x == v) {
                Some((_, w)) => {
                    if !w.contains(&who) {
                        w.push(who);
                    }
                }
                None => groups.push((v, vec![who])),
            }
        }
        match groups.as_slice() {
            [] | [(None, _)] => None,
            [(Some(v), _)] => Some(Agreed::All((*v).to_string())),
            _ => {
                let parts: Vec<String> = groups
                    .iter()
                    .map(|(v, who)| {
                        let mut names: Vec<&str> = who.iter().take(NAMED).map(String::as_str).collect();
                        if who.len() > NAMED {
                            names.push("…");
                        }
                        format!("{} ({})", v.unwrap_or("none"), names.join(", "))
                    })
                    .collect();
                Some(Agreed::Differ(format!("{label} differs: {}.", parts.join(", "))))
            }
        }
    }

    /// [`Agreed::both`] of a field that may be left blank: a row without it takes the other's.
    fn given(a: Option<Agreed>, a_tags: &[String], b: Option<Agreed>, b_tags: &[String], label: &str) -> Option<Agreed> {
        match (a, b) {
            (Some(a), Some(b)) => Agreed::both(Some(a), a_tags, Some(b), b_tags, label),
            (a, b) => a.or(b),
        }
    }

    /// The value two rows of one part share, `a` of the devices `a_tags` and `b` of `b_tags`, or which have which.
    fn both(a: Option<Agreed>, a_tags: &[String], b: Option<Agreed>, b_tags: &[String], label: &str) -> Option<Agreed> {
        if a == b && !matches!(a, Some(Agreed::Differ(_))) {
            return a;
        }
        let head = format!("{label} differs: ");
        let of = |tags: &[String]| if tags.is_empty() { UNTAGGED.to_string() } else { tags.join(", ") };
        let words = |v: &Option<Agreed>, tags: &[String]| match v {
            Some(Agreed::Differ(w)) => w.trim_start_matches(&head).trim_end_matches('.').to_string(),
            other => format!("{} ({})", other.as_ref().map_or("none", Agreed::text), of(tags)),
        };
        Some(Agreed::Differ(format!("{head}{}, {}.", words(&a, a_tags), words(&b, b_tags))))
    }
}

/// One BOM row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BomRow {
    /// By location: the location (`None`: `?`). By part: `+CP1 ×2, +FIELD ×1`.
    pub location: Option<String>,
    /// A count, or metres when `metres`.
    pub qty: Qty,
    pub metres: bool,
    /// The section of the BOM it is listed in.
    pub section: Section,
    /// The part is bought in pieces of one length and cut: `qty` counts the pieces.
    pub stock: Option<cuts::Stock>,
    /// The sum overflowed (never a panic): `qty` is its last good value, flagged.
    pub overflow: bool,
    pub tags: Vec<String>,
    pub devices: Vec<DeviceId>,
    /// Its part's own words, else what every device in it says ([`Words`]); `None` when they say different things.
    pub description: Option<String>,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not a device's or a default.
    pub described: bool,
    pub manufacturer: Option<String>,
    pub manufacturer_part_no: Option<String>,
    /// How each line of a row of several writes the part; empty for a row of one line.
    pub words: Vec<Words>,
    /// The supplier part number: the one all its entries share, or which entries differ; `None` when
    /// no entry has one.
    pub article: Option<Agreed>,
    /// The supplier: the one all its entries share, or which entries differ; `None` when no entry has one.
    pub supplier: Option<Agreed>,
    /// The web address of the part's datasheet: the one its entries share, those with none left out, or which differ.
    pub datasheet: Option<Agreed>,
    /// The web address of the company's own place for the part, the same way.
    pub link: Option<Agreed>,
    /// Every size its entries say the part is sold in.
    pub pack_size: PackSizes,
    /// A wire's or a cable's row: which.
    pub supply: Option<supply::Supply>,
    /// Which row of the BOM it is, for its Order qty; `None` for a line under its device, and for a row with no number
    /// and nothing said to know it by.
    pub id: Option<BomRowId>,
    /// What a person decided about its Order qty.
    pub order: Option<OrderQty>,
    /// Per rating field word any of its entries has: the value all of them share, or which differ.
    pub ratings: Vec<(&'static str, Agreed)>,
    /// The entries counted, `(component, line)`; empty for strip terminal and
    /// accessory rows.
    pub entries: Vec<(Owner, u8)>,
    /// The cables a row of the cables bought counts.
    pub cables: Vec<CableId>,
    /// What the part is on the devices it is for, each once: the main part here, a spare there.
    pub roles: BTreeSet<Role>,
    /// The row lists items only.
    pub item: bool,
    /// Nested layout: the part line this row lists under its device, and its kit.
    pub line: Option<u8>,
    pub kit: Option<String>,
    /// The accessory a strip's row counts (`end_stop`, `jumper_bar`…); `None` for devices
    /// and terminals.
    pub accessory: Option<StripPart>,
    /// Its Item numbers on the BOM page, once numbered ([`kept::ReportModels::bom_table_numbered`]).
    pub items: Vec<usize>,
}

/// How one line of a BOM row writes the part it buys.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    manufacturer: Option<String>,
    manufacturer_part_no: Option<String>,
    description: Option<String>,
    worked: Option<Sentence>,
    /// Whether `description` is the part's own words.
    described: bool,
}

/// The spelling most of `v` have, the first of those as common.
fn most<'a>(v: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for s in v {
        match seen.iter_mut().find(|(x, _)| *x == s) {
            Some((_, n)) => *n += 1,
            None => seen.push((s, 1)),
        }
    }
    let top = seen.iter().map(|(_, n)| *n).max()?;
    seen.iter().find(|(_, n)| *n == top).map(|(s, _)| (*s).to_string())
}

/// The word people read for a quantity counted in pieces.
pub const EACH: &str = "each";
/// A part line under its device.
const NESTED: &str = "  \u{21b3} {description}";

impl BomRow {
    /// The web addresses of its part, its datasheet and its link; none where its entries differ.
    pub fn web_addresses(&self) -> [Option<ecad_model::naming::web::WebAddress>; 2] {
        [&self.datasheet, &self.link].map(|a| match a {
            Some(Agreed::All(a)) => ecad_model::naming::web::WebAddress::new(a).ok(),
            Some(Agreed::Differ(_)) | None => None,
        })
    }

    /// Whether it counts something `other` counts, so the two are the same row of two parts lists: a part line of a device,
    /// a cable, wire of one size and colour, or terminals and accessories of the same strip that buy one part.
    pub fn counts_same(&self, other: &BomRow) -> bool {
        if !self.entries.is_empty() || !other.entries.is_empty() {
            return self.entries.iter().any(|e| other.entries.contains(e));
        }
        if !self.cables.is_empty() || !other.cables.is_empty() {
            return self.cables.iter().any(|c| other.cables.contains(c));
        }
        if self.supply.is_some() || other.supply.is_some() {
            return self.supply == other.supply && self.part_key() == other.part_key();
        }
        let strip = self.devices.is_empty() || self.devices.iter().any(|d| other.devices.contains(d));
        strip && self.accessory == other.accessory && self.part_key() == other.part_key()
    }

    /// The part it buys ([`PartKey::of`]).
    fn part_key(&self) -> Option<PartKey> {
        let counts = Counts::of(self.metres, self.stock.as_ref().map(|s| s.length));
        PartKey::of(&self.manufacturer, &self.manufacturer_part_no, &self.description, counts, self.section)
    }

    /// The heading it is listed under by location.
    fn loc_key(&self) -> LocKey {
        LocKey { section: self.section, ..loc_key(self.location.as_deref()) }
    }

    /// Whether it is listed with the Consumables.
    pub fn consumable(&self) -> bool {
        self.section == Section::Consumables
    }

    /// Which row of the BOM it is, listed in `group`.
    fn row_id(&self, group: BomGroup) -> Option<BomRowId> {
        // A text of a file past the bounds names no row.
        let text = |v: &Option<String>| v.as_deref().and_then(|t| ecad_model::objects::bom::RowText::new(&t.trim().to_lowercase()).ok());
        let counts = match (&self.stock, self.metres) {
            (Some(s), _) => RowCounts::Lengths(ecad_model::objects::loose_part::Qty(s.length.0)),
            (None, true) => RowCounts::Metres,
            (None, false) => RowCounts::Pieces,
        };
        let manufacturer = text(&self.manufacturer);
        let part = match (text(&self.manufacturer_part_no), &self.supply) {
            (Some(manufacturer_part_no), Some(supply::Supply::Wire { size, colour })) => {
                RowPart::Wire { manufacturer, manufacturer_part_no, size: text(size), colour: text(colour) }
            }
            // With no manufacturer the description tells two parts of one number apart.
            (Some(manufacturer_part_no), _) => {
                let description = if manufacturer.is_none() { text(&self.description) } else { None };
                RowPart::Number { manufacturer, manufacturer_part_no, description, counts }
            }
            // Wire of no part: by its size and colour, whatever its metres are.
            (None, Some(supply::Supply::Wire { size, colour })) => {
                let words: Vec<&str> = ["wire"].into_iter().chain([size, colour].into_iter().filter_map(Option::as_deref)).collect();
                RowPart::Drawn { manufacturer, description: text(&Some(words.join(" ")))?, counts }
            }
            (None, Some(supply::Supply::Cable(k))) => RowPart::Of { owner: RowOwner::Cable(*k), description: None },
            (None, _) => match self.entries.first() {
                Some((Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) | Owner::Ferrules(_), _)) => {
                    RowPart::Drawn { manufacturer, description: text(&self.description)?, counts }
                }
                Some((Owner::Loose(i), _)) => RowPart::Of { owner: RowOwner::Item(*i), description: None },
                Some((Owner::Device(c), 0)) => RowPart::Of { owner: RowOwner::Device(*c), description: None },
                // One of several lines of its device, terminal types of its strip, or halves of its connector.
                _ => RowPart::Of { owner: RowOwner::Device(*self.devices.first()?), description: Some(text(&self.description)?) },
            },
        };
        Some(BomRowId { section: self.section, group, part })
    }

    /// Whether it is the whole project's and at no location: the wires and cables, and the ferrules on the wires.
    pub(crate) fn nowhere(&self) -> bool {
        let ferrules = !self.entries.is_empty() && self.entries.iter().all(|(o, _)| matches!(o, Owner::Ferrules(_)));
        self.section == Section::WiresAndCables || ferrules
    }

    /// What it is called in a sentence: its part number, else its description.
    pub fn name(&self) -> String {
        self.manufacturer_part_no.clone().or_else(|| self.description.clone()).unwrap_or_else(|| "a part with no number".into())
    }

    /// Its Qty as an order is typed for it.
    pub fn total(&self) -> Option<Total> {
        if self.no_qty() { None } else { Total::new(self.qty.0) }
    }

    /// The sizes it is ordered in, smallest first: 1, singly, while none is known.
    fn sizes(&self) -> Vec<Pack> {
        if self.pack_size.is_empty() { vec![Pack::MIN] } else { self.pack_size.sizes().collect() }
    }

    /// The size it is ordered in: the one picked, while the part comes in it, else the smallest.
    fn size(&self) -> Pack {
        let sizes = self.sizes();
        let picked = match &self.order {
            Some(OrderQty::PacksOf(size)) => sizes.iter().find(|s| *s == size),
            _ => None,
        };
        picked.or(sizes.first()).copied().unwrap_or(Pack::MIN)
    }

    /// The whole packs of `size` that cover its Qty: `3 packs of 5`, `2 \u{d7} 100 m`; its Qty when bought singly.
    fn in_packs(&self, size: Pack) -> Sentence {
        if size == Pack::MIN || self.qty.0 == 0 {
            return Sentence::subject(self.qty_text());
        }
        match (self.qty.0.div_ceil(1000 * u64::from(size.get())), self.metres) {
            (n, true) => Sentence::subject(format!("{n} \u{d7} {size} m")),
            (1, false) => Sentence::new("1 pack of {size}").with("size", size.to_string()),
            (n, false) => Sentence::new("{n} packs of {size}").with("n", n).with("size", size.to_string()),
        }
    }

    /// The orders to pick from, one per size it comes in: the choice stored, and the words that say it now (`12 each`).
    /// None while its Qty is not known.
    pub fn order_choices(&self) -> Vec<(OrderQty, String)> {
        if self.total().is_none() {
            return Vec::new();
        }
        let words = |size: Pack| {
            let text = self.in_packs(size).english();
            if size == Pack::MIN && !self.metres && self.stock.is_none() { format!("{text} {EACH}") } else { text }
        };
        self.sizes().into_iter().map(|size| (OrderQty::PacksOf(size), words(size))).collect()
    }

    /// Which of its [`BomRow::order_choices`] its Order qty is; `None` for an order of the person's own.
    pub fn order_choice(&self) -> Option<OrderQty> {
        if self.own_order().is_some() { None } else { Some(OrderQty::PacksOf(self.size())) }
    }

    /// The order that `text`, typed on it, stands for: a pack size it comes in (`packs of 5`, or `3 packs of 5` when that
    /// is what covers its Qty), else the person's own. `None` when it is blank, too long, or 0.
    pub fn order_said(&self, text: &str) -> Option<OrderQty> {
        let bare = |t: &str| t.to_lowercase().replace('x', "\u{d7}").split_whitespace().collect::<String>();
        let t = bare(text);
        let names = |s: &Pack| t == format!("packsof{s}") || t == format!("packof{s}") || *s != Pack::MIN && t == bare(&self.in_packs(*s).english());
        if let Some(size) = self.sizes().into_iter().find(names) {
            return Some(OrderQty::PacksOf(size));
        }
        let amount = OrderAmount::parse(text, self.metres)?;
        Some(OrderQty::Typed(TypedOrder { amount, typed_for: self.total() }))
    }

    /// The order a person typed on it.
    pub fn own_order(&self) -> Option<&TypedOrder> {
        self.order.as_ref().and_then(OrderQty::typed)
    }

    /// The order typed on it, when its Qty is not the one that was typed for.
    pub fn order_changed(&self) -> Option<&TypedOrder> {
        self.own_order().filter(|o| o.typed_for != self.total())
    }

    /// The Order qty: the one typed, else the packs that cover its Qty.
    pub fn order_text(&self) -> String {
        self.ordered().english()
    }

    fn ordered(&self) -> Sentence {
        self.own_order().map_or_else(|| self.in_packs(self.size()), |o| Sentence::subject(o.amount.text(self.metres)))
    }

    /// The Order qty as it prints: one typed for another Qty says for which.
    pub fn order_printed(&self) -> Sentence {
        let order = self.ordered();
        match self.order_changed().map(|o| o.typed_for) {
            None => order,
            Some(None) => Sentence::new("{order} (typed with no Qty)").with("order", order),
            Some(Some(q)) => {
                Sentence::new("{order} (typed for {qty})").with("order", order).with("qty", format!("{q}{}", if self.metres { " m" } else { "" }))
            }
        }
    }

    /// How its lines write the part.
    fn words(&self) -> Vec<Words> {
        if !self.words.is_empty() {
            return self.words.clone();
        }
        let (manufacturer, manufacturer_part_no) = (self.manufacturer.clone(), self.manufacturer_part_no.clone());
        vec![Words {
            manufacturer,
            manufacturer_part_no,
            description: self.description.clone(),
            worked: self.worked.clone(),
            described: self.described,
        }]
    }

    /// Writes the part as its lines do: the manufacturer and part number as most of them spell it, and the part's own
    /// description, else the one all of them give.
    fn worded(&mut self, words: Vec<Words>) {
        self.manufacturer = most(words.iter().filter_map(|w| w.manufacturer.as_deref()));
        self.manufacturer_part_no = most(words.iter().filter_map(|w| w.manufacturer_part_no.as_deref()));
        let own = most(words.iter().filter(|w| w.described).filter_map(|w| w.description.as_deref()));
        self.described = own.is_some();
        self.description = own.or_else(|| {
            let said = || words.iter().filter_map(|w| w.description.as_deref());
            let one = said().map(str::to_lowercase).collect::<BTreeSet<_>>().len() == 1;
            one.then(|| most(said())).flatten()
        });
        self.worked = words.iter().find(|w| w.description == self.description).and_then(|w| w.worked.clone());
        self.words = words;
    }

    /// Takes in `r`, a row that buys the same part: the quantities add up (the cuts of a stock length are planned again,
    /// all together), and a value the two do not share is `?`.
    fn take_in(&mut self, r: BomRow) {
        self.cables.extend(r.cables.iter().copied());
        let mut words = self.words();
        words.extend(r.words());
        self.worded(words);
        if let (Some(a), Some(b)) = (&mut self.stock, r.stock) {
            *a = cuts::Stock::new(a.length, a.saw, a.cuts.iter().copied().chain(b.cuts).collect());
            self.qty = Qty::count(a.pieces());
        } else {
            match self.qty.checked_add(r.qty) {
                Some(q) => self.qty = q,
                None => self.overflow = true,
            }
        }
        self.overflow |= r.overflow;
        self.article = Agreed::both(self.article.take(), &self.tags, r.article, &r.tags, FieldId::PartOrderCode.label());
        self.supplier = Agreed::both(self.supplier.take(), &self.tags, r.supplier, &r.tags, FieldId::PartSupplier.label());
        self.datasheet = Agreed::given(self.datasheet.take(), &self.tags, r.datasheet, &r.tags, DATASHEET);
        self.link = Agreed::given(self.link.take(), &self.tags, r.link, &r.tags, LINK);
        let words: BTreeSet<&'static str> = self.ratings.iter().chain(&r.ratings).map(|(w, _)| *w).collect();
        let of = |v: &[(&'static str, Agreed)], w: &str| v.iter().find(|(x, _)| *x == w).map(|(_, a)| a.clone());
        self.ratings = words
            .into_iter()
            .filter_map(|w| {
                let label = bom::rating_column_label(w);
                Some((w, Agreed::both(of(&self.ratings, w), &self.tags, of(&r.ratings, w), &r.tags, label)?))
            })
            .collect();
        self.tags.extend(r.tags);
        self.tags.sort_by(|a, b| locations::natural_key(a).cmp(&locations::natural_key(b)).then(a.cmp(b)));
        self.tags.dedup();
        for c in r.devices {
            if !self.devices.contains(&c) {
                self.devices.push(c);
            }
        }
        self.entries.extend(r.entries);
        self.roles.extend(r.roles);
        self.item &= r.item;
        self.pack_size.add(&r.pack_size);
        if self.accessory != r.accessory {
            self.accessory = None;
        }
    }

    /// Its Part type cell: what the part is on its devices, each once.
    pub fn part_type_said(&self) -> Sentence {
        let mut roles = self.roles.iter().map(Role::said);
        match (roles.next(), roles.next()) {
            (None, _) => Sentence::none(),
            (Some(one), None) => one,
            (Some(a), Some(b)) => Sentence::subject(crate::checks::Fill::Saids([a, b].into_iter().chain(roles).collect())),
        }
    }

    /// What its quantity counts: `m`, a stock length (`length of 2 m`), else `each`, on the page and in the CSV alike.
    pub fn unit_said(&self) -> Sentence {
        match &self.stock {
            Some(s) => Sentence::new("length of {length} m").with("length", s.length.to_string()),
            None if self.metres => Sentence::subject("m"),
            None => Sentence::new(EACH),
        }
    }

    /// The Qty cell as the window and the BOM page show it: `4`, `5.6 m`, `2 × 2 m` (two pieces of 2 m).
    pub fn qty_text(&self) -> String {
        if self.no_qty() {
            String::new()
        } else if let Some(s) = &self.stock {
            format!("{} \u{d7} {} m", self.qty, s.length)
        } else if self.metres {
            format!("{} m", self.qty)
        } else {
            self.qty.to_string()
        }
    }

    /// Wire and cable whose length is not known have no Qty (an empty cell, never "0 m"); the description says so. Nor has a busbar
    /// bought in metres that lies on no panel.
    pub fn no_qty(&self) -> bool {
        self.qty.0 == 0
    }

    /// Its description; empty when its devices say different things, `None` when nothing gives it one.
    pub fn description_said(&self) -> Option<String> {
        self.description.clone().or_else(|| (self.words.len() > 1).then(String::new))
    }

    /// Its description as words: what a person typed as it is, what ECAD worked out to be translated.
    fn description_words(&self) -> Sentence {
        self.worked.clone().unwrap_or_else(|| Sentence::subject(self.description_said().unwrap_or_default()))
    }

    /// The Description as shown: a nested line indented with `\u{21b3}` and its kit.
    pub fn description_shown(&self) -> Sentence {
        let d = self.description_words();
        match (self.line, &self.kit) {
            (Some(_), Some(k)) => Sentence::new("  \u{21b3} {description} (kit: {kit})").with("description", d).with("kit", k.as_str()),
            (Some(_), None) => Sentence::new(NESTED).with("description", d),
            _ => d,
        }
    }
}

/// What a BOM table shows beside its usual columns: the columns of the ready-made parts list, and its lines (`bom.lines`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BomView {
    pub article: bool,
    /// Whether its Datasheet and its Link column show.
    pub datasheet: bool,
    pub link: bool,
    /// Whether its Part type column shows.
    pub part_type: bool,
    /// The rating columns: field words, in order.
    pub ratings: Vec<&'static str>,
    /// The user field columns, one for each name: a field that has it.
    pub user: Vec<FieldId>,
    pub nested: bool,
    /// How it is made: the order, and the cables and wires it lists.
    pub setup: bom::Setup,
}

impl BomView {
    /// The project's own.
    pub fn of(doc: &Document) -> BomView {
        use ecad_model::objects::report::{Lists, PARTS_LIST, PartColumn, report};
        let columns: Vec<PartColumn> = match report(doc, PARTS_LIST).map(|r| r.into_owned().lists) {
            Some(Lists::Parts(c)) => c.columns.iter().map(|c| c.field).collect(),
            _ => Vec::new(),
        };
        let has = |c| columns.contains(&c);
        let mut names = std::collections::BTreeSet::new();
        let mut named = |f: &FieldId| crate::required_fields::name_of(doc, *f).is_some_and(|n| names.insert(n.to_lowercase()));
        BomView {
            article: has(PartColumn::Supplier) || has(PartColumn::SupplierPartNo),
            datasheet: has(PartColumn::Datasheet),
            link: has(PartColumn::Link),
            part_type: has(PartColumn::PartType),
            ratings: columns.iter().filter_map(|c| c.rating()).collect(),
            user: columns.iter().filter_map(|c| c.user_field()).filter(|f| named(f)).collect(),
            nested: bom::lines_nested(doc),
            setup: bom::Setup::of(doc),
        }
    }
}

/// The rows of a report, as text cells for tables, CSV and generated pages.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<Cell>>,
    /// Per column, the name the project shows its field by when a level renamed it (Settings ▸ Checks);
    /// shorter than `headers`, or `None`, where the column keeps its own header. Shown in place of the
    /// header by the app and the CSV ([`Table::heading`]); `headers` stays the column's identity.
    pub names: Vec<Option<String>>,
    /// Per column, the unit its cells are numbers of ([`ReportColumn::unit`]); shorter than `headers`, or `None`, where
    /// they are text.
    pub units: Vec<Option<&'static str>>,
}

/// One cell: its text and, when flagged (`?`), why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cell {
    pub text: String,
    pub flag: Option<String>,
    /// The words of `text`, when they are ECAD's own: they print in the drawing language ([`crate::language::Language::table`]).
    pub said: Option<Sentence>,
    /// Its column does not apply to its row: `text` is [`NOT_APPLICABLE`], and it is no value to filter, sort, group or search by.
    pub not_applicable: bool,
}

/// What stands for the type of a wire or a cable that has none.
pub(crate) const NO_TYPE: &str = "(no type)";

impl Cell {
    pub fn ok(t: impl Into<String>) -> Cell {
        Cell { text: t.into(), ..Cell::default() }
    }
    /// `?`, and why.
    pub(crate) fn unknown(why: String) -> Cell {
        Cell { text: "?".into(), flag: Some(why), ..Cell::default() }
    }
    /// Its column does not apply to its row.
    pub(crate) fn not_applicable() -> Cell {
        Cell { text: NOT_APPLICABLE.into(), not_applicable: true, ..Cell::default() }
    }
    /// This cell, or that its column does not apply when it is blank and `lacks` says so.
    pub(crate) fn or_not_applicable(self, lacks: bool) -> Cell {
        if lacks && self.text.is_empty() { Cell::not_applicable() } else { self }
    }
    /// Its text as a value: empty where its column does not apply.
    pub fn value(&self) -> &str {
        if self.not_applicable { "" } else { &self.text }
    }
    /// The cells of several things in one, in order: `—` for one with nothing among others. All alike blank, or none that the
    /// column applies to, is said once.
    pub(crate) fn joined(mut cells: Vec<Cell>) -> Cell {
        match cells.as_slice() {
            [] => Cell::default(),
            [_] => cells.remove(0),
            all if all.iter().all(|c| c.not_applicable) => Cell::not_applicable(),
            all if all.iter().all(|c| c.value().is_empty()) => Cell::default(),
            all => Cell::ok(all.iter().map(|c| if c.value().is_empty() { "\u{2014}" } else { c.value() }).collect::<Vec<_>>().join(", ")),
        }
    }
    /// Words of ECAD's own.
    pub(crate) fn said(s: Sentence) -> Cell {
        Cell { text: s.english(), said: Some(s), ..Cell::default() }
    }
    /// One word of ECAD's own, or nothing.
    pub(crate) fn word(english: &'static str) -> Cell {
        if english.is_empty() { Cell::default() } else { Cell::said(Sentence::new(english)) }
    }
    /// A value the row's entries must agree on: blank when none has one, `?` and flagged when
    /// they differ.
    fn agreed(v: Option<&Agreed>) -> Cell {
        match v {
            Some(Agreed::All(t)) => Cell::ok(t.clone()),
            Some(Agreed::Differ(why)) => Cell::unknown(why.clone()),
            None => Cell::ok(String::new()),
        }
    }
    fn opt(v: &Option<String>, why: impl FnOnce() -> String) -> Cell {
        match v {
            Some(t) => Cell::ok(t.clone()),
            None => Cell::unknown(why()),
        }
    }
}

impl Table {
    /// The heading column `i` is shown under: the project's name for its field, else its own header
    /// (an English key, translated where shown).
    pub fn heading(&self, i: usize) -> &str {
        match self.names.get(i) {
            Some(Some(n)) => n,
            _ => self.headers.get(i).copied().unwrap_or_default(),
        }
    }

    /// Whether column `i` shows a name the project gave (shown as typed, never translated).
    pub fn named(&self, i: usize) -> bool {
        matches!(self.names.get(i), Some(Some(_)))
    }

    /// The table with each of `columns`' fields that `names` renames shown by that name.
    pub(crate) fn with_names<C: ReportColumn>(mut self, columns: &[C], names: &BTreeMap<FieldId, String>) -> Table {
        self.names = columns.iter().map(|c| c.field().and_then(|f| names.get(&f).cloned())).collect();
        if self.names.iter().all(Option::is_none) {
            self.names.clear();
        }
        self
    }

    /// How many flagged cells.
    pub fn flagged(&self) -> usize {
        self.rows.iter().flatten().filter(|c| c.flag.is_some()).count()
    }

    /// A report table of `columns`, one row per item of `rows`, each cell from `cell`: the headers are the
    /// columns' and every row has one cell per column, in their order.
    pub(crate) fn of_columns<C: ReportColumn, R>(columns: &[C], rows: impl IntoIterator<Item = R>, mut cell: impl FnMut(C, &R) -> Cell) -> Table {
        Table {
            headers: columns.iter().map(|c| c.header()).collect(),
            rows: rows.into_iter().map(|r| columns.iter().map(|c| cell(*c, &r)).collect()).collect(),
            names: Vec::new(),
            units: columns.iter().map(|c| c.unit()).collect(),
        }
    }

    /// The table with the columns headed `counts` as numbers.
    pub(crate) fn with_counts(mut self, counts: &[&str]) -> Table {
        self.units = self.headers.iter().map(|h| counts.contains(h).then_some("")).collect();
        self
    }

    /// The table as an Excel sheet called `name`.
    pub fn sheet(&self, name: &str) -> crate::lists::xlsx::Sheet {
        use crate::lists::xlsx::{Sheet, Value};
        let value = |i: usize, c: &Cell| {
            let number = number_in(self.units.get(i).copied().flatten(), &c.text);
            number.map_or_else(|| Value::Text(c.text.clone()), |(n, u)| Value::Number(n, u))
        };
        Sheet {
            name: name.to_string(),
            headings: (0..self.headers.len()).map(|i| self.heading(i).to_string()).collect(),
            rows: self.rows.iter().map(|r| r.iter().enumerate().map(|(i, c)| value(i, c)).collect()).collect(),
        }
    }
}

/// The number `text` reads in a column of `unit`, and that unit; none for a column of words, or a value with another unit.
pub fn number_in(unit: Option<&'static str>, text: &str) -> Option<(f64, &'static str)> {
    let unit = unit.filter(|_| text.starts_with(|c: char| c.is_ascii_digit()))?;
    Some((text.strip_suffix(unit).unwrap_or(text).trim_end().parse().ok()?, unit))
}

/// A column of a report table, by what it shows (the wire report's `WireColumn`, the cable report's
/// `CableColumn`, the BOM's `BomColumn`). One list of them makes a table's headers and cells
/// ([`Table::of_columns`]) and its rows' keys for an agent ([`rows`]).
pub trait ReportColumn: Copy {
    /// The header: the table, the CSV and the app show it (unless the project renamed its field).
    fn header(self) -> &'static str;
    /// The field the column shows, whose display name (Settings ▸ Checks) it is headed by when one is given.
    fn field(self) -> Option<FieldId> {
        None
    }
    /// The key of its cell in an agent's JSON row.
    fn key(self) -> Cow<'static, str>;
    /// Whether the JSON row gives its cell as a number when the cell reads as one (a count, or metres).
    fn number(self) -> bool {
        false
    }
    /// The unit its cells are numbers of in a spreadsheet, empty for a count; `None` when they are text.
    fn unit(self) -> Option<&'static str> {
        self.number().then_some("")
    }
    /// Whether a list sorts its cells as numbers.
    fn sorts_as_number(self) -> bool {
        self.unit().is_some()
    }
}

/// Whether `s` is one of `subs`' names.
fn subs_has(subs: &bom::Subs, s: &str) -> bool {
    match subs {
        bom::Subs::None => false,
        bom::Subs::Fuses(v) => v.iter().any(|x| x == s),
        bom::Subs::Positions { all, .. } => all.iter().any(|x| x == s),
    }
}

/// The BOM rows of connector `c` (`devices`' only one), one per half that is bought and listed, each at its half's stored
/// location. A half is listed where it says, else where the connector's own part is (`on`).
fn connector_rows(halves: Vec<crate::connectors::HalfRow>, c: DeviceId, named: bool, on: OnBom) -> Vec<BomRow> {
    let row = |h: crate::connectors::HalfRow| {
        let section = section_of(h.part.on_bom.unwrap_or(on))?;
        Some(BomRow {
            location: h.location.value,
            section,
            qty: Qty(h.part.count().0),
            tags: if named { vec![h.tag] } else { Vec::new() },
            devices: vec![c],
            roles: BTreeSet::from([Role::Main]),
            description: h.description,
            worked: h.worked,
            described: h.described,
            manufacturer: clean(h.part.manufacturer()),
            manufacturer_part_no: clean(h.part.manufacturer_part_no()),
            article: clean(h.part.supplier_part_no()).map(Agreed::All),
            supplier: clean(h.part.supplier()).map(Agreed::All),
            datasheet: clean(h.part.datasheet()).map(Agreed::All),
            link: clean(h.part.link()).map(Agreed::All),
            pack_size: h.part.pack_size,
            ..BomRow::default()
        })
    };
    halves.into_iter().filter(|h| h.part.is_bought()).filter_map(row).collect()
}

/// A BOM row still to be put with the others that buy its part: the group it is listed in (a location, a function, …)
/// and, where one row serves several locations, how many of its entries each has.
struct Piece<K> {
    group: K,
    at: BTreeMap<LocKey, usize>,
    row: BomRow,
}

impl<K> Piece<K> {
    /// The row with its locations and their counts as its location: `+CP1 ×2, +FIELD ×1`.
    fn with_locations(self) -> BomRow {
        let words: Vec<String> = self.at.iter().map(|(k, n)| format!("{} \u{d7}{n}", if k.unknown { "?" } else { k.text.as_str() })).collect();
        BomRow { location: Some(words.join(", ")), ..self.row }
    }
}

/// One row per part in each group, whatever it is bought for (devices, a strip's terminals and accessories, connector
/// halves, items), each where its first piece stood. A row with no part number stays its own.
fn one_row_per_part<K: Ord + Clone>(pieces: impl IntoIterator<Item = Piece<K>>) -> Vec<Piece<K>> {
    let mut out: Vec<Piece<K>> = Vec::new();
    let mut place: BTreeMap<(K, PartKey), usize> = BTreeMap::new();
    for p in pieces {
        let Some(key) = p.row.part_key() else {
            out.push(p);
            continue;
        };
        let at = *place.entry((p.group.clone(), key)).or_insert(out.len());
        match out.get_mut(at) {
            Some(first) => {
                first.row.take_in(p.row);
                for (k, n) in p.at {
                    *first.at.entry(k).or_default() += n;
                }
            }
            None => out.push(p),
        }
    }
    out
}

/// The nested layout's half rows: one per location and part, each with its connectors and their halves' tags (each half's
/// part lines follow it). One with no part number stays its own.
fn group_halves(rows: impl Iterator<Item = BomRow>) -> Vec<(BomRow, Vec<(DeviceId, String)>)> {
    let mut groups: BTreeMap<(LocKey, Option<PartKey>, usize), (BomRow, Vec<(DeviceId, String)>)> = BTreeMap::new();
    for (i, r) in rows.enumerate() {
        let part = r.part_key();
        let own = if part.is_some() { 0 } else { i + 1 };
        let halves = r.devices.iter().copied().zip(r.tags.iter().cloned()).collect::<Vec<_>>();
        match groups.entry((loc_key(r.location.as_deref()), part, own)) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert((r, halves));
            }
            std::collections::btree_map::Entry::Occupied(mut e) => {
                let (row, of) = e.get_mut();
                row.take_in(r);
                of.extend(halves);
            }
        }
    }
    groups.into_values().collect()
}

/// The pages with a location box.
pub(crate) fn box_pages(doc: &Document) -> BTreeSet<PageId> {
    let boxes = doc.aids().iter().filter(|(_, a)| a.as_box().is_some());
    boxes.flat_map(|(id, _)| doc.representations_of(Subject::Aid(*id)).map(|(_, r)| r.page)).collect()
}

/// The cables wire `w` is a core of, each with its tag and the core.
pub(crate) fn cores_of_wire(doc: &Document, w: WireId) -> Vec<(CableId, String, String)> {
    doc.cables_of(w)
        .into_iter()
        .filter_map(|k| {
            let cable = doc.cables().get(&k)?;
            let i = cable.cores.iter().position(|m| m.wire() == Some(w))?;
            let core = cable.cores.get(i).and_then(|m| m.label_str().map(str::to_string)).unwrap_or_else(|| (i + 1).to_string());
            Some((k, cable.tag_shown().unwrap_or_else(|| "?".into()), core))
        })
        .collect()
}

/// What wire `w` has as a core: `cores` ([`cores_of_wire`]), named `core` together.
pub(crate) fn core_cells(doc: &Document, w: WireId, cores: &[(CableId, String, String)], core: String) -> CoreCells {
    let Some((k, cable)) = cores.first().and_then(|(k, ..)| Some((*k, doc.cables().get(k)?))) else { return CoreCells::default() };
    let member = cable.cores.iter().enumerate().find(|(_, m)| m.wire() == Some(w));
    let length = |k| crate::cables::read(doc, k, crate::cables::CableField::Length).as_deref().and_then(crate::cables::length_of);
    CoreCells {
        core,
        size: member.and_then(|(_, m)| crate::styles::cable::core_size(doc, cable, m)).map(|s| s.to_string()),
        colour: member.and_then(|(i, m)| crate::cables::colour_of_core(doc, k, i, m)),
        length: cores.iter().find_map(|(k, ..)| length(*k)).map(crate::cables::marks::metres),
    }
}

/// The size and colour of wire row `r`; one that is core `core` (its cable, its place there and the core) and has none of
/// its own has its cable's.
pub(crate) fn size_and_colour(
    doc: &Document, r: &WireRow, core: Option<(CableId, &ecad_model::Cable, usize, &ecad_model::Core)>,
) -> (Option<String>, Option<String>) {
    let size = || core.and_then(|(_, cable, _, m)| crate::styles::cable::core_size(doc, cable, m)).map(|s| s.to_string());
    let colour = || core.and_then(|(k, _, i, m)| crate::cables::colour_of_core(doc, k, i, m));
    (r.cross_section.clone().or_else(size), r.colour.clone().or_else(colour))
}

impl WireRow {
    /// Its cross-section: its own or its wire type's, else, for a core, the one its cable gives it.
    pub fn size(&self) -> Option<&String> {
        self.cross_section.as_ref().or(self.as_core.size.as_ref())
    }
}

/// A cable end as the schedule shows it: `+CP1 -X01`.
fn ends_text(location: &Option<String>, devices: &[String]) -> String {
    let mut parts: Vec<String> = location.iter().cloned().collect();
    parts.extend(devices.iter().cloned());
    parts.join(" ")
}

/// Whether the own part of `of`, a device, was taken off the BOM on purpose.
pub fn left_out(doc: &Document, of: Owner) -> bool {
    let part = match of {
        Owner::Device(d) => doc.devices().get(&d).and_then(|d| d.main.as_deref()),
        _ => None,
    };
    part.is_some_and(|p| p.on_bom == Some(ecad_model::objects::parts::OnBom::LeftOut))
}

/// A table as CSV: UTF-8 with a byte-order mark, comma separator, CRLF, RFC 4180 quoting. With
/// `excel_safe`, a cell starting with `=`, `+`, `-`, `@`, tab or CR (or the full-width `＝ ＋ － ＠`,
/// which Excel also reads as formulas) gets a leading `'`.
pub fn csv(t: &Table, excel_safe: bool) -> String {
    csv_guarding(t, |s| excel_safe && reads_as_formula(s))
}

/// Whether the file at `path` is an Excel workbook, by its name.
pub fn is_excel(path: &str) -> bool {
    std::path::Path::new(path.trim()).extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
}

/// Whether a spreadsheet reads the cell `s` as a formula: by how it starts.
pub fn reads_as_formula(s: &str) -> bool {
    s.starts_with(['=', '+', '-', '@', '\t', '\r', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}'])
}

/// Table `t` as CSV text, as [`csv`] writes it, with a `'` before each cell that `guard` picks, so that a spreadsheet takes it as text.
pub fn csv_guarding(t: &Table, guard: impl Fn(&str) -> bool) -> String {
    let cell = |s: &str| {
        let s = if guard(s) { format!("'{s}") } else { s.to_string() };
        if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let mut out = String::from("\u{feff}");
    out.push_str(&(0..t.headers.len()).map(|i| cell(t.heading(i))).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for r in &t.rows {
        out.push_str(&r.iter().map(|c| cell(&c.text)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// One cell of a report row as an agent reads it: a count, another number (metres), or text.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum CellValue {
    /// A count.
    Count(u64),
    /// Another number: metres.
    Number(f64),
    /// Text.
    Text(String),
}

/// A report row as an agent reads it: the row's own ids (`I`, one type per report), each cell under its
/// column's key (null: a flagged `?` cell), and the keys of its flagged cells.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Debug, Clone, PartialEq)]
pub struct Row<I> {
    /// What the row is about: its ids.
    #[serde(flatten)]
    pub ids: I,
    /// The keys of its flagged (`?`) cells.
    pub flags: Vec<String>,
    /// Each cell under its column's key; null for a flagged cell.
    #[serde(flatten)]
    pub cells: BTreeMap<String, Option<CellValue>>,
}

/// A table's rows as an agent reads them: each row with its `ids` (one per row, in order), then each cell
/// under its column's key, with the keys of its flagged cells (`?`, given as null) in `flags`.
///
/// # Errors
/// `t` is not a table of `columns` (another header, or a row with more or fewer cells), so no key would be
/// sure to name its cell, or `ids` is not one per row. A table made by [`Table::of_columns`] from the same
/// columns and the same report model always matches.
pub(crate) fn rows<C: ReportColumn, I>(t: &Table, columns: &[C], ids: Vec<I>) -> Result<Vec<Row<I>>, CmdError> {
    let headers_match = t.headers.len() == columns.len() && t.headers.iter().zip(columns).all(|(h, c)| *h == c.header());
    if !headers_match || t.rows.iter().any(|r| r.len() != columns.len()) {
        return Err(CmdError::refused(format!(
            "The report's columns ({}) do not match its table ({}); no rows were given.",
            columns.iter().map(|c| c.header()).collect::<Vec<_>>().join(", "),
            t.headers.join(", ")
        )));
    }
    if ids.len() != t.rows.len() {
        return Err(CmdError::refused(format!("The report has {} rows but {} rows of ids; no rows were given.", t.rows.len(), ids.len())));
    }
    let keys: Vec<(Cow<'static, str>, bool)> = columns.iter().map(|c| (c.key(), c.number())).collect();
    Ok(t.rows
        .iter()
        .zip(ids)
        .map(|(r, ids)| {
            let mut cells = BTreeMap::new();
            let mut flags = Vec::new();
            for ((k, number), c) in keys.iter().zip(r) {
                let v = match (c.flag.is_some(), number) {
                    (true, _) => None,
                    _ if c.not_applicable => Some(CellValue::Text(String::new())),
                    (false, true) => Some(match c.text.parse::<u64>() {
                        Ok(n) => CellValue::Count(n),
                        // Metres (`5.6`).
                        Err(_) => {
                            c.text.parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| CellValue::Text(c.text.clone()), CellValue::Number)
                        }
                    }),
                    (false, false) => Some(CellValue::Text(c.text.clone())),
                };
                cells.insert(k.to_string(), v);
                if c.flag.is_some() {
                    flags.push(k.to_string());
                }
            }
            Row { ids, flags, cells }
        })
        .collect())
}

/// The JSON forms that carry out a fix, one per button: (button words, command,
/// params), each one transaction (**Split jumper bar at 4**,
/// **Remove partition**; **Drop missing positions**, **Delete jumper bar**). Empty when the strip or key is gone.
pub fn accessory_fix_commands(doc: &Document, plc: &crate::plc::kept::Plc, fix: Fix) -> Vec<(String, &'static str, serde_json::Value)> {
    use serde_json::json;
    match fix {
        Fix::JumperBarAcrossPartition(..)
        | Fix::JumperBarOrphan(..)
        | Fix::PlaceByRule(_)
        | Fix::MoveToNextFree(_)
        | Fix::MoveToNewPosition(_)
        | Fix::LevelMissing(..)
        | Fix::FuseDevices => crate::terminal_strips::checks::fix_commands(doc, fix),
        Fix::Plc(c, f) => plc.fix_commands(c, f),
        Fix::UseArticle(c, n) => {
            let o = kept::ReportModels::parts(doc);
            let Some(e) = o.entry(c, n) else { return Vec::new() };
            let Some(best) = o.article_values(c, n).into_iter().next() else { return Vec::new() };
            let mut params = json!({"manufacturer_part_no": e.manufacturer_part_no, "field": "supplier_part_no", "value": best.0});
            if let Some(m) = &e.manufacturer {
                params["manufacturer"] = json!(m);
            }
            vec![(format!("Use {} for all", best.0), "partfield", params)]
        }
        Fix::DropMissingFor(c, n) => {
            let read = kept::read::device(doc, c, &mut BoxCache::default());
            let Some(e) = read.iter().flat_map(|d| &d.entries).find(|e| e.line == n) else { return Vec::new() };
            let kept = if e.subs.is_empty() { serde_json::Value::Null } else { json!(e.subs.join(", ")) };
            vec![(format!("Remove {}", e.missing.join(", ")), "partline", json!({"device": c.hex(), "line": n, "set": {"for": kept}}))]
        }
        Fix::PartTwice(c, n, sum) => {
            let to = |what: repeats::Repeats| json!({"device": c.hex(), "line": n, "repeats": what});
            let merge = sum.map(|q| (format!("Merge, quantity {q}"), "partline", to(repeats::Repeats::Merge)));
            merge.into_iter().chain([("Remove the repeat".to_string(), "partline", to(repeats::Repeats::Remove))]).collect()
        }
        Fix::ConnectorNextPin(t) => vec![("Move to next free".to_string(), "pinlabel", json!({"connection_point": t.hex(), "to": "next"}))],
        Fix::MarkPoles(c) => {
            let Some(p) = crate::symbols::poles::offered(doc, c) else { return Vec::new() };
            let form = |fed_at: &[String], feeds: &[String]| {
                (format!("Fed at {}", fed_at.join(", ")), "poles", json!({"device": c.hex(), "fed_at": fed_at, "feeds": feeds}))
            };
            vec![form(&p.fed_at, &p.feeds), form(&p.feeds, &p.fed_at)]
        }
        Fix::SetPins(c, n) => {
            vec![(format!("Set pins to {n}"), "setprop", json!({"device": c.hex(), "key": crate::connectors::PINS_KEY, "value": n.to_string()}))]
        }
        _ => Vec::new(),
    }
}
