//! Settings ▸ Your own fields, under each name: what the field's values are (text, a number, one of a list) and whether it prints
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
    /// How many values are not of the kind.
    pub(super) misfits: usize,
}

impl Of {
    pub(super) fn read(doc: &Document, f: FieldId, misfits: usize) -> Of {
        let (own, none) = (&doc.settings().fields, FieldRules::default());
        let standard = doc.standard().map(|s| &s.fields);
        let said = |rules: Option<&FieldRules>| rules.and_then(|r| r.get(&f)).and_then(|r| r.kind.clone());
        let kind = |project| fields::kind(standard, project, f).0.clone();
        let of_standard = || match f.object() {
            Object::Device => {
                let key = ecad_model::look::ShownText::of_user_field(f.user_no()?).show_key();
                Some(doc.standard().and_then(|s| ecad_model::naming::words::flag(s.values.get(&key)?)).unwrap_or(false))
            }
            _ => fields::rule_has_prints(f).then(|| fields::prints(standard, &none, f).0),
        };
        Of {
            own: [said(Some(own)), said(standard)],
            kind: [kind(own), kind(&none)],
            prints: [ecad_electrical::user_fields::prints(doc, f), of_standard()],
            misfits,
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
}

impl Typing {
    pub(super) fn clear(&mut self) {
        *self = Typing::default();
    }
}

/// How the rows are shown.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shown {
    pub(super) at_standard: bool,
    pub(super) has_standard: bool,
    pub(super) writable: bool,
    /// How wide a field's column is.
    pub(super) width: f32,
}

/// The values of a list as they are typed, taken apart.
fn values(typed: &str) -> Vec<String> {
    typed.split(BETWEEN).map(str::trim).filter(|v| !v.is_empty()).map(str::to_string).collect()
}

/// The rows of the kinds, of the lists' values where there is a list, and of the ticks, in a grid with a column for each of
/// `all`. `name` says a field where its heading cannot. What was chosen.
pub(super) fn rows(
    ui: &mut egui::Ui, all: &[(FieldId, &Of)], typing: &mut Typing, how: Shown, name: impl Fn(FieldId) -> String,
) -> Option<FieldruleParams> {
    let level = usize::from(how.at_standard);
    let rule = |f: FieldId| FieldruleParams { field: f.word().into(), ..FieldruleParams::default() };
    let mut asked = None;
    let words = [
        (KindWord::Text, "text", tr!("commands.actions.text")),
        (KindWord::Number, "number", tr!("shell.reference_card.number")),
        (KindWord::List, "list", tr!("settings.user_fields.kind_list")),
    ];
    // A project can leave the kind to its company's standard.
    let inherits = how.has_standard && !how.at_standard;
    for (f, of) in all {
        let mut options: Vec<&str> = words.iter().map(|w| w.2).collect();
        if inherits {
            options.insert(0, tr!("settings.user_fields.kind_standard"));
        }
        let own = &of.own[level];
        let listing = typing.listing.contains(f);
        let kind = if listing { KindWord::List } else { KindWord::of(&of.kind[level]) };
        let at = words.iter().position(|w| w.0 == kind).unwrap_or_default() + usize::from(inherits);
        let was = if inherits && own.is_none() && !listing { 0 } else { at };
        let mut now = was;
        ui.add_enabled_ui(how.writable, |ui| {
            let label = format!("{}: {}", name(*f), tr!("settings.user_fields.kind"));
            ecad_widgets::control::Select::new(&mut now, &options, &label).author_id(&format!("{KIND}.{}", f.word())).width(how.width).show(ui);
        });
        if now == was {
            continue;
        }
        typing.listing.remove(f);
        match now.checked_sub(usize::from(inherits)).and_then(|i| words.get(i)) {
            Some((KindWord::List, ..)) => {
                typing.listing.insert(*f);
            }
            Some((_, word, _)) => asked = Some(FieldruleParams { kind: Some((*word).into()), ..rule(*f) }),
            None => asked = Some(FieldruleParams { kind: Some("inherit".into()), ..rule(*f) }),
        }
    }
    ui.end_row();
    let is_list = |f: &FieldId, of: &Of, typing: &Typing| typing.listing.contains(f) || matches!(of.kind[level], UserFieldKind::List(_));
    if all.iter().any(|(f, of)| is_list(f, of, typing)) {
        for (f, of) in all {
            if !is_list(f, of, typing) {
                ui.label("");
                continue;
            }
            let stored = match &of.kind[level] {
                UserFieldKind::List(all) => all.iter().map(|v| v.as_str()).collect::<Vec<_>>().join(&format!("{BETWEEN} ")),
                UserFieldKind::Text | UserFieldKind::Number => String::new(),
            };
            let text = typing.choices.entry(*f).or_insert_with(|| stored.clone());
            let label = format!("{}: {}", name(*f), tr!("settings.user_fields.choices"));
            let r = ui.add_enabled_ui(how.writable, |ui| {
                ecad_widgets::control::TextEntry::new(text, &label)
                    .placeholder(tr!("settings.user_fields.choices_example"))
                    .author_id(&format!("{CHOICES}.{}", f.word()))
                    .width(how.width)
                    .show(ui)
            });
            if r.inner.lost_focus() && values(text) != values(&stored) && !values(text).is_empty() {
                asked = Some(FieldruleParams { kind: Some("list".into()), choices: Some(values(text)), ..rule(*f) });
            }
        }
        ui.end_row();
    }
    if all.iter().any(|(_, of)| of.prints[level].is_some()) {
        for (f, of) in all {
            let Some(was) = of.prints[level] else {
                ui.label("");
                continue;
            };
            let mut on = was;
            let label = format!("{}: {}", name(*f), tr!("settings.user_fields.prints"));
            ui.add_enabled_ui(how.writable, |ui| {
                ecad_widgets::prim::Checkbox::new(&mut on, tr!("settings.user_fields.prints")).name(&label).show(ui)
            });
            if on != was {
                asked = Some(FieldruleParams { prints: Some(ecad_model::naming::words::flag_word(on).into()), ..rule(*f) });
            }
        }
        ui.end_row();
    }
    asked
}
