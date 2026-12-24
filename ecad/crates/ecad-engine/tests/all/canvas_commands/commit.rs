//! The CADCraft commit the engine names (in `--version`, a release's stamp and a project's live facts) is
//! the one `ecad/UPSTREAM.md` records as incorporated.

#[test]
fn the_engine_names_the_commit_upstream_md_records() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../UPSTREAM.md");
    let text = std::fs::read_to_string(path).unwrap();
    let recorded = text.lines().find_map(|l| l.strip_prefix("Commit: `").and_then(|r| r.split('`').next())).expect("a `Commit:` line");
    assert_eq!(ecad_engine::UPSTREAM_COMMIT, recorded, "ecad_engine::UPSTREAM_COMMIT and ecad/UPSTREAM.md's Commit line differ");
}
