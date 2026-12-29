//! What a start does with the computer's own fonts: listing them opens every font file there is, which is slow while nothing
//! of them is in memory yet, so it waits until the window is shown, and a program without a window never does it unasked.

use std::time::Duration;

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_canvas::fonts::ttf::installed_listed;

/// Whether the fonts are listed within half a second.
fn soon_listed() -> bool {
    (0..20).any(|_| {
        std::thread::sleep(Duration::from_millis(25));
        installed_listed()
    })
}

#[test]
fn a_start_lists_the_installed_fonts_only_once_the_window_is_shown() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", "shell::installed_fonts::child_starts", "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

#[test]
#[ignore = "run by a_start_lists_the_installed_fonts_only_once_the_window_is_shown in a child process"]
fn child_starts() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`: the fonts are listed once for each process.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    let tmp = tempfile::Builder::new().prefix("ecad-installed-fonts-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut app = ecad_app::shell::app::App::with_file(None, &path).unwrap();
    let pdf = tmp.path().join("demo.pdf").to_string_lossy().into_owned();
    app.cad.session.execute("printbook", &serde_json::json!({"path": pdf})).unwrap();
    assert!(!soon_listed(), "the demo made, opened and printed asks for no installed font");
    drop(app);
    let mut h = harness_with(None);
    h.run_steps(3);
    assert!((0..20).any(|_| soon_listed()), "a window that is shown has them listed for the lists of fonts");
}
