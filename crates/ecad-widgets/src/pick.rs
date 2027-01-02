//! One value picked from a list that can be long: a box with a chevron whose list opens under it, with a search
//! field on top, the items in titled groups, and last a value of the person's own, typed in the same field.
//!
//! A list whose field takes a value ([`PickList::typed`]) keeps every item while a value is typed, and Enter takes the value.
//!
//! # Keys
//! The search has the keyboard while the list is open: typing narrows the list, Up and Down move along it, Enter picks,
//! Esc closes it and changes nothing.
//!
//! [`PickList`] says what is offered and draws nothing; [`PickSelect`] is the box and its list. A table's cell opens the
//! same list ([`crate::table::Editor::Pick`]), and an entry that is typed in can have it under its chevron
//! ([`drop_under`]). A list of colours ([`PickList::mix`]) is drawn as [`crate::colour`] says.

use ecad_model::palette::wire::WireColors;
use egui::{Id, Key, Modifiers, PopupCloseBehavior, Rect, Response, ScrollArea, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::colour::Mix;
use crate::control::ValueBox;
use crate::prim::{Field, FieldKind, accessible, author_id};
use crate::style::corner;
use crate::tokens::{line, radius, size, space, ui_type};
use crate::{color, fonts};

/// The narrowest the list is drawn, and the most of it seen at once.
const WIDTH: f32 = 260.0;
const HEIGHT: f32 = 340.0;
/// The most characters typed in the search.
const MAX_QUERY: usize = 64;

/// One value offered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickItem {
    /// The title of its group; items of one group follow each other. Empty: no title.
    pub group: String,
    /// What the person reads.
    pub text: String,
    /// What it is picked as.
    pub value: String,
    /// The colours it is marked with.
    pub swatch: Option<WireColors>,
    /// Why it cannot be picked: it is grey then, and says so under the pointer.
    pub off: Option<String>,
}

/// The last row of a list: a value of the person's own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    /// What the row says (`Custom`).
    pub label: String,
    /// What the field asks for once it is picked with nothing typed (`Its name`).
    pub ask: String,
}

/// What a list offers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickList {
    pub items: Vec<PickItem>,
    /// Whether it ends in a value of the person's own.
    pub own: Option<Own>,
    /// What the search says while it is empty (`Find a type`).
    pub find: String,
    /// The field takes a value rather than a search: typing narrows nothing and Enter takes what is typed as the person's
    /// own. It holds the value the cell has now, which the item of that value is ticked for.
    pub typed: Option<String>,
    /// It offers the colour of a wire or a core: its items are tiles, and a mix is made of these.
    pub mix: Option<Mix>,
}

impl PickList {
    /// The items a search keeps, by their place: those whose text holds every word of it, or whose group does.
    pub fn kept(&self, query: &str) -> Vec<usize> {
        let q = query.to_lowercase();
        let holds = |i: &PickItem| {
            let of = format!("{} {}", i.group, i.text).to_lowercase();
            q.split_whitespace().all(|w| of.contains(w))
        };
        self.items.iter().enumerate().filter(|(_, i)| holds(i)).map(|(n, _)| n).collect()
    }
}

/// What was picked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// An item's value.
    Item(String),
    /// A value of the person's own, as typed.
    Own(String),
}

/// The list's own state while it is open.
#[derive(Clone, Debug, Default)]
struct Open {
    query: String,
    /// The row the keys are on, among those shown.
    at: Option<usize>,
    /// The field takes the name of a value of the person's own.
    naming: bool,
    started: bool,
    /// The mix made so far, by the places of its colours in [`Mix::bases`].
    mix: Vec<usize>,
    /// The mix was changed, so Enter takes it.
    mixed: bool,
}

/// What showing a list did.
#[derive(Debug)]
pub struct PickResponse {
    /// The box.
    pub response: Response,
    pub picked: Option<Picked>,
    /// The list is open.
    pub open: bool,
}

/// A box showing the value with a chevron; a click opens its [`PickList`].
#[derive(Debug)]
pub struct PickSelect<'a> {
    list: &'a PickList,
    current: &'a str,
    shown: &'a str,
    name: &'a str,
    author: Option<&'a str>,
    hint: &'a str,
    swatch: Option<WireColors>,
    width: Option<f32>,
    open: bool,
    query: String,
}

impl<'a> PickSelect<'a> {
    /// A box over `list` showing `shown`; the item whose value is `current` is ticked. `name` is its accessible name.
    pub fn new(list: &'a PickList, current: &'a str, shown: &'a str, name: &'a str) -> Self {
        Self { list, current, shown, name, author: None, hint: "", swatch: None, width: None, open: false, query: String::new() }
    }
    /// Its stable id for tests and the control channel; the search's is it with `.find`, a row's it with its value.
    pub fn author_id(mut self, id: &'a str) -> Self {
        self.author = Some(id);
        self
    }
    /// Where the value comes from, at the right of the box.
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = hint;
        self
    }
    pub fn swatch(mut self, swatch: Option<WireColors>) -> Self {
        self.swatch = swatch;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    /// Open the list now, without a click.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// What the field holds as [`PickSelect::open`] opens the list: the keys typed that opened it.
    pub fn query(mut self, query: String) -> Self {
        self.query = query;
        self
    }

    pub fn show(self, ui: &mut Ui) -> PickResponse {
        let mut b = ValueBox::new(self.shown, self.name)
            .decor(crate::control::Decor { hint: self.hint, swatch: self.swatch, ..crate::control::Decor::default() })
            .chevron(true);
        if let Some(a) = self.author {
            b = b.author_id(a);
        }
        if let Some(w) = self.width {
            b = b.width(w);
        }
        let response = b.show(ui);
        if self.open {
            let id = egui::Popup::default_response_id(&response);
            egui::Popup::open_id(ui.ctx(), id);
            ui.data_mut(|d| d.insert_temp(id, Open { query: self.query.clone(), ..Open::default() }));
        }
        let under = Under { list: self.list, current: self.current, author: self.author.unwrap_or(self.name) };
        let (picked, open) = under.show(ui, &response);
        PickResponse { response, picked, open }
    }
}

/// The list of `list` under `response`, opened and closed by a click on it: the chevron of an entry that is typed in.
/// `current` is the value held, `author` the stable id its rows' begin with. What was picked.
pub fn drop_under(ui: &Ui, response: &Response, list: &PickList, current: &str, author: &str) -> Option<Picked> {
    Under { list, current, author }.show(ui, response).0
}

/// A list as it opens under a box.
struct Under<'a> {
    list: &'a PickList,
    current: &'a str,
    author: &'a str,
}

impl Under<'_> {
    /// What was picked, and whether the list is open.
    fn show(&self, ui: &Ui, response: &Response) -> (Option<Picked>, bool) {
        let id = egui::Popup::default_response_id(response);
        let width = if self.list.mix.is_some() { crate::colour::WIDTH } else { response.rect.width().max(WIDTH) };
        let shown = egui::Popup::menu(response)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.set_width(width);
                match &self.list.mix {
                    Some(mix) => self.colours(ui, id, mix),
                    None => self.rows(ui, id),
                }
            })
            .and_then(|r| r.inner);
        let closing = shown.is_some();
        if closing {
            egui::Popup::close_id(ui.ctx(), id);
        }
        let open = egui::Popup::is_id_open(ui.ctx(), id);
        if !open {
            ui.data_mut(|d| d.remove::<Open>(id));
        }
        (shown.flatten(), open)
    }

    /// The field at the top, which has the keyboard once the list opens. `label` is what it asks for.
    fn field(&self, ui: &mut Ui, id: Id, st: &mut Open, label: &str) -> Response {
        let field = Id::unique((id, "find"));
        let r = Field::new(&mut st.query, FieldKind::Search, label)
            .placeholder(label)
            .id(field)
            .char_limit(MAX_QUERY)
            .width(ui.available_width())
            .show(ui);
        author_id(&r, &format!("{}.find", self.author));
        if !st.started {
            st.started = true;
            r.request_focus();
            // After what opened the list, not where the cursor was when it was last open.
            let end = egui::text::CCursor::new(st.query.chars().count());
            let mut text = egui::text_edit::TextEditState::load(ui.ctx(), field).unwrap_or_default();
            text.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
            text.store(ui.ctx(), field);
        }
        r
    }

    /// The colours: the field for a code, the tiles and the mix. `Some`: the picker is done with, with what was picked, if
    /// anything.
    fn colours(&self, ui: &mut Ui, id: Id, mix: &Mix) -> Option<Option<Picked>> {
        let mut st: Open = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        if crate::keys::take_escape(ui.ctx()) {
            return Some(None);
        }
        let (up, down, enter) = ui.input_mut(|i| {
            (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Enter))
        });
        let opened = !st.started;
        // The value held, in the words the tiles have: a cell can say more than its value.
        let held = self.list.typed.as_deref().unwrap_or(self.current);
        let held = mix.read(held).map_or_else(|| held.to_string(), |v| mix.value(&v));
        if opened {
            st.mix = mix.read(&held).unwrap_or_default();
        }
        let r = self.field(ui, id, &mut st, &self.list.find);
        if r.changed() || (opened && !st.query.is_empty()) {
            st.at = None;
            st.mixed = false;
            // What is typed shows as the mix it makes.
            if let Some(read) = mix.read(st.query.trim()) {
                st.mix = read;
            }
        }
        let items: Vec<(usize, &PickItem)> = self.list.items.iter().enumerate().collect();
        let count = items.len();
        let moved = (up || down) && count > 0;
        if moved {
            let start = items.iter().position(|(_, i)| i.value == held);
            st.at = Some(match st.at.or(start) {
                Some(at) if down => (at + 1) % count,
                Some(at) => (at + count - 1) % count,
                None => 0,
            });
        }
        ui.add_space(space::XS);
        let keys = (st.at, moved);
        let clicked = ScrollArea::vertical().max_height(HEIGHT).show(ui, |ui| crate::colour::tiles(ui, self.author, &items, keys, &held)).inner;
        let was = st.mix.clone();
        let taken = crate::colour::mixer(ui, self.author, mix, &mut st.mix);
        if st.mix != was {
            (st.mixed, st.at) = (true, None);
            st.query.clear();
        }
        // A mix that is one of the tiles is that tile.
        let item = |value: &str| self.list.items.iter().find(|i| i.value == value).map(|i| Picked::Item(i.value.clone()));
        let of = |v: String| item(&v).unwrap_or(Picked::Own(v));
        let typed = st.query.trim();
        let out = if let Some(i) = clicked.or(st.at.filter(|_| enter)) {
            Some(self.list.items.get(i).map(|i| Picked::Item(i.value.clone())))
        } else if taken || (enter && st.mixed) {
            Some(Some(of(mix.value(&st.mix))))
        } else if enter && !typed.is_empty() {
            Some(Some(mix.read(typed).map_or_else(|| Picked::Own(typed.to_string()), |v| of(mix.value(&v)))))
        } else {
            enter.then_some(None)
        };
        if out.is_none() {
            ui.data_mut(|d| d.insert_temp(id, st));
        }
        out
    }

    /// The search and the rows. `Some`: the list is done with, with what was picked, if anything.
    fn rows(&self, ui: &mut Ui, id: Id) -> Option<Option<Picked>> {
        let mut st: Open = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        let author = self.author;
        // The keys, before the field reads them.
        if crate::keys::take_escape(ui.ctx()) {
            return Some(None);
        }
        let (up, down, enter) = ui.input_mut(|i| {
            (i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::Enter))
        });
        let ask = self.list.own.as_ref().map(|o| o.ask.as_str()).filter(|_| st.naming);
        let label = ask.unwrap_or(&self.list.find);
        // The row is brought into view as the list opens and as the keys or the words typed move it; from there it scrolls as the person scrolls it.
        let mut moved = !st.started;
        let r = self.field(ui, id, &mut st, label);
        if r.changed() {
            st.at = None;
            moved = true;
        }
        let kept = match &self.list.typed {
            _ if st.naming => Vec::new(),
            Some(_) => (0..self.list.items.len()).collect(),
            None => self.list.kept(&st.query),
        };
        // The rows the keys move along: the items kept, then the person's own value.
        let own = self.list.own.as_ref();
        let count = kept.len() + usize::from(own.is_some());
        let ticked = kept.iter().position(|i| self.list.items.get(*i).is_some_and(|x| x.value == self.current));
        let start = if st.query.trim().is_empty() {
            ticked.unwrap_or(0)
        } else if self.list.typed.is_some() {
            kept.len()
        } else {
            0
        };
        let mut at = st.at.unwrap_or(start).min(count.saturating_sub(1));
        if (up || down) && count > 0 {
            at = if down { (at + 1) % count } else { (at + count - 1) % count };
            st.at = Some(at);
            moved = true;
        }
        let mut chosen = enter.then_some(at);
        ui.add_space(space::XS);
        ScrollArea::vertical().max_height(HEIGHT).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut group = "";
            for (row, i) in kept.iter().enumerate() {
                let Some(item) = self.list.items.get(*i) else { continue };
                if item.group != group {
                    group = &item.group;
                    ui.add_space(space::S);
                    crate::prim::caption(ui, group);
                }
                let ticked = item.value == self.current;
                let r = self.row(ui, (&item.text, item.off.as_deref()), item.swatch, row == at, ticked);
                author_id(&r, &format!("{author}.{}", item.value));
                if row == at && moved {
                    r.scroll_to_me(None);
                }
                if r.clicked() {
                    chosen = Some(row);
                }
            }
        });
        // Always in sight, under the rows that scroll.
        if let Some(own) = own {
            let typed = st.query.trim();
            let words = if typed.is_empty() { format!("{}\u{2026}", own.label) } else { format!("{}: {typed}", own.label) };
            ui.separator();
            let row = kept.len();
            let is_own = self.list.items.iter().all(|i| i.value != self.current) && !self.current.is_empty();
            let r = self.row(ui, (&words, None), None, row == at, is_own);
            author_id(&r, &format!("{author}.own"));
            if r.clicked() {
                chosen = Some(row);
            }
        }
        let out = match chosen.map(|c| kept.get(c).and_then(|i| self.list.items.get(*i))) {
            Some(Some(item)) if item.off.is_some() => None,
            Some(Some(item)) => Some(Some(Picked::Item(item.value.clone()))),
            Some(None) if own.is_some() && !st.query.trim().is_empty() => Some(Some(Picked::Own(st.query.trim().to_string()))),
            Some(None) if own.is_some() => {
                // Nothing typed yet: the field asks for it.
                st.naming = true;
                r.request_focus();
                None
            }
            _ => None,
        };
        if out.is_none() {
            ui.data_mut(|d| d.insert_temp(id, st));
        }
        out
    }

    /// One row: its colour, its words and a tick on the current one.
    fn row(&self, ui: &mut Ui, (words, off): (&str, Option<&str>), swatch: Option<WireColors>, at: bool, ticked: bool) -> Response {
        let s = crate::SHELL;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL_SMALL + space::XS), Sense::click());
        accessible(&r, || WidgetInfo::selected(egui::accesskit::Role::ListBoxOption, off.is_none(), ticked, words), None);
        let r = if let Some(why) = off { r.on_hover_text(why) } else { r };
        let ink = if off.is_some() { s.text_3 } else { s.text };
        if !ui.is_rect_visible(rect) {
            return r;
        }
        let p = ui.painter();
        if at {
            crate::prim::picked(p, rect, radius::FIELD);
        } else if r.hovered() {
            p.rect_filled(rect, corner(radius::FIELD), color(s.hover));
        }
        if let Some(of) = swatch {
            let bar = Rect::from_min_size(pos2(rect.left() + space::S, rect.top() + space::XS), vec2(space::XS, rect.height() - 2.0 * space::XS));
            let part = bar.height() / of.list().count() as f32;
            for (i, c) in of.list().enumerate() {
                p.rect_filled(Rect::from_min_size(pos2(bar.left(), bar.top() + part * i as f32), vec2(bar.width(), part)), corner(1.0), color(c));
            }
        }
        let g = p.layout_no_wrap(words.to_string(), fonts::font(ui.ctx(), ui_type::BODY), color(ink));
        p.with_clip_rect(rect).galley(pos2(rect.left() + space::XL, rect.center().y - g.size().y / 2.0), g, color(ink));
        if ticked {
            let c = pos2(rect.right() - space::L, rect.center().y);
            let ink = Stroke::new(line::FOCUS_RING_PX, color(s.accent_text));
            p.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x - 1.0, c.y + 3.0)], ink);
            p.line_segment([pos2(c.x - 1.0, c.y + 3.0), pos2(c.x + 4.0, c.y - 4.0)], ink);
        }
        r
    }
}
