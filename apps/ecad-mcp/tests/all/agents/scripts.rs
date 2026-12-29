//! `ecad-mcp --script`: a list of commands from a file or stdin, its answers and its exit code.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};

use ecad_mcp::{EcadMcp, Options};
use ecad_model::Author;
use serde_json::{Value, json};
use tempfile::TempDir;

/// The checked-in example, as docs/agents/scripts.md runs it.
const EXAMPLE: &str = include_str!("../../../../../examples/script/small-page.txt");

/// The binary with `dir` as both automation roots.
fn binary(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ecad-mcp"));
    c.arg("--automation-read-root").arg(dir).arg("--automation-write-root").arg(dir).args(args);
    c.env(ecad_engine::cables::views::SETTINGS_ENV, dir).current_dir(dir);
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

/// Run `script`, written to a file in `dir`: its exit code, its answers and what it said beside them.
fn run(dir: &TempDir, script: &str, args: &[&str]) -> (Option<i32>, Vec<Value>, String) {
    std::fs::write(dir.path().join("script.txt"), script).unwrap();
    let all: Vec<&str> = ["--script", "script.txt"].iter().chain(args).copied().collect();
    read(binary(dir.path(), &all).stdin(Stdio::null()).output().unwrap())
}

fn read(out: Output) -> (Option<i32>, Vec<Value>, String) {
    let answers = String::from_utf8(out.stdout).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    (out.status.code(), answers, String::from_utf8_lossy(&out.stderr).into_owned())
}

fn numbers(answers: &[Value]) -> Vec<(u64, bool)> {
    answers.iter().map(|a| (a["line"].as_u64().unwrap(), a["ok"].as_bool().unwrap())).collect()
}

/// How many steps of the history of `dir`'s `name` are the agent `by`'s.
fn steps(dir: &TempDir, name: &str, by: &str) -> usize {
    let mut s = EcadMcp::open(&dir.path().join(name).to_string_lossy(), Options::default()).unwrap().0;
    let log = s.with_session(|s, p| p.read(s, |p, _| p.ledger.log().to_vec()).unwrap()).unwrap();
    log.iter().filter(|t| t.author == Author::Agent(by.into())).count()
}

#[test]
fn the_example_draws_a_page_in_a_new_project() {
    let dir = TempDir::new().unwrap();
    let (code, answers, said) = run(&dir, EXAMPLE, &["--write", "--create", "pump.ecadproj"]);
    assert_eq!(code, Some(0), "{said}\n{answers:?}");
    let commands = EXAMPLE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).count();
    assert_eq!(answers.len(), commands);
    assert!(answers.iter().all(|a| a["ok"] == json!(true)), "{answers:?}");
    let devices = answers.last().unwrap()["reply"].to_string();
    for tag in ["X01", "Q01", "S01", "K01"] {
        assert!(devices.contains(tag), "{tag}: {devices}");
    }
    // Each wire ends on a device at both ends.
    let wires = answers.iter().filter(|a| a["command"] == "wire" && a["reply"]["wire"].is_string()).count();
    assert_eq!(wires, 4, "{answers:?}");
    assert_eq!(steps(&dir, "pump.ecadproj", "script"), commands - 1, "each change is a step of its own");
}

#[test]
fn a_script_stops_at_the_first_refusal_and_keeps_what_ran_unless_told_to_go_on() {
    let dir = TempDir::new().unwrap();
    let script = "newfolder {\"name\": \"A\"}\n\n# a comment\nnosuchcommand {}\nwire 0,0 60,0\nnewfolder {\"name\": \"B\"}\n";
    let (code, answers, said) = run(&dir, script, &["--write", "--create", "a.ecadproj"]);
    assert_eq!((code, numbers(&answers)), (Some(3), vec![(1, true), (4, false)]), "{said}");
    assert_eq!((&answers[1]["kind"], &answers[1]["what"]), (&json!("not_found"), &json!("command")));
    assert!(said.contains("stopped at line 4"), "{said}");
    assert_eq!(steps(&dir, "a.ecadproj", "script"), 1);

    let (code, answers, said) = run(&dir, script, &["--write", "--keep-going", "--agent", "nightly", "--create", "b.ecadproj"]);
    assert_eq!((code, numbers(&answers)), (Some(3), vec![(1, true), (4, false), (5, false), (6, true)]), "{said}");
    assert_eq!(answers[2]["kind"], json!("needs_value"));
    assert_eq!(steps(&dir, "b.ecadproj", "nightly"), 2);
}

#[test]
fn without_write_a_script_only_reads_and_files_stay_out_of_reach() {
    let dir = TempDir::new().unwrap();
    let (code, ..) = run(&dir, "project\n", &["--create", "a.ecadproj"]);
    assert_eq!(code, Some(0));
    let before = std::fs::read(dir.path().join("a.ecadproj")).unwrap();
    let (code, answers, _) = run(&dir, "devices\nnewfolder {\"name\": \"A\"}\nsaveas {\"path\": \"b.ecadproj\"}\n", &["--keep-going", "a.ecadproj"]);
    assert_eq!((code, numbers(&answers)), (Some(3), vec![(1, true), (2, false), (3, false)]));
    assert_eq!((&answers[1]["kind"], &answers[2]["kind"]), (&json!("read_only"), &json!("not_allowed")), "{answers:?}");
    assert_eq!(std::fs::read(dir.path().join("a.ecadproj")).unwrap(), before);
}

#[test]
fn a_script_saves_the_pdf_in_the_write_folder() {
    let dir = TempDir::new().unwrap();
    let print = "newpage {\"title\": \"A\"}\nprintbook {\"path\": \"out/book.pdf\"}\nprintbook {\"path\": \"../book.pdf\"}\n";
    let (code, answers, said) = run(&dir, print, &["--write", "--create", "a.ecadproj"]);
    assert_eq!((code, numbers(&answers)), (Some(3), vec![(1, true), (2, true), (3, false)]), "{said}\n{answers:?}");
    assert!(std::fs::read(dir.path().join("out").join("book.pdf")).unwrap().starts_with(b"%PDF"));
    assert_eq!(answers[2]["kind"], json!("not_allowed"), "{answers:?}");
}

/// A program that writes the script reads each answer before it writes the next line; and while it runs, the project is
/// its own.
#[test]
fn a_script_from_stdin_answers_at_once_and_holds_the_file() {
    let dir = TempDir::new().unwrap();
    let mut child = binary(dir.path(), &["--script", "-", "--write", "--create", "a.ecadproj"]).spawn().unwrap();
    let mut to = child.stdin.take().unwrap();
    let mut from = BufReader::new(child.stdout.take().unwrap());
    let mut ask = |line: &str| {
        writeln!(to, "{line}").unwrap();
        let mut answer = String::new();
        from.read_line(&mut answer).unwrap();
        serde_json::from_str::<Value>(&answer).unwrap()
    };
    let made = ask("newfolder {\"name\": \"A\"}");
    assert_eq!(made["ok"], json!(true), "{made}");
    // Another script finds the file held: it can read, and is refused its change.
    let (code, answers, said) = run(&dir, "project\nnewfolder {\"name\": \"B\"}\n", &["--write", "a.ecadproj"]);
    assert_eq!((code, numbers(&answers)), (Some(3), vec![(1, true), (2, false)]), "{said}");
    assert_eq!(answers[1]["kind"], json!("read_only"));
    assert_eq!(ask("newfolder {\"name\": \"C\"}")["ok"], json!(true));
    drop(to);
    assert_eq!(child.wait_with_output().unwrap().status.code(), Some(0));
    assert_eq!(steps(&dir, "a.ecadproj", "script"), 2);
}

#[test]
fn a_wrong_command_line_or_project_has_a_code_of_its_own() {
    let dir = TempDir::new().unwrap();
    let other = TempDir::new().unwrap();
    std::fs::write(other.path().join("far.txt"), "project\n").unwrap();
    let far = other.path().join("far.txt").to_string_lossy().into_owned();
    for args in [&["--script"][..], &["--keep-going"], &["--script", "missing.txt"], &["--script", &far]] {
        let (code, answers, said) = read(binary(dir.path(), args).stdin(Stdio::null()).output().unwrap());
        assert_eq!((code, answers.len()), (Some(2), 0), "{args:?}: {said}");
    }
    let (code, answers, said) = run(&dir, "project\n", &["missing.ecadproj"]);
    assert_eq!((code, answers.len()), (Some(1), 0), "{said}");
}
