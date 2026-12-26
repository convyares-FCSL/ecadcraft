//! Whether ECAD reads a panel drawing file: `cargo run -p ecad-electrical --example check_panel_drawing -- <file> [<part 2> …]`.
//! The parts of one file are put one after the other. Prints what was read in one line, or the reason it is refused and ends with
//! an error.

use std::process::ExitCode;

use ecad_electrical::panel::drawing_file;

fn main() -> ExitCode {
    let mut whole = Vec::new();
    for path in std::env::args_os().skip(1) {
        match std::fs::read(&path) {
            Ok(part) => whole.extend(part),
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                return ExitCode::FAILURE;
            }
        }
    }
    match drawing_file::read(&whole) {
        Ok(f) => {
            let standing = f.devices.values().filter(|d| d.stands.is_some()).count();
            let bare = f.devices.values().filter(|d| d.stands.is_some_and(|s| s.shape.is_none())).count();
            println!(
                "{} devices of which {standing} stand in 3D, {bare} without a size, {} runs, {} cut-outs, {} left out, {} views",
                f.devices.len(),
                f.runs.len(),
                f.cut_outs.len(),
                f.left_out.len(),
                f.views.len()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
