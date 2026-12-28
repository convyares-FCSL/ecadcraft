//! **Report a problem**: the window shows the whole text a report has, with nothing of the project in it, and opens the
//! repository's bug form with that text or copies it.

use std::path::Path;
use std::sync::Mutex;

use crate::canvas::mouse::{Deltas, doc, harness_with, shot};
use crate::checks::ui::demo_file;
use crate::common::ById;
use ecad_app::shell::app::App;
use ecad_app::shell::host::Host;
use ecad_app::shell::report_problem::{COPY, HAPPENED, OPEN, PRIVATE, Report, SECURITY, WINDOW, own_words};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

type H = Harness<'static, App>;

/// The addresses the app asked the browser for, in place of a browser.
static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The demo project at a path with a name of its own.
fn demo() -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix("ecad-report-").tempdir().unwrap();
    let path = tmp.path().join("Brewery Pumps.ecadproj");
    std::fs::rename(demo_file(tmp.path()), &path).unwrap();
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.set_size(egui::vec2(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path.to_str().unwrap()).unwrap();
    h.run_steps(3);
    (tmp, h, deltas)
}

fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(h, deltas, &Path::new(&dir).join(name));
    }
}

fn report(h: &H) -> Report {
    h.state().report(&h.ctx).expect("the window is open")
}

/// `%0A` and the like read back.
fn decoded(address: &str) -> String {
    let mut out = Vec::new();
    let mut b = address.bytes();
    while let Some(c) = b.next() {
        match c {
            b'%' => out.push(u8::from_str_radix(&String::from_utf8(vec![b.next().unwrap(), b.next().unwrap()]).unwrap(), 16).unwrap()),
            c => out.push(c),
        }
    }
    String::from_utf8(out).unwrap()
}

/// The Help menu opens the window; what was typed, the version, the system, the screen and the last error are in the text, and
/// Open on GitHub and Copy take that text. In a process of its own: the first host a process installs stays, and this test
/// names the system through it.
#[test]
fn the_window_shows_the_text_that_goes() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", "shell::report_problem::child_reports_a_problem", "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

#[test]
#[ignore = "run by the_window_shows_the_text_that_goes in a child process"]
fn child_reports_a_problem() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    // Before any app is made: the first host stays.
    ecad_app::shell::host::install(Host { system: "Linux, aarch64".into(), ..Host::default() });
    let (_tmp, mut h, deltas) = demo();
    h.state_mut().files.open_web = |a| {
        OPENED.lock().unwrap().push(a.as_str().to_string());
        Ok(())
    };
    let id = doc(&mut h).devices().keys().next().unwrap().hex();
    let line = format!("setprop {}", json!({"device": id, "key": "rating.99", "value": "4 A"}));
    let refusal = h.state_mut().submit_command(&line).expect("refused");
    h.get_by_label("Help").click();
    h.run_steps(4);
    h.get_by_label("Report a problem…").click();
    h.run_steps(4);
    assert!(h.query_by_id(WINDOW).is_some());
    let area = h.query_by_id(HAPPENED).expect("a box for what happened");
    area.focus();
    area.type_text("The slash of a cable moved & turned.\nThen it was gone: 100 %");
    h.run_steps(4);
    picture(&h, &deltas, "report-a-problem.png");
    let r = report(&h);
    let text = r.text();
    assert!(text.contains("The slash of a cable moved & turned.\nThen it was gone: 100 %"), "{text}");
    assert!(text.contains(&format!("Version: {}", env!("CARGO_PKG_VERSION"))), "{text}");
    assert!(text.contains("System: Linux, aarch64"), "{text}");
    assert!(text.contains("Screen: 1920 x 1080, 100 %"), "{text}");
    let error = r.error.expect("the last error");
    assert!(error.starts_with("setprop: ") && error.len() > "setprop: ".len(), "{error} of {refusal}");

    h.query_by_id(COPY).unwrap().click();
    h.step();
    let copied =
        h.output().platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None });
    let copied = copied.or_else(|| {
        h.step();
        h.output().platform_output.commands.iter().find_map(|c| if let egui::OutputCommand::CopyText(t) = c { Some(t.clone()) } else { None })
    });
    assert_eq!(copied.as_deref(), Some(text.as_str()), "what is shown");

    h.query_by_id(OPEN).unwrap().click();
    h.run_steps(3);
    let address = OPENED.lock().unwrap().pop().expect("the browser was asked");
    assert!(address.starts_with("https://github.com/convyares-FCSL/ecadcraft/issues/new?template=bug_report.yml&"), "{address}");
    let fields = decoded(&address);
    for line in text.lines().filter(|l| !l.ends_with(':')) {
        let line = line.trim_start_matches("Version: ");
        assert!(fields.contains(line), "{line:?} in {fields}");
    }
    h.query_by_id(SECURITY).unwrap().click();
    h.run_steps(3);
    assert_eq!(OPENED.lock().unwrap().pop().as_deref(), Some(PRIVATE));
}

/// No error's words bring anything of the project along: its texts, its tags, its file, or an error of a project that is closed.
#[test]
fn nothing_of_the_project_is_in_the_report() {
    let (tmp, mut h, _) = demo();
    let d = doc(&mut h);
    let mut names: Vec<String> = vec!["Brewery".into(), "Pumps".into(), tmp.path().file_name().unwrap().to_string_lossy().into_owned()];
    names.extend(d.devices().values().filter_map(|x| x.tag.tag().map(ToString::to_string)));
    names.extend(d.pages().values().map(|p| p.title.to_string()).filter(|t| t.contains(' ')));
    names.retain(|n| n.chars().count() > 2);
    assert!(names.len() > 20, "{names:?}");
    // An error with every one of them in it, as an error writes a name: alone, in a sentence and in quotation marks.
    for n in &names {
        for words in
            [format!("{n} is not on the page."), format!("The device {n} has no symbol: \"{n}\" is in {}/{n}.ecadproj", tmp.path().display())]
        {
            h.state_mut().refuse("Go to", words, None);
            h.state_mut().open_report_problem();
            let error = report(&h).error.expect("the last error");
            assert!(!error.contains(n.as_str()), "{n} in {error}");
        }
    }
    h.state_mut().refuse("Go to", "The device is not on the page.".into(), None);
    h.state_mut().open_report_problem();
    assert_eq!(report(&h).error.as_deref(), Some("The device is not on the page."), "ECAD's own words stay");
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_report_problem();
    assert_eq!(report(&h).error.as_deref(), Some("…"), "the project is closed, so its names cannot be told");
}

/// What a person may write where ECAD writes its own: only ECAD's words stay.
#[test]
fn only_ecads_own_words_stay() {
    let own = |w: &str| own_words(w, &["pump room".to_string()]);
    assert_eq!(own("The device is not on the page."), "The device is not on the page.");
    assert_eq!(own("The pump room has no device."), "The … has no device.");
    assert_eq!(own("-K5 and =A1+B2-X1:4 are on page 12"), "… and … are on page …");
    assert_eq!(own("The file /home/someone/My jobs/line 4.ecadproj could not be read"), "The file … could not be read");
    assert_eq!(own("No device is named \"the wire\"."), "No device is named …");
    assert_eq!(own("Motor control.ecadproj could not be read"), "… could not be read");
    assert_eq!(own("The page Zurbrugg is open"), "The page … is open");
}

/// A text too long for an address goes to the clipboard whole, and the form opens without it.
#[test]
fn a_long_text_is_left_for_the_clipboard() {
    let r = Report { happened: "ä b ".repeat(600), version: "1".into(), system: "Windows, x86_64".into(), screen: "1 x 1".into(), error: None };
    let (address, left_out) = r.address();
    assert!(left_out && address.len() <= 2000 && !address.contains("what="), "{address}");
    assert!(address.contains("&platform=Windows&"));
    let (address, left_out) = Report { happened: "It stopped".into(), ..r }.address();
    assert!(!left_out && address.contains("&what=It%20stopped&"), "{address}");
}
