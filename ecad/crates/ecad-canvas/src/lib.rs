//! The one doorway to CADCraft: the approved list of the drawing types and functions ECAD uses.
//! No other ECAD crate names a `cadcraft-*` crate.
//!
//! # Semantics
//! Plain re-exports, one name each; nothing here wraps or changes CADCraft. The modules keep
//! CADCraft's own layout, so a name says where it comes from. The list may shrink; a new name is
//! added on purpose, in review (`cargo xtask layers` counts them).
//!
//! - The drawing engine: this module, [`doc`], [`geom`], [`fonts`], [`cmd`], [`ext`] and the rest.
//! - `view`: the page view, behind the `view` feature, so programs without a window
//!   build without one.
//! - [`own`]: ECAD's own canvas, being built to take the place of the list; nothing uses it yet.
//!
//! Excluded: files (DXF and PDF are written and read by `ecad-engine`), anything ECAD-specific, and any CADCraft name ECAD does not use.

#[cfg(feature = "view")]
pub mod view;

pub mod own;

pub use cadcraft_engine::{
    Accept, CommandSpec, DocState, Drag, EngineError, Input, Interactive, Prompt, Result, Session, Settings, Step, View, command_specs, find_command,
};

/// Writing a file whole or not at all.
pub mod atomic_write {
    pub use cadcraft_engine::atomic_write::write_atomic_making_folders;
}

/// CADCraft's own autosave, which an ECAD project keeps away from its file.
pub mod autosave {
    pub use cadcraft_engine::autosave::{Autosaver, Job, parse_file_name, recoverable, savefilepath, savetime, set_savefilepath, set_savetime};
}

/// Registering commands, and the file hooks they call.
pub mod cmd {
    pub use cadcraft_engine::cmd::{Factory, Run, find_command, set_extension_commands};

    /// The hooks that read, write and plot a drawing.
    pub mod file {
        pub use cadcraft_engine::cmd::file::{IoHooks, io, set_io};
    }
}

/// The drawing: its objects and their properties.
pub mod doc {
    pub use cadcraft_engine::doc::{
        Arc, Block, Circle, Common, DashElement, Drawing, Ellipse, Entity, EntityKind, EntityStore, Group, HAlign, HVal, Handle, Insert, Layer, Line,
        Linetype, Lineweight, LwPolyline, MText, Point, Polyline3d, Prim, Solid, Space, Text, TextStyle, Transparency, VAlign, Viewport, Wipeout,
        entity_bounds, extent_bounds, plot_style_table,
    };

    /// Drawing colours.
    pub mod color {
        pub use cadcraft_engine::doc::color::{Color, Rgb, nearest_aci};
    }

    /// The standard line types.
    pub mod library {
        pub use cadcraft_engine::doc::library::standard_linetypes_for;
    }
}

/// The hooks through which an ECAD project owns a drawing.
pub mod ext {
    pub use cadcraft_engine::ext::{Commit, DocumentOwner, Mark, MarkShape, OwnerRef, Provenance, Source, Start, Verdict};
}

/// The folders an agent's files must lie in (`--automation-read-root`, `--automation-write-root`).
pub mod file_access {
    pub use cadcraft_engine::file_access::{AutomationRoots, check_read, check_write, confine};

    /// Which commands reach files.
    pub mod commands {
        pub use cadcraft_engine::file_access::commands::{FILES, NO_FILES, REFUSED};
    }
}

/// Measuring and finding fonts.
pub mod fonts {
    pub use cadcraft_engine::fonts::{BUILTIN_FONT, TextFont, line_width, text_width};

    /// Whether a font's licence lets a file carry it.
    pub mod subset {
        pub use cadcraft_engine::fonts::subset::{Embedding, embedding};
    }

    /// TrueType fonts, installed or embedded.
    pub mod ttf {
        pub use cadcraft_engine::fonts::ttf::{EmbeddedFace, embedder_faces, find, installed, register_faces, shape};
    }
}

/// Points, boxes and transforms.
pub mod geom {
    pub use cadcraft_engine::geom::{Bounds2, Mat3, PolyVertex, Segment, Spline, Vec2, Vec3};
}

/// What dragging a grip does.
pub mod grips {
    pub use cadcraft_engine::grips::GripMode;
}

/// Drawing a page to an image.
pub mod render {
    pub use cadcraft_engine::render::{DisplayList, Kind, Options, PlotText, alpha, build, build_plot};

    /// Line ends, joins and fill patterns of a plot style.
    pub mod pen {
        pub use cadcraft_engine::render::pen::apply;
    }

    /// The software renderer.
    pub mod raster {
        pub use cadcraft_engine::render::raster::{RasterOptions, View, render, render_png};
        pub use cadcraft_engine::render_look::RenderLook;
    }
}

/// Object snaps.
pub mod snap {
    pub use cadcraft_engine::snap::osnap;
}
