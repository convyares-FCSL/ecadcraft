//! **Report a problem** (the Help menu and Home): a window that shows the whole text a report has before anything leaves the
//! computer. **Open on GitHub** opens the repository's bug form in the browser with that text filled in, **Copy** puts it on
//! the clipboard. The app sends nothing itself.
//!
//! # Semantics
//! - The text is what the person typed, the version and build, the system, the screen, and the last error shown.
//! - Nothing of the project goes with it. An error's words may hold a tag, a name or a path, so only words that are ECAD's own
//!   (its message catalogues) and are not a text of the open project stay ([`own_words`]); the rest is an ellipsis. Where the
//!   project is not open any more or cannot be read to tell, none of the error's words stay.

use std::collections::HashSet;
use std::sync::OnceLock;

use ecad_electrical::language::catalog::{Message, catalogs};
use ecad_model::naming::web::WebAddress;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextArea, code_view, link};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;

/// The window's stable id, and its parts'.
pub const WINDOW: &str = "ecad.report";
pub const HAPPENED: &str = "ecad.report.happened";
pub const TEXT: &str = "ecad.report.text";
pub const OPEN: &str = "ecad.report.open";
pub const COPY: &str = "ecad.report.copy";
pub const SECURITY: &str = "ecad.report.security";

/// The repository's bug form, and where a vulnerability is reported in private (`SECURITY.md`).
const FORM: &str = "https://github.com/convyares-FCSL/ecadcraft/issues/new?template=bug_report.yml";
pub const PRIVATE: &str = "https://github.com/convyares-FCSL/ecadcraft/security/advisories/new";

const WIDTH: f32 = 720.0;
/// Stands for words that are left out.
const LEFT_OUT: &str = "\u{2026}";

/// An error the app showed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastError {
    /// The command that was refused, if it was one.
    pub command: Option<String>,
    pub words: String,
    /// The project open then: its names are looked for in the words, so the words go only while it is open.
    pub project: Option<ecad_model::ProjectId>,
}

/// The window while it is open.
#[derive(Debug, Clone, Default)]
pub struct ReportProblem {
    /// What the person typed.
    pub happened: String,
    /// The last error, with nothing of the project in it.
    error: Option<String>,
}

/// A report's text, in the parts the bug form has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub happened: String,
    pub version: String,
    pub system: String,
    pub screen: String,
    pub error: Option<String>,
}

impl Report {
    /// The system, the screen and the last error, a line each.
    fn about(&self) -> String {
        [
            tr!("shell.report.text_system", system = self.system.clone()),
            tr!("shell.report.text_screen", screen = self.screen.clone()),
            tr!("shell.report.text_error", error = self.error.as_deref().unwrap_or("\u{2013}").to_string()),
        ]
        .join("\n")
    }

    /// All of it, as the window shows it and Copy copies it.
    pub fn text(&self) -> String {
        let version = tr!("shell.report.text_version", version = self.version.clone());
        [tr!("shell.report.text_happened"), self.happened.trim(), "", version.as_str(), self.about().as_str(), ""].join("\n")
    }

    /// The address of the bug form with this text in its fields; without what happened where that makes it longer than an
    /// address can be, and whether it was left out.
    pub fn address(&self) -> (String, bool) {
        // The form's platforms are the systems' own names.
        let platform = self.system.split(',').next().unwrap_or_default();
        let with = |fields: &[(&str, &str)]| fields.iter().fold(FORM.to_string(), |a, (k, v)| format!("{a}&{k}={}", encoded(v)));
        let about = self.about();
        let rest = [("version", self.version.as_str()), ("platform", platform), ("logs", about.as_str())];
        let whole = with(&[&[("what", self.happened.trim())], &rest[..]].concat());
        if WebAddress::new(&whole).is_ok() { (whole, false) } else { (with(&rest), true) }
    }
}

/// `text` as a value in a web address: every byte but letters, digits, `-`, `.` and `_` as `%` and its number.
fn encoded(text: &str) -> String {
    let byte = |b: u8| if b.is_ascii_alphanumeric() || b"-._".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") };
    text.bytes().map(byte).collect()
}

/// Every word of ECAD's messages, in lower case, in each language.
fn vocabulary() -> &'static HashSet<String> {
    static WORDS: OnceLock<HashSet<String>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let messages = catalogs().languages.iter().flat_map(|(_, m)| m.values());
        let texts = messages.flat_map(|m| match m {
            Message::Text(t) => [t.as_str(), ""],
            Message::Plural { one, other, .. } => [one.as_str(), other.as_str()],
        });
        texts.flat_map(|t| t.split(|c: char| !c.is_alphabetic())).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
    })
}

/// `words` with nothing of a project in them: what is one of `texts` (a project's own), what is in quotation marks, a path,
/// anything with a digit or a sign in it, a capital inside a sentence and every word ECAD's messages do not have are left out.
pub fn own_words(words: &str, texts: &[String]) -> String {
    let mut said = words.replace(char::is_control, " ");
    let mut named: Vec<&String> = texts.iter().filter(|t| t.chars().count() > 1 && words.contains(t.as_str())).collect();
    // The longest first: a name may have another in it.
    named.sort_by_key(|t| std::cmp::Reverse(t.len()));
    for t in named {
        said = said.replace(t.as_str(), LEFT_OUT);
    }
    for quote in [('"', '"'), ('\u{201c}', '\u{201d}'), ('\u{201e}', '\u{201c}'), ('\u{ab}', '\u{bb}'), ('`', '`')] {
        while let Some((a, rest)) = said.split_once(quote.0) {
            // One that is never closed goes on to the end.
            let after = rest.split_once(quote.1).map_or("", |(_, z)| z);
            said = format!("{a} {LEFT_OUT} {after}");
        }
    }
    let tokens: Vec<&str> = said.split_whitespace().collect();
    // A path may have spaces: it is everything from its first part to its last, and a file's name alone everything before it.
    let ending = format!(".{}", ecad_file::binding::ENDING);
    let in_path = |t: &&str| t.contains(['/', '\\']) || t.contains(ending.as_str());
    let first = tokens.iter().position(in_path).map(|i| if tokens.get(i).is_some_and(|t| t.contains(['/', '\\'])) { i } else { 0 });
    let path = first.zip(tokens.iter().rposition(in_path));
    let mut out: Vec<&str> = Vec::new();
    let mut starts = true;
    for (i, t) in tokens.iter().enumerate() {
        let word = t.trim_end_matches(['.', ',', ':', ';', '!', '?', ')']).trim_start_matches('(');
        let capital = word.chars().next().is_some_and(char::is_uppercase);
        let next_capital = tokens.get(i + 1).is_some_and(|n| n.chars().next().is_some_and(char::is_uppercase));
        let plain = !word.is_empty() && word.split('\'').all(|w| !w.is_empty() && w.chars().all(char::is_alphabetic) && known(w));
        let own = word == "ECAD" || plain && (!capital || starts && !next_capital);
        let hidden = !own || path.is_some_and(|(a, z)| (a..=z).contains(&i));
        starts = t.ends_with(['.', '!', '?', ':']);
        if !hidden {
            out.push(t);
        } else if out.last() != Some(&LEFT_OUT) {
            out.push(LEFT_OUT);
        }
    }
    out.join(" ")
}

/// Whether ECAD's messages have `word`.
fn known(word: &str) -> bool {
    vocabulary().contains(&word.to_lowercase())
}

/// Every text in `value` that a person may have written: not a lone word in small letters, which is one of the file's own.
fn written(value: &serde_json::Value, out: &mut Vec<String>) {
    let mut text = |t: &str| {
        if t.chars().any(|c| c.is_whitespace() || c.is_uppercase() || c.is_ascii_digit()) {
            out.push(t.trim().to_string());
        }
    };
    match value {
        serde_json::Value::String(t) => text(t),
        serde_json::Value::Array(v) => v.iter().for_each(|v| written(v, out)),
        serde_json::Value::Object(m) => {
            m.keys().for_each(|k| text(k));
            m.values().for_each(|v| written(v, out));
        }
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => {}
    }
}

/// The screen's size in its own pixels and how large the interface is on it: `1920 x 1080, 125 %`.
pub(crate) fn screen(ctx: &egui::Context) -> String {
    let scale = ctx.pixels_per_point();
    let size = ctx.input(|i| i.viewport().monitor_size).unwrap_or_else(|| ctx.content_rect().size()) * scale;
    format!("{:.0} x {:.0}, {:.0} %", size.x, size.y, scale * 100.0)
}

impl App {
    /// Remember `words` as the last error shown, `command` the one refused.
    pub(crate) fn note_error(&mut self, command: Option<&str>, words: &str) {
        let command = command.filter(|c| ecad_engine::commands::schema_of(c).is_some()).map(str::to_string);
        let project = self.open_project_id();
        self.dialogs.last_error = Some(LastError { command, words: words.to_string(), project });
    }

    /// Show `words`, why something could not be done, in a dialog.
    pub(crate) fn show_error(&mut self, words: String) {
        self.note_error(None, &words);
        self.dialogs.notice = Some(words);
    }

    /// Open the window.
    pub fn open_report_problem(&mut self) {
        let error = self.dialogs.last_error.clone().map(|e| {
            let said = self.texts_of(e.project).map_or_else(|| LEFT_OUT.to_string(), |texts| own_words(&e.words, &texts));
            e.command.map_or_else(|| said.clone(), |c| format!("{c}: {said}"))
        });
        self.dialogs.report = Some(ReportProblem { happened: String::new(), error });
    }

    fn open_project_id(&mut self) -> Option<ecad_model::ProjectId> {
        let p = self.project.clone().filter(|_| self.project_open())?;
        p.read(&mut self.cad.session, |p, _| p.id).ok()
    }

    /// The texts of `project`; none of them when an error came with no project open, `None` when it is not the one open or
    /// cannot be read.
    fn texts_of(&mut self, project: Option<ecad_model::ProjectId>) -> Option<Vec<String>> {
        let mut texts = Vec::new();
        if project.is_some() {
            if self.open_project_id() != project {
                return None;
            }
            let doc = self.read_doc(|d| serde_json::to_value(d).ok()).flatten()?;
            written(&doc, &mut texts);
            texts.extend(self.header().name);
        }
        Some(texts)
    }

    /// The report as it would go now.
    pub fn report(&self, ctx: &egui::Context) -> Option<Report> {
        let r = self.dialogs.report.as_ref()?;
        let build = match env!("ECAD_BUILD") {
            "" => String::new(),
            commit => format!(" ({commit})"),
        };
        Some(Report {
            happened: r.happened.clone(),
            version: format!("{}{build}", env!("CARGO_PKG_VERSION")),
            system: crate::shell::host::host().system.clone(),
            screen: screen(ctx),
            error: r.error.clone(),
        })
    }

    /// Draw the window.
    pub(crate) fn report_problem_window(&mut self, ctx: &egui::Context) {
        let Some(report) = self.report(ctx) else { return };
        let Some(state) = self.dialogs.report.as_mut() else { return };
        let (address, too_long) = report.address();
        let text = report.text();
        let mut asked = None;
        let shown = Dialog::new(egui::Id::unique("ecad_app_report"), tr!("shell.report.title"), WINDOW).width(WIDTH).show(
            ctx,
            |ui| {
                prim::body(ui, tr!("shell.report.what_happened"), false);
                TextArea::new(&mut state.happened, tr!("shell.report.what_happened")).author_id(HAPPENED).rows(6).show(ui);
                ui.add_space(space::M);
                prim::body(ui, tr!("shell.report.this_goes"), false);
                egui::ScrollArea::vertical().id_salt("ecad.report.scroll").max_height(200.0).show(ui, |ui| {
                    let r = code_view(ui, &text, tr!("shell.report.this_goes"), None);
                    prim::author_id(&r, TEXT);
                });
                ui.add_space(space::S);
                prim::body(ui, tr!("shell.report.nothing_of_the_project"), true);
                if too_long {
                    prim::note(ui, tr!("shell.report.too_long"), prim::Tone::Neutral);
                }
                ui.horizontal(|ui| {
                    ui.set_min_height(ecad_widgets::tokens::size::CONTROL);
                    prim::body(ui, tr!("shell.report.security"), true);
                    let r = link(ui, tr!("shell.report.security_link"));
                    prim::author_id(&r, SECURITY);
                    if r.on_hover_text(PRIVATE).clicked() {
                        asked = Some(PRIVATE.to_string());
                    }
                });
            },
            |ui| {
                let open = action(ui, tr!("shell.report.open_on_github"), Kind::Primary, OPEN, None).clicked();
                let copy = action(ui, tr!("shell.report.copy"), Kind::Secondary, COPY, None).clicked();
                (open, copy)
            },
        );
        let (open, copy) = shown.footer;
        if open {
            asked = Some(address);
        }
        if copy || open && too_long {
            ctx.copy_text(text);
            crate::shell::status_bar::say(ctx, tr!("shell.report.copied"));
        }
        if let Some(address) = asked {
            crate::shell::web::open(ctx, &address);
        }
        if shown.closed {
            self.dialogs.report = None;
        }
    }
}
