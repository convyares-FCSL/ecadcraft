//! `cargo xtask guide-pictures [--out <folder>]`: retake the pictures of the user guides. The list of them, and what
//! each one shows, is in `crates/ecad-app/tests/all/shell/guide_pictures.rs`: they are taken without a window, from the
//! demo project and from a new one.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::{ecad_root, run};

/// Run the subcommand with `args` (`--out <folder>`, default `docs/images/guides`).
pub(crate) fn guide_pictures(args: &[String]) -> Result<(), String> {
    let root = ecad_root()?;
    let out = match args {
        [] => root.join("docs").join("images").join("guides"),
        [flag, folder] if flag == "--out" => PathBuf::from(folder),
        _ => return Err("usage: cargo xtask guide-pictures [--out <folder>]".into()),
    };
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    // The test runs in its package's folder.
    let out = std::fs::canonicalize(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    run(Command::new(env!("CARGO"))
        .args(["test", "--package", "ecad-app", "--test", "all", "child_takes_the_pictures", "--", "--ignored", "--nocapture"])
        .env("ECAD_GUIDE_PICTURES", &out)
        .current_dir(&root))?;
    println!("guide-pictures: {}", size(&out)?);
    Ok(())
}

/// How many pictures there are in `folder`, and how large they are together.
fn size(folder: &Path) -> Result<String, String> {
    let files = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let sizes: Vec<u64> =
        files.flatten().filter(|f| f.path().extension().is_some_and(|x| x == "png")).filter_map(|f| f.metadata().ok()).map(|m| m.len()).collect();
    Ok(format!("{} pictures, {} KB in all, in {}", sizes.len(), sizes.iter().sum::<u64>() / 1024, folder.display()))
}
