//! It sets `ECAD_BUILD`, the commit the app is built at: `ECAD_BUILD_COMMIT` when the build sets it, else git's
//! short commit of the checkout, else empty (the ? menu and About ECAD show it beside the version).
//!
//! It also joins the release's What's new files (`docs/user/whats-new/*.md`, in name order, without the
//! README) into `whats_new.md` in `OUT_DIR`, which Home shows, and lists the guides' pictures
//! (`docs/images/guides/*.png`) in `guide_pictures.rs`, which Help shows.

use std::path::Path;

fn main() {
    whats_new();
    guide_pictures();
    build_commit();
    // `tr!` reads the catalogs while this crate compiles.
    println!("cargo:rerun-if-changed=locales");
}

/// `ECAD_BUILD`: the commit this is built at, rebuilt when the checkout's head moves.
fn build_commit() {
    println!("cargo:rerun-if-env-changed=ECAD_BUILD_COMMIT");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    for path in ["HEAD", "logs/HEAD"] {
        if let Some(p) = git(&["rev-parse", "--git-path", path]) {
            println!("cargo:rerun-if-changed={p}");
        }
    }
    let commit = std::env::var("ECAD_BUILD_COMMIT").ok().filter(|s| !s.trim().is_empty()).or_else(|| git(&["rev-parse", "--short=9", "HEAD"]));
    println!("cargo:rustc-env=ECAD_BUILD={}", commit.unwrap_or_default().trim());
}

/// Join `docs/user/whats-new/*.md` (not the README), in name order, into `OUT_DIR/whats_new.md`.
fn whats_new() {
    let dir = Path::new("..").join("..").join("docs").join("user").join("whats-new");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "md") && p.file_name().is_some_and(|n| n != "README.md"))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut text = String::new();
    for f in files {
        println!("cargo:rerun-if-changed={}", f.display());
        match std::fs::read_to_string(&f) {
            Ok(t) => {
                text.push_str(&t);
                text.push('\n');
            }
            Err(e) => {
                println!("cargo:warning={}: {e}", f.display());
                std::process::exit(1);
            }
        }
    }
    let out = std::env::var("OUT_DIR").map(|d| Path::new(&d).join("whats_new.md"));
    if let Err(e) = out.map_err(|e| e.to_string()).and_then(|p| std::fs::write(p, text).map_err(|e| e.to_string())) {
        println!("cargo:warning=whats_new.md: {e}");
        std::process::exit(1);
    }
}

/// List `docs/images/guides/*.png` in `OUT_DIR/guide_pictures.rs`: each picture's name and its bytes, in name order.
fn guide_pictures() {
    let dir = Path::new("..").join("..").join("docs").join("images").join("guides");
    println!("cargo:rerun-if-changed={}", dir.display());
    let files = std::fs::read_dir(&dir).map(|entries| entries.flatten().map(|e| e.path()).collect::<Vec<_>>()).unwrap_or_default();
    let mut rows: Vec<String> = files
        .iter()
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .filter_map(|p| Some((p.file_stem()?.to_str()?, std::fs::canonicalize(p).ok()?)))
        .map(|(name, path)| format!("({name:?}, include_bytes!({:?}).as_slice()),\n", path.to_string_lossy()))
        .collect();
    rows.sort();
    let out = std::env::var("OUT_DIR").map(|d| Path::new(&d).join("guide_pictures.rs"));
    if let Err(e) = out.map_err(|e| e.to_string()).and_then(|p| std::fs::write(p, format!("&[\n{}]\n", rows.concat())).map_err(|e| e.to_string())) {
        println!("cargo:warning=guide_pictures.rs: {e}");
        std::process::exit(1);
    }
}
