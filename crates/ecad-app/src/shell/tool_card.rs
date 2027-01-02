//! The tool card: the one card for what a running tool asks. Its head has the tool's name, a "…" menu and a close
//! cross; under it stand the lines the tool gives it, and at the foot Enter and Cancel where an answer is confirmed.
//!
//! - **Where it stands** is the person's choice, from its menu or by dragging its head: top left beside the left panels
//!   (the start), top middle, top right beside the right panels, or floating. It is kept with the
//!   [`crate::shell::ShellState`], the same for every tool, and worked out again each frame, so the card follows the
//!   panels as they open, close or change width ([`place`]).
//! - **How large it is** is kept for each tool: a drag of its corner makes it larger than its lines need, a double-click
//!   fits it to them again. It never leaves the window; lines that do not fit scroll.
//! - **The keyboard stays with the page.** The card never takes it by itself: a click into one of its fields does. In a
//!   field Escape ends the tool, as it does on the page, and Enter answers with what was typed.
//!
//! A tool with lines of its own gives them in [`App::tool_card_frame`]; every other tool gets them from what it asks
//! ([`App::asked`]): the question, its options, and a field for an answer that is typed.

use std::collections::BTreeMap;

use ecad_canvas::{Input, Prompt};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim;
use ecad_widgets::tokens::{Icon, line, size, space, ui_type};
use eframe::egui::{self, Pos2, Rect, Vec2, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::layout::{HEAD_H, Slots};
use crate::shell::placing::Step;
use crate::shell::view_shown::Drawing;

/// The area the card is drawn in.
pub const AREA: &str = "ecad.shell.tool_card";
/// Accessible labels.
pub const PLACE: &str = "Where the card stands";
pub const LARGER: &str = "Make the card larger";
pub const ANSWER: &str = "Answer";
pub const ENTER: &str = "Enter";
pub const CANCEL: &str = "Cancel";
/// The card's width as a tool starts with it: one with settings, and one with a question.
pub(crate) const WIDE: f32 = 416.0;
const NARROW: f32 = 320.0;
/// The widest a list of options is.
const LIST_W: f32 = 288.0;
/// The least body of a card made larger, and the corner that is dragged.
const LEAST_BODY: f32 = 48.0;
const CORNER: f32 = 14.0;
/// The foot with Enter and Cancel, and a button of the head.
const FOOT: f32 = 44.0;
const HEAD_BUTTON: f32 = 22.0;
const CROSS: f32 = 12.0;

/// Where the card stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    #[default]
    TopLeft,
    TopMiddle,
    TopRight,
    Floating,
}

impl Spot {
    pub const ALL: [Spot; 4] = [Spot::TopLeft, Spot::TopMiddle, Spot::TopRight, Spot::Floating];

    /// Its words in the card's menu.
    pub fn label(self) -> &'static str {
        match self {
            Spot::TopLeft => tr!("panels.views.top_left"),
            Spot::TopMiddle => tr!("shell.tool_card.top_middle"),
            Spot::TopRight => tr!("panels.views.top_right"),
            Spot::Floating => tr!("shell.tool_card.floating"),
        }
    }
}

/// What is kept of the card for each person.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub spot: Spot,
    /// A floating card's top left, from the window's.
    pub at: [f32; 2],
    /// The width and the height of the lines of a card that was made larger, by tool.
    pub sizes: BTreeMap<String, [f32; 2]>,
}

/// The card this frame.
#[derive(Debug, Clone, Default)]
pub struct Now {
    /// Where it is; `None` while no tool asks anything.
    pub rect: Option<Rect>,
    /// It says the tool's question, so the intent line does not.
    pub(crate) says_question: bool,
    /// A field of the card has the keyboard.
    field: bool,
    /// From the head to the pointer that drags it.
    grab: Option<Vec2>,
}

/// The part of the window a card may stand in: beside the panels at both sides, clear of the ribbon and the bottom bar.
/// A floating one may cover the panels. Panels that leave no room for it are covered as well.
pub(crate) fn room(slots: &Slots, page: Rect, spot: Spot) -> Rect {
    let clear = slots.clear_of_ribbon(page);
    let under = if slots.status.bottom() < page.center().y { 0.0 } else { size::FLOAT_INSET };
    let all = Rect::from_min_max(
        pos2(page.left() + size::FLOAT_INSET, clear.top() + under),
        pos2(page.right() - size::FLOAT_INSET, clear.bottom().min(page.bottom() - size::FLOAT_INSET)),
    );
    let beside = Rect::from_min_max(pos2(clear.left().max(all.left()), all.top()), pos2(clear.right().min(all.right()), all.bottom()));
    if spot == Spot::Floating || beside.width() < NARROW { all } else { beside }
}

/// Where a card of `size` stands in `room`; a floating one at `at`, kept inside it.
pub(crate) fn place(room: Rect, spot: Spot, at: Pos2, size: Vec2) -> Pos2 {
    let x = match spot {
        Spot::TopLeft => room.left(),
        Spot::TopMiddle => room.center().x - size.x / 2.0,
        Spot::TopRight => room.right() - size.x,
        Spot::Floating => at.x,
    };
    let y = if spot == Spot::Floating { at.y } else { room.top() };
    let most = room.max - size;
    pos2(x.min(most.x).max(room.left()).round(), y.min(most.y).max(room.top()).round())
}

/// The room kept between the intent line and the pointer: what a tool holds there stays in sight.
const POINTER_ROOM: f32 = 48.0;

/// Where the intent line, `size` large, stands on `page` with the card at `card`, clear of the pointer at `pointer`: at the
/// top in the middle, or beside the card where that is taken, on the side with more room, or at the foot of the page when
/// neither side has enough. Where the pointer is, the next of these is taken: the foot, under the card, the top.
/// A card as tall as the page leaves no place clear of it: the line stands on its foot.
pub(crate) fn line_place(page: Rect, card: Option<Rect>, size: Vec2, pointer: Option<Pos2>) -> Pos2 {
    let x = (page.center().x - size.x / 2.0).max(page.left());
    let (top, foot) = (pos2(x, page.top() + space::L), pos2(x, (page.bottom() - size.y).max(page.top())));
    let on_card = |at: Pos2| card.is_some_and(|c| c.expand(space::M).intersects(Rect::from_min_size(at, size)));
    let beside = card.filter(|_| on_card(top)).and_then(|card| {
        let (left, right) = (card.left() - page.left(), page.right() - card.right());
        let needs = size.x + space::XL;
        let x = if right >= needs && right >= left { Some(card.right() + space::XL) } else { (left >= needs).then(|| card.left() - needs) };
        x.map(|x| pos2(x, top.y))
    });
    let under = card.map(|c| pos2(x, c.bottom() + space::M + 1.0)).filter(|at| at.y <= foot.y);
    let places = [beside.or(Some(top)), Some(foot), under, Some(top)];
    let clear = |at: &Pos2| pointer.is_none_or(|p| !Rect::from_min_size(*at, size).expand(POINTER_ROOM).contains(p));
    let mut free = places.into_iter().flatten().filter(|at| !on_card(*at));
    let first = free.clone().next();
    free.find(clear).or(first).unwrap_or(foot)
}

/// A card for one tool: what its head says and how it starts.
pub(crate) struct ToolCard<'a> {
    /// The tool, by its command: its size is kept under it.
    pub tool: &'a str,
    pub icon: Icon,
    pub title: &'a str,
    /// Its accessible name.
    pub name: &'a str,
    pub width: f32,
    /// Enter and Cancel at the foot.
    pub confirm: bool,
}

/// What was pressed on the card itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pressed {
    Enter,
    Cancel,
}

impl App {
    /// The card of the running tool, when it asks something.
    pub(crate) fn tool_card_frame(&mut self, ui: &mut egui::Ui) {
        self.shell.tools.card.says_question = false;
        let placing = self.placing_state(ui.ctx()) != Step::Idle;
        self.builder_state();
        self.follow_wire_set();
        self.follow_terminal();
        self.follow_box();
        let session = self.canvas_shown().map(|c| &c.session);
        let prompt = session.and_then(|s| s.current_prompt());
        let tool = session.and_then(|s| s.running.as_ref()).map(|r| r.id.to_lowercase());
        let on_page = self.drawing_rect().is_some();
        let (Some(tool), Some(prompt), true) = (tool, prompt, on_page) else {
            self.no_tool_card(ui, on_page && self.drawing_shown() == Some(Drawing::Page));
            return;
        };
        // The tools with lines of their own are a page's.
        let paged = self.drawing_shown() == Some(Drawing::Page);
        let (connector, wires, cable) = (paged && self.builder_shown(), paged && self.wire_set_running(), paged && self.slash_running());
        let (terminal, plc, boxed) = (paged && self.terminal_running(), paged && self.plc_running(), paged && self.box_asks());
        let reference = paged && self.reference_running();
        let single_line = paged && self.single_line_running();
        let cable_drawn = paged && self.cable_asks();
        // While Wire asks for a typed answer, the card shows that question.
        let wire = paged && self.wire_running() && prompt.accept.point;
        let own = wire || connector || wires || cable || terminal || plc || boxed || reference || single_line;
        // The symbol, and what is given with it, are chosen in the panels beside the page.
        let in_panels = paged && placing && prompt.accept.point;
        if in_panels || (!own && !self.asks(&prompt)) {
            self.no_tool_card(ui, paged);
            return;
        }
        let waiting = self.waiting_conflicts();
        let (icon, title) = self.tool_name(&tool);
        let name = if connector { crate::text::label(crate::shell::connector::BUILDER) } else { title.as_str() };
        let confirm = (!prompt.accept.point && !connector) || self.reference_on_selected();
        let width = if own { WIDE } else { NARROW };
        let card = ToolCard { tool: &tool, icon, title: &title, name, width, confirm };
        let pressed = self.tool_card(ui, &card, |t, ui| {
            if connector {
                if !t.builder(ui) {
                    t.asked(ui, &prompt, &[], false);
                }
            } else if wires {
                t.wire_set_lines(ui);
                t.asked(ui, &prompt, &[ecad_engine::wires::multi::TURN], true);
            } else if wire {
                t.wire_lines(ui);
                t.asked(ui, &prompt, crate::shell::wire_card::OWN, true);
            } else if plc {
                // Its lines have everything the tool asks.
                t.plc_lines(ui);
            } else if terminal {
                // Its lines answer everything the prompt asks.
                t.terminal_lines(ui);
            } else if boxed {
                // What is typed over the page still answers the prompt.
                t.box_lines(ui);
            } else if reference {
                t.reference_lines(ui, &prompt);
            } else if single_line {
                t.single_line_lines(ui, &tool, &prompt);
            } else if cable_drawn {
                // What is typed over the page is its name.
                t.cable_lines(ui);
            } else if cable {
                t.cable_line(ui);
                t.asked(ui, &prompt, &[ecad_engine::cables::CABLE], true);
            } else {
                t.asked(ui, &prompt, &[], true);
            }
            if let Some(waiting) = &waiting {
                t.conflict_lines(ui, waiting);
            }
        });
        match pressed {
            Some(Pressed::Enter) => self.enter_answer(),
            Some(Pressed::Cancel) => self.end_tool(),
            None => {}
        }
    }

    /// No tool has the card: it asks about the devices that have another location or function, if any wait for an answer.
    fn no_tool_card(&mut self, ui: &mut egui::Ui, on_page: bool) {
        match self.waiting_conflicts().filter(|_| on_page) {
            Some(waiting) => self.conflict_card(ui, &waiting),
            None => self.shell.tools.card = Now::default(),
        }
    }

    /// Whether `prompt` asks more than a click: an option to take, or an answer to type.
    fn asks(&self, prompt: &Prompt) -> bool {
        !prompt.keywords.is_empty() || !prompt.choices.is_empty() || self.is_typed(prompt)
    }

    /// Whether the answer to `prompt` is typed. Words typed on the page itself have their place there.
    fn is_typed(&self, prompt: &Prompt) -> bool {
        self.canvas_shown().is_some_and(|c| c.canvas.words.is_none()) && (prompt.accept.text || (prompt.accept.number && !prompt.accept.point))
    }

    /// Enter: what was typed is the answer, or Enter itself, as on the page.
    fn enter_answer(&mut self) {
        self.by_hand(|t| t.canvas_shown_mut().map(|c| c.enter()));
        self.command.focus_drawing = true;
        self.after_logic();
    }

    /// The tool ends, whatever it has taken so far.
    pub(crate) fn end_tool(&mut self) {
        if let Some(c) = self.canvas_shown_mut() {
            c.end_command();
        }
        self.command.focus_drawing = true;
        self.after_logic();
    }

    /// The lines of what `prompt` asks: the question where no click answers it, its options but those of `own` lines, and
    /// a field where `typed` and the answer can be typed.
    pub(crate) fn asked(&mut self, ui: &mut egui::Ui, prompt: &Prompt, own: &[&str], typed: bool) {
        if typed && !prompt.accept.point {
            self.shell.tools.card.says_question = true;
            prim::body(ui, &question(crate::text::label(prompt.message.trim().trim_end_matches(':'))), false);
        }
        if let Some(answer) = options(ui, prompt, own) {
            self.take_option(answer);
        }
        if typed && self.is_typed(prompt) {
            let mut text = self.canvas_shown().map(|c| c.cmd.buffer.clone()).unwrap_or_default();
            let name = crate::text::label(ANSWER);
            let entry = TextEntry::new(&mut text, name).author_id("ecad.tool_card.answer").width(ui.available_width());
            let r = entry.placeholder(prompt.default.as_deref().map(crate::text::label).unwrap_or_default()).show(ui);
            if r.changed()
                && let Some(c) = self.canvas_shown_mut()
            {
                c.cmd.buffer = text;
            }
            if r.lost_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                self.enter_answer();
            }
        }
    }

    /// Give the tool an option of its prompt.
    pub(crate) fn take_option(&mut self, answer: Input) {
        if let (Input::Keyword(k), Some(p)) = (&answer, self.canvas_shown().and_then(|c| c.session.current_prompt())) {
            self.shell.tools.builder.sent = Some((p.message.trim().to_string(), k.clone()));
        }
        let _ = self.canvas_shown_mut().map(|c| c.session.input(answer));
        self.after_logic();
    }

    /// The running tool's icon and name.
    fn tool_name(&self, tool: &str) -> (Icon, String) {
        if tool == "place" {
            return (Icon::Pin, tr!("commands.actions.device").to_string());
        }
        self.intent_title()
    }

    /// Draw `card` with its `lines` where the person has it. What was pressed on it: Enter, or what ends the tool.
    pub(crate) fn tool_card(&mut self, ui: &mut egui::Ui, card: &ToolCard<'_>, lines: impl FnOnce(&mut App, &mut egui::Ui)) -> Option<Pressed> {
        let (page, slots) = (self.shell.page_rect?, self.shell.slots?);
        let ctx = ui.ctx().clone();
        let kept = self.shell.state.tool_card.clone();
        let room = room(&slots, page, kept.spot);
        let given = kept.sizes.get(card.tool).copied().filter(|s| s.iter().all(|v| v.is_finite()));
        let width = given.map_or(card.width, |s| s[0].max(card.width)).min(room.width()) - 2.0 * line::HAIRLINE_PX;
        let around = HEAD_H + 2.0 * (space::L + line::HAIRLINE_PX) + if card.confirm { FOOT } else { 0.0 };
        let most = (room.height() - around).max(LEAST_BODY);
        let height = given.map(|s| s[1].clamp(LEAST_BODY, most));
        let origin = slots.title_bar.min;
        let id = egui::Id::unique(AREA);
        let tall = ctx.memory(|m| m.area_rect(id)).map_or(0.0, |r| r.height());
        let at = place(room, kept.spot, origin + Vec2::from(kept.at), vec2(width + 2.0 * line::HAIRLINE_PX, tall));
        let mut pressed = None;
        let area = egui::Area::new(id).order(egui::Order::Foreground).fixed_pos(at).constrain(false).movable(false).show(&ctx, |ui| {
            crate::shell::placing::popover_frame().inner_margin(0.0).show(ui, |ui| {
                // An area offers what it took last; the card may take all its room.
                ui.set_max_height(room.height());
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = 0.0;
                if self.card_head(ui, card, at, room) {
                    pressed = Some(Pressed::Cancel);
                }
                let inner = width - 2.0 * space::L;
                // The scroll bar stands in the margin, beside the lines.
                let margin = egui::Margin { right: 0, ..egui::Margin::same(space::L as i8) };
                egui::Frame::new().inner_margin(margin).show(ui, |ui| {
                    ui.set_width(inner + space::L);
                    let scroll = egui::ScrollArea::vertical().id_salt(("ecad.tool_card.lines", card.tool)).max_height(most);
                    scroll.auto_shrink([false, true]).show(ui, |ui| {
                        ui.set_width(inner);
                        ui.spacing_mut().item_spacing.y = space::S;
                        if let Some(h) = height {
                            ui.set_min_height(h);
                        }
                        lines(self, ui);
                    });
                });
                if card.confirm
                    && let Some(p) = foot(ui, width)
                {
                    pressed = Some(p);
                }
            });
        });
        let rect = area.response.rect;
        self.card_corner(&ctx, card, rect, room, around);
        self.shell.tools.card.rect = Some(rect);
        // Escape in a field ends the tool, as on the page: the field has given the keyboard up by the time it is read.
        let field = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).is_some_and(|r| r.layer_id == area.response.layer_id);
        let was = std::mem::replace(&mut self.shell.tools.card.field, field);
        if was && crate::shell::keys::escape_pressed(&ctx) {
            crate::shell::keys::take_escape(&ctx);
            pressed = Some(Pressed::Cancel);
        }
        pressed
    }

    /// The card's head: a drag moves the card, the menu says where it stands. Whether the cross was pressed.
    fn card_head(&mut self, ui: &mut egui::Ui, card: &ToolCard<'_>, at: Pos2, room: Rect) -> bool {
        let s = ecad_widgets::SHELL;
        let (head, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEAD_H), egui::Sense::hover());
        let r = ui.interact(head, egui::Id::unique("ecad.shell.tool_card.head"), egui::Sense::drag());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Window, true, card.name));
        let y = head.center().y;
        let icon = Rect::from_center_size(pos2(head.left() + space::L + size::ICON / 2.0, y), Vec2::splat(size::ICON));
        ecad_widgets::icons::paint(ui.painter(), icon, card.icon, ecad_widgets::color(s.accent_text));
        let button = |n: f32| Rect::from_center_size(pos2(head.right() - space::L - HEAD_BUTTON * (n + 0.5) + space::S, y), Vec2::splat(HEAD_BUTTON));
        let (close, more) = (button(0.0), button(1.0));
        let mut job =
            egui::text::LayoutJob::simple_singleline(card.title.to_string(), bar::font(ui, ui_type::BODY_EMPHASIS), ecad_widgets::color(s.text));
        let from = icon.right() + space::M;
        job.wrap = egui::text::TextWrapping::truncate_at_width((more.left() - space::S - from).max(0.0));
        let title = ui.painter().layout_job(job);
        ui.painter().galley(pos2(from, y - title.size().y / 2.0), title, ecad_widgets::color(s.text));
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
        // The head in hand: the card floats from there on.
        let kept = &mut self.shell.state.tool_card;
        let origin = self.shell.slots.map_or(Pos2::ZERO, |s| s.title_bar.min);
        if r.drag_started() {
            self.shell.tools.card.grab = ui.input(|i| i.pointer.press_origin()).map(|p| p - at);
        }
        if let (true, Some(grab), Some(p)) = (r.dragged(), self.shell.tools.card.grab, r.interact_pointer_pos()) {
            let to = p - grab;
            if to != at {
                kept.spot = Spot::Floating;
                kept.at = (to - origin).into();
                ui.ctx().request_repaint();
            }
        }
        if r.drag_stopped() {
            // Kept where it is shown, not where the pointer went.
            kept.at = (place(room, Spot::Floating, origin + Vec2::from(kept.at), ui.min_rect().size()) - origin).into();
            self.shell.tools.card.grab = None;
        }
        if r.hovered() || r.dragged() {
            ui.ctx().set_cursor_icon(if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        let words = crate::text::label(PLACE);
        let menu = bar::hit_with(ui, more, egui::Id::unique("ecad.shell.tool_card.place"), words, false, false, true).on_hover_text(words);
        for dx in [-4.0, 0.0, 4.0] {
            ui.painter().circle_filled(more.center() + vec2(dx, 0.0), 1.1, ecad_widgets::color(if menu.hovered() { s.text } else { s.text_3 }));
        }
        egui::Popup::menu(&menu).show(|ui| {
            for spot in Spot::ALL {
                if ui.add(egui::Button::selectable(kept.spot == spot, spot.label())).clicked() {
                    // Floating starts where the card is.
                    kept.at = (at - origin).into();
                    kept.spot = spot;
                }
            }
        });
        let words = tr!("shell.placing.close_the_panel");
        bar::icon_button(ui, close, Icon::Close, words, CROSS, true).on_hover_text(words).clicked()
    }

    /// The corner that makes the card larger: the one away from where the card is held.
    fn card_corner(&mut self, ctx: &egui::Context, card: &ToolCard<'_>, rect: Rect, room: Rect, around: f32) {
        let spot = self.shell.state.tool_card.spot;
        let left = spot == Spot::TopRight;
        let end = if left { rect.left_bottom() } else { rect.right_bottom() };
        let at = Rect::from_two_pos(end, end + vec2(if left { CORNER } else { -CORNER }, -CORNER));
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(AREA));
        let ui = egui::Ui::new(ctx.clone(), egui::Id::unique("ecad.shell.tool_card.corner"), egui::UiBuilder::new().layer_id(layer).max_rect(rect));
        let r = ui.interact(at, egui::Id::unique("ecad.shell.tool_card.larger"), egui::Sense::click_and_drag());
        let words = crate::text::label(LARGER);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
        let held = r.hovered() || r.dragged();
        let ink = ecad_widgets::color(if held { ecad_widgets::SHELL.text } else { ecad_widgets::SHELL.line_strong });
        for d in [space::XS, space::M] {
            let x = if left { d } else { -d };
            ui.painter()
                .line_segment([end + vec2(x, -space::XXS), end + vec2(x.signum() * space::XXS, -d)], egui::Stroke::new(line::HAIRLINE_PX, ink));
        }
        if held {
            ctx.set_cursor_icon(if left { egui::CursorIcon::ResizeNeSw } else { egui::CursorIcon::ResizeNwSe });
        }
        let r = r.on_hover_text(tr!("shell.tool_card.larger_how"));
        let sizes = &mut self.shell.state.tool_card.sizes;
        if r.double_clicked() {
            sizes.remove(card.tool);
        } else if r.dragged()
            && let Some(p) = r.interact_pointer_pos()
        {
            // The side it is held at stays where it is.
            let (wide, most) = match spot {
                Spot::TopMiddle => (2.0 * (p.x - rect.center().x), room.width()),
                Spot::TopRight => (rect.right() - p.x, rect.right() - room.left()),
                Spot::TopLeft | Spot::Floating => (p.x - rect.left(), room.right() - rect.left()),
            };
            let tall = (p.y.min(room.bottom()) - rect.top() - around).max(LEAST_BODY);
            sizes.insert(card.tool.to_string(), [wide.min(most).max(card.width), tall]);
            ctx.request_repaint();
        }
    }
}

/// The question of a prompt without the options written into it (`Cut-out: centre or [Rectangle/Round]`): they stand
/// beside it as buttons or as a list.
pub(crate) fn question(message: &str) -> String {
    let written = message.split_once('[').and_then(|(ask, rest)| Some((ask, rest.split_once(']')?)));
    match written {
        Some((ask, (options, rest))) if options.contains('/') => {
            let ask = ask.trim_end();
            format!("{}{rest}", ask.strip_suffix(" or").unwrap_or(ask).trim_end_matches(','))
        }
        _ => message.to_string(),
    }
}

/// The most choices shown as buttons side by side; more are a list.
pub(crate) const BUTTONS: usize = 4;

/// One answer to pick: its words, and whether Enter takes it.
pub(crate) struct Answer<'a> {
    pub words: &'a str,
    pub default: bool,
}

/// The options of `prompt` but those of `own` lines, and the answers it offers to pick from, each by its full name: what
/// Enter takes is marked. The one pressed.
pub(crate) fn options(ui: &mut egui::Ui, prompt: &Prompt, own: &[&str]) -> Option<Input> {
    let default = |w: &str| prompt.default.as_deref() == Some(w);
    let choices: Vec<_> = prompt.choices.iter().map(|c| Answer { words: crate::text::label(c), default: default(c) }).collect();
    let keywords: Vec<&String> = prompt.keywords.iter().filter(|k| !own.contains(&k.as_str())).collect();
    let options: Vec<_> = keywords.iter().map(|k| Answer { words: crate::text::label(prompt.name_of(k)), default: default(k) }).collect();
    let choice = pick(ui, "ecad.tool_card.choices", &choices).and_then(|i| prompt.choices.get(i)).map(|c| Input::Text(c.clone()));
    let option = pick(ui, "ecad.tool_card.options", &options).and_then(|i| keywords.get(i)).map(|k| Input::Keyword((*k).clone()));
    choice.or(option)
}

/// `answers` as buttons side by side, or as a list where there are more than [`BUTTONS`]. The place of the one pressed.
pub(crate) fn pick(ui: &mut egui::Ui, id: &str, answers: &[Answer<'_>]) -> Option<usize> {
    if answers.is_empty() {
        return None;
    }
    if answers.len() > BUTTONS {
        let words: Vec<&str> = answers.iter().map(|a| a.words).collect();
        // Nothing is chosen yet, so that the one Enter takes can be picked as well.
        let mut at = usize::MAX;
        let start = answers.iter().find(|a| a.default).map_or(tr!("inspector.fields.choose"), |a| a.words);
        let list = Select::new(&mut at, &words, tr!("shell.tool_card.options")).author_id(id).placeholder(start);
        list.width(ui.available_width().min(LIST_W)).show(ui);
        return (at < answers.len()).then_some(at);
    }
    let mut taken = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::S, space::S);
        for (i, a) in answers.iter().enumerate() {
            if prim::Chip::new(a.words).selected(a.default).show(ui).response.clicked() {
                taken = Some(i);
            }
        }
    });
    taken
}

/// Enter and Cancel, at the right of the card's foot.
fn foot(ui: &mut egui::Ui, width: f32) -> Option<Pressed> {
    let mut pressed = None;
    ui.allocate_ui_with_layout(vec2(width, FOOT), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.add_space(space::L + space::XS);
        ui.spacing_mut().item_spacing.x = space::M;
        if ui.add(prim::Button::new(crate::text::label(ENTER)).kind(prim::Kind::Primary).small()).clicked() {
            pressed = Some(Pressed::Enter);
        }
        if ui.add(prim::Button::new(crate::text::label(CANCEL)).small()).clicked() {
            pressed = Some(Pressed::Cancel);
        }
    });
    pressed
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Rect = Rect { min: pos2(282.0, 144.0), max: pos2(1580.0, 1024.0) };

    #[test]
    fn a_card_stands_at_its_spot_and_inside_its_room() {
        let size = vec2(396.0, 500.0);
        for (spot, x) in [(Spot::TopLeft, 282.0), (Spot::TopMiddle, 733.0), (Spot::TopRight, 1184.0)] {
            assert_eq!(place(ROOM, spot, pos2(0.0, 0.0), size), pos2(x, 144.0), "{spot:?}");
        }
        for at in [pos2(-900.0, -900.0), pos2(9000.0, 9000.0), pos2(600.0, 400.0)] {
            let r = Rect::from_min_size(place(ROOM, Spot::Floating, at, size), size);
            assert!(ROOM.contains_rect(r), "{at:?}: {r:?}");
        }
        // One larger than its room keeps its head in it.
        assert_eq!(place(ROOM, Spot::Floating, pos2(600.0, 400.0), vec2(396.0, 2000.0)).y, ROOM.top());
    }

    #[test]
    fn the_line_never_stands_on_the_card() {
        for size in [vec2(300.0, 40.0), vec2(700.0, 40.0), vec2(1000.0, 40.0)] {
            for (spot, width) in Spot::ALL.into_iter().flat_map(|s| [(s, 320.0), (s, 700.0)]) {
                let card = Rect::from_min_size(place(ROOM, spot, pos2(700.0, 150.0), vec2(width, 300.0)), vec2(width, 300.0));
                let line = Rect::from_min_size(line_place(ROOM, Some(card), size, None), size);
                assert!(!line.intersects(card), "{spot:?} {width} {size:?}: {line:?} on {card:?}");
            }
        }
    }

    /// On a small window the card takes most of the page's width: the line is where the pointer is not.
    #[test]
    fn the_line_never_stands_on_the_pointer() {
        let page = Rect::from_min_max(pos2(290.0, 108.0), pos2(1020.0, 706.0));
        let size = vec2(570.0, 38.0);
        for card in [None, Some(Rect::from_min_max(pos2(290.0, 117.0), pos2(706.0, 434.0)))] {
            for y in (110..706).step_by(4) {
                for x in (300..1020).step_by(40) {
                    let p = pos2(x as f32, y as f32);
                    let line = Rect::from_min_size(line_place(page, card, size, Some(p)), size);
                    assert!(!line.contains(p) && page.contains_rect(line), "{p:?}: {line:?}");
                    assert!(card.is_none_or(|c| !c.intersects(line)), "{p:?}: {line:?} on {card:?}");
                }
            }
        }
    }
}
