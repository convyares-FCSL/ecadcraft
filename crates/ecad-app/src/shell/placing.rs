//! Placing a device: the picker at the
//! canvas's top left while Place Symbol runs.
//!
//! - **Open** while the tool asks for a symbol (Device ▸ Symbol, or the chip's Change): the
//!   Symbol | Connector switch, a search, the matching symbols as tiles, a note pointing to the
//!   Library, and, once a symbol is chosen, what it can be placed as (a new device with the next
//!   free tag, or another symbol of a device that takes it; [`crate::library::search::choices`]).
//! - **Folded** to a chip once a symbol is chosen and the tool asks for the point: the symbol,
//!   "as -K02", Change (P) and search. P or the chip opens it again.
//!
//! Enter in the search takes the first match shown; with no match the tool offers no symbol until one is chosen.
//! Choosing runs what Find symbol always ran ([`App::start_pick`], [`App::start_choice`]);
//! Connector starts Device ▸ Connector, whose questions the connector builder shows
//! ([`crate::shell::connector`]).
//!
//! Update map: the tiles come from the built-in table (no project read); the second step is read
//! from the project when the symbol or the project's change count moved.

use ecad_electrical::symbols;
use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::prim::SearchField;
use ecad_widgets::tokens::{Icon, line, radius, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::library::search::{Choice, Pick};
use crate::shell::app::App;
use crate::shell::bar;

/// A tab, the room right of the search field, and a tile's picture.
const TAB: egui::Vec2 = egui::vec2(36.0, 30.0);
const SEARCH_GAP: f32 = 140.0;
const TILE_PICTURE_H: f32 = 56.0;

/// Accessible labels.
pub const PICKER: &str = "Symbol picker";
pub const CHIP: &str = "Placing";
pub const CHANGE: &str = "Change symbol";
pub const SEARCH: &str = "Search symbols";
pub const FIELD: &str = "Find a symbol";
pub(crate) const BROWSE: &str = "Browse the library";
pub(crate) const SYMBOL_TAB: &str = "Symbol";
pub(crate) const CONNECTOR_TAB: &str = "Connector";

/// The panel's width, its tiles per row and most tiles shown.
pub(crate) const WIDTH: f32 = 396.0;
/// Room after the search field for its count ("12 of 40").
const COUNT_WIDTH: f32 = 72.0;
const COLUMNS: usize = 3;
const MAX_TILES: usize = 9;
const TILE_H: f32 = 104.0;

/// The picker's state between frames.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// The symbol chosen for the running Place Symbol, when the window knows it.
    pub symbol: Option<ecad_electrical::symbols::StarterKey>,
    /// The person opened the picker while the tool asks for a point (Change, P, the chip).
    pub open: bool,
    /// The symbol was dragged off the Devices list and the pointer is still down: letting go places it there.
    pub dragged: bool,
    /// The panel's search text, and whether the field takes the keyboard next frame.
    pub query: String,
    focus: bool,
    /// The picker was open last frame (opening it gives its search field the keyboard).
    was_open: bool,
    /// The second step for (symbol, change count).
    choices: Option<((symbols::StarterKey, u64), Vec<Choice>)>,
    /// How many times the second step was read from the project (tests).
    pub reads: u64,
    /// What the project says of the device being placed, for the prompt, symbol, page and change count it was read at.
    pub(crate) device: Option<(ReadAt, Read)>,
    /// Why the contacts typed in the Device panel were refused, and what was typed.
    pub(crate) offer_refusal: Option<(String, String)>,
    /// Contacts being typed there and not confirmed yet.
    pub(crate) offer_typed: Option<String>,
    /// What was typed at the command line last frame while the tool asked for a symbol: the
    /// answer it took when the prompt moved on.
    typed: Option<String>,
}

/// What [`Read`] was read for: the prompt, the symbol, the page shown and the change count.
type ReadAt = (String, Option<symbols::StarterKey>, Option<ecad_model::PageId>, u64);

/// The device being placed, as the project has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Read {
    /// Its contacts, when its kind of device has some.
    pub offer: Option<Offer>,
    /// Its function and location, by where the symbol goes.
    pub at: Option<ecad_electrical::locations::PlacedAspects>,
    /// The description of the device the symbol joins; empty when it has none.
    pub description: String,
}

/// The contacts of the device being placed, which the Device panel sets before the click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    /// As written: `1NO+1NC`; empty when it lists none.
    pub contacts: String,
    /// What the parts of the device it joins bring, when none is written.
    pub parts: String,
    /// The numbers a new device's first contact takes from them; empty: the symbol's own.
    pub labels: Vec<String>,
}

/// The built-in symbol a typed answer to "Enter symbol" names: its key, or the one symbol the
/// text finds (as the tool takes one match). `None` for a device tag, a project symbol or an
/// answer that matches several.
pub(crate) fn typed_symbol(text: &str) -> Option<symbols::StarterKey> {
    let t = text.trim();
    if let Some(s) = symbols::catalogue::by_key(t) {
        return Some(s.key);
    }
    match symbols::project::search(t).as_slice() {
        [one] => Some(one.key),
        _ => None,
    }
}

/// What the picker shows this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Nothing,
    Open,
    Chip,
}

/// The tag a Place Symbol prompt names ("… (new device -K02, rotation 0)" or "… (joins -K01 as
/// 13/14, …)"), if it names one: a device it joins by its whole name (`-B01 X01`).
pub(crate) fn tag_in(prompt: &str) -> Option<String> {
    if let Some(name) = joined_in(prompt) {
        return Some(name.to_string());
    }
    let (_, after) = prompt.split_once(tr!("shell.placing.new_device"))?;
    let tag: String = after.chars().take_while(|c| !c.is_whitespace() && *c != ',' && *c != ')').collect();
    (!tag.is_empty()).then_some(tag)
}

/// The device a Place Symbol prompt says the symbol joins, by its whole printed name (`-B01 K1`).
fn joined_in(prompt: &str) -> Option<&str> {
    let (_, rest) = prompt.split_once("joins ")?;
    let name = rest.split_once(", rotation ").map_or(rest, |(n, _)| n);
    Some(name.split_once(" as ").map_or(name, |(n, _)| n))
}

/// The contacts a Place Symbol prompt says the new device is given (`1/2 NC, 1/2 NC`).
fn contacts_in(prompt: &str) -> Option<&str> {
    prompt.split_once(ecad_engine::devices::WITH_CONTACTS)?.1.rsplit_once(", rotation ").map(|(c, _)| c)
}

/// The labels a Place Symbol prompt says the symbol gets when it joins a device ("… (joins -K01 as 13/14, …)").
pub(crate) fn labels_in(prompt: &str) -> Vec<String> {
    let said = prompt.split_once("joins ").and_then(|(_, rest)| rest.split_once(" as ")).and_then(|(_, rest)| rest.split_once(", rotation "));
    said.map(|(l, _)| l.split('/').map(str::to_string).collect()).filter(|v: &Vec<String>| v.iter().all(|l| !l.contains(' '))).unwrap_or_default()
}

impl App {
    /// What the picker shows: open while Place Symbol asks for a symbol or the person opened it,
    /// folded while it asks for anything else, nothing when it is not running.
    pub fn picker_shown(&self) -> Shown {
        let placing = self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("place"));
        if !placing || !self.shell.state.workspace.shows_page(self.shell.state.tab()) {
            return Shown::Nothing;
        }
        let asks_symbol =
            self.cad.session.current_prompt().is_some_and(|p| p.message.starts_with("Enter symbol") && !p.message.contains(" to add to "));
        if asks_symbol || self.shell.tools.placing.open { Shown::Open } else { Shown::Chip }
    }

    /// What the project says of the device being placed, read again when the prompt, the page or the project moved.
    pub(crate) fn sync_placing(&mut self) {
        let prompt = self.cad.session.current_prompt().filter(|_| self.picker_shown() != Shown::Nothing);
        let Some((message, keywords)) = prompt.map(|p| (p.message.clone(), p.keywords.clone())) else {
            self.shell.tools.placing.device = None;
            self.shell.tools.placing.offer_refusal = None;
            self.shell.tools.placing.offer_typed = None;
            return;
        };
        let key: ReadAt = (message, self.shell.tools.placing.symbol, self.panel.active, self.change_count());
        if self.shell.tools.placing.device.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let joined = joined_in(&key.0);
        let read = |p: &ecad_engine::Project| {
            use ecad_electrical::devices::traits::DeviceKind;
            let doc = p.ledger.document();
            let c = joined.and_then(|tag| ecad_electrical::devices::tags::device_named(doc, tag).ok());
            let device = c.and_then(|c| doc.devices().get(&c));
            Read {
                offer: device.and_then(|d| {
                    let contacts = d.device_type.as_contacts()?.contacts().to_string();
                    let parts = c.and_then(|c| ecad_electrical::references::devices::parse::from_its_parts(doc, c)).unwrap_or_default();
                    Some(Offer { contacts, parts, labels: Vec::new() })
                }),
                at: key.2.map(|page| ecad_electrical::locations::PlacedAspects::of(doc, c, page)),
                description: device.and_then(|d| d.description.as_ref()).map(ToString::to_string).unwrap_or_default(),
            }
        };
        let mut device = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| read(p)).ok()).unwrap_or_default();
        if joined.is_none() && keywords.iter().any(|k| k == ecad_engine::devices::CONTACTS) {
            let contacts = contacts_in(&key.0).unwrap_or_default().to_string();
            let symbol = key.1.map(symbols::catalogue::starter);
            let labels = symbol.and_then(|s| ecad_electrical::devices::placing::first_labels(s, &contacts).ok().flatten()).unwrap_or_default();
            device.offer = Some(Offer { contacts, parts: String::new(), labels });
        }
        self.shell.tools.placing.device = Some((key, device));
        self.shell.tools.placing.offer_refusal = None;
    }

    /// The function and location the device being placed has once the page is clicked where the pointer is.
    pub(crate) fn placing_at(&self) -> Option<[ecad_electrical::locations::Located; 2]> {
        let (_, device) = self.shell.tools.placing.device.as_ref()?;
        let at = self.cad.canvas.cursor.map(|p| ecad_model::Pt::new(p.x, p.y));
        Some(device.at.as_ref()?.at(at))
    }

    /// Set the contacts of the device being placed, typed in the Device panel, by the tool's Contacts: a device that exists
    /// has them set as its panel does afterwards, a new one gets them with its first symbol. The tool goes on; a refusal is
    /// said under the field.
    pub(crate) fn set_offer(&mut self, text: &str) {
        self.sync_placing();
        let Some(offer) = self.shell.tools.placing.device.as_ref().and_then(|(_, d)| d.offer.clone()) else { return };
        let text = text.trim();
        // The same contacts written another way are no change.
        let read = ecad_electrical::references::devices::parse::parse_offer;
        if text == offer.contacts || read(text).is_ok_and(|new| read(&offer.contacts).is_ok_and(|old| new == old)) {
            self.shell.tools.placing.offer_refusal = None;
            return;
        }
        // Read first: refused, the tool would still ask for them.
        let refusal = read(text).err().filter(|_| !text.is_empty()).map(|e| e.to_string()).or_else(|| {
            use ecad_canvas::Input;
            let session = &mut self.cad.session;
            let answers = [Input::Keyword(ecad_engine::devices::CONTACTS.into()), Input::Text(text.into())];
            answers.into_iter().try_for_each(|a| session.input(a)).err().map(|e| e.to_string())
        });
        self.sync_placing();
        self.command.focus_drawing = refusal.is_none();
        self.shell.tools.placing.offer_refusal = refusal.map(|e| (text.to_string(), e));
        self.after_logic();
    }

    /// Contacts typed and not confirmed are taken when the pointer is pressed, before the page takes the click: the
    /// symbol it places has their numbers.
    pub(crate) fn take_typed_offer(&mut self, ctx: &egui::Context) {
        if self.shell.tools.placing.offer_typed.is_none() || !ctx.input(|i| i.pointer.any_pressed()) {
            return;
        }
        if let Some(text) = self.shell.tools.placing.offer_typed.take() {
            self.set_offer(&text);
            if let Some((_, why)) = &self.shell.tools.placing.offer_refusal {
                self.cad.session.echo(why.clone());
            }
        }
    }

    /// Open the picker while placing (P, Change, the chip).
    pub fn open_picker(&mut self) {
        self.shell.tools.placing.open = true;
        self.shell.tools.placing.focus = true;
    }

    /// Draw the picker or its chip at the canvas's top left (Draw, while Place Symbol runs).
    pub(crate) fn placing_frame(&mut self, ui: &mut egui::Ui) {
        let shown = self.picker_shown();
        self.shell.tools.panel_right = None;
        if shown == Shown::Nothing {
            self.shell.tools.placing.was_open = false;
            if self.cad.session.running.is_none() {
                self.shell.tools.placing = State::default();
            }
            return;
        }
        let Some(canvas) = self.shell.page_rect else { return };
        let at = canvas.min + vec2(space::M, space::M);
        // However it opened (Device ▸ Symbol, P, Change), typing goes to its search, not the
        // command line.
        let st = &mut self.shell.tools.placing;
        if shown == Shown::Open && !st.was_open {
            st.focus = true;
            // The tool's start gave the command line the keyboard; the search takes it.
            self.command.focus_drawing = false;
        }
        st.was_open = shown == Shown::Open;
        // Which symbol is being placed: while the tool asks for one, the default it offers (a
        // click takes it); once it moved on, what was typed if anything was (a tile or Find
        // symbol set it already, through `start_pick`).
        let asks_symbol = self.cad.session.current_prompt().filter(|p| p.message.starts_with("Enter symbol"));
        let buffer = self.cad.cmd.buffer.trim().to_string();
        let st = &mut self.shell.tools.placing;
        match asks_symbol {
            Some(p) => {
                st.symbol = p.default.as_deref().and_then(symbols::catalogue::by_key).map(|s| s.key);
                st.typed = (!buffer.is_empty()).then_some(buffer);
            }
            None => {
                if let Some(t) = st.typed.take() {
                    st.symbol = typed_symbol(&t);
                }
            }
        }
        // P opens the picker, unless the prompt takes the letter as text (a tag such as -P02).
        let p_key = ui.ctx().input(|i| i.key_pressed(egui::Key::P) && i.modifiers.is_none())
            && !ecad_canvas::view::framework::widget_has_keyboard(ui.ctx())
            && !crate::shell::keys::prompt_takes(self, 'P');
        match shown {
            Shown::Chip => {
                if self.chip(ui, at) || p_key {
                    self.open_picker();
                }
            }
            Shown::Open => self.picker(ui, at, canvas),
            Shown::Nothing => {}
        }
    }

    /// The folded chip: the symbol, "as -K02", Change (P) and search. True when clicked.
    fn chip(&mut self, ui: &mut egui::Ui, at: egui::Pos2) -> bool {
        let s = ecad_widgets::SHELL;
        let sym = self.shell.tools.placing.symbol.map(symbols::catalogue::starter);
        let tag = self.cad.session.current_prompt().and_then(|p| tag_in(&p.message));
        let name = sym.map_or(tr!("commands.actions.symbol"), |x| crate::text::label(x.name));
        let as_words = match &tag {
            Some(t) => tr!("shell.placing.as_t_iec_built_in", t = t.to_string()),
            None => tr!("library.browser.iec_built_in").to_string(),
        };
        let mut clicked = false;
        let area = egui::Area::new(egui::Id::unique("ecad.shell.placing.chip")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            popover_frame().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::M;
                    let (r, resp) = ui.allocate_exact_size(TAB, egui::Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(CHIP)));
                    clicked |= resp.clicked();
                    thumb(ui, r, sym);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(
                            egui::RichText::new(name)
                                .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS))
                                .color(ecad_widgets::color(s.text)),
                        );
                        ui.label(
                            egui::RichText::new(&as_words)
                                .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                                .color(ecad_widgets::color(s.text_2)),
                        );
                    });
                    ui.separator();
                    let change = ui.add(prim::Button::new(tr!("shell.placing.change")).kind(prim::Kind::Quiet).small());
                    change.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(CHANGE)));
                    clicked |= change.clicked();
                    prim::keycap(ui, "P");
                    clicked |= ui.add(prim::IconButton::new(Icon::Search, crate::text::label(SEARCH))).clicked();
                });
            });
        });
        self.shell.tools.panel_right = Some(area.response.rect.right());
        self.shell.tools.chip_text = format!("{name} {as_words}");
        clicked
    }

    /// The open picker.
    fn picker(&mut self, ui: &mut egui::Ui, at: egui::Pos2, canvas: Rect) {
        let s = ecad_widgets::SHELL;
        let q = self.shell.tools.placing.query.clone();
        let found = symbols::project::search(q.trim());
        let total = symbols::catalogue::STARTERS.len();
        let chosen_key = self.shell.tools.placing.symbol;
        let choices = chosen_key.map(|k| self.picker_choices(k)).unwrap_or_default();
        let mut pick = None;
        let mut entered = false;
        let mut choice = None;
        let mut connector = false;
        let mut browse = false;
        let mut close = false;
        let max_h = (canvas.height() - 2.0 * space::M).max(200.0);
        let focus = std::mem::take(&mut self.shell.tools.placing.focus);
        let query = &mut self.shell.tools.placing.query;
        let area = egui::Area::new(egui::Id::unique("ecad.shell.placing.picker")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            popover_frame().show(ui, |ui| {
                ui.set_width(WIDTH - 2.0 * space::L);
                ui.set_max_width(WIDTH - 2.0 * space::L);
                ui.set_max_height(max_h);
                let r = ui.label("");
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, crate::text::label(PICKER)));
                (connector, close) = tabs(ui, true);
                ui.add_space(space::S);
                // The search.
                ui.horizontal(|ui| {
                    let r = SearchField::new(query, crate::text::label(FIELD))
                        .id(egui::Id::unique("ecad.shell.placing.field"))
                        .placeholder(tr!("shell.placing.find_a_symbol_tag_or_family"))
                        .char_limit(symbols::project::MAX_QUERY)
                        .width(WIDTH - 2.0 * space::L - COUNT_WIDTH)
                        .show(ui);
                    if focus {
                        r.request_focus();
                    }
                    entered = searched(ui, &r);
                    prim::read_value(ui, &tr!("shell.placing.count_of_total", count = found.len().to_string(), total = total.to_string()));
                });
                ui.add_space(space::S);
                if found.is_empty() {
                    ui.label(egui::RichText::new(tr!("shell.symbol_library.no_symbol_matches")).color(ecad_widgets::color(s.text_2)));
                }
                // The tiles.
                let w = (WIDTH - 2.0 * space::L - space::S * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
                for row in found.chunks(COLUMNS).take(MAX_TILES / COLUMNS) {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::S;
                        for sym in row {
                            if tile(ui, sym, w, chosen_key == Some(sym.key)).clicked() {
                                pick = Some(sym.key);
                            }
                        }
                    });
                }
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    ui.allocate_ui(vec2(WIDTH - 2.0 * space::L - SEARCH_GAP, ecad_widgets::tokens::size::SEARCH_FIELD), |ui| {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(tr!("shell.placing.this_panel_places_by_search_for"))
                                    .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL))
                                    .color(ecad_widgets::color(s.text_2)),
                            )
                            .wrap(),
                        )
                    });
                    browse = ui.add(prim::Button::new(crate::text::label(BROWSE)).small()).clicked();
                });
                // The second step: what the chosen symbol is placed as.
                if let Some(sym) = chosen_key.map(symbols::catalogue::starter)
                    && !choices.is_empty()
                {
                    ui.separator();
                    ui.horizontal(|ui| {
                        ui.label(
                            egui::RichText::new(crate::text::label(sym.name))
                                .font(ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS))
                                .color(ecad_widgets::color(s.text)),
                        );
                        prim::read_value(
                            ui,
                            &tr!("shell.placing.tag_letter_sym_sym2", sym = sym.prefix().to_string(), sym2 = (sym.labels().join(", ")).to_string()),
                        );
                    });
                    for (i, c) in choices.iter().enumerate() {
                        if ui
                            .radio(
                                i == 0 && c.device.is_none(),
                                egui::RichText::new(c.text.trim()).font(ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY)),
                            )
                            .clicked()
                        {
                            choice = Some(c.clone());
                        }
                    }
                }
            });
        });
        self.shell.tools.panel_right = Some(area.response.rect.right());
        // The × ends placing, as Esc does.
        if close {
            self.cad.session.cancel();
            self.shell.tools.placing = State::default();
            return;
        }
        if connector && let Some(a) = crate::commands::actions::find("place.connector") {
            self.shell.tools.placing = State::default();
            self.start_tool(a);
            return;
        }
        if browse {
            // The library's symbols, the panel's own kind.
            self.library.browser.tab = crate::library::browser::LibraryTab::Symbols;
            self.set_workspace(crate::shell::Workspace::Library);
            self.shell.state.set_tab(crate::shell::Tab::Symbols);
            return;
        }
        // Enter in the search takes the first match shown; with nothing typed, the symbol already chosen.
        if entered {
            pick = if q.trim().is_empty() { chosen_key } else { found.first().map(|s| s.key) };
            if pick.is_none() {
                self.shell.tools.placing.focus = true;
                if !q.trim().is_empty() {
                    self.place_no_symbol();
                }
                return;
            }
        }
        if let Some(k) = pick {
            self.shell.tools.placing.open = false;
            self.shell.tools.placing.symbol = Some(k);
            let _ = self.start_pick(Pick::Symbol(k));
        }
        if let Some(c) = choice {
            self.shell.tools.placing.open = false;
            let _ = self.start_choice(&c);
        }
    }

    /// The second step for symbol `key`, read again only when the project changed.
    fn picker_choices(&mut self, key: symbols::StarterKey) -> Vec<Choice> {
        let Some(p) = self.project.clone() else { return Vec::new() };
        let count = self.change_count();
        if let Some(((k, n), v)) = &self.shell.tools.placing.choices
            && *k == key
            && *n == count
        {
            return v.clone();
        }
        let v = p.read(&mut self.cad.session, |p, _| crate::library::search::choices(p, &Pick::Symbol(key))).unwrap_or_default();
        self.shell.tools.placing.reads += 1;
        self.shell.tools.placing.choices = Some(((key, count), v.clone()));
        v
    }
}

/// Whether Enter was pressed in the search field `r`, which takes the key.
pub(crate) fn searched(ui: &egui::Ui, r: &egui::Response) -> bool {
    r.lost_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter))
}

/// The frame of the chip and the picker: the floating panel.
pub(crate) fn popover_frame() -> egui::Frame {
    let s = ecad_widgets::SHELL;
    egui::Frame::new()
        .fill(ecad_widgets::color(s.panel))
        .stroke(egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
        .corner_radius(ecad_widgets::style::corner(radius::POPOVER))
        .shadow(ecad_widgets::style::shadow())
        .inner_margin(egui::Margin::same(space::L as i8))
}

/// The Symbol | Connector switch with P beside it and the panel's close × (Symbol is shown while placing a
/// symbol, and Connector while the connector builder runs). What was clicked: the other side, the ×.
pub(crate) fn tabs(ui: &mut egui::Ui, symbol: bool) -> (bool, bool) {
    let mut other = false;
    let mut close = false;
    ui.horizontal(|ui| {
        let w = (ui.available_width() - 32.0 - CLOSE_ROOM) / 2.0;
        for (label, on) in [(crate::text::label(SYMBOL_TAB), symbol), (crate::text::label(CONNECTOR_TAB), !symbol)] {
            let (r, resp) = ui.allocate_exact_size(vec2(w, ecad_widgets::tokens::size::ROW_LIST), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, label));
            let s = ecad_widgets::SHELL;
            let fill = if on { s.raised } else { s.bg };
            ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::BUTTON), ecad_widgets::color(fill));
            ui.painter().text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                label,
                bar::font(ui, ui_type::BODY),
                ecad_widgets::color(if on { s.text } else { s.text_2 }),
            );
            other |= resp.clicked() && !on;
        }
        prim::keycap(ui, "P");
        let words = tr!("shell.placing.close_the_panel");
        close = prim::icon_button(ui, Icon::Close, words).on_hover_text(words).clicked();
    });
    (other, close)
}

/// The room the close × takes at the end of the tabs.
const CLOSE_ROOM: f32 = 28.0;

/// A symbol drawn in `r` on a light tile (the sheet's paper), or a plain tile.
fn thumb(ui: &egui::Ui, r: Rect, sym: Option<&symbols::Starter>) {
    thumb_of(ui, r, sym.and_then(|s| s.definition().ok()));
}

/// Definition `def` drawn in `r` on a light tile, or a plain tile.
fn thumb_of(ui: &egui::Ui, r: Rect, def: Option<&ecad_model::Definition>) {
    let paper = ecad_widgets::color(ecad_model::palette::sheet::PAPER.sheet);
    ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::CHIP), paper);
    if let Some(d) = def {
        crate::library::browser::paint_symbol(ui.painter(), r.shrink(space::XS), d, ecad_widgets::color(ecad_model::palette::sheet::PAPER.ink), None);
    }
}

/// One tile of a built-in symbol ([`symbol_tile`]).
pub(crate) fn tile(ui: &mut egui::Ui, sym: &symbols::Starter, w: f32, on: bool) -> egui::Response {
    symbol_tile(ui, crate::text::label(sym.name), tr!("library.browser.iec_built_in"), sym.definition().ok(), w, on)
}

/// One tile: the symbol, its name on one line (cut short with `…`, the whole name on hover and as its accessible
/// name) and, under it, where it comes from (`source`). A tile with the keyboard is outlined.
pub(crate) fn symbol_tile(ui: &mut egui::Ui, name: &str, source: &str, def: Option<&ecad_model::Definition>, w: f32, on: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(vec2(w, TILE_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, name));
    let fill = if on {
        s.accent_soft
    } else if resp.hovered() {
        s.hover
    } else {
        s.raised
    };
    let stroke = if on || resp.has_focus() { s.accent } else { s.line };
    let width = if resp.has_focus() { 2.0 * ecad_widgets::tokens::line::HAIRLINE_PX } else { ecad_widgets::tokens::line::HAIRLINE_PX };
    ui.painter().rect(
        r,
        ecad_widgets::style::corner(radius::TILE),
        ecad_widgets::color(fill),
        egui::Stroke::new(width, ecad_widgets::color(stroke)),
        egui::StrokeKind::Inside,
    );
    thumb_of(ui, Rect::from_min_size(r.min + vec2(space::XS, space::XS), vec2(w - 2.0 * space::XS, TILE_PICTURE_H)), def);
    let mut job = egui::text::LayoutJob::single_section(
        name.to_string(),
        egui::TextFormat { font_id: bar::font(ui, ui_type::SMALL), color: ecad_widgets::color(s.text), ..Default::default() },
    );
    job.wrap = egui::text::TextWrapping { max_width: w - 2.0 * space::XS, max_rows: 1, break_anywhere: false, overflow_character: Some('\u{2026}') };
    let text = ui.painter().layout_job(job);
    let y = r.top() + space::XS + TILE_PICTURE_H + space::XS;
    ui.painter().galley(pos2(r.center().x - text.size().x / 2.0, y), text.clone(), ecad_widgets::color(s.text));
    ui.painter().text(
        pos2(r.center().x, y + text.size().y + space::XXS),
        egui::Align2::CENTER_TOP,
        source,
        bar::font(ui, ui_type::CAPTION),
        ecad_widgets::color(s.text_3),
    );
    if text.elided { resp.on_hover_text(name) } else { resp }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chip_reads_the_tag_the_prompt_names() {
        assert_eq!(tag_in("Specify insertion point (new device -K02, rotation 0)").as_deref(), Some("-K02"));
        assert_eq!(tag_in("Specify insertion point (joins -K01 as 13/14, rotation 90)").as_deref(), Some("-K01"));
        assert_eq!(tag_in("Specify insertion point (rotation 0)"), None);
    }

    #[test]
    fn the_prompt_says_whose_contacts_are_set() {
        assert_eq!(contacts_in("Specify insertion point (new device -S03 with contacts 1/2 NC, 1/2 NC, rotation 0)"), Some("1/2 NC, 1/2 NC"));
        assert_eq!(contacts_in("Specify insertion point (new device -S03, rotation 0)"), None);
        // A sub-part's name has a space: never its parent's contacts.
        assert_eq!(joined_in("Specify insertion point (joins -B01 K1 as 13/14, rotation 0)"), Some("-B01 K1"));
        assert_eq!(joined_in("Specify insertion point (joins -K01, rotation 0)"), Some("-K01"));
    }

    #[test]
    fn a_typed_symbol_is_its_key_or_its_one_match() {
        assert_eq!(typed_symbol(" lamp "), Some(symbols::StarterKey::Lamp));
        assert_eq!(typed_symbol("-K01"), None, "a device tag names no symbol");
    }
}
