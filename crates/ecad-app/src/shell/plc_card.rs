//! PLC's lines in the tool card: whether a node or a slot goes down; for a slot the node, its slots and where each is drawn, a
//! new node or slot, the points that go down and the edge they stand on; for a node the nodes and where the overview of each
//! is drawn.
//!
//! The choice is the tool's ([`ecad_engine::plc::next::Choice`], a session default of the project), so the slot under the
//! pointer follows it at once, and what is typed at the prompt shows here. A new node or slot is made by the tool.
//!
//! Update map: what the lines say is read from the project when its change count, the page or the choice moved.

use ecad_canvas::Input;
use ecad_electrical::commands::input::Words;
use ecad_electrical::plc::commands::page::left_of;
use ecad_electrical::plc::node::{SlotType, slots_of};
use ecad_electrical::plc::types::ChannelsSaid;
use ecad_electrical::plc::{drawn_overview, node, overview};
use ecad_engine::plc::commands::place::Edge;
use ecad_engine::plc::next::{Choice, MAKE, Make, Next, Puts};
use ecad_model::{DeviceId, PageId};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, row};
use ecad_widgets::paging;
use ecad_widgets::pick::PickSelect;
use ecad_widgets::prim::{self, Segmented, Tone};
use ecad_widgets::table::cells::fitted;
use ecad_widgets::table::strip;
use ecad_widgets::tokens::hue::Hue;
use ecad_widgets::tokens::{line, radius, size, space, ui_type};
use eframe::egui::{self, Sense, pos2, vec2};

use crate::plc::colours::Colours;
use crate::plc::offers;
use crate::shell::app::App;

/// The command whose choice this is.
const TOOL: &str = "plcplace";
/// The stable ids of the lines; a node's or slot's row ends in its place in the list, a new node's button in its type.
pub const PUTS: &str = "ecad.plc.card.puts";
pub const NODE_ROW: &str = "ecad.plc.card.noderow";
pub const NODE: &str = "ecad.plc.card.node";
pub const NEW_NODE: &str = "ecad.plc.card.newnode";
pub const SLOT: &str = "ecad.plc.card.slot";
pub const NEW_SLOT: &str = "ecad.plc.card.newslot";
pub const CHANNELS: &str = "ecad.plc.card.channels";
pub const FROM: &str = "ecad.plc.card.from";
pub const TO: &str = "ecad.plc.card.to";
pub const EDGE: &str = "ecad.plc.card.edge";
pub const LEFT: &str = "ecad.plc.card.left";
/// The longest text of a new slot's channels.
const CHANNELS_LONGEST: usize = 64;
/// The nodes or slots shown before the list goes on to another page, or scrolls.
const ROWS: usize = 7;
/// The room of a slot's tag, and of a box for a point.
const TAG_W: f32 = 88.0;
const POINT_W: f32 = 56.0;
/// The room of the box for a new slot's channels: `4 DI, 2 DQ, 2 AI`.
const CHANNELS_W: f32 = 120.0;

/// What is typed in the points' boxes, and what the lines were last read from.
#[derive(Debug, Clone, Default)]
pub(crate) struct Boxes {
    from: String,
    to: String,
    /// The channels of the next new slot, as typed; empty: as many as is usual for its type.
    channels: String,
    /// The node or slot last scrolled to.
    seen: Option<DeviceId>,
    read: Option<(u64, PageId, Choice, Shown)>,
}

/// What the lines say of the project.
#[derive(Debug, Clone)]
struct Shown {
    colours: Colours,
    nodes: Vec<(Option<DeviceId>, String)>,
    /// The rows of the list: the slots of the node, or the nodes while a node goes down.
    rows: Vec<CardRow>,
    next: Option<Next>,
}

/// A row to pick from: a slot of the node, or a node.
#[derive(Debug, Clone)]
struct CardRow {
    id: DeviceId,
    tag: String,
    what: String,
    /// Where it is drawn, and what of it is still to place.
    state: String,
    hue: Option<Hue>,
    /// It can be placed: a slot has something left to draw.
    left: bool,
}

impl Shown {
    fn read(p: &ecad_engine::Project, page: PageId, c: &Choice) -> Shown {
        let doc = p.ledger.document();
        let plc = p.derived().plc(doc);
        let tag = |c: DeviceId| ecad_electrical::devices::tags::tag_words(doc, c);
        let mut nodes: Vec<(Option<DeviceId>, String)> = node::nodes(doc)
            .into_iter()
            .map(|n| {
                let words = description_of(doc, n);
                (Some(n), if words.is_empty() { tag(n) } else { format!("{}  {words}", tag(n)) })
            })
            .collect();
        if c.node.is_none() || !slots_of(doc, None).is_empty() {
            nodes.push((None, tr!("plc.list.no_node").to_string()));
        }
        let colours = Colours::of(doc);
        let pages_words = |on: &[PageId]| {
            let pages: Vec<String> = on.iter().map(|p| ecad_electrical::references::cables::page_number(doc, *p)).collect();
            tr!("shell.plc.page_n", pages = pages.join(", ")).to_string()
        };
        let node_row = |id: DeviceId| {
            let on = drawn_overview::pages_of(doc, id);
            let state = if on.is_empty() { tr!("shell.plc.overview_not_drawn").to_string() } else { pages_words(&on) };
            CardRow { id, tag: tag(id), what: description_of(doc, id), state, hue: None, left: true }
        };
        let slot_row = |id: DeviceId| {
            let slot = plc.slots.get(&id)?;
            let left = left_of(doc, id);
            let drawn = overview::pages_of(doc, id);
            let state = match &left {
                Some(l) if !drawn.is_empty() && !l.missing.is_empty() => {
                    tr!("shell.plc.points_to_place", points = runs(slot.first, &l.missing)).to_string()
                }
                Some(_) => tr!("shell.plc.not_drawn").to_string(),
                None if drawn.is_empty() => tr!("shell.plc.nothing_to_draw").to_string(),
                None => pages_words(&drawn),
            };
            let what = slot.description.clone().unwrap_or_else(|| crate::text::said(&slot.kind));
            Some(CardRow { id, tag: slot.tag.clone(), what, state, hue: colours.hue(slot.ty), left: left.is_some() })
        };
        let rows = match c.puts {
            Puts::Node => node::nodes(doc).into_iter().map(node_row).collect(),
            Puts::Slot => slots_of(doc, c.node).into_iter().filter_map(slot_row).collect(),
        };
        Shown { colours, nodes, rows, next: c.next(doc, page) }
    }
}

/// The description of node `n`; empty when it has none.
fn description_of(doc: &ecad_model::Document, n: DeviceId) -> String {
    doc.devices().get(&n).and_then(|d| d.description.as_ref()).map(ToString::to_string).unwrap_or_default()
}

/// The channels `indexes`, by the numbers shown, those in a row as one: `1-4, 9`.
pub(crate) fn runs(first: u32, indexes: &[u32]) -> String {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for i in indexes {
        match out.last_mut() {
            Some((_, b)) if *b + 1 == *i => *b = *i,
            _ => out.push((*i, *i)),
        }
    }
    let one = |(a, b): &(u32, u32)| if a == b { (a + first).to_string() } else { format!("{}-{}", a + first, b + first) };
    out.iter().map(one).collect::<Vec<_>>().join(", ")
}

impl App {
    /// Whether PLC runs.
    pub(crate) fn plc_running(&self) -> bool {
        self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(TOOL))
    }

    /// `f` on the project, with what PLC puts down next.
    fn plc_choice<R>(&mut self, f: impl FnOnce(&mut ecad_engine::Project) -> R) -> Option<R> {
        self.project.clone()?.configure(&mut self.cad.session, f).ok()
    }

    /// The lines.
    pub(crate) fn plc_lines(&mut self, ui: &mut egui::Ui) {
        let Some(page) = self.panel.active else { return };
        let kept = self.shell.tools.plc.read.take();
        let read = self.plc_choice(|p| {
            let (now, c) = (p.change_count(), &p.defaults.plc);
            match kept {
                Some(k) if (k.0, k.1) == (now, page) && k.2 == *c => k,
                _ => (now, page, c.clone(), Shown::read(p, page, c)),
            }
        });
        let Some((_, _, was, shown)) = read.clone() else { return };
        self.shell.tools.plc.read = read;
        let mut choice = was.clone();
        row(ui, tr!("library.browser.place"), |ui| {
            let mut at = usize::from(choice.puts == Puts::Slot);
            Segmented::new(&mut at, &[tr!("shell.ribbon.node"), tr!("plc.slot")]).name(PUTS).show(ui);
            choice.puts = if at == 1 { Puts::Slot } else { Puts::Node };
        });
        // What the lines show is of the choice before: the other one's come in the next frame.
        if choice.puts == was.puts && choice.puts == Puts::Slot {
            self.node_line(ui, &shown, &mut choice);
            self.slot_lines(ui, &shown, &mut choice);
        } else if choice.puts == was.puts {
            if let Some(node) = self.list(ui, &shown.rows, NODE_ROW, choice.node) {
                self.plc_choice(|p| choice.take_node(p.ledger.document(), Some(node)));
            }
            self.node_line(ui, &shown, &mut choice);
        }
        if let Some(next) = shown.next.as_ref().filter(|n| n.slot.n > 0) {
            self.points_line(ui, next, &mut choice);
            row(ui, tr!("shell.plc.terminals"), |ui| {
                let was = usize::from(next.edge == Edge::Bottom);
                let mut at = was;
                Segmented::new(&mut at, &[tr!("shell.plc.at_the_top"), tr!("shell.plc.at_the_bottom")]).name(EDGE).show(ui);
                if at != was {
                    choice.edge = Some(if at == 1 { Edge::Bottom } else { Edge::Top });
                }
            });
        }
        if choice == was {
            return;
        }
        let makes = choice.make.is_some();
        let makes_slot = matches!(choice.make, Some(Make::Slot(..)));
        self.plc_choice(|p| p.defaults.plc = choice);
        if makes {
            if let Err(e) = self.cad.session.input(Input::Keyword(MAKE.into())) {
                self.cad.session.echo(e.to_string());
            }
            // A slot that was made is the one chosen now; one refused left the choice as it was.
            let now = self.plc_choice(|p| p.defaults.plc.slot).flatten();
            if makes_slot && now != was.slot {
                self.shell.tools.plc.channels.clear();
            }
            self.after_logic();
        }
        self.command.focus_drawing = true;
        ui.ctx().request_repaint();
    }

    /// The node, to pick from a list while a slot goes down, and a new one by what starts it.
    fn node_line(&mut self, ui: &mut egui::Ui, shown: &Shown, choice: &mut Choice) {
        let is_there = shown.nodes.iter().any(|(n, _)| n.is_some());
        if !is_there {
            row(ui, tr!("shell.ribbon.node"), |ui| prim::body(ui, tr!("shell.plc.no_nodes_yet"), true));
        } else if choice.puts == Puts::Slot {
            row(ui, tr!("shell.ribbon.node"), |ui| {
                let words: Vec<&str> = shown.nodes.iter().map(|(_, w)| w.as_str()).collect();
                let was = shown.nodes.iter().position(|(n, _)| *n == choice.node).unwrap_or(usize::MAX);
                let mut at = was;
                Select::new(&mut at, &words, tr!("shell.ribbon.node")).author_id(NODE).width(ui.available_width()).show(ui);
                if let Some((node, _)) = shown.nodes.get(at).filter(|_| at != was) {
                    let node = *node;
                    self.plc_choice(|p| choice.take_node(p.ledger.document(), node));
                }
            });
        }
        row(ui, tr!("shell.plc.new_node"), |ui| {
            for t in offers::NODE_STARTS {
                let r = prim::button(ui, &crate::plc::list::plc_type_words(t), prim::Kind::Secondary);
                prim::author_id(&r, &format!("{NEW_NODE}.{}", t.code()));
                if let Some(h) = shown.colours.hue(t) {
                    strip::edge(ui, r.rect, h);
                }
                if r.clicked() {
                    choice.make = SlotType::read(t.code()).map(Make::Node);
                }
            }
        });
    }

    /// The rows to pick from, `now` marked: the one a click picks.
    fn list(&mut self, ui: &mut egui::Ui, rows: &[CardRow], ids: &str, now: Option<DeviceId>) -> Option<DeviceId> {
        if rows.is_empty() {
            return None;
        }
        // The one that goes down next is in sight, after a new one too.
        let is_now = |s: &CardRow| now == Some(s.id) && s.left;
        let jump = rows.iter().position(|s| is_now(s) && self.shell.tools.plc.seen != Some(s.id));
        if jump.is_some() {
            self.shell.tools.plc.seen = now;
        }
        let shown = rows.len().min(ROWS) as f32 * size::CONTROL;
        let bar = if paging::LongLists::shown(ui.ctx()) == paging::LongLists::Pages { size::ROW_TABLE } else { 0.0 };
        let mut picked = None;
        ui.scope(|ui| {
            ui.set_max_height(shown + bar);
            ui.spacing_mut().item_spacing.y = 0.0;
            paging::list(ui, egui::Id::unique(ids), rows.len(), size::CONTROL, jump, |ui, i| {
                let Some(s) = rows.get(i) else { return };
                if card_row(ui, &format!("{ids}.{i}"), s, is_now(s)).clicked() && !is_now(s) {
                    picked = Some(s.id);
                }
            });
        });
        picked
    }

    /// The node's slots, one to pick, and a new one by its type.
    fn slot_lines(&mut self, ui: &mut egui::Ui, shown: &Shown, choice: &mut Choice) {
        if shown.rows.is_empty() && choice.node.is_some() {
            prim::body(ui, tr!("shell.plc.no_slots_yet"), true);
        }
        if let Some(slot) = self.list(ui, &shown.rows, SLOT, choice.slot) {
            self.plc_choice(|p| choice.take_slot(p.ledger.document(), slot));
        }
        if choice.node.is_some() {
            row(ui, tr!("shell.plc.new_slot"), |ui| {
                let list = offers::types(&shown.colours, false);
                let pick = PickSelect::new(&list, "", tr!("plc.offers.pick_a_type"), tr!("shell.plc.new_slot"));
                let typed = &mut self.shell.tools.plc.channels;
                let width = ui.available_width() - CHANNELS_W - space::M - 2.0 * ui.spacing().item_spacing.x;
                let picked = pick.author_id(NEW_SLOT).width(width).show(ui).picked;
                ui.add_space(space::M);
                let refusal = Some(typed.trim()).filter(|t| !t.is_empty()).and_then(|t| ChannelsSaid::read(t).err()).map(|e| e.to_string());
                let entry = TextEntry::new(typed, tr!("shell.plc.channels_of_the_new_slot")).author_id(CHANNELS).width(CHANNELS_W);
                let said = refusal.as_deref().map(crate::text::label);
                let entry = entry.placeholder(tr!("plc.list.channels")).char_limit(CHANNELS_LONGEST).invalid(said);
                let r = entry.show(ui).on_hover_text(tr!("shell.plc.channels_how"));
                if r.lost_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                    self.command.focus_drawing = true;
                }
                if let Some(ty) = picked {
                    // What is typed goes with one slot; one that cannot be made so says why, and keeps it to be mended.
                    let channels = Some(self.shell.tools.plc.channels.trim().to_string()).filter(|t| !t.is_empty());
                    choice.make = SlotType::read(&offers::picked_type(ty)).map(|ty| Make::Slot(ty, channels));
                }
            });
        }
    }

    /// The first and the last point that go down, and those that stay to be placed.
    fn points_line(&mut self, ui: &mut egui::Ui, next: &Next, choice: &mut Choice) {
        let Some((a, b)) = next.points else { return };
        let (first, last) = (next.first, next.slot.n.saturating_sub(1));
        let index = |t: &str| t.trim().parse::<u32>().ok().and_then(|n| n.checked_sub(first)).filter(|i| *i <= last);
        let has_left = |(a, b): (u32, u32)| next.slot.missing.iter().any(|i| (a..=b).contains(i));
        let mut wrong = false;
        row(ui, tr!("shell.toggles.points"), |ui| {
            for (id, name, value) in [(FROM, tr!("inspector.points.first_point"), a), (TO, tr!("inspector.points.last_point"), b)] {
                let to = id == TO;
                if to {
                    ui.add_space(space::M);
                    prim::body(ui, tr!("shell.plc.to"), true);
                    ui.add_space(space::M);
                }
                let egui_id = egui::Id::unique(id);
                let typing = ui.memory(|m| m.has_focus(egui_id));
                let kept = &mut self.shell.tools.plc;
                let mut text = std::mem::take(if to { &mut kept.to } else { &mut kept.from });
                if !typing {
                    text = (value + first).to_string();
                }
                // A first point past the last one takes the slot's last.
                let range = |i: u32| if to { (a, i) } else { (i, if i > b { last } else { b }) };
                let fits = |t: &str| index(t).map(range).filter(|(a, b)| a <= b && has_left((*a, *b)));
                let bad = typing && fits(&text).is_none();
                let refusal = tr!("shell.plc.two_of_its_points", first = first.to_string(), last = (first + last).to_string());
                let entry = TextEntry::new(&mut text, name).id(egui_id).author_id(id).width(POINT_W).char_limit(4);
                let r = entry.invalid(bad.then_some(&*refusal)).show(ui);
                if r.changed()
                    && let Some(range) = fits(&text)
                {
                    choice.points = Some(range);
                }
                wrong |= bad;
                if r.lost_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
                    self.command.focus_drawing = true;
                }
                let kept = &mut self.shell.tools.plc;
                *(if to { &mut kept.to } else { &mut kept.from }) = text;
            }
            ui.add_space(space::M);
            prim::body(ui, &tr!("shell.plc.of_n", n = next.slot.n.to_string()), true);
        });
        if wrong {
            let words = tr!("shell.plc.two_of_its_points", first = first.to_string(), last = (first + last).to_string());
            row(ui, "", |ui| prim::note(ui, &words, Tone::Error));
        }
        let left: Vec<u32> = next.slot.missing.iter().copied().filter(|i| !(a..=b).contains(i)).collect();
        if !left.is_empty() {
            row(ui, "", |ui| {
                let r = prim::note(ui, &tr!("shell.plc.left_after", points = runs(first, &left)), Tone::Neutral);
                prim::author_id(&r, LEFT);
            });
        }
    }
}

/// A row of the list: its tag, what it is, and at the right where it is drawn or what is still to place.
fn card_row(ui: &mut egui::Ui, id: &str, s: &CardRow, on: bool) -> egui::Response {
    let shell = ecad_widgets::SHELL;
    let sense = if s.left { Sense::click() } else { Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL), sense);
    let words = format!("{} {} {}", s.tag, s.what, s.state);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, s.left, on, &words));
    prim::author_id(&resp, id);
    if on || (s.left && resp.hovered()) {
        let fill = if on { shell.accent_soft } else { shell.raised };
        ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::FIELD), ecad_widgets::color(fill));
    }
    if on {
        let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(shell.accent));
        ui.painter().rect_stroke(r, ecad_widgets::style::corner(radius::FIELD), edge, egui::StrokeKind::Inside);
    }
    if let Some(h) = s.hue {
        strip::edge(ui, r, h);
    }
    let ink = ecad_widgets::color(if s.left { shell.text } else { shell.text_2 });
    let put = |x: f32, g: std::sync::Arc<egui::Galley>| ui.painter().galley(pos2(x, r.center().y - g.size().y / 2.0), g, ink);
    let state = fitted(ui, &s.state, ui_type::SMALL, ecad_widgets::color(shell.text_2), r.width() / 2.0);
    let right = r.right() - space::M - state.size().x;
    put(right, state);
    let left = r.left() + space::L;
    put(left, fitted(ui, &s.tag, ui_type::BODY_EMPHASIS, ink, TAG_W - space::S));
    put(left + TAG_W, fitted(ui, &s.what, ui_type::BODY, ink, right - space::M - left - TAG_W));
    resp
}
