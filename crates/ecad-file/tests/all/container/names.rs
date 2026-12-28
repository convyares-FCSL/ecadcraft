//! The names and sessions a branch's steps use: each branch has its own numbers, going on from its parent's; the list in
//! the `names` table is the one the steps give, Verify says when it is not, and it is made again from them.

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::compact::{self, Names};
use ecad_file::disk::DiskProject;
use ecad_file::schema::{BranchId, NAMES};
use ecad_file::{Project, Store};
use ecad_model::*;
use std::path::{Path, PathBuf};

/// One line of a session of IDs of its own, with the second ID of it, on a page with a property named `key`.
fn change(l: &mut Ledger, page: PageId, layer: LayerId, session: u64, key: &str) {
    let mut ids = IdAllocator::seeded(session);
    let _first: ItemId = ids.fresh();
    let id: ItemId = ids.fresh();
    let item = Item::new(page, style(layer), ItemKind::Primitive(Primitive::Line { a: Pt::new(1.0, 0.0), b: Pt::new(2.0, 9.0) }));
    let property = Op::SetProperty { object: ObjectRef::Project, key: key.into(), before: None, after: Some("yes".into()) };
    l.commit(Author::User, "LINE", vec![Op::AddItem { id, item }, property]).unwrap();
}

/// A project with a branch forked below the head of main, each with steps the other does not have.
fn branched(dir: &TempDir) -> (PathBuf, BranchId, Document, Document) {
    let mut f = fixture();
    let p = dir.path("p.ecadproj");
    let (mut project, _) = Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, 2_000).unwrap();
    f.ledger.mark_persisted(f.ledger.head()).unwrap();
    let (main, fork) = (project.branch(), f.ledger.head());
    let (page, layer) = (f.page, f.layer);
    change(&mut f.ledger, page, layer, 901, "only on main");
    project.save(&mut f.ledger).unwrap();
    let (b, _) = project.create_branch(ecad_store::random_u128(), "Option B", main, fork, None, None).unwrap();
    let (mut l, _) = project.switch_to(&f.ledger, b, SEED ^ 2).unwrap();
    change(&mut l, page, layer, 902, "only on B");
    change(&mut l, page, layer, 901, "only on main");
    project.save(&mut l).unwrap();
    (p, b, f.ledger.document().clone(), l.document().clone())
}

fn names(p: &Path, b: BranchId) -> Names {
    Store::open(p, false).unwrap().reader().unwrap().names(b).unwrap()
}

/// Store `row` as the names of `b`, or none.
fn put(p: &Path, b: BranchId, row: Option<&[u8]>) {
    let db = redb::Database::open(p).unwrap();
    let w = db.begin_write().unwrap();
    {
        let mut t = w.open_table(NAMES).unwrap();
        match row {
            Some(row) => drop(t.insert(b.0, row).unwrap()),
            None => drop(t.remove(b.0).unwrap()),
        }
    }
    w.commit().unwrap();
}

fn verified(p: &Path) -> (bool, String) {
    let v = ecad_file::verify::verify(&Store::open(p, false).unwrap());
    (v.ok, v.failures.join("; "))
}

#[test]
fn each_branch_numbers_on_from_its_parents_names_at_the_fork() {
    let dir = TempDir::new("names-branches");
    let (p, b, main_doc, b_doc) = branched(&dir);
    let main = BranchId::main_of(PROJECT.0);
    let (of_main, of_b) = (names(&p, main), names(&p, b));
    let shared = of_b.clone().at(0).len();
    assert!(shared.0 > 0 && shared.1 > 0, "{shared:?}");
    let session = |n: &Names, i: usize| n.sessions().nth(i).unwrap().0;
    assert_eq!(session(&of_main, 0), session(&of_b, 0));
    assert_ne!(session(&of_main, shared.1), session(&of_b, shared.1), "one number, a session each");
    assert!(of_b.len().1 >= shared.1 + 2);
    assert!(verified(&p).0, "{:?}", verified(&p));
    let mut o = Project::open(Store::open(&p, true).unwrap(), SEED, WRITER).unwrap();
    assert_eq!((o.project.branch(), o.ledger.document()), (b, &b_doc));
    let (l, report) = o.project.switch_to(&o.ledger, main, SEED).unwrap();
    assert!(report.damage.is_none());
    o.ledger = l;
    assert_eq!(o.ledger.document(), &main_doc);
    assert_eq!(o.project.names(), &of_main);
}

#[test]
fn a_list_of_names_that_is_lost_or_damaged_or_another_is_found_and_costs_nothing() {
    let dir = TempDir::new("names-lost");
    let (p, b, main_doc, b_doc) = branched(&dir);
    let sound = std::fs::read(&p).unwrap();
    let main = BranchId::main_of(PROJECT.0);
    let mut flipped = names(&p, b).row();
    *flipped.last_mut().unwrap() ^= 1;
    for (what, row) in [("missing", None), ("damaged", Some(flipped))] {
        for (branch, name) in [(main, "main"), (b, "Option B")] {
            std::fs::write(&p, &sound).unwrap();
            put(&p, branch, row.as_deref());
            let (ok, why) = verified(&p);
            assert!(!ok && why.contains(&format!("{name}: ")) && why.contains("list of names"), "{what} {name}: {why}");
            let mut o = DiskProject::open(&p, SEED, WRITER).unwrap();
            assert_eq!(o.ledger.document(), &b_doc, "{what} {name}");
            assert_eq!(o.report.damage.is_some(), branch == b, "{what} {name}: only the branch shown is asked for its own");
            // Saved as a new file, it has the list again.
            let copy = dir.path("copy.ecadproj");
            let _ = std::fs::remove_file(&copy);
            o.project.save_as(&copy, &mut o.ledger, Some(1), WRITER).unwrap();
            drop(o);
            assert!(verified(&copy).0, "{what} {name}: {:?}", verified(&copy));
            let mut o = Project::open(Store::open(&copy, true).unwrap(), SEED, WRITER).unwrap();
            assert_eq!(o.ledger.document(), &b_doc, "{what} {name}");
            let (l, _) = o.project.switch_to(&o.ledger, main, SEED).unwrap();
            assert_eq!(l.document(), &main_doc, "{what} {name}");
        }
    }
}

/// The numbers stand for other names, and the list's own check value is right: the chain covers the steps, not the list.
#[test]
fn verify_finds_a_list_of_names_that_is_not_the_one_the_steps_give() {
    let dir = TempDir::new("names-other");
    let (p, b, ..) = branched(&dir);
    let sound = std::fs::read(&p).unwrap();
    let forged = |n: &Names| {
        // Two names of the parent, or of the first step, the other way round.
        let texts: Vec<(String, u64)> = n.texts().map(|(t, s)| (t.to_string(), s)).collect();
        let mut row = n.row();
        let (first, second) = (&texts[0].0, texts.iter().find(|(t, _)| t.len() == texts[0].0.len() && *t != texts[0].0).unwrap().0.clone());
        let at = |row: &[u8], t: &str| row.windows(t.len()).position(|w| w == t.as_bytes()).unwrap();
        let (i, j) = (at(&row, first), at(&row, &second));
        row[i..i + first.len()].copy_from_slice(second.as_bytes());
        row[j..j + second.len()].copy_from_slice(first.as_bytes());
        let check = ecad_file::crc32c(&row[4..]).to_le_bytes();
        row[..4].copy_from_slice(&check);
        Names::of_row(&row).unwrap()
    };
    for (branch, name) in [(BranchId::main_of(PROJECT.0), "main"), (b, "Option B")] {
        std::fs::write(&p, &sound).unwrap();
        let other = forged(&names(&p, branch));
        put(&p, branch, Some(&other.row()));
        let (ok, why) = verified(&p);
        assert!(!ok && why.contains(&format!("{name}: ")), "{name}: {why}");
    }
}

#[test]
fn a_stored_list_reads_back_and_a_cut_or_changed_one_is_refused() {
    let mut n = Names::default();
    let id = format!("{:032x}", compact::ids::join(5, 7));
    let value = serde_json::json!({"a": 1, "bcd": {"a": id}, "": []});
    compact::write(&value, &mut n, 3).unwrap();
    assert_eq!(n.len(), (3, 1));
    let n = n.forked();
    let row = n.row();
    assert_eq!(Names::of_row(&row).unwrap(), n);
    for i in 0..row.len() {
        assert!(Names::of_row(&row[..i]).is_err(), "cut at {i}");
        let mut other = row.clone();
        other[i] ^= 0x10;
        assert!(Names::of_row(&other).is_err(), "changed at {i}");
    }
}
