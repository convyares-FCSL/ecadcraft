// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Pictures made in the background.
//!
//! Zooming or moving the page can ask for a new picture of it. That is made on a thread of its own while the present one
//! is drawn, so the window never waits for it. A picture no longer wanted is stopped by dropping its [`Job`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use super::list::ListKey;
use super::wake::Wakes;
use crate::own::doc::Drawing;
use crate::own::doc::color::Rgb;
use crate::own::geom::{Bounds2, Vec2};
use crate::own::render::{DisplayList, Options};

/// What to make.
pub(super) struct Request {
    pub(super) doc: Arc<Drawing>,
    pub(super) opts: Options,
    /// Make the vertex data for the graphics card too.
    pub(super) mesh: Option<MeshRequest>,
}

/// The vertex data to make with a picture.
pub(super) struct MeshRequest {
    pub(super) view_center: Vec2,
    pub(super) view_height: f64,
    pub(super) bg: Rgb,
    pub(super) lwdisplay: bool,
    /// Give it to the card as well, so the frame that shows it has only to change over.
    pub(super) device: Option<egui_wgpu::wgpu::Device>,
}

/// A finished picture.
pub(super) struct Built {
    pub(super) list: DisplayList,
    pub(super) mesh: Option<BuiltMesh>,
}

pub(super) struct BuiltMesh {
    pub(super) data: super::gpu::MeshData,
    pub(super) origin: Vec2,
    pub(super) bg: Rgb,
    pub(super) lwdisplay: bool,
}

/// A picture being made: what it is for, and where it arrives. Dropping it stops the work, which then holds nothing of the
/// window.
pub(super) struct Job {
    pub(super) key: ListKey,
    pub(super) window: Option<Bounds2>,
    rx: Receiver<Built>,
    cancel: Arc<AtomicBool>,
    _wakes: Wakes,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

/// What [`Job::poll`] found.
pub(super) enum Poll {
    Pending,
    Done(Box<Built>),
    /// The thread ended without a picture.
    Lost,
}

impl Job {
    pub(super) fn poll(&self) -> Poll {
        match self.rx.try_recv() {
            Ok(b) => Poll::Done(Box::new(b)),
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => Poll::Lost,
        }
    }

    /// Whether it is for `key` and shows all of `visible`.
    pub(super) fn serves(&self, key: &ListKey, visible: &Bounds2) -> bool {
        self.key == *key && self.window.is_none_or(|w| visible.is_empty() || w.contains_box(visible))
    }
}

/// Does the work on this thread; `None` once it has been stopped.
fn run(req: Request) -> Option<Built> {
    run_until(req, Options::cancelled)
}

/// [`run`], asking `cancelled` whether to stop: once the picture is made (that watches `req.opts` itself), while it
/// becomes vertex data, and before that goes to the graphics card.
fn run_until(req: Request, mut cancelled: impl FnMut(&Options) -> bool) -> Option<Built> {
    let list = crate::own::render::build(&req.doc, &req.opts);
    if cancelled(&req.opts) {
        return None;
    }
    let mesh = match req.mesh {
        None => None,
        Some(m) => {
            let origin = super::gpu::choose_origin(&list.bounds, m.view_center, m.view_height);
            let mut data = super::gpu::build_mesh_until(&list, origin, m.bg, m.lwdisplay, || cancelled(&req.opts))?;
            if cancelled(&req.opts) {
                return None;
            }
            if let Some(device) = &m.device {
                data.upload_now(device);
            }
            Some(BuiltMesh { data, origin, bg: m.bg, lwdisplay: m.lwdisplay })
        }
    };
    Some(Built { list, mesh })
}

/// Starts the work on a thread of its own, which asks `ctx` for a frame when it is done. `None`: no thread could be
/// started.
pub(super) fn spawn(mut req: Request, key: ListKey, window: Option<Bounds2>, ctx: &egui::Context) -> Option<Job> {
    let (tx, rx) = std::sync::mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    req.opts.cancel = Some(cancel.clone());
    let wakes = Wakes::default();
    let wake = wakes.wake(ctx);
    let spawned = std::thread::Builder::new().name("page-picture".into()).spawn(move || {
        // After a panic nothing is sent and the job is seen as lost. Stopped work sends nothing either, but its job
        // is gone.
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(req))) {
            Ok(None) => {}
            Ok(Some(built)) => {
                let _ = tx.send(built);
                wake();
            }
            Err(_) => {
                drop(tx);
                wake();
            }
        }
    });
    match spawned {
        Ok(_) => Some(Job { key, window, rx, cancel, _wakes: wakes }),
        Err(e) => {
            log::warn!("no thread for a page's picture ({e}); making it at once");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page with one line, and what to make of it.
    fn request() -> Request {
        use crate::own::doc::{Common, EntityKind, Line};
        let mut d = Drawing::new_metric();
        let line = Line { a: Vec2::ZERO.to3(0.0), b: Vec2::new(10.0, 5.0).to3(0.0) };
        d.add(Common::default(), EntityKind::Line(line));
        let mesh = MeshRequest { view_center: Vec2::ZERO, view_height: 20.0, bg: Rgb(0, 0, 0), lwdisplay: false, device: None };
        Request { doc: Arc::new(d), opts: Options::default(), mesh: Some(mesh) }
    }

    #[test]
    fn a_picture_made_in_the_background_is_the_one_made_at_once() {
        let req = request();
        let at_once = crate::own::render::build(&req.doc, &req.opts);
        let Some(job) = spawn(req, Default::default(), None, &egui::Context::default()) else { panic!("no thread") };
        let built = loop {
            match job.poll() {
                Poll::Done(b) => break b,
                Poll::Pending => std::thread::sleep(std::time::Duration::from_millis(2)),
                Poll::Lost => panic!("lost"),
            }
        };
        assert_eq!((&built.list.marks, &built.list.verts), (&at_once.marks, &at_once.verts));
        assert!(built.mesh.is_some_and(|m| m.data.line_vertices() >= 2));
    }

    #[test]
    fn work_stopped_at_any_point_makes_nothing() {
        let mut checks = 0;
        let whole = run_until(request(), |_| {
            checks += 1;
            false
        });
        assert!(whole.is_some_and(|b| b.mesh.is_some()));
        for when in 1..=checks {
            let mut asked = 0;
            let stopped = run_until(request(), |_| {
                asked += 1;
                asked == when
            });
            assert!(stopped.is_none(), "stopped at check {when}");
            assert_eq!(asked, when, "and not asked again");
        }
    }

    #[test]
    fn dropping_a_job_cancels_its_build() {
        let (_tx, rx) = std::sync::mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        drop(Job { key: Default::default(), window: None, rx, cancel: cancel.clone(), _wakes: Wakes::default() });
        assert!(cancel.load(Ordering::Relaxed));
    }
}
