//! Which build a program is, for the build scripts of `ecad-app` and `ecad-mcp`.

/// `ECAD_BUILD`: the commit this is built at, rebuilt when the checkout's head moves: `ECAD_BUILD_COMMIT` when the build sets
/// it, else git's short commit of the checkout, else empty. `ECAD_VERSION`: the version, with the commit when it is known.
pub(crate) fn tell() {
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
    let commit = commit.unwrap_or_default();
    let commit = commit.trim();
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let of_commit = if commit.is_empty() { String::new() } else { format!(" ({commit})") };
    println!("cargo:rustc-env=ECAD_BUILD={commit}");
    println!("cargo:rustc-env=ECAD_VERSION={version}{of_commit}");
}
