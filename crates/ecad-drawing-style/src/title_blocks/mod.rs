//! The title block a frame draws, laid out on its sheet with the project's sizes and text styles; and the title block commands
//! ([`commands`]). Which block that is, and the rule by which it is laid out, are `ecad_model`'s (`document::sheet`,
//! `objects::title_block`). What fills a block's fields, and the checks, are `ecad_electrical::title_blocks`.

pub mod commands;

use ecad_electrical::defaults::pages;
use ecad_model::document::sheet::{self, Margins, SheetSpec};
use ecad_model::look::{FrameBlock, FrameText};
use ecad_model::objects::title_block::{BlockText, Fit, Fitted, TitleBlockLayout, TrackSize};
use ecad_model::registry::{Entry, Scope, resolve};
use ecad_model::{Document, StyleRef};

/// What a title block takes from a project when it is laid out: its sizes (the project's, the standard's, the built-in), and its text styles.
#[derive(Debug, Clone, PartialEq)]
pub struct Sizes {
    /// The figure of each size in Settings.
    lengths: Vec<(TrackSize, f64)>,
    pub text: FrameText,
    /// **Revision rows** in Settings.
    pub revision_rows: u8,
}

/// The value in Settings that a column or a row takes its size from.
pub fn entry_of(size: TrackSize) -> Option<&'static Entry> {
    Some(match size {
        TrackSize::TopRow => &pages::TITLE_TOP_ROW,
        TrackSize::MiddleRow => &pages::TITLE_MIDDLE_ROW,
        TrackSize::DrawingColumn => &pages::TITLE_DRAWING_COLUMN,
        TrackSize::ProjectColumn => &pages::TITLE_PROJECT_COLUMN,
        TrackSize::RevBox => &pages::TITLE_REV_BOX,
        TrackSize::Drawn | TrackSize::Rest => return None,
    })
}

impl Sizes {
    /// The sizes of `doc`, with the heights of `text`.
    pub fn of(doc: &Document, text: FrameText) -> Sizes {
        let size = |e: &Entry| resolve(doc, e, Scope::project()).number();
        let lengths = <TrackSize as ecad_model::Word>::ALL.iter().filter_map(|t| Some((*t, size(entry_of(*t)?)))).collect();
        Sizes { lengths, text, revision_rows: size(&pages::TITLE_REVISION_ROWS).round() as u8 }
    }

    /// The figure of `size` in Settings, in millimetres; 0 for one that is not from there.
    pub fn length(&self, size: TrackSize) -> f64 {
        self.lengths.iter().find(|(t, _)| *t == size).map_or(0.0, |(_, mm)| *mm)
    }

    /// `block` laid out in a frame `width` millimetres wide.
    pub fn fitted(&self, block: &TitleBlockLayout, width: f64) -> Fitted {
        let style = |t: BlockText| (self.text.of_block(t).mm, self.text.of_block(t).bold());
        block.fitted(&Fit { width, length: &|t| self.length(t), text: &style, revision_rows: self.revision_rows })
    }
}

/// `block` laid out in a frame `width` millimetres wide, with `doc`'s sizes and the heights of `text`.
pub fn fitted(doc: &Document, block: &TitleBlockLayout, width: f64, text: &FrameText) -> Fitted {
    Sizes::of(doc, *text).fitted(block, width)
}

/// The block of frame style `id` on `spec` with `margins`.
pub(crate) fn block_of(doc: &Document, id: &StyleRef, spec: &SheetSpec, margins: &Margins, text: &FrameText) -> FrameBlock {
    let (block, frame) = sheet::frame_block(doc, id);
    let Fitted { layout, from, narrow, .. } = fitted(doc, block, sheet::frame_width(spec, margins), text);
    let lines = crate::catalogues::frame::draw_of(doc, id);
    FrameBlock {
        at: crate::catalogues::frame::block_at(doc, &frame),
        frame,
        layout: layout.into(),
        stored: if narrow { [].into() } else { from.into() },
        border: lines.border,
        inner: lines.inner,
    }
}
