//! The Project workspace's right panel ("Project workspace": "the right panel shows only
//! the selected item: its properties and its own checks";–2.06). It reads the
//! selected row of the tab shown, from the view's own copy (no project read), and lays it out as
//! follows: the item's name and where it is, a go-to, its checks, then folding sections of
//! label and value. Grey text is read from the drawing; a boxed value is set here. A device picked in a list has the
//! sections it has on a page ([`crate::inspector::device`]), not this panel.
//!
//! **Update map.** Nothing of its own: it shows what the tab's view holds this frame.

pub(crate) use ecad_electrical::checks::About;
use ecad_electrical::commands::names::DeviceOrHalf;
use ecad_electrical::locations::designations::Aspect;
use ecad_electrical::reports::bom::PartOf;
use ecad_electrical::terminal_strips::parts::Owner;
use ecad_model::objects::parts::{Half, OnBom};
use ecad_model::{DeviceId, PageId, Pt, RepresentationId, Side};
use ecad_text_macros::tr;
use ecad_widgets::panel;
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, vec2};

use super::part_type;
use crate::shell::ListsView;
use crate::shell::app::App;

/// The selected row of the tab shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    Device(DeviceId),
    /// A terminal strip, as a group: its name, description, location and function.
    Strip(DeviceId),
    ConnectionPoint(crate::terminal_strips::plan::BlockKey),
    /// A PLC node, as a group: its name, description, location and function, then its network and what it holds.
    Node(DeviceId),
    /// A PLC slot's tile: a device with its own Slot and Addresses sections.
    Slot(usize),
    Wire(usize),
    Cable(usize),
    Report(usize),
    /// A Project ▸ Power ▸ Current row.
    Source(usize),
    /// A Project ▸ Power ▸ Heat card.
    Enclosure(usize),
    /// A row of the Checks list.
    Check(crate::checks::list::CheckKey),
}

/// A typed field's stable id (author id), followed by `.<key>` (`size`, `user.1`).
pub const DETAIL_FIELD: &str = "ecad.project.detail.field";
/// What the panel says with nothing selected.
pub const NOTHING: &str = "Select a row to see it here.";
/// The Rating section of a cable with nothing to rate yet.
pub(crate) const RATE_NOTE: &str = "Set a cable type to rate this cable.";

pub(crate) fn first<K: Copy + Ord>(t: &ecad_widgets::table::Table<K>) -> Option<K> {
    t.selection.cursor().or_else(|| t.selection.keys().iter().next().copied())
}

/// The selected row of the tab shown, if any.
pub(crate) fn selected_key(t: &App) -> Option<Selected> {
    let r = t.dialogs.reports.as_ref();
    match t.shell.lists {
        ListsView::Devices => t.panel.devices.selected.map(Selected::Device),
        // The strip while its list has focus (it edits as a device), else the terminal picked in the plan.
        ListsView::TerminalBlocks => r.and_then(|r| {
            let strip = r.strip_list.selected().map(Selected::Strip);
            if r.strips_focus { strip } else { first(&r.connection_points.table).map(Selected::ConnectionPoint).or(strip) }
        }),
        // A pin's connector, a terminal's strip, a channel's slot.
        v @ (ListsView::Connectors | ListsView::TerminalList | ListsView::IoList) => {
            r.and_then(|r| r.plain(v)?.selected().map(|r| Selected::Device(r.device)))
        }
        // The level last picked: the node, a slot, or a channel.
        ListsView::Plc => r.and_then(|r| {
            use crate::plc::list::Focus;
            use ecad_electrical::plc::overview::TileKind;
            let node = r.io.node().map(Selected::Node);
            let slot = match r.io.selected_device() {
                Some((i, TileKind::Slot(_))) => Some(Selected::Slot(i)),
                _ => None,
            };
            match r.io.focus {
                Focus::Node => node,
                Focus::Slot => slot.or(node),
                // A channel is a row of its slot, as a core is of its cable: Properties shows the slot.
                Focus::Channel => slot.or(node),
            }
        }),
        ListsView::Wires => r.and_then(|r| r.wires.selected()).map(Selected::Wire),
        ListsView::Cables => r.and_then(|r| r.cables.selected()).map(Selected::Cable),
        ListsView::Reports | ListsView::PurchaseList => r.and_then(|r| first(&r.list.table)).map(Selected::Report),
        ListsView::Power => r.and_then(|r| {
            let p = &r.power;
            match p.mode {
                0 => first(&p.table).map(Selected::Source),
                _ => p.card.map(Selected::Enclosure),
            }
        }),
        ListsView::Checks => first(&t.panel.checks.table).filter(|k| t.panel.checks.source.row(*k).is_some()).map(Selected::Check),
    }
}

/// Where the head's go-to button goes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Go {
    Symbols(Vec<RepresentationId>),
    Place(PageId, Pt),
}

/// One labelled value, only read here. One a person types or picks here is a [`FieldEdit`].
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Prop {
    pub(crate) label: std::borrow::Cow<'static, str>,
    pub(crate) value: String,
    /// Where it comes from (`from page`, `auto`), at the right.
    pub(crate) hint: String,
    /// Whether it is the key identity value (bold) and its colour swatch.
    pub(crate) bold: bool,
    pub(crate) swatch: Option<ecad_model::palette::wire::WireColors>,
}

impl Prop {
    pub(crate) fn bold(mut self) -> Self {
        self.bold = true;
        self
    }
    pub(crate) fn hint_text(mut self, hint: impl Into<String>) -> Self {
        self.hint = hint.into();
        self
    }
    pub(crate) fn swatch(mut self, code: &str) -> Self {
        self.swatch = crate::wires::colour::swatch(code);
        self
    }
}

pub(crate) fn read(label: impl Into<std::borrow::Cow<'static, str>>, value: impl Into<String>) -> Prop {
    Prop { label: label.into(), value: value.into(), hint: String::new(), bold: false, swatch: None }
}

/// What a section's last button did, in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Said {
    Done(String),
    /// Why it did nothing.
    Refused(String),
}

/// A folding section.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Section {
    /// A node's address form is drawn in it, after its values.
    pub(crate) addresses: bool,
    pub(crate) title: &'static str,
    /// It starts folded.
    pub(crate) folded: bool,
    /// It comes above a slot's Identity.
    pub(crate) above: bool,
    pub(crate) hint: String,
    /// Values typed here that come before the read ones.
    pub(crate) first: Vec<FieldEdit>,
    pub(crate) props: Vec<Prop>,
    /// Plain lines (a part set's lines, the report's columns).
    pub(crate) lines: Vec<(String, String)>,
    /// Where each line goes, by its place in `lines` (a go-to button at its right); empty: none.
    pub(crate) line_go: Vec<Option<Go>>,
    /// Each line's pills after its name (`SLD`, `Parent`), by its place in `lines`; empty: none.
    pub(crate) line_pills: Vec<Vec<&'static str>>,
    /// Values typed here, each written with `setprop` when committed.
    pub(crate) fields: Vec<FieldEdit>,
    /// Buttons that run a command line (a slot's Draw the missing channel): the label and the line.
    pub(crate) actions: Vec<(String, String)>,
    /// Buttons the window answers itself (Update from 3D).
    pub(crate) asks: Vec<(&'static str, crate::pages::project_panel::Action)>,
    /// What its last button did, or why it did nothing.
    pub(crate) said: Option<Said>,
    /// Sentences before its buttons, wrapped.
    pub(crate) texts: Vec<String>,
    /// A part list: a line to pick a part from, then the picked part's detail.
    pub(crate) parts: Option<Parts>,
    /// How much of the Parts list's picked part each device takes.
    pub(crate) bought: Option<Bought>,
    /// The device's network connections (drawn by [`crate::devices::network`]).
    pub(crate) network: Option<crate::devices::network::Panel>,
    /// The views a panel layout page can show (drawn by [`crate::panels::views`]).
    pub(crate) views: Option<crate::panels::views::Views>,
    /// An enclosure's heat, typed and worked out (drawn by [`crate::power::heat_form`]).
    pub(crate) heat: Option<crate::power::heat_form::HeatForm>,
    /// The wire of the potential picked (drawn by [`crate::settings::potential_wire`]).
    pub(crate) potential: Option<crate::settings::potential_wire::Panel>,
    /// Values of the wire picked in Wiring ▸ Wires (drawn by [`crate::wires::set`]).
    pub(crate) wire: Option<crate::wires::set::Panel>,
    /// Opened now, whatever it was folded to.
    pub(crate) open_now: bool,
    pub(crate) note: Option<&'static str>,
    /// The Rating section's result (drawn by [`crate::wires::rating`]).
    pub(crate) rating: Option<crate::wires::rating::Panel>,
}

/// One line of a part list: the main part (line 0, the device's own manufacturer and part number) or a further line.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct PartLine {
    pub(crate) n: u8,
    /// What an accessory is, when that was chosen.
    pub(crate) part_type: Option<ecad_model::objects::parts::PartType>,
    /// Which part of its device it is, what a blank field of it is read as, and whether it is counted in pieces only.
    pub(crate) of: PartOf,
    pub(crate) unset: ecad_model::objects::parts::PartLine,
    pub(crate) pieces: bool,
    pub(crate) qty: String,
    /// What the line's own quantity and the quantity in all are, where it is counted for each thing it serves.
    pub(crate) in_all: Option<(String, String)>,
    pub(crate) description: String,
    /// The hint where no description is typed: what the BOM calls it (an enclosure's size), or that it is a new part.
    pub(crate) described: String,
    pub(crate) manufacturer: String,
    pub(crate) manufacturer_part_no: String,
    /// Who it is bought from, its code there and the sizes it is sold in.
    pub(crate) supplier: String,
    pub(crate) supplier_part_no: String,
    pub(crate) pack_size: String,
    /// The web addresses of its datasheet and of the company's own place for it.
    pub(crate) datasheet: String,
    pub(crate) link: String,
    /// Where the BOM lists it, and where it does with nothing ticked.
    pub(crate) on_bom: Ticks,
    /// The length one piece is sold in, and whether it is counted in metres (what a stock length needs): a device's lines
    /// and a loose item's only.
    pub(crate) stock_length: String,
    pub(crate) metres: bool,
    /// The contacts one of it has, and whether it can have any.
    pub(crate) contacts: String,
    pub(crate) takes_contacts: bool,
    /// An accessory that can be made the main part.
    pub(crate) can_be_main: bool,
    /// An accessory's kit, the fuses or positions it serves, and whether its device has any to serve.
    pub(crate) kit: String,
    /// The connector half an accessory is for.
    pub(crate) half: Option<ecad_electrical::reports::bom::HalfOf>,
    pub(crate) serves: String,
    pub(crate) can_serve: bool,
    /// A loose item: its tag, where it goes and what it is for, as their tags, and where it goes with none typed.
    pub(crate) tag: String,
    pub(crate) location: String,
    pub(crate) function: String,
    pub(crate) default_location: String,
    /// A cable: how it is supplied when it says so itself, and how as its type says.
    pub(crate) supplied: (Option<ecad_model::objects::styles::cable::Supplied>, ecad_model::objects::styles::cable::Supplied),
}

/// Where the BOM lists a part: now, and with nothing ticked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ticks {
    pub(crate) now: OnBom,
    pub(crate) unset: OnBom,
}

impl Default for Ticks {
    fn default() -> Self {
        Ticks { now: OnBom::Listed, unset: OnBom::Listed }
    }
}

impl Ticks {
    /// As `chosen`, else `unset`.
    pub(crate) fn of(chosen: Option<OnBom>, unset: OnBom) -> Ticks {
        Ticks { now: chosen.unwrap_or(unset), unset }
    }
}

/// The one BOM row of a part, the same wherever a part is edited: **Include in BOM**, and under it **Consumable** where the
/// part can be one. A change is where it is listed from now on; `None` inside when that is what the part is anyway. The
/// ticks' stable ids are `<name>.include` and `<name>.consumable`.
pub(crate) fn bom_row(ui: &mut egui::Ui, name: &str, on: Ticks, consumable: bool, can: bool) -> Option<Option<OnBom>> {
    use crate::inspector::widgets as w;
    let mut include = on.now != OnBom::LeftOut;
    let mut used_up = on.now == OnBom::Consumables;
    let changed = w::row(ui, tr!("workspace.detail.bom"), |ui| {
        let r = ui.add_enabled_ui(can, |ui| prim::Checkbox::new(&mut include, tr!("workspace.detail.include_in_bom")).show(ui)).inner;
        prim::author_id(&r, &format!("{name}.include"));
        r.on_hover_text(tr!("workspace.detail.include_in_bom_hint")).changed()
    });
    // On the line under it: the two do not fit side by side in every language.
    let listed = consumable.then(|| {
        w::row(ui, "", |ui| {
            let r = ui.add_enabled_ui(can && include, |ui| prim::Checkbox::new(&mut used_up, tr!("workspace.detail.consumable")).show(ui)).inner;
            prim::author_id(&r, &format!("{name}.consumable"));
            r.on_hover_text(tr!("workspace.detail.consumable_group")).changed()
        })
    });
    let changed = changed || listed == Some(true);
    let to = match (include, used_up) {
        (false, _) => OnBom::LeftOut,
        // Put back on: where it is by itself.
        (true, _) if on.now == OnBom::LeftOut => {
            if on.unset == OnBom::LeftOut {
                OnBom::Listed
            } else {
                on.unset
            }
        }
        (true, true) => OnBom::Consumables,
        (true, false) => OnBom::Listed,
    };
    changed.then(|| (to != on.unset).then_some(to))
}

/// `on` as the text its commands take (blank: cleared).
fn on_bom_text(on: Option<OnBom>) -> &'static str {
    on.map_or("", ecad_model::Word::word)
}

impl PartLine {
    /// Loose item `p`'s part, its quantity as it is typed (`3 m`).
    pub(crate) fn of_item(doc: &ecad_model::Document, p: &ecad_model::objects::loose_part::LoosePart) -> PartLine {
        use ecad_electrical::locations::designations::{default_key, designation_of};
        use ecad_model::objects::loose_part::ItemUnit;
        let own = |v: Option<&str>| v.unwrap_or_default().to_string();
        let metres = p.unit() == ItemUnit::Metres;
        let tag = |a, id: Option<String>| id.and_then(|k| designation_of(doc, a, &k)).unwrap_or_default();
        PartLine {
            n: 0,
            qty: if metres { format!("{} m", p.qty()) } else { p.qty().to_string() },
            description: own(p.description()),
            described: String::new(),
            manufacturer: own(p.part.manufacturer()),
            manufacturer_part_no: own(p.part.manufacturer_part_no()),
            supplier: own(p.part.supplier()),
            supplier_part_no: own(p.part.supplier_part_no()),
            pack_size: p.part.pack_size.to_string(),
            datasheet: own(p.part.datasheet()),
            link: own(p.part.link()),
            on_bom: Ticks::of(p.part.on_bom, OnBom::Listed),
            stock_length: p.part.stock_length.map(|l| l.to_string()).unwrap_or_default(),
            metres,
            tag: own(p.tag.as_ref().map(|t| t.as_str())),
            location: tag(Aspect::Location, p.location.map(|l| l.hex())),
            function: tag(Aspect::Function, p.function.map(|f| f.hex())),
            default_location: tag(Aspect::Location, default_key(doc.project(), Aspect::Location)),
            ..PartLine::default()
        }
    }
}

/// What a part list is set on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) enum PartsOwner {
    /// Nothing: the lines are read here.
    #[default]
    Read,
    /// A device: its main part is its own fields, its accessories `partline` lines.
    Device(DeviceId),
    /// A cable: its one line is the cable's own manufacturer, part number and description (`cableedit`).
    Cable(ecad_model::CableId),
    /// An enclosure: its one line is its own part (`enclosure`, by its location's tag).
    Enclosure(ecad_model::EnclosureId, String),
    /// A loose item: its one line is its own part (`bomitem`).
    Item(ecad_model::LoosePartId),
    /// One terminal, by its row and position label: its one line is its own part, over its type's (`strippart`).
    Terminal(crate::terminal_strips::plan::BlockKey, String),
}

impl PartsOwner {
    /// Whose typed fields its lines are; `None` when they are only read.
    fn fields(&self) -> Option<FieldOwner> {
        match self {
            PartsOwner::Device(c) => Some(FieldOwner::Device(*c)),
            PartsOwner::Cable(c) => Some(FieldOwner::Cable(*c)),
            PartsOwner::Enclosure(e, _) => Some(FieldOwner::Enclosure(*e)),
            PartsOwner::Item(i) => Some(FieldOwner::Item(*i)),
            PartsOwner::Terminal(k, _) => Some(FieldOwner::Terminal(*k)),
            PartsOwner::Read => None,
        }
    }
}

/// A part list: its lines and what they are set on.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Parts {
    pub(crate) owner: PartsOwner,
    pub(crate) lines: Vec<PartLine>,
}

/// The part lines counted in the Parts list's picked row, each with its device and the device's tag, and what they were read
/// for: the project, its change count, the list and the row.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Bought {
    seen: (u64, u64, bool, usize),
    /// The row they are of: its manufacturer, part number and devices.
    of: (Option<String>, Option<String>, Vec<DeviceId>),
    /// What the row is of: its part number, else its description.
    pub(crate) name: String,
    pub(crate) manufacturer: String,
    pub(crate) lines: Vec<(DeviceId, String, PartLine)>,
}

/// What a typed field of Properties belongs to, which says the command that writes it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FieldOn {
    /// A device: `setprop`.
    Device(DeviceId),
    /// The enclosure of the location with this tag: `enclosure`.
    Enclosure(ecad_model::EnclosureId, String),
    /// An enclosure's panel layout page: `pageprops`. Its fields are kept with the enclosure's.
    PanelPage(ecad_model::EnclosureId, ecad_model::PageId),
    /// Whether the enclosure of the location with this tag has a door: `enclosure` with its door `none`,
    /// or the size given here (the enclosure's outer width and height).
    Door(ecad_model::EnclosureId, String, String),
    /// A location's or function's description, `key` its language: `designationedit`.
    Description(Aspect, u128),
    /// The description of an enclosure's location (its id), on the enclosure's own form, `key` its language: `designationedit`.
    LocationOf(ecad_model::EnclosureId, u128),
    /// A cable: `setprop`.
    Cable(ecad_model::CableId),
    /// A loose item: `bomitem`.
    Item(ecad_model::LoosePartId),
    /// Terminals of a strip, by the row picked and their position labels, on one level: `terminalblocklabel`, `stripposition`
    /// and `setprop`.
    Terminals { row: crate::terminal_strips::plan::BlockKey, at: Vec<String>, level: u32 },
    /// The value `col` of a potential, by its row in the project's table: written as the table writes it.
    Potential { row: usize, col: ecad_widgets::table::ColumnId, id: Option<ecad_model::PotentialId> },
}

/// Whose fields the store holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum FieldOwner {
    Device(DeviceId),
    Enclosure(ecad_model::EnclosureId),
    Cable(ecad_model::CableId),
    Item(ecad_model::LoosePartId),
    Terminal(crate::terminal_strips::plan::BlockKey),
    Designation(Aspect, u128),
    Wire(ecad_model::WireId),
    Potential(usize, Option<ecad_model::PotentialId>),
}

impl FieldOn {
    fn owner(&self) -> FieldOwner {
        match self {
            FieldOn::Device(c) => FieldOwner::Device(*c),
            FieldOn::Enclosure(e, _) | FieldOn::PanelPage(e, _) | FieldOn::Door(e, ..) | FieldOn::LocationOf(e, _) => FieldOwner::Enclosure(*e),
            FieldOn::Description(a, id) => FieldOwner::Designation(*a, *id),
            FieldOn::Cable(c) => FieldOwner::Cable(*c),
            FieldOn::Item(i) => FieldOwner::Item(*i),
            FieldOn::Terminals { row, .. } => FieldOwner::Terminal(*row),
            FieldOn::Potential { row, id, .. } => FieldOwner::Potential(*row, *id),
        }
    }

    /// What sets `key` to `value` (an empty value clears it).
    fn write(&self, key: &str, value: &str) -> Out {
        match self {
            FieldOn::Potential { row, col, .. } => Out::Potential(*row, *col, value.trim().to_string()),
            _ => Out::Line(self.line(key, value)),
        }
    }

    /// The command line that sets `key` to `value` (an empty value clears it); none for a potential, whose table has it.
    pub(crate) fn line(&self, key: &str, value: &str) -> String {
        let v = value.trim();
        let or_none = || if v.is_empty() { serde_json::Value::Null } else { serde_json::json!(v) };
        let user = key.strip_prefix(ecad_electrical::user_fields::PREFIX).map(|n| serde_json::json!({ n: or_none() }));
        match self {
            FieldOn::Cable(c) => format!("setprop {}", serde_json::json!({"cable": c.hex(), "key": key, "value": or_none()})),
            FieldOn::Item(i) => {
                let set = user.map_or_else(|| serde_json::json!({ key: or_none() }), |u| serde_json::json!({ "user": u }));
                format!("bomitem {}", serde_json::json!({"item": i.hex(), "set": set}))
            }
            FieldOn::Enclosure(_, location) if user.is_some() => {
                format!("enclosure {}", serde_json::json!({"location": location, "user": user}))
            }
            FieldOn::Device(c) => {
                let value = if v.is_empty() { serde_json::Value::Null } else { serde_json::json!(v) };
                format!("setprop {}", serde_json::json!({"device": c.hex(), "key": key, "value": value}))
            }
            FieldOn::Enclosure(_, location) => {
                // A size is cleared by null; a part field by an empty text.
                let part = matches!(
                    key,
                    "manufacturer" | "manufacturer_part_no" | "description" | "supplier" | "supplier_part_no" | "pack_size" | "datasheet" | "link"
                );
                let value = if v.is_empty() && !part { serde_json::Value::Null } else { serde_json::json!(v) };
                let mut params = serde_json::Map::new();
                params.insert("location".into(), serde_json::json!(location));
                params.insert(key.into(), value);
                format!("enclosure {}", serde_json::Value::Object(params))
            }
            FieldOn::Terminals { row, at, level } => crate::terminal_strips::detail::line(row.0, at, *level, key, v),
            FieldOn::Potential { .. } => String::new(),
            FieldOn::PanelPage(_, page) => format!("pageprops {}", serde_json::json!({"page": page.hex(), key: v})),
            FieldOn::Door(_, location, front) => {
                let door = if v == "none" { "none" } else { front.as_str() };
                format!("enclosure {}", serde_json::json!({"location": location, "door": door}))
            }
            FieldOn::LocationOf(_, id) => FieldOn::Description(Aspect::Location, *id).line(key, value),
            FieldOn::Description(a, id) => {
                let text = if v.is_empty() { serde_json::Value::Null } else { serde_json::json!(v) };
                format!("designationedit {}", serde_json::json!({"aspect": a, "key": format!("{id:032x}"), "language": key, "description": text}))
            }
        }
    }
}

/// A value typed in Properties and written when it is committed, with the command of what it is
/// [`FieldOn`]. With `choices` (each the value written and its English name) it is a selector.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FieldEdit {
    pub(crate) label: String,
    pub(crate) on: FieldOn,
    pub(crate) key: &'static str,
    pub(crate) value: String,
    pub(crate) choices: &'static [(&'static str, &'static str)],
    /// What holds while nothing is typed, shown faint.
    pub(crate) placeholder: String,
}

/// The texts being typed in Properties' own fields (part lines, a node's network), by line and key, each
/// with the stored value it started from; and the refusal of the last one written.
#[derive(Debug, Clone, Default)]
pub struct FieldStore {
    owner: Option<FieldOwner>,
    fields: std::collections::BTreeMap<(u8, &'static str), (String, String)>,
    pub(crate) error: Option<String>,
    /// The section whose own field was written last: a refusal of it shows there, else in Parts (BOM).
    wrote: Option<&'static str>,
    /// The node's addressing as it is being set.
    pub(crate) addresses: crate::plc::addresses::Form,
    /// The part line picked in Parts (BOM), by its place in the list.
    picked: usize,
    /// The fields the project shows by another name (Settings ▸ Checks).
    pub(crate) names: crate::reports::report::Names,
    /// The device whose part lines were last read, and the lines.
    pub(crate) part_lines: (Option<DeviceId>, Vec<ecad_electrical::reports::bom::PartSetRow>),
    /// The network connections of the device or slot shown.
    pub(crate) network: Option<crate::devices::network::Panel>,
    /// The part types a line's list offers, read with the lines.
    pub(crate) part_types: part_type::Types,
    /// The loose item picked in Devices ▸ Parts list, and its part.
    pub(crate) item: Option<(ecad_model::LoosePartId, PartLine)>,
    /// The part picked in the Parts list, and which of its lines is shown.
    pub(crate) bought: Option<Bought>,
    bought_at: usize,
}

impl FieldStore {
    /// The refusal of the last value written, while it is shown.
    pub fn refusal(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The refusal shown in section `title`: of a value typed there.
    pub(crate) fn refused_in(&self, title: &str) -> Option<&str> {
        self.error.as_deref().filter(|_| self.wrote == Some(title))
    }

    /// What came of the last value written: a refusal is shown and the text typed is kept; else the fields read what
    /// is stored again (`3` typed on a length reads `3 m`).
    pub(crate) fn ran(&mut self, refusal: Option<String>) {
        if refusal.is_none() {
            self.fields.clear();
        }
        self.error = refusal;
    }

    /// The part line picked of device `c`, which has `lines` of them.
    pub(crate) fn picked_of(&mut self, c: DeviceId, lines: usize) -> usize {
        self.text(FieldOwner::Device(c), FIELD_LINE, "parts", "");
        self.picked = self.picked.min(lines.saturating_sub(1));
        self.picked
    }

    /// Pick part line `i` of the device shown, by its place in the list.
    pub(crate) fn pick(&mut self, i: usize) {
        self.picked = i;
    }

    /// The text of field (`n`, `key`) of `owner`, following the stored `value` while it is not being typed in.
    pub(crate) fn text(&mut self, owner: FieldOwner, n: u8, key: &'static str, value: &str) -> &mut (String, String) {
        if self.owner != Some(owner) {
            self.owner = Some(owner);
            self.fields.clear();
            self.error = None;
            self.picked = 0;
        }
        let e = self.fields.entry((n, key)).or_insert_with(|| (value.to_string(), value.to_string()));
        if e.0 != value {
            if e.1 == e.0 {
                e.1 = value.to_string();
            }
            e.0 = value.to_string();
        }
        e
    }
}

/// The panel's contents.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Detail {
    /// The item is a group (a terminal strip): its editor shows only the group's own fields.
    pub(crate) group: bool,
    pub(crate) title: String,
    pub(crate) provisional: bool,
    pub(crate) subtitle: String,
    pub(crate) go: Option<(String, Go)>,
    /// What it is, as Checks knows it: the checks on these are shown. Empty for what no check can be about (a report).
    pub(crate) about: Vec<About>,
    /// What its list says of its state (`2 spare cores`), under its checks at the head. None is a check: those are only what
    /// Checks has on `about`.
    pub(crate) says: Vec<(String, Tone)>,
    /// The Devices row's property editor goes after the head.
    pub(crate) editor: bool,
    /// A PLC slot: its Identity is the slot editor's (tag, description, type, node, slot, start).
    pub(crate) slot: bool,
    /// The cable editor goes after the head, with the cable's drawn ends.
    pub(crate) cable_editor: Option<(ecad_model::CableId, [String; 2])>,
    pub(crate) sections: Vec<Section>,
    /// The page shown is this object's layout page: its own fields go first.
    pub(crate) page_first: bool,
}

impl Detail {
    /// What Checks found on it, row for row.
    fn said(&self, found: &crate::checks::Found) -> Vec<(String, Tone)> {
        if found.reading && !self.about.is_empty() {
            return vec![(tr!("plc.detail.checks_being_read").to_string(), Tone::Neutral)];
        }
        found.rows.iter().map(|r| (crate::checks::line(&r.check), crate::checks::tone(r.check.severity()))).collect()
    }
}

/// A panel's subtitle, the same on every object: what kind of thing it is, then what it is and where,
/// leaving out what is empty (`Device · Pump contactor · +CP1`).
pub(crate) fn kind_line(kind: &str, rest: &[&str]) -> String {
    std::iter::once(kind)
        .chain(rest.iter().copied().filter(|t| !t.trim().is_empty() && *t != crate::reports::report::DASH))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

pub(crate) fn nonempty(s: &str) -> String {
    if s.trim().is_empty() || s == "?" { crate::reports::report::DASH.into() } else { s.to_string() }
}

fn detail(t: &App, key: Option<Selected>) -> Option<Detail> {
    // Wiring ▸ Potentials has its own table: its picked row is the potential shown.
    if t.potentials_shown() {
        return t.potential_detail();
    }
    if t.structure_shown() {
        return t.structure_detail();
    }
    if t.revisions_shown() {
        return t.revision_detail();
    }
    // Panels: the picked location's enclosure, or the enclosure of the layout page shown.
    if t.panels_shown() {
        let (id, tag) = t.panels_picked()?;
        let (enc, described) = t.shell.panels.picked_enclosure.as_ref()?;
        // Its checks are those its row counts; what is on its page is said there.
        let page = t.shell.panels.picked().and_then(|r| r.page.as_ref().map(|p| p.0));
        let heat = crate::power::heat_form::section(t, id);
        let mut d = crate::panels::enclosure_detail(id, &tag, (enc, described), heat, None, page);
        d.about = vec![About::Enclosure(id)];
        return Some(d);
    }
    if let Some((id, v)) = t.panel_page_enclosure() {
        let in_3d = t.shell.panels.three_d.on_form.as_ref();
        let open_views = t.shell.panels.open_views;
        let on = crate::panels::OnPage { page: v.page, scale: v.scale, device_detail: v.device_detail, views: v.views.clone(), open_views, in_3d };
        let mut d =
            crate::panels::enclosure_detail(id, &v.code, (&v.enclosure, &v.described), crate::power::heat_form::section(t, id), Some(on), None);
        d.about = vec![About::Enclosure(id), About::Page(v.page)];
        d.page_first = true;
        return Some(d);
    }
    match key? {
        Selected::Strip(c) => crate::terminal_strips::strips::detail(t, c),
        Selected::Node(_) => crate::plc::detail::node(t),
        Selected::ConnectionPoint(k) => crate::terminal_strips::detail::connection_point(t, k),
        Selected::Slot(i) => crate::plc::detail::slot(t, i),
        Selected::Wire(k) => crate::wires::detail::wire(t, k),
        Selected::Cable(k) => crate::cables::detail::cable(t, k),
        Selected::Report(k) => crate::reports::detail::report(t, k),
        Selected::Source(k) => crate::power::detail::source(t, k),
        Selected::Enclosure(c) => crate::power::detail::enclosure(t, c),
        // A device has its own card's sections, and a check is shown as its card ([`check_card`]).
        Selected::Device(_) | Selected::Check(_) => None,
    }
}

/// `d` with its object's user fields that have a name, after its other sections; the object is the one its part list
/// belongs to, else `device`.
fn with_user_fields(t: &mut App, mut d: Detail, device: Option<DeviceId>) -> Detail {
    use ecad_electrical::user_fields as user;
    use ecad_model::objects::fields::Object;
    let owner = d.sections.iter().find_map(|s| s.parts.as_ref()).map(|p| p.owner.clone());
    let on = match owner {
        Some(PartsOwner::Device(c)) => FieldOn::Device(c),
        Some(PartsOwner::Cable(c)) => FieldOn::Cable(c),
        Some(PartsOwner::Enclosure(e, tag)) => FieldOn::Enclosure(e, tag),
        Some(PartsOwner::Item(i)) => FieldOn::Item(i),
        Some(PartsOwner::Terminal(..)) => return d,
        Some(PartsOwner::Read) | None => match device {
            Some(c) => FieldOn::Device(c),
            None => return d,
        },
    };
    let Some(p) = t.project.clone() else { return d };
    let read = p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let (object, values) = match &on {
            FieldOn::Device(c) => (Object::Device, doc.devices().get(c).map(|x| &x.user)),
            FieldOn::Cable(c) => (Object::Cable, doc.cables().get(c).map(|x| &x.user)),
            FieldOn::Item(i) => (Object::Item, doc.loose_parts().get(i).map(|x| &x.user)),
            FieldOn::Enclosure(e, _) => (Object::PanelPart, doc.enclosures().get(e).map(|x| &x.user)),
            FieldOn::PanelPage(..)
            | FieldOn::Door(..)
            | FieldOn::LocationOf(..)
            | FieldOn::Description(..)
            | FieldOn::Terminals { .. }
            | FieldOn::Potential { .. } => {
                return Vec::new();
            }
        };
        let Some(values) = values else { return Vec::new() };
        user::named(doc, object).into_iter().map(|(n, name)| (user::key(n), name, user::text(values, n))).collect()
    });
    let fields: Vec<FieldEdit> = read
        .unwrap_or_default()
        .into_iter()
        .map(|(key, label, value)| FieldEdit { label, on: on.clone(), key, value, choices: &[], placeholder: String::new() })
        .collect();
    if !fields.is_empty() {
        d.sections.push(Section { title: tr!("settings.user_fields.user_fields"), fields, ..Section::default() });
    }
    d
}

/// One value row: the label, the value with no box, its hint at the right.
pub(crate) fn prop_row(ui: &mut egui::Ui, p: &Prop) {
    let decor = ecad_widgets::control::Decor { hint: &p.hint, bold: p.bold, swatch: p.swatch, ..Default::default() };
    panel::value_row(ui, &p.label, &p.value, decor);
}

/// A section's head: its title and fold mark, its hint at the right. Returns whether it is open.
pub(crate) fn section_head(ui: &mut egui::Ui, id: egui::Id, title: &str, hint: &str) -> bool {
    fold_head(ui, id, title, hint, true)
}

/// [`section_head`] of a section that is `open` until a person folds or unfolds it.
fn fold_head(ui: &mut egui::Ui, id: egui::Id, title: &str, hint: &str, open: bool) -> bool {
    let open_id = id.with("open");
    let mut open = ui.data(|d| d.get_temp::<bool>(open_id)).unwrap_or(open);
    let resp = panel::section_header(ui, open, title, hint);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, title));
    if id == egui::Id::unique(PART_MORE_ID) {
        prim::author_id(&resp, PART_MORE_ID);
    }
    if resp.clicked() {
        open = !open;
        ui.data_mut(|d| d.insert_temp(open_id, open));
    }
    if open {
        ui.add_space(panel::BODY_GAP);
    }
    open
}

/// One field that is typed or picked in section `section`; what it asks for goes to `out`.
fn field_row(ui: &mut egui::Ui, f: &FieldEdit, section: &'static str, writable: bool, store: &mut FieldStore, out: &mut Vec<Out>) {
    if !f.choices.is_empty() {
        // A selector: the choice is written as soon as it is made.
        let names: Vec<&str> = f.choices.iter().map(|(_, english)| crate::text::label(english)).collect();
        let was = f.choices.iter().position(|(value, _)| *value == f.value).unwrap_or(usize::MAX);
        let mut now = was;
        crate::inspector::widgets::row(ui, &f.label, |ui| {
            ui.add_enabled_ui(writable, |ui| ecad_widgets::control::Select::new(&mut now, &names, &f.label).show(ui)).inner
        });
        if let Some((value, _)) = f.choices.get(now).filter(|_| now != was) {
            out.push(f.on.write(f.key, value));
            store.wrote = Some(section);
        }
        return;
    }
    let e = store.text(f.on.owner(), FIELD_LINE, f.key, &f.value);
    let r = crate::inspector::widgets::row(ui, &f.label, |ui| {
        ui.add_enabled_ui(writable, |ui| {
            ecad_widgets::control::TextEntry::new(&mut e.1, &f.label)
                .placeholder(&f.placeholder)
                .author_id(&format!("{DETAIL_FIELD}.{}", f.key))
                .show(ui)
        })
        .inner
    });
    let done = r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    if done && e.1.trim() != e.0.trim() {
        out.push(f.on.write(f.key, &e.1));
        store.wrote = Some(section);
    }
}

/// One folding section (its head, then its rows); returns what it asked for.
fn draw_section(ui: &mut egui::Ui, sec: &Section, writable: bool, store: &mut FieldStore) -> Vec<Out> {
    let s = ecad_widgets::SHELL;
    let mut out = Vec::new();
    let id = egui::Id::unique(("ecad.project.detail", sec.title));
    if sec.open_now {
        ui.data_mut(|d| d.insert_temp(id.with("open"), true));
    }
    if fold_head(ui, id, sec.title, &sec.hint, !sec.folded) {
        if let Some(rp) = &sec.rating {
            let rp = crate::wires::rating::Panel { writable, ..rp.clone() };
            out.extend(crate::wires::rating::show(ui, &rp).into_iter().map(Out::Rating));
        }
        if let Some(line) = sec.network.as_ref().and_then(|p| crate::devices::network::show(ui, p, writable)) {
            out.push(line.map_or_else(|e| Out::Refused(ecad_electrical::CmdError::refused(e.to_string())), Out::Line));
            store.wrote = Some(sec.title);
        }
        if let Some(line) = sec.views.as_ref().and_then(|v| v.show(ui, writable)) {
            out.push(Out::Line(line));
            store.wrote = Some(sec.title);
        }
        if let Some(line) = sec.heat.as_ref().and_then(|h| h.show(ui, store, writable)) {
            out.push(line.map_or_else(|e| Out::Refused(ecad_electrical::CmdError::refused(e.to_string())), Out::Line));
            store.wrote = Some(sec.title);
        }
        if let Some(p) = &sec.potential
            && let Some((col, value)) = p.show(ui, store, sec.title, writable)
        {
            out.push(Out::Potential(p.row, col, value));
            store.wrote = Some(sec.title);
        }
        if let Some(ask) = sec.wire.as_ref().and_then(|p| p.show(ui, store, writable)) {
            store.wrote = Some(sec.title);
            out.push(Out::Wire(ask));
        }
        for f in &sec.first {
            field_row(ui, f, sec.title, writable, store, &mut out);
        }
        for p in &sec.props {
            prop_row(ui, p);
        }
        for f in &sec.fields {
            field_row(ui, f, sec.title, writable, store, &mut out);
        }
        // Heat says its own, between its fields.
        if let Some(e) = store.refused_in(sec.title).filter(|_| sec.heat.is_none() && sec.potential.is_none()) {
            ui.add(egui::Label::new(egui::RichText::new(e).size(ui_type::SMALL.size).color(ecad_widgets::color(s.error))).wrap());
        }
        if sec.addresses
            && let Some(line) = crate::plc::addresses::show(ui, &mut store.addresses, writable)
        {
            out.push(Out::Line(line));
            store.wrote = Some(sec.title);
        }
        if let Some(parts) = &sec.parts {
            let asks = parts_rows(ui, parts, store, writable);
            if asks.iter().any(|a| matches!(a, Out::Line(_) | Out::Refused(_))) {
                store.wrote = None;
            }
            out.extend(asks);
        }
        if let Some(b) = &sec.bought {
            out.extend(bought_rows(ui, b, store, writable));
        }
        if !sec.actions.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                for (label, line) in &sec.actions {
                    if ui.add_enabled(writable, prim::Button::new(label).small()).clicked() {
                        out.push(Out::Line(line.clone()));
                        store.wrote = Some(sec.title);
                    }
                }
            });
        }
        for words in &sec.texts {
            ui.add(egui::Label::new(egui::RichText::new(words).size(ui_type::BODY.size).color(ecad_widgets::color(s.text))).wrap());
        }
        if !sec.asks.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                for (label, ask) in &sec.asks {
                    if ui.add_enabled(writable, prim::Button::new(label).small()).clicked() {
                        out.push(Out::Panel(ask.clone()));
                    }
                }
            });
        }
        if let Some(said) = &sec.said {
            let (words, ink) = match said {
                Said::Done(what) => (what, s.ok),
                Said::Refused(why) => (why, s.error),
            };
            ui.add(egui::Label::new(egui::RichText::new(words).size(ui_type::SMALL.size).color(ecad_widgets::color(ink))).wrap());
        }
        for (i, (a, b)) in sec.lines.iter().enumerate() {
            let go = sec.line_go.get(i).cloned().flatten();
            let pills = sec.line_pills.get(i).cloned().unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(a).size(ui_type::BODY.size).color(ecad_widgets::color(s.text)));
                for p in pills {
                    prim::pill(ui, crate::text::label(p), prim::Tone::Neutral);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    // A go-to at the right takes you to the symbol on its page.
                    if let Some(go) = go {
                        let name = tr!("workspace.detail.go_to_on", what = a.to_string(), place = b.to_string());
                        let r = ui
                            .add(prim::IconButton::new(ecad_widgets::tokens::Icon::GoTo, &name))
                            .on_hover_text(tr!("inspector.checks_tab.go_to_it"));
                        if r.clicked() {
                            out.push(Out::Go(go));
                        }
                    }
                    ui.label(egui::RichText::new(b).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_2)));
                });
            });
        }
        if let Some(n) = sec.note {
            ui.add(egui::Label::new(egui::RichText::new(n).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_3))).wrap());
        }
    }
    out
}

/// The line number [`FieldStore`] keeps a section's own typed values under (part lines use their own).
pub(crate) const FIELD_LINE: u8 = u8::MAX;
/// The room kept beside the head's check line for how many more there are.
const MORE_W: f32 = 64.0;

/// The command that sets how many of its main part device `c` takes, as typed: `2`, or `2.5 m` for a length (a bare
/// number keeps the unit it has). Empty is one; on a `strip`, the project's for its feed-through terminals.
fn main_qty_line(c: DeviceId, typed: &str, strip: bool) -> Result<String, ecad_electrical::CmdError> {
    use ecad_electrical::reports::commands::parts::{Partset, PartsetParams};
    let (number, metres) = typed_qty(typed);
    if strip && number.is_empty() && !metres {
        let slot = ecad_electrical::terminal_strips::parts::Slot::Type(ecad_electrical::terminal_strips::terminal_blocks::feedthrough());
        return crate::settings::strip_defaults::part_line(Owner::Strip(c), slot, "qty", "");
    }
    let qty = Some(if number.is_empty() && !metres { "1" } else { number }.to_string());
    let unit = metres.then(|| "m".to_string());
    ecad_engine::commands::line::<Partset>(&PartsetParams { device: c.hex(), qty, unit, ..Default::default() })
}

/// A quantity as typed: its number, and whether it says metres (`2.5 m`).
fn typed_qty(typed: &str) -> (&str, bool) {
    let t = typed.trim();
    t.strip_suffix('m').map_or((t, false), |n| (n.trim_end(), true))
}

/// The command that writes `key` of loose item `item`; a quantity with `m` is a length.
///
/// # Errors
/// Never expected: the call does not serialise.
fn item_cmd(item: ecad_model::LoosePartId, key: &'static str, v: &str) -> Result<String, ecad_electrical::CmdError> {
    use ecad_electrical::commands::input::{Said, TextOrNumber};
    use ecad_electrical::reports::commands::bom;
    let value = Some((!v.trim().is_empty()).then(|| TextOrNumber::Text(v.trim().to_string())));
    let mut set = bom::ItemParams::default();
    match key {
        "manufacturer" => set.manufacturer = value,
        "manufacturer_part_no" => set.manufacturer_part_no = value,
        "supplier" => set.supplier = value,
        "supplier_part_no" => set.supplier_part_no = value,
        "pack_size" => set.pack_size = value,
        "datasheet" => set.datasheet = value,
        "link" => set.link = value,
        "on_bom" => set.on_bom = Some(ecad_model::Word::parse(v)),
        "stock_length" => set.stock_length = value,
        "tag" => set.tag = value,
        "location" => set.location = value,
        "function" => set.function = value,
        "unit" => set.unit = Some(ecad_model::Word::parse(v).map(Said)),
        "qty" => {
            let (number, metres) = typed_qty(v);
            let number = if metres && number.is_empty() { v.trim() } else { number };
            set.qty = Some((!number.is_empty()).then(|| TextOrNumber::Text(number.to_string())));
            set.unit = metres.then_some(Some(Said(ecad_model::objects::loose_part::ItemUnit::Metres)));
        }
        _ => set.description = value,
    }
    ecad_engine::commands::line::<bom::Bomitem>(&bom::BomitemParams { item: Some(item), set: Some(set), ..Default::default() })
}

/// The command that writes `key` of the own part of the terminal at `label` of strip `c` (an empty value: its type's again).
fn terminal_part_line(c: DeviceId, label: &str, key: &str, v: &str) -> Option<String> {
    use ecad_electrical::terminal_strips::parts::{Slot, edit_line, part_row};
    use ecad_model::objects::parts::PartField;
    let field = if key == "supplier_part_no" { PartField::SupplierPartNo } else { ecad_model::Word::parse(key)? };
    edit_line(c, &part_row(&Slot::Terminal(label), field), Some(v))
}

/// The one part line of a terminal: what it is bought as, `described` where it has no words of its own.
pub(crate) fn terminal_part(part: &ecad_model::objects::parts::PartLine, described: &str) -> PartLine {
    let own = |v: Option<&str>| v.unwrap_or_default().to_string();
    PartLine {
        qty: "1".into(),
        manufacturer: own(part.manufacturer()),
        manufacturer_part_no: own(part.manufacturer_part_no()),
        description: own(part.description.as_ref().map(|d| d.as_str())),
        described: described.into(),
        supplier: own(part.supplier()),
        supplier_part_no: own(part.supplier_part_no()),
        pack_size: if part.pack_size.is_empty() { String::new() } else { part.pack_size.to_string() },
        datasheet: own(part.datasheet()),
        link: own(part.link()),
        ..PartLine::default()
    }
}

/// The command that writes `key` of part line `l` of device `c`: the main part and a connector half's part are set by
/// `partset`, a strip's accessory or terminal type by `strippart`, a further line by `partline`.
///
/// # Errors
/// Never expected: the call does not serialise.
fn part_cmd(c: DeviceId, l: &PartLine, key: &'static str, v: &str) -> Result<String, ecad_electrical::CmdError> {
    use ecad_electrical::commands::input::{Said, TextOrNumber};
    use ecad_electrical::reports::commands::{bom, parts};
    let own = || (!v.trim().is_empty()).then(|| v.trim().to_string());
    if let PartOf::Strip(slot) = l.of.clone() {
        return crate::settings::strip_defaults::part_line(Owner::Strip(c), slot, key, v);
    }
    if key == "qty" && l.n == 0 {
        // Only a strip's main part is counted in pieces and no other way.
        return main_qty_line(c, v, l.pieces);
    }
    if l.n == 0 || l.of != PartOf::Line {
        let half = match l.of {
            PartOf::Half(Half::Plug, _) => Some(Side::Plug),
            PartOf::Half(Half::Socket, _) => Some(Side::Socket),
            PartOf::Line | PartOf::Strip(_) => None,
        };
        let mut p = parts::PartsetParams { device: DeviceOrHalf { device: c, half }.to_string(), ..Default::default() };
        match key {
            "manufacturer" => p.manufacturer = Some(own()),
            "manufacturer_part_no" => p.manufacturer_part_no = Some(own()),
            "supplier" => p.supplier = Some(own()),
            "supplier_part_no" => p.supplier_part_no = Some(own()),
            "qty" => {
                let (number, metres) = typed_qty(v);
                p.qty = Some(if number.is_empty() && !metres { "1" } else { number }.to_string());
                p.unit = metres.then(|| "m".to_string());
            }
            "pack_size" => p.pack_size = Some(own().map(TextOrNumber::Text)),
            "datasheet" => p.datasheet = Some(own()),
            "link" => p.link = Some(own()),
            "unit" => p.unit = Some(v.to_string()),
            "on_bom" => p.on_bom = Some(ecad_model::Word::parse(v)),
            "stock_length" => p.stock_length = Some(own().map(TextOrNumber::Text)),
            "contacts" => p.contacts = Some(own()),
            // The part's own words; blank shows the device's.
            _ => p.description = Some(own()),
        }
        return ecad_engine::commands::line::<parts::Partset>(&p);
    }
    let value = Some((!v.trim().is_empty()).then(|| TextOrNumber::Text(v.trim().to_string())));
    let mut set = bom::LineParams::default();
    match key {
        "manufacturer" => set.manufacturer = value,
        "manufacturer_part_no" => set.manufacturer_part_no = value,
        "supplier" => set.supplier = value,
        "supplier_part_no" => set.supplier_part_no = value,
        "pack_size" => set.pack_size = value,
        "datasheet" => set.datasheet = value,
        "link" => set.link = value,
        "on_bom" => set.on_bom = Some(ecad_model::Word::parse(v)),
        "stock_length" => set.stock_length = value,
        "contacts" => set.contacts = value,
        "kit" => set.kit = value,
        "half" => set.half = value,
        "for" => set.r#for = value,
        "unit" => set.unit = Some(ecad_model::Word::parse(v).map(Said)),
        "qty" => {
            let (number, metres) = typed_qty(v);
            // `m` with no number is passed on as typed, to be refused.
            let number = if metres && number.is_empty() { v.trim() } else { number };
            set.qty = Some((!number.is_empty()).then(|| TextOrNumber::Text(number.to_string())));
            set.unit = metres.then_some(Some(Said(ecad_model::objects::loose_part::ItemUnit::Metres)));
        }
        _ => set.description = value,
    }
    ecad_engine::commands::line::<bom::Partline>(&bom::PartlineParams {
        device: Some(c.into()),
        line: Some(u64::from(l.n)),
        set: Some(set),
        ..Default::default()
    })
}

/// A part list: one line to pick a part from (`Main · DQ16-R-2A`), then the picked part's detail (a link to
/// the Library's parts, its type, quantity, manufacturer and part number, and whether it is left out of the
/// BOM), and the buttons to add one blank or from the catalogue. A list with no owner is read here.
fn parts_rows(ui: &mut egui::Ui, parts: &Parts, store: &mut FieldStore, writable: bool) -> Vec<Out> {
    use ecad_widgets::control::Select;
    let s = ecad_widgets::SHELL;
    let mut out = Vec::new();
    // Its rows end where the fields above them do.
    ui.set_max_width(ui.available_width() - space::M);
    let can = writable && parts.owner != PartsOwner::Read;
    let device = match &parts.owner {
        PartsOwner::Device(c) => Some(*c),
        _ => None,
    };
    let owner = parts.owner.fields();
    if !parts.lines.is_empty() {
        // Typing in another device's parts starts at its first line.
        if let Some(o) = owner {
            store.text(o, FIELD_LINE, "parts", "");
        }
        store.picked = store.picked.min(parts.lines.len() - 1);
        let names = part_names(&parts.lines);
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        let w_all = ui.available_width();
        ui.horizontal(|ui| {
            // The selector and the book button share the width exactly: one more pixel and the row widens the panel.
            let room = w_all - ecad_widgets::tokens::size::ICON_BUTTON - ui.spacing().item_spacing.x;
            ui.allocate_ui(vec2(room.max(0.0), ecad_widgets::tokens::size::CONTROL), |ui| {
                Select::new(&mut store.picked, &options, tr!("cables.editor.part")).author_id("ecad.project.detail.part").show(ui);
            });
            let l = &parts.lines[store.picked.min(parts.lines.len() - 1)];
            let name = tr!("workspace.detail.part_in_library", part = l.manufacturer_part_no.to_string());
            let book = ui.add(prim::IconButton::new(ecad_widgets::tokens::Icon::Book, &name));
            if book.on_hover_text(tr!("workspace.detail.open_the_library_s_parts")).clicked() {
                out.push(Out::Library);
            }
        });
    }
    if let Some(l) = parts.lines.get(store.picked) {
        out.extend(part_fields(ui, parts, l, "ecad.project.detail.part", &[], store, can));
    }
    if let Some(c) = device {
        out.extend(part_buttons(ui, c, &parts.lines, tr!("workspace.detail.add_blank"), store, can));
    }
    // Not a device: the same button in its place, greyed.
    if device.is_none() && !parts.lines.is_empty() {
        ui.add_space(space::S);
        ui.add(prim::Button::new(tr!("workspace.detail.add_blank")).small().disabled(tr!("workspace.detail.one_part_line_here")));
    }
    if let Some(e) = store.error.as_ref().filter(|_| store.wrote.is_none()) {
        ui.add(egui::Label::new(egui::RichText::new(e).size(ui_type::SMALL.size).color(ecad_widgets::color(s.error))).wrap());
    }
    out
}

/// The name of each part line in a list to pick from: what it is and its part number, else its words.
pub(crate) fn part_names(lines: &[PartLine]) -> Vec<String> {
    let name_of = |l: &PartLine| {
        let unset = l.unset.manufacturer_part_no().unwrap_or_default();
        [l.manufacturer_part_no.as_str(), l.description.as_str(), unset, l.described.as_str()]
            .into_iter()
            .find(|t| !t.trim().is_empty())
            .unwrap_or(tr!("cables.editor.part"))
            .to_string()
    };
    lines.iter().map(|l| format!("{} \u{b7} {}", part_kind(l.n, &l.of, l.part_type.as_ref()), name_of(l))).collect()
}

/// What part `n` of a device is, in words: a connector half's tag, a strip's accessory or terminal type, else its part type.
pub(crate) fn part_kind(n: u8, of: &PartOf, part_type: Option<&ecad_model::objects::parts::PartType>) -> String {
    match of {
        PartOf::Half(_, tag) => tag.clone(),
        PartOf::Strip(slot) => crate::settings::strip_defaults::slot_name(slot).into_owned(),
        PartOf::Line => part_type::words(n, part_type),
    }
}

/// The fields of a device's part in view in its panel, after its type; the rest stand under **More**.
const PART_FIRST: [&str; 4] = ["manufacturer", "manufacturer_part_no", "description", "supplier"];
/// Those that say how many are bought and how, which the Parts list has ([`bought_rows`]).
const PART_BOUGHT: [&str; 3] = ["qty", "unit", "pack_size"];
/// The rest.
const PART_MORE: [&str; 8] = ["supplier_part_no", "datasheet", "link", "stock_length", "contacts", "kit", "for", "on_bom"];
/// What a line of a device's is, shown before its fields.
const PART_TYPE: &str = "type";

/// How many of the part `b` each of its devices takes: the device picked, then that line's quantity, unit and pack size.
fn bought_rows(ui: &mut egui::Ui, b: &Bought, store: &mut FieldStore, can: bool) -> Vec<Out> {
    let ids = "ecad.project.detail.bought";
    ui.set_max_width(ui.available_width() - space::M);
    store.bought_at = store.bought_at.min(b.lines.len().saturating_sub(1));
    if b.lines.len() > 1 {
        let names: Vec<String> = b.lines.iter().map(|(_, tag, l)| format!("{tag} \u{b7} {}", part_kind(l.n, &l.of, l.part_type.as_ref()))).collect();
        let options: Vec<&str> = names.iter().map(String::as_str).collect();
        ecad_widgets::control::Select::new(&mut store.bought_at, &options, tr!("commands.actions.device")).author_id(ids).show(ui);
    }
    let Some((c, tag, line)) = b.lines.get(store.bought_at) else { return Vec::new() };
    if b.lines.len() == 1 {
        panel::value_row(ui, tr!("commands.actions.device"), tag, Default::default());
    }
    let parts = Parts { owner: PartsOwner::Device(*c), lines: Vec::new() };
    let skip: Vec<&str> = PART_FIRST.into_iter().chain(PART_MORE).chain([PART_TYPE]).collect();
    part_fields(ui, &parts, line, ids, &skip, store, can)
}

/// The fields of part line `l`, each typed here, but those in `skip`; field `key`'s stable id is `<ids>.<n>.<key>`.
fn part_fields(ui: &mut egui::Ui, parts: &Parts, l: &PartLine, ids: &str, skip: &[&str], store: &mut FieldStore, can: bool) -> Vec<Out> {
    use crate::inspector::widgets as w;
    use ecad_widgets::control::TextEntry;
    let mut out = Vec::new();
    let device = match &parts.owner {
        PartsOwner::Device(c) => Some(*c),
        _ => None,
    };
    if let Some(c) = device.filter(|_| l.of == PartOf::Line && !skip.contains(&PART_TYPE)) {
        let line = part_type::show(ui, &format!("{ids}.{}.type", l.n), (c, l.n), l.part_type.as_ref(), &mut store.part_types, can);
        out.extend(line.map(|l| l.map_or_else(Out::Refused, Out::Line)));
    }
    use ecad_model::objects::fields::FieldId as F;
    // Each owner's part has the same fields by the same names; a display name the project gave is its own.
    let fields = match &parts.owner {
        PartsOwner::Item(_) => [F::ItemMaker, F::ItemNumber, F::ItemDescription, F::ItemQuantity, F::ItemSupplier, F::ItemOrderCode, F::ItemPack],
        PartsOwner::Device(_) => {
            [F::PartMaker, F::ManufacturerPartNo, F::PartDescription, F::PartQuantity, F::PartSupplier, F::PartOrderCode, F::PartPack]
        }
        PartsOwner::Cable(_) => {
            [F::CableMaker, F::CableNumber, F::CableDescription, F::PartQuantity, F::CableSupplier, F::CableOrderCode, F::PartPack]
        }
        PartsOwner::Enclosure(..) => {
            [F::PanelMaker, F::PanelNumber, F::PanelDescription, F::PartQuantity, F::PanelSupplier, F::PanelOrderCode, F::PanelPack]
        }
        PartsOwner::Terminal(..) | PartsOwner::Read => {
            [F::StripMaker, F::StripNumber, F::PartDescription, F::PartQuantity, F::StripSupplier, F::StripOrderCode, F::PartPack]
        }
    };
    let mut names: Vec<String> = fields.iter().map(|f| crate::reports::report::field_name(&store.names, *f)).collect();
    names.extend(
        [
            tr!("workspace.detail.stock_length"),
            crate::text::label(ecad_model::objects::parts::DATASHEET),
            crate::text::label(ecad_model::objects::parts::LINK),
            crate::text::label(ecad_model::objects::parts::CONTACTS),
            tr!("workspace.detail.kit"),
            tr!("workspace.detail.for"),
        ]
        .map(str::to_string),
    );
    names.extend([F::ItemTag, F::ItemLocation, F::ItemFunction].map(|f| crate::reports::report::field_name(&store.names, f)));
    let values: [(&'static str, &str); 16] = [
        ("manufacturer", &l.manufacturer),
        ("manufacturer_part_no", &l.manufacturer_part_no),
        ("description", &l.description),
        ("qty", &l.qty),
        ("supplier", &l.supplier),
        ("supplier_part_no", &l.supplier_part_no),
        ("pack_size", &l.pack_size),
        ("stock_length", &l.stock_length),
        ("datasheet", &l.datasheet),
        ("link", &l.link),
        ("contacts", &l.contacts),
        ("kit", &l.kit),
        ("for", &l.serves),
        ("tag", &l.tag),
        ("location", &l.location),
        ("function", &l.function),
    ];
    let rows = values.into_iter().zip(&names).map(|((key, value), name)| (key, name.as_str(), value));
    let listed = device.is_some() || matches!(parts.owner, PartsOwner::Item(_));
    let bought = listed || matches!(parts.owner, PartsOwner::Enclosure(..) | PartsOwner::Cable(_) | PartsOwner::Terminal(..));
    let shown = |key: &str| {
        !skip.contains(&key)
            && match key {
                "supplier" | "supplier_part_no" | "pack_size" | "datasheet" | "link" => bought,
                // A cable has a tick of its own ([`cable_bom`]).
                // A terminal's is its type's (Settings, or the strip's own).
                "on_bom" => bought && !matches!(parts.owner, PartsOwner::Cable(_) | PartsOwner::Terminal(..)),
                "stock_length" | "unit" => listed && !l.pieces,
                "contacts" => device.is_some() && (l.takes_contacts || !l.contacts.is_empty()),
                "kit" => device.is_some() && l.n != 0 && l.of == PartOf::Line,
                // Only an item says these with its part; anything else has them as its own fields.
                "tag" | "location" | "function" => matches!(parts.owner, PartsOwner::Item(_)),
                "for" => l.can_serve || !l.serves.is_empty(),
                _ => true,
            }
    };
    for (key, label, value) in rows.filter(|(key, ..)| shown(key)) {
        let name = format!("{ids}.{}.{key}", l.n);
        // A terminal, an enclosure and a cable are one piece each.
        let one = !listed && key == "qty";
        match parts.owner.fields().filter(|_| !one) {
            // Every value is a field typed here.
            Some(o) => {
                // Only a length is cut from a longer piece.
                let counted = key == "stock_length" && !l.metres && value.is_empty();
                let blank = match key {
                    "description" if !l.described.is_empty() => l.described.clone(),
                    "location" => l.default_location.clone(),
                    "qty" => l.unset.count().to_string(),
                    _ => l.unset.text(key).unwrap_or_default(),
                };
                let id = ui.make_persistent_id((&name, o));
                let e = store.text(o, l.n, key, value);
                let r = w::row(ui, label, |ui| {
                    // The button opens what is stored, not what is being typed.
                    let opens = if value.is_empty() { &blank } else { value };
                    crate::shell::web::beside(ui, &name, key, opens, |ui, width| {
                        ui.add_enabled_ui(can && !counted, |ui| {
                            let entry = TextEntry::new(&mut e.1, label).placeholder(&blank).author_id(&name).id(id);
                            let entry = if ecad_electrical::styles::is_web(key) { entry.width(width) } else { entry };
                            if key == "stock_length" { entry.number(METRE).show(ui) } else { entry.show(ui) }
                        })
                        .inner
                    })
                });
                let r = match (key, counted) {
                    ("stock_length", false) => r.on_hover_text(tr!("workspace.detail.stock_length_buys")),
                    ("stock_length", true) => r.on_disabled_hover_text(tr!("workspace.detail.stock_length_needs_m")),
                    _ => r,
                };
                let r = match key {
                    "qty" if device.is_some() && l.pieces && !matches!(l.of, PartOf::Half(..)) => {
                        r.on_hover_text(tr!("workspace.detail.qty_each_placed"))
                    }
                    "pack_size" => r.on_hover_text(tr!("workspace.detail.pack_counts")),
                    "contacts" => r.on_hover_text(tr!("workspace.detail.contacts_hint")),
                    "kit" => r.on_hover_text(tr!("workspace.detail.kit_hint")),
                    "for" => r.on_hover_text(tr!("workspace.detail.for_hint")),
                    _ => r,
                };
                if r.lost_focus() && crate::shell::keys::take_escape(ui.ctx()) {
                    // The Esc that ended the edit is the field's: nothing is written.
                    e.1.clone_from(&e.0);
                }
                let done = r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if done && e.1.trim() != e.0.trim() {
                    match &parts.owner {
                        PartsOwner::Device(c) => out.push(part_cmd(*c, l, key, &e.1).map_or_else(Out::Refused, Out::Line)),
                        PartsOwner::Item(i) => out.push(item_cmd(*i, key, &e.1).map_or_else(Out::Refused, Out::Line)),
                        PartsOwner::Cable(c) => out.extend(cable_part_ask(key, &e.1).map(|a| Out::Cable(*c, a))),
                        PartsOwner::Enclosure(e_id, location) => {
                            out.push(Out::Line(FieldOn::Enclosure(*e_id, location.clone()).line(key, &e.1)));
                        }
                        PartsOwner::Terminal((strip, _), label) => out.extend(terminal_part_line(*strip, label, key, &e.1).map(Out::Line)),
                        PartsOwner::Read => {}
                    }
                }
            }
            // Only read here: the same rows, drawn as read.
            None => {
                let value = if one && value.is_empty() { l.unset.count().to_string() } else { value.to_string() };
                let r = panel::value_row(ui, label, &value, Default::default());
                prim::author_id(&r, &name);
                if one {
                    r.on_hover_text(tr!("workspace.detail.one_piece"));
                }
            }
        }
        if key == "kit" {
            out.extend(half_row(ui, parts, l, ids, can));
        }
        // A line counted per fuse or position: what the BOM buys in all.
        if let Some((each, all)) = l.in_all.as_ref().filter(|_| key == "qty") {
            let words = tr!("workspace.detail.qty_each_in_all", each = each.to_string(), all = all.to_string());
            let r = w::row(ui, "", |ui| ui.label(w::rich(ui, &words, ui_type::SMALL, w::text_2())));
            ecad_widgets::prim::author_id(&r, &format!("{ids}.{}.total", l.n));
        }
        // Under Qty, what it counts: `3 m` typed there makes it a length, and this makes it pieces again.
        if key == (if shown("stock_length") { "stock_length" } else { "qty" }) && shown("unit") {
            out.extend(unit_row(ui, parts, l, ids, &store.names, can));
        }
    }
    if shown("on_bom")
        && let Some(to) = bom_row(ui, &format!("{ids}.{}", l.n), l.on_bom, true, can)
    {
        let v = on_bom_text(to);
        let line = match &parts.owner {
            PartsOwner::Device(c) => Some(part_cmd(*c, l, "on_bom", v)),
            PartsOwner::Item(i) => Some(item_cmd(*i, "on_bom", v)),
            PartsOwner::Enclosure(e, location) => Some(Ok(FieldOn::Enclosure(*e, location.clone()).line("on_bom", v))),
            _ => None,
        };
        out.extend(line.map(|l| l.map_or_else(Out::Refused, Out::Line)));
    }
    if let PartsOwner::Cable(k) = &parts.owner {
        out.extend(cable_bom(ui, &format!("{ids}.{}", l.n), l, can).map(|a| Out::Cable(*k, a)));
    }
    out
}

/// The connector half accessory `l` is for, by its tag; nothing on any other device's line.
fn half_row(ui: &mut egui::Ui, parts: &Parts, l: &PartLine, ids: &str, can: bool) -> Option<Out> {
    let (Some(half), PartsOwner::Device(c)) = (&l.half, &parts.owner) else { return None };
    let label = tr!("properties.part.connector_half");
    let mut at = usize::from(half.now == Half::Plug);
    let r = crate::inspector::widgets::row(ui, label, |ui| {
        let words = half.tags.each_ref().map(String::as_str);
        let id = format!("{ids}.{}.half", l.n);
        ui.add_enabled_ui(can, |ui| ecad_widgets::control::Select::new(&mut at, &words, label).author_id(&id).show(ui)).inner
    });
    let r = r.on_hover_text(tr!("workspace.detail.half_hint"));
    r.changed().then(|| part_cmd(*c, l, "half", if at == 0 { "s" } else { "p" }).map_or_else(Out::Refused, Out::Line))
}

/// What the Qty of line `l` counts: pieces, or metres.
fn unit_row(ui: &mut egui::Ui, parts: &Parts, l: &PartLine, ids: &str, names: &crate::reports::report::Names, can: bool) -> Option<Out> {
    use ecad_model::Word;
    use ecad_model::objects::fields::FieldId as F;
    use ecad_model::objects::loose_part::ItemUnit;
    let field = if matches!(parts.owner, PartsOwner::Item(_)) { F::ItemUnit } else { F::PartUnit };
    let label = crate::reports::report::field_name(names, field);
    let mut at = usize::from(l.metres);
    let r = crate::inspector::widgets::row(ui, &label, |ui| {
        let words = [tr!("checks.which.field_each"), METRE];
        ui.add_enabled_ui(can, |ui| ecad_widgets::control::Select::new(&mut at, &words, &label).author_id(&format!("{ids}.{}.unit", l.n)).show(ui))
            .inner
    });
    if !r.changed() {
        return None;
    }
    let word = if at == 0 { ItemUnit::Each } else { ItemUnit::Metres }.word();
    let line = match &parts.owner {
        PartsOwner::Device(c) => part_cmd(*c, l, "unit", word),
        PartsOwner::Item(i) => item_cmd(*i, "unit", word),
        _ => return None,
    };
    Some(line.map_or_else(Out::Refused, Out::Line))
}

/// How the BOM counts a cable: ready made or by the metre from a reel, and whether it is listed; each as its own type
/// or the BOM setup says until it is chosen here.
fn cable_bom(ui: &mut egui::Ui, name: &str, l: &PartLine, can: bool) -> Option<crate::cables::editor::Ask> {
    use crate::inspector::widgets as w;
    use ecad_electrical::cables::CableField;
    use ecad_electrical::cables::commands::cables::CablenewParams;
    use ecad_model::objects::styles::cable::Supplied;
    use ecad_widgets::control::Select;
    let mut out = None;
    let ask = |f, v: &str| Some(crate::cables::editor::Ask::edit(f, CablenewParams::one(f, v)));
    let said = |s: Supplied| match s {
        Supplied::Reel => tr!("cables.editor.from_a_reel"),
        Supplied::Premade => tr!("cables.editor.premade"),
    };
    let by_type = tr!("cables.editor.as_its_type_says", what = said(l.supplied.1).to_string());
    let mut at = l.supplied.0.map_or(0, |s| 1 + usize::from(s == Supplied::Premade));
    let words = [by_type.as_str(), said(Supplied::Reel), said(Supplied::Premade)];
    let r = w::row(ui, tr!("cables.editor.supplied"), |ui| {
        ui.add_enabled_ui(can, |ui| Select::new(&mut at, &words, tr!("cables.editor.supplied")).author_id(&format!("{name}.supplied")).show(ui)).inner
    });
    if r.changed() {
        out = ask(CableField::Supplied, ["", "reel", "premade"].get(at).copied().unwrap_or_default());
    }
    if let Some(to) = bom_row(ui, name, l.on_bom, false, can) {
        out = ask(CableField::OnBom, to.map_or("", |on| ecad_model::naming::words::flag_word(on != OnBom::LeftOut)));
    }
    out
}

/// The unit a stock length is typed in.
const METRE: &str = "m";

/// The buttons under device `c`'s part lines: add a line (called `add`; picked, to be typed), make the picked
/// accessory the main part, and take it off.
fn part_buttons(ui: &mut egui::Ui, c: DeviceId, lines: &[PartLine], add: &str, store: &mut FieldStore, can: bool) -> Vec<Out> {
    use ecad_electrical::reports::commands::bom;
    let run = |p: &bom::PartlineParams| ecad_engine::commands::line::<bom::Partline>(p).map_or_else(Out::Refused, Out::Line);
    let mut out = Vec::new();
    ui.add_space(space::S);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = space::XS;
        if ui.add_enabled(can, prim::Button::new(add).small()).clicked() {
            let line = bom::LineParams {
                // One piece, and nothing typed yet.
                qty: Some(Some(ecad_electrical::commands::input::TextOrNumber::Number(1.into()))),
                ..Default::default()
            };
            out.push(run(&bom::PartlineParams { device: Some(c.into()), add: Some(bom::AddParam::One(Box::new(line))), ..Default::default() }));
            store.pick(lines.len());
        }
        if let Some(l) = lines.get(store.picked).filter(|l| l.can_be_main) {
            let r = ui.add_enabled(can, prim::Button::new(tr!("workspace.detail.make_main_part")).small());
            prim::author_id(&r, "ecad.inspector.part.make_main");
            if r.on_hover_text(tr!("workspace.detail.make_main_part_hint")).clicked() {
                out.push(run(&bom::PartlineParams { device: Some(c.into()), line: Some(u64::from(l.n)), main: Some(true), ..Default::default() }));
                store.pick(0);
            }
        }
        // The picked accessory can be taken off; the main part, a half's and a strip's are the device's own.
        if let Some(l) = lines.get(store.picked).filter(|l| l.n != 0 && l.of == PartOf::Line)
            && ui.add_enabled(can, prim::Button::new(tr!("cables.editor.remove")).small()).clicked()
        {
            out.push(run(&bom::PartlineParams { device: Some(c.into()), line: Some(u64::from(l.n)), remove: Some(true), ..Default::default() }));
            store.pick(0);
        }
    });
    out
}

/// The picked part line of device `c` in its panel: its type, what it is and who it is bought from, the rest under
/// **More**, then the buttons. `lines` are as [`part_lines`] gives them; with `main`, the manufacturer and the part number are
/// left to the panel's own rows. Each answer is a command line to run, or why what was typed is refused.
pub(crate) fn device_part(
    ui: &mut egui::Ui, c: DeviceId, lines: Vec<PartLine>, main: bool, store: &mut FieldStore, can: bool,
) -> Vec<Result<String, ecad_electrical::CmdError>> {
    let parts = Parts { owner: PartsOwner::Device(c), lines };
    let mut out = Vec::new();
    if let Some(l) = parts.lines.get(store.picked_of(c, parts.lines.len())) {
        let ids = crate::inspector::PART;
        let own: &[&str] = if main { &["manufacturer", "manufacturer_part_no"] } else { &[] };
        let first: Vec<&str> = PART_BOUGHT.into_iter().chain(PART_MORE).chain(own.iter().copied()).collect();
        out.extend(part_fields(ui, &parts, l, ids, &first, store, can));
        if fold_head(ui, egui::Id::unique(PART_MORE_ID), tr!("inspector.device.more"), "", false) {
            let more: Vec<&str> = PART_BOUGHT.into_iter().chain(PART_FIRST).chain([PART_TYPE]).collect();
            out.extend(part_fields(ui, &parts, l, ids, &more, store, can));
        }
    }
    out.extend(part_buttons(ui, c, &parts.lines, tr!("devices.detail.accessory"), store, can));
    if let Some(e) = &store.error {
        ui.add(egui::Label::new(egui::RichText::new(e).size(ui_type::SMALL.size).color(ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
    }
    out.into_iter()
        .filter_map(|o| match o {
            Out::Line(line) => Some(Ok(line)),
            Out::Refused(why) => Some(Err(why)),
            _ => None,
        })
        .collect()
}

/// A cable's part value typed in Parts (BOM), as the cable editor's ask.
fn cable_part_ask(key: &str, value: &str) -> Option<crate::cables::editor::Ask> {
    use ecad_electrical::cables::CableField;
    use ecad_electrical::cables::commands::cables::CablenewParams;
    let field = match key {
        "manufacturer" => CableField::Manufacturer,
        "manufacturer_part_no" => CableField::ManufacturerPartNo,
        "description" => CableField::Description,
        "supplier" => CableField::Supplier,
        "supplier_part_no" => CableField::SupplierPartNo,
        "pack_size" => CableField::PackSize,
        "datasheet" => CableField::Datasheet,
        "link" => CableField::Link,
        _ => return None,
    };
    Some(crate::cables::editor::Ask::edit(field, CablenewParams::one(field, value)))
}

/// The stable id (author id) of the **More** head of a device's part.
pub const PART_MORE_ID: &str = "ecad.inspector.part.more";

/// What the panel asks the app for.
#[derive(Debug, Clone, PartialEq)]
enum Out {
    Go(Go),
    /// The Library's parts.
    Library,
    /// A command line to run; its refusal shows in the section it came from.
    Line(String),
    /// A part of the wire of the potential in this row of its table, and what it was picked as.
    Potential(usize, ecad_widgets::table::ColumnId, String),
    /// A value of a wire, or the cable it is a core of.
    Wire(crate::wires::set::Ask),
    /// Why what was typed is no command: shown where a refusal is.
    Refused(ecad_electrical::CmdError),
    /// A slot's Identity field, by its key, and the line to run.
    Slot(&'static str, String),
    Panel(crate::pages::project_panel::Action),
    /// A write from the Rating section.
    Rating(crate::wires::rating::RatingWrite),
    /// The cable editor's ask, on its cable.
    Cable(ecad_model::CableId, crate::cables::editor::Ask),
}

/// Draw the right panel for the Project workspace in `rect`.
pub fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let key = selected_key(t);
    show_with(t, ui, rect, key);
}

/// The part lines counted in the Parts list's picked row; none while no such row is picked, or it counts no device's part.
fn bought(t: &mut App) -> Option<Bought> {
    let project = t.project.clone()?;
    let list = &t.dialogs.reports.as_ref().filter(|r| r.preview && r.tab == crate::reports::panel::Tab::Bom)?.list.parts;
    let at = first(&list.table)?;
    let row = list.rows().get(at).filter(|r| !r.devices.is_empty())?;
    let (serial, purchase, kept) = (t.seen.project_serial, list.purchase, t.panel.devices.store.bought.take());
    let read = project.read(&mut t.cad.session, |p, _| {
        let seen = (serial, p.change_count(), purchase, at);
        // The list's rows follow a change a frame later: the same place can hold another row by then.
        let of = (&row.manufacturer, &row.manufacturer_part_no, &row.devices);
        if let Some(b) = kept.filter(|b| b.seen == seen && (&b.of.0, &b.of.1, &b.of.2) == of) {
            return b;
        }
        let doc = p.ledger.document();
        let same = |a: Option<&str>, b: Option<&str>| a.unwrap_or_default().trim().to_lowercase() == b.unwrap_or_default().trim().to_lowercase();
        let mut lines = Vec::new();
        for c in &row.devices {
            let rows = ecad_electrical::reports::bom::part_rows(doc, *c);
            let own = rows.first().map(|r| (r.manufacturer.clone().unwrap_or_default(), r.manufacturer_part_no.clone().unwrap_or_default()));
            let (manufacturer, number) = own.unwrap_or_default();
            // A blank field of a line is read as the project's, as the list counts it.
            let of_row = |r: &&ecad_electrical::reports::bom::PartSetRow| {
                let number = r.manufacturer_part_no.as_deref().or(r.unset.manufacturer_part_no());
                let manufacturer = r.manufacturer.as_deref().or(r.unset.manufacturer());
                same(number, row.manufacturer_part_no.as_deref()) && same(manufacturer, row.manufacturer.as_deref())
            };
            let counted: Vec<u8> = rows.iter().filter(of_row).map(|r| r.n).collect();
            let tag = ecad_electrical::devices::tags::tag_words(doc, *c);
            let of = part_lines((&manufacturer, &number, ""), &rows).into_iter().filter(|l| counted.contains(&l.n));
            lines.extend(of.map(|l| (*c, tag.clone(), l)));
        }
        let name = row.manufacturer_part_no.clone().or_else(|| row.description.clone()).unwrap_or_default();
        let of = (row.manufacturer.clone(), row.manufacturer_part_no.clone(), row.devices.clone());
        Bought { seen, of, name, manufacturer: row.manufacturer.clone().unwrap_or_default(), lines }
    });
    read.ok().filter(|b| !b.lines.is_empty())
}

/// The check picked in the Checks list, as the Checks card shows it: its words, its fixes and the way to it.
fn check_card(t: &mut App, ui: &mut egui::Ui, rect: Rect, key: crate::checks::list::CheckKey) {
    let Some(row) = t.panel.checks.source.row(key).cloned() else { return };
    let writable = t.project_writable();
    let mut acts = Vec::new();
    let body = rect.shrink2(vec2(space::L, space::M));
    crate::inspector::in_scroll(ui, body, "ecad.check.card", |ui| {
        // Spoken as it reads: the row beside it has the row's words.
        let label = crate::inspector::check_card::sentence(&row);
        crate::inspector::check_card::card(ui, &row, &label, writable, &mut acts);
    });
    for a in acts {
        t.panel_action(a);
    }
}

/// Every check the panel shows of the row picked, as it words them; `None` when it shows none of a list's rows (tests: the
/// same as the row's mark).
pub fn checks_listed(t: &mut App) -> Option<Vec<String>> {
    let about = match selected_key(t) {
        // A device's panel is Properties, whose Checks card asks for the device.
        Some(Selected::Device(c)) => vec![About::Device(c)],
        key => detail(t, key)?.about,
    };
    Some(t.checks_on(&about).rows.iter().map(|r| crate::checks::line(&r.check)).collect())
}

/// [`show`] for the row `key` (Draw's one selected cable shows the Cables detail so).
pub fn show_with(t: &mut App, ui: &mut egui::Ui, rect: Rect, key: Option<Selected>) {
    // The list last shown keeps its row picked while a tab that is no list shows another object.
    if let Some(Selected::Check(k)) = key
        && t.shell.state.tab() == crate::shell::Tab::Checks
    {
        check_card(t, ui, rect, k);
        return;
    }
    // What the panel needs read from the project before it is drawn: a picked slot's values, and the part
    // lines of the device or slot shown.
    let slot_info = match key {
        Some(Selected::Slot(i)) => crate::plc::slot_editor::info(t, i),
        _ => None,
    };
    let owner = slot_info.as_ref().and_then(|i| i.slot);
    let part_lines = owner
        .zip(t.project.clone())
        .and_then(|(c, p)| {
            let read = |p: &ecad_engine::Project| {
                let doc = p.ledger.document();
                (ecad_electrical::reports::bom::part_rows(doc, c), ecad_electrical::styles::parttype::names(doc))
            };
            p.read(&mut t.cad.session, |p, _| read(p)).ok()
        })
        .unwrap_or_default();
    (t.panel.devices.store.part_lines, t.panel.devices.store.part_types.own) = ((owner, part_lines.0), part_lines.1);
    t.panel.devices.store.network = owner.and_then(|c| crate::devices::network::of_device(t, c));
    let item = match key {
        Some(Selected::Report(_)) => t.dialogs.reports.as_ref().and_then(|r| r.picked_item()),
        _ => None,
    };
    t.panel.devices.store.item = item.zip(t.project.clone()).and_then(|(i, p)| {
        p.read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            doc.loose_parts().get(&i).map(|x| (i, PartLine::of_item(doc, x)))
        })
        .ok()
        .flatten()
    });
    t.panel.devices.store.bought = if matches!(key, Some(Selected::Report(_))) && item.is_none() { bought(t) } else { None };
    if let Some(Selected::Node(_)) = key
        && let Some(node) = t.dialogs.reports.as_ref().and_then(|r| r.io.node())
    {
        crate::plc::addresses::begin(t, node);
    }
    let mut slot_edit = None;
    let pulses = t.dialogs.reports.as_ref().map(|r| r.io.source.pulses.clone()).filter(|_| slot_info.is_some()).unwrap_or_default();
    if let Some(r) = t.dialogs.reports.as_mut() {
        r.io.slot_info = slot_info;
        if let Some(info) = r.io.slot_info.clone() {
            let mut st = std::mem::take(&mut r.io.slot_editor);
            crate::plc::slot_editor::begin(&mut st, &info);
            slot_edit = Some((info, st));
        }
    }
    let s = ecad_widgets::SHELL;
    let group = match key {
        Some(Selected::Strip(c) | Selected::Node(c)) => Some(c),
        _ => owner,
    };
    crate::power::heat_form::sync(t, key);
    let Some(d) = detail(t, key).map(|d| with_user_fields(t, d, group)) else {
        crate::shell::in_rect(ui, rect.shrink(space::L), "ecad.project.detail.none", |ui| {
            ui.label(egui::RichText::new(crate::text::label(NOTHING)).size(ui_type::BODY.size).color(ecad_widgets::color(s.text_3)));
        });
        return;
    };
    let found = t.checks_on(&d.about);
    let said = d.said(&found);
    let project = t.seen.project_serial;
    t.shell.panels.open_views = false;
    // Not while a revision is open: its edits would write to the live project behind it.
    let writable = t.project_writable();
    let (mut out, mut page_acts) = (Vec::new(), Vec::new());
    let mut store = std::mem::take(&mut t.panel.devices.store);
    let devices = &mut t.panel.devices;
    let mut cable_edit = t.dialogs.reports.as_mut().map(|r| &mut r.cables.edit);
    let full = rect.x_range();
    let rule = |ui: &mut egui::Ui| panel::rule(ui, full);
    crate::shell::in_rect(ui, rect.shrink2(vec2(space::L, space::M)), "ecad.project.detail", |ui| {
        egui::ScrollArea::vertical().id_salt("ecad.project.detail.scroll").auto_shrink([false, false]).show(ui, |ui| {
            // Rows are as wide as the card, less the scroll bar's room: a long one is cut, it never
            // widens the card.
            ui.set_max_width(ui.available_width() - space::M);
            if d.page_first {
                crate::inspector::page_head(ui, &mut t.settings.inspector, &t.props, &mut t.shell.state, writable, &mut page_acts);
                ui.add_space(space::M);
            }
            // The head: the name, where it is, the go-to.
            ui.horizontal(|ui| {
                let title_ink = if d.provisional { s.provisional } else { s.text };
                ui.label(
                    egui::RichText::new(&d.title).font(ecad_widgets::fonts::font(ui.ctx(), ui_type::OBJECT)).color(ecad_widgets::color(title_ink)),
                );
                if let Some((words, go)) = &d.go {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(prim::Button::new(&format!("\u{2192} {words}")).small()).clicked() {
                            out.push(Out::Go(go.clone()));
                        }
                    });
                }
            });
            ui.label(egui::RichText::new(&d.subtitle).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_2)));
            ui.add_space(space::S);
            // One check line: the first (the worst is listed first), and how many more there are.
            match said.split_first() {
                None if d.about.is_empty() => {}
                None if found.off => {
                    let words = tr!("workspace.detail.checks_off_on_its_page");
                    panel::status_pill(ui, Tone::Neutral, words, words);
                }
                None => {
                    let words = tr!("workspace.detail.no_checks_on_title", title = d.title.to_string());
                    panel::status_pill(ui, Tone::Ok, &words, &format!("\u{2713} {words}"));
                }
                Some(((c, tone), rest)) => {
                    ui.horizontal(|ui| {
                        // The line keeps room beside it for the count of the others.
                        let room = (ui.available_width() - if rest.is_empty() { 0.0 } else { MORE_W }).max(0.0);
                        ui.allocate_ui_with_layout(
                            vec2(room, ecad_widgets::tokens::size::CONTROL_SMALL),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| panel::status_pill(ui, *tone, c, c),
                        );
                        if !rest.is_empty() {
                            ui.label(
                                egui::RichText::new(tr!("workspace.detail.n_more", n = rest.len().to_string()))
                                    .size(ui_type::SMALL.size)
                                    .color(ecad_widgets::color(s.text_3)),
                            );
                        }
                    });
                }
            }
            for (words, tone) in &d.says {
                panel::status_pill(ui, *tone, words, words);
            }
            ui.add_space(space::S);
            rule(ui);
            // The cable editor, with the Rating section between Part
            // and Ends.
            if let (Some((cable, ends)), Some(ed)) = (&d.cable_editor, cable_edit.take()) {
                let mut mid = Vec::new();
                let mut middle = |ui: &mut egui::Ui| {
                    for sec in d.sections.iter().filter(|s| !s.title.is_empty()) {
                        mid.extend(draw_section(ui, sec, writable, &mut store));
                        panel::rule(ui, full);
                    }
                };
                let asks = crate::cables::editor::show(ui, ed, ends.clone(), writable, &|ui: &mut egui::Ui| panel::rule(ui, full), &mut middle);
                out.extend(mid);
                out.extend(asks.into_iter().map(|a| Out::Cable(*cable, a)));
                rule(ui);
            }
            if d.editor {
                let id = egui::Id::unique("ecad.project.detail.properties");
                if section_head(ui, id, tr!("cables.editor.identity"), tr!("cables.editor.set_here")) {
                    // Its name, description, location and function; a device's manufacturer and part number are
                    // in Parts (BOM), like a slot's.
                    out.extend(devices.show_group_editor(ui, writable).into_iter().map(Out::Panel));
                }
                rule(ui);
            }
            for sec in d.sections.iter().filter(|s| s.above && !s.title.is_empty()) {
                out.extend(draw_section(ui, sec, writable, &mut store));
                rule(ui);
            }
            if let (true, Some((info, st))) = (d.slot, slot_edit.as_mut()) {
                let id = egui::Id::unique("ecad.project.detail.slot");
                if section_head(ui, id, tr!("cables.editor.identity"), tr!("cables.editor.set_here")) {
                    let mut lines = Vec::new();
                    crate::plc::slot_editor::identity(ui, info, st, writable, &mut lines);
                    out.extend(lines.into_iter().map(|(k, l)| Out::Slot(k, l)));
                }
                rule(ui);
                if !info.pulses.is_empty() {
                    let id = egui::Id::unique("ecad.project.detail.pulses");
                    let said = info.pulses.iter().filter(|(.., p)| p.is_some()).count().to_string();
                    if section_head(ui, id, tr!("devices.test_pulse.test_pulses"), &said) {
                        let mut lines = Vec::new();
                        crate::plc::slot_editor::test_pulses(ui, info, &pulses, st, writable, &mut lines);
                        out.extend(lines.into_iter().map(|(k, l)| Out::Slot(k, l)));
                    }
                    rule(ui);
                }
            }
            // A cable's sections (the Rating section) were drawn inside the editor, after Part.
            if d.cable_editor.is_none() {
                for sec in d.sections.iter().filter(|s| !s.above && !s.title.is_empty()) {
                    out.extend(draw_section(ui, sec, writable, &mut store));
                    rule(ui);
                }
            }
            // Checks, at the foot: every check on it, each with its go-to, an open core with its fix.
            if !found.rows.is_empty() {
                let id = egui::Id::unique("ecad.project.detail.checks");
                if section_head(ui, id, tr!("cables.list.checks"), &said.len().to_string()) {
                    // Row for row what Checks found.
                    let mut lines = said.iter();
                    for together in crate::inspector::check_card::by_notes(&found.rows) {
                        let lines = lines.by_ref().take(together.len()).collect::<Vec<_>>();
                        if !crate::inspector::check_card::notes_open(ui, project, together) {
                            continue;
                        }
                        for (r, (words, tone)) in together.iter().zip(lines) {
                            panel::status_pill(ui, *tone, words, words);
                            if let Some(f @ ecad_electrical::checks::Fix::CoreOpen(..)) = r.check.fix
                                && ui.add(prim::Button::new(crate::text::label(crate::checks::panel::GO_TO_OPEN_END)).small()).clicked()
                            {
                                out.push(Out::Panel(crate::pages::project_panel::Action::CoreFix(f, 1)));
                            }
                            if r.check.page.is_none() {
                                continue;
                            }
                            let place = if r.locator.is_empty() { tr!("cables.manager.go_to") } else { &r.locator };
                            if ecad_widgets::control::link(ui, &format!("\u{2192} {place}")).clicked() {
                                out.push(Out::Panel(crate::pages::project_panel::Action::GotoCheck(Box::new(r.check.clone()))));
                            }
                        }
                    }
                }
                rule(ui);
            }
        });
    });
    t.panel.devices.store = store;
    for a in page_acts {
        t.inspector_action(a);
    }
    let mut slot_state = slot_edit.map(|(_, st)| st);
    for o in out {
        match o {
            Out::Line(line) => {
                let refusal = t.run_line(&line);
                t.panel.devices.store.ran(refusal);
            }
            Out::Potential(row, col, value) => {
                let refusal = match t.settings.potentials.commit(row, col, value) {
                    Ok(line) => t.run_line(&line),
                    Err(e) => Some(e.to_string()),
                };
                t.panel.devices.store.ran(refusal);
            }
            Out::Wire(crate::wires::set::Ask::Cable(cable)) => t.show_cores(cable),
            Out::Wire(crate::wires::set::Ask::Set(set)) => {
                let refusal = t.set_wires(set);
                t.panel.devices.store.ran(refusal);
            }
            Out::Refused(why) => t.panel.devices.store.ran(Some(why.to_string())),
            Out::Slot(key, line) => {
                let refusal = t.run_line(&line);
                if let Some(st) = slot_state.as_mut() {
                    crate::plc::slot_editor::ran(st, key, refusal);
                }
            }
            Out::Go(Go::Symbols(reps)) => {
                let _ = t.goto_symbols(&reps);
            }
            Out::Go(Go::Place(pg, at)) => t.goto_place(pg, at),
            Out::Library => {
                t.choose_workspace(crate::shell::Workspace::Library);
                t.shell.state.set_tab(crate::shell::Tab::Parts);
            }
            Out::Panel(a) => t.panel_action(a),
            Out::Rating(w) => t.rating_write(w),
            Out::Cable(k, a) => t.cable_ask(k, a),
        }
    }
    if let (Some(st), Some(r)) = (slot_state, t.dialogs.reports.as_mut()) {
        r.io.slot_editor = st;
    }
}

/// The Rating section, after Made as or Part; its folded line is the
/// result. A wire or cable with no rating data shows none, so a project that does not rate is
/// not nagged.
pub(crate) fn rating_section(r: Option<&ecad_electrical::circuits::circuit::Rating>, copy: &crate::wires::list::RatingCopy) -> Section {
    let Some(r) = r else { return Section::default() };
    let methods = if copy.methods.is_empty() { ecad_electrical::devices::ratings::dataset::METHODS.to_vec() } else { copy.methods.clone() };
    Section {
        title: tr!("cables.detail.rating"),
        hint: if r.iz.is_none() && r.voltdrop.is_err() { tr!("inspector.panel_page.no_data").to_string() } else { r.summary() },
        rating: Some(crate::wires::rating::Panel {
            rating: r.clone(),
            methods,
            from_supply: copy.drop_from_supply(r.subject),
            heat: copy.heat_of(r.subject),
            writable: false,
        }),
        ..Section::default()
    }
}

/// The quantity typed on the line of `r`: blank where it takes another's, which its field then shows faint.
pub(crate) fn typed_qty_of(r: &ecad_electrical::reports::bom::PartSetRow) -> String {
    if r.qty_typed { r.each.clone().unwrap_or_else(|| r.qty.clone()) } else { String::new() }
}

/// What the quantity of `r` is for each thing it serves, and in all.
fn in_all_of(r: &ecad_electrical::reports::bom::PartSetRow) -> Option<(String, String)> {
    Some((r.each.clone()?, r.qty.clone()))
}

/// The lines of a part list: the main part from the device's own manufacturer and part number, with the device's description as
/// the hint while the part has no words of its own, then its further part lines as read from the project.
pub(crate) fn part_lines(main: (&str, &str, &str), rows: &[ecad_electrical::reports::bom::PartSetRow]) -> Vec<PartLine> {
    let (manufacturer, manufacturer_part_no, description) = main;
    let own = |v: &Option<String>| v.clone().unwrap_or_default();
    let stored = rows.iter().find(|r| r.n == 0);
    let main = PartLine {
        n: 0,
        qty: stored.map_or_else(|| "1".to_string(), typed_qty_of),
        in_all: stored.and_then(in_all_of),
        description: stored.map(|r| own(&r.description)).unwrap_or_default(),
        described: stored.and_then(|r| r.described.clone()).unwrap_or_else(|| description.into()),
        manufacturer: manufacturer.into(),
        manufacturer_part_no: manufacturer_part_no.into(),
        supplier: stored.map(|r| own(&r.supplier)).unwrap_or_default(),
        supplier_part_no: stored.map(|r| own(&r.supplier_part_no)).unwrap_or_default(),
        pack_size: stored.map(|r| own(&r.pack_size)).unwrap_or_default(),
        datasheet: stored.map(|r| own(&r.datasheet)).unwrap_or_default(),
        link: stored.map(|r| own(&r.link)).unwrap_or_default(),
        on_bom: stored.map(|r| Ticks { now: r.on_bom, unset: r.on_bom_unset }).unwrap_or_default(),
        unset: stored.map(|r| r.unset.clone()).unwrap_or_default(),
        pieces: stored.is_some_and(|r| r.pieces),
        stock_length: stored.map(|r| own(&r.stock_length)).unwrap_or_default(),
        metres: stored.is_some_and(|r| r.metres),
        contacts: stored.map(|r| own(&r.contacts)).unwrap_or_default(),
        takes_contacts: stored.is_some_and(|r| r.takes_contacts),
        ..PartLine::default()
    };
    std::iter::once(main)
        .chain(rows.iter().filter(|r| r.n != 0).map(|r| PartLine {
            n: r.n,
            part_type: r.part_type.clone(),
            of: r.of.clone(),
            unset: r.unset.clone(),
            pieces: r.pieces,
            // What is typed is the line's own quantity; its field says the total under it.
            qty: typed_qty_of(r),
            in_all: in_all_of(r),
            description: own(&r.description),
            // The hint where none is typed; never stored.
            described: match (&r.described, &r.of) {
                (Some(d), _) => d.clone(),
                (None, PartOf::Line) => tr!("workspace.detail.new_part").to_string(),
                (None, _) => String::new(),
            },
            manufacturer: own(&r.manufacturer),
            manufacturer_part_no: own(&r.manufacturer_part_no),
            supplier: own(&r.supplier),
            supplier_part_no: own(&r.supplier_part_no),
            pack_size: own(&r.pack_size),
            datasheet: own(&r.datasheet),
            link: own(&r.link),
            on_bom: Ticks { now: r.on_bom, unset: r.on_bom_unset },
            stock_length: own(&r.stock_length),
            metres: r.metres,
            contacts: own(&r.contacts),
            takes_contacts: r.takes_contacts,
            can_be_main: r.can_be_main,
            kit: own(&r.kit),
            half: r.half.clone(),
            serves: own(&r.serves),
            can_serve: r.can_serve,
            ..PartLine::default()
        }))
        .collect()
}

/// The network connections of device `c`, as they were read before the panel is drawn.
pub(crate) fn network_section(t: &App, c: DeviceId) -> Section {
    let Some(p) = t.panel.devices.store.network.clone().filter(|p| p.device == c) else { return Section::default() };
    Section {
        title: tr!("devices.network.title"),
        folded: p.list.is_empty(),
        open_now: p.focus.is_some(),
        hint: crate::devices::network::summary(&p.list),
        network: Some(p),
        ..Section::default()
    }
}

/// The Parts (BOM) section every part-like item shows the same way (a device, a terminal, a PLC slot): a
/// line to pick a part from, then that part's detail. It comes after Identity: what goes into the BOM.
pub(crate) fn parts_section(parts: Parts) -> Section {
    Section {
        title: tr!("devices.detail.parts_bom"),
        hint: tr!("devices.detail.n_line", n = parts.lines.len() as u64),
        parts: Some(parts),
        ..Section::default()
    }
}

/// The Symbol section: each symbol with its pills (its page's type, its part), its place and a go-to.
pub(crate) fn symbol_section(rows: Vec<(String, String, Vec<&'static str>, Option<Go>)>) -> Section {
    Section {
        title: tr!("commands.actions.symbol"),
        hint: rows.len().to_string(),
        line_pills: rows.iter().map(|r| r.2.clone()).collect(),
        line_go: rows.iter().map(|r| r.3.clone()).collect(),
        lines: rows.into_iter().map(|r| (r.0, r.1)).collect(),
        ..Section::default()
    }
}

/// A symbol's pills: its page's type when it is not a schematic page (`SLD`, `Panel`, `Report`), then
/// its stored part (`Parent` for the head, `Child` for a contact, pole or terminal, `Generic` otherwise).
pub(crate) fn symbol_pills(page: ecad_electrical::devices::device_list::SymbolPage, part: ecad_model::PartRole) -> Vec<&'static str> {
    use ecad_electrical::devices::device_list::SymbolPage;
    use ecad_model::PartRole;
    let mut v = Vec::new();
    match page {
        SymbolPage::SingleLine => v.push("SLD"),
        SymbolPage::Panel => v.push(ecad_text_macros::tr!("wires.rating.panel")),
        SymbolPage::Generated => v.push(ecad_text_macros::tr!("reports.list.report")),
        SymbolPage::Schematic => {}
    }
    v.push(match part {
        PartRole::Head => ecad_text_macros::tr!("devices.detail.pill_parent"),
        PartRole::Other => ecad_text_macros::tr!("devices.detail.pill_generic"),
        _ => ecad_text_macros::tr!("devices.detail.pill_child"),
    });
    v
}
