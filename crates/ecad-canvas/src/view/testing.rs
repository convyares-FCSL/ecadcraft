// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! A page in a window without a screen, for the tests of the page view.

use std::sync::Arc;

use craft_ui::fonts::{I18nScripts, SystemFonts, UiFonts};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Rect, vec2};

use super::xf::Xf;
use super::{CadApp, Services};
use crate::own::doc::EntityKind;
use crate::own::geom::Vec2;
use crate::own::session::{Session, View};

pub(super) struct Page {
    pub(super) app: CadApp,
    ctx: egui::Context,
    time: f64,
    /// Where the pointer is.
    pub(super) pointer: Pos2,
}

impl Page {
    /// An empty drawing, 400 high in the window.
    pub(super) fn new() -> Page {
        let ctx = egui::Context::default();
        let shell = craft_host::target::ShellInfo::default();
        let spec = craft_ui::InstallSpec::new(shell, Arc::new(craft_window::system::NoWindows));
        let fonts = UiFonts::new(&I18nScripts).system_fonts(SystemFonts::Off);
        craft_ui::shell::embed::install(&ctx, spec, &fonts).map(drop).expect("the interface library installs");
        let mut page = Page { app: CadApp::new(Session::new(), Services::default()), ctx, time: 0.0, pointer: Pos2::ZERO };
        page.wait(0.1);
        page.app.session.state_mut().unwrap().set_view(View { center: Vec2::ZERO, height: 400.0 });
        // Points are where the tests put them.
        page.app.session.settings.osmode = 0;
        page.wait(0.1);
        page
    }

    pub(super) fn xf(&self) -> Xf {
        self.app.canvas.xf.expect("a frame was drawn")
    }

    /// Draws a frame with these events.
    pub(super) fn events(&mut self, events: Vec<Event>) {
        self.time += 0.02;
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..egui::RawInput::default()
        };
        self.app.before_input(&self.ctx);
        let app = &mut self.app;
        app.logic(&self.ctx);
        let mut out = self.ctx.run_ui(input, |ui| app.ui_embedded(ui));
        out.textures_delta.clear();
    }

    /// Draws a frame `seconds` later.
    pub(super) fn wait(&mut self, seconds: f64) {
        self.time += seconds;
        self.events(Vec::new());
    }

    pub(super) fn move_to(&mut self, at: Pos2) {
        self.pointer = at;
        self.events(vec![Event::PointerMoved(at)]);
    }

    /// Moves the pointer to `at` on the page.
    pub(super) fn point_at(&mut self, at: Vec2) {
        self.move_to(self.xf().to_screen(at));
    }

    pub(super) fn button(&mut self, button: PointerButton, pressed: bool) {
        self.events(vec![Event::PointerButton { pos: self.pointer, button, pressed, modifiers: Modifiers::NONE }]);
    }

    pub(super) fn click_button(&mut self, button: PointerButton, at: Vec2) {
        // Not a double-click with the one before.
        self.wait(1.0);
        self.point_at(at);
        self.button(button, true);
        self.button(button, false);
    }

    /// Clicks at `at` on the page.
    pub(super) fn click(&mut self, at: Vec2) {
        self.click_button(PointerButton::Primary, at);
    }

    /// Clicks at `at` in the window.
    pub(super) fn click_at(&mut self, at: Pos2) {
        self.move_to(at);
        self.button(PointerButton::Primary, true);
        self.button(PointerButton::Primary, false);
    }

    /// Presses keys one after the other: a key's name, or the one character it types.
    pub(super) fn keys(&mut self, keys: &[&str]) {
        for k in keys {
            let event = match Key::from_name(k).filter(|_| k.len() > 1) {
                Some(key) => Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE },
                None => Event::Text((*k).to_string()),
            };
            self.events(vec![event]);
        }
        // One more, for what the last key changed.
        self.wait(0.0);
    }
}

/// The end of the drawing's first line.
pub(super) fn line_end(app: &CadApp) -> Vec2 {
    let doc = app.session.doc().unwrap();
    doc.model.iter().find_map(|e| if let EntityKind::Line(l) = &e.kind { Some(l.b.xy()) } else { None }).expect("a line")
}
