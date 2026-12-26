//! `ecad-solidcraft-draw <folder> <exchange file> <plugin .zip>`: the SolidCraft step of the panel
//! link, headless, for a person's try. Installs the plugin into `<folder>/plugins` with only `<folder>` granted,
//! imports the exchange file (a path from that folder) and writes the DXF and its map beside it. The person's own SolidCraft is not touched.

use std::path::Path;
use std::process::ExitCode;

use ecad_solidcraft_e2e::{draw_in_solidcraft, solidcraft_cli};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, file, zip] = args.as_slice() else {
        eprintln!("usage: ecad-solidcraft-draw <folder> <exchange file> <plugin .zip>");
        return ExitCode::from(2);
    };
    let Some(solidcraft) = solidcraft_cli() else {
        eprintln!("SolidCraft is not installed (or set SOLIDCRAFT_CLI to its solidcraft-cli).");
        return ExitCode::FAILURE;
    };
    match draw_in_solidcraft(&solidcraft, Path::new(folder), Path::new(zip), file) {
        Ok(d) => {
            println!("{}", d.imported["message"].as_str().unwrap_or("Imported."));
            println!("{}", d.drawing["message"].as_str().unwrap_or("Drew the panel."));
            let files: Vec<&str> = d.drawing["files"].as_array().map(|f| f.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
            println!("Wrote {}.", files.join(" and "));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
