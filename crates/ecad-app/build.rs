//! It sets `ECAD_BUILD`, the commit the app is built at: `ECAD_BUILD_COMMIT` when the build sets it, else git's
//! short commit of the checkout, else empty (the ? menu and About ECAD show it beside the version). `ECAD_BUILT` is when,
//! in seconds since 1970: `SOURCE_DATE_EPOCH` when the build sets it, so that a build can be made again the same, else now.
//!
//! It also joins each release's What's new files (`docs/user/whats-new`, without the README) in `whats_new.rs` in
//! `OUT_DIR`, which Home shows, and lists the guides' pictures
//! (`docs/images/guides/*.png`) in `guide_pictures.rs`, which Help shows.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn main() {
    whats_new();
    guide_pictures();
    build_commit();
    // `tr!` reads the catalogs while this crate compiles.
    println!("cargo:rerun-if-changed=locales");
}

/// `ECAD_BUILD` and `ECAD_BUILT`: the commit this is built at and when, anew when the checkout's head moves.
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
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|t| t.as_secs().to_string()).ok();
    let built = std::env::var("SOURCE_DATE_EPOCH").ok().filter(|s| !s.trim().is_empty()).or_else(now);
    println!("cargo:rustc-env=ECAD_BUILT={}", built.unwrap_or_default().trim());
}

/// List each release's What's new in `OUT_DIR/whats_new.rs`, the newest first: its number and its files joined in name order.
/// The files in a folder are of the release it is named after; those beside the folders are of the one being built.
fn whats_new() {
    let dir = Path::new("..").join("..").join("docs").join("user").join("whats-new");
    let own = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let mut releases: BTreeMap<Vec<u32>, String> = BTreeMap::new();
    let mut folders = vec![(number(own.split('-').next().unwrap_or_default()), dir.clone())];
    for path in entries(&dir).into_iter().filter(|p| p.is_dir()) {
        folders.push((number(&path.file_name().unwrap_or_default().to_string_lossy()), path));
    }
    for (release, folder) in folders {
        println!("cargo:rerun-if-changed={}", folder.display());
        let Some(release) = release else { fail(&format!("{}: not named after a release", folder.display())) };
        let text = releases.entry(release).or_default();
        let news = |p: &PathBuf| p.extension().is_some_and(|x| x == "md") && p.file_name().is_some_and(|n| n != "README.md");
        for f in entries(&folder).into_iter().filter(news) {
            println!("cargo:rerun-if-changed={}", f.display());
            match std::fs::read_to_string(&f) {
                Ok(t) => {
                    text.push_str(&t);
                    text.push('\n');
                }
                Err(e) => fail(&format!("{}: {e}", f.display())),
            }
        }
    }
    let named = |r: &[u32]| r.iter().map(u32::to_string).collect::<Vec<_>>().join(".");
    let rows: String = releases.iter().rev().filter(|(_, t)| !t.is_empty()).map(|(r, t)| format!("({:?}, {t:?}),\n", named(r))).collect();
    write("whats_new.rs", &format!("&[\n{rows}]\n"));
}

/// What is in `dir`, in name order.
fn entries(dir: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).map(|e| e.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    all.sort();
    all
}

/// `0.3.10` as numbers, so that it comes after `0.3.9`.
fn number(release: &str) -> Option<Vec<u32>> {
    release.split('.').map(|n| n.parse().ok()).collect()
}

/// Write `text` as `name` in `OUT_DIR`.
fn write(name: &str, text: &str) {
    let out = std::env::var("OUT_DIR").map(|d| Path::new(&d).join(name));
    if let Err(e) = out.map_err(|e| e.to_string()).and_then(|p| std::fs::write(p, text).map_err(|e| e.to_string())) {
        fail(&format!("{name}: {e}"));
    }
}

fn fail(why: &str) -> ! {
    println!("cargo:warning={why}");
    std::process::exit(1);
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
    write("guide_pictures.rs", &format!("&[\n{}]\n", rows.concat()));
}
