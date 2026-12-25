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
use std::collections::BTreeMap;

use ecad_electrical::terminal_strips::commands::strip::{Strip, StripParams, Strippart, StrippartParams};
use ecad_electrical::terminal_strips::parts::{self, Owner, Slot};
use ecad_model::naming::words::Word;
use ecad_model::objects::devices::StripPart;
use ecad_model::objects::parts::{PartField, PartLine};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;

/// Stable ids (author ids): a part field's entry, followed by `.<item>.<field>` (`end_stop.maker`, `terminal_block_pe.order_code`).
pub const PART: &str = "ecad.strip_defaults.part";
/// The jumper bar length's entry and the markers per card's: followed by `.bar_length` or `.marker_card`.
pub const SIZE: &str = "ecad.strip_defaults.size";

/// The part fields shown, each with its entry's width.
const FIELDS: [(PartField, f32); 6] = [
    (PartField::Maker, 120.0),
    (PartField::PartNumber, 130.0),
    (PartField::Supplier, 110.0),
    (PartField::OrderCode, 120.0),
    (PartField::Description, 140.0),
    (PartField::Pack, 80.0),
];
/// The item name column.
const ITEM_W: f32 = 170.0;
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
        let rows = parts::project_slots().into_iter().map(|s| (s, parts::own(doc, Owner::Project, s))).collect();
        let d = &doc.settings().strips;
        Snapshot { rows, names: ecad_electrical::required_fields::renamed(doc), bar: d.bar_length, card: d.marker_card }
    })
    .ok()
}

/// An accessory's name, in the language shown.
fn part_name(p: StripPart) -> &'static str {
    match p {
        StripPart::EndStop => tr!("settings.strip_defaults.end_stop"),
        StripPart::EndPlate => tr!("settings.strip_defaults.end_plate"),
        StripPart::EndPlatePe => tr!("settings.strip_defaults.end_plate_pe"),
        StripPart::Partition => tr!("settings.strip_defaults.partition"),
        StripPart::Marker => tr!("settings.strip_defaults.marker"),
        StripPart::StripLabel => tr!("settings.strip_defaults.strip_label"),
        StripPart::Jumper => tr!("settings.strip_defaults.jumper"),
    }
}

/// A slot's name, in the language shown (a terminal type by its catalogue name).
fn slot_name(s: Slot<'_>) -> &'static str {
    match s {
        Slot::Part(p) => part_name(p),
        Slot::Type(b) => crate::text::label(b.name),
        // The project has no jumper bars or terminals of its own; not listed.
        Slot::Jumper(_) | Slot::Terminal(_) => "",
    }
}

/// The word `strippart`'s `item` takes for a project slot.
fn item_word(s: Slot<'_>) -> Option<&'static str> {
    match s {
        Slot::Part(p) => Some(p.word()),
        Slot::Type(b) => Some(b.key_word()),
        Slot::Jumper(_) | Slot::Terminal(_) => None,
    }
}

/// A part field's heading: the name the project gives it, else its own in the language shown.
fn field_name(names: &Names, f: PartField) -> String {
    let field = match f {
        PartField::Maker => FieldId::PartMaker,
        PartField::PartNumber => FieldId::PartNumber,
        PartField::Supplier => FieldId::PartSupplier,
        PartField::OrderCode => FieldId::PartOrderCode,
        PartField::Description => FieldId::PartDescription,
        PartField::Quantity => FieldId::PartQuantity,
        PartField::Unit => FieldId::PartUnit,
        PartField::Pack => FieldId::PartPack,
        PartField::OnBom => return tr!("workspace.detail.include_in_bom").to_string(),
        PartField::StockLength => return tr!("workspace.detail.stock_length").to_string(),
    };
    crate::reports::report::field_name(names, field)
}

fn field_of(line: &PartLine, f: PartField) -> String {
    let v = match f {
        PartField::Maker => line.maker(),
        PartField::PartNumber => line.part_number(),
        PartField::Supplier => line.supplier(),
        PartField::OrderCode => line.order_code(),
        PartField::Description => line.description.as_ref().map(|d| d.as_str()),
        PartField::Pack => return line.packs.to_string(),
        PartField::Quantity | PartField::Unit | PartField::OnBom | PartField::StockLength => None,
    };
    v.unwrap_or_default().to_string()
}

/// What an entry asked for this frame.
enum Do {
    Part(Slot<'static>, PartField, String),
    Size(Size, String),
}

/// One entry: the text typed over `current`, its write when it is left changed, its revert on Escape.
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

/// Draw the strip defaults cards (Settings ▸ Terminals and connectors).
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let Some(snap) = read(t) else { return };
    let on = t.project_open() && !t.header().read_only;
    let view = &mut t.settings.strip_defaults;
    let mut todo = None;
    let s = ecad_widgets::SHELL;
    let note = |ui: &mut egui::Ui, text: &str| {
        ui.label(egui::RichText::new(text).small().color(ecad_widgets::color(s.text_3)));
    };
    sizes(view, ui, &snap, on, &mut todo);
    ui.add_space(space::L);
    crate::settings::card(
        ui,
        tr!("settings.strip_defaults.strip_parts"),
        |ui| note(ui, tr!("settings.strip_defaults.strip_parts_note")),
        |ui| {
            egui::Grid::new("ecad.strip_defaults.parts").num_columns(1 + FIELDS.len()).spacing([space::M, space::S]).show(ui, |ui| {
                ui.allocate_exact_size(egui::vec2(ITEM_W, 0.0), egui::Sense::hover());
                for (f, _) in FIELDS {
                    ui.label(egui::RichText::new(field_name(&snap.names, f)).small().color(ecad_widgets::color(s.text_2)));
                }
                ui.end_row();
                for (slot, line) in &snap.rows {
                    let Some(item) = item_word(*slot) else { continue };
                    let name = slot_name(*slot);
                    let (r, _) = ui.allocate_exact_size(egui::vec2(ITEM_W, ecad_widgets::tokens::size::CONTROL), egui::Sense::hover());
                    let g = ui.painter().layout(
                        name.to_string(),
                        crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY),
                        ecad_widgets::color(s.text),
                        ITEM_W,
                    );
                    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, ecad_widgets::color(s.text));
                    for (f, w) in FIELDS {
                        let id = format!("{PART}.{item}.{}", f.word());
                        let field = field_name(&snap.names, f);
                        let label = format!("{name}: {field}");
                        if let Some(v) = entry(view, ui, &id, &field_of(line, f), &label, &field, w, on) {
                            todo = Some((id, Do::Part(*slot, f, v)));
                        }
                    }
                    ui.end_row();
                }
            });
            if let Some((_, why)) = view.error.as_ref().filter(|(k, _)| k.starts_with(PART)) {
                ui.label(egui::RichText::new(why.as_str()).small().color(ecad_widgets::color(s.error)));
            }
            if !on {
                ui.label(egui::RichText::new(tr!("inspector.checks_tab.the_project_is_read_only")).small().weak());
            }
        },
    );
    ui.add_space(space::XL);
    let Some((id, todo)) = todo else { return };
    write(t, id, todo);
}

/// The jumper bar length and markers per card a strip without its own takes.
fn sizes(view: &mut StripDefaultsView, ui: &mut egui::Ui, snap: &Snapshot, on: bool, todo: &mut Option<(String, Do)>) {
    let s = ecad_widgets::SHELL;
    let note = |ui: &mut egui::Ui, text: &str| {
        ui.label(egui::RichText::new(text).small().color(ecad_widgets::color(s.text_3)));
    };
    let default_bar = ecad_electrical::terminal_strips::accessories::DEFAULT_BAR.to_string();
    crate::settings::card(
        ui,
        tr!("settings.strip_defaults.bars_and_markers"),
        |ui| note(ui, tr!("settings.strip_defaults.bars_and_markers_note")),
        |ui| {
            egui::Grid::new("ecad.strip_defaults.sizes").num_columns(2).spacing([space::M, space::S]).show(ui, |ui| {
                for (size, label, unit, now, hint) in [
                    (
                        Size::BarLength,
                        tr!("settings.strip_defaults.bar_length"),
                        tr!("settings.strip_defaults.positions"),
                        snap.bar,
                        default_bar.as_str(),
                    ),
                    (Size::MarkerCard, tr!("settings.strip_defaults.marker_card"), "", snap.card, tr!("settings.strip_defaults.not_set")),
                ] {
                    ui.label(egui::RichText::new(label).color(ecad_widgets::color(s.text_2)));
                    ui.horizontal(|ui| {
                        let id = format!("{SIZE}.{}", size.word());
                        let current = now.map(|n| n.to_string()).unwrap_or_default();
                        if let Some(v) = entry(view, ui, &id, &current, label, hint, SIZE_W, on) {
                            *todo = Some((id, Do::Size(size, v)));
                        }
                        if !unit.is_empty() {
                            ui.label(egui::RichText::new(unit).color(ecad_widgets::color(s.text_2)));
                        }
                    });
                    ui.end_row();
                }
            });
            if let Some((_, why)) = view.error.as_ref().filter(|(k, _)| k.starts_with(SIZE)) {
                ui.label(egui::RichText::new(why.as_str()).small().color(ecad_widgets::color(s.error)));
            }
        },
    );
}

/// Run what an entry asked for: one `strippart` or `strip` on the project; its typing is dropped unless refused.
fn write(t: &mut App, id: String, todo: Do) {
    let value = |v: String| Some((!v.is_empty()).then_some(v));
    let refusal = match todo {
        Do::Part(slot, f, v) => {
            let mut p = StrippartParams { project: Some(true), item: item_word(slot).map(str::to_string), ..StrippartParams::default() };
            match f {
                PartField::Maker => p.maker = value(v),
                PartField::PartNumber => p.part_number = value(v),
                PartField::Supplier => p.supplier = value(v),
                PartField::OrderCode => p.order_code = value(v),
                PartField::Description => p.description = value(v),
                PartField::Pack => p.pack = value(v),
                PartField::Quantity | PartField::Unit | PartField::OnBom | PartField::StockLength => return,
            }
            t.run_typed::<Strippart>(&p)
        }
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
