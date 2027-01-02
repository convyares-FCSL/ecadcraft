//! `ecad-demo [<path.ecadproj>] [--force]`: write the demo project (`cargo xtask demo`), built from
//! `examples/demo/commands.jsonl` through the MCP `execute` tool. The default path is `demo.ecadproj` in the
//! folder for new projects ([`ecad_engine::file::projects_folder`]). An existing file is never overwritten without `--force`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use ecad_mcp::demo;

const DEFAULT: &str = "demo.ecadproj in ECADCraft in your Documents folder";

fn main() {
    if let Err(e) = run() {
        eprintln!("ecad-demo: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut path = None;
    let mut force = false;
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--force" => force = true,
            "-h" | "--help" => {
                println!("usage: ecad-demo [<path.ecadproj>] [--force]   (default {DEFAULT})");
                return Ok(());
            }
            other if other.starts_with('-') => return Err(format!("unknown option {other}")),
            other if path.is_none() => path = Some(other.to_string()),
            other => return Err(format!("only one path ({other:?})")),
        }
    }
    let typed = match path {
        Some(p) => p,
        None => ecad_engine::file::projects_folder()
            .ok_or("the home folder is not known; give a path")?
            .join(format!("demo.{}", ecad_file::binding::ENDING))
            .display()
            .to_string(),
    };
    let (path, n) = demo::write(&typed, force, demo::AUTHOR, |mcp| demo::run(mcp, demo::COMMANDS))?;
    println!("Demo project written: {path} ({n} commands).");
    Ok(())
}
