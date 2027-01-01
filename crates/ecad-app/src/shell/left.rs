//! The left cards on a page (the page browser, the device browser, the symbol library and History), opened and closed from their header or the
//! card's "…" menu, and turned off and on from View ▸ Panels. They host the Project panel's tabs
//! ([`crate::pages::project_panel`]) and float over the drawing, which never moves for them; a card stays
//! open while drawing until it is closed.

use ecad_widgets::prim::{Checkbox, Segmented};
use ecad_widgets::tokens::{Icon, space, ui_type};
use eframe::egui::{self, Color32, Rect, pos2, vec2};

use crate::pages::project_panel::Tab;
use crate::shell::app::App;
use crate::shell::cards::{Card, CardDrag, CardPlaces, CardSize, Cards, Column, Drop};
use crate::shell::state::BookView;
use crate::shell::{LeftTab, Slots};
use ecad_text_macros::tr;

/// A row's glyph.
const GLYPH: f32 = 14.0;

/// The colours the moved panels draw with, from the shell's tokens.
#[derive(Debug, Clone, Copy)]
pub struct Colours {
    pub text: Color32,
    pub text_dim: Color32,
    pub text_faint: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    /// A hovered row.
    pub chrome: Color32,
    /// A bar's ground (the branch and revision bars).
    pub chrome_dark: Color32,
    /// The active row.
    pub tab_active: Color32,
    pub control_hover: Color32,
    pub warn: Color32,
    pub error: Color32,
}

/// The moved panels' colours.
pub fn colours() -> Colours {
    let s = ecad_widgets::SHELL;
    let c = ecad_widgets::color;
    Colours {
        text: c(s.text),
        text_dim: c(s.text_2),
        text_faint: c(s.text_3),
        accent: c(s.accent),
        accent_text: c(s.accent_text),
        chrome: c(s.hover),
        chrome_dark: c(s.raised),
        tab_active: c(s.active),
        control_hover: c(s.hover),
        warn: c(s.warning),
        error: c(s.error),
    }
}

impl App {
    /// Open the navigation card for `tab`.
    pub fn set_left_tab(&mut self, tab: LeftTab) {
        self.open_card(Card::of_left(tab));
    }

    /// Whether `card` is open.
    pub fn card_is_open(&self, card: Card) -> bool {
        self.shell.state.card_open.is_open(card)
    }

    /// Change which cards are on and open. Devices and History shown again are rebuilt once, then kept up to date while
    /// open.
    pub(crate) fn change_cards(&mut self, change: impl FnOnce(&mut Cards, &CardPlaces)) {
        let s = &mut self.shell.state;
        let was = s.card_open;
        change(&mut s.card_open, &s.cards);
        let shown_again = |c: Card| s.card_open.is_open(c) && !was.is_open(c);
        if shown_again(Card::Devices) {
            self.panel.devices.invalidate();
        }
        if shown_again(Card::History) {
            self.panel.history.invalidate();
        }
    }

    /// Open `card` where it sits, turning it on when it is off; with Auto-collapse on, the other unpinned cards in its
    /// column fold.
    pub fn open_card(&mut self, card: Card) {
        let w = self.shell.state.workspace;
        self.change_cards(|c, places| c.open_among(card, places, |o| o.is_in(w)));
        self.panel.armed = false;
    }

    /// Open the Device card on what a list has just picked, unless the person turned the card off.
    pub(crate) fn open_device_for_pick(&mut self) {
        if self.device_card_on() {
            self.open_card(Card::Device);
        }
    }

    /// Whether the Device card is on: what a list picks shows there only then.
    pub(crate) fn device_card_on(&self) -> bool {
        self.shell.state.card_open.is_on(Card::Device)
    }

    /// Turn `card` on, as it was left, or off (View ▸ Panels).
    pub fn set_card_on(&mut self, card: Card, on: bool) {
        self.change_cards(|c, _| c.set_on(card, on));
    }

    /// `[` and `]`: fold every card that stands on side `col`, or open again those it folded.
    pub fn toggle_side(&mut self, col: Column) {
        let w = self.shell.state.workspace;
        self.change_cards(|c, places| c.toggle_side(col, places, |o| o.is_in(w)));
    }

    /// Put `card` in the column at `side`, where its place in the order of the panels is.
    pub fn put_card(&mut self, card: Card, side: Column) {
        let cards = &mut self.shell.state.cards;
        *cards = cards.normalized();
        cards.put(card, side);
    }

    /// View ▸ Panels' list, under the button at `under` while it is open: every card the workspace has in the order of
    /// [`crate::shell::cards::PANELS`], ticked when it is on, with the side it stands at (neither for a free card). It
    /// stays open while cards are ticked and moved.
    pub(crate) fn panels_popup(&mut self, ui: &egui::Ui, under: Rect) {
        if !self.ribbon.panels {
            return;
        }
        let places = self.shell.state.cards.normalized();
        let has: Vec<Card> = Card::ALL.into_iter().filter(|c| c.is_in(self.shell.state.workspace)).collect();
        let now = self.shell.state.card_open;
        let mut set = Vec::new();
        let mut put = None;
        let mut reset = false;
        egui::Popup::new(egui::Id::unique("ecad.ribbon.panels"), ui.ctx().clone(), under, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .open_bool(&mut self.ribbon.panels)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let sides = [tr!("inspector.texts.left"), tr!("inspector.texts.right")];
                let widest = has.iter().map(|c| crate::shell::bar::text_width(ui, c.name(), ui_type::BODY)).fold(0.0, f32::max);
                let names = widest.ceil() + NAME_ROOM;
                let mut home = None;
                for card in has.iter().copied() {
                    if home.replace(card.home()).is_some_and(|h| h != card.home()) {
                        ui.separator();
                    }
                    ui.horizontal(|ui| {
                        let from = ui.cursor().left();
                        let mut on = now.is_on(card);
                        if Checkbox::new(&mut on, card.name()).show(ui).changed() {
                            set.push((card, on));
                        }
                        ui.add_space((from + names - ui.cursor().left()).max(0.0));
                        let mut side = places.column_of(card).map_or(usize::MAX, |c| c as usize);
                        let name = format!("ecad.panels.{}", card.word());
                        match Segmented::new(&mut side, &sides).name(&name).show(ui).clicked {
                            Some(0) => put = Some((card, Column::Left)),
                            Some(_) => put = Some((card, Column::Right)),
                            None => {}
                        }
                    });
                }
                ui.separator();
                let any_off = has.iter().any(|c| !now.is_on(*c));
                ui.horizontal(|ui| {
                    if ui.add_enabled(any_off, egui::Button::new(tr!("history.merge_dialog.show_all"))).clicked() {
                        set.extend(has.iter().map(|c| (*c, true)));
                    }
                    reset = ui.button(crate::text::label(RESET_LAYOUT)).on_hover_text(tr!("shell.cards.reset_layout_how")).clicked();
                });
            });
        if reset {
            self.shell.state.reset_layout();
        }
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.ribbon.panels = false;
        }
        for (card, on) in set {
            self.set_card_on(card, on);
        }
        if let Some((card, side)) = put {
            self.put_card(card, side);
        }
    }

    pub fn close_card(&mut self, card: Card) {
        self.shell.state.card_open.close(card);
    }

    /// Open `card` or close it.
    pub fn toggle_card(&mut self, card: Card) {
        if self.card_is_open(card) { self.close_card(card) } else { self.open_card(card) }
    }

    /// Pin `card` (`on`) or unpin it: a pinned card never folds when another opens.
    pub fn pin_card(&mut self, card: Card, on: bool) {
        self.shell.state.card_open.set_pinned(card, on);
    }
}

/// Beside a panel's name in View ▸ Panels: its box, and the space before Left and Right.
const NAME_ROOM: f32 = 48.0;
/// View ▸ Panels' **Reset layout**.
pub const RESET_LAYOUT: &str = "Reset layout";
/// The area `card` is drawn in.
pub(crate) fn card_area(card: Card) -> egui::Id {
    egui::Id::unique(("ecad.shell.card", card.index()))
}

/// The stable id of the inner edge of `card` at `side`, which sets the width of that side's panels; without a card, of the
/// column a view draws itself.
pub fn edge_id(side: Column, card: Option<Card>) -> egui::Id {
    egui::Id::unique(("ecad.shell.side.edge", side as usize, card.map(Card::index)))
}

/// The inner edge of the cards at each side: drag it and every card there takes that width, in every workspace; a
/// double-click gives back each workspace's own.
pub(crate) fn side_edges(t: &mut App, ui: &egui::Ui, slots: &Slots) {
    for side in [Column::Left, Column::Right] {
        let Some(edge) = slots.edges[side as usize] else { continue };
        // Each card has its piece, which lies on it whichever card is on top.
        let mut pieces: Vec<(Option<Card>, Rect)> = Vec::new();
        for c in t.shell.state.cards.column(side) {
            let card = slots.bodies[c.index()].map_or(slots.card_heads[c.index()], |b| b.union(slots.card_heads[c.index()]));
            if card.is_positive() {
                pieces.push((Some(*c), Rect::from_x_y_ranges(edge.strip.x_range(), card.y_range())));
            }
        }
        if pieces.is_empty() {
            pieces.push((None, edge.strip));
        }
        let mut set = None;
        for (card, at) in pieces {
            let id = edge_id(side, card);
            let area = egui::Area::new(id.with("area")).order(egui::Order::Middle).fixed_pos(at.min).constrain(false).movable(false);
            let shown = area.show(ui.ctx(), |ui| {
                ui.allocate_rect(at, egui::Sense::hover());
                let r = ui.interact(at, id, egui::Sense::click_and_drag());
                let label = if side == Column::Left { tr!("shell.cards.edge_left") } else { tr!("shell.cards.edge_right") };
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, label));
                if r.hovered() || r.dragged() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    let line = Rect::from_center_size(at.center(), vec2(ecad_widgets::tokens::line::EMPHASIS_PX, at.height()));
                    ui.painter().rect_filled(line, 0.0, ecad_widgets::color(ecad_widgets::SHELL.accent));
                }
                r
            });
            if let Some(c) = card {
                ui.ctx().set_sublayer(egui::LayerId::new(egui::Order::Middle, card_area(c)), shown.response.layer_id);
            }
            let r = shown.inner;
            if r.double_clicked() {
                set = Some(None);
            } else if r.dragged()
                && let Some(p) = r.interact_pointer_pos()
            {
                set = Some(Some(edge.width_at(p.x)));
            }
        }
        if let Some(width) = set {
            let state = &mut t.shell.state;
            state.side_width[side as usize] = width;
            if width.is_some() {
                // What is kept is the width shown.
                state.side_width[side as usize] = Some(crate::shell::layout::side_width(state, side, slots.title_bar.width()));
            }
            ui.ctx().request_repaint();
        }
    }
}

/// Draw the navigation cards: each header, and each open card's body under it.
pub fn show(t: &mut App, ui: &mut egui::Ui, slots: &Slots) {
    let mut toggle = None;
    for tab in LeftTab::ALL {
        let card = Card::of_left(tab);
        let body = slots.bodies[card.index()];
        let summary = summary(t, tab);
        let items = if tab == LeftTab::History {
            let (words, off) = t.panel.history.compare_words();
            let mut items = vec![(words, off)];
            // Marking a checkpoint writes the project.
            if t.project_open() && !t.header().read_only {
                items.push((crate::text::label(crate::history::panel::NAME_THIS).to_string(), None));
            }
            items
        } else {
            Vec::new()
        };
        if card_layer(t, ui, slots, SlotHead { card, name: card.name(), summary: &summary, label: None, hint: None, items }, body, |t, ui, b| {
            panel(t, ui, b, card)
        }) {
            toggle = Some(tab);
        }
    }
    if let Some(tab) = toggle {
        t.toggle_card(Card::of_left(tab));
    }
}

/// What a card's header shows: its `name`, a `summary` beside it, and its accessible name when that
/// differs from `name`.
pub(crate) struct SlotHead<'a> {
    pub card: Card,
    pub name: &'a str,
    pub summary: &'a str,
    pub label: Option<&'a str>,
    /// Said while the pointer rests on the header.
    pub hint: Option<&'a str>,
    /// The card's own items at the top of its "…" menu: words, and why it is off (`None`: on).
    pub items: Vec<(String, Option<&'a str>)>,
}

/// The resize bar's pill.
const RESIZE_PILL: egui::Vec2 = egui::vec2(28.0, 4.0);

/// Room round a floating card for its shadow.
const SHADOW_ROOM: f32 = 24.0;

/// Draw `card` in its own layer at its header in `slots` (nothing when it is not shown): the header
/// (grip, `name`, `summary`, chevron) and, while open, `body` under it, drawn by `content`. `label` is
/// the header's accessible name when it differs from `name`. The grip drags the card to a column or
/// free and double-clicks it home. Returns whether the header was clicked (to open or close it).
pub(crate) fn card_layer(
    t: &mut App, ui: &mut egui::Ui, slots: &Slots, h: SlotHead<'_>, body: Option<Rect>, content: impl FnOnce(&mut App, &mut egui::Ui, Rect),
) -> bool {
    let card = h.card;
    let head = slots.card_heads[card.index()];
    if head.width() <= 0.0 {
        return false;
    }
    let dragging = t.shell.state.card_drag.is_some_and(|d| d.card == card);
    let whole = body.map_or(head, |b| head.union(b));
    let ctx = ui.ctx().clone();
    if dragging {
        drop_hint(&ctx, slots);
    }
    let area = egui::Area::new(card_area(card))
        .order(if dragging { egui::Order::Foreground } else { egui::Order::Middle })
        .fixed_pos(whole.min)
        .constrain(false)
        .movable(false)
        .interactable(true);
    area.show(&ctx, |ui| {
        ui.set_clip_rect(whole.expand(SHADOW_ROOM));
        let size = t.shell.state.card_size[card.index()];
        let places = &t.shell.state.cards;
        // Cards move on a page only; beside a table Properties keeps its place.
        let on_page = t.shell.state.workspace.shows_page(t.shell.state.tab());
        let column = if on_page { [Column::Left, Column::Right].into_iter().find(|c| places.column(*c).contains(&card)) } else { None };
        let size = if on_page { Some(size) } else { None };
        let co = &t.shell.state.card_open;
        let now = CardNow { size, column, pinned: co.is_pinned(card), auto_collapse: co.auto_collapse };
        let (clicked, grip, pick) = float_card(ui, &h, head, body, now);
        grip_drag(t, ui, slots, card, head, &grip);
        if let Some(p) = pick {
            let cards = &mut t.shell.state.cards;
            *cards = cards.normalized();
            match p {
                MenuPick::To(col) => cards.put(card, col),
                // Free: over the middle of the page, clear of the columns.
                MenuPick::Free => {
                    let at = slots.clear().center() - vec2(head.width() / 2.0, 0.0);
                    cards.place(card, Drop::Free(at), slots.title_bar.min);
                }
                MenuPick::Home => cards.send_home(card),
                MenuPick::Close => t.close_card(card),
                MenuPick::TurnOff => t.set_card_on(card, false),
                MenuPick::Pin(on) => t.pin_card(card, on),
                MenuPick::AutoCollapse(on) => t.shell.state.card_open.auto_collapse = on,
                // History's own: Compare, Mark a checkpoint.
                // Its dialog shows with the History panel, so the card opens.
                MenuPick::Own(0) if card == Card::History => t.open_compare(),
                MenuPick::Own(1) if card == Card::History => {
                    t.set_left_tab(LeftTab::History);
                    t.panel.history.mark_checkpoint();
                }
                MenuPick::Own(item) => t.simulation_card_item(card, item),
                MenuPick::Size(s) => t.shell.state.card_size[card.index()] = s,
            }
        }
        if let Some(b) = body {
            // The body draws in a child that does not grow the card's area: a page click just beside the
            // card (in its shadow) reaches the page.
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(b));
            // A short card cuts what it has no room for at its foot, never over the card under it.
            inner.set_clip_rect(b.intersect(ui.clip_rect()));
            content(t, &mut inner, b);
            // Beside a table the card is full height: nothing to drag.
            if t.shell.state.workspace.shows_page(t.shell.state.tab()) {
                resize_bar(t, ui, card, b);
            }
        }
        clicked
    })
    .inner
}

/// The grip's drag: the card follows the pointer, drops where [`Slots::drop`] says on release, and goes
/// back where it was on Esc; a double-click sends it home.
fn grip_drag(t: &mut App, ui: &egui::Ui, slots: &Slots, card: Card, head: Rect, grip: &egui::Response) {
    let state = &mut t.shell.state;
    let pointer = grip.interact_pointer_pos().or_else(|| ui.ctx().pointer_latest_pos());
    if grip.double_clicked() {
        state.card_drag = None;
        state.cards = state.cards.normalized();
        state.cards.send_home(card);
        return;
    }
    if grip.drag_started()
        && let Some(p) = pointer
    {
        state.card_drag = Some(CardDrag { card, pointer: p, grab: p - head.min });
    }
    let mine = state.card_drag.is_some_and(|d| d.card == card);
    if mine && crate::shell::keys::escape_pressed(ui.ctx()) {
        state.card_drag = None;
        return;
    }
    if grip.dragged()
        && mine
        && let (Some(d), Some(p)) = (state.card_drag.as_mut(), pointer)
    {
        d.pointer = p;
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        ui.ctx().request_repaint();
    } else if grip.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }
    if grip.drag_stopped() && mine {
        if let Some((drop, _)) = slots.drop {
            state.cards = state.cards.normalized();
            state.cards.place(card, drop, slots.title_bar.min);
        }
        state.card_drag = None;
    }
}

/// The bar at the foot of an open card: drag to set its height, double-click to fit its content again.
fn resize_bar(t: &mut App, ui: &mut egui::Ui, card: Card, body: Rect) {
    let s = ecad_widgets::SHELL;
    let strip = Rect::from_min_max(pos2(body.left(), body.bottom() - space::M), body.max);
    let r = ui.interact(strip, egui::Id::unique(("ecad.shell.card.resize", card.index())), egui::Sense::click_and_drag());
    let label = tr!("shell.cards.resize");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let r = r.on_hover_text(tr!("shell.cards.resize_how"));
    let ink = if r.hovered() || r.dragged() { s.text_2 } else { s.line_strong };
    let pill = Rect::from_center_size(pos2(strip.center().x, strip.center().y), RESIZE_PILL);
    ui.painter().rect_filled(pill, ecad_widgets::style::corner(2.0), ecad_widgets::color(ink));
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    // Dragged: remembered; double-clicked: as its content needs again.
    let size = &mut t.shell.state.card_size[card.index()];
    if r.double_clicked() {
        *size = CardSize::Auto;
    } else if r.dragged()
        && let Some(p) = r.interact_pointer_pos()
    {
        *size = CardSize::Set((p.y - body.top()).max(crate::shell::layout::MIN_BODY));
    }
}

/// While a card is dragged: the gap it would take in a column.
fn drop_hint(ctx: &egui::Context, slots: &Slots) {
    let Some((_, Some(gap))) = slots.drop else { return };
    let s = ecad_widgets::SHELL;
    let corner = ecad_widgets::style::corner(ecad_widgets::tokens::radius::TILE);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, egui::Id::unique("ecad.shell.card.drop")));
    painter.rect(
        gap,
        corner,
        ecad_widgets::color(s.accent).gamma_multiply(ecad_widgets::tokens::fade::SOFT),
        egui::Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(s.accent)),
        egui::StrokeKind::Inside,
    );
}

/// A page number in two digits, as the bottom bar's page strip writes it (`2` → `02`; other numbers
/// as they are).
pub(crate) fn two_digits(n: &str) -> String {
    if n.len() < 2 && ecad_model::naming::words::is_digits(n) { format!("0{n}") } else { n.to_string() }
}

/// What a left panel's header says beside its name: the page shown, the devices' count, the revision.
pub fn summary(t: &App, tab: LeftTab) -> String {
    match tab {
        LeftTab::Pages => t
            .panel
            .active
            .and_then(|a| t.panel.rows().iter().find(|r| r.id == a))
            .map(|r| {
                // A report of several sheets is named by the sheet shown.
                let sheets = t.panel.sheets();
                let number = if sheets.page == Some(r.id) { sheets.numbers.get(sheets.shown).unwrap_or(&r.number) } else { &r.number };
                format!("{} {}", two_digits(number), r.title)
            })
            .unwrap_or_default(),
        // The project's devices, counted while the card is closed too.
        LeftTab::Devices => t.shell.well.devices.map(|n| n.to_string()).unwrap_or_default(),
        // How many symbols there are to place: the built-in ones and the project's own.
        LeftTab::SymbolLibrary => (<ecad_electrical::symbols::StarterKey as ecad_model::Word>::ALL.len() + t.shell.well.symbols).to_string(),
        // The revision, as the bottom bar's revision pill writes it.
        LeftTab::History => t
            .shell
            .well
            .rev
            .as_ref()
            .map(|(last, pending, dirty)| {
                let first =
                    if last.is_empty() { tr!("shell.compare.rev").to_string() } else { tr!("shell.compare.rev_last", last = last.to_string()) };
                if *dirty { format!("{first} {pending}*") } else { first }
            })
            .unwrap_or_default(),
    }
}

/// A floating panel card: its header at `head` (grip, name, summary, chevron) and, while open, its
/// `body` under it in the same card. Returns whether the header was clicked (to open or close it) and
/// the grip's response (it drags the card).
pub(crate) fn float_card(
    ui: &mut egui::Ui, h: &SlotHead<'_>, head: Rect, body: Option<Rect>, now: CardNow,
) -> (bool, egui::Response, Option<MenuPick>) {
    let (card, name, summary, open) = (h.card, h.name, h.summary, body.is_some());
    let s = ecad_widgets::SHELL;
    let whole = body.map_or(head, |b| head.union(b));
    let corner = ecad_widgets::style::corner(ecad_widgets::tokens::radius::TILE);
    ui.painter().add(ecad_widgets::style::shadow().as_shape(whole, corner));
    ui.allocate_rect(whole, egui::Sense::hover());
    ui.painter().rect(
        whole,
        corner,
        ecad_widgets::color(s.panel),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
        egui::StrokeKind::Inside,
    );
    let resp = ui.interact(head, egui::Id::unique(("ecad.shell.card.head", card.index())), egui::Sense::click());
    let spoken = h.label.unwrap_or(name).to_string();
    let beside = (!summary.is_empty()).then(|| summary.to_string());
    resp.widget_info(|| egui::WidgetInfo {
        current_text_value: beside.clone(),
        ..egui::WidgetInfo::selected(egui::Role::Button, true, open, &spoken)
    });
    // The grip: two columns of three dots at the header's left; it drags the card.
    let grip_rect = Rect::from_min_max(head.min, pos2(head.left() + space::M + space::M, head.bottom()));
    let grip = ui.interact(grip_rect, egui::Id::unique(("ecad.shell.card.grip", card.index())), egui::Sense::click_and_drag());
    let move_label = tr!("shell.cards.move", name = name.to_string());
    grip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &move_label));
    let grip = grip.on_hover_text(tr!("shell.cards.move_how"));
    let resp = if let Some(hint) = h.hint { resp.on_hover_text(hint) } else { resp };
    if resp.hovered() || grip.hovered() || grip.dragged() {
        ui.painter().rect_filled(head.shrink(1.0), corner, ecad_widgets::color(s.hover));
    }
    let y = head.center().y;
    // Quiet at rest, so the name leads; full ink while the grip is in hand.
    let dots = if grip.hovered() || grip.dragged() { s.text } else { s.line_strong };
    for (dx, dy) in [(0.0, -3.5), (0.0, 0.0), (0.0, 3.5), (3.5, -3.5), (3.5, 0.0), (3.5, 3.5)] {
        ui.painter().circle_filled(pos2(head.left() + space::M + dx, y + dy), 0.8, ecad_widgets::color(dots));
    }
    // The chevron and the "…" menu at the right end.
    let chevron = Rect::from_center_size(pos2(head.right() - space::L, y), vec2(CHEVRON, CHEVRON));
    let more = Rect::from_center_size(pos2(chevron.center().x - MORE_W, y), vec2(MORE_W, head.height() - 2.0 * space::XS));
    // The pin, left of the "…" menu.
    let pin = Rect::from_center_size(pos2(more.left() - MORE_W / 2.0, y), vec2(MORE_W, head.height() - 2.0 * space::XS));
    // The name, cut where the buttons begin.
    let mut job = egui::text::LayoutJob::simple_singleline(
        name.to_string(),
        crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY_EMPHASIS),
        ecad_widgets::color(s.text),
    );
    let from = head.left() + space::M + space::L;
    job.wrap = egui::text::TextWrapping::truncate_at_width((pin.left() - space::XS - from).max(0.0));
    let shown = ui.painter().layout_job(job);
    let x = from + shown.size().x;
    ui.painter().galley(pos2(from, y - shown.size().y / 2.0), shown, ecad_widgets::color(s.text));
    let room = pin.left() - space::S - x;
    // Cut to a letter or two it says nothing.
    let least = SUMMARY_LEAST.min(crate::shell::bar::text_width(ui, summary, ecad_widgets::tokens::ui_type::SMALL));
    if !summary.is_empty() && room >= least {
        let mut job = egui::text::LayoutJob::simple_singleline(
            summary.to_string(),
            crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL),
            ecad_widgets::color(s.text_3),
        );
        job.wrap = egui::text::TextWrapping::truncate_at_width(room);
        let g = ui.painter().layout_job(job);
        ui.painter().galley(pos2(x + space::S, y - g.size().y / 2.0), g, ecad_widgets::color(s.text_3));
    }
    ecad_widgets::icons::paint(ui.painter(), chevron, if open { Icon::ChevronUp } else { Icon::ChevronDown }, ecad_widgets::color(s.text_3));
    let pin_label = tr!("shell.cards.pin_name", name = name.to_string());
    let p = ui.interact(pin, egui::Id::unique(("ecad.shell.card.pin", card.index())), egui::Sense::click());
    p.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, now.pinned, &pin_label));
    let ink = if now.pinned {
        s.accent
    } else if p.hovered() {
        s.text
    } else {
        s.text_3
    };
    crate::shell::glyphs::pin(ui.painter(), pin.shrink(space::XS), ecad_widgets::color(ink), now.pinned);
    let p = p.on_hover_text(if now.pinned { tr!("shell.cards.pinned_how") } else { tr!("shell.cards.unpinned_how") });
    let mut pick = more_menu(ui, card, more, (name, open, now), &h.items);
    if p.clicked() {
        pick = Some(MenuPick::Pin(!now.pinned));
    }
    if open {
        ui.painter().hline(
            head.x_range().shrink(1.0),
            head.bottom() - 0.5,
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
    }
    (resp.clicked(), grip, pick)
}

/// The chevron's side, and the "…" button's width.
const CHEVRON: f32 = 10.0;
const MORE_W: f32 = 22.0;
/// The least room for the words after a card's name.
const SUMMARY_LEAST: f32 = 56.0;

/// What a card's header shows of its state: its height (none beside a table) and column, whether it is pinned,
/// and whether Auto-collapse is on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CardNow {
    pub size: Option<CardSize>,
    pub column: Option<Column>,
    pub pinned: bool,
    pub auto_collapse: bool,
}

/// A choice from a card's "…" menu (or its pin).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum MenuPick {
    To(Column),
    Free,
    Home,
    Close,
    /// Take the card off the screen.
    TurnOff,
    /// Pin the card (`true`) or unpin it.
    Pin(bool),
    /// Auto-collapse on or off (for every card).
    AutoCollapse(bool),
    /// One of the card's own items, by its place in [`SlotHead::items`].
    Own(usize),
    Size(CardSize),
}

/// Where a card turned off is turned on again, in the ribbon's own words.
pub fn turn_off_how() -> String {
    let view = crate::shell::Tab::View.label();
    tr!("shell.cards.turn_off_how", view = view.to_string(), panels = crate::text::label(crate::commands::ribbon::SIDE_PANELS).to_string())
}

/// The header's "…" button and its menu: move the card to a column or free, or put it back. The
/// keyboard's way to move a card.
fn more_menu(ui: &mut egui::Ui, card: Card, rect: Rect, now: (&str, bool, CardNow), items: &[(String, Option<&str>)]) -> Option<MenuPick> {
    let (name, open, state) = now;
    let (size, column) = (state.size, state.column);
    let s = ecad_widgets::SHELL;
    let label = tr!("shell.cards.more", name = name.to_string());
    let r = crate::shell::bar::hit_with(ui, rect, egui::Id::unique(("ecad.shell.card.more", card.index())), &label, false, false, true);
    let ink = if r.hovered() { s.text } else { s.text_3 };
    for dx in [-4.0, 0.0, 4.0] {
        ui.painter().circle_filled(rect.center() + vec2(dx, 0.0), 1.1, ecad_widgets::color(ink));
    }
    let mut pick = None;
    egui::Popup::menu(&r).show(|ui| {
        for (i, (words, off)) in items.iter().enumerate() {
            let b = ui.add_enabled(off.is_none(), egui::Button::new(words.as_str()));
            let b = match off {
                Some(why) => b.on_disabled_hover_text(*why),
                None => b,
            };
            if b.clicked() {
                pick = Some(MenuPick::Own(i));
                ui.close();
            }
        }
        if !items.is_empty() {
            ui.separator();
        }
        // `on`: a choice of several, marked when it is the one in use.
        let mut item = |ui: &mut egui::Ui, text: &str, p: MenuPick, on: Option<bool>| {
            // Moving to the column it is already in is off.
            let here = matches!(p, MenuPick::To(c) if Some(c) == column);
            let r = match on {
                Some(on) => ui.selectable_label(on, text),
                None => ui.add_enabled(!here, egui::Button::new(text)),
            };
            let r = if p == MenuPick::TurnOff { r.on_hover_text(turn_off_how()) } else { r };
            if r.clicked() {
                pick = Some(p);
                ui.close();
            }
        };
        // Pinned and Auto-collapse, on every card.
        item(ui, tr!("shell.cards.pin"), MenuPick::Pin(!state.pinned), Some(state.pinned));
        item(ui, tr!("settings.appearance.auto_collapse"), MenuPick::AutoCollapse(!state.auto_collapse), Some(state.auto_collapse));
        ui.separator();
        // Moving and the height are a page's (`size` is none beside a table).
        let Some(size) = size else {
            if open {
                item(ui, tr!("developer.debugger.close"), MenuPick::Close, None);
            }
            item(ui, tr!("shell.cards.turn_off"), MenuPick::TurnOff, None);
            return;
        };
        item(ui, tr!("shell.cards.to_left"), MenuPick::To(Column::Left), None);
        item(ui, tr!("shell.cards.to_right"), MenuPick::To(Column::Right), None);
        item(ui, tr!("shell.cards.free"), MenuPick::Free, None);
        ui.separator();
        item(ui, tr!("shell.cards.home"), MenuPick::Home, None);
        ui.separator();
        // The height: the one in use is marked.
        for (words, s) in [
            (tr!("shell.cards.height_auto"), CardSize::Auto),
            (tr!("shell.cards.height_max"), CardSize::Max),
            (tr!("shell.cards.height_min"), CardSize::Min),
        ] {
            let on = std::mem::discriminant(&size) == std::mem::discriminant(&s);
            item(ui, words, MenuPick::Size(s), Some(on));
        }
        ui.separator();
        if open {
            item(ui, tr!("developer.debugger.close"), MenuPick::Close, None);
        }
        item(ui, tr!("shell.cards.turn_off"), MenuPick::TurnOff, None);
    });
    pick
}

/// The panel at `rect`. The card's header names it, and its chevron and "…" menu close it.
fn panel(t: &mut App, ui: &mut egui::Ui, rect: Rect, card: Card) {
    let Some(tab) = card.left_tab() else { return };
    // One project panel draws every navigation card but the Symbol library: each card draws it on its own tab.
    t.panel.tab = match tab {
        LeftTab::Pages => Tab::Pages,
        LeftTab::Devices => Tab::Devices,
        LeftTab::History => Tab::History,
        LeftTab::SymbolLibrary => return crate::shell::symbol_library::show(t, ui, rect),
    };
    t.panel.thumbnails = t.shell.state.left.book_view == BookView::Thumbnails;
    let body = Rect::from_min_max(pos2(rect.left() + space::S, rect.top() + space::S), pos2(rect.right() - space::S, rect.bottom() - space::M));
    let head = t.header();
    if t.panel.tab == Tab::Devices && t.lists_shows_devices() {
        crate::shell::in_rect(ui, body, "ecad.shell.left.body", |ui| {
            ecad_widgets::prim::read_value(ui, crate::text::label(crate::shell::DEVICES_IN_LISTS))
        });
        return;
    }
    let actions = crate::shell::in_rect(ui, body, "ecad.shell.left.body", |ui| t.panel.show(ui, &head));
    t.shell.state.left.book_view = if t.panel.thumbnails { BookView::Thumbnails } else { BookView::List };
    for a in actions {
        t.panel_action(a);
    }
    // Browser, Devices and History take the room there is.
    t.shell.state.card_want[card.index()] = 0.0;
}

/// What draws a glyph of [`crate::shell::glyphs`] in a rectangle.
pub(crate) type Glyph = fn(&egui::Painter, Rect, Color32);

/// A button at `rect` drawing a [`crate::shell::glyphs`] glyph; `on` shows it set (in the accent
/// when `accent`, as the pin, else the active ground, as the Browser's view switch).
pub(crate) fn glyph_button(ui: &mut egui::Ui, rect: Rect, label: &str, on: bool, accent: bool, glyph: Glyph) -> egui::Response {
    let r = crate::shell::bar::hit(ui, rect, label, on, accent, true);
    let c = if r.hovered() && !on { ecad_widgets::color(ecad_widgets::SHELL.text) } else { crate::shell::bar::ink(on, accent, true) };
    glyph(ui.painter(), Rect::from_center_size(rect.center(), egui::Vec2::splat(GLYPH)), c);
    r
}
