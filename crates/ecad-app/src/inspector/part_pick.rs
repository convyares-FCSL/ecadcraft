//! The Manufacturer Part No of a device or a cable: typed, or picked from what the libraries that are on have.
//!
//! # Semantics
//! - While a number is typed, or after a click on the chevron, a list under the field shows the parts that fit what is typed. With nothing
//!   typed they are those that the device can have: of its kind, and with no rating against one it has.
//! - A cable is offered the types of cable, and all of them with nothing typed.
//! - Under the list stands what the part in view would bring, so nothing is taken unseen.
//! - Enter takes the part picked with the arrows, or the one whose number is typed in full. Any other number is stored as it is typed.
//! - What fits the part that the device has is offered under the field, each a click to add.
//!
//! **Update map:** none of its own. A search is made once for a text (the shelf keeps it), and a part is read when it comes into view.

use std::sync::Arc;

use ecad_engine::libraries::Shelf;
use ecad_engine::libraries::parts::{Conductor, PartKind, PartQuery, PartRow, Partpick, PartpickParams, WholePart, WholeType};
use ecad_model::{CableId, DeviceId, DeviceType};
use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::tokens::{radius, size, space, ui_type};
use eframe::egui::{self, Key, Modifiers, Sense, WidgetInfo, vec2};

use super::widgets as w;

/// The narrowest the list is, and how many rows are in view.
const WIDTH: f32 = 380.0;
const ROWS: usize = 8;
/// The stable id of the field.
pub(crate) const FIELD: &str = "ecad.props.device.manufacturer_part_no";
/// What the ids of the list's rows begin with; each ends in its part's number.
pub(crate) const ROW: &str = "ecad.part_pick.row";
/// What the ids of the accessories that fit begin with.
pub(crate) const FITS: &str = "ecad.part_pick.fits";

/// What a part would bring, in words.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Brings {
    /// Its name: number and description.
    pub title: String,
    /// What it says: a name and a value each.
    pub lines: Vec<(String, String)>,
    /// The parts that fit it, by number and description.
    pub fits: Vec<(String, String)>,
}

/// What the field belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Owner {
    Device(DeviceId),
    Cable(CableId),
}

/// What the field needs of the device shown.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shown {
    /// What it is, as another part of it has to fit.
    device_type: Box<DeviceType>,
    /// The numbers of its accessories, in lower case.
    has: Vec<String>,
}

impl Shown {
    pub(crate) fn of(doc: &ecad_model::Document, d: &ecad_model::Device) -> Shown {
        let has = d.accessories.iter().filter_map(|a| a.line.manufacturer_part_no().map(str::to_lowercase)).collect();
        Shown { device_type: Box::new(ecad_electrical::libraries::parts::without_its_part(doc, d)), has }
    }
}

/// The parts on the shelf and the field's own state.
#[derive(Debug, Clone, Default)]
pub(crate) struct PartPick {
    shelf: Option<Arc<Shelf>>,
    owner: Option<Owner>,
    shown: Shown,
    /// The text while the field has the keyboard.
    text: Option<String>,
    /// The list was opened by its chevron.
    open: bool,
    /// The row picked with the arrows.
    at: Option<usize>,
    /// The last part read, by its manufacturer and number and the shelf it was read from.
    read: Option<((String, String, u64), Option<Brings>)>,
}

impl PartPick {
    /// The device shown.
    pub(crate) fn of(&mut self, shelf: &Arc<Shelf>, device: Option<(DeviceId, Shown)>) {
        self.belongs(shelf, device.as_ref().map(|d| Owner::Device(d.0)));
        if let Some((_, shown)) = device {
            self.shown = shown;
        }
    }

    /// The cable shown.
    pub(crate) fn of_cable(&mut self, shelf: &Arc<Shelf>, cable: CableId) {
        self.belongs(shelf, Some(Owner::Cable(cable)));
    }

    fn belongs(&mut self, shelf: &Arc<Shelf>, owner: Option<Owner>) {
        self.shelf = Some(shelf.clone());
        if owner != self.owner {
            (self.text, self.open, self.at) = (None, false, None);
        }
        self.owner = owner;
    }

    /// The device that was shown last, and what it is.
    pub(crate) fn device(&self) -> Option<(DeviceId, &DeviceType)> {
        match self.owner {
            Some(Owner::Device(d)) => Some((d, &*self.shown.device_type)),
            _ => None,
        }
    }

    /// The cable that was shown last.
    pub(crate) fn cable(&self) -> Option<CableId> {
        match self.owner {
            Some(Owner::Cable(k)) => Some(k),
            _ => None,
        }
    }

    /// What the part `number` of `manufacturer` brings; `None` when no library on the shelf has it.
    fn brings(&mut self, number: &str, manufacturer: &str) -> Option<Brings> {
        let shelf = self.shelf.as_ref()?;
        let key = (number.to_lowercase(), manufacturer.to_lowercase(), shelf.serial());
        if self.read.as_ref().is_none_or(|(k, _)| *k != key) {
            let maker = Some(manufacturer).filter(|m| !m.is_empty());
            let brings = match self.owner {
                Some(Owner::Cable(_)) => shelf.conductor(Conductor::Cable, number, maker, None).ok().flatten().map(|t| brings_of_type(&t)),
                _ => shelf.part(number, maker, None).ok().flatten().map(|p| brings_of(shelf, &p)),
            };
            self.read = Some((key, brings));
        }
        self.read.as_ref().and_then(|(_, b)| b.clone())
    }
}

/// `part` in words, each line of what it says under a name of its own.
pub(crate) fn brings_of(shelf: &Shelf, whole: &WholePart) -> Brings {
    let p = &whole.part;
    let mut lines = Vec::new();
    let mut says = |name: &str, value: String| {
        if !value.is_empty() {
            lines.push((name.to_string(), value));
        }
    };
    let kind = p.device_type.as_ref().map(|t| crate::text::label(t.group().label()).to_string());
    says(tr!("settings.text_styles.kind"), kind.unwrap_or_default());
    says(tr!("devices.rating"), p.device_type.as_ref().and_then(DeviceType::rating).unwrap_or_default());
    let symbol = whole.symbol.as_ref().and_then(|s| {
        let built_in = ecad_electrical::symbols::catalogue::by_symbol(s.symbol).map(|x| x.name.to_string());
        built_in.or_else(|| shelf.symbol(s.symbol.definition).map(|x| x.about.name.clone()))
    });
    says(tr!("commands.actions.symbol"), symbol.map(|s| crate::text::label(&s).to_string()).unwrap_or_default());
    says(crate::text::label(ecad_model::objects::parts::CONTACTS), p.contacts.clone().unwrap_or_default());
    let size = [p.width, p.height, p.depth].map(|v| v.map(|v| ecad_model::geometry::units::number_text(v.0, "")));
    if let [Some(wide), Some(high), deep] = size {
        let deep = deep.map(|d| format!(" \u{d7} {d}")).unwrap_or_default();
        says(tr!("library.parts.device_size"), format!("{wide} \u{d7} {high}{deep} mm"));
    }
    let of_number = |n: &str| {
        let part = shelf.part(n, p.line.manufacturer(), Some(&whole.header.id.hex())).ok().flatten();
        part.and_then(|x| x.part.line.description.map(|d| d.to_string())).unwrap_or_default()
    };
    let with: Vec<&str> = p.comes_with.iter().map(|g| g.number.as_str()).collect();
    says(tr!("library.parts.brings_with_it"), with.join(", "));
    says(tr!("shell.state.library"), whole.header.name.clone());
    let fits = p.accessories.iter().map(|g| (g.number.to_string(), of_number(g.number.as_str()))).collect();
    let description = p.line.description.as_ref().map(|d| d.as_str()).unwrap_or_default();
    Brings { title: [whole.number(), description].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} "), lines, fits }
}

/// A type of cable or wire in words, as [`brings_of`] has a part.
pub(crate) fn brings_of_type(whole: &WholeType) -> Brings {
    use ecad_electrical::styles::{cable, wire};
    let cat = if whole.is() == Conductor::Cable { &cable::CATALOGUE } else { &wire::CATALOGUE };
    let said = whole.said();
    let named = ["manufacturer_part_no", "description"];
    let line = |(word, value): (&&'static str, &String)| {
        let label = cat.field(word).map_or(*word, |f| f.label);
        (!named.contains(word)).then(|| (crate::text::label(label).to_string(), value.clone()))
    };
    let mut lines: Vec<(String, String)> = said.iter().filter_map(line).collect();
    lines.push((tr!("shell.state.library").to_string(), whole.header.name.clone()));
    let description = said.get("description").map(String::as_str).unwrap_or_default();
    let title = [whole.number(), description].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    Brings { title, lines, fits: Vec::new() }
}

/// What was asked of the field.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// Store the number as it is typed; empty clears it.
    Typed(String),
    /// Run this command line, or say why it could not be written.
    Line(Result<String, ecad_electrical::CmdError>),
}

/// The field of the part number `value` of `manufacturer`, called `label` and with the stable id `name`, with the list under it.
pub(crate) fn field(
    ui: &mut egui::Ui, pick: &mut PartPick, (value, manufacturer): (&str, &str), (label, name): (&str, &str), writable: bool,
) -> Option<Asked> {
    let (Some(owner), Some(shelf), true) = (pick.owner, pick.shelf.clone(), writable) else {
        w::read(ui, label, value, name);
        return None;
    };
    let id = egui::Id::unique((name, owner));
    let open_was = pick.open || pick.text.is_some();
    let step = |k| ui.input_mut(|i| open_was && i.consume_key(Modifiers::NONE, k));
    let (up, down) = (step(Key::ArrowUp), step(Key::ArrowDown));
    let mut buf = pick.text.clone().unwrap_or_else(|| value.to_string());
    let (r, chevron) = w::row(ui, label, |ui| w::input_choice(ui, &mut buf, ("", "", label, name), id, false, tr!("inspector.fields.choose")));
    prim::author_id(&chevron, &format!("{name}.choose"));
    if chevron.clicked() {
        pick.open = !pick.open;
        pick.at = None;
        if pick.open {
            r.request_focus();
        }
    }
    if r.changed() {
        (pick.text, pick.at) = (Some(buf.clone()), None);
    }
    let typed = pick.text.clone().filter(|t| t != value);
    let text = typed.as_deref().map(str::trim);
    let query = match (text, owner) {
        (Some(""), _) => None,
        (None, _) if !pick.open => None,
        (text, Owner::Cable(_)) => {
            Some(PartQuery { text: text.unwrap_or_default().into(), kind: Some(PartKind::Conductor(Conductor::Cable)), ..PartQuery::default() })
        }
        (Some(t), Owner::Device(_)) => Some(PartQuery { text: t.into(), rather: Some(pick.shown.device_type.clone()), ..PartQuery::default() }),
        (None, Owner::Device(_)) => Some(PartQuery { fits: Some(pick.shown.device_type.clone()), ..PartQuery::default() }),
    };
    let found = query.map(|q| shelf.find_parts(&q)).filter(|f| !f.is_empty() || pick.open);
    let mut taken: Option<Arc<PartRow>> = None;
    let mut in_list = false;
    if let Some(found) = &found {
        if (up || down) && !found.is_empty() {
            let n = found.len();
            pick.at = Some(pick.at.map_or(if down { 0 } else { n - 1 }, |at| if down { (at + 1) % n } else { (at + n - 1) % n }));
        }
        let (chosen, rect) = list(pick, &r, found, up || down);
        in_list = ui.input(|i| i.pointer.interact_pos().is_some_and(|p| rect.contains(p)) && (i.pointer.any_down() || i.pointer.any_released()));
        taken = chosen;
    }
    let mut asked = None;
    if r.lost_focus() && taken.is_none() {
        if in_list {
            // A click in the list is no end of the typing.
            r.request_focus();
        } else {
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let at = pick.at.take();
            if !crate::shell::keys::take_escape(ui.ctx()) {
                let whole = |f: &Arc<PartRow>| typed.as_deref().is_some_and(|t| f.number.trim().eq_ignore_ascii_case(t.trim()));
                let exact = found.as_ref().and_then(|f| {
                    let mut all = f.iter().filter(|x| whole(x));
                    // Two makers of one number: the list asks which.
                    all.next().filter(|_| all.next().is_none())
                });
                let under = found.as_ref().and_then(|f| f.get(at?)).filter(|_| enter);
                taken = under.or(exact).cloned();
                if taken.is_none() {
                    asked = typed.clone().map(Asked::Typed);
                }
            }
            (pick.text, pick.open) = (None, false);
        }
    }
    if let Some(p) = taken {
        (pick.text, pick.open, pick.at) = (None, false, None);
        ui.memory_mut(|m| m.surrender_focus(id));
        return Some(Asked::Line(line(owner, &p.number, &p.manufacturer, Vec::new())));
    }
    if found.is_none() && !value.is_empty() {
        let offers = fits(ui, pick, value, manufacturer);
        asked = asked.or(offers.map(|n| Asked::Line(line(owner, value, manufacturer, vec![n]))));
    }
    asked
}

/// The command that gives `owner` the part `number`, with these accessories.
pub(crate) fn line(owner: Owner, number: &str, manufacturer: &str, accessories: Vec<String>) -> Result<String, ecad_electrical::CmdError> {
    ecad_engine::commands::line::<Partpick>(&PartpickParams {
        devices: if let Owner::Device(d) = owner { vec![d.hex()] } else { Vec::new() },
        cables: if let Owner::Cable(k) = owner { vec![k.hex()] } else { Vec::new() },
        part: number.to_string(),
        manufacturer: Some(manufacturer.to_string()).filter(|m| !m.is_empty()),
        accessories,
        ..PartpickParams::default()
    })
}

/// The list of `found` under the field `r`, and what the part in view brings. The part clicked, and where the list is.
fn list(pick: &mut PartPick, r: &egui::Response, found: &[Arc<PartRow>], follow: bool) -> (Option<Arc<PartRow>>, egui::Rect) {
    let mut chosen = None;
    let shown = egui::Popup::from_response(r).id(r.id.with("parts")).open(true).close_behavior(egui::PopupCloseBehavior::IgnoreClicks).show(|ui| {
        ui.set_width(WIDTH.max(r.rect.width()));
        if found.is_empty() {
            ui.label(w::rich(ui, tr!("library.parts.none_fits"), ui_type::SMALL, w::text_2()));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_h = size::CONTROL_SMALL + space::XS;
        let mut area = egui::ScrollArea::vertical().id_salt("parts").max_height(row_h * ROWS as f32);
        if follow {
            area = area.vertical_scroll_offset((pick.at.unwrap_or(0) as f32 * row_h - row_h * ROWS as f32 / 2.0).max(0.0));
        }
        let mut hovered = None;
        area.show_rows(ui, row_h, found.len(), |ui, rows| {
            for n in rows {
                let Some(p) = found.get(n) else { continue };
                let r = row(ui, p, row_h, pick.at == Some(n));
                if r.hovered() {
                    hovered = Some(n);
                }
                if r.clicked() {
                    chosen = Some(p.clone());
                }
            }
        });
        ui.spacing_mut().item_spacing.y = space::XXS;
        if let Some(p) = found.get(hovered.or(pick.at).unwrap_or(0)) {
            ui.add_space(space::XS);
            ui.separator();
            ui.add_space(space::XS);
            if let Some(b) = pick.brings(&p.number, &p.manufacturer) {
                ui.add(egui::Label::new(w::rich(ui, &b.title, ui_type::BODY_EMPHASIS, w::text())).wrap());
                for (name, value) in &b.lines {
                    ui.add(egui::Label::new(w::rich(ui, format!("{name}: {value}"), ui_type::SMALL, w::text_2())).wrap());
                }
            }
        }
    });
    (chosen, shown.map_or(egui::Rect::NOTHING, |s| s.response.rect))
}

/// One part in the list: its number, and what it is.
fn row(ui: &mut egui::Ui, p: &PartRow, height: f32, at: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::click());
    let words = format!("{} {}", p.number, p.description);
    r.widget_info(|| WidgetInfo::selected(egui::accesskit::Role::ListBoxOption, true, at, &words));
    prim::author_id(&r, &format!("{ROW}.{}", p.number));
    let paint = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if at {
        prim::picked(&paint, rect, radius::FIELD);
    } else if r.hovered() {
        paint.rect_filled(rect, radius::FIELD, ecad_widgets::color(s.hover));
    }
    let mut x = rect.left() + space::S;
    for (text, style, ink) in [(&p.number, ui_type::BODY_EMPHASIS, s.text), (&p.description, ui_type::SMALL, s.text_2)] {
        let g = ecad_widgets::table::cells::fitted(ui, text, style, ecad_widgets::color(ink), (rect.right() - space::S - x).max(0.0));
        let wide = g.size().x;
        paint.galley(egui::pos2(x, rect.center().y - g.size().y / 2.0), g, ecad_widgets::color(ink));
        x += wide + space::M;
    }
    r
}

/// What else fits the part `number`, as small buttons under its field. The one clicked.
fn fits(ui: &mut egui::Ui, pick: &mut PartPick, number: &str, manufacturer: &str) -> Option<String> {
    let all = pick.brings(number, manufacturer)?.fits;
    let left: Vec<_> = all.into_iter().filter(|(n, _)| !pick.shown.has.contains(&n.to_lowercase())).collect();
    if left.is_empty() {
        return None;
    }
    let mut asked = None;
    w::row(ui, tr!("library.parts.fits"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            for (n, what) in left {
                let r = ui.add(prim::Button::new(&format!("+ {n}")).small()).on_hover_text(&what);
                prim::author_id(&r, &format!("{FITS}.{n}"));
                if r.clicked() {
                    asked = Some(n);
                }
            }
        });
    });
    asked
}
