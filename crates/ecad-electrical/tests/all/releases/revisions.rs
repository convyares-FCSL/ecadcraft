//! The revision table's rules: the next rev, the column grammar, hostile settings, widths and dates.

use ecad_electrical::releases::revisions::*;
use ecad_model::Document;

#[test]
fn the_pending_rev_follows_the_projects_scheme() {
    use ecad_model::{Rev, RevPrefix, RevScheme, Revision};
    let issued = |rev| Revision { rev: Some(rev), issued: true, ..Revision::default() };
    let mut doc = Document::default();
    // Numbers (the default): 1, 2, 3 ...
    assert_eq!(pending_rev(&doc), "1");
    doc.edit_parts(|parts| {
        parts.project.revisions = vec![issued(Rev { stage: 0, n: 1 }), issued(Rev { stage: 0, n: 2 }), issued(Rev { stage: 0, n: 3 })];
    });
    assert_eq!(pending_rev(&doc), "4");
    // Letters skipping I and O: ... Y, Z, then AA.
    doc.edit_parts(|parts| {
        parts.project.rev_scheme = RevScheme { stages: vec![ecad_model::RevStage::letters(false)] };
        parts.project.revisions = vec![issued(Rev { stage: 0, n: 23 }), issued(Rev { stage: 0, n: 24 })];
    });
    assert_eq!(pending_rev(&doc), "AA");
    // With a dash first issue: dash, A, B ...
    doc.edit_parts(|parts| {
        parts.project.rev_scheme = RevScheme { stages: vec![ecad_model::RevStage::letters(true)] };
    });
    doc.edit_parts(|parts| {
        parts.project.revisions.clear();
    });
    assert_eq!(pending_rev(&doc), ecad_model::document::rev::DASH);
    doc.edit_parts(|parts| {
        parts.project.revisions = vec![issued(Rev { stage: 0, n: 0 })];
    });
    assert_eq!(pending_rev(&doc), "A");
    // Numbered: P01, P02 ...
    doc.edit_parts(|parts| {
        parts.project.rev_scheme = RevScheme { stages: vec![ecad_model::RevStage::numbers(2, 1).with_prefix(RevPrefix::new("P").ok())] };
    });
    doc.edit_parts(|parts| {
        parts.project.revisions.clear();
    });
    assert_eq!(pending_rev(&doc), "P01");
    doc.edit_parts(|parts| {
        parts.project.revisions = vec![issued(Rev { stage: 0, n: 9 })];
    });
    assert_eq!(pending_rev(&doc), "P10");
}

#[test]
fn a_rev_typed_for_the_pending_row_is_read_in_the_scheme_and_refused_naming_the_problem() {
    use ecad_model::{Project, RevScheme};
    let mut project = Project::default();
    let ok = with_field(&project, 1, "rev", Some("2")).unwrap();
    assert_eq!(ok.revisions[0].rev, Some(ecad_model::Rev { stage: 0, n: 2 }));
    for (text, words) in [("b", "not a rev of this project"), ("P01", "not a rev of this project")] {
        let e = with_field(&project, 1, "rev", Some(text)).unwrap_err().to_string();
        assert!(e.contains(words), "{text}: {e}");
    }
    project.rev_scheme = RevScheme { stages: vec![ecad_model::RevStage::letters(false)] };
    let e = with_field(&project, 1, "rev", Some("-")).unwrap_err().to_string();
    assert!(e.contains("not a rev of this project") && e.contains("A, B, C"), "{e}");
    // A date is a date: free text is refused by name.
    let e = with_field(&project, 1, "date", Some("next week")).unwrap_err().to_string();
    assert!(e.contains("not a date") && e.contains("YYYY-MM-DD"), "{e}");
    let row = with_field(&project, 1, "date", Some("2026-11-22")).unwrap();
    assert_eq!(row.revisions[0].date.map(|d| d.to_string()).as_deref(), Some("2026-11-22"));
}

#[test]
fn the_column_grammar() {
    let c = parse_columns("rev, date, ecr:ECR@20, description, validated:Validated").unwrap();
    assert_eq!(c.len(), 5);
    assert_eq!(c[2], ColumnSpec { field: "ecr".into(), header: Some("ECR".into()), width: Some(20.0) });
    assert_eq!(parse_columns("").unwrap(), Vec::new());
    for (bad, words) in [
        ("rev, ecr!, description", "\"ecr!\" is not a field name"),
        ("rev, date", "Rev and Description must be columns."),
        ("rev, released, description", "\"released\" is set by issuing."),
        ("rev, x@NaN, description", "is not a width"),
        ("rev, x@-5, description", "is not a width"),
        ("rev, x@1e308, description", "is not a width"),
        ("rev, rev, description", "a column twice"),
    ] {
        let e = parse_columns(bad).unwrap_err().to_string();
        assert!(e.contains(words), "{bad}: {e}");
    }
    let many = (0..1000).map(|i| format!("f{i}")).collect::<Vec<_>>().join(", ");
    assert!(parse_columns(&format!("rev, description, {many}")).is_err());
}

#[test]
fn hostile_settings_read_as_absent() {
    let mut doc = Document::default();
    for v in ["x".repeat(10_000), "rev, ecr@NaN, description".into(), (0..1000).map(|i| format!("f{i}")).collect::<Vec<_>>().join(","), "".into()] {
        doc.edit_parts(|parts| {
            parts.display.insert(COLUMNS_KEY.into(), v);
        });
        let cols = columns(&doc);
        // The built-in columns, ECR after Rev.
        assert_eq!(
            cols.iter().map(|c| c.field.as_str()).collect::<Vec<_>>(),
            ["rev", "ecr", "date", "description", "drawn", "checked", "approved"],
            "the built-in columns"
        );
    }
    for v in ["", "x", "STAR?"] {
        doc.edit_parts(|parts| {
            parts.display.insert(PENDING_KEY.into(), v.into());
        });
        assert_eq!(PendingStyle::of(&doc), PendingStyle::Star);
    }
    doc.edit_parts(|parts| {
        parts.display.insert("tags.case".into(), "x".into());
    });
    doc.edit_parts(|parts| {
        parts.display.insert("tags.dash".into(), "maybe".into());
    });
    assert_eq!(ecad_electrical::defaults::print::tag_style(&doc), ecad_model::naming::tag::Style::from(doc.settings().tag_padding()));
}

#[test]
fn the_registry_and_ecad_model_read_the_tag_style_alike() {
    let mut doc = Document::default();
    for (dash, case) in [("yes", "upper"), ("no", "typed"), ("NO", "Typed"), ("", "")] {
        doc.edit_parts(|parts| {
            parts.display.insert("tags.dash".into(), dash.into());
        });
        doc.edit_parts(|parts| {
            parts.display.insert("tags.case".into(), case.into());
        });
        assert_eq!(ecad_electrical::defaults::print::tag_style(&doc), ecad_model::naming::tag::Style::of(&doc), "{dash} {case}");
    }
}

#[test]
fn widths_narrow_rather_than_refuse() {
    let cols = |w: &[Option<f64>]| w.iter().map(|w| Column { field: "f".into(), header: "F".into(), ecads: false, width: *w }).collect::<Vec<_>>();
    let (w, narrowed) = widths(&cols(&[Some(12.0), None, Some(22.0)]), 170.0);
    assert_eq!((w, narrowed), (vec![12.0, 136.0, 22.0], false));
    let (w, narrowed) = widths(&cols(&[Some(100.0), None, Some(100.0)]), 170.0);
    assert!(narrowed && (w[1] - MIN_DESCRIPTION_MM).abs() < 1e-9 && (w.iter().sum::<f64>() - 170.0).abs() < 1e-9, "{w:?}");
}

#[test]
fn dates_go_through_chrono() {
    for (ms, date) in [(0, "1970-01-01"), (951_782_400_000, "2000-02-29"), (1_794_441_600_000, "2026-11-12"), (4_107_542_399_999, "2100-02-28")] {
        assert_eq!(date_of_ms(ms).as_deref(), Some(date), "{ms}");
    }
    assert_eq!(date_of_ms(u64::MAX), None);
}

fn standard() -> ecad_model::Standard {
    use ecad_model::objects::styles::{BasedOn, Standard, StandardHeader, StyleName};
    let header = StandardHeader { id: ecad_model::StandardId(1), name: StyleName::new("House").unwrap(), based_on: BasedOn::default(), origin: None };
    Standard { header, values: Default::default(), styles: Default::default(), fields: Default::default(), checks: Default::default() }
}

/// A column of a person's own is added, renamed and taken out in the standard's list, and in the project's when it has one.
#[test]
fn an_own_column_is_added_renamed_and_taken_out() {
    use ecad_model::registry::Level;
    let mut doc = Document::default();
    let put = |doc: &mut Document, lists: Vec<(Level, String)>| {
        doc.edit_parts(|parts| {
            for (level, text) in lists {
                match level {
                    Level::Standard => parts.standard.as_mut().unwrap().values.insert(COLUMNS_KEY.into(), text),
                    _ => parts.display.insert(COLUMNS_KEY.into(), text),
                };
            }
        });
    };
    let headers = |doc: &Document| columns(doc).into_iter().map(|c| c.header).collect::<Vec<_>>();
    let field = |doc: &Document, header: &str| columns(doc).into_iter().find(|c| c.header == header).unwrap().field;
    let first = headers(&doc);
    let levels = |l: &[(Level, String)]| l.iter().map(|x| x.0).collect::<Vec<_>>();

    // With no standard it is the project's.
    let made = edit_columns(&doc, ColumnEdit::Add("Site ref.")).unwrap();
    assert_eq!(levels(&made), [Level::Project]);
    put(&mut doc, made);
    assert_eq!(headers(&doc).last().unwrap(), "Site ref.");
    assert_eq!(field(&doc, "Site ref."), "site_ref");
    // The built-in columns keep their widths.
    assert_eq!(columns(&doc)[..first.len()], columns(&Document::default())[..]);

    // With one it is the standard's, and the project's list has it too.
    doc.edit_parts(|parts| parts.standard = Some(standard()));
    let made = edit_columns(&doc, ColumnEdit::Add("Auftrag-Nr. für")).unwrap();
    assert_eq!(levels(&made), [Level::Standard, Level::Project]);
    put(&mut doc, made);
    let order = field(&doc, "Auftrag-Nr. für");
    let made = edit_columns(&doc, ColumnEdit::Rename { field: &order, header: "Order" }).unwrap();
    put(&mut doc, made);
    assert_eq!((headers(&doc).last().unwrap().as_str(), field(&doc, "Order")), ("Order", order.clone()));
    let made = edit_columns(&doc, ColumnEdit::TakeOut(&order)).unwrap();
    put(&mut doc, made);
    assert!(!headers(&doc).contains(&"Order".to_string()));
    doc.edit_parts(|parts| parts.display.remove(COLUMNS_KEY));
    assert_eq!(headers(&doc), first, "the standard's list is as it was");

    for bad in ["", "a, b", "x@3", "Rev", "description", "a name that is much too long"] {
        assert!(edit_columns(&doc, ColumnEdit::Add(bad)).is_err(), "{bad}");
    }
    assert!(edit_columns(&doc, ColumnEdit::TakeOut("rev")).is_err());
    for n in first.len()..10 {
        let made = edit_columns(&doc, ColumnEdit::Add(&format!("\u{e9} {}", "\u{e9}".repeat(n)))).unwrap();
        put(&mut doc, made);
    }
    assert_eq!(columns(&doc).len(), 10);
    assert!(edit_columns(&doc, ColumnEdit::Add("One more")).is_err());
}
