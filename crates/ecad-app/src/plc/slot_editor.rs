//! Project ▸ PLC ▸ a slot selected: the right panel is the slot's editor.
//! Identity (type, ID, description, node and
//! slot, function and location as codes, start and address style), Detailed page, and Parts with its
//! accessories.
//!
//! Built only from the `ecad_widgets` components: Type is a
//! `Segmented`, Node a `Select`, ID, Description, Slot, Function, Location, Start, Maker and Part
//! number are `TextEntry`s, and values read from the drawing (a type it can't change) are plain `read_text`. No colour or size of its own.
//!
//! Every edit is one command, as typed at the command line: `plctype`, `setprop` (`tag`,
//! `description`, `function`, `location`, `manufacturer`, `manufacturer_part_no`), `plcslot`, `plcaddress`,
//! `plcchannels {rest}`, `plcterminals`, `partline {add}`. A refusal shows under its field.
//!
//! **Update map.** The slot's values are read from the project when the panel draws (one slot, a
//! handful of properties). A field being edited keeps its text until it is committed or the slot's
//! own value changes under it.

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_electrical::commands::input::{Said, TextOrNumber, Words};
use ecad_electrical::commands::request::line;
use ecad_electrical::plc::address::Style;
use ecad_electrical::plc::commands::address::{Plcaddress, PlcaddressParams};
use ecad_electrical::plc::commands::nodes::{Plcslot, PlcslotParams, Plctype, PlctypeParams};
use ecad_electrical::plc::node::{NodeRef, SlotKind, SlotType};
use ecad_electrical::plc::overview;
use ecad_electrical::plc::signals::SafetyRated;
use ecad_engine::plc::commands::channels::{Plcchannels, PlcchannelsParams};
use ecad_model::objects::plc::PlcType;
use ecad_model::{DeviceId, PageId};
use eframe::egui;
use serde_json::json;

use ecad_widgets::control::{Decor, Select, TextEntry, ValueBox, read_text};
use ecad_widgets::prim::Checkbox;

use crate::devices::test_pulse;
use crate::inspector::widgets as w;
use crate::plc::{addresses, offers};
use crate::shell::app::App;

/// The stable id (author id) its fields' ids start with (`ecad.plc.slot.editor.tag`).
pub const PANEL: &str = "ecad.plc.slot.editor";
/// The slot's symbols read for the Function and Location hints (a slot draws a body and channels).
const MAX_SYMBOLS: usize = 256;
/// The main part's note in Parts.
pub(crate) const MAIN_PART: &str = "main part";
/// The Node choice for a slot in no node.
pub(crate) const NO_NODE: &str = "None";

/// What the editor shows of one slot, read from the project.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Info {
    pub slot: Option<DeviceId>,
    pub tag: String,
    /// Its stated type.
    pub ty: Option<PlcType>,
    /// The colour of each PLC type.
    pub colours: super::colours::Colours,
    /// How many channels it has (`16`, or `4 DI, 2 DQ` of several kinds), empty for none yet; `None`: its type has none.
    pub channels: Option<String>,
    /// How many that is.
    pub count: Option<u32>,
    /// Its channels are of several kinds: whether their addresses follow the channel's place. `None`: of one kind.
    pub by_place: Option<bool>,
    /// It is drawn nowhere yet: its type can be any a slot has.
    pub undrawn: bool,
    /// What it draws from its node's backplane (`120 mA`); empty when it is not known.
    pub backplane: String,
    /// What it supplies to its node's backplane, empty when not set; `None`: it draws from it.
    pub supplies: Option<String>,
    /// `16 outputs, relay · -N01, slot 2`.
    pub subtitle: String,
    pub description: String,
    pub function: (String, &'static str),
    pub location: (String, &'static str),
    pub node: Option<String>,
    pub nodes: Vec<String>,
    pub slot_number: String,
    /// The first byte of its inputs and of its outputs, and whether it is pinned there; `None` when it has none.
    pub starts: [Option<(String, bool)>; 2],
    /// Who states it to be safety-rated, if anyone.
    pub safety: SafetyRated,
    /// The address styles it can have, its node's first, and which it has; none when it is in no node.
    pub styles: Vec<String>,
    pub style: usize,
    /// What the style picked would change.
    pub style_change: Option<Result<ecad_electrical::plc::addressing::Change, ecad_electrical::CmdError>>,
    /// The first page: (page, number, title).
    pub page: Option<(PageId, String, String)>,
    /// The channels drawn of those used or reserved, and how many those are.
    pub drawn: (usize, usize),
    /// The channels a symbol can draw that no page draws yet, by the numbers shown (`4-7`), and how many.
    pub to_place: (String, usize),
    pub manufacturer: String,
    pub manufacturer_part_no: String,
    pub parts: Vec<ecad_electrical::reports::bom::PartSetRow>,
    /// Its channels to say a test pulse of: the number shown, the address and what it says. Those of a safety channel, and any
    /// other that says something.
    pub pulses: Vec<(u32, String, Option<ecad_electrical::wires::pulses::Shown>)>,
    /// Its terminals as `plcterminals` takes them, empty when they are counted, and where they come from.
    pub terminals: String,
    pub terminals_from: ecad_electrical::plc::terminals::Source,
    /// Its supplies, commons and shields that no page draws, by their printed texts.
    pub terminals_left: Vec<String>,
}

/// The editor's state: field buffers by key (`(model value, text)`), the accessory form, a refusal.
#[derive(Debug, Clone, Default)]
pub struct State {
    slot: Option<DeviceId>,
    fields: BTreeMap<&'static str, (String, String)>,
    /// A refusal and the field it belongs to.
    error: Option<(&'static str, String)>,
    /// A type picked and waiting for **Change type** (the confirm step says what changes).
    pub pending_type: Option<PlcType>,
    /// A style picked and waiting for **Change addresses**, by its place in the choices.
    pub pending_style: Option<usize>,
    /// The table of its terminals is open.
    pub terminals_open: bool,
    /// The value-with-hint field opened for typing (function or location), and whether its entry
    /// takes the focus on the next frame.
    editing: Option<&'static str>,
    focus: bool,
}

impl State {
    /// Bring field `key` in step with the slot's `value`: an unedited field follows it.
    fn sync(&mut self, key: &'static str, value: &str) {
        let e = self.fields.entry(key).or_insert_with(|| (value.to_string(), value.to_string()));
        if e.0 != value {
            if e.1 == e.0 {
                e.1 = value.to_string();
            }
            e.0 = value.to_string();
        }
    }
}

/// The slot shown by tile `i`, read from the project.
pub fn info(t: &mut App, i: usize) -> Option<Info> {
    let r = t.dialogs.reports.as_ref()?;
    let tile = r.io.tiles.get(i)?;
    let c = tile.slot()?;
    let pulses = r.io.source.pulses_of(c);
    let pending_style = r.io.slot_editor.pending_style;
    let p = t.project()?.clone();
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let plc = p.derived().plc(doc);
        let slot = plc.slots.get(&c)?;
        let comp = doc.devices().get(&c)?;
        let own = |k: &str| comp.get(k).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
        let page = overview::pages_of(doc, c).first().copied();
        // Function and location are entry keys stored on the device,
        // shown as their codes; nothing is inherited. The hint says where the stored code comes
        // from: the box, page or project whose code it is where one of the slot's symbols is drawn
        // (a box first), else `set here`.
        let symbols: Vec<_> = doc.representations_of(ecad_model::Subject::Device(c)).map(|(_, r)| r).take(MAX_SYMBOLS).collect();
        let mut boxes = ecad_electrical::locations::BoxCache::default();
        let mut aspect = |a: ecad_electrical::locations::designations::Aspect, l: ecad_electrical::locations::Located| -> (String, &'static str) {
            match l.value.clone() {
                Some(code) => {
                    let hint: ecad_electrical::locations::Hint = ecad_electrical::locations::stored_hint(doc, a, &symbols, &l, &mut boxes);
                    (code, hint.words())
                }
                None if l.missing() => ("?".to_string(), tr!("plc.slot_editor.not_in_the_list")),
                None => (String::new(), ""),
            }
        };
        let function = aspect(ecad_electrical::locations::designations::Aspect::Function, ecad_electrical::locations::resolve_function(doc, c));
        let location = aspect(ecad_electrical::locations::designations::Aspect::Location, ecad_electrical::locations::resolve(doc, c));
        let own_style = ecad_electrical::plc::edit::slot_of(doc, c).and_then(|m| m.address_style).map(Style::of_stored);
        let (node, styles) = match slot.node {
            NodeRef::Node(r) => (
                plc.nodes.get(&r).map(|x| x.tag.clone()),
                addresses::choices(tr!("plc.addresses.as_its_node", example = addresses::example(Style::of(doc, r)))),
            ),
            _ => (None, Vec::new()),
        };
        let used: Vec<u32> = slot.chans.iter().filter(|(_, x)| !x.state().is_free()).map(|(i, _)| *i).collect();
        let drawn = used.iter().filter(|i| slot.chans.get(i).is_some_and(|x| !x.cells.is_empty())).count();
        let starts = {
            let b = plc.blocks.get(&c).copied().unwrap_or_default();
            let of = |has: bool, block: Option<(u32, u32)>, pin: Option<u32>| {
                has.then(|| (block.map(|x| x.0).or(pin).map(|n| n.to_string()).unwrap_or_default(), pin.is_some()))
            };
            [
                of(slot.places.iter().any(|p| p.0.is_some()), b.input, b.pinned.input),
                of(slot.places.iter().any(|p| p.1.is_some()), b.output, b.pinned.output),
            ]
        };
        let kind = crate::text::said(&slot.kind);
        let data = ecad_electrical::plc::edit::slot_of(doc, c);
        let kinds = ecad_electrical::plc::signals::kind_counts(data.into_iter().flat_map(|m| (0..m.channel_count()).filter_map(|i| m.signal_of(i))));
        let parts = part_rows(ecad_electrical::reports::bom::part_set(doc, c), own("manufacturer"), own("manufacturer_part_no"), kind.clone());
        Some(Info {
            slot: Some(c),
            tag: slot.tag.clone(),
            ty: data.map(|m| m.plc_type.clone()),
            colours: super::colours::Colours::of(doc),
            channels: (slot.has_channels || slot.ty.keeps_channels()).then(|| match kinds.as_slice() {
                [] => String::new(),
                [(_, n)] if slot.ty.first_signal().is_some() => n.to_string(),
                kinds => ecad_electrical::plc::signals::counts_words(kinds),
            }),
            count: slot.has_channels.then_some(slot.channels),
            by_place: data.filter(|_| kinds.len() > 1).map(ecad_model::objects::plc::PlcSlot::is_by_place),
            undrawn: symbols.is_empty(),
            backplane: crate::plc::list::milliamps(ecad_electrical::plc::edit::slot_of(doc, c).and_then(|m| m.backplane_current_drawn).map(|a| a.0)),
            supplies: data.filter(|m| m.feeds_backplane()).map(|m| crate::plc::list::milliamps(m.backplane_capacity.map(|a| a.0))),
            subtitle: match (&node, slot.slot_number) {
                (Some(node), Some(n)) => {
                    tr!("plc.slot_editor.kind_node_and_slot", kind = kind.to_string(), node = node.to_string(), slot_number = n.to_string())
                }
                (node, _) => {
                    let node = node.clone().unwrap_or_else(|| tr!("plc.list.no_node").to_string());
                    tr!("plc.slot_editor.kind_and_node", kind = kind.to_string(), node = node)
                }
            },
            description: slot.description.clone().unwrap_or_default(),
            function,
            location,
            node,
            nodes: plc.nodes_by_tag().iter().map(|r| r.tag.clone()).take(64).collect(),
            slot_number: slot.slot_number.map(|s| s.to_string()).unwrap_or_default(),
            starts,
            safety: slot.safety,
            style_change: pending_style
                .filter(|_| !styles.is_empty())
                .map(|i| ecad_electrical::plc::commands::address::preview(doc, &style_params(c, i))),
            styles,
            style: addresses::place_of(own_style),
            page: page.map(|pg| {
                (pg, ecad_electrical::references::cables::page_number(doc, pg), doc.pages().get(&pg).map(|x| x.title.to_string()).unwrap_or_default())
            }),
            drawn: (drawn, used.len()),
            to_place: ecad_electrical::plc::commands::page::left_of(doc, c)
                .map(|l| (crate::shell::plc_card::runs(slot.first, &l.missing), l.missing.len()))
                .unwrap_or_default(),
            manufacturer: own("manufacturer").unwrap_or_default(),
            manufacturer_part_no: own("manufacturer_part_no").unwrap_or_default(),
            parts,
            pulses,
            terminals: slot.terminals.as_ref().map(|t| ecad_electrical::plc::terminals::rows_text(t, slot.first)).unwrap_or_default(),
            terminals_from: slot.terminals_from,
            terminals_left: ecad_electrical::plc::terminals::not_drawn(doc, c).iter().map(|(x, _)| x.name.to_string()).collect(),
        })
    })
    .ok()
    .flatten()
}

/// The Parts rows as shows them: the slot's main part (named for what the slot is, its
/// manufacturer and part number, `main part`), then each accessory line, every quantity as `×1`. Empty
/// only when the slot has no part at all (no manufacturer, no part number, no lines).
pub fn part_rows(
    set: Vec<ecad_electrical::reports::bom::PartSetRow>, manufacturer: Option<String>, manufacturer_part_no: Option<String>, what: String,
) -> Vec<ecad_electrical::reports::bom::PartSetRow> {
    if set.is_empty() && manufacturer.is_none() && manufacturer_part_no.is_none() {
        return Vec::new();
    }
    let main = ecad_electrical::reports::bom::PartSetRow {
        n: 0,
        part_type: None,
        of: ecad_electrical::reports::bom::PartOf::Line,
        unset: Default::default(),
        pieces: false,
        qty: "1".into(),
        qty_typed: true,
        each: None,
        manufacturer,
        manufacturer_part_no,
        description: Some(what),
        described: None,
        supplier_part_no: None,
        supplier: None,
        datasheet: None,
        link: None,
        pack_size: None,
        on_bom: ecad_model::objects::parts::OnBom::Listed,
        on_bom_unset: ecad_model::objects::parts::OnBom::Listed,
        stock_length: None,
        contacts: None,
        takes_contacts: false,
        metres: false,
        can_be_main: false,
        kit: None,
        half: None,
        serves: None,
        can_serve: false,
        note: Some(crate::text::label(MAIN_PART).into()),
    };
    std::iter::once(main)
        .chain(set.into_iter().filter(|r| r.n != 0))
        .map(|mut r| {
            r.qty = format!("\u{d7}{}", r.qty);
            r
        })
        .collect()
}

/// What a field's commit runs, or `None` when nothing changed.
pub fn field_line(c: DeviceId, key: &str, value: &str) -> Option<String> {
    let v = value.trim();
    let setprop =
        |k: &str| format!("setprop {}", json!({"device": c.hex(), "key": k, "value": if v.is_empty() { serde_json::Value::Null } else { json!(v) }}));
    Some(match key {
        "tag" => format!("setprop {}", json!({"device": c.hex(), "key": "tag", "value": v, "conflict": "swap"})),
        "description" | "function" | "location" | "manufacturer" | "manufacturer_part_no" => setprop(key),
        "channels" => setprop("plc.channels"),
        "backplane" => setprop("rating.backplane_current_drawn"),
        "supplies" => setprop("rating.backplane_capacity"),
        "groups" => setprop("plc.groups"),
        "safety" => setprop("plc.safety_rated"),
        "slot" => {
            line::<Plcslot>(&PlcslotParams { slot: c.hex(), node: None, slot_number: Some(TextOrNumber::Text(v.to_string())), swap: None }).ok()?
        }
        "input_start" | "output_start" => {
            let start = Some((!v.is_empty()).then(|| TextOrNumber::Text(v.to_string())));
            let mut p = PlcaddressParams { slot: Some(c.hex()), ..PlcaddressParams::default() };
            if key == "input_start" {
                p.input_start = start;
            } else {
                p.output_start = start;
            }
            line::<Plcaddress>(&p).ok()?
        }
        _ => return None,
    })
}

/// One field set here: its label, its input (with a grey hint at the right), its refusal under
/// it; a commit (Enter or leaving it) with a changed value asks for its command.
#[allow(clippy::too_many_arguments)]
fn field(
    ui: &mut egui::Ui, st: &mut State, lines: &mut Vec<(&'static str, String)>, c: DeviceId, writable: bool, key: &'static str, label: &str,
    placeholder: &str, hint: &str,
) {
    let invalid = st.error.as_ref().is_some_and(|(k, _)| *k == key);
    // Function and location are values with a hint: the code and where it comes from, in a box
    // that opens its entry when clicked.
    let boxed = matches!(key, "function" | "location");
    let name = format!("{PANEL}.{key}");
    if boxed && st.editing != Some(key) {
        let shown = st.fields.get(key).map(|e| e.0.clone()).unwrap_or_default();
        let clicked =
            w::row(ui, label, |ui| ui.add_enabled_ui(writable, |ui| ValueBox::new(&shown, label).author_id(&name).hint(hint).show(ui)).inner)
                .clicked();
        if clicked && writable {
            st.editing = Some(key);
            st.focus = true;
        }
        error_line(ui, st, key);
        return;
    }
    let id = ui.make_persistent_id((PANEL, key));
    let focus = std::mem::take(&mut st.focus);
    let Some(entry) = st.fields.get_mut(key) else { return };
    let r = w::row(ui, label, |ui| {
        ui.add_enabled_ui(writable, |ui| {
            // The slot's ID is its key identity value: bold.
            TextEntry::new(&mut entry.1, label)
                .author_id(&name)
                .id(id)
                .placeholder(placeholder)
                .hint(hint)
                .bold(key == "tag")
                .invalid(invalid.then_some(""))
                .show(ui)
        })
        .inner
    });
    if focus {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let done = r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    if boxed && done {
        st.editing = None;
    }
    if done
        && entry.1.trim() != entry.0.trim()
        && let Some(l) = field_line(c, key, &entry.1)
    {
        lines.push((key, l));
    }
    error_line(ui, st, key);
}

/// The refusal under field `key`, if it has one.
fn error_line(ui: &mut egui::Ui, st: &State, key: &str) {
    if let Some((k, m)) = &st.error
        && *k == key
    {
        ui.label(w::rich(ui, m, ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
    }
}

/// The fields of the first byte of a slot's inputs and of its outputs.
const STARTS: [&str; 2] = ["input_start", "output_start"];

/// Bring the editor's fields in step with slot `info` before it is drawn (another slot starts afresh).
pub(crate) fn begin(st: &mut State, info: &Info) {
    if st.slot != info.slot {
        *st = State { slot: info.slot, ..State::default() };
    }
    let channels = info.channels.clone().unwrap_or_default();
    for (k, v) in [
        ("tag", info.tag.as_str()),
        ("description", info.description.as_str()),
        ("channels", channels.as_str()),
        ("backplane", info.backplane.as_str()),
        ("supplies", info.supplies.as_deref().unwrap_or_default()),
        ("slot", info.slot_number.as_str()),
    ] {
        st.sync(k, v);
    }
    for (k, start) in STARTS.into_iter().zip(&info.starts) {
        st.sync(k, start.as_ref().map_or("", |(v, _)| v.as_str()));
    }
}

/// A slot's Identity: what a device has (tag, description), then what only a slot has (its type, its
/// node, its place there and where its addresses start). Each commit is pushed to `lines` with its
/// field's key.
pub(crate) fn identity(ui: &mut egui::Ui, info: &Info, st: &mut State, writable: bool, lines: &mut Vec<(&'static str, String)>) {
    let Some(c) = info.slot else { return };
    field(ui, st, lines, c, writable, "tag", tr!("cables.editor.tag"), "-A03", "");
    field(ui, st, lines, c, writable, "description", tr!("cables.editor.description"), tr!("plc.slot_editor.what_the_slot_is_for"), "");
    // Every slot type by its code and name, or one of the person's own; once drawn, only those whose symbols have the
    // same terminals.
    w::row(ui, tr!("checks.which.field_plc_type"), |ui| {
        let id = format!("{PANEL}.type");
        let label = tr!("checks.which.field_plc_type");
        let Some(shown) = st.pending_type.as_ref().or(info.ty.as_ref()) else { return };
        let list = offers::types(&info.colours, !info.undrawn);
        let words = offers::type_words(shown);
        let fixed = !info.undrawn && !SlotKind::of_stated(shown).is_on_io_body();
        if fixed {
            let r = read_text(ui, &words, Decor::default(), label);
            ecad_widgets::prim::author_id(&r, &id);
            return;
        }
        let swatch = info.colours.hue(SlotKind::of_stated(shown)).map(|h| ecad_model::palette::wire::WireColors::one(h.shown()));
        let current = offers::value_of(shown);
        let r = ui
            .add_enabled_ui(writable, |ui| ecad_widgets::pick::PickSelect::new(&list, &current, &words, label).author_id(&id).swatch(swatch).show(ui))
            .inner;
        if let Some(to) = r.picked.map(offers::picked_type) {
            st.pending_type = None;
            st.error = None;
            match SlotType::read(&to) {
                Some(to) if info.ty.as_ref().is_some_and(|now| offers::value_of(now) == to.text()) => {}
                Some(to) => st.pending_type = Some(to.0),
                None => st.error = Some(("type", tr!("plc.offers.name_too_long").into())),
            }
        }
    });
    // The confirm step: what the change does to the signals.
    if let (Some(to), Some(from)) = (st.pending_type.clone(), info.ty.as_ref().map(SlotKind::of_stated)) {
        let words = tr!(
            "plc.slot_editor.change_tag_to_to_to2",
            tag = info.tag.to_string(),
            to = match SlotKind::of_stated(&to) {
                SlotKind::Drive | SlotKind::Custom => offers::type_words(&to),
                t => ecad_electrical::plc::node::with_article(t),
            },
            to2 = ecad_electrical::plc::node::change_words(from, SlotKind::of_stated(&to), info.count)
        );
        ui.add(egui::Label::new(w::rich(ui, words, ecad_widgets::tokens::ui_type::SMALL, w::text_2())).wrap());
        let (yes, no) = ui
            .horizontal(|ui| {
                let yes =
                    ui.push_id(format!("{PANEL}.type.confirm"), |ui| w::button(ui, tr!("plc.slot_editor.change_type"), true, None)).inner.clicked();
                (yes, w::button(ui, tr!("agent.undo_session.cancel"), false, None).clicked())
            })
            .inner;
        if yes && let Ok(l) = line::<Plctype>(&PlctypeParams { slot: c.hex(), plc_type: Said(SlotType(to)) }) {
            lines.push(("type", l));
        }
        if yes || no {
            st.pending_type = None;
        }
    }
    if let Some(("type", m)) = st.error.as_ref().map(|(k, m)| (*k, m)) {
        ui.label(w::rich(ui, m, ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
    }
    if info.channels.is_some() {
        field(ui, st, lines, c, writable, "channels", tr!("plc.list.channels"), "4 DI, 4 DQ", "");
    }
    // Where its inputs and outputs start, for a slot that has channels of several kinds.
    if let Some(by_place) = info.by_place {
        let label = tr!("plc.slot_editor.channel_addresses");
        w::row(ui, label, |ui| {
            let options = [tr!("plc.slot_editor.each_kind_from_its_first_bit"), tr!("plc.slot_editor.by_the_channels_place")];
            let mut picked = usize::from(by_place);
            let id = format!("{PANEL}.groups");
            let r = ui.add_enabled_ui(writable, |ui| Select::new(&mut picked, &options, label).author_id(&id).show(ui)).inner;
            if r.changed()
                && let Some(l) = field_line(c, "groups", if picked == 1 { "by_place" } else { "separate" })
            {
                lines.push(("groups", l));
            }
        });
        error_line(ui, st, "groups");
    }
    // Safety-rated, ticked here; what the part states is read, and says it is the part's.
    let name = format!("{PANEL}.safety");
    w::row(ui, tr!("plc.list.safety"), |ui| {
        let words = tr!("plc.slot_editor.safety_rated");
        if info.safety == SafetyRated::Part {
            let r = read_text(
                ui,
                words,
                Decor { hint: tr!("plc.slot_editor.from_the_part"), ..Decor::default() },
                tr!("plc.slot_editor.safety_rated_by_the_part"),
            );
            ecad_widgets::prim::author_id(&r, &name);
            return;
        }
        let mut on = info.safety.is_rated();
        let r = ui.add_enabled_ui(writable, |ui| Checkbox::new(&mut on, words).show(ui)).inner;
        ecad_widgets::prim::author_id(&r, &name);
        if r.changed()
            && let Some(l) = field_line(c, "safety", if on { "yes" } else { "" })
        {
            lines.push(("safety", l));
        }
    });
    error_line(ui, st, "safety");
    w::row(ui, tr!("shell.ribbon.node"), |ui| {
        let options: Vec<&str> = info.nodes.iter().map(String::as_str).chain([crate::text::label(NO_NODE)]).collect();
        // None is the last, known by its place: its word is another one in another language.
        let none = info.nodes.len();
        let at = info.node.as_ref().and_then(|r| info.nodes.iter().position(|o| o == r)).unwrap_or(none);
        let mut picked = at;
        let id = format!("{PANEL}.node");
        let r = ui.add_enabled_ui(writable, |ui| Select::new(&mut picked, &options, tr!("shell.ribbon.node")).author_id(&id).show(ui)).inner;
        if r.changed() && picked != at {
            let node = Some(info.nodes.get(picked).cloned());
            if let Ok(l) = line::<Plcslot>(&PlcslotParams { slot: c.hex(), node, slot_number: None, swap: None }) {
                lines.push(("node", l));
            }
        }
    });
    field(ui, st, lines, c, writable, "slot", tr!("plc.slot"), "", "");
    let labels = [tr!("plc.addresses.first_input_byte"), tr!("plc.addresses.first_output_byte")];
    for ((key, label), start) in STARTS.into_iter().zip(labels).zip(&info.starts) {
        if let Some((_, pinned)) = start {
            field(ui, st, lines, c, writable, key, label, "", if *pinned { crate::text::label("pinned") } else { tr!("wires.set.automatic") });
        }
    }
    address_style(ui, info, st, writable, lines, c);
    match info.supplies {
        Some(_) => field(ui, st, lines, c, writable, "supplies", tr!("plc.detail.backplane_capacity"), "", ""),
        None => field(ui, st, lines, c, writable, "backplane", tr!("plc.detail.backplane_current_drawn"), "", ""),
    }
    terminals(ui, info, st, writable, lines, c);
}

/// The field of the slot's terminals.
const TERMINALS: &str = "terminals";

/// The slot's terminals: where they come from, and the table to type or paste them in, for the slot or for its part.
fn terminals(ui: &mut egui::Ui, info: &Info, st: &mut State, writable: bool, lines: &mut Vec<(&'static str, String)>, c: DeviceId) {
    use ecad_electrical::plc::commands::terminals::{Plcterminals, PlcterminalsParams};
    use ecad_electrical::plc::terminals::Source;
    let label = tr!("reports.panel.terminals");
    let from = match info.terminals_from {
        Source::Counted => tr!("plc.slot_editor.terminals_counted"),
        Source::Slot => tr!("plc.slot_editor.terminals_of_slot"),
        Source::Part => tr!("plc.slot_editor.terminals_of_part"),
    };
    w::row(ui, label, |ui| {
        let r = read_text(ui, from, Decor::default(), &format!("{label}: {from}"));
        ecad_widgets::prim::author_id(&r, &format!("{PANEL}.terminals.from"));
    });
    let button = |ui: &mut egui::Ui, name: &str, words: &str, on: bool| {
        let id = format!("{PANEL}.terminals.{name}");
        let r = ui.push_id(&id, |ui| ui.add_enabled_ui(on, |ui| w::button(ui, words, false, None)).inner).inner;
        ecad_widgets::prim::author_id(&r, &id);
        r.clicked()
    };
    let mut run = |p: PlcterminalsParams| lines.extend(line::<Plcterminals>(&p).ok().map(|l| (TERMINALS, l)));
    if !st.terminals_open {
        if !info.terminals_left.is_empty() {
            w::row(ui, tr!("plc.slot_editor.terminals_left"), |ui| {
                ui.add(egui::Label::new(w::rich(ui, info.terminals_left.join(", "), ecad_widgets::tokens::ui_type::BODY, w::text_2())).wrap());
            });
            if button(ui, "draw", tr!("plc.slot_editor.terminals_draw"), writable && info.page.is_some()) {
                run(PlcterminalsParams { slot: c.hex(), draw: Some(Vec::new()), ..Default::default() });
            }
        }
        st.terminals_open = button(ui, "open", tr!("plc.slot_editor.terminals_edit"), writable);
        return;
    }
    st.sync(TERMINALS, &info.terminals);
    ui.add(egui::Label::new(w::rich(ui, tr!("plc.slot_editor.terminals_columns"), ecad_widgets::tokens::ui_type::SMALL, w::text_2())).wrap());
    let mut set = |rows: Option<String>, for_part: bool| {
        run(PlcterminalsParams { slot: c.hex(), rows: Some(rows), for_part: for_part.then_some(true), ..Default::default() });
    };
    if let Some((_, text)) = st.fields.get_mut(TERMINALS) {
        let id = format!("{PANEL}.terminals");
        ui.add_enabled_ui(writable, |ui| ecad_widgets::control::TextArea::new(text, label).author_id(&id).rows(10).show(ui));
        let rows = Some(text.clone()).filter(|t| !t.trim().is_empty());
        ui.horizontal_wrapped(|ui| {
            if button(ui, "slot", tr!("plc.slot_editor.terminals_set"), writable) {
                set(rows.clone(), false);
            }
            if button(ui, "part", tr!("plc.slot_editor.terminals_for_part"), writable && !info.manufacturer_part_no.is_empty()) {
                set(rows, true);
            }
        });
    }
    if button(ui, "close", tr!("agent.undo_session.cancel"), true) {
        st.terminals_open = false;
        st.fields.remove(TERMINALS);
    }
    error_line(ui, st, TERMINALS);
}

/// The field of what a channel does with a test pulse.
const TEST_PULSE: &str = "test_pulse";

/// What each of the slot's channels does with a test pulse.
pub(crate) fn test_pulses(
    ui: &mut egui::Ui, info: &Info, offers: &test_pulse::Offers, st: &State, writable: bool, lines: &mut Vec<(&'static str, String)>,
) {
    let Some(c) = info.slot else { return };
    for (channel, address, now) in &info.pulses {
        let row = tr!("devices.test_pulse.channel", channel = channel.to_string());
        let row = if address.is_empty() { row } else { format!("{row} \u{b7} {address}") };
        let label = tr!("devices.test_pulse.of_channel", channel = channel.to_string());
        let id = format!("{PANEL}.{TEST_PULSE}.{channel}");
        let picked = w::row(ui, &row, |ui| test_pulse::show(ui, offers, c, now.as_ref(), (&label, &id), writable));
        let line = picked.and_then(|v| test_pulse::set_line(c, &test_pulse::On::Channels(&[*channel]), now.as_ref(), &v).ok());
        lines.extend(line.map(|l| (TEST_PULSE, l)));
    }
    error_line(ui, st, TEST_PULSE);
}

/// Slot `c`'s own address style at place `i` of its choices, as the command takes it.
fn style_params(c: DeviceId, i: usize) -> PlcaddressParams {
    PlcaddressParams { slot: Some(c.hex()), style: Some(addresses::style_at(i)), ..PlcaddressParams::default() }
}

/// The slot's own address style, over its node's: picked here, and made once what it changes is accepted.
fn address_style(ui: &mut egui::Ui, info: &Info, st: &mut State, writable: bool, lines: &mut Vec<(&'static str, String)>, c: DeviceId) {
    if info.styles.is_empty() {
        return;
    }
    let label = tr!("plc.addresses.address_style");
    let options: Vec<&str> = info.styles.iter().map(String::as_str).collect();
    let mut picked = st.pending_style.unwrap_or(info.style);
    let id = format!("{PANEL}.style");
    let r = w::row(ui, label, |ui| ui.add_enabled_ui(writable, |ui| Select::new(&mut picked, &options, label).author_id(&id).show(ui)).inner);
    if r.changed() {
        st.pending_style = (picked != info.style).then_some(picked);
        st.error = None;
        // What it changes is read from the project before the next frame.
        ui.ctx().request_repaint();
    } else if let (Some(i), Some(change)) = (st.pending_style, &info.style_change) {
        match change {
            Ok(change) => addresses::show_change(ui, change),
            Err(why) => {
                ui.label(w::rich(ui, why.to_string(), ecad_widgets::tokens::ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
        }
        if let Some(yes) = addresses::confirm(ui, writable && change.is_ok()) {
            if yes && let Ok(l) = line::<Plcaddress>(&style_params(c, i)) {
                lines.push(("style", l));
            }
            st.pending_style = None;
        }
    }
    error_line(ui, st, "style");
}

/// What running `key`'s command said: a refusal shows under its field.
pub(crate) fn ran(st: &mut State, key: &'static str, refusal: Option<String>) {
    if refusal.is_none() {
        // It reads what is stored again: `90` typed as a current reads `90 mA`.
        st.fields.remove(key);
        if key == TERMINALS {
            st.terminals_open = false;
        }
    }
    st.error = refusal.map(|m| (key, m));
}

/// What can be done about where slot `info` is drawn, each as a label and its command line: draw the
/// channels not drawn yet of one that a page shows.
pub(crate) fn page_actions(info: &Info) -> Vec<(String, String)> {
    let Some(c) = info.slot else { return Vec::new() };
    let left = info.to_place.1;
    match &info.page {
        Some(_) if left > 0 => {
            let words = if left == 1 { tr!("plc.slot_editor.draw_the_missing_channel") } else { tr!("plc.slot_editor.draw_the_missing_channels") };
            let p = PlcchannelsParams { slot: Some(c.hex()), rest: Some(true), ..PlcchannelsParams::default() };
            line::<Plcchannels>(&p).ok().map(|l| (words.to_string(), l)).into_iter().collect()
        }
        Some(_) => Vec::new(),
        None => Vec::new(),
    }
}
