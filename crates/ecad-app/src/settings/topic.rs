//! Settings' topic pages (Sheet and frame, Tags and numbering, References and contacts, Wires and cables, Terminals
//! and connectors, Parts list, PLC, Panel, power and ratings, Revisions; Text styles takes its defaults from here
//! too).
//!
//! **A topic page is where you set something.** It holds the project's own rows for that topic (the project
//! settings copy, [`crate::settings::sheets::ProjectProps`], drawn as one [`Part`]; OK writes what changed as one
//! `projectprops`) and then the topic's **Defaults**: every registry entry whose group belongs to the topic
//! ([`TOPICS`]) and that no row above sets, with its value, its origin badge and Reset. A default applies on its own through `setdefault`, as
//! in Standards, and its "Where it comes from" opens Standards at its chain, so every default keeps exactly one
//! entry there. The values are Standards' rows ([`crate::settings::standards_list::DefaultsSource`], with its
//! update map); nothing here keeps a copy of the project.
//!
//! Terminals and connectors also holds the project's strip defaults ([`crate::settings::strip_defaults`]) above its
//! Defaults.
//!
//! Not on a topic page: the potentials (Wiring ▸ Potentials), symbol sources (Library), page and object values
//! (Properties), the watermark and the print date (Release, Publish), and a default whose group no topic names (it stays
//! in Standards alone).

use std::collections::BTreeMap;

use ecad_electrical::defaults::plc::TypeColour;
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_model::Word;
use ecad_model::registry::{Entry, Kind, Level, Source};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::settings::Section;
use crate::settings::sheets::{Part, Popout};
use crate::settings::standards_list::{choice_shown, is_connector_type, source_tone, source_word, typed_value};
use crate::shell::app::App;

/// Each topic page's registry groups: the defaults it shows. A group named by no topic stays in Standards alone.
pub const TOPICS: &[(Section, &[&str])] = &[
    (Section::Sheet, &["Cover", "Title block", "Report tables", "Print"]),
    (Section::TextStyles, &["Text"]),
    (Section::Tags, &["Tags"]),
    (Section::References, &["Reference arrows"]),
    (Section::Wires, &["Wires", "Wire labels", "Wire numbers"]),
    (Section::Terminals, &["Terminals", "Connectors", "Terminal strip pages"]),
    (Section::PartsList, &["BOM"]),
    (Section::Plc, &["PLC"]),
    (Section::Panel, &["Panel", "Power", "Rating"]),
    (Section::Revisions, &["Revisions"]),
];

/// Defaults that sit on another topic than their group's: the printed date format is read with the revisions, which
/// contacts the contact tables list with where those tables go.
const MOVED: &[(&str, Section)] = &[
    ("print.date_format", Section::Revisions),
    ("text.tag.form", Section::TextStyles),
    ("print.contact_table_gap", Section::References),
    ("print.contact_table_rows", Section::References),
];

/// Defaults a topic's own rows already set (the project settings copy): left out of its Defaults, so nothing is set
/// in two places on one page. By their key; [`OWN_ENTRIES`] are the others, and [`in_text_table`] the texts of Text styles.
const OWN_ROWS: &[&str] = &[
    ecad_model::naming::builtins::TAG_PADDING,
    ecad_model::naming::tag::DASH_KEY,
    ecad_model::naming::tag::CASE_KEY,
    ecad_model::naming::builtins::COLOUR_STYLE,
    ecad_electrical::releases::revisions::COLUMNS_KEY,
    ecad_electrical::releases::revisions::PAGE_COLUMNS_KEY,
    ecad_electrical::releases::revisions::PENDING_KEY,
];
static OWN_ENTRIES: &[&Entry] = &[
    &ecad_electrical::defaults::wires::WIRING_LABEL_RULE,
    &ecad_electrical::defaults::wires::WIRING_LABEL_MIN_LENGTH,
    &ecad_drawing_style::defaults::text::FONT,
];

/// Stable ids (author ids): a default's value, Apply, Reset and its link to Standards, each followed by `.<key>`.
pub const VALUE: &str = "ecad.topic.value";
pub const APPLY: &str = "ecad.topic.apply";
pub const RESET: &str = "ecad.topic.reset";
pub const CHAIN: &str = "ecad.topic.chain";

/// The value entry's width.
const VALUE_W: f32 = 240.0;
/// The setting's name column.
const NAME_W: f32 = 260.0;
/// A value longer than this many characters is read on one line this wide, and typed in Standards.
const LONG: usize = 40;
const LONG_W: f32 = 320.0;
/// The foot's height, and the widest a topic page's rows grow.
const FOOT_H: f32 = 44.0;
const MAX_W: f32 = 900.0;

/// The topic pages' state: the values being typed, by registry key, and the last refusal.
#[derive(Debug, Default)]
pub struct TopicView {
    /// Registry key → (the value it was typed over, the text). A value changed elsewhere (undo, Standards) drops the typing.
    edits: BTreeMap<&'static str, (String, String)>,
    error: Option<(&'static str, String)>,
    /// The name being typed for a connector type of one's own.
    naming: Option<String>,
    /// The default to scroll to and put the keyboard on, by its key, once.
    pub(crate) go: Option<&'static str>,
}

/// Whether `entry` shows or hides a kind of text in Text styles' table; the texts beside a symbol have a card of their own.
fn in_text_table(entry: &Entry) -> bool {
    let shows = |k: &ecad_model::look::TextKind| ecad_drawing_style::text::show_entry(*k).is_some_and(|e| e.key == entry.key);
    crate::inspector::ticks::rank(entry.key).is_none() && ecad_model::look::TextKind::ALL.iter().any(shows)
}

/// The topic whose Defaults have `entry`, if any: none for one a page's own row sets.
pub fn topic_of(entry: &Entry) -> Option<Section> {
    if let Some((_, s)) = MOVED.iter().find(|(k, _)| *k == entry.key) {
        return Some(*s);
    }
    if OWN_ROWS.contains(&entry.key) || OWN_ENTRIES.iter().any(|e| e.key == entry.key) || in_text_table(entry) {
        return None;
    }
    TOPICS.iter().find(|(_, groups)| groups.contains(&entry.group)).map(|(s, _)| *s)
}

/// The registry entries topic `sec` shows, in the registry's order.
pub fn entries(sec: Section) -> impl Iterator<Item = &'static Entry> {
    crate::settings::standards_list::entries().filter(move |e| topic_of(e) == Some(sec))
}

/// Whether `sec` is a topic page: drawn by [`show`], laid out to the body's height with its own scroll and foot.
pub fn is_topic(sec: Section) -> bool {
    matches!(
        sec,
        Section::TextStyles
            | Section::Sheet
            | Section::Tags
            | Section::References
            | Section::Wires
            | Section::Terminals
            | Section::PartsList
            | Section::Plc
            | Section::Panel
            | Section::Revisions
    )
}

/// The project's own rows a topic page shows, if it has any.
fn part(sec: Section) -> Option<Part> {
    match sec {
        Section::Sheet => Some(Part::Sheet),
        Section::Tags => Some(Part::Tags),
        Section::References => Some(Part::References),
        Section::Wires => Some(Part::Wires),
        Section::Revisions => Some(Part::Revisions),
        Section::TextStyles => Some(Part::Text),
        _ => None,
    }
}

/// Draw topic page `sec`: its own rows, then its defaults, scrolling together above the foot (OK and Cancel for the
/// own rows), which stays in view at the bottom.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui, sec: Section) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
        return;
    }
    let part = part(sec);
    if part.is_some() && t.dialogs.project_props.as_ref().is_none_or(|d| d.popout != Popout::Settings) {
        t.fill_project_props(Popout::Settings);
    }
    let full = ui.max_rect();
    let foot_h = if part.is_some() { foot_height(t) } else { 0.0 };
    let body = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), full.bottom() - foot_h));
    crate::settings::in_rect(ui, body, "ecad.topic.body", |ui| {
        egui::ScrollArea::vertical().id_salt(("ecad.topic.scroll", sec.name())).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(MAX_W));
            if sec == Section::TextStyles {
                default_rows(t, ui, "beside", tr!("settings.topic.beside_a_symbol"), |e| crate::inspector::ticks::rank(e.key));
                ui.add_space(space::XL);
                ecad_widgets::prim::read_value(ui, tr!("settings.project.each_kind_of_text_its_height"));
                ui.add_space(space::S);
            }
            if let (Some(p), Some(d)) = (part, t.dialogs.project_props.as_mut()) {
                d.rows_in(ui, p);
                ui.add_space(space::XL);
            }
            if sec == Section::Terminals {
                crate::settings::strip_defaults::show(t, ui);
                crate::settings::connector_types::show(t, ui);
            }
            if sec == Section::Panel {
                crate::settings::power_groups::show(t, ui);
            }
            defaults(t, ui, sec);
        });
    });
    if part.is_some() {
        foot(t, ui, full, foot_h, MAX_W);
    }
}

/// The height of [`foot`]: more where it has a refusal to show.
pub(crate) fn foot_height(t: &App) -> f32 {
    FOOT_H + t.dialogs.project_props.as_ref().map_or(0.0, |d| if d.error.is_some() { FOOT_H } else { 0.0 })
}

/// OK and Cancel for the project settings copy, along the bottom of `full` and at most `max_w` wide.
pub(crate) fn foot(t: &mut App, ui: &mut egui::Ui, full: egui::Rect, foot_h: f32, max_w: f32) {
    let foot = egui::Rect::from_min_max(egui::pos2(full.left(), full.bottom() - foot_h), full.max);
    let out = crate::settings::in_rect(ui, foot, "ecad.topic.foot", |ui| {
        let w = ui.available_width().min(max_w);
        t.dialogs.project_props.as_mut().and_then(|d| d.foot(ui, w))
    });
    if let Some(o) = out {
        t.project_props_out(o);
    }
}

/// What a Defaults row asked for this frame.
enum Do {
    Apply(&'static Entry, String),
    Reset(&'static Entry),
    Chain(&'static str),
}

/// The topic's defaults as a card: one row each, its value (typed; Enter or Apply sets the project's), the level it
/// comes from, Reset when the project sets it, and the link to its chain in Standards.
pub(crate) fn defaults(t: &mut App, ui: &mut egui::Ui, sec: Section) {
    // The texts beside a symbol have a card of their own, above.
    let above = |e: &Entry| sec == Section::TextStyles && crate::inspector::ticks::rank(e.key).is_some();
    default_rows(t, ui, sec.name(), tr!("library.details.defaults"), |e| (topic_of(e) == Some(sec) && !above(e)).then_some(0));
}

/// The defaults `rank` gives a place as such a card, in that order; `id` keeps its grid apart.
pub(crate) fn default_rows(t: &mut App, ui: &mut egui::Ui, id: &str, title: &str, rank: impl Fn(&Entry) -> Option<usize>) {
    crate::settings::standards::sync(t);
    let writable = t.project_open() && !t.header().read_only;
    let mut rows: Vec<(&'static Entry, String, Source)> = crate::settings::standards_list::entries()
        .filter(|e| rank(e).is_some())
        .filter_map(|e| {
            let src = &t.settings.standards.defaults;
            let k = src.key_of(e.key)?;
            Some((e, src.value(k)?.to_string(), src.from(k)?))
        })
        .collect();
    rows.sort_by_key(|(e, _, _)| rank(e));
    if rows.is_empty() {
        return;
    }
    let mut todo = None;
    let own = t.settings.standards.defaults.connector_types.clone();
    let fields = t.settings.standards.defaults.user_fields.clone();
    let view = &mut t.settings.topic;
    crate::settings::card(
        ui,
        title,
        |ui| {
            ui.label(egui::RichText::new(tr!("settings.topic.defaults_note")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
        },
        |ui| {
            egui::Grid::new(("ecad.topic.defaults", id)).num_columns(4).spacing([space::M, space::S]).show(ui, |ui| {
                for (e, current, from) in &rows {
                    // A user field goes by the name the project gave it.
                    let field = crate::inspector::ticks::user_field(e.key).map(|n| crate::inspector::ticks::user_name(&fields, n));
                    let label = field.as_deref().unwrap_or_else(|| crate::text::label(e.label));
                    let (r, at) = ui.allocate_exact_size(egui::vec2(NAME_W, ecad_widgets::tokens::size::CONTROL), egui::Sense::hover());
                    let go = view.go == Some(e.key);
                    if go {
                        at.scroll_to_me(Some(egui::Align::Center));
                        view.go = None;
                    }
                    let g = ui.painter().layout(
                        label.to_string(),
                        crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY),
                        ecad_widgets::color(ecad_widgets::SHELL.text_2),
                        NAME_W,
                    );
                    ui.painter().galley(egui::pos2(r.left(), r.center().y - g.size().y / 2.0), g, ecad_widgets::color(ecad_widgets::SHELL.text_2));
                    let settable = e.allows(Level::Project);
                    let on = writable && settable;
                    let id = format!("{VALUE}.{}", e.key);
                    // A choice is picked from its words and a switch is flipped, each in the language shown and set at
                    // once; any other value is typed as it is stored, and Apply (or Enter) sets it.
                    let mut typed: Option<String> = None;
                    match e.kind {
                        Kind::Choice(words) => {
                            let shown: Vec<&str> = words.iter().map(|w| choice_shown(e, w)).collect();
                            let mut k = words.iter().position(|w| w.eq_ignore_ascii_case(current)).unwrap_or(usize::MAX);
                            let colour = TypeColour::parse(current)
                                .filter(|_| words == TypeColour::WORDS)
                                .and_then(crate::plc::colours::hue_of)
                                .map(|h| ecad_model::palette::wire::WireColors::one(h.shown()));
                            let r = ui
                                .add_enabled_ui(on, |ui| Select::new(&mut k, &shown, label).author_id(&id).swatch(colour).width(VALUE_W).show(ui))
                                .inner;
                            if go {
                                r.request_focus();
                            }
                            if r.changed()
                                && let Some(w) = words.get(k)
                            {
                                todo = Some(Do::Apply(e, (*w).to_string()));
                            }
                        }
                        Kind::Flag => {
                            let yes = ecad_model::naming::words::flag(current).unwrap_or(false);
                            let r = crate::settings::pages::switch(ui, yes, on, label);
                            ecad_widgets::prim::author_id(&r, &id);
                            if go {
                                r.request_focus();
                            }
                            if r.clicked() && on {
                                todo = Some(Do::Apply(e, ecad_model::naming::words::flag_word(!yes).to_string()));
                            }
                        }
                        _ if is_connector_type(e) => {
                            let naming = &mut view.naming;
                            let pick = |ui: &mut egui::Ui| crate::settings::connector_types::pick(ui, &id, label, VALUE_W, &own, current, naming);
                            let (r, picked) = ui.add_enabled_ui(on, pick).inner;
                            if go {
                                r.request_focus();
                            }
                            if let Some(w) = picked {
                                todo = Some(Do::Apply(e, w));
                            }
                        }
                        _ if current.chars().count() > LONG => {
                            // A long value (a list of fields) is read here on one line, ending in an ellipsis, the whole of
                            // it on hover; it is typed in Standards, where "Where it comes from" goes.
                            let r = ui
                                .allocate_ui(egui::vec2(LONG_W, ecad_widgets::tokens::size::CONTROL), |ui| {
                                    ui.set_max_width(LONG_W);
                                    ui.add(
                                        egui::Label::new(egui::RichText::new(current.as_str()).color(ecad_widgets::color(ecad_widgets::SHELL.text)))
                                            .truncate(),
                                    )
                                })
                                .inner;
                            ecad_widgets::prim::author_id(&r, &id);
                        }
                        _ => {
                            let slot = view.edits.entry(e.key).or_insert_with(|| (current.clone(), current.clone()));
                            if slot.0 != *current {
                                *slot = (current.clone(), current.clone());
                            }
                            let edit = &mut slot.1;
                            let resp = ui.add_enabled_ui(on, |ui| TextEntry::new(edit, label).author_id(&id).width(VALUE_W).show(ui)).inner;
                            if go {
                                resp.request_focus();
                            }
                            let t = edit.trim().to_string();
                            if t != *current {
                                if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && on {
                                    todo = Some(Do::Apply(e, t.clone()));
                                }
                                typed = Some(t);
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        ecad_widgets::prim::badge(ui, source_word(*from), source_tone(*from));
                        if let Some(t) = &typed {
                            let a = ui.add_enabled(writable, egui::Button::new(tr!("settings.standards.apply")));
                            ecad_widgets::prim::author_id(&a, &format!("{APPLY}.{}", e.key));
                            if a.clicked() {
                                todo = Some(Do::Apply(e, t.clone()));
                            }
                        } else if *from == Source::Project {
                            let r = ui.add_enabled(writable, egui::Button::new(tr!("inspector.reset")));
                            ecad_widgets::prim::author_id(&r, &format!("{RESET}.{}", e.key));
                            if r.clicked() {
                                todo = Some(Do::Reset(e));
                            }
                        }
                    });
                    let link = ui.link(tr!("settings.topic.where_it_comes_from"));
                    ecad_widgets::prim::author_id(&link, &format!("{CHAIN}.{}", e.key));
                    if link.clicked() {
                        todo = Some(Do::Chain(e.key));
                    }
                    ui.end_row();
                    if let Some((k, why)) = &view.error
                        && *k == e.key
                    {
                        ui.label("");
                        ui.label(egui::RichText::new(why).small().color(ecad_widgets::color(ecad_widgets::SHELL.error)));
                        ui.end_row();
                    }
                }
            });
            if !writable {
                ui.label(egui::RichText::new(tr!("inspector.checks_tab.the_project_is_read_only")).small().weak());
            }
        },
    );
    match todo {
        Some(Do::Chain(key)) => t.open_standards(Some(key)),
        Some(Do::Apply(e, typed)) => {
            let call = typed_value(e, &typed, t.settings.standards.defaults.unit)
                .and_then(|v| default_cmds::json_stored_text(e, &serde_json::Value::String(v)))
                .map(|s| default_cmds::call(e.key, Level::Project, Target::Project, Some(&s)));
            let refusal = match call {
                Ok(c) => t.run_typed::<default_cmds::Setdefault>(&c),
                Err(why) => Some(why.to_string()),
            };
            settle(t, e, refusal);
        }
        Some(Do::Reset(e)) => {
            let refusal = t.run_typed::<default_cmds::Setdefault>(&default_cmds::call(e.key, Level::Project, Target::Project, None));
            settle(t, e, refusal);
        }
        None => {}
    }
}

/// After a default was set or reset: its typing is dropped (the row shows the new value) unless it was refused.
fn settle(t: &mut App, e: &'static Entry, refusal: Option<String>) {
    let v = &mut t.settings.topic;
    match refusal {
        Some(why) => v.error = Some((e.key, why)),
        None => {
            v.edits.remove(e.key);
            v.error = None;
        }
    }
}
