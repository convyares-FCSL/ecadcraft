//! Settings, a place you visit: opened from the
//! project name menu, which shows as active while Settings is open, between the same top and
//! bottom bars as every other screen. A list on the left, the section's title and body on the
//! right. Esc or Back to Draw returns to where you were: the workspace, page and selection are
//! never touched while it is open; choosing a workspace in the top bar closes it too.
//!
//! The list: Back to Draw (Esc), the search ([`search`]), and sixteen pages in two halves ([`Half`]): **This project**, saved in
//! its file, and **This computer**, the person's own in every project. Settings opens at the page it was left at.
//!
//! What stands on which page is one table, [`lines`]: a line for each setting, with its plain name and what it changes.
//! [`page`] draws the pages made of lines. The others draw themselves: [`project`] (Project), [`standards`] (Standard, with
//! every default and where its value comes from), [`checks`] (which checks run, required fields and the names of fields),
//! [`user_fields`] (Your own fields), [`display`] (Look), [`drawing`] (Drawing), [`projects`] (Folders and copies), [`agent`]
//! (Agent) and [`later`] (Keys). [`carry`] saves those of the computer to a file and takes them in. [`pages`] (page types) and the tables of [`style_catalogues`] open from a line.

pub mod agent;
pub mod carry;
pub mod checks;
pub mod connector_types;
pub mod cover;
pub mod custom_type;
pub mod designations;
pub(crate) mod display;
pub mod drawing;
pub mod frames;
pub(crate) mod later;
mod leave;
pub mod lines;
pub mod page;
pub mod pages;
pub mod potential_wire;
pub mod potentials;
pub mod power_groups;
pub(crate) mod project;
pub mod projects;
pub mod restore;
pub mod rev_scheme;
pub mod search;
pub mod sheet_edit;
mod sheet_picture;
pub mod sheets;
pub(crate) mod sheets_window;
pub mod standards;
pub mod standards_list;
pub mod strip_defaults;
pub mod style_catalogues;
pub mod tag_letters;
pub(crate) mod text_styles;
pub(crate) mod texts;
pub mod user_field_kinds;
pub mod user_fields;
pub mod wire_types;

use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{Workspace, bar};

/// The back arrow, the key cap beside it, and the scope pill's width.
const BACK_ARROW: f32 = 14.0;
const KEYCAP: egui::Vec2 = egui::vec2(28.0, 18.0);
const SCOPE_PILL_W: f32 = 118.0;

/// A row of the list: its height, its icon and how far in its words start; and the height of a half's heading.
const ROW_H: f32 = 28.0;
const ICON: f32 = 15.0;
const TEXT_IN: f32 = 24.0;
const HALF_H: f32 = 42.0;

/// Accessible labels.
pub const TITLE: &str = "SETTINGS";
/// Back to Draw (Esc): closes Settings.
pub const CLOSE: &str = "Close Settings";
/// The standard, as shown everywhere until named standards.
pub const STANDARD: &str = "IEC (built in)";
/// The list's width at 1920 × 1080.
pub(crate) const LIST_W: f32 = 232.0;
/// The title row's height.
pub(crate) const HEAD_H: f32 = 64.0;

/// A page of Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Section {
    /// The details of the project, its functions and locations, and its logo.
    #[default]
    Project,
    /// Which standard the project starts from, and every default with where its value comes from.
    Standard,
    /// The sheet and its frame, references, contact tables, page types and the cover.
    Sheets,
    /// The kinds of text and how tags are written.
    Text,
    /// Wire numbers, labels and colours, and how cables are drawn.
    Wires,
    /// Terminal strips, their plan, and connectors.
    Terminals,
    Plc,
    /// Enclosures, heat and the ratings of wires.
    Panel,
    /// Revisions, dates, the parts list, report tables and printing.
    Lists,
    /// Which checks run, and which fields must be filled in.
    Checks,
    /// The names of your own fields.
    Fields,
    /// Language, themes and long lists.
    Look,
    /// What happens as you draw.
    Drawing,
    /// Where projects and their daily copies go.
    Folders,
    Agent,
    Keys,
}

/// A half of the list, under a heading that says where its settings are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Half {
    /// Saved in the project's file.
    Project,
    /// The person's own, in every project.
    Computer,
}

impl Half {
    /// The halves, in display order.
    pub const ALL: [Half; 2] = [Half::Project, Half::Computer];

    /// The heading's words.
    pub fn label(self) -> &'static str {
        match self {
            Half::Project => tr!("connectors.builder.this_project"),
            Half::Computer => tr!("settings.group.this_computer"),
        }
    }

    /// Where its settings are kept.
    pub fn what(self) -> &'static str {
        match self {
            Half::Project => tr!("settings.half.this_project.what"),
            Half::Computer => tr!("settings.half.this_computer.what"),
        }
    }

    /// Its pages, in display order.
    pub fn sections(self) -> &'static [Section] {
        let (project, computer) = Section::ALL.split_at(11);
        match self {
            Half::Project => project,
            Half::Computer => computer,
        }
    }
}

impl Section {
    /// Every page, in display order: those of the project, then those of the computer.
    pub const ALL: [Section; 16] = [
        Section::Project,
        Section::Standard,
        Section::Sheets,
        Section::Text,
        Section::Wires,
        Section::Terminals,
        Section::Plc,
        Section::Panel,
        Section::Lists,
        Section::Checks,
        Section::Fields,
        Section::Look,
        Section::Drawing,
        Section::Folders,
        Section::Agent,
        Section::Keys,
    ];

    /// The page called `name` ([`Section::name`]).
    pub fn by_name(name: &str) -> Option<Section> {
        Section::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The half the page is in.
    pub fn half(self) -> Half {
        if Half::Project.sections().contains(&self) { Half::Project } else { Half::Computer }
    }

    /// The words in the list and the title.
    pub fn label(self) -> &'static str {
        match self {
            Section::Project => tr!("inspector.checks_tab.project"),
            Section::Standard => tr!("library.browser.standard"),
            Section::Sheets => tr!("settings.page.sheets"),
            Section::Text => tr!("settings.page.text"),
            Section::Wires => tr!("shell.home.guide_wires"),
            Section::Terminals => tr!("settings.topic.terminals_and_connectors"),
            Section::Plc => tr!("shell.workspace.plc_tab"),
            Section::Panel => tr!("settings.page.panel"),
            Section::Lists => tr!("settings.page.lists"),
            Section::Checks => tr!("cables.list.checks"),
            Section::Fields => tr!("settings.page.fields"),
            Section::Look => tr!("commands.ribbon.look"),
            Section::Drawing => tr!("shell.home.guide_drawing"),
            Section::Folders => tr!("settings.page.folders"),
            Section::Agent => tr!("widgets.tokens.icon.agent"),
            Section::Keys => tr!("settings.later.keys"),
        }
    }

    /// The line beside the title: what the page is for.
    pub fn about(self) -> &'static str {
        match self {
            Section::Project => tr!("settings.what_the_project_is_and_who"),
            Section::Standard => tr!("settings.page.standard.about"),
            Section::Sheets => tr!("settings.page.sheets.about"),
            Section::Text => tr!("settings.page.text.about"),
            Section::Wires => tr!("settings.topic.wires_about"),
            Section::Terminals => tr!("settings.topic.terminals_about"),
            Section::Plc => tr!("settings.topic.plc_about"),
            Section::Panel => tr!("settings.page.panel.about"),
            Section::Lists => tr!("settings.page.lists.about"),
            Section::Checks => tr!("settings.checks.about"),
            Section::Fields => tr!("settings.user_fields.about"),
            Section::Look => tr!("settings.how_ecadcraft_looks_on_this_computer"),
            Section::Drawing => tr!("settings.page.drawing.about"),
            Section::Folders => tr!("settings.projects.about"),
            Section::Agent => tr!("settings.whether_an_agent_may_read_this"),
            Section::Keys => tr!("settings.the_keys_on_this_computer"),
        }
    }

    /// The list item's stable id (its author id).
    pub fn name(self) -> &'static str {
        match self {
            Section::Project => "settings.project",
            Section::Standard => "settings.standard",
            Section::Sheets => "settings.sheets",
            Section::Text => "settings.text",
            Section::Wires => "settings.wires",
            Section::Terminals => "settings.terminals",
            Section::Plc => "settings.plc",
            Section::Panel => "settings.panel",
            Section::Lists => "settings.lists",
            Section::Checks => "settings.checks",
            Section::Fields => "settings.fields",
            Section::Look => "settings.look",
            Section::Drawing => "settings.drawing",
            Section::Folders => "settings.folders",
            Section::Agent => "settings.agent",
            Section::Keys => "settings.keys",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Section::Project => Icon::Book,
            Section::Standard => Icon::Grid,
            Section::Sheets => Icon::Pages,
            Section::Text => Icon::Text,
            Section::Wires => Icon::WireBend,
            Section::Terminals => Icon::TerminalBlockPin,
            Section::Plc => Icon::Plc,
            Section::Panel => Icon::Rectangle,
            Section::Lists => Icon::WorkspaceLists,
            Section::Checks => Icon::Checks,
            Section::Fields => Icon::Edit,
            Section::Look => Icon::Sun,
            Section::Drawing => Icon::Pencil,
            Section::Folders => Icon::Folder,
            Section::Agent => Icon::Agent,
            Section::Keys => Icon::Properties,
        }
    }
}

/// Settings' state, kept while it is closed (the section, the Standard page's views) and the
/// inspector's rows ([`crate::inspector`]).
#[derive(Debug, Default)]
pub struct Settings {
    pub section: Section,
    /// What is typed in the list's search.
    pub search: String,
    /// The pages made of lines: what is typed, unfolded and in view.
    pub page: page::PageView,
    /// Terminals and connectors' strip defaults being typed.
    pub strip_defaults: strip_defaults::StripDefaultsView,
    /// The diversity groups being typed.
    pub power_groups: power_groups::PowerGroupsView,
    pub standards: standards::StandardsView,
    /// Sheets' frames.
    pub(crate) frames: Box<frames::FramesView>,
    /// Page types' table.
    pub pages: pages::PagesView,
    /// The right panel's Page tab on a generated page.
    pub page_tab: crate::inspector::page::PageTab,
    /// The right panel on a panel layout page.
    pub panel_tab: crate::inspector::panel_page::PanelTab,
    /// The Page card's section for a page's background drawing.
    pub background: crate::inspector::background::BackgroundTab,
    /// What the last step of the link to 3D did, or why it could not.
    pub link_3d: crate::panels::three_d::LinkSaid,
    /// The Device card on an image picked on the page.
    pub images_tab: crate::inspector::images::ImagesTab,
    pub text_tab: crate::inspector::texts::TextTab,
    /// The Device card on picked shapes.
    pub shape_tab: crate::inspector::shapes::ShapeTab,
    pub inspector: crate::inspector::Inspector,
    /// The workspace Settings was opened over: choosing another in the top bar closes it.
    pub over: Option<Workspace>,
    /// A text box had the keyboard when the last frame ended: this frame's Esc is the box's (egui has already taken
    /// its focus when Settings reads the key).
    pub(crate) typing: bool,
    /// The text box that had the keyboard at the end of the last frame, on a page with the project's own fields.
    pub(crate) typed_in: Option<egui::Id>,
    /// Wiring ▸ Potentials' table.
    pub potentials: potentials::Potentials,
    /// Wiring ▸ Wire types.
    pub wire_types: Box<wire_types::WireTypes>,
    /// Project info's picture of the title block.
    pub(crate) title_block: crate::title_blocks::picture::Picture,
    /// Checks' field table.
    pub checks: checks::ChecksView,
    /// Agent's folders and list.
    pub agent: agent::AgentPage,
    /// Your own settings in a file.
    pub own: carry::OwnFile,
    /// The key whose row Keys turns to: what the search found.
    pub(crate) key_row: Option<&'static str>,
    /// User fields' names being typed.
    pub user_fields: user_fields::UserFieldsView,
}

impl App {
    /// Open Settings at `section`.
    pub fn open_settings(&mut self, section: Section) {
        page::leave(self);
        self.settings.section = section;
        self.settings.over = Some(self.shell.state.workspace);
        self.shell.settings_open = true;
    }

    /// Open Settings from the title bar or Home, at the page it was left at. With no project open, a page of the project gives
    /// way to Look.
    pub fn open_settings_where_left(&mut self) {
        let last = Section::by_name(&self.shell.state.settings_section).unwrap_or_default();
        self.open_settings(if self.project_open() || last.half() == Half::Computer { last } else { Section::Look });
    }

    /// Open Settings ▸ Standard with the default `key` shown in the full list (an origin, the status bar).
    pub fn open_standard(&mut self, key: Option<&str>) {
        self.open_settings(Section::Standard);
        if let Some(k) = key {
            self.settings.standards.focus_key(k);
        }
    }

    /// Open the table of a kind of style or type, on the page that holds it. Wire types have their own tab, and open there.
    pub fn open_catalogue(&mut self, word: ecad_model::StyleCatalogue) {
        match lines::catalogue(word) {
            Some(line) => self.open_line(line, None),
            None if word == ecad_model::StyleCatalogue::Wire => self.open_wire_types(),
            None => self.open_standard(None),
        }
    }

    /// Go to Wiring ▸ Potentials, where the potentials table is (leaving Settings).
    pub fn open_potentials(&mut self) {
        self.close_settings();
        self.set_home(false);
        self.set_workspace(crate::shell::Workspace::Wiring);
        self.shell.state.set_tab(crate::shell::Tab::Potentials);
    }

    /// Go to Wiring ▸ Potentials, with what feeds the potential called `name` ready to be typed.
    pub(crate) fn open_potentials_at_fed_by(&mut self, name: String) {
        self.open_potentials();
        (self.settings.potentials.pending, self.settings.potentials.to_fed_by) = (Some(name), true);
    }

    /// Close Settings: back to where you were. What is typed is written first.
    pub fn close_settings(&mut self) {
        page::leave(self);
        self.shell.settings_open = false;
        self.settings.over = None;
        self.settings.search.clear();
    }

    /// Back's words: `Back to Draw, page 2`, or the workspace Settings was opened over.
    pub fn settings_back_words(&self) -> String {
        let ws = self.settings.over.unwrap_or(Workspace::Draw);
        let page = self.panel.active.and_then(|a| self.panel.rows().iter().find(|r| r.id == a)).map(|r| r.number.clone());
        match (ws, page) {
            (Workspace::Draw, Some(n)) => tr!("settings.back_to_draw_page_n", n = n.to_string()),
            (w, _) => tr!("settings.back_to_w", w = w.label().to_string()),
        }
    }
}

/// Draw Settings when it is open: between the top and bottom bars, in the foreground, so the page
/// under it answers no hover ([`App::over_shown_page`]). Called before the shell's keys: Esc
/// closes it, and every other key is taken once Settings has drawn, so no key reaches the hidden
/// page.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.shell.settings_open {
        return;
    }
    // A workspace chosen in the top bar (last frame) leaves Settings.
    if t.settings.over.is_some_and(|w| w != t.shell.state.workspace) {
        t.close_settings();
        return;
    }
    let ctx = ui.ctx().clone();
    // Esc in a text box is the box's (it leaves it, putting back what was typed where the page does so); the next
    // Esc closes Settings. An open menu takes Esc too.
    let in_menu = egui::Popup::is_any_open(&ctx);
    if !later::capturing(&ctx) && !std::mem::take(&mut t.settings.typing) && !in_menu && crate::shell::keys::take_escape(&ctx) {
        t.close_settings();
        return;
    }
    // A floating panel over the workspace, the same size and frame as Home: the two screens that are
    // not a workspace look alike.
    let window = ctx.content_rect();
    let under = match t.shell.slots {
        Some(s) => Rect::from_min_max(pos2(window.left(), s.title_bar.bottom()), window.max),
        None => window,
    };
    let (part, most) = (crate::shell::home::PART, crate::shell::home::PANEL);
    let rect = Rect::from_center_size(under.center(), vec2(most.x.min(under.width() * part.x), most.y.min(under.height() * part.y)));
    let s = ecad_widgets::SHELL;
    let mut close = false;
    let back = t.settings_back_words();
    egui::Area::new(egui::Id::unique("ecad.settings")).fade_in(false).order(egui::Order::Foreground).fixed_pos(under.min).show(&ctx, |ui| {
        ui.set_min_size(under.size());
        ui.set_max_size(under.size());
        ui.painter().rect_filled(under, 0.0, ecad_widgets::color(ecad_widgets::dialog::SCRIM));
        // Swallow clicks and hovers on the ground: nothing under the overlay answers.
        let _ = ui.interact(under, egui::Id::unique("ecad.settings.ground"), egui::Sense::click_and_drag());
        let round = ecad_widgets::style::corner(ecad_widgets::tokens::radius::CARD);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(rect, round));
        ui.painter().rect(
            rect,
            round,
            ecad_widgets::color(s.bg),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
            egui::StrokeKind::Inside,
        );
        ui.interact(rect, egui::Id::unique("ecad.settings.panel"), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Dialog, true, crate::text::label(TITLE)));
        // Everything inside stays clear of the rounded frame.
        let rect = rect.shrink(ecad_widgets::tokens::line::HAIRLINE_PX + 1.0);
        ui.set_clip_rect(rect);
        let list = Rect::from_min_size(rect.min, vec2(LIST_W, rect.height()));
        ui.painter().rect_filled(list, 0.0, ecad_widgets::color(s.panel));
        ui.painter().vline(
            list.right() - 0.5,
            list.y_range(),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
        let (chosen, back_clicked) = list_ui(t, ui, list, &back);
        close |= back_clicked;
        if let Some(sec) = chosen.filter(|s| *s != t.settings.section) {
            page::leave(t);
            t.settings.section = sec;
        }
        let last = t.settings.section.name();
        if t.shell.state.settings_section != last {
            t.shell.state.settings_section = last.to_string();
        }
        // The title and what the section is for, over a hairline.
        let head = Rect::from_min_max(pos2(list.right(), rect.top()), pos2(rect.right(), rect.top() + HEAD_H));
        let sec = t.settings.section;
        let x = head.left() + space::XL + space::S;
        let y = head.center().y;
        let g = ui.painter().layout_no_wrap(
            sec.label().to_string(),
            ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::OBJECT.size),
            ecad_widgets::color(s.text),
        );
        let w = g.size().x;
        let h = g.size().y;
        ui.painter().galley(pos2(x, y - h / 2.0), g, ecad_widgets::color(s.text));
        ui.interact(Rect::from_min_size(pos2(x, y - h / 2.0), vec2(w, h)), egui::Id::unique("ecad.settings.title"), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, sec.label()));
        let right = restore_button(t, ui, head);
        let about = Rect::from_min_max(pos2(x + w + space::L, head.top()), pos2(right, head.bottom()));
        // On two lines at most where a longer language does not fit one, the second ending in an ellipsis.
        let ink = ecad_widgets::color(s.text_2);
        let mut job = egui::text::LayoutJob::single_section(
            sec.about().to_string(),
            egui::text::TextFormat { font_id: bar::font(ui, ui_type::BODY), color: ink, ..Default::default() },
        );
        job.wrap = egui::text::TextWrapping { max_width: about.width(), max_rows: 2, break_anywhere: false, overflow_character: Some('\u{2026}') };
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(about.left(), y + 2.0 - galley.size().y / 2.0), galley, ink);
        ui.painter().hline(
            head.x_range(),
            head.bottom() - 0.5,
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
        // Standard lays out its own columns edge to edge; the others sit in a padded body.
        let body = if sec == Section::Standard {
            Rect::from_min_max(pos2(head.left(), head.bottom()), rect.max)
        } else {
            let pad = space::XL + space::S;
            Rect::from_min_max(pos2(head.left() + pad, head.bottom() + space::XL), pos2(rect.right() - pad, rect.bottom() - space::L))
        };
        // Standard, Project, Checks, Your own fields, Keys and the pages of lines lay out to the body's height and scroll or page their own parts;
        // every other section scrolls as a whole, so its foot is reachable in a short window.
        let section = |t: &mut App, ui: &mut egui::Ui| match sec {
            Section::Project => project::show(t, ui),
            Section::Standard => standards::show(t, ui),
            Section::Sheets | Section::Text | Section::Wires | Section::Terminals | Section::Plc | Section::Panel | Section::Lists => {
                page::show(t, ui, sec);
            }
            Section::Checks => checks::show(t, ui),
            Section::Fields => user_fields::show(t, ui),
            Section::Look => display::show(t, ui),
            Section::Drawing => drawing::show(t, ui),
            Section::Folders => projects::show(t, ui),
            Section::Agent => agent::show(t, ui),
            Section::Keys => later::shortcuts(ui, &mut t.settings.key_row),
        };
        in_rect(ui, body, "ecad.settings.body", |ui| {
            if matches!(sec, Section::Standard | Section::Project | Section::Checks | Section::Fields | Section::Keys) || page::is_page(sec) {
                section(t, ui);
            } else {
                egui::ScrollArea::vertical().id_salt(("ecad.settings.scroll", sec.name())).auto_shrink([false, false]).show(ui, |ui| section(t, ui));
            }
        });
    });
    t.settings.typing = crate::shell::keys::text_box_has_keyboard(&ctx);
    // Settings' own fields and buttons have read this frame's keys. Take them now, so that the
    // shell's keys (Del, the tool letters, Ctrl+1–4…) and the page view, which run after this, never
    // act on the page hidden under Settings.
    ctx.input_mut(|i| {
        i.events
            .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)))
    });
    if close {
        t.close_settings();
    }
}

/// **Restore this page's defaults** at the right of the title row, on a page that has any; where the room left of it ends.
fn restore_button(t: &mut App, ui: &mut egui::Ui, head: Rect) -> f32 {
    let right = head.right() - space::XL;
    let sec = t.settings.section;
    // The keys are this computer's: they need no project, and there is nothing to restore until one is changed.
    let keys = sec == Section::Keys;
    if !keys && (!t.project_open() || restore::of(sec).is_none()) {
        return right;
    }
    let on = if keys { crate::shell::keymap::with(crate::shell::keymap::Keymap::is_any_changed) } else { t.writable() };
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    let at = Rect::from_min_max(pos2(head.center().x, head.top()), pos2(right, head.bottom()));
    let r = ui
        .scope_builder(egui::UiBuilder::new().max_rect(at).layout(layout), |ui| {
            let button = ecad_widgets::prim::Button::new(tr!("settings.keys.restore_page")).small();
            if keys && !on { ui.add(button.disabled(tr!("settings.keys.all_are_defaults"))) } else { ui.add_enabled(on, button) }
        })
        .inner;
    ecad_widgets::prim::author_id(&r, restore::RESTORE);
    let left = r.rect.left() - space::L;
    if keys {
        if on && r.clicked() {
            later::restore_all(ui.ctx());
        }
    } else if r.on_hover_text(if lines::tabs(sec).is_empty() { tr!("settings.restore.hover") } else { tr!("settings.restore.hover_tabs") }).clicked()
    {
        t.ask_restore(sec);
    }
    left
}

/// The list: Back to Draw, the search, and the pages under the heading of their half. Up and Down move the keyboard between
/// the pages and Enter opens one. Returns the page chosen and whether Back was clicked.
fn list_ui(t: &mut App, ui: &mut egui::Ui, list: Rect, back: &str) -> (Option<Section>, bool) {
    let s = ecad_widgets::SHELL;
    let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line));
    // Back to Draw (Esc). Its words wrap in the room left of the key cap, and the row grows for them.
    let text_x = list.left() + space::L + 20.0;
    let room = (list.right() - space::L - KEYCAP.x - space::S - text_x).max(0.0);
    let words = ui.painter().layout(back.to_string(), bar::font(ui, ui_type::BODY), ecad_widgets::color(s.text), room);
    let back_h = (words.size().y + space::S).max(ecad_widgets::tokens::size::ROW_GROUP);
    let back_r = Rect::from_min_size(list.min + vec2(0.0, space::S), vec2(list.width(), back_h));
    let br = ui.interact(back_r, egui::Id::unique("ecad.settings.back"), egui::Sense::click());
    br.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(CLOSE)));
    if br.hovered() {
        ui.painter().rect_filled(back_r.shrink2(vec2(space::XS, 0.0)), ecad_widgets::style::corner(4.0), ecad_widgets::color(s.hover));
    }
    let y = back_r.center().y;
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(list.left() + space::L + ecad_widgets::tokens::space::S, y), egui::Vec2::splat(BACK_ARROW)),
        Icon::ChevronLeft,
        ecad_widgets::color(s.text),
    );
    ui.painter().galley(pos2(text_x, y - words.size().y / 2.0), words, ecad_widgets::color(s.text));
    let cap = Rect::from_min_size(pos2(list.right() - space::L - KEYCAP.x, y - KEYCAP.y / 2.0), KEYCAP);
    ui.painter().rect_stroke(
        cap,
        ecad_widgets::style::corner(3.0),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        cap.center(),
        egui::Align2::CENTER_CENTER,
        tr!("commands.actions.esc"),
        bar::font(ui, ui_type::CAPTION),
        ecad_widgets::color(s.text_2),
    );
    let mut yy = back_r.bottom() + space::S;
    ui.painter().hline(list.x_range(), yy - 0.5, line);
    yy += space::S;
    let mut chosen = None;
    // The search, and in place of the list what it finds.
    let find = Rect::from_min_size(pos2(list.left() + space::L, yy), vec2(list.width() - 2.0 * space::L, search::HEIGHT));
    let mut found = search::entry(t, ui, find);
    yy = find.bottom() + space::S;
    if !t.settings.search.trim().is_empty() {
        let rest = Rect::from_min_max(pos2(list.left(), yy), pos2(list.right() - 1.0, list.bottom()));
        found = found.or(search::results(t, ui, rest));
        if let Some(f) = found {
            t.open_found(f);
        }
        return (None, br.clicked());
    }
    let current = t.settings.section;
    let rest = Rect::from_min_max(pos2(list.left(), yy), pos2(list.right() - 1.0, list.bottom()));
    in_rect(ui, rest, "ecad.settings.list", |ui| {
        // A short window scrolls the list, so that the last page is reached.
        egui::ScrollArea::vertical().id_salt("ecad.settings.list.scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut rows = Vec::new();
            for half in Half::ALL {
                heading(ui, half);
                for sec in half.sections() {
                    let resp = item_row(ui, *sec, current == *sec);
                    if resp.clicked() {
                        chosen = Some(*sec);
                    }
                    rows.push(resp);
                }
            }
            // The keys on the focused row: egui's own arrow moves are held off it, so the arrows walk the list.
            let Some(at) = rows.iter().position(egui::Response::has_focus) else { return };
            let arrows = egui::EventFilter { vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(rows[at].id, arrows));
            let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
            let to = if down { rows.get(at + 1) } else { at.checked_sub(1).filter(|_| up).and_then(|i| rows.get(i)) };
            if let Some(r) = to {
                r.request_focus();
                r.scroll_to_me(None);
            }
        });
    });
    (chosen, br.clicked())
}

/// The heading of `half`: its name, and where its settings are kept.
fn heading(ui: &mut egui::Ui, half: Half) {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), HALF_H), egui::Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{}, {}", half.label(), half.what())));
    let x = r.left() + space::L;
    bar::text_at(ui, x, r.top() + HALF_H * 0.36, half.label(), ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
    bar::text_at(ui, x, r.top() + HALF_H * 0.74, half.what(), ui_type::SMALL, ecad_widgets::color(s.text_3));
}

/// A page's row of the list.
fn item_row(ui: &mut egui::Ui, sec: Section, on: bool) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, sec.label()));
    ecad_widgets::prim::author_id(&resp, sec.name());
    if on {
        ecad_widgets::prim::picked(ui.painter(), r, 0.0);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
    }
    let x = r.left() + space::L;
    let ink = ecad_widgets::color(if on { s.text } else { s.text_2 });
    ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(pos2(x + ICON / 2.0, r.center().y), egui::Vec2::splat(ICON)), sec.icon(), ink);
    // A page's name longer than the list is wide ends in an ellipsis, and the whole of it is its tooltip.
    let x = x + TEXT_IN;
    let mut job = egui::text::LayoutJob::simple_singleline(sec.label().to_string(), bar::font(ui, ui_type::BODY), ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.right() - space::M - x);
    let words = ui.painter().layout_job(job);
    let resp = if words.elided { resp.on_hover_text(sec.label()) } else { resp };
    ui.painter().galley(pos2(x, r.center().y - words.size().y / 2.0), words, ink);
    if resp.has_focus() {
        focus_ring(ui, r);
    }
    resp
}

/// The keyboard's place in the list: an accent outline inside the row.
fn focus_ring(ui: &egui::Ui, r: Rect) {
    ui.painter().rect_stroke(
        r.shrink2(vec2(space::XS, ecad_widgets::tokens::line::HAIRLINE_PX)),
        ecad_widgets::style::corner(4.0),
        egui::Stroke::new(ecad_widgets::tokens::line::FOCUS_RING_PX, ecad_widgets::color(ecad_widgets::SHELL.accent)),
        egui::StrokeKind::Inside,
    );
}

/// A child `Ui` filling `rect`.
pub(crate) fn in_rect<R>(ui: &mut egui::Ui, rect: Rect, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        add(ui)
    })
    .inner
}

/// A card: a panel-coloured box with its title over a hairline and the contents
/// under it. `right` draws at the title row's right end.
pub(crate) fn card<R>(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let s = ecad_widgets::SHELL;
    egui::Frame::new()
        .fill(ecad_widgets::color(s.panel))
        .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)))
        .corner_radius(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().min.y;
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ecad_widgets::tokens::size::PANEL_HEADER),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add_space(space::L);
                    ui.label(egui::RichText::new(title).strong().color(ecad_widgets::color(s.text)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(space::L);
                        right(ui);
                    });
                },
            );
            ui.painter().hline(
                ui.max_rect().x_range(),
                top + 40.0,
                egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
            );
            ui.add_space(space::M);
            egui::Frame::new()
                .inner_margin(egui::Margin { left: space::L as i8, right: space::L as i8, top: 0, bottom: space::L as i8 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add(ui)
                })
                .inner
        })
        .inner
}

/// One labelled row in a card: the label at the left in grey, then the contents.
pub(crate) fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let s = ecad_widgets::SHELL;
    ui.horizontal(|ui| {
        // A longer label (another language) wraps onto more lines in its column, and the row grows to hold them.
        let room = SCOPE_PILL_W - space::S;
        let g = ui.painter().layout(label.to_string(), bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_2), room);
        let (r, _) = ui.allocate_exact_size(vec2(SCOPE_PILL_W, g.size().y.max(ecad_widgets::tokens::size::CONTROL)), egui::Sense::hover());
        ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, ecad_widgets::color(s.text_2));
        add(ui)
    })
    .inner
}

/// A button's stable id (its author id), chained; the button is named by its own words.
pub(crate) trait AuthorId {
    fn with_author_id(self, id: &str) -> Self;
}

impl AuthorId for egui::Response {
    fn with_author_id(self, id: &str) -> Self {
        ecad_widgets::prim::author_id(&self, id);
        self
    }
}
