//! Printing from the app: the sheets on their paper, in the PDF's own units, and what the printer's system is handed.
//!
//! Nothing here prints. What sends runs in a child process whose `PATH` holds only stand-ins for `lp` and `lpstat`, which
//! write down what they are given.

use std::collections::BTreeSet;
use std::rc::Rc;

use ecad_engine::export::pdf;
use ecad_engine::export::print::{PrintParams, plan};
use ecad_engine::export::printbook::{self, OnPaper, Paper, Scale, Sheet};
use ecad_model::PageId;
use serde_json::{Value, json};

use crate::common::{H, id, pts};

const PT_PER_MM: f64 = 72.0 / 25.4;

/// An A3 page with a wire 100 mm long, and an A4 portrait page.
fn two_papers() -> (H, PageId, PageId) {
    let mut h = H::new(0x04_01);
    let first = h.first_page();
    h.points_at(&[(100.0, 100.0), (200.0, 100.0)]);
    h.run("wire", json!({"points": pts(&[(100.0, 100.0), (200.0, 100.0)]), "potential": "24V"})).unwrap();
    let second = id(&h.run("newpage", json!({"title": "Second"})).unwrap(), "page");
    h.run("pageprops", json!({"page": second, "sheet": "A4 portrait"})).unwrap();
    (h, first, second)
}

/// The width and height of the one page of a PDF with plain content, and the lengths of its level lines, in points.
fn size_and_lines(pdf: &[u8]) -> ((f64, f64), Vec<f64>) {
    let text = String::from_utf8_lossy(pdf);
    let number = |w: &str| w.parse::<f64>().ok();
    let page = text.split("/MediaBox").nth(1).unwrap().trim_start().trim_start_matches('[').split(']').next().unwrap();
    let page: Vec<f64> = page.split_whitespace().filter_map(number).collect();
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    let line = |w: &[&str]| {
        let (a, b) = ((number(w[0])?, number(w[1])?), (number(w[3])?, number(w[4])?));
        (w[2] == "m" && w[5] == "l" && (a.1 - b.1).abs() < 1e-3).then(|| (a.0 - b.0).abs())
    };
    ((page[2], page[3]), words.windows(6).filter_map(line).collect())
}

#[test]
fn a_sheet_is_as_large_on_its_paper_as_asked() {
    let (mut h, first, _) = two_papers();
    let tol = h.p(|p| p.tolerance);
    let (d, sheets) = printbook::build(&h.doc(), &[first], &BTreeSet::new(), tol, None).unwrap();
    let a4 = 210.0 / 297.0;
    for (paper, scale, size, k) in [
        (None, Scale::True, (420.0, 297.0), 1.0),
        (Paper::named("A4"), Scale::Fit, (297.0, 210.0), a4),
        (Paper::named("A4"), Scale::True, (297.0, 210.0), 1.0),
        (Paper::named("A2"), Scale::Percent(125), (594.0, 420.0), 1.25),
        (None, Scale::Percent(50), (420.0, 297.0), 0.5),
    ] {
        let on: Vec<Sheet> = sheets.iter().map(|s| s.clone().on(OnPaper { paper, scale })).collect();
        let drawn = Rc::new(pdf::Drawn::new(d.clone(), on.clone()));
        let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false };
        let ((w, high), lines) = size_and_lines(&pdf::write(&on, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap());
        assert!((w - size.0 * PT_PER_MM).abs() < 0.05 && (high - size.1 * PT_PER_MM).abs() < 0.05, "{paper:?} {scale:?}: {w} x {high}");
        let wire = 100.0 * k * PT_PER_MM;
        assert!(lines.iter().any(|l| (l - wire).abs() < 0.02), "{paper:?} {scale:?}: a wire of {wire} among {lines:?}");
        assert!((on[0].percent() - k * 100.0).abs() < 1e-9);
    }
}

#[test]
fn a_plan_says_the_scale_and_what_does_not_fit() {
    let (mut h, ..) = two_papers();
    let mut said = |v: Value| {
        let params: PrintParams = serde_json::from_value(v).unwrap();
        let p = h.p(|p| plan(p, &params)).unwrap();
        (p.papers.iter().map(|u| (u.size.clone(), u.paper.clone(), u.percent)).collect::<Vec<_>>(), p.cut)
    };
    let use_of = |size: &str, paper: &str, percent| (size.to_string(), paper.to_string(), percent);
    assert_eq!(said(json!({})), (vec![use_of("A3", "A3", 100), use_of("A4", "A4", 100)], vec![]));
    assert_eq!(said(json!({"paper": "A4"})), (vec![use_of("A3", "A4", 71), use_of("A4", "A4", 100)], vec![]), "fitted");
    let both = said(json!({"scale": 400})).1;
    assert_eq!(said(json!({"paper": "A4", "scale": "true"})).1, both[..1], "the A3 page is larger than A4");
    assert_eq!(said(json!({"scale": 101})).1.len(), 2);
}

#[test]
fn a_custom_size_prints_at_true_size_on_the_paper_that_holds_it() {
    let (mut h, first, _) = two_papers();
    h.run("pageprops", json!({"page": first, "sheet": "500x300"})).unwrap();
    let head = h.head();
    let p = h.p(|p| plan(p, &PrintParams::default())).unwrap();
    assert_eq!((p.papers[0].size.as_str(), p.papers[0].paper.as_str(), p.papers[0].percent), ("500 x 300 mm", "A2", 100));
    assert_eq!((p.cut, h.head()), (vec![], head));
}

#[test]
fn a_page_with_the_same_number_as_another_prints_by_itself_and_each_page_is_drawn_once() {
    let (mut h, first, second) = two_papers();
    let sheets = |h: &mut H, scope: Value| {
        let params: PrintParams = serde_json::from_value(json!({"scope": scope})).unwrap();
        h.p(|p| plan(p, &params)).map(|p| p.papers.iter().map(|u| (u.size.clone(), u.sheets)).collect::<Vec<_>>())
    };
    assert_eq!(sheets(&mut h, json!({"page": first.hex()})).unwrap(), [("A3".to_string(), 1)]);
    assert_eq!(sheets(&mut h, json!({"page": second.hex(), "sheet": 0})).unwrap(), [("A4".to_string(), 1)]);
    assert!(sheets(&mut h, json!({"pages": "1", "page": first.hex()})).is_err(), "one way to say it at a time");

    let doc = h.doc();
    let options = printbook::Options { files: printbook::Files::ByPaper, ..Default::default() };
    let (none, mut steps) = ((Default::default(), Default::default(), Default::default()), Vec::new());
    let mut step = |done, _| {
        steps.push(done);
        true
    };
    let book = [first, second, first];
    let made = printbook::print(&doc, &book, &none.0, &none.1, &none.2, 0.01, None, options, None, &mut step).unwrap();
    assert_eq!(made.files.iter().map(|f| f.1).collect::<Vec<_>>(), [1, 1, 1], "a file each time the paper changes: the book stays in its order");
    assert_eq!(steps, [1, 2, 3], "each sheet once, over all the files");
}

/// What sends needs programs that stand in for the system's, which only a process of its own can be given.
#[cfg(unix)]
mod sending {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;

    use ecad_engine::export::print::{Progress, prepare};
    use ecad_engine::export::printer::{Printers, Sent, Way};

    use super::*;

    /// Writes down each argument, keeps the file, and refuses when told to.
    const LP: &str = r#"#!/bin/sh
n=0; while [ -e "$STANDIN/job-$n" ]; do n=$((n+1)); done
for a in "$@"; do printf '%s\n' "$a" >> "$STANDIN/job-$n"; last="$a"; done
/bin/cp "$last" "$STANDIN/job-$n.pdf"
if [ -e "$STANDIN/refuse" ]; then echo "lp: Error - the printer is on fire." >&2; exit 1; fi
echo "request id is x-1 (1 file(s))"
"#;
    const LPSTAT: &str = r#"#!/bin/sh
if [ -e "$STANDIN/none" ]; then echo "lpstat: No destinations added." >&2; exit 0; fi
case "$1" in
-e) printf 'Labels\nOffice-A3\n';;
-d) echo "system default destination: Office-A3";;
esac
"#;
    const POWERSHELL: &str = r#"#!/bin/sh
printf '%s\n' "$ECAD_PRINT_FILE" >> "$STANDIN/windows"
[ ! -e "$STANDIN/refuse" ]
"#;

    fn child(test: &str) {
        let d = tempfile::tempdir().unwrap();
        let (bin, tmp) = (d.path().join("bin"), d.path().join("tmp"));
        for f in [&bin, &tmp] {
            fs::create_dir(f).unwrap();
        }
        for (name, text) in [("lp", LP), ("lpstat", LPSTAT), ("powershell.exe", POWERSHELL)] {
            fs::write(bin.join(name), text).unwrap();
            fs::set_permissions(bin.join(name), fs::Permissions::from_mode(0o755)).unwrap();
        }
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .env("ECAD_TEST_CHILD", "1")
            .env("PATH", &bin)
            .env("TMPDIR", &tmp)
            .env("STANDIN", d.path())
            .env_remove("SystemRoot")
            .args(["--exact", &format!("export::print::sending::{test}"), "--ignored", "--nocapture", "--test-threads=1"])
            .output()
            .unwrap();
        let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
    }

    /// The stand-ins' folder, in the child only.
    fn standin() -> Option<PathBuf> {
        std::env::var_os("ECAD_TEST_CHILD")?;
        std::env::var_os("STANDIN").map(PathBuf::from)
    }

    /// What `lp` was given for job `n`.
    fn job(at: &Path, n: usize) -> Option<Vec<String>> {
        Some(fs::read_to_string(at.join(format!("job-{n}"))).ok()?.lines().map(String::from).collect())
    }

    fn has(job: &[String], option: &str) -> bool {
        job.windows(2).any(|w| w[0] == "-o" && w[1] == option)
    }

    fn after<'a>(job: &'a [String], flag: &str) -> &'a str {
        &job[job.iter().position(|a| a == flag).unwrap() + 1]
    }

    fn left() -> usize {
        fs::read_dir(std::env::temp_dir()).unwrap().count()
    }

    #[test]
    fn a_print_goes_to_lp_as_asked_and_only_when_asked() {
        child("child_prints");
    }

    #[test]
    #[ignore = "run by a_print_goes_to_lp_as_asked_and_only_when_asked in a child process"]
    fn child_prints() {
        let Some(at) = standin() else { return };
        let (mut h, ..) = two_papers();
        let head = h.head();
        let v = h.run("print", json!({})).unwrap();
        assert_eq!((v["sent"].clone(), v["printer"].clone(), v["sheets"].clone()), (json!(false), json!("Office-A3"), json!(2)));
        assert_eq!(v["printers"], json!(["Office-A3", "Labels"]), "the default first");
        assert!(job(&at, 0).is_none(), "nothing is sent until it is asked for");

        // Two papers: the book once for each copy, a job for each paper.
        let v = h.run("print", json!({"copies": 2, "both_sides": true, "colour": "mono", "send": true})).unwrap();
        assert!(v["message"].as_str().unwrap().starts_with("4 sheets sent to Office-A3."), "{v}");
        let jobs: Vec<Vec<String>> = (0..).map_while(|n| job(&at, n)).collect();
        let media: Vec<bool> = jobs.iter().map(|j| has(j, "media=iso_a3_297x420mm")).collect();
        assert_eq!(media, [true, false, true, false]);
        for j in &jobs {
            assert_eq!((after(j, "-d"), after(j, "-n")), ("Office-A3", "1"));
            assert!(has(j, "print-scaling=none") && has(j, "print-color-mode=monochrome"), "{j:?}");
            let sides = if has(j, "media=iso_a3_297x420mm") { "sides=two-sided-short-edge" } else { "sides=two-sided-long-edge" };
            assert!(has(j, sides), "{j:?}");
        }
        assert_eq!(left(), 0, "the PDFs are gone");

        // One paper: one job, the printer makes the copies.
        h.run("print", json!({"printer": "Labels", "paper": "A4", "copies": 3, "colour": "colour", "send": true})).unwrap();
        let j = job(&at, 4).unwrap();
        assert_eq!((after(&j, "-d"), after(&j, "-n")), ("Labels", "3"));
        assert!(has(&j, "media=iso_a4_210x297mm") && has(&j, "sides=one-sided") && !has(&j, "print-color-mode=monochrome"), "{j:?}");
        let pdf = String::from_utf8_lossy(&fs::read(at.join("job-4.pdf")).unwrap()).into_owned();
        assert_eq!(pdf.matches("/MediaBox").count(), 2);
        assert!(job(&at, 5).is_none());

        fs::write(at.join("refuse"), "").unwrap();
        let e = h.run("print", json!({"send": true})).unwrap_err().to_string();
        assert!(e.contains("lp: Error - the printer is on fire."), "{e}");
        assert_eq!((left(), h.head()), (0, head), "nothing left, nothing recorded");

        fs::write(at.join("none"), "").unwrap();
        let e = h.run("print", json!({"send": true})).unwrap_err().to_string();
        assert!(e.contains("No printer is set up on this computer. lpstat: No destinations added."), "{e}");
    }

    #[test]
    fn a_print_stops_and_a_pdf_that_has_to_stay_does() {
        child("child_stops_and_keeps");
    }

    #[test]
    #[ignore = "run by a_print_stops_and_a_pdf_that_has_to_stay_does in a child process"]
    fn child_stops_and_keeps() {
        let Some(at) = standin() else { return };
        let (mut h, ..) = two_papers();
        let mut run = |way: &Way, progress: &Progress| {
            let job = h.project.configure(&mut h.s, |p| prepare(p, &PrintParams::default())).unwrap().unwrap();
            job.run(way, progress)
        };
        let stopped = Progress::default();
        stopped.stop.store(true, Ordering::Relaxed);
        let printer = Printers::find().way(None);
        assert_eq!(run(&printer, &stopped).unwrap_err().to_string(), "Printing stopped. Nothing was sent.");
        assert!(job(&at, 0).is_none() && left() == 0);

        let done = Progress::default();
        let Ok(Sent::File(pdf)) = run(&Way::File, &done) else { panic!("no printer: the PDF") };
        assert!(pdf.is_file() && done.sending.load(Ordering::Relaxed));
        assert_eq!(done.drawn.load(Ordering::Relaxed), 2);
        assert_eq!(fs::metadata(pdf.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700, "only this person's");

        // As on Windows: the program is given the whole book, and where there is none the PDF is left to open.
        assert_eq!(run(&Way::PdfProgram, &Progress::default()).unwrap(), Sent::PdfProgram);
        let given = fs::read_to_string(at.join("windows")).unwrap();
        assert!(Path::new(given.trim()).is_file(), "the program may still be reading it");
        fs::write(at.join("refuse"), "").unwrap();
        assert!(matches!(run(&Way::PdfProgram, &Progress::default()).unwrap(), Sent::File(p) if p.is_file()));
    }
}

/// A text is written in one go, not letter by letter, and still says what it says.
#[test]
fn a_text_is_one_piece_in_the_pdf() {
    let (mut h, _, page) = two_papers();
    h.run("text", json!({"at": [100, 150], "text": "Pump station east"})).unwrap();
    let tol = h.p(|p| p.tolerance);
    let (d, sheets) = printbook::build(&h.doc(), &[page], &BTreeSet::new(), tol, None).unwrap();
    let texts: Vec<String> = d
        .model
        .iter()
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    let letters: usize = texts.iter().map(|t| t.chars().filter(|c| !c.is_whitespace()).count()).sum();
    let drawn = Rc::new(pdf::Drawn::new(d, sheets.clone()));
    let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false };
    let bytes = pdf::write(&sheets, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap();
    let pieces = String::from_utf8_lossy(&bytes).split_ascii_whitespace().filter(|w| *w == "BT").count();
    assert!(texts.iter().any(|t| t == "Pump station east"), "{texts:?}");
    assert!(letters > 2 * texts.len() && pieces <= texts.len(), "{pieces} pieces for {} texts of {letters} letters", texts.len());
}

/// docs/user/styles.md, "Text styles": a tag, which is bold, is in the font's Bold face in the PDF, and other text in its
/// SemiBold. With regular text (docs/user/publish.md, "Release ▸ Publish") the tag stays bold.
#[test]
fn bold_text_has_the_bold_face_in_the_pdf() {
    let (mut h, _, page) = two_papers();
    h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    h.run("text", json!({"at": [100, 150], "text": "Pump station east"})).unwrap();
    let doc = h.doc();
    let tol = h.p(|p| p.tolerance);
    let faces = |regular: bool| {
        let (mut d, sheets) = printbook::build(&doc, &[page], &BTreeSet::new(), tol, None).unwrap();
        if regular {
            ecad_engine::styles::draw::plain_text(&mut d, &doc);
        }
        let drawn = Rc::new(pdf::Drawn::new(d, sheets.clone()));
        let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false };
        let bytes = pdf::write(&sheets, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap();
        let text = String::from_utf8_lossy(&bytes).into_owned();
        ["Regular", "SemiBold", "Bold"].map(|f| text.contains(&format!("+BarlowSemiCondensed-{f}")))
    };
    assert_eq!(faces(false), [false, true, true], "Regular, SemiBold, Bold");
    assert_eq!(faces(true), [true, false, true], "Regular, SemiBold, Bold");
}

/// A character no font has is the box that stands for it on paper too, drawn and not written.
#[test]
fn a_character_no_font_has_prints_as_its_box() {
    let (mut h, _, page) = two_papers();
    let filled = |h: &mut H| {
        let tol = h.p(|p| p.tolerance);
        let (d, sheets) = printbook::build(&h.doc(), &[page], &BTreeSet::new(), tol, None).unwrap();
        let drawn = Rc::new(pdf::Drawn::new(d, sheets.clone()));
        let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false };
        let bytes = pdf::write(&sheets, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap();
        String::from_utf8_lossy(&bytes).split_ascii_whitespace().filter(|w| matches!(*w, "f" | "f*")).count()
    };
    let before = filled(&mut h);
    h.run("text", json!({"at": [100, 150], "text": "\u{10FFFD}"})).unwrap();
    assert_eq!(filled(&mut h), before + 1);
}
