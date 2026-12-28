//! The folder for new projects as the program's words name it, and the [`BANNER`]. The folder itself is
//! [`ecad_engine::file::projects_folder`]; the app gets it through its host ([`ecad_app::shell::host::Host`]).

/// The folder for new projects in text built at compile time: a string literal, so it can go in `concat!`.
#[macro_export]
macro_rules! default_folder {
    () => {
        "ECADCraft in your Documents folder"
    };
}

/// What the app is, in full.
pub const BANNER: &str = concat!(
    "ECAD. Projects are saved as .ecadproj files. Keep them in a local folder (for example ",
    crate::default_folder!(),
    "); other locations are unverified."
);

/// The folder for new projects, as typed: ECADCraft in the person's Documents.
#[must_use]
pub fn default_folder() -> String {
    ecad_engine::file::projects_folder().map_or_else(|| ecad_engine::file::PROJECTS_TYPED.to_string(), |f| f.display().to_string())
}
