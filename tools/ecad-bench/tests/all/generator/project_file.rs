//! The bench writes its projects straight to the project file. These tests
//! prove the file holds the generated project: the same document, pages, components, conductors
//! and history entries.

use std::path::{Path, PathBuf};

use ecad_bench::generate::{Generated, Tier, Variant, generate};
use ecad_file::disk::DiskProject;
use ecad_model::Document;

const TINY: Tier = Tier { name: "tiny", pages: 3, devices: 9, wires: 18, cables: 6 };

/// What the equivalence compares: pages, components, conductors, history entries, and the
/// document itself.
#[derive(Debug, PartialEq)]
struct Shape {
    pages: usize,
    devices: usize,
    wires: usize,
    history: u64,
    document: Document,
}

/// A folder of its own for one test, removed when it is dropped.
fn dir(tag: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("ecad-bench-v2-{tag}-")).tempdir().unwrap()
}

fn shape(path: &Path) -> Shape {
    let o = DiskProject::open(path, 3, "bench").unwrap();
    assert!(o.report.damage.is_none(), "{:?}", o.report.damage);
    let doc = o.ledger.document().clone();
    Shape { pages: doc.pages().len(), devices: doc.devices().len(), wires: doc.wires().len(), history: o.ledger.head(), document: doc }
}

/// Written straight to the project file, as the bench does.
fn direct(g: &Generated, dir: &Path) -> PathBuf {
    let out = dir.join(format!("{}-{}.ecadproj", g.tier.name, g.variant.name()));
    ecad_bench::container::write(g, &out).unwrap();
    out
}

#[test]
fn a_project_written_straight_to_the_file_matches_the_generated_one() {
    let tmp = dir("tiny");
    let d = tmp.path();
    for variant in [Variant::Lean, Variant::Churned] {
        let g = generate(TINY, variant).unwrap();
        let s = shape(&direct(&g, d));
        let doc = g.ledger.document();
        assert_eq!((s.pages, s.devices, s.wires), (doc.pages().len(), doc.devices().len(), doc.wires().len()), "{}", variant.name());
        assert_eq!(s.history, g.ledger.head(), "{}: history entries", variant.name());
        assert!(&s.document == doc, "{}: the documents differ", variant.name());
    }
}

/// The PLC steps are timed to their end: a command that comes to ask for more stops the whole bench.
#[test]
fn the_plc_steps_run_to_their_end() {
    let tmp = dir("plc");
    let file = direct(&generate(TINY, Variant::Lean).unwrap(), tmp.path());
    let timed = ecad_bench::measure_part("plc", &file);
    // A refusal repeats the whole tag table it was given: its end says why.
    let timed = timed.unwrap_or_else(|e| panic!("{}", e.rsplit("}: ").next().unwrap()));
    // Ten nodes, each with its CPU and twelve I/O slots.
    assert!(timed.contains("nodes: 10,") && timed.contains("slots: 130,"), "{timed}");
}

#[test]
fn every_transaction_written_straight_to_version_2_matches_the_generated_history() {
    let tmp = dir("tx");
    let d = tmp.path();
    let g = generate(TINY, Variant::Churned).unwrap();
    let path = direct(&g, d);
    let o = DiskProject::open(&path, 4, "bench").unwrap();
    let history = o.ledger.history().unwrap();
    for tx in g.ledger.log() {
        assert_eq!(history.transaction(tx.seq).unwrap(), ecad_file::record::recorded(tx).unwrap(), "transaction {}", tx.seq);
    }
    drop(o);
}

#[test]
fn writing_over_a_stale_file_regenerates_it() {
    let tmp = dir("stale");
    let d = tmp.path();
    let path = d.join("tiny-lean.ecadproj");
    // Something else at the bench's file name.
    let g = generate(TINY, Variant::Lean).unwrap();
    std::fs::write(&path, b"{\"stale\": true}\n").unwrap();
    ecad_bench::container::write(&g, &path).unwrap();
    assert!(ecad_file::disk::starts_like_project(&path).unwrap());
    assert_eq!(shape(&path).history, g.ledger.head());
}

/// The ccont row's own cable must not share a tag with a generated cable: on large, `-W932` was
/// one, and the row failed.
#[test]
fn the_continued_cable_tag_is_beyond_every_tier_s_cables() {
    let n: usize = ecad_bench::wires_nets::CCONT_TAG.trim_start_matches("-W").parse().unwrap();
    for t in ecad_bench::TIERS.iter().chain([&ecad_bench::PRINT_TIER]) {
        assert!(n > t.cables, "{} has a generated cable {}", t.name, ecad_bench::wires_nets::CCONT_TAG);
    }
}
