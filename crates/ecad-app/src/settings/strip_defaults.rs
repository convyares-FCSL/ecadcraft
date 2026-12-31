//! Settings ▸ Terminals and connectors: the project's strip defaults, what every terminal strip takes where it sets
//! nothing of its own.
//!
//! - **Strip parts**: one row per accessory and per terminal type, one entry per part field. A strip's own field wins
//!   over the project's; a strip's blank field takes it, field by field
//!   ([`ecad_electrical::terminal_strips::parts`]). Feed-through's is the default of a strip's main part.
//! - **Jumper bars and markers**: the bar length and markers per card a strip without its own takes.
//!
//! An entry writes when it is left with its text changed (Enter, Tab or a click elsewhere; Escape puts the text back):
//! one `strippart {project: true}` or `strip {project: true}`, one transaction, so an agent sets the same through the
//! same commands. A blank entry clears the project's field. Nothing is kept here but the text being typed.
//!
//! Not here: a strip's offer (its own, on the Device panel), and the registry defaults of strip pages and connectors
//! (the page's Defaults card).

use crate::reports::report::Names;
use ecad_model::objects::fields::FieldId;
use std::borrow::Cow;
use std::collections::BTreeMap;

use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::terminal_strips::commands::strip::{Strip, StripParams, Strippart, StrippartParams};
use ecad_electrical::terminal_strips::parts::{self, Owner, Slot};
use ecad_model::naming::words::Word;
use ecad_model::objects::devices::StripPart;
use ecad_model::objects::parts::{OnBom, PartField, PartLine};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{Checkbox, author_id};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

use crate::settings::page::group_row;
use crate::shell::app::App;

/// Stable ids (author ids): a part field's entry, followed by `.<item>.<field>` (`end_stop.manufacturer`, `terminal_block_pe.supplier_part_no`).
pub const PART: &str = "ecad.strip_defaults.part";
/// The jumper bar length's entry and the markers per card's: followed by `.bar_length` or `.marker_card`.
pub const SIZE: &str = "ecad.strip_defaults.size";

/// The part fields shown, each with its entry's width where there is room for all.
const FIELDS: [(PartField, f32); 7] = [
    (PartField::Manufacturer, 90.0),
    (PartField::ManufacturerPartNo, 100.0),
    (PartField::Supplier, 85.0),
    (PartField::SupplierPartNo, 90.0),
    (PartField::Description, 100.0),
    (PartField::Qty, 36.0),
    (PartField::PackSize, 50.0),
];
/// The two web addresses, on a line of their own under the others: a part's are longer than a column here.
const ADDRESSES: [PartField; 2] = [PartField::Datasheet, PartField::Link];
/// The most a text entry grows by where the window is wide.
const GROWS: f32 = 60.0;
/// An item's height: its two lines of entries, with the room round them.
const PART_H: f32 = 2.0 * size::CONTROL + space::XS + 2.0 * space::S;
/// The parts' pages, as the page shown is kept.
const PAGES: &str = "ecad.strip_defaults.pages";
/// The item name column.
const ITEM_W: f32 = 120.0;
/// A size entry's width.
const SIZE_W: f32 = 80.0;

/// What is being typed, by entry id: (the value it was typed over, the text). A value changed elsewhere (undo, an
/// agent, the command line) drops the typing. And the last refusal, by entry id.
#[derive(Debug, Default)]
pub struct StripDefaultsView {
    edits: BTreeMap<String, (String, String)>,
    error: Option<(String, String)>,
}

impl StripDefaultsView {
    /// The last refusal, shown under its card.
    pub fn error(&self) -> Option<&str> {
        self.error.as_ref().map(|(_, why)| why.as_str())
    }
}

/// One of the two sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    BarLength,
    MarkerCard,
}

impl Size {
    fn word(self) -> &'static str {
        match self {
            Size::BarLength => "bar_length",
            Size::MarkerCard => "marker_card",
        }
    }
}

/// The project's strip defaults as shown: each slot's own line, and the two sizes.
struct Snapshot {
    rows: Vec<(Slot<'static>, PartLine)>,
    /// The fields the project shows by another name (Settings ▸ Checks).
    names: Names,
    bar: Option<u32>,
    card: Option<u32>,
}

fn read(t: &mut App) -> Option<Snapshot> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let rows = parts::project_slots(doc).into_iter().map(|s| (s.clone(), parts::own(doc, Owner::Project, &s))).collect();
        let d = &doc.settings().strips;
        Snapshot { rows, names: ecad_electrical::required_fields::renamed(doc), bar: d.bar_length, card: d.marker_card }
    })
    .ok()
}

/// An accessory's name, in the language shown.
fn part_name(p: &StripPart) -> Cow<'static, str> {
    Cow::Borrowed(match p {
        StripPart::Custom(name) => return Cow::Owned(name.to_string()),
        StripPart::EndStop => tr!("settings.strip_defaults.end_stop"),
        StripPart::EndPlate => tr!("settings.strip_defaults.end_plate"),
        StripPart::EndPlatePe => tr!("settings.strip_defaults.end_plate_pe"),
        StripPart::Partition => tr!("settings.strip_defaults.partition"),
        StripPart::Marker => tr!("settings.strip_defaults.marker"),
        StripPart::StripLabel => tr!("settings.strip_defaults.strip_label"),
        StripPart::JumperBar => tr!("settings.strip_defaults.jumper"),
        StripPart::TestPlug => tr!("settings.strip_defaults.test_plug"),
        StripPart::ShieldClamp => tr!("settings.strip_defaults.shield_clamp"),
    })
}

/// A slot's name, in the language shown (a terminal type by its catalogue name).
pub(crate) fn slot_name(s: &Slot<'_>) -> Cow<'static, str> {
    match s {
        Slot::Part(p) => part_name(p),
        Slot::Type(b) => Cow::Borrowed(crate::text::label(b.name)),
        // The project has no jumper bars or terminals of its own; not listed.
        Slot::Jumper(_) | Slot::Terminal(_) => Cow::Borrowed(""),
    }
}

/// The word `strippart`'s `item` takes for a project slot.
fn item_word(s: &Slot<'_>) -> Option<String> {
    match s {
        Slot::Part(p) => Some(p.to_string()),
        Slot::Type(b) => Some(b.key_word().to_string()),
        Slot::Jumper(_) | Slot::Terminal(_) => None,
    }
}

/// A part field's heading: the name the project gives it, else its own in the language shown.
fn field_name(names: &Names, f: PartField) -> String {
    let field = match f {
        PartField::Manufacturer => FieldId::PartMaker,
        PartField::ManufacturerPartNo => FieldId::ManufacturerPartNo,
        PartField::Supplier => FieldId::PartSupplier,
        PartField::SupplierPartNo => FieldId::PartOrderCode,
        PartField::Description => FieldId::PartDescription,
        PartField::Qty => FieldId::PartQuantity,
        PartField::Unit => FieldId::PartUnit,
        PartField::PackSize => FieldId::PartPack,
        PartField::Datasheet => return crate::text::label(ecad_model::objects::parts::DATASHEET).to_string(),
        PartField::Link => return crate::text::label(ecad_model::objects::parts::LINK).to_string(),
        PartField::OnBom => return tr!("workspace.detail.include_in_bom").to_string(),
        PartField::StockLength => return tr!("workspace.detail.stock_length").to_string(),
        PartField::WireSizes => return crate::text::label(ecad_model::objects::parts::WIRE_SIZES).to_string(),
    };
    crate::reports::report::field_name(names, field)
}

fn field_of(line: &PartLine, f: PartField) -> String {
    let v = match f {
        PartField::Manufacturer => line.manufacturer(),
        PartField::ManufacturerPartNo => line.manufacturer_part_no(),
        PartField::Supplier => line.supplier(),
        PartField::SupplierPartNo => line.supplier_part_no(),
        PartField::Datasheet => line.datasheet(),
        PartField::Link => line.link(),
        PartField::Description => line.description.as_ref().map(|d| d.as_str()),
        PartField::PackSize => return line.pack_size.to_string(),
        PartField::WireSizes => return line.wire_sizes.map(|r| r.to_string()).unwrap_or_default(),
        PartField::Qty => return line.qty.map(|q| q.to_string()).unwrap_or_default(),
        PartField::Unit | PartField::OnBom | PartField::StockLength => None,
    };
    v.unwrap_or_default().to_string()
}

/// The `strippart` that sets field `key` (a part field's word) of `slot` at `owner` to `v` (blank: none of its own).
///
/// # Errors
/// Never expected: the call does not serialise.
pub(crate) fn part_line(owner: Owner, slot: Slot, key: &str, v: &str) -> Result<String, ecad_electrical::CmdError> {
    ecad_engine::commands::line::<Strippart>(&part_params(owner, slot, key, v))
}

fn part_params(owner: Owner, slot: Slot, key: &str, v: &str) -> StrippartParams {
    let value = Some(Some(v.trim().to_string()).filter(|v| !v.is_empty()));
    let mut p = StrippartParams { item: item_word(&slot), ..StrippartParams::default() };
    match owner {
        Owner::Strip(c) => p.strip = Some(c),
        Owner::Project => p.project = Some(true),
    }
    match key {
        "manufacturer" => p.manufacturer = value,
        "manufacturer_part_no" => p.manufacturer_part_no = value,
        "supplier" => p.supplier = value,
        "supplier_part_no" => p.supplier_part_no = value,
        "datasheet" => p.datasheet = value,
        "link" => p.link = value,
        "qty" => p.qty = Some(value.flatten().map(TextOrNumber::Text)),
        "pack_size" => p.pack_size = value,
        "wire_sizes" => p.wire_sizes = value,
        "on_bom" => p.on_bom = Some(Word::parse(v)),
        _ => p.description = value,
    }
    p
}

/// What an entry asked for this frame.
enum Do {
    Part(Slot<'static>, PartField, String),
    Size(Size, String),
}

/// One entry: the text typed over `current` (blank, it shows `hint`), its write when it is left changed, its revert on Escape.
fn entry(view: &mut StripDefaultsView, ui: &mut egui::Ui, id: &str, current: &str, name: &str, hint: &str, width: f32, on: bool) -> Option<String> {
    let slot = view.edits.entry(id.to_string()).or_insert_with(|| (current.to_string(), current.to_string()));
    if slot.0 != current {
        *slot = (current.to_string(), current.to_string());
    }
    let invalid = view.error.as_ref().filter(|(k, _)| k == id).map(|(_, why)| why.as_str());
    let resp =
        ui.add_enabled_ui(on, |ui| TextEntry::new(&mut slot.1, name).placeholder(hint).invalid(invalid).author_id(id).width(width).show(ui)).inner;
    if !resp.lost_focus() {
        return None;
    }
    // Escape left the entry (Settings leaves it to a focused box): taken, so nothing else acts on it.
    if ecad_widgets::keys::take_escape(ui.ctx()) {
        slot.1 = slot.0.clone();
        return None;
    }
    let typed = slot.1.trim().to_string();
    (on && typed != current.trim()).then_some(typed)
}

/// The parts bought for each terminal type, in `height` px of the page: a list in pages, each item with its web addresses under
/// its other fields.
pub(crate) fn parts(t: &mut App, ui: &mut egui::Ui, height: f32) {
    let Some(snap) = read(t) else { return };
    let on = t.project_open() && !t.header().read_only;
    let view = &mut t.settings.strip_defaults;
    let mut todo = None;
    let columns = Columns::of(ui, &snap.names);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = ui.cursor().top();
        columns.head(ui);
        let room = height - (ui.cursor().top() - top);
        ecad_widgets::paging::uneven(ui, egui::Id::unique(PAGES), &vec![PART_H; snap.rows.len()], room, None, |ui, i| {
            if let Some((slot, line)) = snap.rows.get(i) {
                part(view, ui, &columns, slot, line, on, &mut todo);
            }
        });
    });
    if let Some((_, why)) = view.error.as_ref().filter(|(k, _)| k.starts_with(PART)) {
        ui.label(egui::RichText::new(why.as_str()).small().color(ecad_widgets::color(ecad_widgets::SHELL.error)));
    }
    if !on {
        ui.label(egui::RichText::new(tr!("inspector.checks_tab.the_project_is_read_only")).small().weak());
    }
    let Some((id, todo)) = todo else { return };
    write(t, id, todo);
}

/// The columns of the parts: each field with its width and its heading, and the web addresses, which share the width under them.
struct Columns {
    fields: [(PartField, f32, String); FIELDS.len()],
    addresses: [(PartField, f32, String); ADDRESSES.len()],
}

impl Columns {
    /// Each column is as wide as its heading or its entry. The text entries share what room is left, and where there is too little
    /// they give up what they have over their headings.
    fn of(ui: &egui::Ui, names: &Names) -> Columns {
        let heading = |text: &str| {
            let font = egui::TextStyle::Small.resolve(ui.style());
            ui.painter().layout_no_wrap(text.to_string(), font, egui::Color32::PLACEHOLDER).size().x
        };
        let consumable = heading(tr!("workspace.detail.consumable"));
        let mut fields = FIELDS.map(|(f, w)| (f, w, field_name(names, f)));
        let mut room = ui.available_width() - ITEM_W - consumable - space::M * (FIELDS.len() + 1) as f32 - space::S;
        let mut spare = 0.0;
        let is_text = |f: PartField| !matches!(f, PartField::Qty | PartField::PackSize);
        for (f, w, name) in &mut fields {
            let least = heading(name);
            *w = w.max(least);
            room -= *w;
            spare += if is_text(*f) { *w - least } else { 0.0 };
        }
        let given_up = if spare > 0.0 { (-room / spare).clamp(0.0, 1.0) } else { 0.0 };
        for (_, w, name) in fields.iter_mut().filter(|(f, ..)| is_text(*f)) {
            *w += (room / 5.0).clamp(0.0, GROWS) - (*w - heading(name)) * given_up;
        }
        let under = fields.iter().map(|(_, w, _)| w + space::M).sum::<f32>() - space::M;
        let each = (under - space::M) / ADDRESSES.len() as f32;
        Columns { fields, addresses: ADDRESSES.map(|f| (f, each, field_name(names, f))) }
    }

    /// The headings, one line for each line of a part.
    fn head(&self, ui: &mut egui::Ui) {
        let cell = |ui: &mut egui::Ui, w: f32, text: &str| {
            let font = egui::TextStyle::Small.resolve(ui.style());
            let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
            let g = ui.painter().layout_no_wrap(text.to_string(), font, ink);
            let (r, _) = ui.allocate_exact_size(egui::vec2(w.max(g.size().x), g.size().y + space::XS), egui::Sense::hover());
            ui.painter().galley(r.left_top(), g, ink);
        };
        let consumable = tr!("workspace.detail.consumable");
        for (line, last) in [(self.fields.as_slice(), consumable), (self.addresses.as_slice(), "")] {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = space::M;
                ui.allocate_exact_size(egui::vec2(ITEM_W, 0.0), egui::Sense::hover());
                for (_, w, name) in line {
                    cell(ui, *w, name);
                }
                cell(ui, 0.0, last);
            });
        }
        ui.add_space(space::XS);
        crate::settings::page::hairline(ui);
    }
}

/// One item of the parts, on two lines over a hairline.
fn part(
    view: &mut StripDefaultsView, ui: &mut egui::Ui, columns: &Columns, slot: &Slot<'static>, line: &PartLine, on: bool,
    todo: &mut Option<(String, Do)>,
) {
    let Some(item) = item_word(slot) else { return };
    let name = slot_name(slot);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), PART_H), egui::Sense::hover());
    let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::left_to_right(egui::Align::Min)));
    ui.spacing_mut().item_spacing = egui::vec2(space::M, space::XS);
    item_cell(&mut ui, &name);
    ui.vertical(|ui| {
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            for (f, w, field) in &columns.fields {
                let id = format!("{PART}.{item}.{}", f.word());
                let label = format!("{name}: {field}");
                if let Some(v) = entry(view, ui, &id, &field_of(line, *f), &label, "", *w, on) {
                    *todo = Some((id, Do::Part(slot.clone(), *f, v)));
                }
            }
            let consumable = tr!("workspace.detail.consumable");
            let id = format!("{PART}.{item}.consumable");
            let mut used_up = line.on_bom == Some(OnBom::Consumables);
            let r = ui.add_enabled_ui(on, |ui| Checkbox::new(&mut used_up, "").show(ui)).inner;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, on, used_up, format!("{name}: {consumable}")));
            author_id(&r, &id);
            if r.on_hover_text(tr!("workspace.detail.consumable_group")).changed() {
                let v = if used_up { OnBom::Consumables.word() } else { "" };
                *todo = Some((id, Do::Part(slot.clone(), PartField::OnBom, v.to_string())));
            }
        });
        ui.horizontal(|ui| {
            for (f, w, field) in &columns.addresses {
                let id = format!("{PART}.{item}.{}", f.word());
                let (label, current) = (format!("{name}: {field}"), field_of(line, *f));
                let typed = ui.allocate_ui_with_layout(egui::vec2(*w, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.set_width(*w);
                    crate::shell::web::beside(ui, &id, f.word(), &current, |ui, w| entry(view, ui, &id, &current, &label, "", w, on))
                });
                if let Some(v) = typed.inner {
                    *todo = Some((id, Do::Part(slot.clone(), *f, v)));
                }
            }
        });
    });
    let stroke = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line));
    ui.painter().hline(rect.x_range(), rect.bottom(), stroke);
}

/// An item's name, in the column its entries start after, at the height of its first line.
fn item_cell(ui: &mut egui::Ui, name: &str) {
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ITEM_W, PART_H), egui::Sense::hover());
    let g = ui.painter().layout(name.to_string(), crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY), ink, ITEM_W);
    let first = g.rows.first().map_or(g.size().y, |row| row.rect().height());
    ui.painter().galley(egui::pos2(r.left(), r.top() + space::S + (size::CONTROL - first) / 2.0), g, ink);
}

/// The jumper bar length and markers per card a strip without its own takes.
pub(crate) fn sizes(t: &mut App, ui: &mut egui::Ui) {
    let Some(snap) = read(t) else { return };
    let on = t.writable();
    let view = &mut t.settings.strip_defaults;
    let mut todo = None;
    let s = ecad_widgets::SHELL;
    let default_bar = ecad_electrical::terminal_strips::accessories::DEFAULT_BAR.to_string();
    ui.scope(|ui| {
        for (size, label, unit, now, hint) in [
            (Size::BarLength, tr!("settings.strip_defaults.bar_length"), tr!("settings.strip_defaults.positions"), snap.bar, default_bar.as_str()),
            (Size::MarkerCard, tr!("settings.strip_defaults.marker_card"), "", snap.card, tr!("settings.strip_defaults.not_set")),
        ] {
            group_row(ui, label, |ui| {
                let id = format!("{SIZE}.{}", size.word());
                let current = now.map(|n| n.to_string()).unwrap_or_default();
                if let Some(v) = entry(view, ui, &id, &current, label, hint, SIZE_W, on) {
                    todo = Some((id, Do::Size(size, v)));
                }
                if !unit.is_empty() {
                    ui.label(egui::RichText::new(unit).color(ecad_widgets::color(s.text_2)));
                }
            });
        }
        if let Some((_, why)) = view.error.as_ref().filter(|(k, _)| k.starts_with(SIZE)) {
            ui.label(egui::RichText::new(why.as_str()).small().color(ecad_widgets::color(s.error)));
        }
    });
    let Some((id, todo)) = todo else { return };
    write(t, id, todo);
}

/// Run what an entry asked for: one `strippart` or `strip` on the project; its typing is dropped unless refused.
fn write(t: &mut App, id: String, todo: Do) {
    let refusal = match todo {
        Do::Part(slot, f, v) => t.run_typed::<Strippart>(&part_params(Owner::Project, slot, f.word(), &v)),
        Do::Size(size, v) => {
            let n = match v.as_str() {
                "" => Ok(None),
                v => v.parse::<u32>().map(Some).map_err(|_| crate::text::label(ecad_widgets::control::NOT_A_NUMBER).to_string()),
            };
            match n {
                Err(why) => Some(why),
                Ok(n) => {
                    let mut p = StripParams { project: Some(true), ..StripParams::default() };
                    match size {
                        Size::BarLength => p.bar_length = Some(n),
                        Size::MarkerCard => p.marker_card = Some(n),
                    }
                    t.run_typed::<Strip>(&p)
                }
            }
        }
    };
    let view = &mut t.settings.strip_defaults;
    match refusal {
        Some(why) => view.error = Some((id, why)),
        None => {
            view.edits.remove(&id);
            view.error = None;
        }
    }
}
