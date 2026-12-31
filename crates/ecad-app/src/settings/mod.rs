//! Settings, a place you visit: opened from the
//! project name menu, which shows as active while Settings is open, between the same top and
//! bottom bars as every other screen. A list on the left, the section's title and body on the
//! right. Esc or Back to Draw returns to where you were: the workspace, page and selection are
//! never touched while it is open; choosing a workspace in the top bar closes it too.
//!
//! The list: Back to Draw (Esc), the search ([`search`]), **Everyday** ([`everyday`], where Settings opens the first time),
//! and **Advanced**, which folds and holds five folding groups ([`Group`]), each heading with its item count, only the
//! open page's group unfolded: Project (Project info, Standards, User fields, Agent access), Drawing (Sheet and frame, Page types,
//! Text styles, Tags and numbering, References and contacts), Content (Wires and cables, Terminals and connectors,
//! Parts list, PLC, Panel, power and ratings), Release (Revisions, Checks) and This computer (Appearance, Shortcuts).
//! A topic page is where an engineer sets what that word covers; Standards is where a default's origin and chain
//! are seen, and keeps every default. Sections: [`project`] (Project info, Text styles), [`pages`] (Page types),
//! [`topic`] (the topic pages: the project's own rows and the topic's defaults), [`standards`] (every default with
//! its origin and chain), [`checks`] (required fields and the names fields are shown by), [`user_fields`] (the names of the user fields), [`agent`] (the Agent
//! access), [`display`] (Appearance, with the developer switch from [`developer`]) and [`later`] (Shortcuts: every
//! key, changeable).

pub mod agent;
pub mod checks;
pub mod connector_types;
pub mod custom_type;
pub mod designations;
pub(crate) mod developer;
pub(crate) mod display;
pub mod everyday;
pub(crate) mod later;
pub mod pages;
pub mod potential_wire;
pub mod potentials;
pub mod power_groups;
pub(crate) mod project;
pub mod projects;
pub mod rev_scheme;
pub mod search;
pub mod sheets;
pub(crate) mod sheets_window;
pub mod standards;
pub(crate) mod standards_list;
pub mod strip_defaults;
pub mod style_catalogues;
pub(crate) mod text_styles;
pub mod topic;
pub mod user_field_kinds;
pub mod user_fields;
pub mod wire_types;

use ecad_model::objects::checks::CheckGroup;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{Workspace, bar};

/// The back arrow, the key cap beside it, and the scope pill's width.
const BACK_ARROW: f32 = 14.0;
const KEYCAP: egui::Vec2 = egui::vec2(28.0, 18.0);
const SCOPE_PILL_W: f32 = 118.0;

/// A row of the list: its height, its chevron, and how far in its words start and what is under Advanced stands.
const ROW_H: f32 = 28.0;
const CHEVRON: f32 = 12.0;
const TEXT_IN: f32 = 20.0;
const INDENT: f32 = 12.0;
/// The room a row's count takes.
const COUNT_ROOM: f32 = 28.0;

/// Accessible labels.
pub const TITLE: &str = "SETTINGS";
/// Back to Draw (Esc): closes Settings.
pub const CLOSE: &str = "Close Settings";
/// The standard, as shown everywhere until named standards.
pub const STANDARD: &str = "IEC (built in)";
/// The heading in the list over everything but Everyday.
pub const ADVANCED: &str = "settings.advanced";
/// The list's width at 1920 × 1080.
pub(crate) const LIST_W: f32 = 232.0;
/// The title row's height.
pub(crate) const HEAD_H: f32 = 64.0;

/// A section of Settings: a topic page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Section {
    /// The few settings changed in the first week.
    #[default]
    Everyday,
    Standards,
    /// Project info.
    Project,
    AgentAccess,
    /// The sheet size and grid, and the cover and print defaults.
    Sheet,
    /// The page type table.
    PageTypes,
    /// The text styles table.
    TextStyles,
    /// Tag digits, case and prefixes, provisional tags, the page number step.
    Tags,
    /// The reference style, contact tables and continuations.
    References,
    /// Wire labels and numbers, cable labels.
    Wires,
    /// Terminal strips and connectors.
    Terminals,
    /// The parts list.
    PartsList,
    Plc,
    /// Panel layout, power and ratings.
    Panel,
    /// The revision scheme, the pending mark, the revisions page and printed dates.
    Revisions,
    /// Checks: required fields and the names fields are shown by.
    Checks,
    /// The names of the user fields.
    UserFields,
    /// Appearance.
    Display,
    /// Appearance, at its developer switch.
    Developer,
    /// Projects and copies.
    Projects,
    Shortcuts,
}

/// A folding group of the list: a heading with its item count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Project,
    Drawing,
    Content,
    Release,
    /// This computer.
    Computer,
}

impl Group {
    /// The groups, in display order.
    pub const ALL: [Group; 5] = [Group::Project, Group::Drawing, Group::Content, Group::Release, Group::Computer];

    /// The heading's words.
    pub fn label(self) -> &'static str {
        match self {
            Group::Project => tr!("inspector.checks_tab.project"),
            Group::Drawing => tr!("shell.ribbon.drawing"),
            Group::Content => tr!("settings.group.content"),
            Group::Release => tr!("shell.workspace.release"),
            Group::Computer => tr!("settings.group.this_computer"),
        }
    }

    /// The heading's stable id (its author id).
    pub fn name(self) -> &'static str {
        match self {
            Group::Project => "settings.group.project",
            Group::Drawing => "settings.group.drawing",
            Group::Content => "settings.group.content",
            Group::Release => "settings.group.release",
            Group::Computer => "settings.group.this_computer",
        }
    }

    /// The pages under the heading, in display order.
    pub fn sections(self) -> &'static [Section] {
        match self {
            Group::Project => &[Section::Project, Section::Standards, Section::UserFields, Section::AgentAccess],
            Group::Drawing => &[Section::Sheet, Section::PageTypes, Section::TextStyles, Section::Tags, Section::References],
            Group::Content => &[Section::Wires, Section::Terminals, Section::PartsList, Section::Plc, Section::Panel],
            Group::Release => &[Section::Revisions, Section::Checks],
            Group::Computer => &[Section::Display, Section::Projects, Section::Shortcuts],
        }
    }
}

impl Section {
    /// The list under Advanced, in display order: every group's pages.
    pub const ALL: [Section; 19] = [
        Section::Project,
        Section::Standards,
        Section::UserFields,
        Section::AgentAccess,
        Section::Sheet,
        Section::PageTypes,
        Section::TextStyles,
        Section::Tags,
        Section::References,
        Section::Wires,
        Section::Terminals,
        Section::PartsList,
        Section::Plc,
        Section::Panel,
        Section::Revisions,
        Section::Checks,
        Section::Display,
        Section::Projects,
        Section::Shortcuts,
    ];

    /// The section called `name` ([`Section::name`]).
    pub fn by_name(name: &str) -> Option<Section> {
        std::iter::once(Section::Everyday).chain(Section::ALL).find(|s| s.name() == name)
    }

    /// The list item this section is shown under.
    pub fn item(self) -> Section {
        match self {
            Section::Developer => Section::Display,
            s => s,
        }
    }

    /// The group the section's list item is in; none for Everyday, which stands over them.
    pub fn group(self) -> Option<Group> {
        let item = self.item();
        Group::ALL.into_iter().find(|g| g.sections().contains(&item))
    }

    /// The words in the list and the title.
    pub fn label(self) -> &'static str {
        match self {
            Section::Everyday => tr!("settings.everyday.title"),
            Section::Standards => tr!("settings.standards"),
            Section::Project => tr!("settings.project_info"),
            Section::AgentAccess => tr!("developer.agent_access"),
            Section::Sheet => tr!("shell.ribbon.sheet_and_frame"),
            Section::PageTypes => tr!("settings.pages.page_types"),
            Section::TextStyles => tr!("settings.project.text_styles"),
            Section::Tags => tr!("settings.topic.tags_and_numbering"),
            Section::References => tr!("settings.topic.references_and_contacts"),
            Section::Wires => tr!("shell.home.guide_wires"),
            Section::Terminals => tr!("settings.topic.terminals_and_connectors"),
            Section::PartsList => tr!("reports.list.parts_list"),
            Section::Plc => tr!("shell.workspace.plc_tab"),
            Section::Panel => tr!("settings.topic.panel_power_and_ratings"),
            Section::Revisions => tr!("inspector.page.revisions"),
            Section::Checks => tr!("cables.list.checks"),
            Section::UserFields => tr!("settings.user_fields.user_fields"),
            Section::Display | Section::Developer => tr!("settings.display.appearance"),
            Section::Projects => tr!("settings.projects.title"),
            Section::Shortcuts => tr!("settings.shortcuts"),
        }
    }

    /// The line beside the title: what the section is for.
    pub fn about(self) -> &'static str {
        match self {
            Section::Everyday => tr!("settings.everyday.about"),
            Section::Standards => tr!("settings.every_default_has_one_entry_here"),
            Section::Project => tr!("settings.what_the_project_is_and_who"),
            Section::AgentAccess => tr!("settings.whether_an_agent_may_read_this"),
            Section::Sheet => tr!("settings.topic.sheet_about"),
            Section::PageTypes => crate::text::label(pages::ABOUT),
            Section::TextStyles => tr!("settings.topic.text_styles_about"),
            Section::Tags => tr!("settings.topic.tags_about"),
            Section::References => tr!("settings.topic.references_about"),
            Section::Wires => tr!("settings.topic.wires_about"),
            Section::Terminals => tr!("settings.topic.terminals_about"),
            Section::PartsList => tr!("settings.topic.parts_list_about"),
            Section::Plc => tr!("settings.topic.plc_about"),
            Section::Panel => tr!("settings.topic.panel_about"),
            Section::Revisions => tr!("settings.topic.revisions_about"),
            Section::Checks => tr!("settings.checks.about"),
            Section::UserFields => tr!("settings.user_fields.about"),
            Section::Display | Section::Developer => tr!("settings.how_ecadcraft_looks_on_this_computer"),
            Section::Projects => tr!("settings.projects.about"),
            Section::Shortcuts => tr!("settings.the_keys_on_this_computer"),
        }
    }

    /// The list item's stable id (its author id).
    pub fn name(self) -> &'static str {
        match self {
            Section::Everyday => "settings.everyday",
            Section::Standards => "settings.standards",
            Section::Project => "settings.project",
            Section::AgentAccess => "settings.agent_access",
            Section::Sheet => "settings.sheet",
            Section::PageTypes => "settings.page_types",
            Section::TextStyles => "settings.text_styles",
            Section::Tags => "settings.tags",
            Section::References => "settings.references",
            Section::Wires => "settings.wires",
            Section::Terminals => "settings.terminals",
            Section::PartsList => "settings.parts_list",
            Section::Plc => "settings.plc",
            Section::Panel => "settings.panel",
            Section::Revisions => "settings.revisions",
            Section::Checks => "settings.checks",
            Section::UserFields => "settings.user_fields",
            Section::Display => "settings.display",
            Section::Developer => "settings.developer",
            Section::Projects => "settings.projects",
            Section::Shortcuts => "settings.shortcuts",
        }
    }
}

/// Settings' state, kept while it is closed (the section, the Standards screen's views) and the
/// inspector's rows ([`crate::inspector`]).
#[derive(Debug, Default)]
pub struct Settings {
    pub section: Section,
    /// What is typed in the list's search.
    pub search: String,
    /// The list's unfolded group: the open page's when it opens; a heading clicked unfolds its own (or folds it).
    pub unfolded: Option<Group>,
    /// The topic pages' Defaults rows being typed.
    pub topic: topic::TopicView,
    /// The saved connector types' card, under Terminals and connectors.
    pub connector_types: connector_types::TypesView,
    /// Terminals and connectors' strip defaults being typed.
    pub strip_defaults: strip_defaults::StripDefaultsView,
    /// The diversity groups being typed.
    pub power_groups: power_groups::PowerGroupsView,
    pub standards: standards::StandardsView,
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
    /// Wiring ▸ Potentials' table.
    pub potentials: potentials::Potentials,
    /// Wiring ▸ Wire types.
    pub wire_types: Box<wire_types::WireTypes>,
    /// Project info's picture of the title block.
    pub(crate) title_block: crate::title_blocks::picture::Picture,
    /// Checks' field table.
    pub checks: checks::ChecksView,
    /// User fields' names being typed.
    pub user_fields: user_fields::UserFieldsView,
}

impl App {
    /// Open Settings at `section`.
    pub fn open_settings(&mut self, section: Section) {
        self.settings.section = section;
        self.settings.unfolded = section.group();
        self.shell.state.settings_advanced |= section.group().is_some();
        self.settings.over = Some(self.shell.state.workspace);
        self.shell.settings_open = true;
    }

    /// Open Settings from the title bar or Home: at the section used last, or always at Everyday, as the person chose in
    /// Appearance (`ui.settingsopens`). With no project open, a section of the project gives way to Everyday.
    pub fn open_settings_where_chosen(&mut self) {
        let last = Section::by_name(&self.shell.state.settings_section)
            .filter(|_| self.shell.state.settings_open_at == crate::shell::state::SettingsOpens::LastUsed)
            .filter(|s| self.project_open() || s.group() == Some(Group::Computer));
        // What is under Advanced stays folded or not, as it was left.
        let advanced = self.shell.state.settings_advanced;
        self.open_settings(last.unwrap_or(Section::Everyday));
        self.shell.state.settings_advanced = advanced;
    }

    /// Open Settings ▸ Standards with the default `key` shown (an origin badge, the status bar).
    pub fn open_standards(&mut self, key: Option<&str>) {
        self.open_settings(Section::Standards);
        if let Some(k) = key {
            self.settings.standards.focus_key(k);
        }
    }

    /// Open Settings ▸ Standards at a style catalogue (a Checks row's Go to).
    /// Wire types have their own tab, and open there.
    pub fn open_standards_at(&mut self, catalogue: ecad_model::StyleCatalogue) {
        if catalogue == ecad_model::StyleCatalogue::Wire {
            return self.open_wire_types();
        }
        self.open_settings(Section::Standards);
        let v = &mut self.settings.standards;
        if let Some(i) = standards::CATALOGUES.iter().position(|(w, _, _)| *w == catalogue) {
            v.catalogue = i + 1;
            v.style_focus = None;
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

    /// Close Settings: back to where you were. An unsent Project or Text styles copy is dropped,
    /// as the popout's Cancel did.
    pub fn close_settings(&mut self) {
        self.shell.settings_open = false;
        self.settings.over = None;
        self.settings.search.clear();
        self.dialogs.project_props = None;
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
    // Esc closes Settings.
    if !later::capturing(&ctx) && !std::mem::take(&mut t.settings.typing) && crate::shell::keys::take_escape(&ctx) {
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
        if let Some(sec) = chosen {
            if sec.item() != t.settings.section.item() {
                t.dialogs.project_props = None;
            }
            t.settings.section = sec;
            t.settings.unfolded = sec.group().or(t.settings.unfolded);
        }
        let last = t.settings.section.item().name();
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
        let about = Rect::from_min_max(pos2(x + w + space::L, head.top()), pos2(head.right() - space::XL, head.bottom()));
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
        // Standards lays out its own columns edge to edge; the others sit in a padded body.
        let body = if sec == Section::Standards {
            Rect::from_min_max(pos2(head.left(), head.bottom()), rect.max)
        } else {
            let pad = space::XL + space::S;
            Rect::from_min_max(pos2(head.left() + pad, head.bottom() + space::XL), pos2(rect.right() - pad, rect.bottom() - space::L))
        };
        // Standards, Project and Pages lay out to the body's height and scroll their own parts;
        // every other section scrolls as a whole, so its foot is reachable in a short window.
        let section = |t: &mut App, ui: &mut egui::Ui| match sec {
            Section::Everyday => everyday::show(t, ui),
            Section::Standards => standards::show(t, ui),
            Section::Project => project::show(t, ui),
            Section::PageTypes => pages::show(t, ui),
            Section::TextStyles
            | Section::Sheet
            | Section::Tags
            | Section::References
            | Section::Wires
            | Section::Terminals
            | Section::PartsList
            | Section::Plc
            | Section::Panel
            | Section::Revisions => topic::show(t, ui, sec),
            Section::Checks => checks::show(t, ui),
            Section::UserFields => user_fields::show(t, ui),
            Section::AgentAccess => agent::show(t, ui),
            Section::Display | Section::Developer => display::show(t, ui),
            Section::Projects => projects::show(t, ui),
            Section::Shortcuts => later::shortcuts(ui),
        };
        in_rect(ui, body, "ecad.settings.body", |ui| {
            if matches!(sec, Section::Everyday | Section::Standards | Section::Project | Section::PageTypes | Section::Checks) || topic::is_topic(sec)
            {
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

/// A row of the list under Back: a group's heading, or a page in an unfolded group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListRow {
    /// The heading over the groups.
    Advanced,
    Head(Group),
    Item(Section),
}

impl ListRow {
    fn id(self) -> egui::Id {
        match self {
            ListRow::Advanced => egui::Id::unique(ADVANCED),
            ListRow::Head(g) => egui::Id::unique(("ecad.settings.group", g.name())),
            ListRow::Item(s) => egui::Id::unique(("ecad.settings.item", s.name())),
        }
    }
}

/// The list: Back to Draw, the search, Everyday, and under Advanced the groups, each a folding heading with its item count; only the unfolded group shows
/// its pages. Keys, on a focused row: Up and Down move between the rows shown, Right or Enter unfolds a heading
/// (Right again goes to its first page), Left folds it, and Left on a page goes back to its heading. Returns the
/// section chosen and whether Back was clicked.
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
    let current = t.settings.section.item();
    let unfolded = t.settings.unfolded;
    let mut fold: Option<Option<Group>> = None;
    let mut rows: Vec<(ListRow, egui::Response)> = Vec::new();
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
    let advanced = t.shell.state.settings_advanced;
    let place = |yy: f32| Rect::from_min_size(pos2(list.left(), yy), vec2(list.width() - 1.0, ROW_H));
    let resp = item_row(ui, place(yy), 0.0, Section::Everyday, current == Section::Everyday, None);
    if resp.clicked() {
        chosen = Some(Section::Everyday);
    }
    rows.push((ListRow::Item(Section::Everyday), resp));
    yy += ROW_H + space::XS;
    let label = tr!("settings.advanced");
    let resp = heading_row(ui, place(yy), 0.0, ListRow::Advanced, (label, label, ADVANCED), advanced, None);
    if resp.clicked() {
        t.shell.state.settings_advanced = !advanced;
    }
    rows.push((ListRow::Advanced, resp));
    yy += ROW_H;
    for g in Group::ALL.into_iter().filter(|_| advanced) {
        let open = unfolded == Some(g);
        let n = g.sections().len();
        let name = tr!("settings.group.heading_name", group = g.label().to_string(), n = n.to_string());
        let resp = heading_row(ui, place(yy), INDENT, ListRow::Head(g), (g.label(), &name, g.name()), open, Some(n));
        if resp.clicked() {
            fold = Some(if open { None } else { Some(g) });
        }
        rows.push((ListRow::Head(g), resp));
        yy += ROW_H;
        if !open {
            continue;
        }
        for sec in g.sections() {
            // Standards counts its defaults, Page types its types, Checks the checks that are on.
            let count = match *sec {
                Section::Standards => Some(standards_list::entries().count()),
                Section::PageTypes => t.settings.pages.snapshot.as_ref().map(|s| s.rows.len()),
                Section::Checks => t.settings.checks.snapshot.as_ref().map(|s| CheckGroup::ALL.iter().map(|g| s.checks_on(*g).0).sum()),
                _ => None,
            };
            let resp = item_row(ui, place(yy), INDENT, *sec, current == *sec, count);
            if resp.clicked() {
                chosen = Some(*sec);
            }
            rows.push((ListRow::Item(*sec), resp));
            yy += ROW_H - 2.0;
        }
        yy += space::XS;
    }
    // The keys on the focused row: egui's own arrow moves are held off it, so the arrows walk the list.
    if let Some(at) = rows.iter().position(|(_, r)| r.has_focus()) {
        let arrows = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
        let (row, resp) = &rows[at];
        ui.memory_mut(|m| m.set_focus_lock_filter(resp.id, arrows));
        let (up, down, left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        let mut to = None;
        if down {
            to = rows.get(at + 1).map(|(r, _)| *r);
        } else if up {
            to = at.checked_sub(1).and_then(|i| rows.get(i)).map(|(r, _)| *r);
        }
        match *row {
            ListRow::Head(g) if right => match (unfolded == Some(g), g.sections().first()) {
                (true, Some(first)) => to = Some(ListRow::Item(*first)),
                _ => fold = Some(Some(g)),
            },
            ListRow::Head(g) if left && unfolded == Some(g) => fold = Some(None),
            ListRow::Advanced if right && advanced => to = rows.get(at + 1).map(|(r, _)| *r),
            ListRow::Advanced if left || right => t.shell.state.settings_advanced = right,
            ListRow::Head(_) if left => to = Some(ListRow::Advanced),
            ListRow::Item(sec) if left => to = sec.group().map(ListRow::Head),
            _ => {}
        }
        if let Some(r) = to {
            ui.memory_mut(|m| m.request_focus(r.id()));
        }
    }
    if let Some(f) = fold {
        t.settings.unfolded = f;
    }
    (chosen, br.clicked())
}

/// A heading of the list in `r`, its words `indent` further in: `words` are what it shows, its accessible name and its
/// stable id.
fn heading_row(ui: &mut egui::Ui, r: Rect, indent: f32, row: ListRow, words: (&str, &str, &str), open: bool, count: Option<usize>) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let (label, name, id) = words;
    let resp = ui.interact(r, row.id(), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, name));
    ecad_widgets::prim::author_id(&resp, id);
    if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
    }
    let x = r.left() + space::L + indent;
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(x + CHEVRON / 2.0, r.center().y), egui::Vec2::splat(CHEVRON)),
        if open { Icon::ChevronDown } else { Icon::ChevronRight },
        ecad_widgets::color(s.text_2),
    );
    bar::text_at(ui, x + TEXT_IN, r.center().y, label, ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
    count_at(ui, r, count);
    if resp.has_focus() {
        focus_ring(ui, r);
    }
    resp
}

/// A page's row of the list in `r`, its words `indent` further in.
fn item_row(ui: &mut egui::Ui, r: Rect, indent: f32, sec: Section, on: bool, count: Option<usize>) -> egui::Response {
    let s = ecad_widgets::SHELL;
    let r = r.with_max_y(r.bottom() - 2.0);
    let resp = ui.interact(r, ListRow::Item(sec).id(), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, sec.label()));
    ecad_widgets::prim::author_id(&resp, sec.name());
    if on {
        ecad_widgets::prim::picked(ui.painter(), r, 0.0);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
    }
    // A page's name longer than the list is wide ends in an ellipsis, and the whole of it is its tooltip.
    let x = r.left() + space::L + indent + TEXT_IN;
    let ink = ecad_widgets::color(if on { s.text } else { s.text_2 });
    let mut job = egui::text::LayoutJob::simple_singleline(sec.label().to_string(), bar::font(ui, ui_type::BODY), ink);
    let counted = if count.is_some() { COUNT_ROOM } else { 0.0 };
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.right() - space::M - counted - x);
    let words = ui.painter().layout_job(job);
    let resp = if words.elided { resp.on_hover_text(sec.label()) } else { resp };
    ui.painter().galley(pos2(x, r.center().y - words.size().y / 2.0), words, ink);
    count_at(ui, r, count);
    if resp.has_focus() {
        focus_ring(ui, r);
    }
    resp
}

/// The count at the right end of a row of the list.
fn count_at(ui: &egui::Ui, r: Rect, count: Option<usize>) {
    if let Some(n) = count {
        let at = pos2(r.right() - space::L, r.center().y);
        let ink = ecad_widgets::color(ecad_widgets::SHELL.text_3);
        ui.painter().text(at, egui::Align2::RIGHT_CENTER, n.to_string(), bar::font(ui, ui_type::SMALL), ink);
    }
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
        ui.set_clip_rect(rect);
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
