//! Settings ▸ Terminals and connectors: the project's strip defaults, what every terminal strip takes where it sets
//! nothing of its own.
//!
//! - **Strip parts**: one row per accessory and per terminal type, one entry per part field; the web addresses stand under the
//!   row picked, and a row with no part says so until it is picked. A strip's own field wins
//!   over the project's; a strip's blank field takes it, field by field
//!   ([`ecad_electrical::terminal_strips::parts`]). Feed-through's is the default of a strip's main part.
//! - **Jumper bars and markers**: the bar length and markers per card a strip without its own takes.
//!
//! An entry writes when it is left with its text changed (Enter, Tab or a click elsewhere; Escape puts the text back):
//! one `strippart {project: true}` or `strip {project: true}`, one transaction, so an agent sets the same through the
//! same commands. A blank entry clears the project's field. Nothing is kept here but the text being typed and the row picked.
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
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui;

use crate::settings::page::group_row;
use crate::shell::app::App;

/// Stable ids (author ids): a part field's entry, followed by `.<item>.<field>` (`end_stop.manufacturer`, `terminal_block_pe.supplier_part_no`).
pub const PART: &str = "ecad.strip_defaults.part";
/// The jumper bar length's entry and the markers per card's: followed by `.bar_length` or `.marker_card`.
pub const SIZE: &str = "ecad.strip_defaults.size";
/// A row of the parts, followed by `.<item>`.
pub const ROW: &str = "ecad.strip_defaults.row";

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
/// The two web addresses, on a line of their own under the row picked: a part's are longer than a column here.
const ADDRESSES: [PartField; 2] = [PartField::Datasheet, PartField::Link];
/// The most a text entry grows by where the window is wide.
const GROWS: f32 = 60.0;
/// The height the web addresses add to the row picked.
const ADDRESSES_H: f32 = size::CONTROL + space::S;
/// The side of the mark of a row with a web address, and the room it has at the right of the page.
const MARK: f32 = 14.0;
const MARK_W: f32 = 24.0;
/// The item whose first entry takes the keyboard, once it has one.
const ENTER: &str = "ecad.strip_defaults.enter";
/// The parts' pages, as the page shown is kept.
const PAGES: &str = "ecad.strip_defaults.pages";
/// The item name column: as wide as the longest name between these two, and the least where the page is narrow.
const ITEM_W: f32 = 120.0;
const ITEM_MOST_W: f32 = 200.0;
const WIDE: f32 = 1000.0;
/// A size entry's width.
const SIZE_W: f32 = 80.0;

/// What is being typed, by entry id: (the value it was typed over, the text). A value changed elsewhere (undo, an
/// agent, the command line) drops the typing. And the last refusal, by entry id.
#[derive(Debug, Default)]
pub struct StripDefaultsView {
    edits: BTreeMap<String, (String, String)>,
    error: Option<(String, String)>,
    /// The row picked, by its item's word.
    picked: Option<String>,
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
    /// How long a bar is when none is said: the project's libraries say it.
    usual_bar: usize,
}

fn read(t: &mut App) -> Option<Snapshot> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let rows = parts::project_slots(doc).into_iter().map(|s| (s.clone(), parts::own(doc, Owner::Project, &s))).collect();
        let d = &doc.settings().strips;
        Snapshot {
            rows,
            names: ecad_electrical::required_fields::renamed(doc),
            bar: d.bar_length,
            card: d.marker_card,
            usual_bar: ecad_electrical::terminal_strips::accessories::usual_bar(doc),
        }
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

/// One entry: the text typed over `current` (blank, it shows `hint`), its write when it is left changed, its revert on Escape. With
/// what was typed comes the entry itself.
fn entry(
    view: &mut StripDefaultsView, ui: &mut egui::Ui, id: &str, current: &str, name: &str, hint: &str, width: f32, on: bool,
) -> (Option<String>, egui::Response) {
    let slot = view.edits.entry(id.to_string()).or_insert_with(|| (current.to_string(), current.to_string()));
    if slot.0 != current {
        *slot = (current.to_string(), current.to_string());
    }
    let invalid = view.error.as_ref().filter(|(k, _)| k == id).map(|(_, why)| why.as_str());
    let resp =
        ui.add_enabled_ui(on, |ui| TextEntry::new(&mut slot.1, name).placeholder(hint).invalid(invalid).author_id(id).width(width).show(ui)).inner;
    if !resp.lost_focus() {
        return (None, resp);
    }
    // Escape left the entry (Settings leaves it to a focused box): taken, so nothing else acts on it.
    if ecad_widgets::keys::take_escape(ui.ctx()) {
        slot.1 = slot.0.clone();
        return (None, resp);
    }
    let typed = slot.1.trim().to_string();
    ((on && typed != current.trim()).then_some(typed), resp)
}

/// The part each terminal type and accessory is bought as, in `height` px of the page: a list in pages, the web addresses under the
/// row picked.
pub(crate) fn parts(t: &mut App, ui: &mut egui::Ui, height: f32) {
    let Some(snap) = read(t) else { return };
    let on = t.project_open() && !t.header().read_only;
    let view = &mut t.settings.strip_defaults;
    let mut asked = Asked::default();
    let columns = Columns::of(ui, &snap);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let top = ui.cursor().top();
        columns.head(ui);
        // The addresses have their room whichever row is picked, so that picking one turns no page.
        let room = height - (ui.cursor().top() - top) - ADDRESSES_H;
        ecad_widgets::paging::uneven(ui, egui::Id::unique(PAGES), &vec![columns.row_h; snap.rows.len()], room, None, |ui, i| {
            if let Some((slot, line)) = snap.rows.get(i) {
                part(view, ui, &columns, slot, line, on, &mut asked);
            }
        });
    });
    if let Some((_, why)) = view.error.as_ref().filter(|(k, _)| k.starts_with(PART)) {
        ui.label(egui::RichText::new(why.as_str()).small().color(ecad_widgets::color(ecad_widgets::SHELL.error)));
    }
    if !on {
        ui.label(egui::RichText::new(tr!("inspector.checks_tab.the_project_is_read_only")).small().weak());
    }
    // A row goes back to its plain form in the next frame: what is typed in it is written in this one.
    if let Some(item) = asked.pick.filter(|item| view.picked.as_ref() != Some(item)) {
        view.picked = Some(item);
        ui.ctx().request_repaint();
    }
    let Some((id, todo)) = asked.todo else { return };
    write(t, id, todo);
}

/// What the rows asked for this frame: a write, and the row to pick.
#[derive(Default)]
struct Asked {
    todo: Option<(String, Do)>,
    pick: Option<String>,
}

/// The columns of the parts: the names, then each field with its width and its heading. And the names of the web addresses, and the
/// height of a row.
struct Columns {
    item_w: f32,
    row_h: f32,
    fields: [(PartField, f32, String); FIELDS.len()],
    addresses: [(PartField, String); ADDRESSES.len()],
}

impl Columns {
    /// Each column is as wide as its heading or its entry. The text entries share what room is left, and where there is too little
    /// they give up what they have over their headings.
    fn of(ui: &egui::Ui, snap: &Snapshot) -> Columns {
        let heading = |text: &str| small(ui, text).size().x;
        let names = || snap.rows.iter().map(|(slot, _)| slot_name(slot));
        let longest = names().map(|n| item_name(ui, &n, f32::INFINITY).size().x).fold(0.0, f32::max).ceil();
        // A name takes more lines in a narrow page, and is never broken inside a word.
        let word = |n: &str| n.split_whitespace().map(|w| item_name(ui, w, f32::INFINITY).size().x).fold(0.0, f32::max);
        let narrow = (names().map(|n| word(&n)).fold(0.0, f32::max) + space::XS).ceil().max(ITEM_W);
        let item_w = if ui.available_width() < WIDE { narrow } else { longest.clamp(ITEM_W, ITEM_MOST_W) };
        let tallest = names().map(|n| item_name(ui, &n, item_w).size().y).fold(size::CONTROL, f32::max);
        let mut fields = FIELDS.map(|(f, w)| (f, w, field_name(&snap.names, f)));
        let taken = item_w + heading(tr!("workspace.detail.consumable")) + MARK_W;
        let mut room = ui.available_width() - taken - space::M * (FIELDS.len() + 2) as f32;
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
        Columns { item_w, row_h: tallest + 2.0 * space::XXS, fields, addresses: ADDRESSES.map(|f| (f, field_name(&snap.names, f))) }
    }

    /// The headings.
    fn head(&self, ui: &mut egui::Ui) {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), size::CONTROL), egui::Sense::hover());
        let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
        let mut left = rect.left() + self.item_w + space::M;
        let widths = self.fields.iter().map(|(_, w, name)| (*w, name.as_str())).chain([(0.0, tr!("workspace.detail.consumable"))]);
        for (w, name) in widths {
            let g = small(ui, name);
            ui.painter().galley(egui::pos2(left, rect.center().y - g.size().y / 2.0), g, ink);
            left += w + space::M;
        }
        crate::settings::page::hairline(ui);
    }
}

/// `text` as a heading of the parts has it.
fn small(ui: &egui::Ui, text: &str) -> std::sync::Arc<egui::Galley> {
    let font = egui::TextStyle::Small.resolve(ui.style());
    ui.painter().layout_no_wrap(text.to_string(), font, egui::Color32::PLACEHOLDER)
}

/// An item's name, on as many lines as it needs in `width`.
fn item_name(ui: &egui::Ui, name: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
    ui.painter().layout(name.to_string(), font, ecad_widgets::color(ecad_widgets::SHELL.text), width)
}

/// One item of the parts, over a hairline. A click or the keyboard picks it: it has its entries then, blank or not, and its web
/// addresses under them.
fn part(view: &mut StripDefaultsView, ui: &mut egui::Ui, columns: &Columns, slot: &Slot<'static>, line: &PartLine, on: bool, asked: &mut Asked) {
    let Some(item) = item_word(slot) else { return };
    let name = slot_name(slot);
    let s = ecad_widgets::SHELL;
    let picked = view.picked.as_ref() == Some(&item);
    let none = !picked && line.is_blank();
    let height = columns.row_h + if picked { ADDRESSES_H } else { 0.0 };
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), height), egui::Sense::hover());
    // A row with no part is a stop of the keyboard; any other has its entries.
    let sense = if none { egui::Sense::click() } else { egui::Sense::CLICK };
    let whole = ui.interact(rect, egui::Id::unique((ROW, item.as_str())), sense);
    let (says, bought) = (format!("{name}: {}", tr!("settings.strip_defaults.no_part")), format!("{name}"));
    whole.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, if none { &says } else { &bought }));
    author_id(&whole, &format!("{ROW}.{item}"));
    if picked {
        ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.accent_soft));
    } else if whole.hovered() || whole.has_focus() {
        ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.hover));
    }
    let first = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), columns.row_h));
    let g = item_name(ui, &name, columns.item_w);
    ui.painter().galley(egui::pos2(first.left(), first.center().y - g.size().y / 2.0), g, ecad_widgets::color(s.text));
    let mut into = whole.clicked() || whole.has_focus();
    if none {
        let words = tr!("settings.strip_defaults.no_part");
        let at = first.left() + columns.item_w + space::M;
        crate::shell::bar::text_at(ui, at, first.center().y, words, ecad_widgets::tokens::ui_type::BODY, ecad_widgets::color(s.text_3));
        if into {
            // Its first entry takes the keyboard when it is there.
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(ENTER), item.clone()));
        }
    } else {
        let left = egui::pos2(first.left() + columns.item_w + space::M, first.top());
        let entries = egui::UiBuilder::new().max_rect(egui::Rect::from_min_max(left, first.max));
        let mut row = ui.new_child(entries.layout(egui::Layout::left_to_right(egui::Align::Center)));
        row.spacing_mut().item_spacing.x = space::M;
        into |= entries_of(view, &mut row, columns, slot, line, (&item, &name), on, asked);
        let addresses: Vec<&str> = columns.addresses.iter().filter(|(f, _)| !field_of(line, *f).is_empty()).map(|(_, name)| name.as_str()).collect();
        if picked {
            let at = egui::Rect::from_min_max(egui::pos2(left.x, first.bottom()), egui::pos2(rect.right() - MARK_W, rect.bottom() - space::S));
            let mut under = ui.new_child(egui::UiBuilder::new().max_rect(at).layout(egui::Layout::left_to_right(egui::Align::Center)));
            under.spacing_mut().item_spacing.x = space::M;
            into |= addresses_of(view, &mut under, columns, slot, line, (&item, &name), on, asked);
        } else if !addresses.is_empty() {
            let at = egui::Rect::from_center_size(egui::pos2(first.right() - MARK_W / 2.0, first.center().y), egui::Vec2::splat(MARK));
            ecad_widgets::icons::paint(ui.painter(), at, ecad_widgets::tokens::Icon::GoTo, ecad_widgets::color(s.text_2));
            let has = addresses.join(", ");
            let mark = ui.interact(at, egui::Id::unique((ROW, item.as_str(), "mark")), egui::Sense::hover());
            mark.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name}: {has}")));
            mark.on_hover_text(has);
        }
    }
    if into {
        asked.pick = Some(item);
    }
    let stroke = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line));
    ui.painter().hline(rect.x_range(), rect.bottom(), stroke);
}

/// The entries of an item, in its row; whether one of them has the keyboard.
fn entries_of(
    view: &mut StripDefaultsView, ui: &mut egui::Ui, columns: &Columns, slot: &Slot<'static>, line: &PartLine, (item, name): (&str, &str), on: bool,
    asked: &mut Asked,
) -> bool {
    let entered = egui::Id::unique(ENTER);
    let enter = view.picked.as_deref() == Some(item) && ui.data(|d| d.get_temp::<String>(entered)).as_deref() == Some(item);
    let mut focused = false;
    for (at, (f, w, field)) in columns.fields.iter().enumerate() {
        let id = format!("{PART}.{item}.{}", f.word());
        let (typed, r) = entry(view, ui, &id, &field_of(line, *f), &format!("{name}: {field}"), "", *w, on);
        if let Some(v) = typed {
            asked.todo = Some((id, Do::Part(slot.clone(), *f, v)));
        }
        if enter && at == 0 {
            r.request_focus();
            ui.data_mut(|d| d.remove::<String>(entered));
        }
        focused |= r.has_focus();
    }
    let consumable = tr!("workspace.detail.consumable");
    let id = format!("{PART}.{item}.consumable");
    let mut used_up = line.on_bom == Some(OnBom::Consumables);
    let r = ui.add_enabled_ui(on, |ui| Checkbox::new(&mut used_up, "").show(ui)).inner;
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, on, used_up, format!("{name}: {consumable}")));
    author_id(&r, &id);
    let r = r.on_hover_text(tr!("workspace.detail.consumable_group"));
    if r.changed() {
        let v = if used_up { OnBom::Consumables.word() } else { "" };
        asked.todo = Some((id, Do::Part(slot.clone(), PartField::OnBom, v.to_string())));
    }
    focused || r.has_focus()
}

/// The web addresses of the item picked, each with what opens it; whether one of them has the keyboard.
fn addresses_of(
    view: &mut StripDefaultsView, ui: &mut egui::Ui, columns: &Columns, slot: &Slot<'static>, line: &PartLine, (item, name): (&str, &str), on: bool,
    asked: &mut Asked,
) -> bool {
    let named: f32 = columns.addresses.iter().map(|(_, field)| small(ui, field).size().x + space::M).sum();
    let gaps = space::M * (ADDRESSES.len() - 1) as f32;
    let each = ((ui.available_width() - named - gaps) / ADDRESSES.len() as f32).max(ITEM_W);
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
    let mut focused = false;
    for (f, field) in &columns.addresses {
        let g = small(ui, field);
        let (r, _) = ui.allocate_exact_size(g.size(), egui::Sense::hover());
        ui.painter().galley(r.min, g, ink);
        let id = format!("{PART}.{item}.{}", f.word());
        let (label, current) = (format!("{name}: {field}"), field_of(line, *f));
        let (typed, r) = ui
            .allocate_ui_with_layout(egui::vec2(each, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_width(each);
                crate::shell::web::beside(ui, &id, f.word(), &current, |ui, w| entry(view, ui, &id, &current, &label, "", w, on))
            })
            .inner;
        focused |= r.has_focus();
        if let Some(v) = typed {
            asked.todo = Some((id, Do::Part(slot.clone(), *f, v)));
        }
    }
    focused
}

/// The jumper bar length and markers per card a strip without its own takes.
pub(crate) fn sizes(t: &mut App, ui: &mut egui::Ui) {
    let Some(snap) = read(t) else { return };
    let on = t.writable();
    let view = &mut t.settings.strip_defaults;
    let mut todo = None;
    let s = ecad_widgets::SHELL;
    let default_bar = snap.usual_bar.to_string();
    ui.scope(|ui| {
        for (size, label, unit, now, hint) in [
            (Size::BarLength, tr!("settings.strip_defaults.bar_length"), tr!("settings.strip_defaults.positions"), snap.bar, default_bar.as_str()),
            (Size::MarkerCard, tr!("settings.strip_defaults.marker_card"), "", snap.card, tr!("settings.strip_defaults.not_set")),
        ] {
            group_row(ui, label, |ui| {
                let id = format!("{SIZE}.{}", size.word());
                let current = now.map(|n| n.to_string()).unwrap_or_default();
                // The hint is read whole, however long it is in the language shown.
                let wide = SIZE_W.max(crate::shell::bar::text_width(ui, hint, ui_type::BODY) + 2.0 * space::L);
                if let Some(v) = entry(view, ui, &id, &current, label, hint, wide, on).0 {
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
