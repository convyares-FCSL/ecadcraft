//! It sets `ECAD_VERSION`, the version and the commit the program is built at, as `ecad-app` has them, and gives the program file its
//! icon, name and version in Windows.

#[path = "../../crates/ecad-app/build_commit.rs"]
mod build_commit;
#[path = "../windows_resources.rs"]
mod windows_resources;

fn main() {
    println!("cargo:rerun-if-changed=../../crates/ecad-app/build_commit.rs");
    build_commit::tell();
    windows_resources::add("ecad-mcp", "ECADCraft for agents (MCP)");
}
