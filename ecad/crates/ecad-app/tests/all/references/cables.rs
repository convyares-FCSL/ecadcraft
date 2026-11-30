//! Headless UI by element name: the three Wiring buttons
//! start their first prompts, the two Pages buttons fill the Command field with the current page,
//! and the click-only path of the quick start (Cable Reference, Continue Cable, Go to Reference)
//! works through the buttons.
//!
//! UI checks of cable references across pages, driving the app headless (egui_kittest, elements by label, real
//! pointer events on the canvas) in a 1280×800 window.
//!
//! - fixture R built with the buttons **Cable Reference** and **Continue Cable** and
//!   canvas clicks; the derived texts `2/F1` and `1/F2`, the hover lens, **Go to
//!   Reference** by label and back, the orphan after ERASE and `u`.
//! - Reference screenshots written to `$ECAD_TESTER_SHOTS` when set and a wgpu
//!   adapter exists, with pixel checks on the rendered frames: the reference source,
//!   target, orphan and hover, and the continue preview.
//!
//! Every in-process harness points the project's view settings at a temporary folder.

use crate::canvas::mouse::Deltas;
use crate::common::{self, Opts};
use crate::common::{Tmp, click, pointer_to};
use cadcraft_engine::Input;
use cadcraft_engine::geom::Vec2;
use ecad_app::commands::tools;
use ecad_app::shell::app::App;
use ecad_model::{Document, PageId};
use eframe::egui::{self, Key, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use std::path::PathBuf;
use std::sync::Arc;

fn new_app() -> App {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    crate::pages::project_panel::open_panels(&mut t);
    t
}

fn harness_for(t: App) -> Harness<'static, App> {
    common::harness(Opts::new().app(t))
}

fn app_doc(t: &mut App) -> ecad_model::Document {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

fn app_head(t: &mut App) -> u64 {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
}

fn app_prompt(t: &App) -> String {
    t.cad.session.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn app_click(t: &mut App, x: f64, y: f64) {
    let at = Vec2::new(x, y);
    t.cad.session.cursor = at;
    let _ = t.cad.session.input(Input::Point(at));
}

#[test]
fn the_reference_buttons_sit_in_wiring_and_start_their_prompts() {
    let tab = tools::tab();
    let wiring = tab.groups.iter().find(|g| g.name == "Wiring").expect("Wiring group");
    let ids: Vec<&str> = wiring.tools.iter().map(|t| t.id.as_str()).collect();
    let at = |id: &str| ids.iter().position(|x| *x == id).unwrap_or_else(|| panic!("{id} in {ids:?}"));
    // Combined trial of briefs 009 and 010 (overseer decision): 009's Core Label and Cable Join come
    // first, after Cable View.
    assert_eq!(at("ecad.cablereference"), at("ecad.cablefan") + 1);
    assert_eq!(at("ecad.cablecontinue"), at("ecad.cablereference") + 1);
    assert_eq!(at("ecad.cablegoto"), at("ecad.cablecontinue") + 1);
    assert!(tab.groups.iter().all(|g| g.name != "Pages"), "the Project panel has the page actions");

    let mut h = harness_for(new_app());
    h.get_by_label(tools::TAB).click();
    h.run_steps(3);
    let firsts = [
        ("Cable Reference", "cablereference", "Select a cable to reference:"),
        // No reference waits for its other end: no default is offered.
        ("Continue Cable", "cablecontinue", "Enter cable to continue or [List]:"),
        ("Go to Reference", "cablegoto", "Select a cable reference:"),
    ];
    for (label, id, first) in firsts {
        let before = app_head(h.state_mut());
        h.get_by_label(label).click();
        h.run_steps(3);
        let t = h.state_mut();
        assert_eq!(t.cad.session.running.as_ref().map(|r| r.id.as_str()), Some(id), "{label}");
        assert_eq!(app_prompt(t), first, "{label}");
        assert!(t.command.text.is_empty() && t.command_hint().is_none(), "{label}: the field is cleared");
        assert_eq!(app_head(t), before, "{label}: starting records nothing");
        t.cad.session.cancel();
    }
}

#[test]
fn the_page_menu_renames_in_a_name_box_and_adds_a_page() {
    let mut h = harness_for(new_app());
    h.run_steps(3);
    let before = app_head(h.state_mut());
    // The row's right-click (brief 041: its wheel): Rename asks the new title in a name box,
    // prefilled with the current one (owner, 2026-11-08): OK renames, one transaction.
    h.get_by_label("Page 1: 1").click_secondary();
    h.run_steps(3);
    h.get_by_label("Rename").click();
    h.run_steps(4);
    let t = h.state_mut();
    assert_eq!(t.dialogs.name_box.as_ref().map(|b| b.text.as_str()), Some("1"), "prefilled with the title");
    assert_eq!(app_head(t), before, "nothing ran yet");
    t.dialogs.name_box.as_mut().unwrap().text = "Supply".into();
    h.run_steps(1);
    h.get_by_label("OK").click();
    h.run_steps(3);
    let t = h.state_mut();
    assert!(t.dialogs.name_box.is_none());
    assert_eq!(app_head(t), before + 1);
    assert_eq!(app_doc(t).pages()[&app_doc(t).page_order()[0]].title, "Supply");
    // New page from the same wheel: the name box with the next number; OK adds it.
    h.get_by_label("Page 1: Supply").click_secondary();
    h.run_steps(3);
    {
        // Brief 041: the slot inside the wheel (the Pages tab has a New page button too).
        let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).expect("the row's wheel");
        h.get_all_by_label("New page")
            .find(|n| (n.rect().center() - c).length() <= ecad_widgets::tokens::wheel::OUTER_RADIUS)
            .expect("its slot")
            .click();
    }
    h.run_steps(3);
    assert_eq!(h.state().dialogs.name_box.as_ref().map(|b| b.text.as_str()), Some("2"));
    h.get_by_label("OK").click();
    h.run_steps(3);
    let t = h.state_mut();
    assert_eq!(app_head(t), before + 2);
    assert_eq!(app_doc(t).page_order().len(), 2);
}

/// The quick start's click-only path (design 010 §12): reference, continue on a new page, go back.
#[test]
fn the_click_only_path_continues_a_cable_and_jumps_between_its_ends() {
    let mut h = harness_for(new_app());
    h.get_by_label(tools::TAB).click();
    h.run_steps(3);
    let t = h.state_mut();
    t.cad.session.viewport_px = (1280.0, 800.0);
    for y in [0, 5, 10] {
        assert!(t.submit_command(&format!(r#"wire {{"points":[[0,{y}],[60,{y}]]}}"#)).is_none());
    }
    assert!(t.submit_command(r#"cableslash {"from":[28,-3],"to":[32,18],"tag":"C1"}"#).is_none());
    let _ = t.cad.session.zoom_extents();
    h.get_by_label("Cable Reference").click();
    h.run_steps(3);
    let t = h.state_mut();
    app_click(t, 30.0, 7.5);
    assert_eq!(app_prompt(t), "Specify reference point or [Undo]:");
    app_click(t, 65.0, 5.0);
    assert!(t.cad.session.running.is_none());
    assert!(t.cad.session.log.iter().any(|l| l == "Reference for cable -C01 placed on page 1."));
    assert!(t.submit_command(r#"newpage {"title":"Field"}"#).is_none());
    let _ = t.cad.session.zoom_extents();
    h.get_by_label("Continue Cable").click();
    h.run_steps(3);
    let t = h.state_mut();
    assert_eq!(app_prompt(t), "Enter cable to continue or [List] <-C01>:");
    t.cad.session.input(Input::Enter).unwrap();
    app_click(t, 20.0, 5.0);
    app_click(t, 40.0, 5.0);
    assert!(t.cad.session.running.is_none());
    let said = t.cad.session.log.join("\n");
    assert!(said.contains("Cable -C01 continued on page 2 with 3 wires; this end shows 1/F2 and the end on page 1 now shows 2/F1."), "{said}");
    assert!(said.contains("Connect each wire's free end to its connection point with Connect."));
    // Go to Reference with Field's reference point selected (pickfirst): lands on page 1 with
    // the other end's point selected.
    let field_uid = t.cad.session.state().unwrap().uid;
    let p = t.project().unwrap().clone();
    let point = p
        .read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            let page = p.page_of(field_uid)?;
            let r = ecad_electrical::references::cables::references_on_page(doc, page).into_iter().next()?;
            p.pages.get(&page)?.map.item(r.item?)
        })
        .unwrap()
        .expect("Field's reference point is drawn");
    t.cad.session.set_selection(vec![point]);
    h.get_by_label("Go to Reference").click();
    h.run_steps(3);
    let t = h.state_mut();
    assert!(t.cad.session.running.is_none(), "{:?}", t.cad.session.log.last());
    // One page window (brief 016): the same document now shows the other page.
    let p = t.project().unwrap().clone();
    let shown = p.read(&mut t.cad.session, |p, _| p.active_page()).unwrap();
    assert_eq!(shown, Some(app_doc(t).page_order()[0]), "the other page is current");
    assert_eq!(t.cad.session.selection().len(), 1, "the other end's point is selected");
    assert!(t.cad.session.log.iter().any(|l| l == "Page 1 \"1\", at the other end of cable -C01 (1/F2)."));
}

/// The reference texts the active page draws now (the drawing as it is, not a fresh derivation),
/// and that page.
fn drawn_ref_texts(t: &mut App) -> (Option<ecad_model::PageId>, Vec<String>) {
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, pg| {
        let Some(page) = p.active_page() else { return (None, Vec::new()) };
        let Some(d) = pg.drawing_of(p, page) else { return (Some(page), Vec::new()) };
        let texts = p.pages[&page]
            .map
            .ref_text_handles()
            .filter_map(|hd| d.model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).find(|e| e.handle == hd))
            .filter_map(|e| match &e.kind {
                cadcraft_engine::doc::EntityKind::Text(x) => Some(x.value.clone()),
                _ => None,
            })
            .collect();
        (Some(page), texts)
    })
    .unwrap()
}

/// Owner's two-page trial (brief 014 fix round) with one page window (brief 016): page 2's cable
/// end is erased (page 1's marker becomes `?`), the owner clicks page 1 in the Project panel and
/// types `u`: page 2, where the erase was, comes to the front with its end back (AC8), and page 1
/// shows `2/F1` when it is clicked again. Through undo and redo, the page shown always draws what
/// the document says.
#[test]
fn undo_typed_on_page_1_brings_page_2_back_after_an_erase_there() {
    let mut h = harness_for(new_app());
    h.get_by_label(tools::TAB).click();
    h.run_steps(3);
    let t = h.state_mut();
    t.cad.session.viewport_px = (1280.0, 800.0);
    for y in [0, 5, 10] {
        assert!(t.submit_command(&format!(r#"wire {{"points":[[0,{y}],[60,{y}]]}}"#)).is_none());
    }
    assert!(t.submit_command(r#"cableslash {"from":[28,-3],"to":[32,18],"tag":"C1"}"#).is_none());
    let cable = app_doc(t).cables().keys().next().copied().unwrap();
    assert!(t.submit_command(&format!(r#"cablereference {{"cable":"{}","at":[65,5]}}"#, cable.hex())).is_none());
    assert!(t.submit_command(r#"newpage {"title":"Field"}"#).is_none());
    assert!(t.submit_command(&format!(r#"cablecontinue {{"cable":"{}","at":[20,5],"toward":[40,5]}}"#, cable.hex())).is_none());
    let (page1, page2) = (app_doc(t).page_order()[0], app_doc(t).page_order()[1]);
    h.run_steps(3);
    // Erase page 2's end: every drawn object on page 2 except terminal markers.
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let erase: Vec<String> = p
        .read(&mut t.cad.session, |p, pg| {
            let map = &p.pages[&page2].map;
            pg.drawing_of(p, page2)
                .unwrap()
                .model
                .iter()
                .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
                .map(|e| e.handle)
                .filter(|hd| !matches!(map.get(*hd), Some(ecad_engine::Mapped::Marker(..))))
                .map(|hd| hd.hex())
                .collect()
        })
        .unwrap();
    let before = app_head(t);
    assert!(t.submit_command(&format!(r#"erase {{"handles":{}}}"#, serde_json::to_string(&erase).unwrap())).is_none());
    assert_eq!(app_head(t), before + 1, "{:?}", t.cad.session.log.last());
    h.run_steps(3);
    // Click page 1 in the Project panel.
    h.get_by_label("Page 1: 1").click();
    h.run_steps(3);
    let t = h.state_mut();
    let (shown, texts) = drawn_ref_texts(t);
    assert_eq!(shown, Some(page1), "the row click made page 1 active");
    assert!(texts.iter().any(|x| x == "?"), "{texts:?}");
    // Typed `u`: page 2 comes to the front with its end back.
    assert!(t.submit_command("u").is_none());
    h.run_steps(3);
    let t = h.state_mut();
    assert_eq!(app_head(t), before + 2);
    let (shown, texts) = drawn_ref_texts(t);
    assert_eq!(shown, Some(page2), "the undo brought page 2 to the front");
    assert!(texts.iter().any(|x| x == "1/F2"), "{texts:?}");
    assert!(t.cad.session.log.iter().any(|l| l == "Page 2 \"Field\" brought to the front."));
    h.get_by_label("Page 1: 1").click();
    h.run_steps(3);
    let (_, texts) = drawn_ref_texts(h.state_mut());
    assert!(texts.iter().any(|x| x == "2/F1"), "page 1 shows {texts:?}");
    // Pressing `u` again and again, then redoing: the page shown always draws what the document
    // says, with no frame in which the change count moved and the text did not.
    let derived = |t: &mut App, page: ecad_model::PageId| {
        let d = app_doc(t);
        let mut v: Vec<String> =
            ecad_electrical::references::cables::markers_on_page(&d, page, &ecad_engine::styles::draw::LOOK).into_iter().map(|m| m.text).collect();
        v.sort();
        v
    };
    for cmd in ["u", "u", "u", "u", "redo", "redo", "redo", "redo", "u"] {
        let t = h.state_mut();
        let _ = t.submit_command(cmd);
        let (shown, mut drawn) = drawn_ref_texts(t);
        drawn.sort();
        let shown = shown.expect("a page is shown");
        assert_eq!(drawn, derived(t, shown), "right after {cmd}: {:?}", t.cad.session.log.last());
        h.run_steps(2);
    }
}

/// A new-project harness whose views are remembered in `settings`.
fn harness(settings: &Tmp, deltas: Option<Deltas>) -> Harness<'static, App> {
    common::harness(Opts::new().views_at(settings.0.clone()).deltas(deltas))
}

fn head(h: &mut Harness<'static, App>) -> u64 {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).unwrap()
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

/// A drawn component: a closed rectangle typed, selected, converted (JSON form), three terminals.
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
    for y in [0, 5, 10] {
        t.cad.run("addconnectionpoint", json!({"handle": lines[0], "at": [x, y as f64]})).unwrap();
    }
    h.run_steps(1);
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
    let r = cadcraft_ui_egui::control::save_screenshot(&image, Some(&path.display().to_string()), 0);
    assert_eq!(r["ok"], true, "{r}");
    Some(image)
}

fn pixel(img: &egui::ColorImage, at: Pos2) -> egui::Color32 {
    let (x, y) = (at.x.round() as usize, at.y.round() as usize);
    img.pixels.get(y * img.size[0] + x).copied().unwrap_or_default()
}

fn magenta_near(img: &egui::ColorImage, at: Pos2, r: i32) -> bool {
    (-r..=r).any(|dx| {
        (-r..=r).any(|dy| {
            let c = pixel(img, at + egui::vec2(dx as f32, dy as f32));
            c.r() > 180 && c.b() > 180 && c.g() < 90
        })
    })
}

/// Anything brighter than the background (a drawn line) within `r` px.
fn drawn_near(img: &egui::ColorImage, at: Pos2, r: i32) -> bool {
    (-r..=r).any(|dx| {
        (-r..=r).any(|dy| {
            let c = pixel(img, at + egui::vec2(dx as f32, dy as f32));
            u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b()) > 300
        })
    })
}

fn red_near(img: &egui::ColorImage, at: Pos2, r: i32) -> bool {
    (-r..=r).any(|dx| {
        (-r..=r).any(|dy| {
            let c = pixel(img, at + egui::vec2(dx as f32, dy as f32));
            c.r() > 180 && c.g() < 90 && c.b() < 90
        })
    })
}

fn doc(h: &mut Harness<'static, App>) -> Document {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

fn current_page(h: &mut Harness<'static, App>) -> PageId {
    let t = h.state_mut();
    let uid = t.cad.session.state().unwrap().uid;
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.page_of(uid)).unwrap().expect("an ECAD page is current")
}

fn said(h: &Harness<'static, App>) -> String {
    h.state().cad.session.log.join("\n")
}

/// The derived text the current page's drawing shows for its reference.
fn shown_text(h: &mut Harness<'static, App>) -> String {
    let page = current_page(h);
    let d = doc(h);
    ecad_electrical::references::cables::markers_on_page(&d, page, &ecad_engine::styles::draw::LOOK)
        .first()
        .map(|m| m.text.clone())
        .unwrap_or_default()
}

/// Park the pointer on empty canvas (no hover) and let the frame settle.
fn park(h: &mut Harness<'static, App>) {
    let away = screen(h, 40.0, 40.0);
    pointer_to(h, away);
    h.run_steps(3);
}

/// Zoom to the fixture's page with room around it (a helper line, `zoom e`, `u`), selection cleared.
fn zoom_e(h: &mut Harness<'static, App>) {
    let page = current_page(h);
    let d = doc(h);
    let field = d.page_order().get(1) == Some(&page);
    let window = if field { r#"line {"points":[[5,-15],[115,25]]}"# } else { r#"line {"points":[[-15,-15],[85,25]]}"# };
    ok(h, window);
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    ok(h, "u");
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(3);
}

/// The drawn handle of `page`'s reference point.
fn reference_point(h: &mut Harness<'static, App>, page: PageId) -> cadcraft_engine::doc::Handle {
    let d = doc(h);
    let r = ecad_electrical::references::cables::references_on_page(&d, page).into_iter().next().expect("a reference");
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(r.item.unwrap())).unwrap().expect("point drawn")
}

/// Tag every untagged component on `page` (`name`) and every untagged wire there by its first y.
fn tag_page(h: &mut Harness<'static, App>, page: PageId, name: &str) {
    let d = doc(h);
    let comps: Vec<_> = d.devices().iter().filter(|(_, c)| !c.properties.contains_key("tag")).map(|(k, _)| *k).collect();
    for c in comps {
        let on_page = d.representations_of(ecad_model::Subject::Device(c)).any(|(_, r)| r.page == page);
        if on_page {
            ok(h, &format!(r#"setprop {{"device":"{}","key":"tag","value":"{name}"}}"#, c.hex()));
        }
    }
    let wires: Vec<_> = d.wires().iter().filter(|(_, c)| c.number.is_none()).map(|(k, _)| *k).collect();
    for w in wires {
        if let Some((a, _)) = ecad_model::connectivity::derive::route_on_page(&d, w, page).and_then(|(_, p)| p.path_ends()) {
            ok(h, &format!(r#"wirenumber {{"wire":"{}","value":"W{}"}}"#, w.hex(), a.y));
        }
    }
}

/// Design §11 fixture R built by clicks, the reference screenshots, AC2, AC3 and AC5 in the UI.
#[test]
fn fixture_r_by_label_and_canvas_clicks_with_reference_screenshots() {
    let out = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from);
    if let Some(dir) = &out {
        std::fs::create_dir_all(dir).unwrap();
    }
    let take = |h: &Harness<'static, App>, deltas: &Deltas, name: &str| out.as_ref().and_then(|dir| shot(h, deltas, &dir.join(name)));
    let settings = Tmp::new("r");
    let deltas: Deltas = Arc::default();
    let mut h = harness(&settings, Some(deltas.clone()));
    let supply = current_page(&mut h);
    ok(&mut h, &format!(r#"renamepage {{"page":"{}","title":"Supply"}}"#, supply.hex()));
    component(&mut h, "line -10,-5 0,-5 0,15 -10,15 c", 0.0);
    for line in [
        r#"wire {"points":[[0,0],[60,0]]}"#,
        r#"wire {"points":[[0,5],[60,5]]}"#,
        r#"wire {"points":[[0,10],[60,10]]}"#,
        r#"cableslash {"from":[28,-3],"to":[32,18],"tag":"C1"}"#,
    ] {
        ok(&mut h, line);
    }
    tag_page(&mut h, supply, "K1");
    h.get_by_label(tools::TAB).click();
    h.run_steps(3);
    zoom_e(&mut h);
    // Cable Reference: click the slash, then just right of the wire ends.
    let before = head(&mut h);
    h.get_by_label("Cable Reference").click();
    h.run_steps(3);
    assert_eq!(prompt(&h), "Select a cable to reference:");
    let slash = screen(&h, 30.0, 7.5);
    click(&mut h, slash);
    assert!(prompt(&h).starts_with("Specify reference point"), "{} at {slash:?}: {}", prompt(&h), said(&h));
    let at = screen(&h, 65.0, 5.0);
    click(&mut h, at);
    assert!(h.state().cad.session.running.is_none(), "the command ends: {}", said(&h));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(said(&h).contains("Reference for cable -C01 placed on page 1."), "{}", said(&h));
    assert_eq!(shown_text(&mut h), "?", "an orphan until continued");
    // Field: K2 with three terminals, then Continue Cable: Enter, two clicks.
    ok(&mut h, r#"newpage {"title":"Field"}"#);
    let field = current_page(&mut h);
    assert_ne!(field, supply);
    component(&mut h, "line 100,-5 110,-5 110,15 100,15 c", 100.0);
    tag_page(&mut h, field, "K2");
    // Zoom so that both the continuation (x 15..40) and K2 (x 100..110) are on screen.
    zoom_e(&mut h);
    let before = head(&mut h);
    h.get_by_label("Continue Cable").click();
    h.run_steps(3);
    assert_eq!(prompt(&h), "Enter cable to continue or [List] <-C01>:");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(prompt(&h), "Specify reference point:", "{}", said(&h));
    let p = screen(&h, 20.0, 5.0);
    click(&mut h, p);
    assert!(prompt(&h).starts_with("Specify direction and length of the wires"), "{}", prompt(&h));
    let toward = screen(&h, 40.0, 5.0);
    pointer_to(&mut h, toward);
    h.run_steps(3);
    let preview = take(&h, &deltas, "010-continue-preview.png");
    let preview_stubs = [0.0, 5.0, 10.0].map(|y| screen(&h, 30.0, y));
    assert_eq!(head(&mut h), before, "the preview records nothing");
    click(&mut h, toward);
    assert!(h.state().cad.session.running.is_none(), "{}", said(&h));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(said(&h).contains("Cable -C01 continued on page 2 with 3 wires"), "{}", said(&h));
    // Connect each stub's free end to K2 (JSON form; Connect's clicks are brief 008's). The stubs
    // are lines on Field from the cores' named points to a free end (design 072 §4.4, F4): no
    // wire until they land on K2.
    let d = doc(&mut h);
    // K2's points (the reference's named points are shown on Field too).
    let k2: Vec<_> = ecad_model::connectivity::derive::connection_point_positions(&d, field)
        .into_iter()
        .filter(|(t, _, _)| d.connection_points().contains_key(t))
        .map(|(t, _, p)| (t, p))
        .collect();
    let stubs: Vec<_> = d
        .routes()
        .iter()
        .filter(|(_, r)| r.page == field && r.ends[1] == ecad_model::RouteEnd::Free)
        .filter_map(|(id, r)| Some((*id, *r.points.last()?)))
        .collect();
    assert_eq!(stubs.len(), 3, "a stub per core");
    for (route, end) in &stubs {
        let t = k2.iter().find(|(_, p)| (p.y - end.y).abs() < 1e-9).unwrap().0;
        ok(&mut h, &format!(r#"connect {{"route":"{}","end":"B","connection_point":"{}"}}"#, route.hex(), t.hex()));
    }
    let d = doc(&mut h);
    let cable = *d.cables().keys().next().unwrap();
    assert_eq!(d.cables()[&cable].cores.iter().filter_map(|m| m.wire()).count(), 3, "a wire per core, K1 to K2");
    zoom_e(&mut h);
    assert_eq!(shown_text(&mut h), "1/F2");
    park(&mut h);
    let target = take(&h, &deltas, "010-ref-target.png");
    let target_ring = screen(&h, 20.0, 5.0);
    let target_text = screen(&h, 13.0, 5.0);
    // Soft checks, asserted at the end so the screenshots are still written.
    let mut soft: Vec<String> = Vec::new();
    // Go to Reference by label, click Field's reference point: Supply, its point selected.
    h.get_by_label("Go to Reference").click();
    h.run_steps(3);
    assert_eq!(prompt(&h), "Select a cable reference:");
    let p = screen(&h, 20.0, 5.0);
    click(&mut h, p);
    if current_page(&mut h) != supply {
        soft.push(format!("click on Field's reference point did not jump: {:?}", h.state().cad.session.log.last()));
        // Go on by the text, left of the point.
        let p = screen(&h, 13.0, 5.0);
        click(&mut h, p);
    }
    h.run_steps(3);
    assert_eq!(current_page(&mut h), supply, "Supply is current: {}", said(&h));
    let sp = reference_point(&mut h, supply);
    assert_eq!(h.state().cad.session.selection(), vec![sp], "the other end's point is selected");
    assert!(said(&h).contains(r#"Page 1 "Supply", at the other end of cable -C01 (1/F2)."#), "{}", said(&h));
    assert_eq!(shown_text(&mut h), "2/F1");
    zoom_e(&mut h);
    park(&mut h);
    let source = take(&h, &deltas, "010-ref-source.png");
    let source_ring = screen(&h, 65.0, 5.0);
    let source_text = screen(&h, 72.0, 5.0);
    // Hover the reference: the lens names Field and K2.
    let r = screen(&h, 65.0, 5.0);
    pointer_to(&mut h, r);
    h.run_steps(6);
    let lines = h.state().hover_lines().map(|l| l.iter().map(|x| x.text.clone()).collect::<Vec<String>>()).unwrap_or_default();
    assert!(lines.first().is_some_and(|l| l == "Cable reference  2/F1"), "hover: {lines:?}");
    assert!(lines.iter().any(|l| l == r#"Other end: page 2 "Field", column 1, row F, 3 wires"#), "hover: {lines:?}");
    assert_eq!(lines.iter().filter(|l| l.contains(" -> -K02:")).count(), 3, "hover: {lines:?}");
    let hover = take(&h, &deltas, "010-ref-hover.png");
    // Go back by pickfirst: Supply's point selected, the button jumps at once.
    park(&mut h);
    h.state_mut().cad.session.set_selection(vec![sp]);
    h.run_steps(2);
    let before = head(&mut h);
    h.get_by_label("Go to Reference").click();
    h.run_steps(3);
    assert_eq!(current_page(&mut h), field, "jumped straight to Field: {}", said(&h));
    assert_eq!(head(&mut h), before, "navigation records nothing");
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);
    // Hover on Field's reference point (where the middle stub starts): the reference lens.
    let fpoint = screen(&h, 20.0, 5.0); // the view was centred on it by the jump;
    pointer_to(&mut h, fpoint);
    h.run_steps(6);
    let lines = h.state().hover_lines().map(|l| l.iter().map(|x| x.text.clone()).collect::<Vec<String>>()).unwrap_or_default();
    if !lines.first().is_some_and(|l| l.starts_with("Cable reference")) {
        soft.push(format!("hover on Field's reference point shows {lines:?}, not the reference lens"));
    }
    park(&mut h);
    // AC2 in the UI: Move Page puts Field first, one change recorded; page numbers are stored
    // (brief 019), so the text stays.
    ok(&mut h, &format!(r#"movepage {{"page":"{}","index":1}}"#, field.hex()));
    assert_eq!(head(&mut h), before + 1);
    assert_eq!(shown_text(&mut h), "1/F2");
    ok(&mut h, "u");
    assert_eq!(shown_text(&mut h), "1/F2");
    // AC3 in the UI: erase Field's reference point; Supply turns red; `u` restores.
    let fp = reference_point(&mut h, field);
    ok(&mut h, &format!(r#"erase {{"handles":["{}"]}}"#, fp.hex()));
    assert!(said(&h).contains("Cable -C01's reference on page 1 now has no other end."), "{}", said(&h));
    ok(&mut h, &format!(r#"openpage {{"page":"{}"}}"#, supply.hex()));
    assert_eq!(current_page(&mut h), supply);
    assert_eq!(shown_text(&mut h), "?");
    zoom_e(&mut h);
    park(&mut h);
    let orphan = take(&h, &deltas, "010-ref-orphan.png");
    let orphan_ring = screen(&h, 65.0, 5.0);
    // On the `?`, half a text height up: in brief 009's marker the text starts at the point and
    // `?` ends near x = 70, so (71, 5) sampled just past it, and only the `?` dot reaches the
    // baseline.
    let orphan_text = screen(&h, 68.0, 6.25);
    ok(&mut h, "u");
    // Brief 016 (AC8): the undo brings Field, where the erase was, to the front.
    assert_eq!(current_page(&mut h), field, "the undo shows the page it changed");
    assert_eq!(shown_text(&mut h), "1/F2");
    ok(&mut h, &format!(r#"openpage {{"page":"{}"}}"#, supply.hex()));
    assert_eq!(shown_text(&mut h), "2/F1", "undo restores the link");
    // Pixel checks when frames were rendered.
    let (Some(source), Some(target), Some(orphan), Some(_), Some(preview)) = (source, target, orphan, hover, preview) else {
        eprintln!("ECAD_TESTER_SHOTS not set or no wgpu adapter: screenshots skipped");
        assert!(soft.is_empty(), "{soft:#?}");
        return;
    };
    for at in preview_stubs {
        assert!(drawn_near(&preview, at, 2), "a previewed stub at {at:?} in 010-continue-preview.png");
    }
    assert!(magenta_near(&source, source_ring, 8), "magenta ring at Supply's reference");
    assert!(magenta_near(&source, source_text, 6), "magenta 2/F1 right of Supply's reference");
    assert!(magenta_near(&target, target_ring, 8), "magenta ring at Field's reference");
    assert!(magenta_near(&target, target_text, 6), "magenta 1/F2 left of Field's reference");
    assert!(red_near(&orphan, orphan_ring, 8), "red ring on the orphan");
    assert!(red_near(&orphan, orphan_text, 6), "red ? on the orphan");
    assert!(!magenta_near(&orphan, orphan_ring, 3), "no magenta ring on the orphan");
    assert!(soft.is_empty(), "{soft:#?}");
}
