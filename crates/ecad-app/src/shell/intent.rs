//! The intent line: a 28 px strip that
//! replaces the command line while a tool prompts. It sits at the top of the
//! canvas, or at its foot where the tool's card or the pointer is in the way, and shows only when it has something to say
//! (nothing permanent sits over the sheet). Output only: typing still goes to the running prompt,
//! as before.
//!
//! - While a tool runs: its prompt, what is being typed, and the electrical intent at the cursor where it is known
//!   (`interact::intent`: "joins A1 of -K01"). What the tool asks besides a click is in its card
//!   ([`crate::shell::tool_card`]); where the card says the question, the line does not. The options of a grip in hand,
//!   which is no tool and has no card, are chips here; those of Place Symbol are in the Device card. The line keeps its place while the pointer is on it, so nothing on
//!   it moves away under the mouse.
//!   It ends with what the next Esc does: takes back a step, leaves out the words being typed, puts back what hangs on the
//!   pointer, or finishes.
//! - A refusal: what was refused, why, and **Show it** where there is a place to show; a line a running tool echoed
//!   (its refusal of a click, or what it made: "Placed -K01") shows the same way, and so does a core an edit moved
//!   away from its cable.
//! - How long a line stays: a refusal until **Dismiss** (which also ends the running tool), the next
//!   line or another tool; a result
//!   (a line a tool echoed, or a note) for [`RESULT_SECONDS`], or less when the next line
//!   replaces it or it is dismissed.
//! - At rest: nothing.
//!
//! Update map: the sentence is recomputed only when the tool, the cursor's pixel or the project's
//! change count moved, and only while a tool runs; at rest nothing reads the project
//! ([`Intent::reads`] counts reads).

use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::space;
use eframe::egui::{self, Rect};

use crate::shell::app::App;
use crate::shell::wheel::Refusal;

/// The strip's height.
pub const HEIGHT: f32 = 28.0;
/// Accessible labels.
pub const LINE: &str = "Intent line";
pub const SHOW_IT: &str = "Show it";
pub const DISMISS: &str = "Dismiss";
/// The page view's line for a cancelled step (a tool restarted with another symbol, say): not news,
/// never shown.
const CANCEL_ECHO: &str = "*Cancel*";
/// How long a result line (not a refusal) stays, seconds.
pub const RESULT_SECONDS: f64 = 8.0;

/// The intent line's state between frames.
#[derive(Debug, Clone, Default)]
pub struct Intent {
    /// The sentence for (tool, cursor pixel, change count).
    cache: Option<(Key, Option<String>)>,
    /// How many times the sentence was worked out from the project (tests: 0 at rest).
    pub reads: u64,
    pub refusal: Option<Refusal>,
    /// A plain note from the last action (Show net's count).
    pub note: Option<String>,
    /// The command history's length last frame, and the tool then running.
    log_len: usize,
    /// The project's change count then.
    log_change: u64,
    log_tool: Option<String>,
    /// The result line shown (its text) and since when (egui time, seconds).
    result: Option<(String, f64)>,
    /// The line shown last frame; none when none was.
    up: Option<Up>,
    /// The page view's prompt tooltip setting while a prompt that takes no point holds it off.
    dynprompt: Option<bool>,
}

/// The line as it was put up.
#[derive(Debug, Clone)]
struct Up {
    /// What it was put up for: the message, or the tool that prompts.
    says: String,
    /// Where the pointer was then. The line keeps clear of that place and not of the pointer, which may be on its way to
    /// a button of it.
    pointer: Option<egui::Pos2>,
    /// Where it stood.
    at: Rect,
}

/// A command's name as a person reads it, in the language shown: its title (`deviceprops` is
/// "Device Properties"), never its id; the id only for a command with no registration.
fn command_label(id: &str) -> String {
    ecad_canvas::find_command(id).map_or_else(|| id.to_string(), |c| crate::text::label(c.label).to_string())
}

impl Intent {
    /// The result line shown now: a line a tool echoed (not a refusal), or a note.
    fn result_text(&self) -> Option<String> {
        match &self.refusal {
            Some(r) if !r.refused => Some(format!("{}: {}", r.what, r.why)),
            Some(_) => None,
            None => self.note.clone(),
        }
    }

    /// Drop a result line once it has shown for [`RESULT_SECONDS`]; a new one starts its own
    /// time. The seconds left for the one still shown, if any.
    fn expire(&mut self, now: f64) -> Option<f64> {
        let Some(text) = self.result_text() else {
            self.result = None;
            return None;
        };
        let since = match &self.result {
            Some((shown, since)) if *shown == text => *since,
            _ => {
                self.result = Some((text, now));
                now
            }
        };
        let left = RESULT_SECONDS - (now - since);
        if left > 0.0 {
            return Some(left);
        }
        if self.refusal.as_ref().is_some_and(|r| !r.refused) {
            self.refusal = None;
        } else {
            self.note = None;
        }
        self.result = None;
        None
    }
}

type Key = (String, i64, i64, u64);

impl App {
    /// The intent line's text this frame, as one string (tests).
    pub fn intent_text(&self) -> String {
        self.shell.tools.intent_text.clone()
    }

    /// Draw the intent line at the top of the drawing shown, while a tool prompts or a refusal or note waits.
    pub(crate) fn intent_frame(&mut self, ui: &mut egui::Ui) {
        self.track_tool_messages();
        self.take_core_apart();
        if let Some(words) = ecad_canvas::view::measured::words(&self.cad) {
            crate::shell::status_bar::read_out(ui.ctx(), &words);
        }
        let up = self.shell.tools.intent.up.take();
        let now = ui.ctx().input(|i| i.time);
        if let Some(left) = self.shell.tools.intent.expire(now) {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        let (Some(rect), Some(canvas)) = (self.drawing_rect(), self.canvas_shown()) else {
            self.shell.tools.intent_text.clear();
            return;
        };
        let prompt = canvas.session.current_prompt();
        let (writes_words, takes_back) = (canvas.canvas.words.is_some(), canvas.session.escape_takes_back());
        let rect = self.shell.slots.map_or(rect, |s| s.clear_of_ribbon(rect));
        let (parts, sentence) = self.intent_parts(ui.ctx());
        let card = self.shell.tools.card.rect;
        // What is given while placing is in the Device card.
        let own_options = prompt.as_ref().filter(|_| card.is_none() && self.placing_step() == crate::shell::placing::Step::Idle);
        if parts.is_empty() && self.shell.tools.intent.refusal.is_none() && self.shell.tools.intent.note.is_none() {
            self.shell.tools.intent_text.clear();
            return;
        }
        let shown = prompt.iter().flat_map(|p| p.choices.iter().chain(&p.keywords)).map(|k| crate::text::label(k)).collect::<Vec<_>>();
        let refusal = self.shell.tools.intent.refusal.clone();
        if self.shell.tools.card.says_question && refusal.is_none() {
            self.shell.tools.intent_text = [parts.join(" "), shown.join(" ")].join(" ");
            return;
        }
        let note = self.shell.tools.intent.note.clone();
        let (icon, title) = self.intent_title();
        let esc = if writes_words {
            tr!("shell.intent.leave_the_words_out")
        } else if takes_back {
            tr!("shell.intent.one_step_back")
        } else if self.moves_in_hand() {
            tr!("shell.intent.put_it_back")
        } else {
            tr!("shell.intent.finish")
        };
        let mut option = None;
        let (mut show_it, mut dismiss) = (false, false);
        let mut text = String::new();
        // A floating line centred at the top of the canvas, as
        // wide as what it says, so it never covers the title block.
        let s = ecad_widgets::SHELL;
        let frame = egui::Frame::new()
            .fill(ecad_widgets::color(s.panel))
            .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
            .corner_radius(ecad_widgets::style::corner(ecad_widgets::tokens::radius::POPOVER))
            .shadow(ecad_widgets::style::shadow())
            // The line's name for screen readers takes a gap at its left.
            .inner_margin(egui::Margin { left: (space::L - space::M) as i8, ..egui::Margin::symmetric(space::L as i8, space::S as i8) });
        // In the middle, clear of the tool card and of what is under the pointer.
        let max_w = (rect.width() - 2.0 * space::XXL).max(200.0);
        let last = ui.ctx().memory(|m| m.area_rect(egui::Id::unique("ecad.shell.intent")));
        let size = last.map_or(egui::vec2(max_w, HEIGHT), |r| r.size());
        // With the pointer on the line it keeps its place, so nothing on it moves away under the mouse
        // when what the line says changes width. One that comes up is clear of the pointer.
        let hover = ui.ctx().pointer_hover_pos();
        let says = match (&refusal, &note) {
            (Some(r), _) => format!("{}: {}", r.what, r.why),
            (None, Some(n)) if parts.is_empty() => n.clone(),
            _ => title.clone(),
        };
        let up = up.filter(|u| u.says == says);
        let pointer = up.as_ref().map_or(hover, |u| u.pointer);
        let on_line = |r: &Rect| hover.is_some_and(|p| r.contains(p)) && !card.is_some_and(|c| c.intersects(*r));
        let at = up.map(|u| u.at).filter(on_line).map_or_else(|| crate::shell::tool_card::line_place(rect, card, size, pointer), |r| r.min);
        let shown_line = egui::Area::new(egui::Id::unique("ecad.shell.intent")).order(egui::Order::Foreground).fixed_pos(at).show(ui.ctx(), |ui| {
            frame.show(ui, |ui| {
                ui.set_max_width(max_w);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = space::M;
                    let r = ui.label("");
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, crate::text::label(LINE)));
                    if let Some(rf) = &refusal {
                        prim::pill(ui, &rf.what, if rf.refused { Tone::Error } else { Tone::Neutral });
                        prim::read_value(ui, &rf.why);
                        text = format!("{}: {}", rf.what, rf.why);
                        if rf.page.is_some() || rf.at.is_some() {
                            show_it = ui.add(prim::Button::new(crate::text::label(SHOW_IT)).small()).clicked();
                        }
                        dismiss = ui.add(prim::Button::new(crate::text::label(DISMISS)).kind(prim::Kind::Quiet).small()).clicked();
                        return;
                    }
                    if parts.is_empty() {
                        let t = note.clone().unwrap_or_default();
                        prim::read_value(ui, &t);
                        text = t;
                        return;
                    }
                    // The tool's icon and name where no card has them, a divider, then what the click will do.
                    if card.is_none() {
                        let (ir, _) = ui.allocate_exact_size(egui::Vec2::splat(ecad_widgets::tokens::size::ICON), egui::Sense::hover());
                        ecad_widgets::icons::paint(ui.painter(), ir, icon, ecad_widgets::color(s.accent_text));
                        ui.label(
                            egui::RichText::new(&title)
                                .font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY_EMPHASIS))
                                .color(ecad_widgets::color(s.text)),
                        );
                        ui.separator();
                    }
                    for p in parts.iter().skip(1) {
                        prim::read_value(ui, p);
                    }
                    if let Some(p) = own_options {
                        option = crate::shell::tool_card::options(ui, p, &[]);
                    }
                    if let Some(sn) = &sentence {
                        ui.label(
                            egui::RichText::new(sn)
                                .font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY))
                                .color(ecad_widgets::color(s.accent_text)),
                        );
                    }
                    prim::keycap(ui, tr!("commands.actions.esc"));
                    prim::read_value(ui, esc);
                    text = [parts.join(" "), shown.join(" "), sentence.clone().unwrap_or_default()].join(" ");
                    text = format!("{text} {} {esc}", tr!("commands.actions.esc"));
                });
            });
        });
        self.shell.tools.intent.up = Some(Up { says, pointer, at: shown_line.response.rect });
        self.shell.tools.intent_text = text;
        if let Some(answer) = option {
            self.take_option(answer);
        }
        if dismiss {
            self.shell.tools.intent.refusal = None;
            self.shell.tools.intent.note = None;
            // Dismiss ends the running tool too: nothing stays armed to place on the next click.
            if let Some(c) = self.canvas_shown_mut().filter(|c| c.session.running.is_some()) {
                c.session.cancel();
                self.after_logic();
            }
        }
        if show_it && let Some(rf) = refusal {
            self.show_refusal(&rf);
        }
    }

    /// Whether what Grab, or Move on a panel layout, moves hangs on the pointer: Esc then leaves it where it was.
    fn moves_in_hand(&self) -> bool {
        let Some(session) = self.canvas_shown().map(|c| &c.session) else { return false };
        let moves = session.running.as_ref().is_some_and(|r| matches!(r.id.as_str(), "grab" | "panelmove"));
        moves && session.current_prompt().is_some_and(|p| p.base.is_some())
    }

    /// The running tool's icon and name for the intent line: the symbol being placed, or the
    /// tool's label in the action table, or the command's own name.
    pub(crate) fn intent_title(&self) -> (ecad_widgets::tokens::Icon, String) {
        let session = self.canvas_shown().map(|c| &c.session);
        if let Some(title) = session.and_then(|s| s.running_title()) {
            return (ecad_widgets::tokens::Icon::Move, crate::text::label(title).to_string());
        }
        let tool = session.and_then(|s| s.running.as_ref()).map(|r| r.id.to_lowercase()).unwrap_or_default();
        let placing = &self.shell.tools.placing;
        if tool == "place" && (placing.own.is_some() || placing.symbol.is_some()) {
            let symbol = placing.symbol.map(ecad_electrical::symbols::catalogue::starter);
            return (ecad_widgets::tokens::Icon::Pin, crate::shell::placing::placed_name(placing.own.as_ref(), symbol).to_string());
        }
        let named = self.box_action().and_then(crate::commands::actions::find);
        let a = named.or_else(|| crate::commands::actions::ACTIONS.iter().find(|a| a.group.is_some() && a.command.eq_ignore_ascii_case(&tool)));
        match a {
            Some(a) => (a.icon, crate::text::label(a.label).to_string()),
            None => (ecad_widgets::tokens::Icon::Select, command_label(&tool)),
        }
    }

    /// A prompt that takes no point (a tag, a name) shows no tooltip at the cursor: the page view's
    /// would add the cursor's coordinates to it. The intent line shows the prompt and what is
    /// typed. The page view's prompt tooltip (DYNPROMPT) is held off for such a prompt and put back as
    /// it was after.
    pub(crate) fn sync_cursor_tooltip(&mut self) {
        let text_only = self.cad.session.current_prompt().is_some_and(|p| !p.accept.point);
        let held = &mut self.shell.tools.intent.dynprompt;
        let on = &mut self.cad.session.settings.dynprompt;
        match (text_only, *held) {
            (true, None) => {
                *held = Some(*on);
                *on = false;
            }
            (false, Some(was)) => {
                *on = was;
                *held = None;
            }
            _ => {}
        }
    }

    /// The prompt, the typed text and the sentence (empty parts at rest).
    fn intent_parts(&mut self, ctx: &egui::Context) -> (Vec<String>, Option<String>) {
        let Some((prompt, canvas)) = self.canvas_shown().and_then(|c| Some((c.session.current_prompt()?, c))) else {
            self.shell.tools.intent.cache = None;
            return (Vec::new(), None);
        };
        let tool = canvas.session.running.as_ref().map(|r| r.id.clone()).unwrap_or_default();
        // The prompt in the language shown when a message carries it; its keywords are answered in English.
        let message = prompt.message.trim().trim_end_matches(':');
        let asked = match canvas.canvas.words {
            Some(_) => tr!("shell.intent.type_the_words"),
            None => crate::text::label(message),
        };
        let mut parts = vec![format!("{}:", tool.to_uppercase()), crate::shell::tool_card::question(asked)];
        let typed = canvas.cmd.buffer.trim().to_string();
        if !typed.is_empty() {
            parts.push(format!("› {typed}"));
        }
        let sentence = self.sentence(ctx, &tool);
        (parts, sentence)
    }

    /// The electrical intent at the cursor, cached per (tool, cursor pixel, change count).
    fn sentence(&mut self, ctx: &egui::Context, tool: &str) -> Option<String> {
        if !matches!(tool, "wire" | "connect") {
            return None;
        }
        let pos = ctx.pointer_hover_pos()?;
        if !self.over_shown_page(ctx, pos) {
            return None;
        }
        let count = self.change_count();
        let key: Key = (tool.to_string(), pos.x.round() as i64, pos.y.round() as i64, count);
        if let Some((k, s)) = &self.shell.tools.intent.cache
            && *k == key
        {
            return s.clone();
        }
        let cursor = self.cad.canvas.xf.map_or(self.cad.session.cursor, |xf| xf.to_world(pos));
        let s = ecad_engine::pointer::intent::at_cursor(&self.cad.session, tool, cursor);
        self.shell.tools.intent.reads += 1;
        self.shell.tools.intent.cache = Some((key, s.clone()));
        s
    }

    /// Say `words`, which no tool said, in the line for [`RESULT_SECONDS`], with nothing to answer; empty words clear it.
    pub(crate) fn say_in_passing(&mut self, words: String) {
        let i = &mut self.shell.tools.intent;
        i.refusal = None;
        i.note = Some(words).filter(|w| !w.is_empty());
        i.result = None;
        // The command history holds the same words: they are not a tool's.
        i.log_len = self.cad.session.log.len();
    }

    /// A line the running tool echoed (its refusal of a click) becomes the line's refusal.
    fn track_tool_messages(&mut self) {
        let len = self.cad.session.log.len();
        let change = self.change_count();
        let tool = self.cad.session.running.as_ref().map(|r| r.id.clone());
        let i = &mut self.shell.tools.intent;
        // The command history was trimmed at its cap: its old positions mean nothing, start over.
        let new = if len >= i.log_len { &self.cad.session.log[i.log_len..] } else { &[][..] };
        let said = |l: &&String| {
            let l = l.trim();
            !l.is_empty() && !l.starts_with("Command:") && !l.starts_with('{') && !l.starts_with('[') && l != CANCEL_ECHO
        };
        let line = new.iter().rev().find(said).map(|l| l.trim().to_string());
        let same_tool = matches!((&tool, &i.log_tool), (Some(t), Some(prev)) if t == prev);
        // A result already shown is replaced by the next one, also from a command that started
        // and ended within the frame (a typed JSON line, a one-click placement): it never keeps
        // the first result of a run of them.
        let showing_result = i.refusal.as_ref().is_some_and(|r| !r.refused);
        let what = match (&tool, same_tool) {
            (Some(t), true) => Some(command_label(t)),
            _ if showing_result => Some(
                new.iter()
                    .rev()
                    .find_map(|l| l.strip_prefix("Command:").and_then(|c| c.split_whitespace().next()))
                    .map(command_label)
                    .or_else(|| i.refusal.as_ref().map(|r| r.what.clone()))
                    .unwrap_or_default(),
            ),
            _ => None,
        };
        if let (Some(what), Some(why)) = (what, line) {
            i.refusal = Some(Refusal {
                what,
                why,
                // What the tool just drew is under the pointer: there is no place to show.
                page: self.panel.active.filter(|_| change == i.log_change),
                at: (change == i.log_change).then_some([self.cad.session.cursor.x, self.cad.session.cursor.y]),
                refused: false,
            });
        }
        if tool.is_some() && tool != i.log_tool {
            i.refusal = None;
            i.note = None;
        }
        i.log_len = len;
        i.log_change = change;
        i.log_tool = tool;
    }

    /// A core the last edit moved away from its cable shows as a result, whatever moved it: a dragged grip leaves no
    /// tool running whose lines [`App::track_tool_messages`] follows.
    fn take_core_apart(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let Ok(Some(core)) = p.configure(&mut self.cad.session, |p| p.asks.core_apart.take()) else { return };
        self.shell.tools.intent.refusal = Some(Refusal {
            what: tr!("cables.list.cable").to_string(),
            why: crate::text::said(&core.said),
            page: core.page,
            at: core.at.map(|p| [p.x, p.y]),
            refused: false,
        });
    }

    /// **Show it**: the refused place, centred on the page it is on.
    fn show_refusal(&mut self, rf: &Refusal) {
        if let Some(pg) = rf.page
            && self.panel.active != Some(pg)
        {
            let _ = self.show_page(pg);
        }
        if let (Some(at), Ok(st)) = (rf.at, self.cad.session.state_mut()) {
            let mut v = st.view();
            v.center = ecad_canvas::geom::Vec2::new(at[0], at[1]);
            let _ = st.set_view(v);
        }
    }
}
