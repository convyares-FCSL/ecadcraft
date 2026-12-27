// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The page's picture for the present view, made again when the page or the view asks for it, and the marks of single
//! objects in it.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use super::CadApp;
use super::rebuild::{self, MeshRequest, Poll, Request};
use super::theme::Colours;
use super::xf::Xf;
use crate::own::doc::color::Rgb;
use crate::own::doc::{Drawing, Entity, Handle};
use crate::own::geom::{Bounds2, Vec2};
use crate::own::render::{DisplayList, Options, build, build_entities};
use crate::own::session::Session;

/// What a picture was made from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct ListKey {
    uid: u64,
    revision: u64,
    /// The address of the drawing: one put in its place has the same number and revision.
    doc: usize,
    /// The power of two its zoom lies in.
    band: i32,
    lineweights: bool,
    transparency: bool,
}

impl ListKey {
    /// Whether they show the same, though perhaps from nearer or farther.
    fn same_content(&self, o: &ListKey) -> bool {
        ListKey { band: 0, ..*self } == ListKey { band: 0, ..*o }
    }
}

/// The marks of a picture by object, sorted when they are first asked for.
#[derive(Default)]
pub(super) struct MarkIndex {
    list_gen: Option<u64>,
    by_handle: Vec<(Handle, usize)>,
}

impl MarkIndex {
    /// The marks of picture `list_gen` drawn for `handles`, in draw order.
    pub(super) fn marks(&mut self, list_gen: u64, list: &DisplayList, handles: &[Handle]) -> Vec<usize> {
        if handles.is_empty() {
            return Vec::new();
        }
        if self.list_gen != Some(list_gen) {
            self.by_handle = list.marks.iter().enumerate().map(|(i, p)| (p.handle, i)).collect();
            self.by_handle.sort_unstable();
            self.list_gen = Some(list_gen);
        }
        let mut out = Vec::new();
        for h in handles {
            let from = self.by_handle.partition_point(|(k, _)| k < h);
            out.extend(self.by_handle.get(from..).unwrap_or(&[]).iter().take_while(|(k, _)| k == h).map(|(_, i)| *i));
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// How shapes that are only shown are drawn at `scale` screen points per drawing unit.
pub(super) fn preview_options(scale: f64) -> Options {
    Options { tolerance: Options::CURVE / scale, min_dash: 2.0 / scale, ..Default::default() }
}

/// The picture of shapes that are only shown: what a command is about to draw.
pub(super) fn preview<'a>(doc: &Drawing, shapes: impl IntoIterator<Item = &'a Entity>, scale: f64) -> DisplayList {
    build_entities(doc, shapes, &preview_options(scale))
}

/// Makes the page's picture again where that is needed. When only the view asks for it, that happens in the background
/// while the present picture is drawn; a changed page is drawn at once.
pub(super) fn ensure_list(app: &mut CadApp, xf: &Xf, ctx: &egui::Context) {
    let Ok(st) = app.session.state() else { return };
    let (lineweights, transparency) = (app.session.settings.lwdisplay, app.session.settings.transparency_display);
    let band = (1.0 / xf.scale).max(1e-300).log2().floor() as i32;
    let key = ListKey { uid: st.uid, revision: st.revision, doc: Arc::as_ptr(&st.doc) as usize, band, lineweights, transparency };
    let c = &mut app.canvas;
    // A finished one is used unless the page changed since it was begun.
    if let Some(job) = &c.job {
        match job.poll() {
            Poll::Pending => {}
            Poll::Done(built) => {
                let (job_key, window) = (job.key, job.window);
                c.job = None;
                if c.list.is_some() && job_key.same_content(&key) {
                    c.install(job_key, window, *built);
                }
            }
            Poll::Lost => {
                log::warn!("a page's picture made in the background failed; making it at once");
                c.job = None;
                c.list = None;
            }
        }
    }
    let visible = xf.world_bounds();
    let inside = c.window.is_none_or(|w| visible.is_empty() || w.contains_box(&visible));
    if c.list.is_some() && c.key == key && inside {
        return;
    }
    let view_only = c.list.is_some() && c.key.same_content(&key);
    if view_only && c.job.as_ref().is_some_and(|j| j.serves(&key, &visible)) {
        return;
    }
    // One for another view, or for a page that has changed since, is no longer wanted: dropping it stops it.
    c.job = None;
    let opts = Options {
        // Good enough for the nearest zoom of the band.
        tolerance: 2f64.powi(band) * Options::CURVE,
        min_dash: 2f64.powi(band) * 2.0,
        lineweights,
        transparency,
        view: build_window(&visible),
        on_screen: true,
        ..Default::default()
    };
    if view_only {
        let bg = Colours::get().sheet;
        let mesh = c.gpu.is_some().then(|| MeshRequest {
            view_center: xf.center,
            view_height: f64::from(xf.rect.height()) / xf.scale.max(1e-300),
            bg: Rgb(bg.r(), bg.g(), bg.b()),
            lwdisplay: lineweights,
            device: c.gpu_device.clone(),
        });
        let window = opts.view;
        if let Some(job) = rebuild::spawn(Request { doc: st.doc.clone(), opts: opts.clone(), mesh }, key, window, ctx) {
            c.job = Some(job);
            return;
        }
    }
    c.list = Some(build(&st.doc, &opts));
    c.key = key;
    c.window = opts.view;
    c.list_gen = c.list_gen.wrapping_add(1);
}

/// The area a picture is made for: the view and half its larger side all round, so moving the page that far needs no new
/// one. `None`: all of the page, for a view that is no use.
fn build_window(v: &Bounds2) -> Option<Bounds2> {
    let side = v.width().max(v.height());
    (!v.is_empty() && side.is_finite()).then(|| v.expand(side * 0.5))
}

/// What a click would change, when that is not the whole object under the pointer: the piece a trim removes, the stretch
/// an extend adds.
#[derive(Default)]
pub(super) struct HoverPart {
    key: Option<u64>,
    pub(super) list: Option<DisplayList>,
}

impl HoverPart {
    pub(super) fn update(&mut self, session: &Session, hover: Option<Handle>, cursor: Option<Vec2>, scale: f64) {
        let (Some(c), Ok(st)) = (cursor, session.state()) else {
            *self = HoverPart::default();
            return;
        };
        let mut h = DefaultHasher::new();
        (hover, c.x.to_bits(), c.y.to_bits(), scale.to_bits()).hash(&mut h);
        (st.uid, st.revision, Arc::as_ptr(&st.doc) as usize).hash(&mut h);
        // Every answer counts, also one that leaves the same prompt: a fence point taken back.
        (session.commands_started, session.inputs, session.shift_down, session.ctrl_down, session.prompt_text()).hash(&mut h);
        let key = h.finish();
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let parts = session.highlight_all(c).or_else(|| hover.and_then(|h| session.highlight(h, c)));
        self.list = parts.map(|parts| preview(&st.doc, &parts, scale));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own::render::{Kind, Mark};

    #[test]
    fn the_index_finds_every_mark_of_an_object_and_follows_a_new_picture() {
        let picture = |handles: &[u64]| {
            let mark = |h: &u64| Mark {
                handle: Handle(*h),
                color: Rgb(0, 0, 0),
                ground: crate::own::doc::color::Ground::Same,
                lw: 0.0,
                transparency: 0,
                kind: Kind::Point,
                start: 0,
                len: 0,
                layer: None,
            };
            DisplayList { marks: handles.iter().map(mark).collect(), ..Default::default() }
        };
        let mut index = MarkIndex::default();
        assert_eq!(index.marks(1, &picture(&[5, 3, 5, 9]), &[Handle(9), Handle(5), Handle(4)]), [0, 2, 3]);
        assert_eq!(index.marks(2, &picture(&[3, 5]), &[Handle(5)]), [1]);
    }
}
