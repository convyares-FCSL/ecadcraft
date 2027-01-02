//! The symbol search: one text field that finds starter symbols by
//! name, alias or tag prefix, and devices already in the project by tag. A row starts Place
//! Symbol with it (a symbol) or adds a symbol to it (a device).
//!
//! The field lives in a small window of the app's own (**Find Symbol**).
//! The same search is typed at the `place` prompt.
//!
//! It only reads the project, under the handle's short loca.key.and_then(|k| crate::shell::keymap::first_words(k.bind_id())).map(|k| format!(" {k}")).unwrap_or_default(), and only when the query or the
//! project's head changed.
//!
//! The same field also finds pages (by number or title) and actions (the
//! action table, by label and search words). Picking one of those runs it at once: a page is
//! shown, an action runs on the selection or starts its tool ([`SymbolSearch::ran`]).

use std::collections::BTreeSet;

use ecad_electrical::symbols;
use ecad_engine::libraries::Shelf;
use ecad_model::{DefinitionId, DeviceId, Document, Subject};
use ecad_text_macros::tr;
use ecad_widgets::prim::SearchField;
use eframe::egui;

/// The text field's element name.
pub(crate) const FIELD_ID: &str = "ecad.symbolsearch";
/// The search field's width.
const FIELD_WIDTH: f32 = 420.0;
/// The results list's element name.
pub(crate) const RESULTS_ID: &str = "ecad.symbolresults";
/// The second step's list.
pub(crate) const CHOICES_ID: &str = "ecad.symbolchoices";
/// The field's visible label (headless tests find it by this).
pub const FIELD_LABEL: &str = "Find symbol or device";
/// The window's title.
pub const TITLE: &str = "Find Symbol";
/// Most rows shown before `and N more`.
pub const MAX_ROWS: usize = 10;

/// What a result row starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pick {
    /// Place Symbol with this starter symbol.
    Symbol(ecad_electrical::symbols::StarterKey),
    /// Place Symbol adding a symbol to the device with this tag.
    Device(String),
    /// Place what this device has still to draw: the Devices list's row, when there is more than one.
    Next(DeviceId),
    /// Place this contact of the device's list (`17/18`), which more than one symbol could draw.
    Contact(DeviceId, String),
    /// Show this page.
    Page(ecad_model::PageId),
    /// Run this action (its id in the action table).
    Action(&'static str),
    /// Place Symbol with this project symbol (its key), or this one of a library (`library:key`).
    Project(String),
}

/// Most pages and most actions Ctrl+Space lists before the symbols.
pub const MAX_PAGES: usize = 3;
pub(crate) const MAX_ACTIONS: usize = 4;

/// One result row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub text: String,
    pub pick: Pick,
}

/// The rows for `query` (devices first, then the symbols of the project, of the libraries on `shelf` and the built-in ones), how many more
/// there are, and the "nothing" line when nothing matches.
pub fn rows(doc: Option<&Document>, shelf: &Shelf, query: &str) -> (Vec<Row>, usize, Option<String>) {
    let q: String = query.trim().chars().take(symbols::project::MAX_QUERY).collect();
    let mut out = Vec::new();
    if let Some(doc) = doc
        && !q.is_empty()
    {
        let ql = q.to_lowercase();
        let pages = ecad_engine::tree_rows(doc, |_| false).into_iter().filter_map(|r| match r {
            ecad_engine::TreeRow::Page(p) => Some(p),
            ecad_engine::TreeRow::Folder { .. } => None,
        });
        for p in pages.filter(|p| p.number.to_lowercase() == ql || p.title.to_lowercase().contains(&ql)).take(MAX_PAGES) {
            out.push(Row { text: format!("{:<6} {:<26}  (page)", p.number, clip(&p.title, 26)), pick: Pick::Page(p.id) });
        }
    }
    for a in crate::commands::actions::search(&q, MAX_ACTIONS) {
        let key = a.key.and_then(|k| crate::shell::keymap::first_words(k.bind_id())).map(|k| format!(" {k}")).unwrap_or_default();
        out.push(Row {
            text: tr!("library.search.label_key_action", label = format!("{:<33}", a.label), key = key.to_string()),
            pick: Pick::Action(a.id),
        });
    }
    if let Some(doc) = doc
        && !q.is_empty()
    {
        for c in ecad_electrical::devices::json::devices(doc, Some(&q)) {
            let tag = ecad_electrical::devices::tags::tag_words(doc, c);
            let n = doc.representations_of(Subject::Device(c)).count();
            let pages = ecad_electrical::devices::tags::pages_words(doc, c);
            out.push(Row {
                text: tr!(
                    "library.search.tag_c_n_pages_device",
                    tag = format!("{:<6}", tag),
                    c = format!("{:<26}", clip(&ecad_electrical::devices::tags::description(doc, c), 26)),
                    n = tr!("library.browser.n_symbol", n = n as u64),
                    pages = pages.to_string()
                ),
                pick: Pick::Device(tag),
            });
        }
    }
    // The project's own symbols, before the built-ins.
    if let Some(doc) = doc {
        for v in symbols::project::project_symbols(doc).into_iter().filter(|v| v.def.drawn_for.is_schematic()) {
            let Some(key) = v.key().filter(|_| symbols::project::search_finds(v.def, &q)) else { continue };
            out.push(Row {
                text: tr!(
                    "library.search.key_name_project_v_seq_symbol",
                    key = format!("{:<6}", key),
                    name = format!("{:<26}", clip(&v.def.name, 26)),
                    seq = v.seq.to_string()
                ),
                pick: Pick::Project(key.to_string()),
            });
        }
    }
    let held: BTreeSet<DefinitionId> = doc.map(|d| symbols::project::project_symbols(d).iter().map(|v| v.lineage).collect()).unwrap_or_default();
    let of_standard = doc.map(symbols::drawn::of_standard).unwrap_or_default();
    for s in shelf.find(&q).iter().filter(|s| s.is_for(&of_standard) && !held.contains(&s.id) && s.definition.drawn_for.is_schematic()) {
        let text = format!("{:<6} {:<26} {}  {}", clip(&s.about.key, 12), clip(&s.about.name, 26), s.from, tr!("libraries.a_symbol"));
        out.push(Row { text, pick: Pick::Project(s.place_key()) });
    }
    let by = if let Some(doc) = doc { doc } else { ecad_engine::project::no_project() };
    let iso = shelf.offers_iso_symbols(by.stands_on_iso());
    for s in symbols::project::search(by, &q).into_iter().filter(|s| iso && !of_standard.contains_key(&s.key)) {
        let prefix = doc.map_or_else(|| s.prefix().to_string(), |d| ecad_electrical::devices::prefix_for(d, s));
        out.push(Row { text: format!("{:<6} {:<26} -{prefix:<3} {}  (symbol)", s.key, s.name, s.iso_labels().join("/")), pick: Pick::Symbol(s.key) });
    }
    let more = out.len().saturating_sub(MAX_ROWS);
    out.truncate(MAX_ROWS);
    let nothing = out.is_empty().then(|| tr!("library.search.nothing_matches_q", q = q.to_string()));
    (out, more, nothing)
}

fn clip(t: &str, n: usize) -> String {
    if t.chars().count() <= n { t.to_string() } else { format!("{}…", t.chars().take(n.saturating_sub(1)).collect::<String>()) }
}

/// What a click in the second step places (no Enter needed): a
/// symbol, as a new device (`device: None`) or as another symbol of the device with that tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub text: String,
    pub symbol: ecad_electrical::symbols::StarterKey,
    pub device: Option<String>,
    /// The device this one symbol is placed for, from the Devices list: the tool ends after it.
    pub next: Option<DeviceId>,
    /// The contact of its list that it draws, where that one was picked.
    pub contact: Option<String>,
}

/// Most choices the second step lists.
pub const MAX_CHOICES: usize = 10;

/// The second step for `pick`. A symbol: "New device (-K02)" first,
/// then the devices it can join (those of its own prefix first, and among them those with a main
/// symbol such as a coil first). A device: the symbols it can take, its own prefix's first. Only
/// what joining would accept is listed.
pub fn choices(p: &ecad_engine::Project, pick: &Pick) -> Vec<Choice> {
    let doc = p.ledger.document();
    let none = std::collections::BTreeSet::new();
    match pick {
        Pick::Symbol(key) => {
            let s = symbols::catalogue::starter(*key);
            let next = ecad_engine::devices::draw::next_tag_preview(p, s).unwrap_or_else(|| tr!("library.search.new_tag").into());
            let mut out = vec![Choice {
                text: tr!("library.search.new_device_next", next = next.to_string()),
                symbol: s.key,
                device: None,
                next: None,
                contact: None,
            }];
            let prefix = ecad_electrical::devices::prefix_for(doc, s);
            let mut found: Vec<(u8, u8, DeviceId, String)> = ecad_electrical::devices::json::devices(doc, None)
                .into_iter()
                // Only a device that can have the symbol; any other is reached by its tag.
                .filter(|c| ecad_electrical::devices::placing::belongs(doc, *c, s))
                // A head is drawn again on a device by its tag (an additional main symbol), not offered here. The other coil of a
                // latching relay is.
                .filter(|c| !ecad_electrical::devices::placing::draws_again(doc, *c, s))
                .filter_map(|c| {
                    let labels = ecad_electrical::devices::placing::join_labels(doc, c, s, &none).ok()?;
                    let tag = ecad_electrical::devices::tags::tag_words(doc, c);
                    let own = ecad_model::naming::tag::parse(&tag).is_some_and(|(px, _)| px == prefix);
                    let main = doc
                        .representations_of(Subject::Device(c))
                        .any(|(_, r)| ecad_electrical::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Head);
                    let text = format!("{tag:<6} {:<26} {}", clip(&ecad_electrical::devices::tags::description(doc, c), 26), labels.join("/"));
                    Some((u8::from(!own), u8::from(!main), c, text))
                })
                .collect();
            found.sort_by_key(|(a, b, _, _)| (*a, *b));
            out.extend(found.into_iter().take(MAX_CHOICES - 1).map(|(_, _, c, text)| Choice {
                text,
                symbol: s.key,
                device: Some(ecad_electrical::devices::tags::tag_words(doc, c)),
                next: None,
                contact: None,
            }));
            out
        }
        Pick::Next(c) => {
            use ecad_electrical::devices::next_symbol::{Next, What, next};
            let tag = ecad_electrical::devices::tags::tag_words(doc, *c);
            match next(doc, *c) {
                Next::Symbols(v) => v
                    .iter()
                    .filter_map(|n| {
                        let What::Starter(symbol) = n.what else { return None };
                        let text = format!("{:<28} {}", crate::text::label(n.name()), n.labels.join("/"));
                        Some(Choice { text, symbol, device: Some(tag.clone()), next: Some(*c), contact: None })
                    })
                    .collect(),
                // Nothing says which symbol it has: what it can take.
                Next::Any => choices(p, &Pick::Device(tag)).into_iter().map(|x| Choice { next: Some(*c), ..x }).collect(),
                Next::None(_) => Vec::new(),
            }
        }
        Pick::Contact(c, pin) => {
            use ecad_electrical::devices::next_symbol::{NoSymbol, undrawn};
            let tag = ecad_electrical::devices::tags::tag_words(doc, *c);
            let of = undrawn(doc, *c).into_iter().find(|u| u.labels.join("/") == *pin);
            let Some(Err(NoSymbol::NoFunction(keys))) = of.map(|u| u.symbol) else { return Vec::new() };
            let choice = |symbol: ecad_electrical::symbols::StarterKey| {
                let text = format!("{:<28} {pin}", crate::text::label(symbols::catalogue::starter(symbol).name));
                Choice { text, symbol, device: Some(tag.clone()), next: Some(*c), contact: Some(pin.clone()) }
            };
            keys.into_iter().map(choice).collect()
        }
        Pick::Device(tag) => {
            let Some(c) = ecad_electrical::devices::tags::device_named(doc, tag).ok() else {
                return Vec::new();
            };
            let own = ecad_model::naming::tag::parse(tag).map(|(px, _)| px).unwrap_or_default();
            let lacks = ecad_electrical::devices::latching::lacks(doc, c);
            let mut found: Vec<(bool, u8, Choice)> = symbols::catalogue::STARTERS
                .iter()
                .filter(|s| s.is_offered())
                // A head is drawn again by placing it with the device's tag (an additional main symbol), not offered here.
                .filter(|s| !ecad_electrical::devices::placing::draws_again(doc, c, s))
                .filter_map(|s| {
                    let labels = ecad_electrical::devices::placing::join_labels(doc, c, s, &none).ok()?;
                    let text = format!("{:<28} {}", s.name, labels.join("/"));
                    let rank = u8::from(ecad_electrical::devices::prefix_for(doc, s) != own);
                    Some((lacks != Some(s.key), rank, Choice { text, symbol: s.key, device: Some(tag.clone()), next: None, contact: None }))
                })
                .collect();
            found.sort_by_key(|(other, rank, _)| (*other, *rank));
            found.into_iter().take(MAX_CHOICES).map(|(_, _, c)| c).collect()
        }
        Pick::Page(_) | Pick::Action(_) | Pick::Project(_) => Vec::new(),
    }
}

/// Which project and which of its changes a copy was read at: (project serial, change count).
pub type At = (u64, u64);

/// A copy read for `key` at a project change ([`At`]).
#[derive(Debug)]
struct Cached<K, V> {
    key: K,
    at: Option<At>,
    value: V,
}

impl<K: PartialEq, V: Clone> Cached<K, V> {
    /// The copy for `key` at `at`, read again only when the key or the project differs, or
    /// `unchanged(count the copy was read at)` is false. Returns the value and whether it was read.
    fn get(slot: &mut Option<Self>, key: K, at: Option<At>, unchanged: impl Fn(u64) -> bool, read: impl FnOnce() -> V) -> (V, bool) {
        if let Some(c) = slot.as_mut()
            && c.key == key
        {
            let keep = match (c.at, at) {
                (None, None) => true,
                (Some((sp, sn)), Some((p, n))) => sp == p && (sn == n || unchanged(sn)),
                _ => false,
            };
            if keep {
                c.at = at;
                return (c.value.clone(), false);
            }
        }
        let value = read();
        *slot = Some(Cached { key, at, value: value.clone() });
        (value, true)
    }
}

/// The search window's state.
#[derive(Debug, Default)]
pub struct SymbolSearch {
    /// The Library workspace's main view it fills, or `None` to float.
    pub host: Option<egui::Rect>,
    pub open: bool,
    pub query: String,
    /// The highlighted row (Up/Down, Enter).
    pub selected: usize,
    /// Give the field the keyboard on the next frame.
    pub focus: bool,
    /// The rows, for (query, project) as of a change count ([`Cached`]).
    cache: Option<Cached<String, (Vec<Row>, usize, Option<String>)>>,
    /// The second step's choices, for (pick, project) as of a change count.
    choice_cache: Option<Cached<Pick, Vec<Choice>>>,
    /// What the libraries offered when the rows were read ([`Shelf::serial`]).
    libraries: u64,
    /// How many times the rows and the choices were read from the project (tests).
    pub rebuilds: u64,
    /// The row picked: the window then shows its second step ([`choices`]).
    pub picked: Option<Pick>,
    /// A page or action row picked, for the shell to act on ([`Pick::Page`],
    /// [`Pick::Action`]).
    pub ran: Option<Pick>,
}

impl SymbolSearch {
    /// The libraries are as `serial` says: rows read before they changed are read again.
    pub(crate) fn libraries_at(&mut self, serial: u64) {
        if std::mem::replace(&mut self.libraries, serial) != serial {
            self.cache = None;
        }
    }

    /// Open (focusing the field) or close.
    pub fn toggle(&mut self) {
        self.open = !self.open;
        self.focus = self.open;
    }

    /// The rows for the current query (update map): read again only when the
    /// query or the project differs, or when a change since the copy touched a device, a page or
    /// the settings (`unchanged(since)` says none did). Drawing edits, wires and view switches
    /// keep the copy.
    pub fn rows_for(
        &mut self, at: Option<At>, unchanged: impl Fn(u64) -> bool, read: impl FnOnce() -> (Vec<Row>, usize, Option<String>),
    ) -> (Vec<Row>, usize, Option<String>) {
        let key = self.query.clone();
        let (v, built) = Cached::get(&mut self.cache, key, at, unchanged, read);
        self.rebuilds += u64::from(built);
        v
    }

    /// The second step's choices for the pick shown, under the same update map as
    /// [`SymbolSearch::rows_for`]; empty when nothing is picked.
    pub fn choices_for(&mut self, at: Option<At>, unchanged: impl Fn(u64) -> bool, read: impl FnOnce(&Pick) -> Vec<Choice>) -> Vec<Choice> {
        let Some(pick) = self.picked.clone() else {
            self.choice_cache = None;
            return Vec::new();
        };
        let (v, built) = Cached::get(&mut self.choice_cache, pick.clone(), at, unchanged, || read(&pick));
        self.rebuilds += u64::from(built);
        v
    }

    /// Escape in its box: the search is put away with what was typed.
    pub(crate) fn close(&mut self) {
        self.query.clear();
        self.open = false;
    }

    /// Draw the window: the search and its rows, or, once a row is picked, its second step
    /// ([`choices`]). Returns the choice clicked.
    pub fn show(&mut self, ctx: &egui::Context, rows: &(Vec<Row>, usize, Option<String>), choices: &[Choice]) -> Option<Choice> {
        if !self.open {
            return None;
        }
        let mut chosen = None;
        let mut picked = None;
        let mut back = false;
        let mut left = false;
        let mut open = self.open;
        let window = egui::Window::new(crate::text::label(TITLE))
            .id(egui::Id::unique("ecad.symbolsearch.window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_pos(egui::pos2(260.0, 120.0));
        crate::shell::hosted(window, self.host).show(ctx, |ui| {
            if let Some(p) = &self.picked {
                let what = match p {
                    Pick::Symbol(k) => {
                        tr!("library.search.place_name_as", name = crate::text::label(symbols::catalogue::starter(*k).name).to_string())
                    }
                    Pick::Device(t) => tr!("library.search.add_to_t", t = t.to_string()),
                    Pick::Next(_) | Pick::Contact(..) => {
                        tr!("library.search.add_to_t", t = choices.first().and_then(|c| c.device.clone()).unwrap_or_default())
                    }
                    Pick::Page(_) | Pick::Action(_) | Pick::Project(_) => String::new(),
                };
                ui.label(what);
                ui.push_id(CHOICES_ID, |ui| {
                    let focus = std::mem::take(&mut self.focus);
                    for (i, c) in choices.iter().enumerate() {
                        let r = ui.button(egui::RichText::new(&c.text).monospace());
                        if focus && i == 0 {
                            r.request_focus();
                        }
                        if r.clicked() {
                            chosen = Some(c.clone());
                        }
                    }
                    if choices.is_empty() {
                        ui.weak(tr!("library.search.nothing_can_be_added_to_that"));
                    }
                });
                if ui.button(tr!("library.search.back")).clicked() || crate::shell::keys::escape_pressed(ui.ctx()) {
                    back = true;
                }
                return;
            }
            // The field is named for the reader; its placeholder says the same.
            let r = SearchField::new(&mut self.query, crate::text::label(FIELD_LABEL))
                .id(egui::Id::unique(FIELD_ID))
                .placeholder(tr!("library.search.find_symbol_or_device"))
                .char_limit(symbols::project::MAX_QUERY)
                .width(FIELD_WIDTH)
                .show(ui);
            if std::mem::take(&mut self.focus) {
                r.request_focus();
            }
            if r.changed() {
                self.selected = 0;
            }
            let (list, more, nothing) = rows;
            let (down, up) = ui.input(|i| (i.key_pressed(egui::Key::ArrowDown), i.key_pressed(egui::Key::ArrowUp)));
            let keys = (down, up, crate::shell::keys::escape_pressed(ui.ctx()));
            if r.has_focus() || r.lost_focus() {
                if keys.0 && self.selected + 1 < list.len() {
                    self.selected += 1;
                }
                if keys.1 {
                    self.selected = self.selected.saturating_sub(1);
                }
                left = keys.2;
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    picked = list.get(self.selected).map(|row| row.pick.clone());
                }
            }
            ui.push_id(RESULTS_ID, |ui| {
                for (i, row) in list.iter().enumerate() {
                    let text = egui::RichText::new(&row.text).monospace();
                    if ui.selectable_label(i == self.selected, text).clicked() {
                        picked = Some(row.pick.clone());
                    }
                }
                if *more > 0 {
                    ui.weak(tr!("library.search.and_more_more", more = more.to_string()));
                }
                if let Some(n) = nothing {
                    ui.weak(n);
                }
            });
        });
        self.open = open;
        if left {
            self.close();
        }
        // A page or an action runs at once (no second step).
        if let Some(p @ (Pick::Page(_) | Pick::Action(_) | Pick::Project(_))) = picked {
            self.ran = Some(p);
            self.open = false;
            self.query.clear();
            return None;
        }
        if picked.is_some() {
            self.picked = picked;
        }
        // The Devices list opened this step itself: Back and Esc close it.
        if back && matches!(self.picked, Some(Pick::Next(_) | Pick::Contact(..))) {
            self.open = false;
        }
        if back || chosen.is_some() || !self.open {
            self.picked = None;
        }
        // A choice starts placing on the page: the window gets out of the way.
        if chosen.is_some() {
            self.open = false;
            self.query.clear();
        }
        chosen
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_electrical::symbols::StarterKey as K;

    #[test]
    fn rows_without_a_project_list_symbols() {
        let (r, more, nothing) = rows(None, &Shelf::new(ecad_engine::cables::views::Settings::none()), "");
        assert_eq!(r.len(), MAX_ROWS);
        assert_eq!(more, symbols::catalogue::STARTERS.iter().filter(|s| s.is_offered()).count() - MAX_ROWS);
        assert!(nothing.is_none());
        let (r, _, _) = rows(None, &Shelf::new(ecad_engine::cables::views::Settings::none()), "-Q");
        assert_eq!(
            r.iter().map(|x| x.pick.clone()).collect::<Vec<_>>(),
            [
                Pick::Symbol(K::Mcb1),
                Pick::Symbol(K::Rcbo2),
                Pick::Symbol(K::Mpcb3),
                Pick::Symbol(K::Mcb1n),
                Pick::Symbol(K::Mccb),
                Pick::Symbol(K::Isolator),
                Pick::Symbol(K::Isolatorfuse),
                Pick::Symbol(K::Rcd)
            ]
        );
        let (r, _, nothing) = rows(None, &Shelf::new(ecad_engine::cables::views::Settings::none()), "xyz");
        assert!(r.is_empty());
        assert_eq!(nothing.as_deref(), Some("Nothing matches \"xyz\"."));
    }
}
