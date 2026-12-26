// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What the drawing area keeps from one frame to the next.

use egui::{Pos2, Rect};

use super::cursor::SnapCycle;
use super::draw::{GpuHighlight, list_mesh_key};
use super::gpu::{GpuTarget, MeshSlot};
use super::grip_values::GripValues;
use super::list::{HoverPart, ListKey, MarkIndex};
use super::pictures::{Pictures, Seen};
use super::press::Press;
use super::rebuild::{Built, Job};
use super::xf::Xf;
use crate::own::doc::Handle;
use crate::own::geom::{Bounds2, Vec2};
use crate::own::render::DisplayList;
use crate::own::snap::SnapHit;
use crate::own::snap::tracking::Track;

/// The drawing area.
#[derive(Default)]
pub struct CanvasState {
    /// Where it was drawn last.
    pub rect: Option<Rect>,
    /// How the page lies on the screen.
    pub xf: Option<Xf>,
    /// Where the owner's ground is painted: over the page's background and under all that is drawn on it.
    pub ground: Option<egui::layers::ShapeIdx>,
    /// The object under the pointer.
    pub hover: Option<Handle>,
    /// Where the cursor is, on the page: on a snap, a path or the grid. `None`: the pointer is elsewhere.
    pub cursor: Option<Vec2>,
    /// The grips Shift+clicked, then the ones being dragged, the held one first.
    pub hot_grips: Vec<(Handle, usize)>,

    /// The page's picture.
    pub(super) list: Option<DisplayList>,
    pub(super) key: ListKey,
    /// The area `list` was made for; a view leaving it makes a new one.
    pub(super) window: Option<Bounds2>,
    /// A picture for a new view being made in the background; `list` is drawn meanwhile.
    pub(super) job: Option<Job>,
    /// Counts the pictures.
    pub(super) list_gen: u64,
    pub(super) index: MarkIndex,
    pub(super) hover_part: HoverPart,

    /// Set when the graphics card draws the page.
    pub(super) gpu: Option<GpuTarget>,
    pub(super) gpu_device: Option<egui_wgpu::wgpu::Device>,
    /// What the card was last given of the page, and from where its points are measured.
    pub(super) mesh_key: Option<u64>,
    pub(super) mesh_slot: MeshSlot,
    pub(super) mesh_origin: Vec2,
    /// The same of what is dragged.
    pub(super) drag_key: Option<u64>,
    pub(super) drag_slot: MeshSlot,
    pub(super) drag_origin: Vec2,
    pub(super) highlight: GpuHighlight,
    /// The photos and logos on the graphics card, and those among what is dragged.
    pub(super) pictures: Pictures,
    pub(super) drag_pictures: Vec<Seen>,

    /// The words of a text being typed on the page.
    pub words: Option<super::words_box::Words>,
    pub(super) snap: Option<SnapHit>,
    /// Tab was pressed on a snap: show the next one there.
    pub(super) snap_tab: bool,
    pub(super) snap_cycle: Option<SnapCycle>,
    pub(super) track: Option<Track>,
    /// Where the pointer was when `hover` was worked out.
    pub(super) hover_at: Option<Pos2>,
    pub(super) press: Option<Press>,
    pub(super) pan_last: Option<Pos2>,
    /// The last scroll came from a trackpad: scrolling moves the page and pinching zooms. A mouse wheel zooms.
    pub(super) scroll_pans: bool,
    pub(super) grip_values: GripValues,
    /// Grips were being dragged in the last frame.
    pub(super) grip_editing: bool,
    /// Show all of the page as soon as the size of the drawing area is known.
    pub(super) zoom_pending: bool,
    /// The drawing shown in the last pass.
    pub(super) shown: Option<u64>,
    /// A drawing became the active one and has yet to ask for the keyboard.
    pub(super) wants_focus: bool,
}

impl CanvasState {
    /// Whether a picture for the present view is still being made; the last one is shown meanwhile.
    pub fn building(&self) -> bool {
        self.job.is_some()
    }

    /// Puts a finished picture in place.
    pub(super) fn install(&mut self, key: ListKey, window: Option<Bounds2>, built: Built) {
        self.list_gen = self.list_gen.wrapping_add(1);
        if let Some(m) = built.mesh {
            if let Ok(mut slot) = self.mesh_slot.lock() {
                *slot = Some(m.data);
            }
            self.mesh_key = Some(list_mesh_key(&key, self.list_gen, m.origin, m.bg, m.lwdisplay));
            self.mesh_origin = m.origin;
        }
        self.list = Some(built.list);
        self.key = key;
        self.window = window;
    }
}
