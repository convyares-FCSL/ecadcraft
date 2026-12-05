//! `ecad-solidcraft-draw <folder> <exchange file> <plugin .zip> [<name>]`: the SolidCraft step of the panel
//! link, headless, for a person's try. Installs the plugin into `<folder>/plugins` with only `<folder>` granted,
//! imports the exchange file (a name in that folder) and writes `<name>.dxf` and `<name>.map.json` there
//! (`<name>` defaults to the enclosure's location). The person's own SolidCraft is not touched.

use std::path::Path;
use std::process::ExitCode;

use ecad_solidcraft_e2e::{draw_in_solidcraft, solidcraft_cli};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (folder, file, zip, name) = match args.as_slice() {
        [f, x, z] => (f, x, z, None),
        [f, x, z, n] => (f, x, z, Some(n.as_str())),
        _ => {
            eprintln!("usage: ecad-solidcraft-draw <folder> <exchange file> <plugin .zip> [<name>]");
            return ExitCode::from(2);
        }
    };
    let Some(solidcraft) = solidcraft_cli() else {
        eprintln!("SolidCraft is not installed (or set SOLIDCRAFT_CLI to its solidcraft-cli).");
        return ExitCode::FAILURE;
    };
    match draw_in_solidcraft(&solidcraft, Path::new(folder), Path::new(zip), file, name) {
        Ok(d) => {
            println!("{}", d.imported["message"].as_str().unwrap_or("Imported."));
            let files: Vec<&str> = d.drawing["files"].as_array().map(|f| f.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
            let drawing = d.drawing["drawing"].as_str().unwrap_or("the panel");
            println!("Drew {drawing} at {}: wrote {}.", d.drawing["scale"].as_str().unwrap_or("?"), files.join(" and "));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
