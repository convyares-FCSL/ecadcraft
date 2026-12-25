//! Packs the plugin: wraps the WebAssembly module the plugin crate builds as a component (no WASI adapter:
//! SolidCraft links none), and lays out the package folder SolidCraft installs, named after the plugin's id,
//! with its `.zip` beside it.
//!
//! `ecad-solidcraft-pack <module.wasm> <out-dir>` writes `<out-dir>/<id>/plugin.json`, `<out-dir>/<id>/<id>.wasm`
//! and `<out-dir>/<id>.zip`. The manifest is `package/plugin.json`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const MANIFEST: &str = include_str!("../../package/plugin.json");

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
    let dir = Path::new(out).join(id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(dir.join("plugin.json"), MANIFEST).map_err(|e| format!("plugin.json: {e}"))?;
    std::fs::write(dir.join(wasm_name), &component).map_err(|e| format!("{wasm_name}: {e}"))?;
    let zip_path = Path::new(out).join(format!("{id}.zip"));
    let file = std::fs::File::create(&zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, bytes) in [("plugin.json", MANIFEST.as_bytes()), (wasm_name, component.as_slice())] {
        zip.start_file(name, options).map_err(|e| format!("zip: {e}"))?;
        zip.write_all(bytes).map_err(|e| format!("zip: {e}"))?;
    }
    zip.finish().map_err(|e| format!("zip: {e}"))?;
    Ok(zip_path)
}
