//! **Restore this page's defaults**: the project's own values on a page of Settings taken off in one step, so that the
//! standard's show. It says first what would change, each value as it is and as it would be
//! ([`ecad_electrical::styles::commands::restore`]).
//!
//! What a person typed as content stays: the project's details, what a letter stands for, parts and load groups, and the page
//! types, styles and types made for the project. A page with nothing else has no button.

use ecad_electrical::commands::request::Request as _;
use ecad_electrical::styles::commands::restore::{OwnSetting, Restored, Restoredefaults, RestoredefaultsParams, RestoredefaultsReply};
use ecad_model::objects::checks::CheckKind;
use ecad_model::objects::fields::FieldId;
use ecad_model::registry::{Kind, Resolved, Source};
use ecad_model::{ContactMirror, LengthUnit, SheetSpec, StyleRef, Word};
use ecad_text_macros::tr;

use crate::settings::lines::{self, Own};
use crate::settings::{Section, standards_list};
use crate::shell::app::App;
use crate::shell::sure::Act;

/// The button's stable id.
pub const RESTORE: &str = "ecad.settings.restore";

/// What the page `section` holds that can be taken back; none for a page of what a person typed, or of this computer.
pub(crate) fn of(section: Section) -> Option<RestoredefaultsParams> {
    let mut p = RestoredefaultsParams::default();
    if section == Section::Checks {
        p.settings = vec![OwnSetting::Checks, OwnSetting::RequiredFields];
        return Some(p);
    }
    if !crate::settings::page::is_page(section) {
        return None;
    }
    for line in lines::of(section) {
        p.keys.extend(line.keys.iter().map(|k| k.to_string()));
        p.settings.extend(line.own.and_then(setting));
    }
    p.settings.sort_unstable();
    p.settings.dedup();
    Some(p)
}

/// The setting that `own` shows, where it is no default and no content.
pub fn setting(own: Own) -> Option<OwnSetting> {
    Some(match own {
        Own::Frames => OwnSetting::Sheet,
        Own::ContactTable => OwnSetting::ContactTable,
        Own::TextTable => OwnSetting::TextKinds,
        Own::TagLetters => OwnSetting::TagLetters,
        Own::Provisional => OwnSetting::ProvisionalTags,
        Own::NumberBy => OwnSetting::WireNumbers,
        Own::RevScheme => OwnSetting::RevisionScheme,
        Own::StripSizes => OwnSetting::StripSizes,
        _ => return None,
    })
}

impl App {
    /// Ask before the defaults of the page `section` are restored, with what changes.
    pub(crate) fn ask_restore(&mut self, section: Section) {
        crate::settings::page::leave(self);
        let (Some(params), Some(p)) = (of(section), self.project.clone()) else { return };
        let reply = serde_json::to_value(&params)
            .map_err(|e| e.to_string())
            .and_then(|v| ecad_engine::commands::would_answer(&mut self.cad.session, &p, Restoredefaults::ID, &v).map_err(|e| e.to_string()))
            .and_then(|v| serde_json::from_value::<RestoredefaultsReply>(v).map_err(|e| e.to_string()));
        match reply {
            Err(why) => self.dialogs.notice = Some(why),
            Ok(r) if !r.changed => self.dialogs.notice = Some(tr!("settings.restore.nothing").to_string()),
            Ok(r) => {
                let mut lines = vec![tr!(
                    "settings.restore.what",
                    page = if lines::tabs(section).is_empty() {
                        section.label().to_string()
                    } else {
                        tr!("settings.restore.all_tabs", page = section.label().to_string())
                    }
                )];
                lines.extend(r.restored.iter().map(|r| self.restored_words(r)));
                lines.push(tr!("panels.delete.undo").to_string());
                self.ask_with(lines, Act::Restore(Box::new(params)));
            }
        }
    }

    /// A value that changes: `Digits in a tag: 3 → 2`.
    fn restored_words(&mut self, r: &Restored) -> String {
        let (name, was, now) = match ecad_drawing_style::REGISTRY.find(&r.what) {
            Some(e) => {
                let line = lines::place(e.key);
                let label = crate::text::label(e.label).to_string();
                let name = line.filter(|l| l.keys.len() == 1).map_or(label, |l| l.name().to_string());
                let shown = |text: &str, unit: LengthUnit, style: Option<String>| match (e.kind, e.parse(text)) {
                    (Kind::Style(_), _) => crate::text::label(&style.unwrap_or_else(|| text.to_string())).to_string(),
                    (_, Some(value)) => {
                        let value = standards_list::value_text(e, &Resolved { value, from: Source::Builtin }, unit);
                        standards_list::value_shown(e, &value)
                    }
                    (_, None) => text.to_string(),
                };
                let read = self.read_doc(|doc| {
                    let style = |text: &str| match e.kind {
                        Kind::Style(cat) if cat.catalogue == ecad_model::StyleCatalogue::Frame => {
                            StyleRef::parse(text).map(|id| crate::settings::frames::name_of(doc, &id))
                        }
                        Kind::Style(cat) => StyleRef::parse(text).map(|id| ecad_model::registry::styles::name(doc, cat, &id)),
                        _ => None,
                    };
                    (doc.settings().length_unit, style(&r.was), style(&r.now))
                });
                let (unit, was, now) = read.unwrap_or_default();
                (name, shown(&r.was, unit, was), shown(&r.now, unit, now))
            }
            None => own_words(r),
        };
        format!("{name}: {} \u{2192} {}", or_none(was), or_none(now))
    }
}

fn or_none(value: String) -> String {
    if value.is_empty() { tr!("settings.strip_defaults.not_set").to_string() } else { value }
}

/// A setting that is no default: its name, and its two values as its page shows them.
fn own_words(r: &Restored) -> (String, String, String) {
    let (word, of) = r.what.split_once('.').unwrap_or((r.what.as_str(), ""));
    let both = |name: &str, shown: &dyn Fn(&str) -> String| (name.to_string(), shown(&r.was), shown(&r.now));
    let plain = |text: &str| text.to_string();
    let translated = |text: &str| crate::text::label(text).to_string();
    let Some(setting) = OwnSetting::parse(word) else { return both(&r.what, &plain) };
    match setting {
        OwnSetting::Sheet => both(tr!("publish.paper"), &sheet_words),
        OwnSetting::ContactTable => both(tr!("inspector.layout_tab.contact_table"), &|w| {
            let at = ContactMirror::ALL.iter().find(|m| m.word() == w);
            at.map_or_else(String::new, |m| super::sheets::contact_table_place(*m).to_string())
        }),
        OwnSetting::WireNumbers => both(tr!("commands.actions.number_wires"), &|w| {
            use ecad_model::connectivity::wiring::NumberBy;
            match NumberBy::parse(w) {
                Some(NumberBy::Conductor) => tr!("settings.sheets.one_per_wire").to_string(),
                _ => tr!("settings.sheets.one_per_net").to_string(),
            }
        }),
        OwnSetting::RevisionScheme => both(tr!("settings.line.revision_scheme"), &plain),
        OwnSetting::ProvisionalTags => both(tr!("settings.line.provisional"), &translated),
        OwnSetting::TagLetters => both(&tr!("settings.restore.tag_letter", of = crate::settings::sheets::prefix_name(of)), &plain),
        OwnSetting::StripSizes if of == "bar_length" => both(tr!("settings.strip_defaults.bar_length"), &plain),
        OwnSetting::StripSizes => both(tr!("settings.strip_defaults.marker_card"), &plain),
        OwnSetting::TextKinds => {
            let (kind, field) = of.split_once('.').unwrap_or((of, ""));
            let kind = ecad_model::look::TextKind::parse(kind).map_or("", crate::settings::text_styles::label_of);
            let (name, shown): (&str, &dyn Fn(&str) -> String) = match field {
                "height" => (tr!("settings.text_styles.height"), &plain),
                "weight" => (tr!("settings.text_styles.bold"), &|w| translated(if w == "bold" { "yes" } else { "no" })),
                _ => (tr!("settings.text_styles.font"), &|w| {
                    if w == ecad_drawing_style::catalogues::text::PROJECT_FONT {
                        tr!("settings.text_styles.project_font").to_string()
                    } else {
                        w.to_string()
                    }
                }),
            };
            both(&format!("{kind}, {name}"), shown)
        }
        OwnSetting::Checks => {
            let name = CheckKind::ALL.into_iter().find(|k| k.name() == of).map_or_else(|| of.to_string(), crate::checks::kind_words);
            both(&name, &|w| match ecad_model::naming::words::flag(w) {
                Some(true) => tr!("settings.checks.on").to_string(),
                _ => tr!("settings.checks.off").to_string(),
            })
        }
        OwnSetting::RequiredFields => {
            let name = FieldId::parse(of).map_or_else(|| of.to_string(), crate::settings::checks::field_words);
            both(&format!("{name}, {}", tr!("settings.checks.required")), &translated)
        }
    }
}

/// A stored sheet in words.
fn sheet_words(text: &str) -> String {
    SheetSpec::parse(text).map_or_else(|_| text.to_string(), |sheet| grid_words(&sheet))
}

/// `A3, 8 × 6`.
pub(crate) fn grid_words(sheet: &SheetSpec) -> String {
    let size = sheet.preset_name().map_or_else(|| format!("{} \u{d7} {} mm", sheet.width, sheet.height), crate::settings::sheets::size_words);
    format!("{size}, {} \u{d7} {}", sheet.columns, sheet.rows)
}
