//! What the host program supplies: the folder for new projects, the settings folder and the way to write a file there that
//! only this person can read, the sample projects, the licences of what it holds from others, the person's login name, the file manager, the program for a file, the
//! browser, the project files in a folder, and the clock. The app has no disk, OS or time-zone access of its own
//! (layer purpose; `cargo xtask layers` checks it); ecad-desktop installs a [`Host`] at start-up, and until then
//! [`Host::default`] answers with neutral values (the engine's wall clock, UTC times, no file manager, no program for a file, no browser, no settings folder).

use std::path::Path;
use std::sync::OnceLock;

use ecad_model::naming::web::WebAddress;

/// Facts and actions only the program can provide.
#[derive(Debug, Clone)]
pub struct Host {
    /// Where new projects go unless Settings names another folder, as typed (the platform's policy).
    pub default_folder: String,
    /// The home folder that `~` in a typed path stands for; `None` when the platform has none.
    pub home: Option<std::path::PathBuf>,
    /// Where per-user settings are kept (remembered cable views, the agent access preference), or
    /// none: the program finds the folder ([`ecad_engine::cables::views::Settings::for_user`]).
    pub settings: ecad_engine::cables::views::Settings,
    /// The person's login name; the top bar shows its initials.
    pub user: String,
    /// The operating system by its name and the processor, for a report of a problem: `Linux, aarch64`. Empty when not known.
    pub system: String,
    /// Open a folder in the system's file manager.
    pub open_folder: fn(&Path) -> std::io::Result<()>,
    /// Open a file in the program the system has for it.
    pub open_file: fn(&Path) -> std::io::Result<()>,
    /// Open a web address in the person's browser.
    pub open_web: fn(&WebAddress) -> std::io::Result<()>,
    /// Write a small file of ECAD's own, making its folder: both only for this person to read. A reader sees the old file or
    /// the new one.
    pub keep_private: ecad_engine::recents::pictures::Keep,
    /// The folder of the sample projects that came with the program ([`ecad_engine::samples`]), when it has one.
    pub samples: Option<std::path::PathBuf>,
    /// The folder of the libraries installed with the program ([`ecad_engine::libraries::installed_with`]), when it has one.
    pub libraries: Option<std::path::PathBuf>,
    /// Read the list of what the program holds from others, with their licences (`licences.txt`, which a release build writes);
    /// [`NotFound`](std::io::ErrorKind::NotFound) when the program came without one.
    pub licences: fn() -> std::io::Result<String>,
    /// The `.ecadproj` file names in a folder, sorted (none when it cannot be read); the Open dialog
    /// lists them to pick from.
    pub list_projects: fn(&Path) -> Vec<String>,
    /// The wall clock, milliseconds since the epoch.
    pub now_ms: fn() -> u64,
    /// `%H:%M:%S`-style local time of `ms` since the epoch: the format is `HH:MM:SS` when `seconds`
    /// is true, else `HH:MM`.
    pub local_time: fn(ms: u64, seconds: bool) -> String,
}

fn no_file_manager(_: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no file manager is available"))
}

fn no_program(_: &Path) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no program is available"))
}

fn no_browser(_: &WebAddress) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no browser is available"))
}

fn nothing_kept(_: &Path, _: &[u8]) -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "no way to keep a file from others is available"))
}

fn no_licences() -> std::io::Result<String> {
    Err(std::io::ErrorKind::NotFound.into())
}

fn no_listing(_: &Path) -> Vec<String> {
    Vec::new()
}

fn engine_now_ms() -> u64 {
    ecad_engine::now_ms().unwrap_or(0)
}

/// `ms` since the epoch as UTC time: `HH:MM:SS`, or `HH:MM` without `seconds`; empty past
/// chrono's range.
fn utc_time(ms: u64, seconds: bool) -> String {
    let format = if seconds { "%H:%M:%S" } else { "%H:%M" };
    i64::try_from(ms).ok().and_then(chrono::DateTime::from_timestamp_millis).map_or_else(String::new, |t| t.format(format).to_string())
}

impl Default for Host {
    fn default() -> Self {
        Host {
            default_folder: ecad_engine::file::PROJECTS_TYPED.into(),
            home: None,
            settings: ecad_engine::cables::views::Settings::none(),
            user: String::new(),
            system: String::new(),
            open_folder: no_file_manager,
            open_file: no_program,
            open_web: no_browser,
            keep_private: nothing_kept,
            samples: None,
            libraries: None,
            licences: no_licences,
            list_projects: no_listing,
            now_ms: engine_now_ms,
            local_time: utc_time,
        }
    }
}

/// A typed path as a path: a leading `~` is `home` (a folder literally named `~` is never meant).
/// The program supplies `home` ([`Host::home`]); nothing is read from the environment here.
///
/// # Errors
/// The path starts with `~` and `home` is `None` ([`ecad_file::binding::PathError::HomeUnknown`]).
pub(crate) fn resolve(typed: &str, home: Option<&Path>) -> Result<std::path::PathBuf, ecad_file::binding::PathError> {
    let rest = match typed.strip_prefix('~') {
        Some("") => "",
        Some(r) if r.starts_with(['/', '\\']) => r.trim_start_matches(['/', '\\']),
        _ => return Ok(std::path::PathBuf::from(typed)),
    };
    let home = home.ok_or(ecad_file::binding::PathError::HomeUnknown)?;
    Ok(rest.split(['/', '\\']).filter(|c| !c.is_empty()).fold(home.to_path_buf(), |p, c| p.join(c)))
}

static HOST: OnceLock<Host> = OnceLock::new();

/// Install the program's host. The first call wins; later ones are ignored.
pub fn install(host: Host) {
    let _ = HOST.set(host);
}

/// The installed host, or the neutral default.
pub(crate) fn host() -> &'static Host {
    HOST.get_or_init(Host::default)
}
