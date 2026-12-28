//! Export formats: Print Book (PDF) and DXF, written through the shared Craft libraries, and the
//! `exportdxf` and `print` commands. Exported files share one name for the project ([`output_stem`]) and one
//! default place beside the project file ([`output_folder`]).

pub mod commands;
pub mod dxf;
pub(crate) mod dxf_area;
mod dxf_file;
mod dxf_symbols;
pub mod links;
pub mod pdf;
pub mod print;
pub mod printbook;
pub mod printer;

use std::path::PathBuf;

use crate::project::Project;

/// The folder beside the project file that exports go into by default.
pub const OUTPUT_DIR: &str = "export";
/// The folder inside [`OUTPUT_DIR`] that DXF files go into by default.
pub const DXF_DIR: &str = "DXF";

/// The name exported files start with: the drawing number, else the project file's name, else the
/// project's name, as a release names its files.
#[must_use]
pub fn output_stem(p: &Project) -> String {
    crate::releases::release::stem(p)
}

/// The default folder for exports, `<project folder>/export`; `None` while the project has no file.
#[must_use]
pub fn output_folder(p: &Project) -> Option<PathBuf> {
    let path = p.path.as_deref()?;
    Some(std::path::Path::new(path).parent()?.join(OUTPUT_DIR))
}

/// The default folder for DXF files, `<project folder>/export/DXF`; `None` while the project has no file.
#[must_use]
pub fn dxf_folder(p: &Project) -> Option<PathBuf> {
    output_folder(p).map(|f| f.join(DXF_DIR))
}

/// The default Print Book file, `<project folder>/export/<output name>.pdf`; `None` while the
/// project has no file.
#[must_use]
pub fn pdf_path(p: &Project) -> Option<PathBuf> {
    output_folder(p).map(|f| f.join(format!("{}.pdf", output_stem(p))))
}
