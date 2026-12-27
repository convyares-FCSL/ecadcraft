//! The intent line: a 28 px strip that
//! replaces the command line while a tool prompts. It sits at the top of the
//! canvas, so it never covers the title block, and shows only when it has something to say
//! (nothing permanent sits over the sheet). Output only: typing still goes to the running prompt,
//! as before.
//!
//! - While a tool runs: its prompt, what is being typed, its keywords as chips that answer it,
//!   and the electrical intent at the cursor where it is known (`interact::intent`: "joins A1 of
//!   -K01"). The chips come before the intent, which comes and goes with the cursor, and the line keeps
//!   its place while the pointer is on it, so a chip never moves away under the mouse.
//! - A refusal: what was refused, why, and **Show it** where there is a place to show; a line a running tool echoed
//!   (its refusal of a click, or what it made: "Placed -K01") shows the same way, and so does a core an edit moved
//!   away from its cable.
//! - How long a line stays: a refusal until **Dismiss** (which also ends the running tool, as Esc does), the next
//!   line or another tool; a result
//!   (a line a tool echoed, or a note) for [`RESULT_SECONDS`], or less when the next line
//!   replaces it or it is dismissed.
//! - At rest: nothing.
//!
//! Update map: the sentence is recomputed only when the tool, the cursor's pixel or the project's
//! change count moved, and only while a tool runs; at rest nothing reads the project
//! ([`Intent::reads`] counts reads).

use ecad_canvas::Input;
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
    /// The page view's prompt tooltip setting while a prompt that takes no point holds it off.
    dynprompt: Option<bool>,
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

    /// Draw the intent line at the top of the shown page (Draw only), while a tool prompts or a refusal or note waits.
    pub(crate) fn intent_frame(&mut self, ui: &mut egui::Ui) {
        self.track_tool_messages();
        self.take_core_apart();
        self.follow_wire_set();
        if let Some(words) = ecad_canvas::view::measured::words(&self.cad) {
            crate::shell::status_bar::read_out(ui.ctx(), &words);
        }
        let now = ui.ctx().input(|i| i.time);
        if let Some(left) = self.shell.tools.intent.expire(now) {
            ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
        let rect = match (self.shell.page_rect, self.shell.state.workspace) {
            (Some(r), w) if w.shows_page(self.shell.state.tab()) => {
                let r = self.shell.slots.map_or(r, |s| s.clear_of_ribbon(r));
                Rect::from_min_size(r.min, egui::vec2(r.width(), HEIGHT))
            }
            _ => {
                self.shell.tools.intent_text.clear();
                return;
            }
        };
        let (parts, mut keywords, sentence) = self.intent_parts(ui.ctx());
        let (choices, off, default) =
            self.cad.session.current_prompt().map(|p| (p.choices.clone(), p.off.clone(), p.default.clone())).unwrap_or_default();
        let wire_set = self.wire_set_running();
        if wire_set {
            // The turn is a switch on the row below.
            keywords.retain(|k| k != ecad_engine::wires::multi::TURN);
        }
        if parts.is_empty() && self.shell.tools.intent.refusal.is_none() && self.shell.tools.intent.note.is_none() {
            self.shell.tools.intent_text.clear();
            return;
        }
        let refusal = self.shell.tools.intent.refusal.clone();
        let note = self.shell.tools.intent.note.clone();
        let (icon, title) = self.intent_title();
        let (mut keyword, mut choice) = (None, None);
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
            .inner_margin(egui::Margin::symmetric(space::L as i8, space::S as i8));
        // Beside the picker, its chip or the connector builder when one shows.
        let left = self.shell.tools.panel_right.map_or(rect.left() + space::XXL, |r| r + space::XL);
        let max_w = (rect.right() - space::XXL - left).max(200.0);
        let last = ui.ctx().memory(|m| m.area_rect(egui::Id::unique("ecad.shell.intent")));
        let last_w = last.map_or(max_w, |r| r.width());
        // With the pointer on the line it keeps its place, so a chip does not move away under the mouse
        // when what the line says changes width.
        let held = last.filter(|r| ui.ctx().pointer_hover_pos().is_some_and(|p| r.contains(p)));
        let x = held.map_or_else(|| (rect.center().x - last_w / 2.0).max(left), |r| r.left());
        egui::Area::new(egui::Id::unique("ecad.shell.intent")).order(egui::Order::Foreground).fixed_pos(egui::pos2(x, rect.top() + space::L)).show(
            ui.ctx(),
            |ui| {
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
                        // The tool's icon and name, a divider, then what the click will do.
                        let (ir, _) = ui.allocate_exact_size(egui::Vec2::splat(ecad_widgets::tokens::size::ICON), egui::Sense::hover());
                        ecad_widgets::icons::paint(ui.painter(), ir, icon, ecad_widgets::color(s.accent_text));
                        ui.label(
                            egui::RichText::new(&title)
                                .font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY_EMPHASIS))
                                .color(ecad_widgets::color(s.text)),
                        );
                        ui.separator();
                        for p in parts.iter().skip(1) {
                            prim::read_value(ui, p);
                        }
                        // The chips before the sentence, which comes and goes with the cursor: they stay put.
                        // What Enter takes is marked; an option that can't be taken is greyed and says why.
                        for c in &choices {
                            if prim::Chip::new(crate::text::label(c)).selected(default.as_ref() == Some(c)).show(ui).response.clicked() {
                                choice = Some(c.clone());
                            }
                        }
                        for k in &keywords {
                            let why = off.iter().find(|(o, _)| o == k).map(|(_, why)| why.as_str());
                            if prim::Chip::new(crate::text::label(k)).off(why).show(ui).response.clicked() {
                                keyword = Some(k.clone());
                            }
                        }
                        if let Some(sn) = &sentence {
                            ui.label(
                                egui::RichText::new(sn)
                                    .font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY))
                                    .color(ecad_widgets::color(s.accent_text)),
                            );
                        }
                        prim::keycap(ui, tr!("commands.actions.esc"));
                        prim::read_value(ui, tr!("shell.intent.finish"));
                        let shown: Vec<&str> = choices.iter().chain(&keywords).map(|k| crate::text::label(k)).collect();
                        text = [parts.join(" "), shown.join(" "), sentence.clone().unwrap_or_default()].join(" ");
                    });
                    if wire_set {
                        self.wire_set_row(ui);
                    }
                });
            },
        );
        self.shell.tools.intent_text = text;
        if let Some(c) = choice {
            let _ = self.cad.session.input(Input::Text(c));
            self.after_logic();
        }
        if let Some(k) = keyword {
            if let Some(p) = self.cad.session.current_prompt() {
                self.shell.tools.builder.sent = Some((p.message.trim().to_string(), k.clone()));
            }
            let _ = self.cad.session.input(Input::Keyword(k));
            self.after_logic();
        }
        if dismiss {
            self.shell.tools.intent.refusal = None;
            self.shell.tools.intent.note = None;
            // Dismiss ends the running tool too, as Esc does: nothing stays armed to place on the next click.
            if self.cad.session.running.is_some() {
                self.cad.session.cancel();
                self.after_logic();
            }
        }
        if show_it && let Some(rf) = refusal {
            self.show_refusal(&rf);
        }
    }

    /// The running tool's icon and name for the intent line: the symbol being placed, or the
    /// tool's label in the action table, or the command's own name.
    fn intent_title(&self) -> (ecad_widgets::tokens::Icon, String) {
        if let Some(title) = self.cad.session.running_title() {
            return (ecad_widgets::tokens::Icon::Move, crate::text::label(title).to_string());
        }
        let tool = self.cad.session.running.as_ref().map(|r| r.id.to_lowercase()).unwrap_or_default();
        if tool == "place"
            && let Some(sym) = self.shell.tools.placing.symbol.map(ecad_electrical::symbols::catalogue::starter)
        {
            return (ecad_widgets::tokens::Icon::Pin, crate::text::label(sym.name).to_string());
        }
        let a = crate::commands::actions::ACTIONS.iter().find(|a| a.group.is_some() && a.command.eq_ignore_ascii_case(&tool));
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

    /// The prompt, the typed text, the keywords and the sentence (empty parts at rest).
    fn intent_parts(&mut self, ctx: &egui::Context) -> (Vec<String>, Vec<String>, Option<String>) {
        let Some(prompt) = self.cad.session.current_prompt() else {
            self.shell.tools.intent.cache = None;
            return (Vec::new(), Vec::new(), None);
        };
        let tool = self.cad.session.running.as_ref().map(|r| r.id.clone()).unwrap_or_default();
        // The prompt in the language shown when a message carries it; its keywords are answered in English.
        let message = prompt.message.trim().trim_end_matches(':');
        let asked = match self.cad.canvas.words {
            Some(_) => tr!("shell.intent.type_the_words"),
            None => crate::text::label(message),
        };
        let mut parts = vec![format!("{}:", tool.to_uppercase()), asked.to_string()];
        let typed = self.cad.cmd.buffer.trim().to_string();
        if !typed.is_empty() {
            parts.push(format!("› {typed}"));
        }
        let sentence = self.sentence(ctx, &tool);
        (parts, prompt.keywords.clone(), sentence)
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
