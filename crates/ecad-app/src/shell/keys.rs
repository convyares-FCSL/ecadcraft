//! The shell's keys, each read by its binding id from [`crate::shell::keymap`] (the defaults and the person's own
//! chords; Settings lists them): the tool group keys (only some groups keep a key), `[` and `]` (fold or
//! open the panels on that side), the workspaces, search, the Commands panel, page stepping, back and forward, the next and previous check and fit; and, from the
//! action table ([`crate::commands::actions`]), delete, edit tag, rotate, mirror, copy, paste, duplicate, undo and
//! redo. Esc is fixed. Ctrl+Tab and Ctrl+Shift+Tab are taken and do nothing:
//! The page view would step its drawings with them, and the page window shows only the page picked.
//!
//! The keys are taken before the page view's drawing reads the frame's input, so Ctrl+1 opens no
//! other window and a group letter starts no command.
//!
//! One place has the keys: a text box that is typed in, then a dialog or Settings in front, then the part clicked last
//! ([`Part`]). Where the pointer is decides nothing. The page's keys work only while it is on the screen and is that part,
//! which a running command makes it; a list's keys only while the list is. The workspaces, Save As, undo and redo work from
//! every part, behind no dialog.

use crate::commands::actions::{self, Key as ActionKey};
use ecad_text_macros::tr;
use eframe::egui::{self, Key, KeyboardShortcut, Modifiers, Rect};

use crate::shell::keymap;

/// The workspaces' binding ids, in switcher order.
const WORKSPACE_KEYS: [&str; 10] = [
    "workspace.1",
    "workspace.2",
    "workspace.3",
    "workspace.4",
    "workspace.5",
    "workspace.6",
    "workspace.7",
    "workspace.8",
    "workspace.9",
    "workspace.10",
];

use crate::shell::app::App;
use crate::shell::cards::{Card, Column};
use crate::shell::{Slots, Workspace};

pub(crate) use crate::shell::runtime::{escape_pressed, take_escape};

/// The part of the window clicked last, which has the keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Part {
    /// The main view: the page where it is shown, else the list, or what is drawn in the Library.
    #[default]
    Main,
    /// A panel, at a side or over the page.
    Card(Card),
    /// The view beside the main one.
    Companion,
    /// The drawer under the page.
    Drawer,
}

impl Part {
    /// Where it is in the window, while it is shown.
    pub(crate) fn rect(self, slots: &Slots) -> Option<Rect> {
        match self {
            Part::Main => Some(slots.main),
            Part::Card(c) => {
                let head = slots.card_heads[c.index()];
                head.is_positive().then(|| slots.bodies[c.index()].map_or(head, |body| head.union(body)))
            }
            Part::Companion => slots.companion,
            Part::Drawer => slots.drawer,
        }
    }

    /// Every part that is shown, the main view last: the others lie over it.
    pub(crate) fn shown(slots: &Slots) -> impl Iterator<Item = Part> {
        let parts = Card::ALL.into_iter().map(Part::Card).chain([Part::Companion, Part::Drawer, Part::Main]);
        parts.filter(|p| p.rect(slots).is_some())
    }
}

/// Where the last click was that gave a part the keys.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Active {
    pub(crate) part: Part,
    /// None until something was clicked in the view shown.
    at: Option<egui::Pos2>,
    /// The view it was clicked in: another one begins with its main view.
    of: Option<(Workspace, bool)>,
}

impl Active {
    /// Follows this frame's presses. The ribbon, the bars, a menu and a tool's own card leave the keys where they are.
    fn follow(&mut self, ctx: &egui::Context, slots: &Slots, of: (Workspace, bool)) {
        if self.of != Some(of) {
            *self = Active { of: Some(of), ..Active::default() };
        }
        let pressed = ctx.input(|i| {
            i.events.iter().rev().find_map(|e| match e {
                egui::Event::PointerButton { pos, pressed: true, .. } => Some(*pos),
                _ => None,
            })
        });
        // One that is gone has no keys.
        if self.part.rect(slots).is_none() {
            self.part = Part::Main;
        }
        let Some(at) = pressed else { return };
        let order = ctx.layer_id_at(at).map_or(egui::Order::Background, |l| l.order);
        if order > egui::Order::Middle {
            return;
        }
        let clicked = Part::shown(slots).find(|p| p.rect(slots).is_some_and(|r| r.contains(at)));
        // The right column of the Library is of what is drawn there.
        let clicked = clicked.or_else(|| (of.0 == Workspace::Library && slots.right.contains(at)).then_some(Part::Main));
        if let Some(part) = clicked.filter(|p| *p != Part::Main || order == egui::Order::Background) {
            self.part = part;
            self.at = Some(at);
        }
    }
}

/// Whether a dialog is in front: nothing behind it gets a key.
pub(crate) fn dialog_in_front(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.top_modal_layer().is_some())
}

/// The function keys that work everywhere, Home included, taken before the drawing engine sees them
/// (it has its own use for each): F12 shows Home or goes back to the project, F10 opens or closes
/// the Agent panel, F1 opens Help (Home's Learn view, until guides open in ECAD), Ctrl+N, Ctrl+O, Ctrl+P and Ctrl+, are File's New
/// project, Open project and Print and the gear's Settings, Ctrl+Shift+S is Save As, and Ctrl+S says how the work is kept. While
/// Settings or a dialog is shown they do nothing, but for the key that stops the agent.
pub(crate) fn function_keys(t: &mut App, ctx: &egui::Context) {
    let is_free = !t.shell.settings_open && !dialog_in_front(ctx);
    // Taken also where it does nothing, so that no later reader acts on it.
    let take = |id: &str| keymap::take(ctx, id) && is_free;
    if take("home") && t.project_open() {
        let shown = t.home_shown();
        t.walks();
        t.set_home(!shown);
    }
    if take("agent_panel") && t.project_open() {
        t.set_home(false);
        let open = t.agent_panel_open();
        t.set_agent_panel(!open);
    }
    if keymap::take(ctx, "agent_control") && crate::agent::control_bar::shown(&t.agent) {
        t.agent_control_toggle();
    }
    if take("help") {
        t.open_help();
    }
    let (new, open, settings, print) = (take("new_project"), take("open_project"), take("settings"), take("print"));
    let save_as = t.project_open() && take("save_as");
    if new {
        t.ask_new_project();
    } else if open {
        t.panel_action(crate::pages::project_panel::Action::OpenProject);
    } else if settings {
        t.walks();
        t.open_settings_where_left();
    } else if print {
        t.open_print_here();
    } else if save_as {
        t.request_save_as();
    }
    // A press out of habit is answered; nothing is written.
    if take("saving") {
        t.say_saving(ctx);
    }
}

/// Take the shell's keys from this frame's input and act on them.
pub(crate) fn handle(t: &mut App, ctx: &egui::Context, slots: &Slots) {
    drop_held(ctx);
    let of = (t.shell.state.workspace, t.shell.state.workspace.shows_page(t.shell.state.tab()));
    t.shell.active.follow(ctx, slots, of);
    t.panel.history.clicked = t.shell.active.at;
    // A tool that is started has the page for its answers, wherever it was started from.
    if t.cad.session.prompting() && t.page_in_main() {
        t.shell.active.part = Part::Main;
    }
    // Ctrl+Tab and Ctrl+Shift+Tab step the drawings; the page window shows one page and the
    // Project panel picks it, so they do nothing here (a dropped drawing must not take the page's place).
    let take_tab = |m: Modifiers| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(m, Key::Tab)));
    take_tab(Modifiers::CTRL | Modifiers::SHIFT);
    take_tab(Modifiers::CTRL);
    // The search is closed by the key that opens it.
    if dialog_in_front(ctx) && !t.search.open {
        return;
    }
    let typing = ecad_canvas::view::framework::widget_has_keyboard(ctx);
    let is_free = !t.shell.settings_open && !dialog_in_front(ctx);
    for (i, id) in WORKSPACE_KEYS.into_iter().enumerate() {
        if keymap::take(ctx, id)
            && is_free
            && let Some(w) = Workspace::from_index(i)
        {
            t.choose_workspace(w);
        }
    }
    if keymap::take(ctx, "commands_panel") && is_free {
        t.toggle_text_panel();
    }
    // Every check of the project, from any tab.
    if t.project.is_some() && keymap::take(ctx, "check.checks") && is_free {
        t.show_checks();
    }
    // From check to check wherever one shows: a page in Draw, a panel's page, or a list.
    for (id, forward) in [("check.next", true), ("check.previous", false)] {
        if keymap::take(ctx, id) && is_free {
            t.step_check(forward);
        }
    }
    if keymap::take(ctx, "search") && !t.shell.settings_open {
        // Search pages, tags, symbols and actions.
        t.search.open = !t.search.open;
        t.search.focus = t.search.open;
    }
    if t.project.is_some() && keymap::take(ctx, "text.find") && is_free {
        t.open_find_text();
    }
    // In a list of locations or functions its own keys come first: Alt+Left and Alt+Right move the picked entry there.
    t.structure_keys(ctx);
    if keymap::take(ctx, "back") && is_free {
        t.go_back(false);
    }
    if keymap::take(ctx, "forward") && is_free {
        t.go_back(true);
    }
    // Undo and redo in every workspace, also while a table has the keys (a Potentials or Cables cell just typed):
    // only a text box keeps Ctrl+Z for its own text. Settings has them before this ([`settings_keys`]).
    if t.project.is_some() && !dialog_in_front(ctx) && !text_box_has_keyboard(ctx) && !(steps_a_draft(t) && t.shell.active.part == Part::Main) {
        history_keys(t, ctx);
    }
    // Delete and Duplicate act on the row picked in a list, also while its table has the keys.
    if !t.shell.state.workspace.shows_page(t.shell.state.tab()) && t.project.is_some() && list_has_keys(t, ctx) {
        crate::shell::ribbon::run_row_keys(t, ctx);
        if t.strips_shown() && t.terminal_row_picked().is_some() && t.cad.take_copy() {
            t.copy_terminals();
        }
        if t.strips_shown()
            && let Some(text) = t.cad.take_pasted_text(ctx)
        {
            t.paste_terminals(text);
        }
    }
    if typing {
        return;
    }
    // The builder's keys (its tools, the draft's undo and redo) while it was clicked last, before the page view's hidden
    // frame can take Ctrl+Z or Ctrl+Y for the project.
    if is_free
        && t.shell.active.part == Part::Main
        && t.symbol_shown().is_some()
        && let Some(b) = t.library.builder.as_mut()
    {
        b.keys(ctx);
        fit_keys(t, ctx);
        return;
    }
    if is_free && t.title_block_tab_shown() {
        let is_active = title_block_active(t);
        if is_active {
            t.library.tb.keys(ctx);
        }
        t.library.tb.view_keys(ctx);
        if is_active {
            return;
        }
    }
    let draw = t.shell.state.workspace.shows_page(t.shell.state.tab());
    if draw && keymap::take(ctx, "page_prev") {
        t.step_page(false);
    }
    if draw && keymap::take(ctx, "page_next") {
        t.step_page(true);
    }
    // The page's own keys, only while it is on the screen: the empty screen and Panels ▸ Manage take those that open a page.
    let page = t.canvas_active() && is_free;
    if page {
        t.search_keys(ctx);
    }
    let prompting = t.cad.session.prompting();
    if page
        && !prompting
        && let Some(c) = keymap::take_chord(ctx, "zoom_selection")
    {
        drop_chord(ctx, c);
        t.zoom_to_selection();
    }
    // Space changes Terminal between one and a line, unless it ends an answer being typed.
    if page && t.terminal_running() && t.cad.cmd.at_rest() && take_exact(ctx, Modifiers::NONE, Key::Space) {
        drop_typed(ctx, ' ');
        t.terminal_turns();
    }
    // F turns Multi-wire's corners the other way, at once; it fits the sheet again after.
    if page && t.wire_set_running() && !prompt_takes(t, 'F') && take_exact(ctx, Modifiers::NONE, Key::F) {
        drop_typed(ctx, 'F');
        t.wire_set_turns();
    }
    // F fits the whole sheet (frame and title block), unless a running prompt takes the letter.
    if page
        && !(prompting && keymap::first("fit").and_then(|c| c.typed_letter()).is_some_and(|l| prompt_takes(t, l)))
        && let Some(c) = keymap::take_chord(ctx, "fit")
    {
        drop_chord(ctx, c);
        t.fit_sheet();
    }
    // A circuit is worked there and nothing is drawn: no tool has its key, and Escape closes what is open over the page.
    if t.simulation_shown() {
        if draw && escape_pressed(ctx) {
            t.simulation_escape();
        }
        if draw && is_free {
            side_keys(t, ctx);
        }
        return;
    }
    if page {
        action_keys(t, ctx, prompting);
        if !prompting && t.shell.tools.wheel.is_none() {
            crate::shell::ribbon::run_keyed(t, ctx);
        }
    }
    if !draw || !is_free {
        return;
    }
    let panel = t.on_panel_page();
    if prompting && page {
        // Pressed again while its group's tool prompts: the next tool of the group, unless the
        // prompt takes that letter (typed text, or a keyword starting with it).
        for (gi, g) in crate::shell::tool_strip::GROUPS.iter().enumerate().filter(|(_, g)| g.group.on_strip(panel)) {
            let Some(bind) = g.bind else { continue };
            let letter = keymap::first(bind).and_then(|c| c.typed_letter());
            if t.group_tool_running(gi)
                && !letter.is_some_and(|l| prompt_takes(t, l))
                && let Some(c) = keymap::take_chord(ctx, bind)
            {
                drop_chord(ctx, c);
                t.group_key(bind);
            }
        }
    } else {
        for g in crate::shell::tool_strip::GROUPS.iter().filter(|g| page && g.group.on_strip(panel)) {
            if let Some(bind) = g.bind
                && let Some(c) = keymap::take_chord(ctx, bind)
            {
                // The tool's prompt starts this frame: the letter is not typed into it.
                drop_chord(ctx, c);
                t.group_key(bind);
            }
        }
        side_keys(t, ctx);
        // Measuring works from every tab, on every page.
        for id in ["measure.distance", "measure.area"] {
            if page && let Some(c) = keymap::take_chord(ctx, id) {
                drop_chord(ctx, c);
                t.ribbon_run(crate::commands::ribbon::Run::Action(id));
            }
        }
        // Of a panel at a side, Esc is its own.
        if !page {
            return;
        }
        // Esc while idle: close the wheel or a flyout, clear the selection (the page view's command
        // line hears no idle keys in the shell).
        if escape_pressed(ctx) {
            t.shell.tools.flyout = None;
            if !t.cad.session.selection().is_empty() {
                t.cad.session.set_selection(Vec::new());
            }
        }
    }
}

/// Fit and Zoom to selection by their keys, over a drawing that is no page and has a canvas session.
fn fit_keys(t: &mut App, ctx: &egui::Context) {
    if t.canvas_shown().is_none() {
        return;
    }
    if keymap::take(ctx, "zoom_selection") {
        t.zoom_to_selection();
    }
    if keymap::take(ctx, "fit") {
        t.fit_sheet();
    }
}

/// The keys that fold or open the cards of a side.
fn side_keys(t: &mut App, ctx: &egui::Context) {
    for (id, side) in [("panels_left", Column::Left), ("panels_right", Column::Right)] {
        if let Some(c) = keymap::take_chord(ctx, id) {
            drop_chord(ctx, c);
            t.toggle_side(side);
        }
    }
}

/// Whether a text box has the keyboard (its own Ctrl+Z undoes its text). A focused table or the drawing is not one.
pub(crate) fn text_box_has_keyboard(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::text_edit::TextEditState::load(ctx, id).is_some())
}

/// Whether a list shown takes the row keys: not while text is typed, a prompt runs, a menu, Settings or a dialog is in front,
/// or something beside the list was clicked last.
fn list_has_keys(t: &App, ctx: &egui::Context) -> bool {
    t.shell.active.part == Part::Main
        && !t.shell.settings_open
        && !egui::Popup::is_any_open(ctx)
        && !text_box_has_keyboard(ctx)
        && !t.cad.session.prompting()
        && !dialog_in_front(ctx)
}

/// Whether Undo and Redo are of a draft in the Library: the symbol that is drawn, or a title block that can be changed while it
/// was clicked last, not the list of them.
pub(crate) fn steps_a_draft(t: &App) -> bool {
    if t.shell.settings_open || t.home_shown() {
        return false;
    }
    let of_block = || t.title_block_tab_shown() && title_block_active(t) && t.library.tb.draft.as_ref().is_some_and(|d| !d.builtin);
    t.symbol_shown().is_some() || of_block()
}

/// Whether the open title block was clicked last, or what is asked about it at the right, and not the list of them.
fn title_block_active(t: &App) -> bool {
    let of_it = |at| t.library.tb.is_at(at) || t.shell.slots.as_ref().is_some_and(|s| s.right.contains(at));
    t.library.tb.draft.is_some() && t.shell.active.part == Part::Main && t.shell.active.at.is_none_or(of_it)
}

/// Undo and redo (by default Ctrl+Z, and Ctrl+Y or Ctrl+Shift+Z), in every workspace. They work while a tool runs (as
/// a drawing program does: inside LINE, Ctrl+Z takes back a segment). A change made on another screen is asked about first
/// ([`crate::shell::undoing`]).
fn history_keys(t: &mut App, ctx: &egui::Context) {
    for k in [ActionKey::CtrlZ, ActionKey::CtrlY] {
        if keymap::take(ctx, k.bind_id()) {
            t.press_step(k == ActionKey::CtrlZ);
        }
    }
}

/// Undo and redo in Settings, which change the project too: read before Settings draws. A text box keeps its own undo, a dialog
/// has the keys, and a key that is waited for is the new shortcut.
pub(crate) fn settings_keys(t: &mut App, ctx: &egui::Context) {
    let is_free = !dialog_in_front(ctx) && !text_box_has_keyboard(ctx) && !crate::settings::later::capturing(ctx);
    if t.shell.settings_open && t.project.is_some() && is_free {
        history_keys(t, ctx);
    }
}

/// The action table's other keys, while the page has the keys: they act on the selection with nothing prompting.
fn action_keys(t: &mut App, ctx: &egui::Context, prompting: bool) {
    if prompting || t.shell.tools.wheel.is_some() {
        return;
    }
    for k in [ActionKey::CtrlC, ActionKey::CtrlV, ActionKey::CtrlD, ActionKey::Delete, ActionKey::F2, ActionKey::R, ActionKey::X] {
        let Some(a) = actions::on_key(k) else { continue };
        let selection = !t.cad.session.selection().is_empty();
        // Paste needs no selection; the rest act on it.
        let wanted = k == ActionKey::CtrlV || selection;
        // F2 with nothing selected says what it needs rather than doing nothing.
        if k == ActionKey::F2 && !selection && keymap::take(ctx, k.bind_id()) {
            t.refuse(crate::text::label(a.label), tr!("shell.keys.select_a_device_first_f2_edits").to_string(), None);
            continue;
        }
        // Backspace deletes too on macOS.
        let mac_delete =
            k == ActionKey::Delete && ctx.os() == egui::os::OperatingSystem::Mac && wanted && take_exact(ctx, Modifiers::NONE, Key::Backspace);
        let pressed = if wanted { keymap::take_chord(ctx, k.bind_id()) } else { None };
        if pressed.is_none() && !mac_delete {
            continue;
        }
        // A single-letter key is not also typed into the prompt it starts (R, X).
        if let Some(c) = pressed {
            drop_chord(ctx, c);
        }
        let target = t.target_from_selection();
        // F2 edits a device's tag: anything else selected (a wire, a text) is told so, and no
        // device picking starts.
        if k == ActionKey::F2 && target.as_ref().is_none_or(|x| x.kind != ecad_electrical::devices::kinds::ObjectKind::Device) {
            t.refuse(crate::text::label(a.label), tr!("shell.keys.select_a_device_first_f2_edits").to_string(), target.as_ref());
            continue;
        }
        match t.run_action(a, target.as_ref(), None) {
            Err(why) => t.refuse(crate::text::label(a.label), why.to_string(), target.as_ref()),
            Ok(()) if k == ActionKey::F2 => go_to_tag(t),
            Ok(()) => {}
        }
    }
}

/// F2 edits the selected device's tag: when its properties form has the device and asks which
/// property to change, answer Tag, so the prompt asks for the new tag at once.
fn go_to_tag(t: &mut App) {
    const TAG: &str = "Tag";
    if t.cad.session.current_prompt().is_some_and(|p| p.keywords.iter().any(|k| k == TAG)) {
        let _ = t.cad.session.input(ecad_canvas::Input::Keyword(TAG.into()));
    }
}

/// Drop the text `c` types, if it types any (a plain single-character key): a shell key that acted on it must not also
/// type it into the prompt it starts.
fn drop_chord(ctx: &egui::Context, c: keymap::Chord) {
    if let Some(l) = c.typed_letter() {
        drop_typed(ctx, l);
    }
}

/// Drop the text that pressing `letter` types (either case): a shell key that acted on it must not also type it into the
/// command line, the prompt or the search it starts. The text may come a frame after the key, and again while the key is
/// held, so the letter is dropped until the key is let go ([`drop_held`]).
pub(crate) fn drop_typed(ctx: &egui::Context, letter: char) {
    let released = ctx.input_mut(|i| {
        i.events.retain(|e| !types(e, letter));
        i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: false, .. } if is_letter(*key, letter)))
    });
    if !released {
        ctx.data_mut(|d| d.insert_temp(held_id(), letter));
    }
}

/// Drop what the letter of the last [`drop_typed`] still types while its key is down.
fn drop_held(ctx: &egui::Context) {
    let Some(letter) = ctx.data(|d| d.get_temp::<char>(held_id())) else { return };
    let mut held = true;
    ctx.input_mut(|i| {
        i.events.retain(|e| {
            if let egui::Event::Key { key, pressed, repeat, .. } = e
                && is_letter(*key, letter)
            {
                held &= *pressed && *repeat;
                return !held;
            }
            !(held && types(e, letter))
        });
    });
    if !held {
        ctx.data_mut(|d| d.remove::<char>(held_id()));
    }
}

fn held_id() -> egui::Id {
    egui::Id::unique("ecad.shell.keys.held")
}

fn is_letter(key: Key, letter: char) -> bool {
    key.name().eq_ignore_ascii_case(letter.encode_utf8(&mut [0; 4]))
}

/// Whether `e` types `letter`, in either case.
fn types(e: &egui::Event, letter: char) -> bool {
    let (egui::Event::Text(t) | egui::Event::Ime(egui::ImeEvent::Commit(t))) = e else { return false };
    t.eq_ignore_ascii_case(letter.encode_utf8(&mut [0; 4]))
}

/// Take `k` pressed with exactly modifiers `m` (Ctrl/Cmd, Shift and Alt as given), once.
///
/// egui's `consume_shortcut` matches logically: it ignores an extra Shift, so Ctrl+Z would also
/// take Ctrl+Shift+Z (redo), Ctrl+C Ctrl+Shift+C (copy with base point) and R a
/// Shift+R. This check keeps those chords for what they are.
pub(crate) fn take_exact(ctx: &egui::Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| {
        let Some(at) = i.events.iter().position(|e| {
            matches!(e, egui::Event::Key { key, pressed: true, modifiers, .. }
                if *key == k && modifiers.command == m.command && modifiers.shift == m.shift && modifiers.alt == m.alt)
        }) else {
            return false;
        };
        i.events.remove(at);
        true
    })
}

/// Whether the running command's prompt would take `letter`: it accepts text, or one of its
/// keywords starts with it.
pub(crate) fn prompt_takes(t: &App, letter: char) -> bool {
    t.cad
        .session
        .current_prompt()
        .is_some_and(|p| p.accept.text || p.keywords.iter().any(|k| k.chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&letter))))
}
