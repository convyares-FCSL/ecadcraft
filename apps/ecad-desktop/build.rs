//! It gives the program file its icon, name and version in Windows.

#[path = "../windows_resources.rs"]
mod windows_resources;

fn main() {
    windows_resources::add("ecad-desktop", "ECADCraft");
}
