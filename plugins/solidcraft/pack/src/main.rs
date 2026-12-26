//! Packs the plugin: wraps the WebAssembly module the plugin crate builds as a component (no WASI adapter:
//! SolidCraft links none), and lays out the package folder SolidCraft installs, named after the plugin's id,
//! with its `.zip` beside it.
//!
//! `ecad-solidcraft-pack <module.wasm> <out-dir>` writes `<out-dir>/<id>/plugin.json`, `<out-dir>/<id>/<id>.wasm`,
//! the icons under `<out-dir>/<id>/icons/`, and `<out-dir>/<id>.zip`. The manifest is `package/plugin.json`, and the icons are those
//! it names, from the same folder: one that is not there ends the packing, as SolidCraft would show its plug instead.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MANIFEST: &str = include_str!("../../package/plugin.json");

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

/// The icons the entries of `manifest` name, each once: its path in the package and its bytes.
fn icons(manifest: &serde_json::Value) -> Result<Vec<(String, Vec<u8>)>, String> {
    let entries = manifest["runtime"]["entries"].as_array().ok_or("package/plugin.json has no runtime.entries")?;
    let names: BTreeSet<&str> = entries.iter().filter_map(|e| e["input_schema"]["x-solidcraft-icon"].as_str()).collect();
    names
        .into_iter()
        .map(|n| std::fs::read(Path::new(PACKAGE).join(n)).map(|b| (n.to_string(), b)).map_err(|e| format!("package/{n}: {e}")))
        .collect()
}

fn run() -> Result<PathBuf, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [module, out] = args.as_slice() else {
        return Err("usage: ecad-solidcraft-pack <module.wasm> <out-dir>".into());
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
    files.extend(icons(&manifest)?);
    let dir = Path::new(out).join(id);
    for (name, bytes) in &files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(&dir)).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::write(&path, bytes).map_err(|e| format!("{name}: {e}"))?;
    }
    let zip_path = Path::new(out).join(format!("{id}.zip"));
    let file = std::fs::File::create(&zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in &files {
        zip.start_file(name.as_str(), options).map_err(|e| format!("zip: {e}"))?;
        zip.write_all(bytes).map_err(|e| format!("zip: {e}"))?;
    }
    zip.finish().map_err(|e| format!("zip: {e}"))?;
    Ok(zip_path)
}
