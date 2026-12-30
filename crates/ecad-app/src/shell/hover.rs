//! The hover tooltip naming the ECAD object under the pointer, with a picture of the other page for a reference; and
//! following a reference by a double-click.

use crate::shell;
use crate::shell::app::*;
use ecad_engine::pointer::follow::{self, Shows};
use ecad_engine::pointer::hover::HoverLine;
use ecad_text_macros::tr;
use eframe::egui::{self, RichText};

/// The size of the other page's picture.
const PICTURE: egui::Vec2 = egui::vec2(360.0, 240.0);

/// What a refusal here is headed.
const GO_TO_TARGET: &str = "Go to target";
const SHOW: &str = "Show";

impl App {
    /// The reference at screen point `at` on the page shown and the place it shows, if there is one.
    fn reference_shown(&mut self, at: egui::Pos2) -> Option<Shows> {
        let world = self.cad.canvas.xf?.to_world(at);
        let radius = self.cad.session.pixel_size() * self.cad.session.settings.pickbox.max(1.0) * 1.5;
        let uid = self.cad.session.state().ok()?.uid;
        let picked = self.cad.canvas.hover;
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| follow::shows(p, uid, world, radius, picked)).ok().flatten()
    }

    /// The reference double-clicked in this frame on the page shown, with no command running.
    pub(crate) fn double_clicked_reference(&mut self, ctx: &egui::Context) -> Option<Shows> {
        let at = ctx.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary).then(|| i.pointer.interact_pos()).flatten())?;
        if self.cad.session.running.is_some() || !self.over_shown_page(ctx, at) {
            return None;
        }
        self.reference_shown(at)
    }

    /// Go where a reference shows, as **Go to target** does.
    pub(crate) fn follow_reference(&mut self, shows: Shows) {
        use ecad_engine::references::commands::devices::{Refgoto, RefgotoParams};
        self.hover.under = None;
        self.hover.lines = None;
        self.hover.other = None;
        if let Err(why) = self.call::<Refgoto>(RefgotoParams { source: shows.source, target: Some(shows.target) }) {
            self.refuse(crate::text::label(GO_TO_TARGET), why.to_string(), None);
        }
    }

    /// What Show has picked out over the pages, if anything.
    pub(crate) fn shown_now(&mut self) -> Option<ecad_engine::pointer::shown::Shown> {
        let p = self.project.clone()?;
        p.read(&mut self.cad.session, |p, _| p.display.shown.clone()).ok()?
    }

    /// Whether Show ▸ Potential can be pressed: a wire of a potential is picked, or one is lit and is turned off.
    pub(crate) fn can_show_potential(&mut self) -> Result<(), crate::shell::ribbon::Greyed> {
        use ecad_engine::pointer::shown::{NoPotential, What, potential_picked};
        if self.shown_now().is_some_and(|x| x.what() == What::Potential) {
            return Ok(());
        }
        let (uid, selection) = (self.cad.session.state().ok().map(|x| x.uid), self.cad.session.selection());
        let picked = self.project.clone().and_then(|project| {
            let of = |p: &ecad_engine::Project| potential_picked(p, uid.and_then(|u| p.page_of(u)), &selection).map(drop);
            project.read(&mut self.cad.session, |p, _| of(p)).ok()
        });
        picked.unwrap_or(Err(NoPotential::NoWire)).map_err(|why| {
            crate::shell::ribbon::Greyed::from(match why {
                NoPotential::NoWire => tr!("shell.ribbon.pick_a_wire_first"),
                NoPotential::NotSet => tr!("shell.ribbon.wire_has_no_potential"),
            })
        })
    }

    /// Show ▸ Potential, Open ends or Representations: pick it out over the pages and say which pages it is on; the lit
    /// button again turns it off.
    pub(crate) fn show_on_page(&mut self, what: ecad_engine::pointer::shown::What) {
        use ecad_engine::pointer::shown::{Showonpage, ShowonpageParams, What};
        let on = self.shown_now().is_some_and(|x| x.what() == what);
        let what = if on { What::Nothing } else { what };
        match self.call::<Showonpage>(ShowonpageParams { what, potential: None, device: None }) {
            Ok(v) => self.ribbon.said = Some(v.message),
            Err(why) => self.refuse(crate::text::label(SHOW), why.to_string(), None),
        }
    }

    /// The page pictured under the hover description, if one is (tests).
    pub fn hover_page(&self) -> Option<ecad_model::PageId> {
        self.hover.other.as_ref().map(|v| v.page)
    }

    /// The picture of the page a reference shows, when it is another page than the one shown.
    fn other_page(&mut self, at: egui::Pos2) -> Option<crate::pages::preview::Preview> {
        let here = self.panel.active;
        let shows = self.reference_shown(at).filter(|s| Some(s.page) != here)?;
        let mut v = crate::pages::preview::Preview::at_reference(shows.page, shows.at);
        v.patient = true;
        Some(v)
    }

    /// The cable reference end under the pointer (its point within the pick box, or its text),
    /// with its hover lines.
    fn reference_under(&mut self, at: egui::Pos2) -> Option<(ecad_model::RepresentationId, Vec<HoverLine>)> {
        let (rect, xf) = (self.cad.canvas.rect?, self.cad.canvas.xf?);
        if !rect.contains(at) {
            return None;
        }
        let world = xf.to_world(at);
        let radius = self.cad.session.pixel_size() * self.cad.session.settings.pickbox.max(1.0) * 1.5;
        let uid = self.cad.session.state().ok()?.uid;
        let p = self.project.as_ref()?;
        p.read(&mut self.cad.session, |p, _| ecad_engine::pointer::hover::hover_reference(p, uid, world, radius)).ok().flatten()
    }

    /// The terminal within the capture aperture (APERTURE pixels) of screen point `at` on the drawing area, with its
    /// hover description. Only reads.
    fn connection_point_under(&mut self, at: egui::Pos2) -> Option<(ecad_model::ConnectionPointId, Vec<HoverLine>)> {
        let (rect, xf) = (self.cad.canvas.rect?, self.cad.canvas.xf?);
        if !rect.contains(at) {
            return None;
        }
        let world = xf.to_world(at);
        let aperture = self.cad.session.pixel_size() * self.cad.session.settings.aperture.max(1.0);
        let uid = self.cad.session.state().ok()?.uid;
        let p = self.project.as_ref()?;
        p.read(&mut self.cad.session, |p, _| ecad_engine::pointer::hover::hover_connection_point(p, uid, world, aperture)).ok().flatten()
    }

    /// The hover description shown now, if any.
    pub fn hover_lines(&self) -> Option<&[HoverLine]> {
        self.hover.lines.as_deref()
    }

    /// With no command running, the ECAD object the page view highlights under the pointer gets a
    /// tooltip after the hover delay ([`App::hover`]): its name or ID and its connections. It goes when the
    /// pointer leaves the object, a button is pressed or a command starts. On what a drag has just put down it waits until the
    /// pointer has been at rest that long. Only reads.
    pub(crate) fn hover_tooltip(&mut self, ctx: &egui::Context) {
        let (now, pointer, pressed, moves) =
            ctx.input(|i| (i.time, i.pointer.hover_pos(), i.pointer.any_down(), i.pointer.delta() != egui::Vec2::ZERO));
        // Only over the page shown, not over a hosted view laid over the hidden page. A circuit being tried has words of its own.
        let pointer = pointer.filter(|at| !self.is_simulating() && self.over_shown_page(ctx, *at));
        let idle = self.cad.session.running.is_none() && !pressed;
        // A terminal under the pointer wins over the wire ending on it or the symbol around it.
        let connection_point = match pointer.filter(|_| idle) {
            Some(at) => self.connection_point_under(at),
            None => None,
        };
        // Then a cable reference end, which wins over the wire starting on its point.
        let reference = match (pointer.filter(|_| idle), &connection_point) {
            (Some(at), None) => self.reference_under(at),
            _ => None,
        };
        let target = match (connection_point, reference) {
            (Some((t, lines)), _) => Some((Hovered::ConnectionPoint(t), Some(lines))),
            (None, Some((r, lines))) => Some((Hovered::Reference(r), Some(lines))),
            (None, None) => self.cad.canvas.hover.filter(|_| idle).map(|h| (Hovered::Object(h), None)),
        };
        let (Some((h, connection_point_lines)), Some(pointer)) = (target, pointer) else {
            self.hover.under = None;
            self.hover.lines = None;
            self.hover.other = None;
            return;
        };
        let since = match self.hover.under {
            Some((was, since)) if was == h => since,
            _ => {
                self.hover.lines = None;
                self.hover.other = None;
                now
            }
        };
        let world = self.cad.canvas.xf.map(|xf| xf.to_world(pointer));
        // Its lines are pointed at from a little beside them too.
        let reach = self.cad.session.pixel_size() * self.cad.session.settings.aperture.max(1.0);
        let on = |b: &ecad_canvas::geom::Bounds2| world.is_some_and(|at| b.expand(reach).contains(at));
        self.hover.put_down = self.hover.put_down.take().filter(|p| p.on.iter().any(on));
        let since = match &mut self.hover.put_down {
            Some(p) => {
                if moves {
                    p.still = now;
                    self.hover.lines = None;
                    self.hover.other = None;
                }
                since.max(p.still)
            }
            None => since,
        };
        self.hover.under = Some((h, since));
        if now - since < self.hover.delay {
            // A hostile delay (NaN, infinite, huge) never panics: it falls back to a short wait.
            let wait = std::time::Duration::try_from_secs_f64((self.hover.delay - (now - since)).clamp(0.01, 3600.0))
                .unwrap_or(std::time::Duration::from_millis(10));
            ctx.request_repaint_after(wait);
            return;
        }
        if self.hover.lines.is_none() {
            self.hover.other = self.other_page(pointer);
            self.hover.lines = match h {
                Hovered::ConnectionPoint(_) | Hovered::Reference(_) => connection_point_lines,
                Hovered::Object(h) => {
                    let uid = self.cad.session.state().map(|st| st.uid).ok();
                    match (self.project.as_ref(), uid) {
                        (Some(p), Some(uid)) => {
                            p.read(&mut self.cad.session, |p, _| ecad_engine::pointer::hover::hover_lines(p, uid, h)).ok().flatten()
                        }
                        _ => None,
                    }
                }
            };
        }
        if let (Some(v), Some(p)) = (&mut self.hover.other, self.project.clone())
            && !v.update(&p, &mut self.cad.session)
        {
            self.hover.other = None;
        }
        let other = &mut self.hover.other;
        let Some(lines) = &self.hover.lines else { return };
        // The shell's popover style and text colours.
        let t = shell::left::colours();
        egui::Area::new(egui::Id::unique(HOVER_ID))
            .order(egui::Order::Tooltip)
            .fixed_pos(pointer + egui::Vec2::splat(ecad_widgets::tokens::space::XL))
            .constrain(true)
            .interactable(false)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    for (i, line) in lines.iter().enumerate() {
                        let text = RichText::new(&line.text).monospace().small();
                        ui.label(text.color(if i > 0 && line.quiet { t.text_dim } else { t.text }));
                    }
                    if let Some(v) = other {
                        ui.add_space(ecad_widgets::tokens::space::S);
                        ui.label(RichText::new(&v.title).small().color(t.text_dim));
                        let (rect, _) = ui.allocate_exact_size(PICTURE, egui::Sense::hover());
                        v.paint_around(ui, rect);
                    }
                });
            });
    }
}
