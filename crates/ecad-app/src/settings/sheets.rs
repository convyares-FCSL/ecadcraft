//! The project dialogs: the **Project Properties** dialog, the **Revisions** dialog with Issue and Open, and the
//! question a plain undo across an issued revision stops at; and what the inspector's property rows show and ask for
//! ([`PropsShared`]).
//!
//! Everything here only shows copies and returns what the user asked for; the app runs it
//! through the commands' JSON forms (`projectprops`, `revision`, `issuerevision`, `openrevision`,
//! `undoissue`, `setprop`, `pageprops`), so each write is one transaction and one `u`.
//!
//! Excluded: free-text validation beyond the commands' own (their refusals are shown), custom
//! title blocks, the revision-list page.

use crate::AppError;
use ecad_text_macros::tr;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use ecad_electrical::devices::commands::devices::{Tagsettings, TagsettingsParams};
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams, Revision, RevisionParams};
use ecad_electrical::pages::commands::sheets::{ProjectReply, ReferenceStyleWord};
use ecad_electrical::properties::{PropsView, Target};
use ecad_electrical::releases::revisions::PendingStyle;
use ecad_electrical::wires::commands::nets::{Wiresettings, WiresettingsParams, WiresettingsReply};
use ecad_engine::pages::commands::sheets::{Issuerevision, IssuerevisionParams};
use ecad_model::SheetSpec;
use ecad_model::document::sheet::PRESETS;
use ecad_model::geometry::colour::ColourWords;
use ecad_widgets::control::{self, Decor, Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Button, Checkbox, Kind, Radio, Segmented, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

pub(crate) const REVISIONS_ID: &str = "ecad.revisions";
pub const ISSUE_UNDO_ID: &str = "ecad.issueundo";

/// The fields of the dialog's top group: key, label.
pub const FIELDS: [(&str, &str); 9] = [
    ("title", "Project title"),
    ("drawing_number", "Drawing number"),
    ("project_number", "Project number"),
    ("customer", "Customer"),
    ("site", "Site"),
    ("company", "Company"),
    ("status", "Status"),
    ("function", "Function"),
    ("location", "Location"),
];

/// A preset sheet's name as a list of sizes shows it: `A4`, `A4 portrait`.
pub(crate) fn size_words(name: &str) -> String {
    match name.strip_suffix(" portrait") {
        Some(n) => tr!("settings.sheets.n_portrait", n = n.to_string()),
        None => name.to_string(),
    }
}

/// A button for each preset sheet, the landscape ones and then the portrait ones, `chosen` marked; the one clicked. Each
/// has the author id `<id>.a4`, `<id>.a4_portrait`.
pub(crate) fn size_buttons(ui: &mut egui::Ui, enabled: bool, id: &str, chosen: Option<&str>) -> Option<&'static str> {
    let mut clicked = None;
    for (heading, portrait) in [(tr!("settings.sheets.landscape"), false), (tr!("settings.sheets.portrait"), true)] {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(heading).small());
            for (name, ..) in PRESETS.iter().filter(|p| (p.2 > p.1) == portrait) {
                let shown = name.strip_suffix(" portrait").unwrap_or(name);
                let b = ui.add_enabled(enabled, egui::Button::selectable(chosen == Some(*name), shown).small());
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, size_words(name)));
                ecad_widgets::prim::author_id(&b, &format!("{id}.{}", name.to_lowercase().replace(' ', "_")));
                if b.clicked() {
                    clicked = Some(*name);
                }
            }
        });
    }
    clicked
}

/// The paper size chosen in the Size combo: a preset by name, or a custom width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetSize {
    /// One of [`PRESETS`], by its name.
    Preset(&'static str),
    /// The width and height fields give the size.
    Custom,
}

/// Which project settings a [`ProjectProps`] holds: shown in Settings (Project, or Pages and
/// sheets at the project's own rows), not in Properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Popout {
    /// What the title block prints of the project, `=`/`+` defaults, free properties.
    Info,
    /// Sheet size and grid, reference style, page-number step, tag padding and prefixes.
    Settings,
}

/// What a [`ProjectProps`] shows in its Settings section: one topic page's rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Settings ▸ Sheet and frame: the sheet size and grid.
    Sheet,
    /// Settings ▸ Tags and numbering: digits, case, leading -, prefixes, provisional tags, the page number step.
    Tags,
    /// Settings ▸ References and contacts: the reference style, where contact tables go.
    References,
    /// Settings ▸ Wires and cables: colour words, label height, which wires get a label.
    Wires,
    /// Settings ▸ Revisions: the revision scheme, the pending mark, the revision columns.
    Revisions,
    /// Settings ▸ Text styles.
    Text,
}

/// The id salts of the two Settings sections a [`ProjectProps`] fills.
pub(crate) const PROJECT_INFO_ID: &str = "ecad.projectinfo";
pub(crate) const PROJECT_SETTINGS_ID: &str = "ecad.projectsettings";

/// The project's info or settings as Settings shows them: a copy of the project's properties and
/// settings taken when it opens; Save writes the changed fields as one `projectprops` (one
/// transaction), Cancel writes nothing.
#[derive(Debug, Clone, PartialEq)]
pub struct ProjectProps {
    pub popout: Popout,
    orig: BTreeMap<String, String>,
    pub fields: BTreeMap<String, String>,
    sheet_orig: SheetSpec,
    pub size: SheetSize,
    pub width: String,
    pub height: String,
    pub columns: String,
    pub rows: String,
    pub column_letters: bool,
    pub row_letters: bool,
    step_orig: u32,
    pub step: String,
    others_orig: Vec<(String, String)>,
    pub others: Vec<(String, String)>,
    pub revision: String,
    scheme_orig: ecad_model::RevScheme,
    /// The revision scheme as typed (Project info).
    pub(crate) scheme: crate::settings::rev_scheme::SchemeEdit,
    /// The issued rev that fixes the scheme, if one is issued.
    pub(crate) scheme_fixed: Option<String>,
    style_orig: ReferenceStyleWord,
    /// How cross-references are written.
    pub style: ReferenceStyleWord,
    mirror_orig: ecad_model::ContactMirror,
    /// Where contact tables go by default.
    pub mirror: ecad_model::ContactMirror,
    padding_orig: String,
    pub padding: String,
    prefixes_orig: Vec<(String, String)>,
    /// Starter symbol key → its prefix as the project uses it (`-K`).
    pub prefixes: Vec<(String, String)>,
    letters_orig: BTreeMap<String, String>,
    /// Type letter → what it stands for (`K`: Contactors and relays), filled from `tagsettings {}`; blank with nothing typed.
    pub letters: BTreeMap<String, String>,
    colour_style_orig: ColourWords,
    /// How label colours are written.
    pub colour_style: ColourWords,
    label_height_orig: String,
    /// Wire label height, millimetres.
    pub label_height: String,
    provisional_orig: bool,
    /// Provisional tags until Finalise.
    pub provisional: bool,
    tag_dash_orig: bool,
    /// Tags written with a leading `-`.
    pub tag_dash: bool,
    tag_case_orig: ecad_model::naming::tag::Case,
    /// How tags are cased (`tags.case`).
    pub tag_case: ecad_model::naming::tag::Case,
    pending_orig: PendingStyle,
    /// How the pending revision shows.
    pub pending: PendingStyle,
    rev_columns_orig: String,
    /// The revision columns as written.
    pub rev_columns: String,
    page_columns_orig: String,
    /// The revisions page's own columns as written (`same`: the title block's).
    pub page_columns: String,
    /// The Text section (Project settings only), filled from `textstyle {}`.
    pub text: Option<crate::settings::text_styles::TextSection>,
    /// The wire label rows (Project settings only), filled from `wiresettings {}`.
    pub labels: Option<WireLabels>,
    pub read_only: bool,
    /// The command's refusal of the last OK.
    pub error: Option<String>,
}

/// What a dialog asked for this frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Run this command line (JSON form).
    Run(String),
    Close,
    OpenRevisions,
    /// Open this issued revision read-only.
    Open(String),
    /// Show main (Save and switch rules apply), from Revisions on another branch.
    SwitchToMain,
    /// Merge the branch shown into main (the merge dialog).
    MergeIntoMain,
    /// The Release dialog, for the pending revision (`None`) or to write an issued
    /// revision's folder again.
    Release(Option<String>),
    /// Open a release folder in the system's file manager.
    OpenFolder(std::path::PathBuf),
}

/// Whether a person made this property. One the app keeps a setting under has its own place in Settings.
fn own_property(key: &str) -> bool {
    use ecad_model::naming::keys::{Area, Holder, area_of, is_reserved_on};
    area_of(key) == Area::Free && !is_reserved_on(Holder::Project, key)
}

impl ProjectProps {
    /// The dialog filled from `projectprops {}`'s reply.
    pub fn from_reply(v: &ProjectReply, read_only: bool, popout: Popout) -> Self {
        let fields: BTreeMap<String, String> = FIELDS.iter().map(|(k, _)| (k.to_string(), v.field(k).unwrap_or_default().to_string())).collect();
        let sheet = SheetSpec::parse(&v.sheet).unwrap_or_default();
        let others: Vec<(String, String)> = v.props.iter().filter(|(k, _)| own_property(k)).map(|(k, x)| (k.clone(), x.clone())).collect();
        let step = v.page_number_step;
        let revision = match v.revisions.iter().rfind(|r| r.issued) {
            Some(r) => tr!(
                "settings.sheets.current_rev_date_description",
                rev = r.rev.to_string(),
                date = r.date.to_string(),
                description = r.description.to_string()
            ),
            None => tr!("settings.sheets.current_none_issued").into(),
        };
        let style = v.reference_style;
        // The stored column list, else the columns as the project draws them.
        let rev_columns =
            v.revision_columns_stored.clone().unwrap_or_else(|| v.revision_columns.iter().map(|c| c.field.as_str()).collect::<Vec<_>>().join(", "));
        let page_columns = v.revision_page_columns_stored.clone().unwrap_or_else(|| ecad_electrical::releases::revisions::SAME.to_string());
        let mirror = v.contact_mirror;
        let padding = v.tag_padding.to_string();
        let tag_case = v.tag_case;
        let colour_style = v.colour_style;
        let label_height = v.label_height.to_string();
        let prefixes: Vec<(String, String)> = v.tag_prefixes.iter().map(|(k, x)| (k.clone(), x.clone())).collect();
        let pending = v.revision_pending;
        ProjectProps {
            popout,
            style_orig: style,
            style,
            mirror_orig: mirror,
            mirror,
            padding_orig: padding.clone(),
            padding,
            prefixes_orig: prefixes.clone(),
            prefixes,
            letters_orig: BTreeMap::new(),
            letters: BTreeMap::new(),
            colour_style_orig: colour_style,
            colour_style,
            label_height_orig: label_height.clone(),
            label_height,
            tag_dash_orig: v.tag_dash,
            tag_dash: v.tag_dash,
            tag_case_orig: tag_case,
            tag_case,
            pending_orig: pending,
            pending,
            rev_columns_orig: rev_columns.clone(),
            rev_columns,
            page_columns_orig: page_columns.clone(),
            page_columns,
            provisional_orig: v.provisional,
            provisional: v.provisional,
            orig: fields.clone(),
            fields,
            sheet_orig: sheet,
            size: sheet.preset_name().map_or(SheetSize::Custom, SheetSize::Preset),
            width: sheet.width.to_string(),
            height: sheet.height.to_string(),
            columns: sheet.columns.to_string(),
            rows: sheet.rows.to_string(),
            column_letters: sheet.column_labels == ecad_model::GridLabels::Letters,
            row_letters: sheet.row_labels == ecad_model::GridLabels::Letters,
            step_orig: step,
            step: step.to_string(),
            others_orig: others.clone(),
            others,
            revision,
            scheme_orig: v.rev_scheme.clone(),
            scheme: crate::settings::rev_scheme::SchemeEdit::of(&v.rev_scheme),
            scheme_fixed: v.revisions.iter().find(|r| r.issued).map(|r| r.rev.to_string()),
            text: None,
            labels: None,
            read_only,
            error: None,
        }
    }

    /// Fill what each type letter stands for from `tagsettings {}`'s reply.
    pub(crate) fn fill_letters(&mut self, words: BTreeMap<String, Option<String>>) {
        self.letters = words.into_iter().map(|(l, w)| (l, w.unwrap_or_default())).collect();
        self.letters_orig.clone_from(&self.letters);
    }

    /// The sheet the fields describe, or why it cannot be.
    pub fn sheet(&self) -> Result<SheetSpec, AppError> {
        let words = |b: bool| if b { "letters" } else { "numbers" };
        let size = match self.size {
            SheetSize::Preset(name) => name.to_string(),
            SheetSize::Custom => format!("{}x{}", self.width.trim(), self.height.trim()),
        };
        let grid = format!("{}x{}", self.columns.trim(), self.rows.trim());
        // The spec is command text, read by `SheetSpec::parse`: never looked up.
        SheetSpec::parse(&[size.as_str(), grid.as_str(), words(self.column_letters), words(self.row_letters)].join(" ")).map_err(|e| match e {
            // The fields are a size and grid; text that does not read is a value out of range.
            ecad_model::ParseError::UnknownSheet(_) => AppError::refused(tr!("settings.sheets.width_and_height_210_to_2400_mm")),
            e => e.into(),
        })
    }

    /// The command lines writing what changed in this popout, one per line (`projectprops`, `tagsettings` for what the type
    /// letters stand for, then `textstyle` for the Text section); `None` when nothing did.
    pub fn line(&self) -> Result<Option<String>, AppError> {
        // Both halves: a field unchanged since the copy was taken writes nothing, so a topic page writes only what
        // it shows (the revision scheme is on Revisions, with the Settings copy's rows).
        let mut p = ProjectpropsParams::default();
        self.info_fields(&mut p)?;
        self.settings_fields(&mut p)?;
        let mut lines: Vec<String> = Vec::new();
        if !p.is_empty() {
            lines.push(ecad_engine::commands::line::<Projectprops>(&p).map_err(AppError::from)?);
        }
        let words: BTreeMap<String, Option<String>> = self
            .letters
            .iter()
            .filter(|(l, w)| self.letters_orig.get(*l).map_or("", String::as_str) != w.trim())
            .map(|(l, w)| (l.clone(), Some(w.trim().to_string())))
            .collect();
        if !words.is_empty() {
            let p = TagsettingsParams { letter_words: Some(words), ..Default::default() };
            lines.push(ecad_engine::commands::line::<Tagsettings>(&p).map_err(AppError::from)?);
        }
        if self.popout == Popout::Settings
            && let Some(t) = &self.text
            && let Some(l) = t.line()?
        {
            lines.push(l);
        }
        if self.popout == Popout::Settings
            && let Some(w) = &self.labels
            && let Some(l) = w.line()?
        {
            lines.push(l);
        }
        Ok((!lines.is_empty()).then(|| lines.join("\n")))
    }

    fn settings_fields(&self, p: &mut ProjectpropsParams) -> Result<(), AppError> {
        if self.style != self.style_orig {
            p.reference_style = Some(Some(self.style));
        }
        if self.mirror != self.mirror_orig {
            p.contact_mirror = Some(Some(self.mirror));
        }
        if self.padding.trim() != self.padding_orig {
            p.tag_padding = Some(Some(ecad_electrical::fields::tag_digits(&self.padding).map_err(AppError::from)?));
        }
        let px: BTreeMap<String, Option<String>> = self
            .prefixes
            .iter()
            .filter(|(k, v)| !self.prefixes_orig.contains(&(k.clone(), v.clone())))
            .map(|(k, v)| (k.clone(), Some(ecad_electrical::fields::tag_prefix(v))))
            .collect();
        if !px.is_empty() {
            p.tag_prefixes = Some(Some(px));
        }
        if self.colour_style != self.colour_style_orig {
            p.colour_style = Some(Some(self.colour_style));
        }
        if self.provisional != self.provisional_orig {
            p.provisional = Some(Some(self.provisional));
        }
        // The tag style (the command rewrites the tags in the same transaction), the
        // pending marker and the revision columns.
        if self.tag_dash != self.tag_dash_orig {
            p.tag_dash = Some(Some(self.tag_dash));
        }
        if self.tag_case != self.tag_case_orig {
            p.tag_case = Some(Some(self.tag_case));
        }
        if self.pending != self.pending_orig {
            p.revision_pending = Some(Some(self.pending));
        }
        if self.rev_columns.trim() != self.rev_columns_orig.trim() {
            let t = self.rev_columns.trim();
            if !t.is_empty() {
                ecad_electrical::releases::revisions::parse_columns(t)?;
            }
            p.revision_columns = Some((!t.is_empty()).then(|| t.to_string()));
        }
        if self.page_columns.trim() != self.page_columns_orig.trim() {
            let t = self.page_columns.trim();
            if !t.is_empty() && t != ecad_electrical::releases::revisions::SAME {
                ecad_electrical::releases::revisions::parse_columns(t)?;
            }
            p.revision_page_columns = Some(Some(t.to_string()));
        }
        if self.label_height.trim() != self.label_height_orig {
            p.label_height = Some(Some(ecad_electrical::fields::label_height(&self.label_height).map_err(AppError::from)?));
        }
        let sheet = self.sheet()?;
        if sheet != self.sheet_orig {
            p.sheet = Some(Some(sheet.text()));
        }
        let step = ecad_electrical::fields::page_number_step(&self.step).map_err(AppError::from)?;
        if step != self.step_orig {
            p.page_number_step = Some(Some(u64::from(step)));
        }
        Ok(())
    }

    fn info_fields(&self, p: &mut ProjectpropsParams) -> Result<(), AppError> {
        if self.scheme_fixed.is_none() {
            let scheme = self.scheme.scheme()?;
            if scheme != self.scheme_orig {
                p.rev_scheme = Some(scheme);
            }
        }
        for (k, v) in &self.fields {
            if self.orig.get(k) != Some(v) {
                p.set_field(k, (!v.trim().is_empty()).then(|| v.clone()));
            }
        }
        let mut props = BTreeMap::new();
        for (k, v) in &self.others {
            if !self.others_orig.contains(&(k.clone(), v.clone())) && !k.trim().is_empty() {
                props.insert(k.trim().to_string(), Some(v.clone()));
            }
        }
        for (k, _) in &self.others_orig {
            if !self.others.iter().any(|(x, _)| x == k) {
                props.insert(k.clone(), None);
            }
        }
        if !props.is_empty() {
            p.props = Some(props);
        }
        Ok(())
    }

    /// The rows of `part`, as they are (the host scrolls them).
    pub fn rows_in(&mut self, ui: &mut egui::Ui, part: Part) {
        let ro = self.read_only;
        let id = match self.popout {
            Popout::Info => PROJECT_INFO_ID,
            Popout::Settings => PROJECT_SETTINGS_ID,
        };
        ui.push_id(id, |ui| match part {
            Part::Text => {
                if let Some(t) = &mut self.text {
                    let s = ecad_widgets::SHELL;
                    t.show(ui, ro, ecad_widgets::color(s.warning), ecad_widgets::color(s.error));
                }
            }
            Part::Sheet => self.sheet_rows(ui, ro),
            Part::Tags => self.tag_rows(ui, ro),
            Part::References => self.reference_rows(ui, ro),
            Part::Wires => self.wire_rows(ui, ro),
            Part::Revisions => self.revision_rows(ui, ro),
        });
    }

    /// The foot, `width` wide: the last refusal, then OK (writes what changed) and Cancel. Returns what was asked.
    pub fn foot(&mut self, ui: &mut egui::Ui, width: f32) -> Option<Out> {
        let mut out = None;
        let ro = self.read_only;
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
        ui.add_space(space::S);
        ui.allocate_ui_with_layout(egui::vec2(width, size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let line = self.line();
            if !ro {
                let why = line.as_ref().err().map(ToString::to_string);
                let why = why.as_deref();
                if action(ui, "OK", Kind::Primary, "ecad.projectprops.ok", why).clicked() {
                    out = Some(match line {
                        Ok(Some(l)) => Out::Run(l),
                        _ => Out::Close,
                    });
                }
            }
            if action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.projectprops.cancel", None).clicked() {
                out = Some(Out::Close);
            }
        });
        out
    }

    /// Sheet and frame: the sheet size and grid.
    fn sheet_rows(&mut self, ui: &mut egui::Ui, ro: bool) {
        prim::caption(ui, tr!("settings.sheets.sheet_caption"));
        ui.add_enabled_ui(!ro, |ui| {
            prim::PropertyGrid::new().show(ui, |g| {
                g.row(tr!("cables.list.size"), |ui| self.size_row(ui));
                g.row(tr!("reports.detail.columns"), |ui| {
                    TextEntry::new(&mut self.columns, tr!("reports.detail.columns")).author_id("ecad.projectprops.columns").width(SHORT_W).show(ui);
                    Checkbox::new(&mut self.column_letters, tr!("settings.sheets.letters")).show(ui);
                });
                g.row(tr!("inspector.layout_tab.rows"), |ui| {
                    TextEntry::new(&mut self.rows, tr!("inspector.layout_tab.rows")).author_id("ecad.projectprops.rows").width(SHORT_W).show(ui);
                    Checkbox::new(&mut self.row_letters, tr!("settings.sheets.letters")).show(ui);
                });
            });
        });
        self.sheet_note(ui);
    }

    /// The paper size: a preset, or a width and height.
    pub(crate) fn size_row(&mut self, ui: &mut egui::Ui) {
        let names: Vec<String> = PRESETS.iter().map(|p| size_words(p.0)).collect();
        let labels: Vec<&str> = names.iter().map(String::as_str).chain([tr!("settings.sheets.custom")]).collect();
        let mut k = match self.size {
            SheetSize::Preset(name) => PRESETS.iter().position(|p| p.0 == name).unwrap_or(usize::MAX),
            SheetSize::Custom => PRESETS.len(),
        };
        if Select::new(&mut k, &labels, tr!("cables.list.size"))
            .author_id("ecad.projectprops.size")
            .width(size::LABEL_COLUMN * 1.5)
            .show(ui)
            .changed()
        {
            self.size = PRESETS.get(k).map_or(SheetSize::Custom, |p| SheetSize::Preset(p.0));
            if let Some(p) = PRESETS.get(k).and_then(|p| SheetSpec::preset(p.0)) {
                self.columns = p.columns.to_string();
                self.rows = p.rows.to_string();
                self.width = p.width.to_string();
                self.height = p.height.to_string();
            }
        }
        if self.size == SheetSize::Custom {
            TextEntry::new(&mut self.width, tr!("settings.sheets.width"))
                .author_id("ecad.projectprops.width")
                .number("mm")
                .width(SHORT_W * 1.5)
                .show(ui);
            prim::body(ui, "\u{d7}", true);
            TextEntry::new(&mut self.height, tr!("settings.text_styles.height"))
                .author_id("ecad.projectprops.height")
                .number("mm")
                .width(SHORT_W * 1.5)
                .show(ui);
        }
    }

    /// What is wrong with the sheet, or what changing it does.
    pub(crate) fn sheet_note(&self, ui: &mut egui::Ui) {
        let sheet = self.sheet();
        if let Err(e) = &sheet {
            prim::note(ui, &e.to_string(), Tone::Error);
        } else if sheet.as_ref().ok() != Some(&self.sheet_orig) {
            prim::note(ui, tr!("settings.sheets.changing_the_grid_changes_reference_texts"), Tone::Warning);
        }
    }

    /// The entry of the project's detail `key` (`title`, `customer`).
    pub(crate) fn detail(&mut self, ui: &mut egui::Ui, key: &str) -> egui::Response {
        let ro = self.read_only;
        let v = self.fields.entry(key.to_string()).or_default();
        let label = crate::settings::project::detail_label(key);
        ui.add_enabled_ui(!ro, |ui| TextEntry::new(v, label).author_id(&format!("ecad.projectprops.{key}")).show(ui)).inner
    }

    /// References and contacts: how cross-references are written and where contact tables go.
    fn reference_rows(&mut self, ui: &mut egui::Ui, ro: bool) {
        prim::caption(ui, tr!("settings.sheets.references_caption"));
        ui.add_enabled_ui(!ro, |ui| {
            prim::PropertyGrid::new().show(ui, |g| {
                g.row(tr!("settings.sheets.style"), |ui| {
                    const STYLES: [ReferenceStyleWord; 3] = [ReferenceStyleWord::Zone, ReferenceStyleWord::ColumnRow, ReferenceStyleWord::Column];
                    let mut k = STYLES.iter().position(|w| *w == self.style).unwrap_or(usize::MAX);
                    if Segmented::new(&mut k, &["105/B3", "105-B-3", "/105.3"]).name("ecad.projectprops.style").show(ui).clicked.is_some()
                        && let Some(w) = STYLES.get(k)
                    {
                        self.style = *w;
                    }
                });
                // Where a coil's contact table goes unless the device says.
                g.row(tr!("settings.sheets.contact_tables"), |ui| {
                    use ecad_model::ContactMirror;
                    use ecad_model::naming::words::Word;
                    let mut k = ContactMirror::ALL.iter().position(|w| *w == self.mirror).unwrap_or(usize::MAX);
                    // The words in the language shown.
                    let words: Vec<&str> = ContactMirror::WORDS.iter().map(|w| crate::text::label(w)).collect();
                    if Select::new(&mut k, &words, tr!("settings.sheets.contact_tables"))
                        .author_id("ecad.projectprops.contact_mirror")
                        .width(size::LABEL_COLUMN)
                        .show(ui)
                        .changed()
                        && let Some(w) = ContactMirror::ALL.get(k)
                    {
                        self.mirror = *w;
                    }
                });
            });
        });
    }

    /// How a tag is written: its digits, its case and a leading `-`, with an example.
    pub(crate) fn tag_scheme_rows(&mut self, g: &mut prim::GridRows<'_>) {
        g.row(tr!("settings.sheets.digits"), |ui| {
            TextEntry::new(&mut self.padding, tr!("settings.sheets.digits")).author_id("ecad.projectsettings.padding").width(SHORT_W).show(ui)
        });
        // The leading - and the case, a writing rule.
        g.row(tr!("settings.sheets.case"), |ui| {
            use ecad_model::naming::tag::Case;
            let mut k = usize::from(self.tag_case == Case::Typed);
            if Segmented::new(&mut k, &[tr!("settings.sheets.upper_case"), tr!("settings.sheets.as_typed")])
                .name("ecad.project.props.tag_case")
                .show(ui)
                .clicked
                .is_some()
            {
                self.tag_case = if k == 1 { Case::Typed } else { Case::Upper };
            }
        });
        g.row("", |ui| {
            let r = Checkbox::new(&mut self.tag_dash, tr!("settings.sheets.leading_on_tags")).show(ui);
            prim::author_id(&r, "ecad.project.props.tag_dash");
            r
        });
        let case = self.tag_case;
        let pad = ecad_electrical::fields::tag_digits_or_default(&self.padding);
        let example =
            ecad_model::naming::tag::normalise("k5", ecad_model::naming::tag::Style { padding: pad, dash: self.tag_dash, case }).unwrap_or_default();
        g.row(tr!("settings.sheets.example"), |ui| {
            let r = control::read_text(
                ui,
                &tr!("settings.sheets.k5_is_written_example", example = example.to_string()),
                Decor::default(),
                tr!("settings.sheets.example"),
            );
            prim::author_id(&r, "ecad.project.props.tag_example");
            r
        });
    }

    /// Tags and numbering: digits, case, leading -, prefixes, provisional tags and the page number step.
    fn tag_rows(&mut self, ui: &mut egui::Ui, ro: bool) {
        prim::caption(ui, tr!("settings.sheets.tags_caption"));
        ui.add_enabled_ui(!ro, |ui| {
            prim::PropertyGrid::new().show(ui, |g| {
                g.row(tr!("settings.sheets.page_step"), |ui| {
                    TextEntry::new(&mut self.step, tr!("settings.sheets.page_step")).author_id("ecad.projectprops.step").width(SHORT_W).show(ui)
                });
                self.tag_scheme_rows(g);
            });
            prim::property_row(ui, tr!("settings.sheets.prefixes"), |ui| {
                egui::Grid::new("ecad.projectsettings.prefixes").num_columns(5).spacing([space::S, 0.0]).show(ui, |ui| {
                    for (i, (k, v)) in self.prefixes.iter_mut().enumerate() {
                        // The symbol by its name, in the language shown, as the library shows it; its key is only the box's stable id, for tests.
                        let name: std::borrow::Cow<'_, str> = match ecad_electrical::symbols::catalogue::by_key(k) {
                            Some(s) => crate::text::label(s.name).into(),
                            // A busbar has no symbol.
                            None if k == ecad_electrical::devices::commands::devices::BUSBAR_KEY => tr!("cmd.busbar").into(),
                            None => k.as_str().into(),
                        };
                        let name = name.as_ref();
                        // A column of its own width, so a name wraps at words and not a letter a line.
                        ui.allocate_ui(egui::vec2(PREFIX_NAME_W, size::CONTROL), |ui| {
                            ui.set_min_width(PREFIX_NAME_W);
                            prim::body(ui, name, true);
                        });
                        TextEntry::new(v, name).author_id(&format!("ecad.projectsettings.prefix.{k}")).width(SHORT_W).show(ui);
                        if i % 2 == 1 {
                            ui.end_row();
                        } else {
                            // Room between the two halves of the table.
                            ui.allocate_space(egui::Vec2::ZERO);
                        }
                    }
                });
            });
        });
        ui.add_enabled_ui(!ro, |ui| {
            prim::property_row(ui, tr!("settings.sheets.type_letters"), |ui| self.letter_rows(ui));
        });
        // Numbering.
        ui.add_space(space::M);
        prim::caption(ui, tr!("settings.sheets.numbering_caption"));
        ui.add_enabled_ui(!ro, |ui| {
            let r = Checkbox::new(&mut self.provisional, tr!("settings.sheets.provisional_tags_until_finalise"))
                .show(ui)
                .on_hover_text(tr!("settings.sheets.new_devices_get_k_1_cables"));
            prim::author_id(&r, "ecad.settings.provisional");
        });
    }

    /// What each type letter stands for: the letters of the project, and those typed as a prefix above.
    fn letter_rows(&mut self, ui: &mut egui::Ui) {
        let typed = self.prefixes.iter().filter_map(|(_, p)| ecad_model::naming::prefix::TagPrefix::typed(p)).map(|p| p.to_string());
        let shown: std::collections::BTreeSet<String> = typed.chain(self.letters_orig.keys().cloned()).collect();
        egui::Grid::new("ecad.projectsettings.letters").num_columns(5).spacing([space::S, 0.0]).show(ui, |ui| {
            for (i, letter) in shown.into_iter().enumerate() {
                let name = tr!("settings.sheets.letter_stands_for", letter = letter.clone());
                ui.allocate_ui(egui::vec2(SHORT_W, size::CONTROL), |ui| prim::body(ui, &letter, true));
                let id = format!("ecad.projectsettings.letter.{letter}");
                TextEntry::new(self.letters.entry(letter).or_default(), &name).author_id(&id).width(LETTER_WORDS_W).show(ui);
                if i % 2 == 1 {
                    ui.end_row();
                } else {
                    // Room between the two halves of the table.
                    ui.allocate_space(egui::Vec2::ZERO);
                }
            }
        });
    }

    /// Revisions: the current revision, the revision scheme, the pending mark and the revision columns.
    fn revision_rows(&mut self, ui: &mut egui::Ui, ro: bool) {
        prim::note(ui, &self.revision, Tone::Neutral);
        ui.add_space(space::S);
        crate::settings::rev_scheme::show(ui, &mut self.scheme, self.scheme_fixed.as_deref(), ro);
        ui.add_space(space::M);
        prim::caption(ui, tr!("settings.sheets.revisions_caption"));
        ui.add_enabled_ui(!ro, |ui| {
            prim::PropertyGrid::new().show(ui, |g| {
                g.row(tr!("settings.sheets.pending_changes"), |ui| {
                    const PENDING: [PendingStyle; 3] = [PendingStyle::Star, PendingStyle::Draft, PendingStyle::Off];
                    let mut k = PENDING.iter().position(|w| *w == self.pending).unwrap_or(0);
                    if Segmented::new(&mut k, &["D*", "E (draft)", tr!("agent.off")])
                        .name("ecad.project.props.revision_pending")
                        .show(ui)
                        .clicked
                        .is_some()
                        && let Some(w) = PENDING.get(k)
                    {
                        self.pending = *w;
                    }
                });
                g.row(tr!("reports.detail.columns"), |ui| {
                    TextEntry::new(&mut self.rev_columns, tr!("reports.detail.columns"))
                        .author_id("ecad.project.props.revision_columns")
                        .width(FIELD_W)
                        .show(ui)
                        .on_hover_text(tr!("settings.sheets.field_header_width_e_g_rev"));
                });
                g.row(tr!("settings.sheets.page_columns"), |ui| {
                    TextEntry::new(&mut self.page_columns, tr!("settings.sheets.page_columns"))
                        .author_id("ecad.project.props.revision_page_columns")
                        .width(FIELD_W)
                        .show(ui)
                        .on_hover_text(tr!("settings.sheets.page_columns_hint"));
                });
            });
            let t = self.rev_columns.trim();
            if !t.is_empty()
                && let Err(e) = ecad_electrical::releases::revisions::parse_columns(t)
            {
                prim::note(ui, &e.to_string(), Tone::Error);
            }
            let t = self.page_columns.trim();
            if !t.is_empty()
                && t != ecad_electrical::releases::revisions::SAME
                && let Err(e) = ecad_electrical::releases::revisions::parse_columns(t)
            {
                prim::note(ui, &e.to_string(), Tone::Error);
            }
        });
    }

    /// Wires and cables: how colours are written, the label height and which wires get a label.
    fn wire_rows(&mut self, ui: &mut egui::Ui, ro: bool) {
        prim::caption(ui, tr!("settings.sheets.wires_caption"));
        ui.add_enabled_ui(!ro, |ui| {
            prim::PropertyGrid::new().show(ui, |g| {
                g.row(tr!("settings.sheets.colours"), |ui| {
                    for (word, shown, name) in [
                        (ColourWords::Code2, tr!("settings.sheets.bn_bu_gn_ye"), "ecad.projectsettings.colours.code2"),
                        (ColourWords::Code3, tr!("settings.sheets.brn_blu_grn_yel"), "ecad.projectsettings.colours.code3"),
                        (ColourWords::Name, tr!("settings.sheets.brown_blue_green_yellow"), "ecad.projectsettings.colours.name"),
                    ] {
                        let r = Radio::new(self.colour_style == word, shown).show(ui);
                        prim::author_id(&r, name);
                        if r.clicked() {
                            self.colour_style = word;
                        }
                    }
                });
                g.row(tr!("settings.sheets.label_height"), |ui| {
                    TextEntry::new(&mut self.label_height, tr!("settings.sheets.label_height"))
                        .author_id("ecad.projectsettings.label_height")
                        .number("mm")
                        .width(SHORT_W * 1.5)
                        .show(ui);
                });
            });
            if let Some(w) = &mut self.labels {
                w.show(ui);
            }
        });
    }
}

/// A text field's width in the Project forms.
const FIELD_W: f32 = size::LABEL_COLUMN * 2.5;
/// A short number's width (columns, digits, a prefix).
const SHORT_W: f32 = size::LABEL_COLUMN / 2.0;
/// A symbol's name beside its prefix box.
const PREFIX_NAME_W: f32 = 200.0;
/// What a type letter stands for.
const LETTER_WORDS_W: f32 = PREFIX_NAME_W;

/// One row of the Revisions dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevRow {
    pub fields: [String; 6],
    /// When it was drawn, checked and approved.
    pub signed: [String; 3],
    /// The values of the project's custom columns ([`Revisions::custom`] order).
    pub extra: Vec<String>,
    pub issued: bool,
    /// The release folder as recorded, and the folder it names once resolved
    /// against the project (read from disk when the window opens and after a change).
    pub released: Option<String>,
    pub folder: Option<std::path::PathBuf>,
    pub folder_exists: bool,
}

/// The Revisions dialog: issued rows read-only, newest first; the pending row's
/// fields write `revision` when they lose focus; Issue asks first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Revisions {
    pub issued: Vec<RevRow>,
    pub pending: [String; 6],
    orig: [String; 6],
    /// The project's custom columns, (field, header), after the
    /// built-in six; the pending row's values and what was last sent.
    pub custom: Vec<(String, String)>,
    pub custom_pending: Vec<String>,
    custom_orig: Vec<String>,
    pub read_only: bool,
    /// The question of Issue Rev B… is open.
    pub confirming: bool,
    pub error: Option<String>,
    /// Shown on a branch other than a release line (its name): Issue is disabled,
    /// saying why, and Merge into main… is offered.
    pub off_main: Option<String>,
}

impl Revisions {
    /// Filled from `projectprops {}`'s reply.
    pub fn from_reply(v: &ProjectReply, read_only: bool) -> Self {
        let custom: Vec<(String, String)> = v
            .revision_columns
            .iter()
            .map(|c| (c.field.clone(), c.header.clone()))
            .filter(|(f, _)| !ecad_electrical::releases::revisions::SIX.contains(&f.as_str()))
            .collect();
        let rows: Vec<RevRow> = v
            .revisions
            .iter()
            .map(|r| RevRow {
                fields: ecad_electrical::releases::revisions::SIX.map(|f| r.field(f).unwrap_or_default().to_string()),
                signed: ecad_electrical::releases::revisions::SIGNED.map(|(_, date)| r.field(date).unwrap_or_default().to_string()),
                extra: custom.iter().map(|(f, _)| r.field(f).unwrap_or_default().to_string()).collect(),
                issued: r.issued,
                released: r.released.clone(),
                folder: None,
                folder_exists: false,
            })
            .collect();
        let mut pending = rows.iter().rev().find(|r| !r.issued).map(|r| r.fields.clone()).unwrap_or_default();
        let custom_pending: Vec<String> =
            rows.iter().rev().find(|r| !r.issued).map(|r| r.extra.clone()).unwrap_or_else(|| vec![String::new(); custom.len()]);
        if pending[0].is_empty() {
            pending[0] = v.pending_rev.clone();
        }
        let mut issued: Vec<RevRow> = rows.into_iter().filter(|r| r.issued).collect();
        issued.reverse();
        Revisions {
            issued,
            orig: pending.clone(),
            pending,
            custom_orig: custom_pending.clone(),
            custom_pending,
            custom,
            read_only,
            confirming: false,
            error: None,
            off_main: None,
        }
    }

    /// Take `fresh` (the project now), keeping what the user typed in the pending row and has not
    /// sent yet.
    pub fn refresh(&mut self, fresh: Revisions) {
        let typed: Vec<Option<String>> = self.pending.iter().zip(self.orig.iter()).map(|(p, o)| (p != o).then(|| p.clone())).collect();
        let typed_custom: Vec<(String, String)> = self
            .custom
            .iter()
            .zip(self.custom_pending.iter().zip(self.custom_orig.iter()))
            .filter(|(_, (p, o))| p != o)
            .map(|((f, _), (p, _))| (f.clone(), p.clone()))
            .collect();
        let (error, confirming) = (self.error.take(), self.confirming);
        *self = fresh;
        for (i, t) in typed.into_iter().enumerate() {
            if let (Some(t), Some(slot)) = (t, self.pending.get_mut(i)) {
                *slot = t;
            }
        }
        for (f, t) in typed_custom {
            if let Some(i) = self.custom.iter().position(|(g, _)| *g == f)
                && let Some(slot) = self.custom_pending.get_mut(i)
            {
                *slot = t;
            }
        }
        self.error = error;
        self.confirming = confirming;
    }

    /// Whether Issue can be pressed: Rev and Description are filled.
    pub fn can_issue(&self) -> bool {
        [0, 2].iter().all(|i| self.pending.get(*i).is_some_and(|v| !v.trim().is_empty()))
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let mut out = None;
        let mut open = true;
        let mut headers: Vec<String> = [
            tr!("history.release_dialog.rev"),
            tr!("history.release_dialog.date"),
            tr!("cables.editor.description"),
            tr!("history.release_dialog.drawn"),
            tr!("history.release_dialog.checked"),
            tr!("history.release_dialog.approved"),
        ]
        .map(String::from)
        .to_vec();
        headers.extend(self.custom.iter().map(|(_, h)| h.clone()));
        headers.push(tr!("devices.renumber_dialog.folder").into());
        let columns = headers.len() + 1;
        egui::Window::new(tr!("settings.sheets.revisions_caption"))
            .id(egui::Id::unique(REVISIONS_ID))
            .collapsible(false)
            .default_width(size::DIALOG_M * 1.2)
            .min_width(size::DIALOG_M * 1.1)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("ecad.revisions.grid").num_columns(columns).striped(true).spacing([space::S, space::XXS]).show(ui, |ui| {
                    for h in &headers {
                        prim::caption(ui, &h.to_uppercase());
                    }
                    ui.label("");
                    ui.end_row();
                    if !self.read_only {
                        for (i, f) in ecad_electrical::releases::revisions::SIX.iter().enumerate() {
                            let Some(v) = self.pending.get_mut(i) else { continue };
                            let w = match *f {
                                "description" => FIELD_W * 0.8,
                                "date" => SHORT_W * 1.75,
                                "rev" => SHORT_W,
                                _ => SHORT_W * 1.25,
                            };
                            let words = headers.get(i).map_or("", String::as_str);
                            let r = TextEntry::new(v, words).author_id(&format!("ecad.revisions.pending.{f}")).width(w).show(ui);
                            if r.lost_focus() && self.orig.get(i) != Some(v) {
                                let p = RevisionParams::one(f, (!v.trim().is_empty()).then(|| v.clone()));
                                out = ecad_engine::commands::line::<Revision>(&p).ok().map(Out::Run);
                                if let Some(o) = self.orig.get_mut(i) {
                                    *o = v.clone();
                                }
                            }
                        }
                        // The custom columns' inputs (`revision {fields}`).
                        for (i, (f, h)) in self.custom.iter().enumerate() {
                            let Some(v) = self.custom_pending.get_mut(i) else { continue };
                            let r = TextEntry::new(v, h).author_id(&format!("ecad.revisions.pending.{f}")).width(SHORT_W * 1.25).show(ui);
                            if r.lost_focus() && self.custom_orig.get(i) != Some(v) {
                                let p = RevisionParams::one(f, (!v.trim().is_empty()).then(|| v.clone()));
                                out = ecad_engine::commands::line::<Revision>(&p).ok().map(Out::Run);
                                if let Some(o) = self.custom_orig.get_mut(i) {
                                    *o = v.clone();
                                }
                            }
                        }
                        // Its folder is not written yet: the note stands in the Folder column and claims its
                        // width, so a grid column never cuts it into letters.
                        let pending = tr!("history.panel.pending");
                        let small = ecad_widgets::tokens::ui_type::SMALL;
                        let w = crate::shell::bar::text_width(ui, pending, small) + space::XS;
                        ui.allocate_ui(egui::vec2(w, small.line), |ui| {
                            ui.set_min_width(w);
                            prim::note(ui, pending, Tone::Provisional)
                        });
                        ui.label("");
                        ui.end_row();
                    }
                    for r in &self.issued {
                        for v in r.fields.iter().chain(r.extra.iter()) {
                            prim::body(ui, v, true);
                        }
                        let rev = r.fields[0].clone();
                        // Open the release folder, or Write… it.
                        match (&r.folder, r.folder_exists) {
                            (Some(f), true) => {
                                let b = ui
                                    .add(Button::new(tr!("agent.busy.open")).kind(Kind::Quiet).small())
                                    .on_hover_text(tr!("settings.sheets.open_f_in_the_file_manager", f = f.display().to_string()));
                                prim::author_id(&b, &format!("ecad.revisions.folder.{rev}"));
                                if b.clicked() {
                                    out = Some(Out::OpenFolder(f.clone()));
                                }
                            }
                            _ => {
                                let b = ui
                                    .add(Button::new(tr!("settings.sheets.write")).kind(Kind::Quiet).small())
                                    .on_hover_text(tr!("settings.sheets.write_rev_rev_s_release_folder", rev = rev.to_string()));
                                prim::author_id(&b, &format!("ecad.revisions.folder.{rev}"));
                                if b.clicked() {
                                    out = Some(Out::Release(Some(rev.clone())));
                                }
                            }
                        }
                        let b = ui
                            .add(Button::new(tr!("settings.sheets.reopen")).small())
                            .on_hover_text(tr!("settings.sheets.reopen_this_revision_read_only"));
                        prim::author_id(&b, &format!("ecad.revisions.open.{rev}"));
                        if b.clicked() {
                            out = Some(Out::Open(rev));
                        }
                        ui.end_row();
                    }
                });
                if let Some(e) = &self.error {
                    prim::note(ui, e, Tone::Error);
                }
                if self.confirming {
                    let rev = self.pending[0].clone();
                    ui.separator();
                    prim::body(ui, &tr!("settings.sheets.issue_rev_rev_the_project_as", rev = rev.to_string()), false);
                    ui.horizontal(|ui| {
                        if ui.add(Button::new(tr!("settings.sheets.issue")).kind(Kind::Primary).small()).clicked() {
                            self.confirming = false;
                            // Fields still being typed go with the issue (one transaction).
                            let mut p = IssuerevisionParams::default();
                            for (i, f) in ecad_electrical::releases::revisions::SIX.iter().enumerate() {
                                if let (Some(v), Some(o)) = (self.pending.get(i), self.orig.get(i))
                                    && v != o
                                    && !v.trim().is_empty()
                                {
                                    p.set(f, Some(v.clone()));
                                }
                            }
                            out = ecad_engine::commands::line::<Issuerevision>(&p).ok().map(Out::Run);
                        }
                        if ui.add(Button::new(tr!("agent.undo_session.cancel")).small()).clicked() {
                            self.confirming = false;
                        }
                    });
                }
                ui.add_space(space::S);
                ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if action(ui, tr!("developer.debugger.close"), Kind::Secondary, "ecad.revisions.close", None).clicked() {
                        out = Some(Out::Close);
                    }
                    if !self.read_only {
                        let rev = self.pending[0].clone();
                        let why = (!self.can_issue()).then_some(ecad_electrical::releases::revisions::FILL_FIRST);
                        // Issue and write the folder in one step.
                        let r =
                            action(ui, &tr!("settings.sheets.release_rev_rev", rev = rev.to_string()), Kind::Primary, "ecad.revisions.release", why);
                        let r = if why.is_none() { r.on_hover_text(tr!("settings.sheets.check_issue_and_write_the_release")) } else { r };
                        if r.clicked() {
                            out = Some(Out::Release(None));
                        }
                        if action(ui, &tr!("settings.sheets.issue_rev_rev", rev = rev.to_string()), Kind::Secondary, "ecad.revisions.issue", why)
                            .clicked()
                        {
                            self.confirming = true;
                        }
                    }
                    if let Some(b) = self.off_main.clone() {
                        if action(ui, tr!("settings.sheets.merge_into_main"), Kind::Secondary, "ecad.revisions.merge", None).clicked() {
                            out = Some(Out::MergeIntoMain);
                        }
                        if action(ui, tr!("settings.sheets.switch_to_main"), Kind::Secondary, "ecad.revisions.switchmain", None).clicked() {
                            out = Some(Out::SwitchToMain);
                        }
                        let rev = self.pending[0].clone();
                        let why = tr!("settings.sheets.revisions_are_issued_on_main_merge", b = b.to_string());
                        action(
                            ui,
                            &tr!("settings.sheets.issue_rev_rev", rev = rev.to_string()),
                            Kind::Secondary,
                            "ecad.revisions.issue.offmain",
                            Some(&why),
                        );
                    }
                });
            });
        if !open {
            out = Some(Out::Close);
        }
        out
    }
}

/// The question a plain `u` across an issued revision stops at. Returns
/// `Some(true)` to undo the issue, `Some(false)` to keep it.
pub(crate) fn issue_undo(ctx: &egui::Context, question: &str) -> Option<bool> {
    let shown = Dialog::new(egui::Id::unique(ISSUE_UNDO_ID), "Undo the issue?", ISSUE_UNDO_ID).small().show(
        ctx,
        |ui| prim::body(ui, question, false),
        |ui| {
            if action(ui, tr!("settings.sheets.undo_the_issue"), Kind::Danger, tr!("settings.sheets.undo_the_issue"), None).clicked() {
                Some(true)
            } else if action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.issueundo.cancel", None).clicked() {
                Some(false)
            } else {
                None
            }
        },
    );
    shown.footer.or(shown.closed.then_some(false))
}

/// What the app and the inspector share: the copy the inspector draws,
/// and what the user asked for, taken by the app after the frame.
#[derive(Debug, Default)]
pub struct PropsShared {
    pub view: PropsView,
    /// The open page's own section, for the Page level while something is selected on it (with nothing selected it
    /// is the same as `view`).
    pub page_view: PropsView,
    pub writable: bool,
    /// Edits: target, key, value (`None`: clear).
    pub edits: Vec<(Target, String, Option<String>)>,
    /// Text typed into a field and not committed yet: its target, key and text. When the selection moves to
    /// another object before the field commits, it is committed to the object it was typed for.
    pub typing: Option<(Target, String, String)>,
    /// Buttons pressed.
    pub buttons: Vec<ecad_electrical::properties::Button>,
    /// A refusal per row key, shown under the field.
    pub errors: BTreeMap<String, crate::AppError>,
    /// A note per row key, shown under the field: what an edit that went through did beyond what was typed (a
    /// short tag written with the project's digits).
    pub notes: BTreeMap<String, String>,
    /// How many frames drew the inspector (tests).
    pub frames: u64,
}

/// The shared state's handle.
pub type Shared = Arc<Mutex<PropsShared>>;

/// `Rev A, 2026-11-08: read-only` (the revision bar's text).
pub(crate) fn revision_bar(rev: &str, date: &str) -> String {
    if date.is_empty() {
        tr!("settings.sheets.rev_rev_read_only", rev = rev.to_string())
    } else {
        tr!("settings.sheets.rev_rev_date_read_only", rev = rev.to_string(), date = date.to_string())
    }
}

// ---------------------------------------------------------------- wire labels

use ecad_model::connectivity::wiring::NumberBy;

/// The Project Settings rows of the wire label rule: one label per net per page or every wire, and
/// the shortest labelled wire (only with every wire); and what one wire number counts
/// (one per net or one per wire). Committed as one `wiresettings` line.
#[derive(Debug, Clone, PartialEq)]
pub struct WireLabels {
    rule_orig: ecad_model::connectivity::wiring::LabelRule,
    /// Which wires get a label.
    pub rule: ecad_model::connectivity::wiring::LabelRule,
    min_orig: String,
    /// Shortest labelled wire, millimetres, as typed.
    pub min_length: String,
    number_by_orig: NumberBy,
    /// What one wire number counts.
    pub number_by: NumberBy,
}

impl WireLabels {
    /// From `wiresettings {}`'s reply.
    pub fn from_reply(w: &WiresettingsReply) -> Self {
        let min = w.label_min_length.to_string();
        WireLabels {
            rule_orig: w.label_rule,
            rule: w.label_rule,
            min_orig: min.clone(),
            min_length: min,
            number_by_orig: w.number_by,
            number_by: w.number_by,
        }
    }

    /// The `wiresettings` line of what changed, `None` when nothing did.
    ///
    /// # Errors
    /// `Shortest labelled wire is 0 to 100 mm.`
    pub fn line(&self) -> Result<Option<String>, AppError> {
        let mut p = WiresettingsParams::default();
        if self.rule != self.rule_orig {
            p.label_rule = Some(self.rule);
        }
        if self.min_length.trim() != self.min_orig {
            p.label_min_length = Some(ecad_electrical::fields::label_min_length(&self.min_length).map_err(AppError::from)?);
        }
        if self.number_by != self.number_by_orig {
            p.number_by = Some(self.number_by);
        }
        if p.label_rule.is_none() && p.label_min_length.is_none() && p.number_by.is_none() {
            return Ok(None);
        }
        ecad_engine::commands::line::<Wiresettings>(&p).map(Some).map_err(AppError::from)
    }

    /// Which wires get a label.
    pub(crate) fn rule_row(&mut self, g: &mut prim::GridRows<'_>) {
        g.row(tr!("settings.sheets.labels"), |ui| {
            for (rule, shown, name) in [
                (
                    ecad_model::connectivity::wiring::LabelRule::Net,
                    tr!("settings.sheets.one_per_net_per_page"),
                    "ecad.projectsettings.label_rule.net",
                ),
                (ecad_model::connectivity::wiring::LabelRule::Each, tr!("settings.sheets.every_wire"), "ecad.projectsettings.label_rule.each"),
            ] {
                let r = Radio::new(self.rule == rule, shown).show(ui);
                prim::author_id(&r, name);
                if r.clicked() {
                    self.rule = rule;
                }
            }
        });
    }

    /// What one wire number counts.
    pub(crate) fn number_row(&mut self, g: &mut prim::GridRows<'_>) {
        g.row(tr!("settings.sheets.wire_numbers"), |ui| {
            for (by, shown, name) in [
                (NumberBy::Net, tr!("settings.sheets.one_per_net"), "ecad.projectsettings.number_by.net"),
                (NumberBy::Conductor, tr!("settings.sheets.one_per_wire"), "ecad.projectsettings.number_by.conductor"),
            ] {
                let r = Radio::new(self.number_by == by, shown).show(ui);
                prim::author_id(&r, name);
                if r.clicked() {
                    self.number_by = by;
                }
            }
        });
    }

    fn show(&mut self, ui: &mut egui::Ui) {
        prim::PropertyGrid::new().show(ui, |g| {
            self.rule_row(g);
            let each = self.rule == ecad_model::connectivity::wiring::LabelRule::Each;
            g.row(tr!("settings.sheets.shortest_wire"), |ui| {
                ui.add_enabled_ui(each, |ui| {
                    TextEntry::new(&mut self.min_length, tr!("settings.sheets.shortest_wire"))
                        .author_id("ecad.projectsettings.label_min_length")
                        .number("mm")
                        .width(SHORT_W * 1.5)
                        .show(ui);
                });
            });
            self.number_row(g);
        });
    }
}
