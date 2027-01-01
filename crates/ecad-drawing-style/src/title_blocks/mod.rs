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

/// `block` laid out in a frame `width` millimetres wide, with `doc`'s sizes (its project's, its standard's, the built-in) and the heights of
/// `text`.
pub fn fitted(doc: &Document, block: &TitleBlockLayout, width: f64, text: &FrameText) -> Fitted {
    let size = |e: &Entry| resolve(doc, e, Scope::project()).number();
    let length = |t: TrackSize| match t {
        TrackSize::TopRow => size(&pages::TITLE_TOP_ROW),
        TrackSize::MiddleRow => size(&pages::TITLE_MIDDLE_ROW),
        TrackSize::PageColumn => size(&pages::TITLE_PAGE_COLUMN),
        TrackSize::DrawingColumn => size(&pages::TITLE_DRAWING_COLUMN),
        TrackSize::ProjectColumn => size(&pages::TITLE_PROJECT_COLUMN),
        TrackSize::RevBox => size(&pages::TITLE_REV_BOX),
        TrackSize::Drawn | TrackSize::Rest => 0.0,
    };
    let style = |t: BlockText| (text.of_block(t).mm, text.of_block(t).bold());
    block.fitted(&Fit { width, length: &length, text: &style, revision_rows: size(&pages::TITLE_REVISION_ROWS).round() as u8 })
}

/// The block of frame style `id` on `spec` with `margins`.
pub(crate) fn block_of(doc: &Document, id: &StyleRef, spec: &SheetSpec, margins: &Margins, text: &FrameText) -> FrameBlock {
    let (block, frame) = sheet::frame_block(doc, id);
    let Fitted { layout, from, narrow } = fitted(doc, block, sheet::frame_width(spec, margins), text);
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
