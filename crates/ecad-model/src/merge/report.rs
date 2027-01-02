//! The merge of the reports, each field by field. A ready-made report with no record is what is shipped, so two sides that
//! changed one merge from there.

use std::collections::BTreeSet;

use super::conflicts::field;
use super::fields::{Fields, Merge3 as _, Shown};
use super::state::{Ctx, Obj};
use crate::objects::library::LibraryOrigin;
use crate::objects::report::{Choices, FilterLine, Form, GroupLine, Lists, Place, Report, ReportColumn, Reports, RollUp, SortLine, Test, ready_made};
use crate::{Document, Word};

/// Merge the reports (`[ancestor, target, source]`). One removed on one side and changed on the other is a question.
pub(super) fn merge(ctx: &mut Ctx<'_, '_>, obj: Obj, sides: [&Reports; 3]) -> Reports {
    let mut out = Reports::new();
    for id in sides.iter().flat_map(|x| x.keys()).copied().collect::<BTreeSet<_>>() {
        let shipped = ready_made(id);
        let [a, t, s] = sides.map(|x| x.get(&id).or(shipped.as_ref()));
        let key = format!("report.{}", id.hex());
        let what = format!("Report {}", [t, s, a].into_iter().flatten().next().map(|x| x.name.to_string()).unwrap_or_default());
        let merged = match (a, t, s) {
            (Some(a), Some(t), Some(s)) => Some(Report::merge3(&mut Fields::new(ctx, obj, &what, format!("{key}.")), a, t, s)),
            _ => {
                let show = |x: &Option<Report>| x.as_ref().map_or_else(|| "removed".into(), |x| format!("\"{}\"", x.name));
                field(ctx, obj, &key, what, &a.cloned(), &t.cloned(), &s.cloned(), &show)
            }
        };
        out.extend(merged.filter(|x| !shipped.as_ref().is_some_and(|s| s.says_what(x))).map(|x| (id, x)));
    }
    out
}

/// What a report lists (`with`): its columns, filter, sort and group each on their own; all of it where the sides list
/// different things.
pub(crate) fn lists(f: &mut Fields<'_, '_, '_>, a: &Lists, t: &Lists, s: &Lists) -> Lists {
    match (a, t, s) {
        (Lists::Wires(a), Lists::Wires(t), Lists::Wires(s)) => Lists::Wires(choices(f, a, t, s)),
        (Lists::CableTypes(a), Lists::CableTypes(t), Lists::CableTypes(s)) => Lists::CableTypes(choices(f, a, t, s)),
        (Lists::WireTypes(a), Lists::WireTypes(t), Lists::WireTypes(s)) => Lists::WireTypes(choices(f, a, t, s)),
        (Lists::Fuses(a), Lists::Fuses(t), Lists::Fuses(s)) => Lists::Fuses(choices(f, a, t, s)),
        (Lists::Cables(a), Lists::Cables(t), Lists::Cables(s)) => Lists::Cables(choices(f, a, t, s)),
        (Lists::Parts(a), Lists::Parts(t), Lists::Parts(s)) => Lists::Parts(choices(f, a, t, s)),
        (Lists::ConnectorPins(a), Lists::ConnectorPins(t), Lists::ConnectorPins(s)) => Lists::ConnectorPins(choices(f, a, t, s)),
        (Lists::Devices(a), Lists::Devices(t), Lists::Devices(s)) => Lists::Devices(choices(f, a, t, s)),
        (Lists::Terminals(a), Lists::Terminals(t), Lists::Terminals(s)) => Lists::Terminals(choices(f, a, t, s)),
        (Lists::PlcChannels(a), Lists::PlcChannels(t), Lists::PlcChannels(s)) => Lists::PlcChannels(choices(f, a, t, s)),
        _ => f.value("lists", "list", a, t, s, Shown::shown),
    }
}

/// Where a ready-made report came from (`with`), which nobody is asked: the side's that changed it, and the target's where both did.
pub(crate) fn origin(
    _: &mut Fields<'_, '_, '_>, a: &Option<LibraryOrigin>, t: &Option<LibraryOrigin>, s: &Option<LibraryOrigin>,
) -> Option<LibraryOrigin> {
    if a == t { s.clone() } else { t.clone() }
}

fn choices<C: Word + PartialEq>(f: &mut Fields<'_, '_, '_>, a: &Choices<C>, t: &Choices<C>, s: &Choices<C>) -> Choices<C> {
    Choices {
        columns: f.value("columns", "columns", &a.columns, &t.columns, &s.columns, Shown::shown),
        filter: f.value("filter", "filter", &a.filter, &t.filter, &s.filter, Shown::shown),
        sort: f.value("sort", "sort", &a.sort, &t.sort, &s.sort, Shown::shown),
        group: f.value("group", "group", &a.group, &t.group, &s.group, Shown::shown),
    }
}

/// A column's word with spaces: `wire number`.
fn words<C: Word>(c: C) -> String {
    c.word().replace('_', " ")
}

/// The lines joined, or `(none)`.
fn joined(lines: impl Iterator<Item = String>) -> String {
    let all = lines.collect::<Vec<_>>().join(", ");
    if all.is_empty() { "(none)".into() } else { all }
}

impl<C: Word> Shown for Vec<ReportColumn<C>> {
    fn shown(&self, _: &[&Document]) -> String {
        joined(self.iter().map(|c| c.heading.as_ref().map_or_else(|| words(c.field), |h| format!("{} as \"{h}\"", words(c.field)))))
    }
}

impl<C: Word> Shown for Vec<FilterLine<C>> {
    fn shown(&self, _: &[&Document]) -> String {
        joined(self.iter().map(|l| {
            let test = match &l.test {
                Test::Is(v) => format!("is {v}"),
                Test::IsNot(v) => format!("is not {v}"),
                Test::Contains(v) => format!("contains {v}"),
                Test::IsBlank => "is blank".into(),
                Test::IsNotBlank => "is not blank".into(),
            };
            format!("{} {test}", l.field.map_or_else(|| "any column".into(), words))
        }))
    }
}

impl<C: Word> Shown for Vec<SortLine<C>> {
    fn shown(&self, _: &[&Document]) -> String {
        joined(self.iter().map(|l| if l.descending { format!("{} descending", words(l.field)) } else { words(l.field) }))
    }
}

impl<C: Word> Shown for GroupLine<C> {
    fn shown(&self, _: &[&Document]) -> String {
        if self.new_sheet { format!("{}, a new sheet for each", words(self.field)) } else { words(self.field) }
    }
}

impl Shown for Lists {
    fn shown(&self, _: &[&Document]) -> String {
        match self {
            Lists::Wires(_) => "wires",
            Lists::CableTypes(_) => "cable types",
            Lists::WireTypes(_) => "wire types",
            Lists::Fuses(_) => "fuses",
            Lists::Cables(_) => "cables",
            Lists::Parts(_) => "parts",
            Lists::ConnectorPins(_) => "connector pins",
            Lists::Devices(_) => "devices",
            Lists::Terminals(_) => "terminals",
            Lists::PlcChannels(_) => "PLC channels",
        }
        .into()
    }
}

impl Shown for Place {
    fn shown(&self, docs: &[&Document]) -> String {
        match self {
            Place::Project => "the whole project".into(),
            Place::BetweenCabinets => "between cabinets".into(),
            Place::Location(l) => {
                docs.iter().find_map(|d| d.project().location(*l)).map_or_else(|| "a location that is no longer there".into(), |e| e.tag.to_string())
            }
        }
    }
}

impl Shown for RollUp {
    fn shown(&self, _: &[&Document]) -> String {
        self.level().map_or_else(|| "every location".into(), |n| n.to_string())
    }
}

impl Shown for Form {
    fn shown(&self, _: &[&Document]) -> String {
        self.word().into()
    }
}
