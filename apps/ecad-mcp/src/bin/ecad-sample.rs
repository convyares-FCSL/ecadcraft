//! `ecad-sample <commands.jsonl> [<path.ecadproj>] [--force]`: write a sample project (`cargo xtask sample <name>`) from its list of
//! commands, through the MCP `execute` tool. The default path is the list's folder with the ending of a project, so
//! `samples/basic/commands.jsonl` makes `samples/basic.ecadproj`. An existing file is never overwritten without `--force`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::path::{Path, PathBuf};

use ecad_mcp::demo;

const USAGE: &str = "usage: ecad-sample <commands.jsonl> [<path.ecadproj>] [--force]";

fn main() {
    if let Err(e) = run() {
        eprintln!("ecad-sample: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut paths = Vec::new();
    let mut force = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--force" => force = true,
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other => paths.push(other.to_string()),
        }
    }
    let (list, to) = match paths.as_slice() {
        [list] => (Path::new(list), beside(Path::new(list))?),
        [list, to] => (Path::new(list), PathBuf::from(to)),
        _ => return Err(USAGE.into()),
    };
    let (path, n) = demo::write(&to.display().to_string(), force, demo::SAMPLE_AUTHOR, |mcp| demo::run_file(mcp, list))?;
    println!("Sample project written: {path} ({n} commands).");
    Ok(())
}

/// The project of the list in the folder `<name>`: `<name>.ecadproj` beside that folder.
fn beside(list: &Path) -> Result<PathBuf, String> {
    let folder = list.parent().filter(|d| d.file_name().is_some()).ok_or("give the path to write, as the list is in no folder of its own")?;
    Ok(folder.with_extension(ecad_file::binding::ENDING))
}
