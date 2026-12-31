//! **Report a problem**: the window shows the whole text a report has, with nothing of the project in it, and opens the
//! repository's form for a bug, an idea or a question with that text, or copies it. A picture of the window, pictures of the
//! person's own and the project file go along when ticked, in a folder.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::canvas::mouse::{Deltas, doc, harness_with};
use crate::checks::ui::demo_file;
use crate::common::{ById, save_both, shot, shots};
use ecad_app::shell::app::App;
use ecad_app::shell::host::Host;
use ecad_app::shell::report_problem::attached::{ADD, AGAIN, ASIDE, PROJECT, TAKE_OFF, WINDOW_PICTURE};
use ecad_app::shell::report_problem::{COPY, HAPPENED, Kind, OPEN, PRIVATE, Report, SECURITY, TITLE, WINDOW, own_words};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

type H = Harness<'static, App>;

/// The addresses the app asked the browser for, in place of a browser.
static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// The folders the app asked the file manager for, in place of a file manager.
static FOLDERS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn note_folder(folder: &Path) -> std::io::Result<()> {
    FOLDERS.lock().unwrap().push(folder.to_path_buf());
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, bytes)
}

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

/// Run test `name` in a process of its own: the first host a process installs stays.
fn in_a_child(name: &str) {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", &format!("shell::report_problem::{name}"), "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

fn type_in(h: &mut H, id: &str, words: &str) {
    let field = h.query_by_id(id).expect("the field is shown");
    field.focus();
    field.type_text(words);
    h.run_steps(3);
}

/// Click `id`, scrolled into view first.
fn press(h: &mut H, id: &str) {
    h.query_by_id(id).unwrap_or_else(|| panic!("{id} is shown")).scroll_to_me();
    h.run_steps(3);
    h.query_by_id(id).unwrap().click();
    h.step();
}

/// The Help menu opens the window; what was typed, the version, the system, the screen and the last error are in the text, and
/// Open on GitHub and Copy take that text.
#[test]
fn the_window_shows_the_text_that_goes() {
    in_a_child("child_reports_a_problem");
}

/// Nothing goes along until it is ticked. What is ticked is put in one folder, which opens with the form, under names that say
/// nothing of the person or the project; the next report's folder holds only its own.
#[test]
fn what_is_ticked_goes_along_in_a_folder() {
    in_a_child("child_takes_files_along");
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
    press(&mut h, OPEN);
    h.run_steps(3);
    assert!(OPENED.lock().unwrap().is_empty(), "a report has a title");
    type_in(&mut h, TITLE, "A slash moves");
    save_both(&mut h, &deltas, "report-a-problem");
    let r = report(&h);
    let text = r.text();
    assert!(text.starts_with("Title: A slash moves\n"), "{text}");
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
        let line = line.trim_start_matches("Version: ").trim_start_matches("Title: ");
        assert!(fields.contains(line), "{line:?} in {fields}");
    }
    h.query_by_id(SECURITY).unwrap().click();
    h.run_steps(3);
    assert_eq!(OPENED.lock().unwrap().pop().as_deref(), Some(PRIVATE));
}

#[test]
#[ignore = "run by what_is_ticked_goes_along_in_a_folder in a child process"]
fn child_takes_files_along() {
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    let kept = tempfile::tempdir().unwrap();
    // Before any app is made: the first host stays.
    let settings = ecad_engine::cables::views::Settings::at(kept.path());
    ecad_app::shell::host::install(Host { settings, open_folder: note_folder, keep_private: write, ..Host::default() });
    let (tmp, mut h, deltas) = demo();
    h.state_mut().files.open_web = |a| {
        OPENED.lock().unwrap().push(a.as_str().to_string());
        Ok(())
    };
    let own = tmp.path().join("Somebody's desk.png");
    std::fs::write(&own, ecad_engine::problem_report::png([120, 90], [200, 120, 60].repeat(120 * 90)).unwrap()).unwrap();
    let picks = craft_host::ScriptedFiles::answering(vec![craft_host::Picked::Paths(vec![own.clone()])]);
    h.state_mut().files.picker = std::sync::Arc::new(picks);
    h.state_mut().open_report_problem();
    h.run_steps(3);
    type_in(&mut h, TITLE, "A menu is cut off");
    type_in(&mut h, HAPPENED, "The last line of the menu is outside its box.");
    let folder = kept.path().join(ecad_engine::problem_report::FOLDER);

    press(&mut h, OPEN);
    h.run_steps(3);
    assert!(OPENED.lock().unwrap().pop().is_some(), "the form opens");
    assert!(FOLDERS.lock().unwrap().is_empty() && !folder.exists(), "nothing goes along by itself");

    press(&mut h, WINDOW_PICTURE);
    pictured(&mut h, &deltas, 0.0, [40, 20]);
    press(&mut h, AGAIN);
    let again = pictured(&mut h, &deltas, ASIDE, [60, 30]);
    press(&mut h, ADD);
    h.run_steps(4);
    assert!(h.query_by_id(&format!("{TAKE_OFF}.0")).is_some(), "the picture is shown");
    press(&mut h, PROJECT);
    h.run_steps(3);
    save_both(&mut h, &deltas, "report-files");

    press(&mut h, OPEN);
    h.run_steps(3);
    assert_eq!(FOLDERS.lock().unwrap().pop().as_deref(), Some(folder.as_path()));
    let address = OPENED.lock().unwrap().pop().expect("the form opens too");
    let named = |f: &Path| {
        let mut names: Vec<String> = std::fs::read_dir(f).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    };
    assert_eq!(named(&folder), ["picture-1.png", "project.zip", "window.png"]);
    let window = ecad_canvas::pictures::read(&std::fs::read(folder.join("window.png")).unwrap(), u32::MAX).unwrap();
    assert_eq!(window.px.map(|n| n as usize), again, "the picture taken again");
    let zip = std::fs::read(folder.join("project.zip")).unwrap();
    assert!(zip.starts_with(b"PK"), "a zip");
    for named in ["Brewery", "Somebody", &tmp.path().file_name().unwrap().to_string_lossy()] {
        assert!(!decoded(&address).contains(named) && !report(&h).text().contains(named), "{named} in the text");
        assert!(!zip.windows(named.len()).any(|w| w == named.as_bytes()), "{named} in the names of the zip");
    }

    press(&mut h, WINDOW_PICTURE);
    press(&mut h, PROJECT);
    press(&mut h, OPEN);
    h.run_steps(3);
    assert_eq!(named(&folder), ["picture-1.png"], "only what is ticked now");
}

/// The report steps aside for `wait` seconds, the window is pictured without it, and it comes back with the picture: the frame
/// as it is where this run keeps pictures, else a plain one of `size`. The picture's size.
fn pictured(h: &mut H, deltas: &Deltas, wait: f64, size: [usize; 2]) -> [usize; 2] {
    let start = h.ctx.input(|i| i.time);
    let asked = (0..4000).find_map(|_| {
        h.step();
        assert!(h.query_by_id(WINDOW).is_none(), "the report is not in the picture");
        let commands = h.output().viewport_output.values().flat_map(|v| &v.commands);
        commands.filter_map(|c| if let egui::ViewportCommand::Screenshot(s) = c { Some(s.clone()) } else { None }).next()
    });
    let waited = h.ctx.input(|i| i.time) - start;
    assert!(waited >= wait && waited < wait + 1.0, "{waited} s");
    let real = shots().and_then(|dir| shot(h, deltas, &dir.join("report-window.png")));
    let image = real.unwrap_or_else(|| egui::ColorImage::filled(size, egui::Color32::GREEN));
    let size = image.size;
    asked.expect("a picture is asked for").complete(std::sync::Arc::new(image));
    h.run_steps(3);
    assert!(h.query_by_id(WINDOW).is_some() && h.query_by_id(AGAIN).is_some(), "the report is back, with the picture");
    assert!(!report(h).title.is_empty(), "with what was typed");
    size
}

/// An idea goes to the form for ideas and a question to the questions, each with all of its text.
#[test]
fn an_idea_and_a_question_have_forms_of_their_own() {
    let bug = Report {
        kind: Kind::Bug,
        title: "Grid & snap".into(),
        happened: "It is cut off".into(),
        version: "1".into(),
        system: "Linux, aarch64".into(),
        screen: "1 x 1".into(),
        error: None,
    };
    let forms = [
        (Kind::Bug, "issues/new?template=bug_report.yml&title=Grid%20%26%20snap&what=It%20is%20cut%20off&", true),
        (Kind::Idea, "issues/new?template=feature_proposal.yml&title=Grid%20%26%20snap&problem=It%20is%20cut%20off&proposal=Grid", false),
        (Kind::Question, "discussions/new?category=q-a&title=Grid%20%26%20snap&body=It%20is%20cut%20off", true),
    ];
    for (kind, form, system) in forms {
        let r = Report { kind, ..bug.clone() };
        let (address, left_out) = r.address();
        assert!(!left_out && address.contains(form), "{address}");
        assert_eq!((r.text().contains("aarch64"), address.contains("aarch64")), (system, system), "what is shown is what goes: {kind:?}");
    }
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
    let r = Report {
        kind: Kind::Bug,
        title: "A long one".into(),
        happened: "ä b ".repeat(600),
        version: "1".into(),
        system: "Windows, x86_64".into(),
        screen: "1 x 1".into(),
        error: None,
    };
    for kind in [Kind::Bug, Kind::Idea, Kind::Question] {
        // The longest title there is, in the letters an address has the least room for.
        let (address, left_out) = Report { kind, title: "\u{4e00}".repeat(100), ..r.clone() }.address();
        assert!(left_out && address.len() <= 2000 && address.contains("&title=%E4"), "{kind:?}: {address}");
    }
    let (address, left_out) = r.address();
    assert!(left_out && address.len() <= 2000 && !address.contains("what="), "{address}");
    assert!(address.contains("&platform=Windows&"));
    let (address, left_out) = Report { happened: "It stopped".into(), ..r }.address();
    assert!(!left_out && address.contains("&what=It%20stopped&"), "{address}");
}
