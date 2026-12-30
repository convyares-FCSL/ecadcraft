//! UI checks of the cable look and cores. Reference ends use the cable model (a cable
//! representation with role `reference` holding one Point item, built directly here). The tests drive the
//! app headless (egui_kittest, elements by label) in a 1280×800 window.
//!
//! - **Core Label** (`ecad.cablecore`) clicked by its label, a wire clicked
//!   on the canvas, a label typed: the prompt, the echo, one transaction.
//! - Lineweights are shown when the app opens a project.
//! - Reference screenshots, written to `$ECAD_TESTER_SHOTS` when set and a wgpu
//!   adapter exists, with pixel checks on the rendered frames: traditional cores, the fan,
//!   the one-sided fan, the fan at small zoom and the core prompt.

use std::path::PathBuf;
use std::sync::Arc;

use crate::canvas::mouse::Deltas;
use crate::common::{self, Opts, Tmp, click, pointer_to};
use ecad_app::shell::app::App;
use ecad_canvas::geom::Vec2;
use ecad_engine::cables::views::{self};
use eframe::egui::{self, Key, Pos2};
use egui_kittest::Harness;
use serde_json::{Value, json};

/// A new-project harness whose views are remembered in `settings`.
fn harness(settings: &Tmp, deltas: Option<Deltas>) -> Harness<'static, App> {
    common::harness(Opts::new().views_at(settings.0.clone()).deltas(deltas))
}

fn head(h: &mut Harness<'static, App>) -> u64 {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
}

fn views_of(h: &mut Harness<'static, App>) -> Value {
    h.state_mut().cad.run("cableview", json!({})).unwrap()["views"].clone()
}

#[allow(dead_code)]
fn fan_lines(h: &mut Harness<'static, App>) -> usize {
    let d = h.state_mut().cad.session.doc().unwrap();
    d.model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).filter(|e| e.common.layer == views::LAYER).count()
}

fn screen(h: &Harness<'static, App>, x: f64, y: f64) -> Pos2 {
    h.state().cad.canvas.xf.expect("canvas laid out").to_screen(Vec2::new(x, y))
}

fn prompt(h: &Harness<'static, App>) -> String {
    h.state().cad.session.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn ok(h: &mut Harness<'static, App>, line: &str) {
    let e = h.state_mut().submit_command(line);
    assert!(e.is_none(), "{line}: {e:?}");
    h.run_steps(2);
}

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, Wake, Waker};
    struct T(std::thread::Thread);
    impl Wake for T {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(T(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        if let Poll::Ready(v) = f.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::park_timeout(std::time::Duration::from_millis(5));
    }
}

/// Render the harness's last frame with egui-wgpu and save it as PNG; `None` without an adapter.
fn shot(h: &Harness<'static, App>, deltas: &Deltas, path: &std::path::Path) -> Option<egui::ColorImage> {
    use eframe::egui_wgpu::{self, wgpu};
    let _alone = crate::common::graphics();
    let setup = egui_wgpu::WgpuSetup::without_display_handle();
    let instance = block_on(setup.new_instance());
    let config = egui_wgpu::WgpuConfiguration { wgpu_setup: setup, ..Default::default() };
    let rs = block_on(egui_wgpu::RenderState::create(&config, &instance, None, egui_wgpu::RendererOptions::PREDICTABLE)).ok()?;
    let ctx = &h.ctx;
    let ppp = ctx.pixels_per_point();
    {
        let mut r = rs.renderer.write();
        for (id, img) in deltas.lock().unwrap().iter() {
            match img {
                Some(img) => r.update_texture(&rs.device, &rs.queue, *id, img),
                None => r.free_texture(id),
            }
        }
    }
    let size = ctx.content_rect().size() * ppp;
    let screen = egui_wgpu::ScreenDescriptor { pixels_per_point: ppp, size_in_pixels: [size.x.round() as u32, size.y.round() as u32] };
    let tess = ctx.tessellate(h.output().shapes.clone(), ppp);
    let mut encoder = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    let texture = rs.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: screen.size_in_pixels[0], height: screen.size_in_pixels[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rs.target_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    {
        let mut r = rs.renderer.write();
        let user = r.update_buffers(&rs.device, &rs.queue, &mut encoder, &tess, &screen);
        {
            let mut pass = encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        resolve_target: None,
                        ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                        depth_slice: None,
                    })],
                    ..Default::default()
                })
                .forget_lifetime();
            r.render(&mut pass, &tess, &screen);
        }
        rs.queue.submit(user.into_iter().chain(std::iter::once(encoder.finish())));
    }
    let (w, hgt) = (texture.width() as usize, texture.height() as usize);
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
    let padded = (w * 4).div_ceil(align) * align;
    let buffer = rs.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (padded * hgt) as u64,
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut enc = rs.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    enc.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded as u32), rows_per_image: None },
        },
        wgpu::Extent3d { width: w as u32, height: hgt as u32, depth_or_array_layers: 1 },
    );
    let idx = rs.queue.submit(std::iter::once(enc.finish()));
    let (tx, rx) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |v| drop(tx.send(v)));
    rs.device.poll(wgpu::PollType::Wait { submission_index: Some(idx), timeout: Some(std::time::Duration::from_secs(20)) }).ok()?;
    rx.recv().ok()?.ok()?;
    let data = buffer.slice(..).get_mapped_range().ok()?.to_vec();
    let bgra = matches!(rs.target_format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut pixels = Vec::with_capacity(w * hgt);
    for row in data.chunks_exact(padded) {
        for &[c0, c1, c2, _] in row[..w * 4].as_chunks::<4>().0 {
            let (r, g, b) = if bgra { (c2, c1, c0) } else { (c0, c1, c2) };
            pixels.push(egui::Color32::from_rgb(r, g, b));
        }
    }
    let image = egui::ColorImage { size: [w, hgt], pixels, source_size: egui::vec2(w as f32, hgt as f32) };
    ecad_canvas::view::control::save_picture(&image, path).unwrap();
    Some(image)
}

fn pixel(img: &egui::ColorImage, at: Pos2) -> egui::Color32 {
    let (x, y) = (at.x.round() as usize, at.y.round() as usize);
    img.pixels.get(y * img.size[0] + x).copied().unwrap_or_default()
}

/// A drawn component at `x`: a closed rectangle typed, converted (JSON form), terminals at
/// y = 0, 5, 10, 15.
fn component(h: &mut Harness<'static, App>, rectangle: &str, x: f64) {
    let t = h.state_mut();
    let before: Vec<_> =
        t.cad.session.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).map(|e| e.handle).collect();
    t.cad.session.cmdline(rectangle).unwrap();
    let lines: Vec<String> = t
        .cad
        .session
        .doc()
        .unwrap()
        .model
        .iter()
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .map(|e| e.handle)
        .filter(|x| !before.contains(x))
        .map(|x| x.hex())
        .collect();
    assert_eq!(lines.len(), 4);
    t.cad.run("convertcomponent", json!({ "handles": lines })).unwrap();
    for y in [0, 5, 10, 15] {
        t.cad.run("addconnectionpoint", json!({"handle": lines[0], "at": [x, y as f64]})).unwrap();
    }
    h.run_steps(1);
}

/// Fixture H: wires W1 to W4 (y = 0, 5, 10, 15) from a component at x = 0 to x = 120, where they land on a second
/// component when `right` and on bare connection points otherwise, cut by cable C1's slash; then `zoom e`.
/// Returns the cable's hex id and the wires' hex ids by y.
fn fixture(h: &mut Harness<'static, App>, right: bool) -> (String, Vec<String>) {
    component(h, "line -10,-5 0,-5 0,20 -10,20 c", 0.0);
    if right {
        component(h, "line 120,-5 130,-5 130,20 120,20 c", 120.0);
    }
    let mut wires = Vec::new();
    for (i, y) in [0, 5, 10, 15].into_iter().enumerate() {
        // Without the right-hand component its ends land on bare connection points.
        let r = crate::common::wire_pp(h.state_mut(), &[(0.0, f64::from(y)), (120.0, f64::from(y))]);
        let w = r["wire"].as_str().unwrap().to_string();
        let tag = format!("W{}", i + 1);
        h.state_mut().cad.run("wirenumber", json!({"wire": w, "value": tag})).unwrap();
        wires.push(w);
    }
    let r = h.state_mut().cad.run("cableslash", json!({"from": [58, -3], "to": [62, 18], "tag": "C1"})).unwrap();
    let cable = r["cable"].as_str().unwrap().to_string();
    h.state_mut().cad.run("cableedit", json!({"cable": cable, "set": {"cable_type": "4/C #10"}})).unwrap();
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(3);
    (cable, wires)
}

/// A reference end of the cable at `at` (one Point item in a `reference` representation), one transaction.
fn reference_end(h: &mut Harness<'static, App>, cable: &str, at: (f64, f64)) {
    use ecad_model::{CableId, Color, Form, Item, ItemId, ItemKind, Op, Primitive, Pt, Representation, RepresentationId, Style, Subject};
    // The first reference end of a cable on a page is placed with `addreference`; a second one there
    // (`addreference` refuses it; only a hand-edited file has one) is built with the ops.
    if h.state_mut().cad.run("addreference", json!({"cable": cable, "direction": "to", "at": [at.0, at.1]})).is_ok() {
        h.run_steps(2);
        return;
    }
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let (page, layer) = p.read(&mut t.cad.session, |p, _| (p.ledger.document().page_order()[0], p.default_layer)).unwrap();
    let k = CableId::parse(cable).unwrap();
    let item = ItemId::from(0x0977_0000_0000_0000_0000_0000_0000_0001);
    let rep = RepresentationId::from(0x0978_0000_0000_0000_0000_0000_0000_0001);
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let ops = vec![
        Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Primitive(Primitive::Point { at: Pt::new(at.0, at.1) })) },
        Op::LinkRepresentation {
            id: rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Cable(k),
                page,
                form: Form::CableEnd { direction: ecad_model::objects::aid::ReferenceDirection::From, link: None },
                role: ecad_model::Role::Reference,
                items: vec![item],
                connection_points: Default::default(),
                locked: false,
            },
        },
    ];
    p.apply_ops(&mut t.cad.session, "Cable reference", ops).unwrap();
    h.run_steps(2);
}

/// A project opened in the app shows lineweights.
#[test]
fn lineweights_are_shown_when_the_app_opens_a_project() {
    let settings = Tmp::new("lw");
    let h = harness(&settings, None);
    assert!(h.state().cad.session.settings.lwdisplay, "LWDISPLAY on after opening a project");
}

/// The entry's id, label, group, tooltip and place.
/// Core Label by its button on fixture H, with the reference screenshots.
#[test]
fn check_a_core_label_by_label_and_reference_screenshots() {
    let out = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap();
    }
    let settings = Tmp::new("shots");
    let deltas: Deltas = Arc::default();
    let mut h = harness(&settings, Some(deltas.clone()));
    let (cable, wires) = fixture(&mut h, true);
    let away = screen(&h, 60.0, 45.0);
    // Check A: Core Label by its label, click W3's route, type 3.
    let before = head(&mut h);
    h.state_mut().command.text = "stale".into();
    common::press(&mut h, "Core Label");
    h.run_steps(3);
    assert_eq!(prompt(&h), "Select a wire in a cable:");
    assert!(h.state().command.text.is_empty(), "the Command field is left empty");
    let w3 = screen(&h, 30.0, 10.0);
    click(&mut h, w3);
    assert_eq!(prompt(&h), "Core number or colour for W3 <none>:");
    pointer_to(&mut h, away);
    h.run_steps(3);
    let prompt_img = out.as_ref().and_then(|d| shot(&h, &deltas, &d.join("009-core-prompt.png")));
    ok(&mut h, "3");
    assert!(h.state().cad.session.log.iter().any(|l| l == "Wire W3 is now core 3 of cable -C01."), "{:?}", h.state().cad.session.log.last());
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(prompt(&h), "Select a wire in a cable:", "back to step 1");
    h.key_press(Key::Escape);
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none());
    // The other three by the JSON form.
    for (i, w) in wires.iter().enumerate() {
        if i != 2 {
            h.state_mut().cad.run("cablecore", json!({"wire": w, "core": format!("{}", i + 1)})).unwrap();
        }
    }
    h.run_steps(2);
    pointer_to(&mut h, away);
    h.run_steps(3);
    let labels = ["1", "2", "3", "4"].map(|core| common::drawn_text(&mut h, core));
    let trad_img = out.as_ref().and_then(|d| shot(&h, &deltas, &d.join("009-traditional-cores.png")));
    // Fan view by clicking Cable View and the slash.
    common::press(&mut h, "Cable View");
    h.run_steps(3);
    let slash = screen(&h, 60.0, 7.5);
    click(&mut h, slash);
    assert_eq!(views_of(&mut h)[&cable], "fan");
    h.key_press(Key::Escape);
    h.run_steps(2);
    pointer_to(&mut h, away);
    h.run_steps(3);
    let fan_img = out.as_ref().and_then(|d| shot(&h, &deltas, &d.join("009-fan.png")));
    // Pixel checks when frames were rendered.
    let (Some(trad), Some(fan), Some(prompt_img)) = (trad_img, fan_img, prompt_img) else {
        eprintln!("ECAD_TESTER_SHOTS not set or no wgpu adapter: screenshots skipped");
        return;
    };
    // Small zoom: about a quarter of the size (taken last: it changes the view the checks use).
    let small_zoom = |h: &mut Harness<'static, App>| {
        ok(h, "zoom s 0.25x");
        pointer_to(h, away);
        h.run_steps(3);
        out.as_ref().and_then(|d| shot(h, &deltas, &d.join("009-fan-small-zoom.png")))
    };
    // The cable is drawn in the drawing's ink.
    let ink = common::drawn_colour(&mut h);
    let paper = common::sheet_colour(&mut h, ecad_model::palette::Meaning::Sheet);
    // Traditional: core labels just past the slash crossings.
    for ((at, _), y) in labels.into_iter().zip([0.0, 5.0, 10.0, 15.0]) {
        let crossing = screen(&h, 58.0 + 4.0 * (y + 3.0) / 21.0, y);
        assert!(at.x > crossing.x && at.y < crossing.y && at.distance(crossing) < 30.0, "core label just past the crossing at y {y}");
        assert!(common::colour_near(&trad, at, 6, ink), "core label at y {y}");
        // The lowest route lies on the sheet's edge, under the backdrop.
        if y > 0.0 {
            assert!(common::colour_near(&trad, screen(&h, 82.0, y), 1, ink), "route at y {y} drawn in traditional");
        }
    }
    // Fan: the routes hidden between the spines (x = 82, clear of the label box, which now sits on
    // the wires' rows, and of the grid's dots, which are drawn over the lines); the trunk (thick) at
    // y = 7.5 left of the box; the spines; tails (thin) at y = 5 near x = 12.
    for y in [0.0, 5.0, 10.0, 15.0] {
        assert!(!common::colour_near(&fan, screen(&h, 82.0, y), 1, ink), "route at y {y} hidden");
    }
    // The trunk joins the middle of each spine: y = 7.5.
    assert!(common::colour_near(&fan, screen(&h, 35.0, 7.5), 1, ink), "trunk");
    assert!(common::colour_near(&fan, screen(&h, 22.5, 10.0), 1, ink), "left spine");
    assert!(common::colour_near(&fan, screen(&h, 97.5, 10.0), 1, ink), "right spine");
    let thick = common::thickness(&fan, screen(&h, 35.0, 7.5), 6, ink, paper);
    let thin = common::thickness(&fan, screen(&h, 12.0, 5.0), 6, ink, paper);
    assert!(thin >= 1 && thick > thin, "thick trunk ({thick} px) and thin tail ({thin} px)");
    // "The picked wire is highlighted." W3 (y = 10) must look different from
    // W2 (y = 5) somewhere between x = 20 and x = 50 while the prompt is shown.
    let brightest = |at: Pos2| {
        (-2..=2)
            .map(|dy| pixel(&prompt_img, at + egui::vec2(0.0, dy as f32)))
            .max_by_key(|c| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()))
            .unwrap_or_default()
    };
    let differs = (0..=60).any(|i| {
        let x = 20.0 + f64::from(i) * 0.5;
        brightest(screen(&h, x, 10.0)) != brightest(screen(&h, x, 5.0))
    });
    let small = small_zoom(&mut h);
    assert!(small.is_some(), "009-fan-small-zoom.png");
    assert!(differs, "W3 is not highlighted in 009-core-prompt.png");
}

/// Fixture H1 (no right-hand component) in fan view with a reference end on the right.
#[test]
fn one_sided_fan_reference_screenshot() {
    let out = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap();
    }
    let settings = Tmp::new("one-sided");
    let deltas: Deltas = Arc::default();
    let mut h = harness(&settings, Some(deltas.clone()));
    let (cable, wires) = fixture(&mut h, false);
    let cores: Vec<Value> = (1..=wires.len()).map(|i| json!(i.to_string())).collect();
    h.state_mut().cad.run("cablecore", json!({"cable": cable, "cores": cores})).unwrap();
    reference_end(&mut h, &cable, (125.0, 21.25));
    h.state_mut().cad.run("cableview", json!({"cable": cable, "view": "fan"})).unwrap();
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    let away = screen(&h, 60.0, 45.0);
    pointer_to(&mut h, away);
    h.run_steps(3);
    let Some(img) = out.as_ref().and_then(|d| shot(&h, &deltas, &d.join("009-fan-one-sided.png"))) else {
        eprintln!("ECAD_TESTER_SHOTS not set or no wgpu adapter: screenshot skipped");
        return;
    };
    // Left side fans (spine at x = 22.5); the trunk runs on to the middle of the flag's flat side, half a text height
    // above the reference point; no spine on the right; the routes are hidden at x = 112.
    let ink = common::drawn_colour(&mut h);
    let flag = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let markers = |doc: &ecad_model::Document| {
            ecad_electrical::references::cables::markers_on_page(doc, doc.page_order()[0], &ecad_engine::styles::draw::LOOK)
        };
        let found = p.read(&mut t.cad.session, |p, _| markers(p.ledger.document())).unwrap();
        found.first().map(|m| m.at.y + m.height / 2.0).expect("the reference end")
    };
    assert!(common::colour_near(&img, screen(&h, 22.5, 10.0), 1, ink), "left spine");
    assert!(common::colour_near(&img, screen(&h, 112.0, flag), 1, ink), "trunk to the reference");
    assert!(!common::colour_near(&img, screen(&h, 97.5, 10.0), 1, ink), "no right spine");
    for y in [0.0, 5.0, 10.0, 15.0] {
        assert!(!common::colour_near(&img, screen(&h, 112.0, y), 1, ink), "route at y {y} hidden near the reference end");
    }
}

/// Fixture H in fan view with each end's join moved by `cablefan` (left to the top core, right to the bottom core),
/// with the moved-join screenshot.
#[test]
fn moved_join_reference_screenshot() {
    let out = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap();
    }
    let settings = Tmp::new("moved-join");
    let deltas: Deltas = Arc::default();
    let mut h = harness(&settings, Some(deltas.clone()));
    let (cable, wires) = fixture(&mut h, true);
    let cores: Vec<Value> = (1..=wires.len()).map(|i| json!(i.to_string())).collect();
    h.state_mut().cad.run("cablecore", json!({"cable": cable, "cores": cores})).unwrap();
    h.state_mut().cad.run("cableview", json!({"cable": cable, "view": "fan"})).unwrap();
    let r = h.state_mut().cad.run("cablefan", json!({"cable": cable, "end": "A", "at": [22.5, 100]})).unwrap();
    assert_eq!(r["at"], json!([22.5, 15.0]), "clamped to the top core");
    let r = h.state_mut().cad.run("cablefan", json!({"cable": cable, "end": "B", "at": [97.5, -100]})).unwrap();
    assert_eq!(r["at"], json!([97.5, 0.0]), "clamped to the bottom core");
    // Solid: the places looked at are where the trunk joins, never a gap between two dashes.
    h.state_mut().cad.run("setdefault", json!({"key": "wiring.cable_line", "value": "continuous"})).unwrap();
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    let away = screen(&h, 60.0, 45.0);
    pointer_to(&mut h, away);
    h.run_steps(3);
    let Some(img) = out.as_ref().and_then(|d| shot(&h, &deltas, &d.join("009-fan-moved-join.png"))) else {
        eprintln!("ECAD_TESTER_SHOTS not set or no wgpu adapter: screenshot skipped");
        return;
    };
    // The trunk leaves the left spine at the top core (y = 15) and the right one at the bottom
    // core (y = 0): drawn at both junction rows next to their spines.
    let ink = common::drawn_colour(&mut h);
    assert!(common::colour_near(&img, screen(&h, 26.0, 15.0), 1, ink), "left join at the top");
    assert!(common::colour_near(&img, screen(&h, 94.0, 0.0), 1, ink), "right join at the bottom");
}

/// The app turns lineweights on at the first project it opens, but a user
/// who turned them off with Show/Hide Lineweight keeps that choice when the next project opens.
#[test]
fn lineweight_display_keeps_the_users_choice_across_projects() {
    let settings = Tmp::new("lw-toggle");
    let work = Tmp::new("lw-toggle-work");
    let mut h = harness(&settings, None);
    assert!(h.state().cad.session.settings.lwdisplay, "on after the first project opens");
    // The user turns it off (LWDISPLAY, as Show/Hide Lineweight does).
    h.state_mut().cad.session.settings.lwdisplay = false;
    let path = work.0.join("lw.ecadproj").display().to_string();
    h.state_mut().save_as(&path).unwrap();
    // Closing the project (the Project panel's Close; nothing unsaved, so nothing is asked).
    h.state_mut().close_project();
    h.run_steps(2);
    assert!(!h.state().project_open());
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(2);
    assert!(!h.state().cad.session.settings.lwdisplay, "the user's choice is kept on the next open");
    // And a new project after that keeps it too.
    // Closing the project (the Project panel's Close; nothing unsaved, so nothing is asked).
    h.state_mut().close_project();
    h.state_mut().new_project().unwrap();
    assert!(!h.state().cad.session.settings.lwdisplay, "kept for a new project");
}
