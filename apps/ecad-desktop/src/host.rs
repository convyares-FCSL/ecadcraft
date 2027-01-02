//! What the app gets from the operating system: the folder for new projects, the settings folder, the login name, the file
//! manager, the project files in a folder, the local clock and the page view's file dialog (the app has no disk, OS or
//! time-zone access of its own).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use ecad_app::shell::host::Host;
use ecad_canvas::view::Services;
use ecad_model::naming::web::WebAddress;

/// The host for this platform.
#[must_use]
pub fn host() -> Host {
    Host {
        default_folder: crate::folder::default_folder(),
        home: ecad_engine::home(),
        settings: ecad_engine::cables::views::Settings::for_user(|k| std::env::var_os(k)),
        user: std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default(),
        system: system(),
        open_folder,
        // The system's opener takes a file as it takes a folder.
        open_file: open_folder,
        open_web,
        keep_private,
        samples: std::env::current_exe().ok().and_then(|p| samples_of(&p)),
        libraries: std::env::current_exe().ok().and_then(|p| ecad_engine::libraries::installed_with(&p)),
        licences,
        list_projects,
        now_ms,
        local_time,
    }
}

/// The folder of the sample projects of the program at `program`: beside it, or the checkout's when the program was built there.
#[must_use]
pub fn samples_of(program: &Path) -> Option<std::path::PathBuf> {
    let beside = program.parent()?;
    let checkout = beside.parent().and_then(Path::parent);
    let there = |folder: &Path| Some(folder.join("samples")).filter(|f| f.join(ecad_engine::samples::LIST).is_file());
    there(beside).or_else(|| checkout.and_then(there))
}

/// The list of what the program holds from others, with their licences: the file a release build writes beside it.
fn licences() -> std::io::Result<String> {
    let program = std::env::current_exe()?;
    std::fs::read_to_string(program.with_file_name("licences.txt"))
}

/// Write `bytes` as the file `path` through a temporary file beside it, both for this person only, as its folder is. On
/// Windows the settings folder is the person's own already.
///
/// # Errors
/// The folder or the file cannot be written, or the folder is not this person's.
pub fn keep_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let folder = path.parent().ok_or(std::io::ErrorKind::InvalidInput)?;
    let part = path.with_extension("part");
    let (mut make, mut open) = (std::fs::DirBuilder::new(), std::fs::OpenOptions::new());
    make.recursive(true);
    open.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
        make.mode(0o700).create(folder)?;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
        open.mode(0o600);
    }
    #[cfg(not(unix))]
    make.create(folder)?;
    // One that a session left half written.
    let _ = std::fs::remove_file(&part);
    let written = open.open(&part).and_then(|mut f| f.write_all(bytes)).and_then(|()| std::fs::rename(&part, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// The system's name and the processor: `Linux, aarch64`.
fn system() -> String {
    let name = match std::env::consts::OS {
        "windows" => "Windows",
        "linux" => "Linux",
        "macos" => "macOS",
        other => other,
    };
    format!("{name}, {}", std::env::consts::ARCH)
}

/// Open `folder` in the system's file manager, or a file in its own program (a separate process; nothing waits for it).
///
/// # Errors
/// The file manager could not be started.
pub fn open_folder(folder: &Path) -> std::io::Result<()> {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(folder).spawn().map(|_| ())
}

/// Open `address` in the person's browser (a separate process; nothing waits for it).
///
/// # Errors
/// The browser could not be started.
fn open_web(address: &WebAddress) -> std::io::Result<()> {
    let (program, before): (&str, &[&str]) = if cfg!(target_os = "windows") {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else {
        ("xdg-open", &[])
    };
    std::process::Command::new(program).args(before).arg(address.as_str()).spawn().map(|_| ())
}

/// The `.ecadproj` files in `folder`, by name, sorted; none when the folder cannot be read. At most
/// 500, so a huge folder cannot stall the Open dialog.
fn list_projects(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| Path::new(n).extension().is_some_and(|x| x.eq_ignore_ascii_case(ecad_file::binding::ENDING)))
        .take(500)
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    names
}

fn now_ms() -> u64 {
    u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or(0)
}

/// Local time of `ms` since the epoch: `HH:MM:SS`, or `HH:MM` without `seconds`.
fn local_time(ms: u64, seconds: bool) -> String {
    use chrono::{Local, TimeZone};
    let format = if seconds { "%H:%M:%S" } else { "%H:%M" };
    i64::try_from(ms).ok().and_then(|ms| Local.timestamp_millis_opt(ms).single()).map_or_else(String::new, |t| t.format(format).to_string())
}

/// The canvas asks for a file name when it is told to save; the request is passed on (`requested` is set) and the app
/// runs its own Save As for the ECAD project. The canvas gets no path, so it writes nothing itself.
#[must_use]
pub fn services(requested: Arc<AtomicBool>) -> Services {
    Services {
        pick_save: Some(Box::new(move |name: &str| {
            let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
            if matches!(ext.as_deref(), None | Some("dwg" | "dxf" | "dwt" | ecad_file::binding::ENDING)) {
                requested.store(true, Ordering::Relaxed);
            }
            None
        })),
    }
}

/// Give `app` the exchange folder of the link to a 3D program: the one chosen in its settings, which are loaded by then, else
/// the one in this person's home folder. The app makes it when it is first needed.
pub fn install_exchange_folder(app: &mut ecad_app::shell::app::App) {
    app.use_link_folder();
}

/// Give `app` the system's own file pickers (craft-dialogs' native panels): Open, Save As and every path field
/// then go through them, and paths are typed only if a panel cannot be shown. `wake` runs a frame when a panel
/// answers. The panels are shown at the end of each frame with [`craft_dialogs::service::FilePanels::pump`].
pub fn install_pickers(app: &mut ecad_app::shell::app::App, wake: craft_host::Wake) -> craft_dialogs::service::FilePanels {
    let (files, panels) = craft_dialogs::service::FileService::new(wake);
    app.files.picker = Arc::new(files);
    panels
}
