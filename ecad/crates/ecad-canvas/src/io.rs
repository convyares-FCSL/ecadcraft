//! Reading and writing DXF, and the PDF plotter.
//!
//! Excluded: DWG and every other format CADCraft reads.

pub use cadcraft_io::{SaveOptions, Version, plot, png_framed, read, read_dxf, write, write_with};

/// Plotting pages to PDF.
pub mod plotter {
    pub use cadcraft_io::plotter::plot;
}
