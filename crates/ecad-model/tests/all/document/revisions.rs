//! Revisions as data: the typed `Rev` and its project scheme of stages, named points keyed by kind
//! and name, and the typed revision record.

use std::collections::BTreeMap;

use ecad_model::document::project::parse_date;
use ecad_model::{LetterSet, PointKind, PointName, Project, Rev, RevKind, RevPrefix, RevScheme, RevStage, Revision, VersionName};

/// Place `n` of stage `stage`.
fn rev(stage: u8, n: u32) -> Rev {
    Rev { stage, n }
}

/// Letters with no letter skipped.
fn all_letters(dash_first: bool) -> RevStage {
    RevStage { prefix: None, kind: RevKind::Letters { dash_first, skip: LetterSet::default() } }
}

/// The schemes the table tests use: letters with a dash first (nothing skipped), letters skipping I and O,
/// numbers P01 …, then letters (two stages), and the default.
fn schemes() -> [RevScheme; 4] {
    [
        RevScheme::new(vec![all_letters(true)]).unwrap(),
        RevScheme::new(vec![RevStage::letters(false)]).unwrap(),
        RevScheme::new(vec![RevStage::numbers(2, 1).with_prefix(RevPrefix::new("P").ok()), RevStage::letters(false)]).unwrap(),
        RevScheme::default(),
    ]
}

#[test]
fn revs_read_show_and_order_by_scheme() {
    // (scheme, text, rev)
    let table = [
        (0, "\u{2013}", rev(0, 0)),
        (0, "-", rev(0, 0)),
        (0, "A", rev(0, 1)),
        (0, "I", rev(0, 9)),
        (0, "Z", rev(0, 26)),
        (0, "AA", rev(0, 27)),
        (0, "AZ", rev(0, 52)),
        (0, "BA", rev(0, 53)),
        (0, "ZZ", rev(0, 702)),
        (0, "AAA", rev(0, 703)),
        // I and O skipped: H, J …, N, P …; 24 letters before AA.
        (1, "A", rev(0, 1)),
        (1, "J", rev(0, 9)),
        (1, "P", rev(0, 14)),
        (1, "Z", rev(0, 24)),
        (1, "AA", rev(0, 25)),
        (1, "AH", rev(0, 32)),
        (1, "AJ", rev(0, 33)),
        (2, "P01", rev(0, 1)),
        (2, "P10", rev(0, 10)),
        (2, "P100", rev(0, 100)),
        (2, "A", rev(1, 1)),
        (2, "C", rev(1, 3)),
        (3, "1", rev(0, 1)),
        (3, "12", rev(0, 12)),
    ];
    for (s, text, r) in table {
        let scheme = &schemes()[s];
        assert_eq!(scheme.parse(text), Ok(r), "{text}");
        assert!(scheme.admits(r), "{text}");
        // A rev shows as the scheme writes it (a dash is the en dash), and reads back.
        let shown = scheme.show(r);
        assert_eq!(scheme.parse(&shown), Ok(r), "{shown}");
    }
    let a = &schemes()[0];
    assert!(a.parse("A").unwrap() < a.parse("B").unwrap() && a.parse("Z").unwrap() < a.parse("AA").unwrap());
    // A later stage comes after every rev of an earlier one.
    let staged = &schemes()[2];
    assert!(staged.parse("P99").unwrap() < staged.parse("A").unwrap());
}

#[test]
fn letters_run_past_z_as_spreadsheet_columns_and_never_use_a_skipped_letter() {
    let skip_io = &schemes()[1];
    let mut last = None;
    let mut shown = Vec::new();
    for _ in 0..(24 * 25 + 3) {
        let r = skip_io.next(last, false);
        shown.push(skip_io.show(r));
        last = Some(r);
    }
    assert_eq!(&shown[22..27], ["Y", "Z", "AA", "AB", "AC"]);
    assert_eq!(shown[24 + 24 - 1], "AZ");
    assert_eq!(shown[24 + 24], "BA");
    assert!(shown.iter().all(|s| !s.contains('I') && !s.contains('O')), "a skipped letter in the run");
    // Every word is new, and reads back as its place.
    let set: std::collections::BTreeSet<_> = shown.iter().collect();
    assert_eq!(set.len(), shown.len());
    // A skipped letter is not a rev of the stage, nor a word holding one.
    for bad in ["I", "O", "AI", "OA"] {
        assert!(skip_io.parse(bad).is_err(), "{bad}");
    }
    // Three letters at most.
    let three = skip_io.parse("ZZZ").unwrap();
    assert!(!skip_io.admits(skip_io.next(Some(three), false)));
}

#[test]
fn next_comes_from_the_scheme_and_moves_stage_only_when_asked() {
    let [dash, from_a, staged, default] = schemes();
    assert_eq!(dash.next(None, false), rev(0, 0));
    assert_eq!(dash.next(Some(rev(0, 0)), false), rev(0, 1));
    assert_eq!(dash.next(Some(rev(0, 26)), false), rev(0, 27));
    assert_eq!(from_a.next(None, false), rev(0, 1));
    assert_eq!(default.next(None, false), rev(0, 1));
    assert_eq!(default.show(default.next(Some(rev(0, 3)), false)), "4");
    assert_eq!(staged.next(None, false), rev(0, 1));
    assert_eq!(staged.show(staged.next(Some(rev(0, 9)), false)), "P10");
    // The next stage, when asked for at the issue.
    assert_eq!(staged.show(staged.next(Some(rev(0, 3)), true)), "A");
    assert!(staged.has_stage_after(rev(0, 3)) && !staged.has_stage_after(rev(1, 1)));
    // There is no stage after the last: asking for it gives the next of the same stage.
    assert_eq!(staged.show(staged.next(Some(rev(1, 1)), true)), "B");
    assert_eq!(default.next(Some(rev(0, 1)), true), rev(0, 2));
}

#[test]
fn a_rev_outside_the_scheme_is_refused_and_the_refusal_names_the_problem() {
    let [dash, from_a, staged, _] = schemes();
    // (scheme, text, words the refusal must hold)
    let table: [(&RevScheme, &str, &str); 8] = [
        (&dash, "a", "not a rev of this project"),
        (&dash, "A1", "not a rev of this project"),
        (&dash, "", "empty"),
        (&dash, "ABCD", "not a rev of this project"),
        (&from_a, "-", "not a rev of this project"),
        (&staged, "P1", "P01"),
        (&staged, "01", "not a rev of this project"),
        (&staged, "P0A", "not a rev of this project"),
    ];
    for (scheme, text, words) in table {
        let e = scheme.parse(text).expect_err(text).to_string();
        assert!(e.contains(words), "{text}: {e}");
    }
    // The message names what the revs are, stage by stage.
    assert!(dash.parse("x").unwrap_err().to_string().contains("\u{2013}, A, B"));
    assert!(staged.parse("x").unwrap_err().to_string().contains("P01, P02, P03, \u{2026}, A, B, C"));
}

#[test]
fn a_scheme_whose_stages_could_spell_the_same_text_is_refused() {
    let p = |t: &str| RevPrefix::new(t).ok();
    // (stages, refused)
    let table: Vec<(Vec<RevStage>, bool)> = vec![
        (vec![RevStage::numbers(1, 1), RevStage::numbers(2, 1)], true),
        (vec![RevStage::numbers(2, 1).with_prefix(p("P")), RevStage::numbers(1, 1)], false),
        (vec![RevStage::numbers(1, 1).with_prefix(p("P")), RevStage::numbers(1, 1).with_prefix(p("P1"))], true),
        (vec![RevStage::letters(false), RevStage::letters(false).with_prefix(p("P"))], true),
        (vec![RevStage::letters(false), RevStage::letters(false).with_prefix(p("I"))], false),
        (vec![RevStage::numbers(1, 1), RevStage::letters(false)], false),
        (vec![RevStage::numbers(2, 1).with_prefix(p("P")), RevStage::letters(false)], false),
        (vec![], true),
        (
            vec![
                RevStage::numbers(1, 1).with_prefix(p("A")),
                RevStage::numbers(1, 1).with_prefix(p("B")),
                RevStage::numbers(1, 1).with_prefix(p("C")),
                RevStage::numbers(1, 1).with_prefix(p("D")),
                RevStage::numbers(1, 1).with_prefix(p("E")),
            ],
            true,
        ),
    ];
    for (stages, refused) in table {
        let words: Vec<_> = stages.iter().map(|s| format!("{s:?}")).collect();
        assert_eq!(RevScheme::new(stages).is_err(), refused, "{words:?}");
    }
}

#[test]
fn stages_are_written_in_words_and_fields_of_the_other_kind_are_refused() {
    let scheme = schemes()[2].clone();
    let json = serde_json::to_value(&scheme).unwrap();
    assert_eq!(json, serde_json::json!({"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}, {"kind": "letters", "skip": "IO"}]}));
    assert_eq!(serde_json::from_value::<RevScheme>(json).unwrap(), scheme);
    // Defaults when left out: numbers 1 digit from 1; letters skip I and O.
    let short: RevScheme = serde_json::from_value(serde_json::json!({"stages": [{"kind": "letters"}]})).unwrap();
    assert_eq!(short, schemes()[1]);
    for bad in [
        serde_json::json!({"stages": [{"kind": "letters", "width": 2}]}),
        serde_json::json!({"stages": [{"kind": "numbers", "skip": "IO"}]}),
        serde_json::json!({"stages": [{"kind": "numbers", "width": 9}]}),
        serde_json::json!({"stages": [{"kind": "letters", "skip": "i"}]}),
        serde_json::json!({"stages": [{"kind": "letters", "skip": "ABCDEFGHIJKLMNOPQRSTUVWXY"}]}),
        serde_json::json!({"stages": [{"kind": "roman"}]}),
    ] {
        assert!(serde_json::from_value::<RevScheme>(bad.clone()).is_err(), "{bad}");
    }
    // A rev is its stage and place.
    assert_eq!(serde_json::to_value(rev(1, 3)).unwrap(), serde_json::json!({"stage": 1, "n": 3}));
    assert_eq!(rev(1, 3).key(), "1:3");
    assert_eq!(Rev::from_key("1:3"), Some(rev(1, 3)));
}

#[test]
fn a_project_with_a_rev_outside_its_scheme_or_out_of_order_is_not_well_formed() {
    let row = |r: Rev| Revision { rev: Some(r), issued: true, ..Revision::default() };
    let mut p = Project { revisions: vec![row(rev(0, 1)), row(rev(0, 2))], ..Project::default() };
    assert_eq!(p.problem(), None);
    p.revisions = vec![row(rev(1, 1))];
    assert!(p.problem().is_some_and(|m| m.contains("scheme")), "{:?}", p.problem());
    p.revisions = vec![row(rev(0, 1)), row(rev(0, 1))];
    assert!(p.problem().is_some_and(|m| m.contains("does not come after")), "{:?}", p.problem());
    p.revisions = vec![row(rev(0, 2)), row(rev(0, 1))];
    assert!(p.problem().is_some_and(|m| m.contains("does not come after")), "{:?}", p.problem());
    p.revisions = vec![Revision { issued: true, ..Revision::default() }];
    assert!(p.problem().is_some_and(|m| m.contains("without a rev")), "{:?}", p.problem());
    // Into the next stage is forward.
    p.rev_scheme = schemes()[2].clone();
    p.revisions = vec![row(rev(0, 1)), row(rev(0, 2)), row(rev(1, 1))];
    assert_eq!(p.problem(), None);
    // A scheme that spells one text twice makes the project not well formed.
    p.rev_scheme = RevScheme { stages: vec![RevStage::numbers(1, 1), RevStage::numbers(1, 1)] };
    p.revisions = Vec::new();
    assert!(p.problem().is_some_and(|m| m.contains("same rev")), "{:?}", p.problem());
}

#[test]
fn a_user_version_b_and_a_revision_b_are_two_points() {
    let user = PointName::Version(VersionName::new("B").unwrap());
    let rev = PointName::Revision(rev(0, 2));
    assert_ne!(user, rev);
    assert_eq!((user.kind(), rev.kind()), (PointKind::Version, PointKind::Revision));
    let mut m = BTreeMap::new();
    m.insert(user.clone(), 3u64);
    m.insert(rev.clone(), 7u64);
    assert_eq!(m.len(), 2);
    // A row's kind and key rebuild exactly the point, so a revision never reads as a version.
    for p in [&user, &rev] {
        assert_eq!(PointName::from_row(p.kind(), &p.key()).as_ref(), Some(p));
    }
    // The same key under the other kind is another point (or none).
    assert_eq!(PointName::from_row(PointKind::Revision, "B"), None);
}

#[test]
fn a_date_is_a_calendar_date_and_free_text_is_refused_by_name() {
    assert_eq!(parse_date("2026-11-22").unwrap().to_string(), "2026-11-22");
    for bad in ["next week", "22/11/2026", "2026-13-01", "2026-2-3", ""] {
        let e = parse_date(bad).expect_err(bad).to_string();
        assert!(e.contains("not a date") && e.contains("YYYY-MM-DD"), "{bad}: {e}");
    }
}

#[test]
fn a_revision_record_round_trips_with_an_iso_date_and_typed_rev() {
    let row = Revision {
        rev: Some(rev(0, 2)),
        date: Some(parse_date("2026-11-22").unwrap()),
        description: ecad_model::RevValue::new("Second issue").ok(),
        drawn: ecad_model::RevValue::new("CV").ok(),
        ecr: ecad_model::RevValue::new("ECR-114").ok(),
        issued: true,
        ..Revision::default()
    };
    let json = serde_json::to_value(&row).unwrap();
    assert_eq!(json["date"], "2026-11-22");
    assert_eq!(json["rev"], serde_json::json!({"stage": 0, "n": 2}));
    assert_eq!(json["issued"], true);
    assert_eq!(json["ecr"], "ECR-114");
    assert_eq!(serde_json::from_value::<Revision>(json).unwrap(), row);
    // A date that is not a date does not read.
    let bad = serde_json::json!({"date": "tomorrow"});
    assert!(serde_json::from_value::<Revision>(bad).is_err());
}

// ---------------------------------------------------------------- merge (condition 5)

mod merging {
    use super::*;
    use ecad_model::Document;
    use ecad_model::merge::apply;
    use ecad_model::merge::state::{Choice, Inputs, Plan, Scope};
    use ecad_model::naming::tag::HighWater;

    /// A document that issued revision `rev` (described as `what`) at log position `at`.
    fn issued(rev: Rev, at: u64, what: &str) -> Document {
        let mut d = Document::default();
        d.edit_parts(|parts| {
            parts.project.revisions =
                vec![Revision { rev: Some(rev), description: ecad_model::RevValue::new(what).ok(), issued: true, ..Revision::default() }];
            parts.versions.insert(PointName::Revision(rev), at);
        });
        d
    }

    fn plan(a: &Document, t: &Document, s: &Document, choices: &BTreeMap<String, Choice>) -> Plan {
        let high = HighWater::default();
        let scope = Scope { project: true, ..Scope::default() };
        let inp = Inputs {
            ancestor: a,
            target: t,
            source: s,
            scope: &scope,
            target_name: "main",
            source_name: "branch",
            keep_project_key: &|_| true,
            high: &high,
            edit_rule: &|_, _, v| Ok(v.to_string()),
            join: &|_, _, _| Err("no".into()),
            meets: &|_, _, _| Vec::new(),
        };
        apply::plan(&inp, choices)
    }

    #[test]
    fn the_same_revision_issued_on_both_branches_is_a_named_conflict_never_a_silent_pick() {
        let a = Document::default();
        let (t, s) = (issued(rev(0, 2), 3, "from main"), issued(rev(0, 2), 5, "from the branch"));
        let p = plan(&a, &t, &s, &BTreeMap::new());
        let c = p.conflicts.iter().find(|c| c.id.ends_with("/revision.issued")).expect("a revision conflict");
        assert!(c.what.contains("Revision 2") && c.what.contains("issued on both branches"), "{}", c.what);
        assert_eq!((c.target.as_str(), c.source.as_str()), ("issued at step 3", "issued at step 5"));
        assert!(c.choices.contains(&Choice::Target) && c.choices.contains(&Choice::Source));
        // Unanswered: nothing is merged, and the conflict is listed.
        assert!(p.ops.is_empty() && p.unanswered.contains(&c.id), "{:?}", p.unanswered);
        // It is the only conflict: the revision rows do not raise a second, unnamed one.
        assert_eq!(p.conflicts.len(), 1, "{:?}", p.conflicts.iter().map(|c| &c.what).collect::<Vec<_>>());
        // Answered, the answer decides: the branch's row replaces main's.
        let answers = BTreeMap::from([(c.id.clone(), Choice::Source)]);
        let p = plan(&a, &t, &s, &answers);
        assert!(p.unanswered.is_empty(), "{:?}", p.unanswered);
        assert!(
            p.ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyProject { after, .. }
                if after.revisions.first().and_then(|r| r.description.as_ref()).is_some_and(|d| d.as_str() == "from the branch"))),
            "{:?}",
            p.ops
        );
        let answers = BTreeMap::from([(c.id.clone(), Choice::Target)]);
        assert!(plan(&a, &t, &s, &answers).ops.is_empty(), "keeping main's row changes nothing");
    }

    #[test]
    fn different_revisions_or_a_version_of_the_same_spelling_do_not_clash() {
        let a = Document::default();
        // B on main, C on the branch: two revisions, no clash.
        let (t, s) = (issued(rev(0, 2), 3, "b"), issued(rev(0, 3), 5, "c"));
        assert!(!plan(&a, &t, &s, &BTreeMap::new()).conflicts.iter().any(|c| c.id.ends_with("/revision.issued")));
        // A user version "B" on the branch beside revision B on main: kinds differ, no clash, and
        // main's points are untouched (version names are branch-local history).
        let mut s = Document::default();
        s.edit_parts(|parts| parts.versions.insert(PointName::version("B").unwrap(), 5));
        let t = issued(rev(0, 2), 3, "b");
        let p = plan(&a, &t, &s, &BTreeMap::new());
        assert!(p.conflicts.is_empty(), "{:?}", p.conflicts.iter().map(|c| &c.what).collect::<Vec<_>>());
        assert!(p.ops.iter().all(|o| !matches!(o, ecad_model::Op::NameVersion { .. } | ecad_model::Op::UnnameVersion { .. })));
        // The same version name on both branches is two branch-local points: the merge neither
        // picks between them nor carries one across, so each side keeps its own.
        let (mut t, mut s) = (Document::default(), Document::default());
        t.edit_parts(|parts| parts.versions.insert(PointName::version("B").unwrap(), 3));
        s.edit_parts(|parts| parts.versions.insert(PointName::version("B").unwrap(), 5));
        let p = plan(&a, &t, &s, &BTreeMap::new());
        assert!(p.conflicts.is_empty() && p.ops.is_empty());
    }
}
