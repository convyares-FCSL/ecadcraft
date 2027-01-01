//! What Windows shows of a program file, for the build scripts of the programs: its icon, its name and its version. A build on another
//! system does nothing.

/// The icon, from a program's folder.
const ICON: &str = "../../assets/icon/ecadcraft.ico";

/// Put the icon, the version and `description` in the program `file`, without its ending. The build stops when that fails, so that no
/// program goes out without them.
pub(crate) fn add(file: &str, description: &str) {
    println!("cargo:rerun-if-changed=../windows_resources.rs");
    println!("cargo:rerun-if-changed={ICON}");
    if let Err(e) = resources(file, description) {
        println!("cargo::error=the icon and version of {file}: {e}");
    }
}

#[cfg(windows)]
fn resources(file: &str, description: &str) -> std::io::Result<()> {
    let program = format!("{file}.exe");
    let mut of_program = winresource::WindowsResource::new();
    of_program.set_icon(ICON);
    for (name, value) in [
        ("ProductName", "ECADCraft"),
        ("FileDescription", description),
        ("CompanyName", "ECADCraft contributors"),
        ("LegalCopyright", "ECADCraft contributors. MIT OR Apache-2.0."),
        ("OriginalFilename", &program),
        ("InternalName", file),
    ] {
        of_program.set(name, value);
    }
    of_program.compile()
}

#[cfg(not(windows))]
fn resources(_file: &str, _description: &str) -> std::io::Result<()> {
    Ok(())
}
