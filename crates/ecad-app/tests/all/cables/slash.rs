//! Cable Slash headless (a 1280×800 window, egui_kittest,
//! elements by name): fixture F typed, **Cable Slash** clicked by label, the first point clicked on
//! the canvas, the crossing preview before the second click, then the cable, its dots, the echo
//! and one-step undo.
//!
//! UI checks of Cable Slash, driving the app headless (egui_kittest, elements by label) in a 1280×800 window.
//!
//! - the ECAD tab's **Cable Slash** entry (id `ecad.cableslash`, Wiring
//!   group, between Disconnect and Add to Cable) starts the interactive form with an empty Command
//!   field and the first prompt.
//! - two canvas clicks on fixture F make one cable of W0, W5, W10; the
//!   overlay paints one filled 5 px dot in the cable colour at each member crossing and none on
//!   the plain line; a blocked second slash is refused and keeps the first point.
//! - reference screenshots of the slash preview, the slash and the refused slash,
//!   written to `$ECAD_TESTER_SHOTS` when set and a wgpu adapter exists; pixel checks then run on
//!   the rendered frames.

use crate::canvas::mouse::Deltas;
use crate::common::{self, Opts, click, doc, head, ok, overlay_shapes, pixel, pointer_to, prompt, screen, shot, type_enter};
use ecad_app::shell::app::App;
use ecad_canvas::ext::MarkShape;
use eframe::egui::{self, Key, Pos2};
use egui_kittest::Harness;
use serde_json::json;
use std::sync::Arc;

fn harness() -> Harness<'static, App> {
    common::harness(Opts::new())
}

/// Fixture F, typed; the view shows -20..80 × -30..40.
fn fixture(h: &mut Harness<'static, App>) {
    for line in [
        r#"wire {"points":[[0,0],[60,0]]}"#,
        r#"wire {"points":[[0,5],[60,5]]}"#,
        r#"wire {"points":[[0,10],[60,10]]}"#,
        r#"line {"points":[[0,15],[60,15]]}"#,
    ] {
        assert!(h.state_mut().submit_command(line).is_none(), "{line}");
    }
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [-20, -30], "p2": [80, 40]})).unwrap();
    h.run_steps(3);
}

#[test]
fn a_cable_is_made_by_two_clicks_from_the_ecad_tab() {
    let mut h = harness();
    fixture(&mut h);
    let before = head(&mut h);
    common::press(&mut h, "Cable");
    h.run_steps(3);
    assert_eq!(prompt(&h), "Specify first point of cable line or [Cable]:");
    assert!(h.state().command.text.is_empty(), "the Command field stays empty");
    // First point by a click in empty space below the wires, second typed exactly.
    let below = screen(&h, 28.0, -3.0);
    click(&mut h, below);
    assert_eq!(prompt(&h), "Specify second point of cable line or [Undo/Cable]:");
    let above = screen(&h, 32.0, 18.0);
    pointer_to(&mut h, above);
    let cursor = h.state().cad.canvas.cursor.unwrap();
    let says = h.state().cad.session.says(cursor);
    assert!(says.is_some_and(|w| w.text.starts_with("-> 3 wires") && !w.refused), "the count shows before the second click");
    assert_eq!(head(&mut h), before, "the preview writes nothing");
    type_enter(&mut h, "32,18");
    assert_eq!(head(&mut h), before, "the card asks about it first");
    type_enter(&mut h, "");
    assert!(h.state().cad.session.running.is_none(), "an accepted slash ends the command");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    assert_eq!(d.cables().len(), 1);
    assert_eq!(d.cables().values().next().unwrap().cores.len(), 3);
    let dots = h
        .state()
        .cad
        .session
        .owner_overlay()
        .into_iter()
        .filter(|m| m.shape == MarkShape::Dot && (m.color.0, m.color.1, m.color.2) == (0x7a, 0x3f, 0xe0))
        .count();
    assert_eq!(dots, 3, "a cable-colour dot on each member");
    // One undo takes cable and slash.
    ok(&mut h, "u");
    assert_eq!(head(&mut h), before + 2);
    let d = doc(&mut h);
    assert!(d.cables().is_empty() && d.representations().values().all(|r| r.role != ecad_model::Role::Slash));
}

#[test]
fn a_refused_slash_keeps_the_first_point_and_esc_writes_nothing() {
    let mut h = harness();
    fixture(&mut h);
    assert!(h.state_mut().submit_command(r#"cableslash {"from":[28,-3],"to":[32,18]}"#).is_none());
    let before = head(&mut h);
    common::press(&mut h, "Cable");
    h.run_steps(3);
    type_enter(&mut h, "40,3");
    type_enter(&mut h, "40,7");
    assert!(h.state().cad.session.running.is_some(), "refused: the command goes on");
    assert_eq!(prompt(&h), "Specify second point of cable line or [Undo/Cable]:");
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), before, "nothing written");
}

/// Texture updates in order: `Some(image)` sets, `None` frees.
/// Keeps every texture delta so a frame can be rendered later (see `shot`).
fn harness_with(deltas: Option<Deltas>) -> Harness<'static, App> {
    common::harness(Opts::new().deltas(deltas))
}

/// Fixture F: four lines 60 mm long at y = 0, 5, 10 and 15 (the first three drawn with Wire); then `zoom e`.
fn fixture_zoomed_to_drawing(h: &mut Harness<'static, App>) {
    ok(h, r#"wire {"points":[[0,0],[60,0]]}"#);
    ok(h, r#"wire {"points":[[0,5],[60,5]]}"#);
    ok(h, r#"wire {"points":[[0,10],[60,10]]}"#);
    h.state_mut().cad.run("line", json!({"points": [[0, 15], [60, 15]]})).unwrap();
    h.state_mut().cad.session.set_selection(Vec::new());
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    h.run_steps(3);
}

/// Whether `c` is `want`, or as good as.
fn close(c: egui::Color32, want: egui::Color32) -> bool {
    c.r().abs_diff(want.r()) < 60 && c.g().abs_diff(want.g()) < 60 && c.b().abs_diff(want.b()) < 60
}

/// Whether a colour near `want` is painted within `r` pixels of `at`.
fn painted_near(img: &egui::ColorImage, at: Pos2, r: f32, want: egui::Color32) -> bool {
    let ri = r.ceil() as i32;
    (-ri..=ri).any(|dx| (-ri..=ri).any(|dy| close(pixel(img, at + egui::vec2(dx as f32, dy as f32)), want)))
}

// The colours of a preview that will be made, and of one that will be refused.
const GREEN: egui::Color32 = egui::Color32::from_rgb(0, 255, 0);
const RED: egui::Color32 = egui::Color32::from_rgb(255, 0, 0);

/// Fixture F: where the slash (28,-3) → (32,18) crosses the line at height `y`.
fn crossing(y: f64) -> (f64, f64) {
    (28.0 + 4.0 * (y + 3.0) / 21.0, y)
}

/// The entry's id, label, group, place and tooltip; the Delete tooltip names cables.
/// The ECAD tab entry clicked by label, two clicks on the canvas,
/// one cable; crossing dots painted; a blocked second slash is refused; the reference screenshots.
#[test]
fn cable_slash_by_label() {
    cable_slash_by_label_with_shots(None);
}

/// The reference screenshots: the same steps as [`cable_slash_by_label`] with the frames
/// rendered and compared. Runs only when `ECAD_TESTER_SHOTS` names a folder (and a wgpu adapter
/// exists), so the behaviour test above stays deterministic.
#[test]
fn cable_slash_screenshots() {
    let Some(out) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else {
        eprintln!("ECAD_TESTER_SHOTS not set: screenshots skipped");
        return;
    };
    cable_slash_by_label_with_shots(Some(out));
}

/// The steps of [`cable_slash_by_label`]; with `out`, also the frames written there and their pixels checked.
fn cable_slash_by_label_with_shots(out: Option<std::path::PathBuf>) {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    // The slash is clicked between grid points: 5 mm snap off, as F9 does.
    h.state_mut().cad.session.settings.snapmode = false;
    fixture_zoomed_to_drawing(&mut h);
    let before = head(&mut h);
    // Leave text in the Command field to check the click clears it.
    h.state_mut().command.text = "stale text".into();
    common::press(&mut h, "Cable");
    assert_eq!(prompt(&h), "Specify first point of cable line or [Cable]:");
    assert!(h.state().command.text.is_empty(), "the Command field is left empty");
    assert!(h.state().command_hint().is_none(), "no template note");
    assert_eq!(head(&mut h), before, "starting writes nothing");
    // First click, then the cursor at the second point: the preview (green rings, count).
    let a = screen(&h, 28.0, -3.0);
    click(&mut h, a);
    assert_eq!(prompt(&h), "Specify second point of cable line or [Undo/Cable]:");
    let b = screen(&h, 32.0, 18.0);
    pointer_to(&mut h, b);
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "the preview writes nothing");
    let preview_img = out.as_ref().and_then(|dir| {
        std::fs::create_dir_all(dir).unwrap();
        shot(&h, &deltas, &dir.join("004-slash-preview.png"))
    });
    // Commit, with the answers the card has.
    click(&mut h, b);
    type_enter(&mut h, "");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(h.state().cad.session.running.is_none(), "the command ends");
    let d = doc(&mut h);
    assert_eq!(d.cables().len(), 1);
    let k = d.cables().values().next().unwrap();
    assert_eq!(k.cores.len(), 3, "W0, W5, W10");
    let ys: Vec<f64> = k
        .cores
        .iter()
        // Fixture F's lines end free: each core sits on its line, no wire yet.
        .map(|m| d.routes()[&m.route().unwrap()].points[0].y)
        .collect();
    assert_eq!(ys, vec![0.0, 5.0, 10.0], "crossing order");
    // Hovering the slash lists the cable's wires in order; hovering writes
    // nothing.
    let (x, y) = crossing(7.5);
    let on_slash = screen(&h, x, y);
    pointer_to(&mut h, on_slash);
    h.run_steps(5);
    let lines = h.state().hover_lines().map(|l| l.iter().map(|x| x.text.clone()).collect::<Vec<String>>()).unwrap_or_default();
    // A new cable has an automatic tag.
    assert!(lines.iter().any(|l| l.starts_with("Cable -W")), "hover on the slash: {lines:?}");
    assert!(lines.iter().any(|l| l == "Wires: 3"), "hover on the slash: {lines:?}");
    assert_eq!(head(&mut h), before + 1, "hovering writes nothing");
    // Pointer away (empty canvas, off the compass); dots at the three crossings, none on the plain
    // line, no end marks on the slash.
    let away = screen(&h, 10.0, -8.0);
    pointer_to(&mut h, away);
    h.run_steps(3);
    let cable = common::sheet_colour(&mut h, ecad_model::palette::Meaning::Cable);
    let shapes = overlay_shapes(&h);
    for y in [0.0, 5.0, 10.0] {
        let (x, y) = crossing(y);
        let at = screen(&h, x, y);
        assert!(
            shapes.iter().any(|s| (s.0 - at).length() < 1.0 && s.2 == cable && s.3 && (s.1 - 5.0).abs() < 0.01),
            "5 px cable-colour dot at {x},{y}: {:?}",
            shapes.iter().filter(|s| (s.0 - at).length() < 3.0).collect::<Vec<_>>()
        );
    }
    let (x, y) = crossing(15.0);
    let on_line = screen(&h, x, y);
    assert!(!shapes.iter().any(|s| (s.0 - on_line).length() < 3.0 && s.2 == cable), "no dot on the plain line");
    for (x, y) in [(28.0, -3.0), (32.0, 18.0)] {
        let at = screen(&h, x, y);
        assert!(!shapes.iter().any(|s| (s.0 - at).length() < 1.0), "the slash has no end marks at {x},{y}");
    }
    let done_img = out.as_ref().and_then(|dir| shot(&h, &deltas, &dir.join("004-slash.png")));
    // A second slash across W5 only: refused, the first point kept.
    common::press(&mut h, "Cable");
    let (p, q) = (screen(&h, 40.0, 3.0), screen(&h, 40.0, 7.0));
    click(&mut h, p);
    pointer_to(&mut h, q);
    h.run_steps(3);
    let refused_img = out.as_ref().and_then(|dir| shot(&h, &deltas, &dir.join("004-slash-refused.png")));
    let head1 = head(&mut h);
    click(&mut h, q);
    assert_eq!(head(&mut h), head1, "refused: nothing written");
    assert_eq!(prompt(&h), "Specify second point of cable line or [Undo/Cable]:", "the first point is kept");
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), head1);
    // A slash across no wires previews `-> no wires` in the error colour, rendered as the no-wires screenshot.
    common::press(&mut h, "Cable");
    // On the sheet: what lies outside it is covered by the backdrop.
    let (p, q) = (screen(&h, 10.0, 1.0), screen(&h, 14.0, 4.0));
    click(&mut h, p);
    pointer_to(&mut h, q);
    h.run_steps(3);
    let none_img = out.as_ref().and_then(|dir| shot(&h, &deltas, &dir.join("004-slash-no-wires.png")));
    let none_cursor = q;
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert_eq!(head(&mut h), head1);
    if let Some(img) = &none_img {
        // Words in the theme's error colour beside the cursor, and none in its good colour.
        let count = |want: ecad_model::palette::Color| {
            let want = ecad_widgets::color(want);
            (-160..160)
                .flat_map(|dx| (-120..120).map(move |dy| (dx, dy)))
                .filter(|(dx, dy)| close(pixel(img, none_cursor + egui::vec2(*dx as f32, *dy as f32)), want))
                .count()
        };
        let (red, green) = (count(ecad_widgets::SHELL.error), count(ecad_widgets::SHELL.ok));
        assert!(red > 20 && green == 0, "`-> no wires` is in the error colour: {red} pixels of it, {green} of the good one");
    }
    // Pixel checks when frames were rendered.
    let Some(done) = done_img else {
        eprintln!("ECAD_TESTER_SHOTS not set or no wgpu adapter: screenshots skipped");
        return;
    };
    for y in [0.0, 5.0, 10.0] {
        let (x, y) = crossing(y);
        assert!(painted_near(&done, screen(&h, x, y), 2.0, cable), "cable-colour dot at {x},{y} in 004-slash.png");
    }
    if let Some(img) = preview_img {
        for y in [0.0, 5.0, 10.0] {
            let (x, y) = crossing(y);
            let ring = screen(&h, x, y) + egui::vec2(8.0, 0.0);
            assert!(painted_near(&img, ring, 2.0, GREEN), "green ring at {x},{y} in 004-slash-preview.png");
        }
    }
    if let Some(img) = refused_img {
        let ring = screen(&h, 40.0, 5.0) + egui::vec2(8.0, 0.0);
        assert!(painted_near(&img, ring, 2.0, RED), "red ring on W5 in 004-slash-refused.png");
    }
}
