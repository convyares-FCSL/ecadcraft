//! What a field shows.
//!
//! | Source | Keys | Value |
//! | --- | --- | --- |
//! | `project` | `title`, `drawing_number`, `project_number`, `customer`, `site`, `company`, `status`, any key | The project property |
//! | `page` | `title`, `number`, `next`, `total`, `sheet` (`2 of 14`), `function`, `location`, `user_1` to `user_5` | As in the frame; a user field while it has a name |
//! | `revision` | `rev` (with the pending marker), `date`, `description`, `drawn`, `checked`, `approved`, their dates (`drawn_date` …), any revision column field | The newest issued revision |
//! | `print` | `sheet` | The page's sheet |
//!
//! Each source carries its own typed key, so every binding that reads can be
//! filled: an unknown source or key is a read error, not a field drawn empty.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::Document;
use ecad_model::document::project::RevField;
use ecad_model::objects::title_block::{Binding, IfEmpty, PageField, PrintField, RevisionColumn, TitleBlockLayout};

use crate::pages::frames::FrameInput;

/// The project keys the palette names.
pub const PROJECT_KEYS: [&str; 8] = ["title", "drawing_number", "project_number", "customer", "site", "company", "notice", "status"];
/// Longest free project key, in characters (`a-z 0-9 _`, 1–32).
pub const MAX_KEY_CHARS: usize = ecad_model::objects::title_block::MAX_PROJECT_KEY;
/// The missing mark (`?`).
pub const MISSING: &str = "?";

/// Whether `key` is a project key a field may name: 1–32 characters of `a-z 0-9 _ .`.
pub fn is_project_key(key: &str) -> bool {
    ecad_model::objects::title_block::ProjectKey::new(key).is_some()
}

/// The project keys and the revision fields `layout`'s fields read.
pub fn keys(layout: &TitleBlockLayout) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut project = BTreeSet::new();
    let mut revision = BTreeSet::new();
    for b in layout.bindings() {
        match b {
            Binding::Project(k) => {
                project.insert(k.as_str().to_string());
            }
            Binding::Revision(RevisionColumn::Field(RevField::Rev)) => {}
            Binding::Revision(c) => {
                revision.insert(c.word().to_string());
            }
            Binding::Page(_) | Binding::Print(_) => {}
        }
    }
    (project, revision)
}

/// The values of the project keys and newest-revision fields `layout` reads, for the frame's
/// input: every key read is present (empty when unset), so a change to it is seen.
pub fn read(doc: &Document, layout: &TitleBlockLayout) -> (BTreeMap<String, String>, BTreeMap<String, String>) {
    let (pk, rk) = keys(layout);
    // A function or location is an entry key of the project's list, shown by its tag.
    let project = pk
        .into_iter()
        .map(|k| {
            let v = crate::pages::frames::project_text(doc, &k).map(|v| crate::locations::designations::display(doc, &k, &v)).unwrap_or_default();
            (k, v)
        })
        .collect();
    let newest = if rk.is_empty() { None } else { crate::releases::revisions::issued(doc).into_iter().next() };
    let revision = rk.into_iter().map(|k| (k.clone(), newest.as_ref().map(|r| r.printed(doc, &k)).unwrap_or_default())).collect();
    (project, revision)
}

/// The user fields of `page` that `layout`'s fields read and that have a name, each empty when blank.
pub fn user(doc: &Document, page: ecad_model::PageId, layout: &TitleBlockLayout) -> BTreeMap<ecad_model::UserFieldNo, String> {
    let read: BTreeSet<_> = layout.bindings().filter_map(user_no).collect();
    if read.is_empty() {
        return BTreeMap::new();
    }
    let named = crate::user_fields::named(doc, ecad_model::objects::fields::Object::Page).into_iter().map(|(n, _)| n);
    let values = doc.pages().get(&page).map(|p| &p.user);
    named.filter(|n| read.contains(n)).map(|n| (n, values.map(|v| crate::user_fields::text(v, n)).unwrap_or_default())).collect()
}

/// The page's user field `b` shows.
pub fn user_no(b: &Binding) -> Option<ecad_model::UserFieldNo> {
    match b {
        Binding::Page(f) => f.user_no(),
        Binding::Project(_) | Binding::Revision(_) | Binding::Print(_) => None,
    }
}

/// The value `b` shows on the page `input` describes.
pub fn value(input: &FrameInput, b: &Binding) -> String {
    if input.names {
        return name(b);
    }
    match b {
        Binding::Project(k) => input.project.get(k.as_str()).cloned().unwrap_or_default(),
        Binding::Page(f) => match f {
            PageField::Title => input.page_title.clone(),
            PageField::Number => input.page.clone(),
            PageField::Next => input.next.clone(),
            PageField::Total => input.total.clone(),
            PageField::Sheet => input.sheet_of(),
            PageField::Function => input.function.clone(),
            PageField::Location => input.location.clone(),
            PageField::User(n) => input.user.get(n).cloned().unwrap_or_default(),
        },
        Binding::Revision(RevisionColumn::Field(RevField::Rev)) => input.rev.clone(),
        Binding::Revision(c) => input.newest.get(c.word()).cloned().unwrap_or_default(),
        Binding::Print(PrintField::Sheet) => input.sheet.size_name(),
    }
}

/// What a field shows: its value, or the "if empty" choice when the value is empty.
pub fn shown(value: String, if_empty: &IfEmpty) -> String {
    match Some(value).filter(|v| !v.trim().is_empty()) {
        Some(v) => v,
        None => match if_empty {
            IfEmpty::Blank => String::new(),
            IfEmpty::Dash => "-".to_string(),
            IfEmpty::Missing => MISSING.to_string(),
            IfEmpty::Text(t) => t.clone(),
        },
    }
}

/// The palette's name of a binding (`Drawing number`), or its text for a free key.
pub fn name(b: &Binding) -> String {
    let n = match b {
        Binding::Project(k) => match k.as_str() {
            "title" => "Project title",
            "drawing_number" => "Drawing number",
            "project_number" => "Project number",
            "customer" => "Customer",
            "site" => "Site",
            "status" => "Status",
            "company" => "Company",
            "notice" => "Company notice",
            _ => return b.text(),
        },
        Binding::Page(f) => match f {
            PageField::Title => "Page description",
            PageField::Number => "Page number",
            PageField::Next => "Next page",
            PageField::Total => "Total pages",
            PageField::Sheet => "Page of total",
            PageField::Function => "Function",
            PageField::Location => "Location",
            PageField::User(n) => n.label(),
        },
        Binding::Revision(RevisionColumn::Field(f)) => match f {
            RevField::Rev => "Revision",
            RevField::Date => "Revision date",
            RevField::Description => "Revision description",
            RevField::Drawn => "Drawn",
            RevField::Checked => "Checked",
            RevField::Approved => "Approved",
            RevField::Ecr => "ECR",
            RevField::DrawnDate => "Drawn date",
            RevField::CheckedDate => "Checked date",
            RevField::ApprovedDate => "Approved date",
        },
        Binding::Revision(RevisionColumn::Custom(_)) => return b.text(),
        Binding::Print(PrintField::Sheet) => "Sheet size",
    };
    n.to_string()
}

/// The caption a field has of its own, in English: a short word where the box is small, else its [`name`].
pub fn caption(b: &Binding) -> String {
    let short = match b {
        Binding::Page(f) => match f {
            PageField::Title => "Title",
            PageField::Number => "Page",
            PageField::Next => "Next",
            PageField::Total => "Of",
            PageField::Sheet => "Sheet",
            PageField::Function | PageField::Location | PageField::User(_) => return name(b),
        },
        Binding::Project(k) if k.as_str() == "drawing_number" => "Drawing no.",
        Binding::Revision(RevisionColumn::Field(f)) => match f {
            RevField::Rev => "Rev",
            RevField::Date | RevField::DrawnDate | RevField::CheckedDate | RevField::ApprovedDate => "Date",
            RevField::Description => "Description",
            RevField::Drawn | RevField::Checked | RevField::Approved | RevField::Ecr => return name(b),
        },
        Binding::Print(PrintField::Sheet) => "Size",
        Binding::Project(_) | Binding::Revision(RevisionColumn::Custom(_)) => return name(b),
    };
    short.to_string()
}

/// The source chip the palette and the name tag show: `project`, `page`, `revision`, `people`
/// (drawn, checked, approved and their dates), `print`.
pub fn chip(b: &Binding) -> &'static str {
    match b {
        Binding::Revision(RevisionColumn::Field(
            RevField::Drawn | RevField::Checked | RevField::Approved | RevField::DrawnDate | RevField::CheckedDate | RevField::ApprovedDate,
        )) => "people",
        _ => ecad_model::Word::word(b.source()),
    }
}
