//! Settings ▸ Your own fields, beside each name: what the field's values are (text, a number, one of a list) and whether it prints
//! without being picked. Each is written as it is chosen, one `fieldrule`, at the level the page shows.
//!
//! - A list is chosen by typing its values, with a semicolon between them: with none there is nothing to choose from, so
//!   nothing is written before.
//! - In a project with a company standard, the first choice of a kind is the standard's own.
//! - A page's field has no tick: it prints where a title block has it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::required_fields::commands::{FieldruleParams, KindWord};
use ecad_model::objects::fields::{self, FieldId, FieldRules, Object};
use ecad_model::{Document, UserFieldKind};
use ecad_text_macros::tr;
use eframe::egui;

/// Stable ids (author ids), each followed by `.<field>` (`device.user_1`): the kind, a list's values and the tick.
pub const KIND: &str = "ecad.settings.user_fields.kind";
pub const CHOICES: &str = "ecad.settings.user_fields.choices";
pub const PRINTS: &str = "ecad.settings.user_fields.prints";

/// What stands between the values of a list as they are typed.
const BETWEEN: char = ';';

/// What the project and its standard say of one field beside its name: `[0]` the project, `[1]` the standard.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Of {
    /// The kind each level says itself.
    own: [Option<UserFieldKind>; 2],
    /// The kind that holds at each.
    kind: [UserFieldKind; 2],
    /// Whether it prints as each level has it; `None` for a page's.
    prints: [Option<bool>; 2],
}

impl Of {
    pub(super) fn read(doc: &Document, f: FieldId) -> Of {
        let (own, none) = (&doc.settings().fields, FieldRules::default());
        let company = doc.company().map(|s| &s.fields);
        let standard = Some(doc.standard_fields());
        let said = |rules: Option<&FieldRules>| rules.and_then(|r| r.get(&f)).and_then(|r| r.kind.clone());
        let kind = |project| fields::kind(standard, project, f).0.clone();
        let of_standard = || match f.object() {
            Object::Device => {
                let key = f.user_no()?.show_key();
                Some(doc.library_value(key).and_then(ecad_model::naming::words::flag).unwrap_or(false))
            }
            _ => fields::rule_has_prints(f).then(|| fields::prints(standard, &none, f).0),
        };
        Of {
            own: [said(Some(own)), said(company)],
            kind: [kind(own), kind(&none)],
            prints: [ecad_electrical::user_fields::prints(doc, f), of_standard()],
        }
    }
}

/// What is being typed.
#[derive(Debug, Default)]
pub(super) struct Typing {
    /// The fields made a list whose values are not typed yet.
    listing: BTreeSet<FieldId>,
    /// Each list's values as they are typed.
    choices: BTreeMap<FieldId, String>,
    /// The field whose list's values take the keyboard next.
    focus: Option<FieldId>,
}

impl Typing {
    pub(super) fn clear(&mut self) {
        *self = Typing::default();
    }
}

/// The level that is shown, and whether it can be changed.
#[derive(Debug, Clone, Copy)]
pub(super) struct How {
    pub(super) at_standard: bool,
    pub(super) has_standard: bool,
    pub(super) writable: bool,
}

/// The values of a list as they are typed, taken apart.
fn values(typed: &str) -> Vec<String> {
    typed.split(BETWEEN).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string).collect()
}

/// A rule of field `f` that says nothing yet.
fn rule(f: FieldId) -> FieldruleParams {
    FieldruleParams { field: f.word().into(), ..FieldruleParams::default() }
}

/// The kind of field `f`, to choose. `called` says the field to a screen reader. What was chosen.
pub(super) fn kind(ui: &mut egui::Ui, f: FieldId, of: &Of, typing: &mut Typing, how: How, called: &str) -> Option<FieldruleParams> {
    let words = [
        (KindWord::Text, "text", tr!("commands.actions.text")),
        (KindWord::Number, "number", tr!("shell.reference_card.number")),
        (KindWord::List, "list", tr!("settings.user_fields.kind_list")),
    ];
    // A project can leave the kind to its company's standard.
    let inherits = how.has_standard && !how.at_standard;
    let mut options: Vec<&str> = words.iter().map(|w| w.2).collect();
    if inherits {
        options.insert(0, tr!("settings.user_fields.kind_standard"));
    }
    let level = usize::from(how.at_standard);
    let listing = typing.listing.contains(&f);
    let kind = if listing { KindWord::List } else { KindWord::of(&of.kind[level]) };
    let at = words.iter().position(|w| w.0 == kind).unwrap_or_default() + usize::from(inherits);
    let was = if inherits && of.own[level].is_none() && !listing { 0 } else { at };
    let mut now = was;
    let label = format!("{called}: {}", tr!("settings.user_fields.kind"));
    let id = format!("{KIND}.{}", f.word());
    let width = ui.available_width();
    ui.add_enabled_ui(how.writable, |ui| {
        ecad_widgets::control::Select::new(&mut now, &options, &label).author_id(&id).width(width).show(ui);
    });
    if now == was {
        return None;
    }
    typing.listing.remove(&f);
    match now.checked_sub(usize::from(inherits)).and_then(|i| words.get(i)) {
        Some((KindWord::List, ..)) => {
            typing.listing.insert(f);
            typing.focus = Some(f);
            None
        }
        Some((_, word, _)) => Some(FieldruleParams { kind: Some((*word).into()), ..rule(f) }),
        None => Some(FieldruleParams { kind: Some("inherit".into()), ..rule(f) }),
    }
}

/// The values of field `f`, typed, where it is a list. What was typed once the box is left.
pub(super) fn choices(ui: &mut egui::Ui, f: FieldId, of: &Of, typing: &mut Typing, how: How, called: &str) -> Option<FieldruleParams> {
    let stored = match &of.kind[usize::from(how.at_standard)] {
        UserFieldKind::List(all) => all.iter().map(|v| v.as_str()).collect::<Vec<_>>().join(&format!("{BETWEEN} ")),
        UserFieldKind::Text | UserFieldKind::Number if typing.listing.contains(&f) => String::new(),
        UserFieldKind::Text | UserFieldKind::Number => return None,
    };
    let text = typing.choices.entry(f).or_insert_with(|| stored.clone());
    let label = format!("{called}: {}", tr!("settings.user_fields.choices"));
    let id = format!("{CHOICES}.{}", f.word());
    let width = ui.available_width();
    let r = ui.add_enabled_ui(how.writable, |ui| {
        let entry = ecad_widgets::control::TextEntry::new(text, &label).placeholder(tr!("settings.user_fields.choices_example"));
        entry.author_id(&id).width(width).show(ui)
    });
    if typing.focus == Some(f) {
        r.inner.request_focus();
        typing.focus = None;
    }
    if !r.inner.lost_focus() {
        return None;
    }
    let typed = values(text);
    if ecad_widgets::keys::take_escape(ui.ctx()) || typed.is_empty() {
        // What the project holds comes back.
        typing.choices.remove(&f);
        typing.listing.remove(&f);
        return None;
    }
    (typed != values(&stored)).then(|| FieldruleParams { kind: Some("list".into()), choices: Some(typed), ..rule(f) })
}

/// The tick of whether field `f` prints; none for a page's. What was chosen.
pub(super) fn prints(ui: &mut egui::Ui, f: FieldId, of: &Of, how: How, called: &str) -> Option<FieldruleParams> {
    let was = of.prints[usize::from(how.at_standard)]?;
    let mut on = was;
    let label = format!("{called}: {}", tr!("settings.user_fields.prints"));
    let r = ui.add_enabled_ui(how.writable, |ui| ecad_widgets::prim::Checkbox::new(&mut on, "").name(&label).show(ui)).inner;
    ecad_widgets::prim::author_id(&r, &format!("{PRINTS}.{}", f.word()));
    (on != was).then(|| FieldruleParams { prints: Some(ecad_model::naming::words::flag_word(on).into()), ..rule(f) })
}
