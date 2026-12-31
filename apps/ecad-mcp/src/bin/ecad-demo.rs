//! `ecad-demo [<path.ecadproj>] [--force]`: write the demo project (`cargo xtask demo`), built from
//! `examples/demo/commands.jsonl` through the MCP `execute` tool. The default path is `demo.ecadproj` in the
//! folder for new projects ([`ecad_engine::file::projects_folder`]). An existing file is never overwritten without `--force`.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use ecad_mcp::{EcadMcp, Options, demo};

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
    let path = ecad_file::binding::normalize_with(&typed, ecad_engine::home().as_deref()).map_err(|e| e.to_string())?;
    if std::path::Path::new(&path).exists() {
        if !force {
            return Err(format!("{path} exists; give --force to replace it (nothing was written)"));
        }
        std::fs::remove_file(&path).map_err(|e| format!("{path}: {e}"))?;
    }
    if let Some(dir) = std::path::Path::new(&path).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let mut mcp = EcadMcp::create(&path, Options { write: true, agent: Some(demo::AUTHOR.into()), ..Options::default() })?;
    let n = demo::run(&mut mcp, demo::COMMANDS)?;
    let saved = mcp
        .handle(serde_json::json!({"jsonrpc": "2.0", "id": 9999, "method": "tools/call",
            "params": {"name": "save", "arguments": {}}}))
        .ok_or("no answer to save")?;
    if saved["result"]["isError"] == serde_json::json!(true) || saved.get("error").is_some() {
        return Err(format!("not saved: {saved}"));
    }
    println!("Demo project written: {path} ({n} commands).");
    Ok(())
}
