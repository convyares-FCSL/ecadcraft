//! Packs the plugin: wraps the WebAssembly module the plugin crate builds as a component (no WASI adapter:
//! SolidCraft links none), and lays out the package folder SolidCraft installs, named after the plugin's id,
//! with its `.zip` beside it.
//!
//! - `ecad-solidcraft-pack <module.wasm> <out-dir> [<licences.txt>]` writes `<out-dir>/<id>/plugin.json`, `<out-dir>/<id>/<id>.wasm`, the notice and the two licence texts
//!   beside them, the icons under `<out-dir>/<id>/icons/`, and `<out-dir>/<id>.zip`, which it then checks. What was in `<out-dir>/<id>` before goes.
//! - `<licences.txt>` is the list of what the module holds from others, with every licence text. `cargo xtask release-plugin` makes it and gives it here.
//!   Without it the package is for trying a change, and the packer says so.
//! - `ecad-solidcraft-pack --check <zip>` checks a package that is to be given out: it has the module and the icons its manifest names, the notice and the
//!   licence texts as they are here, and `licences.txt`. SolidCraft's own check asks for none of these four.
//! - The manifest is `package/plugin.json`, and the icons are those it names, from the same folder: one that is not there ends the packing, as
//!   SolidCraft would show its plug instead.
//! - The notice is `wit/NOTICE`, that of SolidCraft's plugin interface, which the module is built from: its licence asks that it goes along, with
//!   the licence's text. The texts are those at the repository's root.

use std::collections::BTreeSet;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MANIFEST: &str = include_str!("../../package/plugin.json");

/// The notice of SolidCraft's plugin interface and the licence texts it names: the name of each in the package, and what it says.
const LEGAL: [(&str, &[u8]); 3] = [
    ("NOTICE", include_bytes!("../../wit/NOTICE")),
    ("LICENSE-MIT", include_bytes!("../../../../LICENSE-MIT")),
    ("LICENSE-APACHE", include_bytes!("../../../../LICENSE-APACHE")),
];

/// The list of what the module holds from others, in the package.
const LICENCES: &str = "licences.txt";

/// The folder of the manifest, which the icons it names lie under.
const PACKAGE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../package");

fn main() -> ExitCode {
    match run() {
        Ok(zip) => {
            println!("{}", zip.display());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("ecad-solidcraft-pack: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The icons the entries of `manifest` name, each once, by their paths in the package.
fn icon_names(manifest: &serde_json::Value) -> Result<BTreeSet<&str>, String> {
    let entries = manifest["runtime"]["entries"].as_array().ok_or("plugin.json has no runtime.entries")?;
    Ok(entries.iter().filter_map(|e| e["input_schema"]["x-solidcraft-icon"].as_str()).collect())
}

/// Those icons with their bytes.
fn icons(manifest: &serde_json::Value) -> Result<Vec<(String, Vec<u8>)>, String> {
    icon_names(manifest)?
        .into_iter()
        .map(|n| std::fs::read(Path::new(PACKAGE).join(n)).map(|b| (n.to_string(), b)).map_err(|e| format!("package/{n}: {e}")))
        .collect()
}

/// Whether the `package` has all that has to be in it, [`LICENCES`] too when it is to be `given_out`.
fn check(package: impl Read + Seek, given_out: bool) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(package).map_err(|e| format!("not a zip: {e}"))?;
    let mut read = |name: &str| {
        let mut bytes = Vec::new();
        let mut file = zip.by_name(name).map_err(|e| format!("the package has no {name}: {e}"))?;
        file.read_to_end(&mut bytes).map_err(|e| format!("{name} in the package: {e}"))?;
        Ok::<_, String>(bytes)
    };
    let manifest: serde_json::Value = serde_json::from_slice(&read("plugin.json")?).map_err(|e| format!("plugin.json in the package: {e}"))?;
    read(manifest["runtime"]["module"].as_str().ok_or("plugin.json in the package has no runtime.module")?)?;
    for icon in icon_names(&manifest)? {
        read(icon)?;
    }
    for (name, text) in LEGAL {
        if read(name)? != text {
            return Err(format!("the package's {name} is not the repository's"));
        }
    }
    if given_out && read(LICENCES)?.is_empty() {
        return Err(format!("the package's {LICENCES} is empty"));
    }
    Ok(())
}

/// The notice and the licence texts as files of the package.
fn legal() -> impl Iterator<Item = (String, Vec<u8>)> {
    LEGAL.into_iter().map(|(name, text)| (name.to_string(), text.to_vec()))
}

/// Check the package in the file `path`.
fn check_file(path: &Path, given_out: bool) -> Result<(), String> {
    let at = |e: String| format!("{}: {e}", path.display());
    check(std::fs::File::open(path).map_err(|e| at(e.to_string()))?, given_out).map_err(at)
}

fn run() -> Result<PathBuf, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (module, out, licences) = match args.as_slice() {
        [flag, package] if flag == "--check" => return check_file(Path::new(package), true).map(|()| package.into()),
        [module, out] => (module, out, None),
        [module, out, licences] => (module, out, Some(licences)),
        _ => return Err("usage: ecad-solidcraft-pack <module.wasm> <out-dir> [<licences.txt>], or --check <zip>".into()),
    };
    let manifest: serde_json::Value = serde_json::from_str(MANIFEST).map_err(|e| format!("package/plugin.json: {e}"))?;
    let id = manifest["id"].as_str().ok_or("package/plugin.json has no id")?;
    let wasm_name = manifest["runtime"]["module"].as_str().ok_or("package/plugin.json has no runtime.module")?;
    let core = std::fs::read(module).map_err(|e| format!("{module}: {e}"))?;
    let component = wit_component::ComponentEncoder::default()
        .module(&core)
        .map_err(|e| format!("{module} is not a module with the plugin's interface: {e}"))?
        .validate(true)
        .encode()
        .map_err(|e| format!("making the component: {e}"))?;
    let mut files = vec![("plugin.json".to_string(), MANIFEST.as_bytes().to_vec()), (wasm_name.to_string(), component)];
    files.extend(legal());
    files.extend(icons(&manifest)?);
    match licences {
        Some(list) => files.push((LICENCES.to_string(), std::fs::read(list).map_err(|e| format!("{list}: {e}"))?)),
        None => eprintln!("ecad-solidcraft-pack: no {LICENCES}: this package is for trying only; cargo xtask release-plugin makes one to give out"),
    }
    let dir = Path::new(out).join(id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    for (name, bytes) in &files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir)).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::write(&path, bytes).map_err(|e| format!("{name}: {e}"))?;
    }
    let zip_path = Path::new(out).join(format!("{id}.zip"));
    write_zip(std::fs::File::create(&zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?, &files)?;
    check_file(&zip_path, licences.is_some())?;
    Ok(zip_path)
}

/// Write `files`, each a path in the package and its bytes, into `to` as a zip.
fn write_zip<W: Write + Seek>(to: W, files: &[(String, Vec<u8>)]) -> Result<W, String> {
    let mut zip = zip::ZipWriter::new(to);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in files {
        zip.start_file(name.as_str(), options).map_err(|e| format!("zip: {e}"))?;
        zip.write_all(bytes).map_err(|e| format!("zip: {e}"))?;
    }
    zip.finish().map_err(|e| format!("zip: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the check says of a package of these files.
    fn checked(files: &[(String, Vec<u8>)]) -> Result<(), String> {
        check(write_zip(std::io::Cursor::new(Vec::new()), files).unwrap(), true)
    }

    #[test]
    fn a_package_without_the_notice_the_licences_or_anything_else_it_needs_is_refused() {
        let manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
        let module = manifest["runtime"]["module"].as_str().unwrap().to_string();
        let mut files: Vec<(String, Vec<u8>)> = legal().collect();
        files.extend([("plugin.json".to_string(), MANIFEST.as_bytes().to_vec()), (module, vec![0])]);
        files.extend(icons(&manifest).unwrap());
        files.push((LICENCES.to_string(), b"a list".to_vec()));
        assert_eq!(checked(&files), Ok(()));
        for n in 0..files.len() {
            let mut fewer = files.clone();
            let (name, _) = fewer.remove(n);
            assert!(checked(&fewer).unwrap_err().contains(&format!("has no {name}")), "{name}");
        }
        for n in 0..LEGAL.len() {
            let mut other = files.clone();
            other[n].1.pop();
            assert!(checked(&other).unwrap_err().contains(&format!("{} is not the repository's", files[n].0)));
        }
    }

    /// SolidCraft offers a newer release of the repository the manifest names, when its tag is the version and its file is `<id>.zip`. The version
    /// a run says it is, the workspace's, is the manifest's.
    #[test]
    fn the_manifest_says_where_its_updates_come_from_and_which_version_it_is() {
        let manifest: serde_json::Value = serde_json::from_str(MANIFEST).unwrap();
        assert_eq!(manifest["updates"], serde_json::json!({"github": "cvonayres/ecadcraft-solidcraft"}));
        assert_eq!((manifest["id"].as_str(), manifest["version"].as_str()), (Some("ecad-panel"), Some(env!("CARGO_PKG_VERSION"))));
    }
}
