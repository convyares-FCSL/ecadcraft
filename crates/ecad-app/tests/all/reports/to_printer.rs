//! The Print window on the demo, in a process of its own whose `PATH` holds only stand-ins for `lp` and `lpstat`: nothing
//! here prints, on any computer.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use ecad_app::publish::to_printer::{self as window, What};
use ecad_app::shell::Workspace;
use ecad_engine::export::printbook::{Paper, Scale};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use crate::canvas::mouse::Deltas;
use crate::common::{get_by_key, has_key};
use crate::pages::project_panel::head;
use crate::reports::orders::{click, demo_drawn, picture};
use crate::settings::languages::english_left;
use crate::shell::on_the_demo::{H, ribbon, ribbon_greyed};

const LONG: Duration = Duration::from_secs(60);

/// Writes down each argument, and refuses when told to.
const LP: &str = r#"#!/bin/sh
n=0; while [ -e "$STANDIN/job-$n" ]; do n=$((n+1)); done
for a in "$@"; do printf '%s\n' "$a" >> "$STANDIN/job-$n"; done
if [ -e "$STANDIN/refuse" ]; then echo "lp: Error - the printer is on fire." >&2; exit 1; fi
"#;
const LPSTAT: &str = r#"#!/bin/sh
if [ -e "$STANDIN/none" ]; then echo "lpstat: No destinations added." >&2; exit 0; fi
case "$1" in
-e) printf 'Labels\nOffice-A3\n';;
-d) echo "system default destination: Office-A3";;
esac
"#;

/// Runs `test` of this file with the stand-ins.
fn child(test: &str) {
    let d = tempfile::tempdir().unwrap();
    let (bin, tmp) = (d.path().join("bin"), d.path().join("tmp"));
    for f in [&bin, &tmp] {
        fs::create_dir(f).unwrap();
    }
    for (name, text) in [("lp", LP), ("lpstat", LPSTAT)] {
        fs::write(bin.join(name), text).unwrap();
        fs::set_permissions(bin.join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .envs([("ECAD_TEST_CHILD", "1".as_ref()), ("PATH", bin.as_os_str()), ("TMPDIR", tmp.as_os_str()), ("STANDIN", d.path().as_os_str())])
        .args(["--exact", &format!("reports::to_printer::{test}"), "--ignored", "--nocapture", "--test-threads=1"])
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

fn job(at: &Path, n: usize) -> Option<Vec<String>> {
    Some(fs::read_to_string(at.join(format!("job-{n}"))).ok()?.lines().map(String::from).collect())
}

fn open(h: &H) -> &window::PrintDialog {
    h.state().dialogs.print.as_ref().expect("the Print window is open")
}

/// Waits for what runs on the pool and shows it.
fn settle(h: &mut H) {
    assert!(h.state_mut().wait_print(LONG));
    h.run_steps(6);
}

fn choose(h: &mut H, id: &str, words: &str) {
    click(h, id);
    h.get_by_label(words).click();
    h.run_steps(6);
}

fn type_in(h: &mut H, id: &str, text: &str) {
    get_by_key(h, id).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    get_by_key(h, id).type_text(text);
    h.run_steps(6);
}

fn close(h: &mut H) {
    click(h, window::CANCEL);
    assert!(h.state().dialogs.print.is_none());
}

#[test]
fn print_opens_on_what_is_in_front_and_says_what_it_would_be() {
    child("child_opens_and_says");
}

#[test]
#[ignore = "run by print_opens_on_what_is_in_front_and_says_what_it_would_be in a child process"]
fn child_opens_and_says() {
    if standin().is_none() {
        return;
    }
    let deltas: Deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    let head_before = head(&mut h);

    // Ctrl+P on a page: that page, true size on its own paper, the default printer first.
    let page = h.state().panel.active.unwrap();
    h.key_press_modifiers(Modifiers::COMMAND, Key::P);
    h.run_steps(6);
    settle(&mut h);
    assert_eq!((open(&h).what, open(&h).plan.sheets), (What::Page(page, None), 1));
    assert_eq!(open(&h).printers.as_ref().unwrap().names, ["Office-A3", "Labels"]);
    assert!(open(&h).plan.papers.iter().all(|u| u.percent == 100 && u.size == u.paper));
    assert_eq!(open(&h).choice.colour, Some(false), "the project prints black");
    picture(&h, &deltas, "01-print-this-page.png");

    // A chosen paper is fitted, and the scale it comes to is said.
    choose(&mut h, window::PAPER, "A4");
    assert_eq!((open(&h).choice.paper, open(&h).choice.scale), (Paper::named("A4"), Scale::Fit));
    assert_eq!(open(&h).plan.papers[0].percent, 71);
    assert!(has_key(&h, "1 sheet A3 on A4: 71 %"));
    choose(&mut h, window::PAGES, "Whole book");
    let book = open(&h).plan.sheets;
    assert!(book > 2 && open(&h).plan.cut.is_empty());
    picture(&h, &deltas, "02-print-book-on-a4.png");

    // At true size it does not fit, and the pages it does not fit for are named.
    choose(&mut h, window::SCALE, "True size");
    assert!(!open(&h).plan.cut.is_empty());
    assert!(h.query_all_by_label_contains("Larger than the paper: ").next().is_some());
    picture(&h, &deltas, "03-print-does-not-fit.png");

    // A number that is none is said at its field, and Print waits.
    choose(&mut h, window::SCALE, "Percentage");
    type_in(&mut h, window::PERCENT, "999");
    assert!(get_by_key(&h, window::PRINT).accesskit_node().is_disabled());
    type_in(&mut h, window::PERCENT, "50");
    assert_eq!(open(&h).choice.scale, Scale::Percent(50));
    assert!(!get_by_key(&h, window::PRINT).accesskit_node().is_disabled());
    type_in(&mut h, window::COPIES, "0");
    assert!(get_by_key(&h, window::PRINT).accesskit_node().is_disabled());
    close(&mut h);
    assert_eq!(h.state().shell.state.print, window::Choice::default(), "nothing printed, nothing remembered");

    // In French and in German it has no English left.
    for language in ["fr", "de"] {
        let said = |id: &'static str| ecad_app::text::scope(language, || ecad_app::text::by_id(id));
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.key_press_modifiers(Modifiers::COMMAND, Key::P);
        h.run_steps(6);
        settle(&mut h);
        choose(&mut h, window::PAPER, "A4");
        choose(&mut h, window::PAGES, said("publish.to_printer.whole_book"));
        choose(&mut h, window::SCALE, said("publish.to_printer.true_size"));
        let left = english_left(&mut h, language);
        assert!(left.is_empty(), "{language}: {left:?}");
        picture(&h, &deltas, &format!("03-print-{language}.png"));
        close(&mut h);
    }
    h.state_mut().language_command("ui.language en");
    h.run_steps(6);

    // Release ▸ Publish: the ticked pages, from the ribbon and from the button beside Export PDF.
    h.state_mut().set_workspace(Workspace::Release);
    h.run_steps(8);
    assert!(!ribbon_greyed(&h, "Print"));
    picture(&h, &deltas, "04-publish.png");
    ribbon(&mut h, "Print");
    settle(&mut h);
    assert_eq!((open(&h).what, open(&h).plan.sheets), (What::Ticked, book));
    close(&mut h);
    let pages: Vec<_> = h.state().panel.rows().iter().map(|r| r.id).collect();
    for p in pages.into_iter().skip(1) {
        let sheets = h.state().panel.report_sheets(p).map_or(1, <[String]>::len);
        h.state_mut().publish.tick_report(p, sheets, false);
    }
    h.run_steps(4);
    click(&mut h, ecad_app::publish::PRINT);
    settle(&mut h);
    assert_eq!((open(&h).what, open(&h).plan.sheets), (What::Ticked, 1));
    close(&mut h);
    assert_eq!(head(&mut h), head_before, "looking records nothing");
}

#[test]
fn a_print_is_sent_said_and_remembered() {
    child("child_sends");
}

/// The file the window opened, when there was no printer.
static OPENED: Mutex<Option<PathBuf>> = Mutex::new(None);

#[test]
#[ignore = "run by a_print_is_sent_said_and_remembered in a child process"]
fn child_sends() {
    let Some(at) = standin() else { return };
    let deltas: Deltas = Deltas::default();
    let (_tmp, mut h) = demo_drawn(&deltas);
    h.state_mut().files.open_file = |f| {
        *OPENED.lock().unwrap() = Some(f.to_path_buf());
        Ok(())
    };
    let head_before = head(&mut h);
    h.state_mut().open_print(What::Book);
    h.run_steps(4);
    settle(&mut h);
    choose(&mut h, window::PRINTER, "Labels");
    choose(&mut h, window::PAPER, "A4");
    type_in(&mut h, window::COPIES, "2");
    click(&mut h, window::BOTH_SIDES);
    let sheets = open(&h).plan.sheets;

    // An error of the printer's system is shown as it says it, and the window stays.
    fs::write(at.join("refuse"), "").unwrap();
    click(&mut h, window::PRINT);
    settle(&mut h);
    assert!(open(&h).note.as_ref().unwrap().0.contains("lp: Error - the printer is on fire."), "{:?}", open(&h).note);
    picture(&h, &deltas, "05-printer-error.png");
    fs::remove_file(at.join("refuse")).unwrap();

    click(&mut h, window::PRINT);
    settle(&mut h);
    assert!(h.state().dialogs.print.is_none(), "the window closes once it is sent");
    let given = job(&at, 1).unwrap();
    assert!(given.windows(2).any(|w| w == ["-d", "Labels"]) && given.windows(2).any(|w| w == ["-n", "2"]), "{given:?}");
    assert!(job(&at, 2).is_none(), "one paper, one job");
    assert!(h.query_all_by_label_contains(&format!("{} sheets sent to Labels", sheets * 2)).next().is_some());
    picture(&h, &deltas, "06-sent.png");

    // The next time starts with the same choices, but one copy.
    h.state_mut().open_print_here();
    h.run_steps(4);
    settle(&mut h);
    let d = open(&h);
    assert_eq!((d.choice.printer.as_str(), d.choice.paper, d.choice.both_sides, d.copies.as_str()), ("Labels", Paper::named("A4"), true, "1"));
    close(&mut h);

    // With no printer the PDF is made and opened, and the window says so before and after.
    fs::write(at.join("none"), "").unwrap();
    h.state_mut().open_print_here();
    h.run_steps(4);
    settle(&mut h);
    assert!(has_key(&h, "No printer on this computer") && has_key(&h, "Open the PDF"));
    click(&mut h, window::PRINT);
    settle(&mut h);
    let opened = OPENED.lock().unwrap().clone().unwrap();
    assert!(opened.is_file() && open(&h).note.as_ref().unwrap().0.contains(&*opened.to_string_lossy()));
    picture(&h, &deltas, "07-no-printer.png");
    close(&mut h);
    assert_eq!(head(&mut h), head_before, "a print records nothing");
}
