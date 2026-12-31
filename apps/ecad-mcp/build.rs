//! It sets `ECAD_VERSION`, the version and the commit the program is built at, as `ecad-app` has them.

#[path = "../../crates/ecad-app/build_commit.rs"]
mod build_commit;

fn main() {
    println!("cargo:rerun-if-changed=../../crates/ecad-app/build_commit.rs");
    build_commit::tell();
}
