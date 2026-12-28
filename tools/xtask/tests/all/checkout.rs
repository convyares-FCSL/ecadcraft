//! Which checkout a command works on.

use std::path::Path;
use std::process::{Command, Output};

/// A workspace laid out as this one, with one crate that no layer has.
fn made_up_workspace(root: &Path) {
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    write("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\", \"tools/*\"]\n");
    for (folder, name) in [("tools/xtask", "ecad-xtask"), ("crates/made-up", "made-up")] {
        write(&format!("{folder}/Cargo.toml"), &format!("[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n"));
        write(&format!("{folder}/src/lib.rs"), "");
    }
    assert!(Command::new("git").args(["init", "--quiet"]).current_dir(root).status().unwrap().success());
}

/// `layers` run in `folder`, with the CARGO_MANIFEST_DIR cargo gives, or none.
fn layers(folder: &Path, manifest_dir: Option<&Path>) -> Output {
    let mut run = Command::new(env!("CARGO_BIN_EXE_ecad-xtask"));
    run.arg("layers").current_dir(folder).env_remove("CARGO_MANIFEST_DIR");
    if let Some(dir) = manifest_dir {
        run.env("CARGO_MANIFEST_DIR", dir);
    }
    run.output().unwrap()
}

/// One build of the program checks the checkout it is run in, not the one it was built in: the folder cargo names, else
/// the one around the current folder. With neither it refuses.
#[test]
fn a_command_works_on_the_checkout_it_is_run_in() {
    let tmp = tempfile::Builder::new().prefix("ecad-xtask-checkout-").tempdir().unwrap();
    let (root, elsewhere) = (tmp.path().join("checkout"), tmp.path().join("elsewhere"));
    made_up_workspace(&root);
    std::fs::create_dir_all(&elsewhere).unwrap();
    for (folder, manifest_dir) in [(elsewhere.clone(), Some(root.join("tools/xtask"))), (root.join("crates/made-up/src"), None)] {
        let out = layers(&folder, manifest_dir.as_deref());
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains("made-up"), "{said}");
        let named = said.lines().find_map(|l| l.strip_prefix("ecad-xtask: works on ")).unwrap();
        assert_eq!(Path::new(named).canonicalize().unwrap(), root.canonicalize().unwrap());
    }
    let out = layers(&elsewhere, None);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success() && said.contains("no ECAD checkout found"), "{said}");
}
