//! A damaged file opens read-only at the newest state that can be proved ([`ecad_file::Project::open_sound`]).
//!
//! One project file, damaged in one place at a time: a byte inside a row (the record says it is wrong) and the whole
//! 4 KiB page the row is on (the storage engine stops, or loses its neighbours too). Whatever is damaged: no panic, the
//! file's bytes are as they were, the state shown is the project's true state at that number of changes, and Save As
//! makes a file that verifies and holds that state.

use std::path::{Path, PathBuf};

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::disk::{DiskError, DiskProject, OpenFailure, OpenedDisk};
use ecad_file::schema::{BranchId, RowKind};
use ecad_file::{OpenError, Project, Store};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::*;
use ecad_store::dev::power::Rng;

/// The page size of the storage engine.
const PAGE: usize = 4096;

/// How one place is damaged.
#[derive(Debug, Clone, Copy, PartialEq)]
enum How {
    /// One byte of the row's value.
    Byte,
    /// Every byte of the page the row is on.
    Page,
}

/// `n` text-free line edits, one transaction each.
fn lines(f: &mut Fixture, n: usize) {
    for i in 0..n {
        let id: ItemId = f.ids.fresh();
        let kind = ItemKind::Primitive(Primitive::Line { a: Pt::new(i as f64, 0.0), b: Pt::new(i as f64, 7.5) });
        let item = Item::new(f.page, style(f.layer), kind);
        f.commit("LINE", vec![Op::AddItem { id, item }]);
    }
}

/// The bytes of a picture of the size a photo has: they have pages of their own, as the fixture's few bytes have not.
fn photo_bytes() -> Vec<u8> {
    (0..60_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8).collect()
}

fn photo(f: &mut Fixture) {
    let bytes = photo_bytes();
    let hash = ecad_model::objects::image::AssetHash(ecad_file::schema::asset_hash(&bytes));
    let image =
        Image { name: "Photo".parse().unwrap(), hash, bytes: bytes.len() as u64, ..f.ledger.document().images().values().next().unwrap().clone() };
    f.ledger.keep_asset(hash, ecad_model::objects::underlay::Asset { media: "image/jpeg".into(), bytes: bytes.into() });
    let id = f.ids.fresh();
    f.commit("Add image", vec![Op::CreateImage { id, image: Box::new(image) }]);
}

/// The sound file, and the project it holds with its whole history in memory: saved in slices, so it has several
/// automatic snapshots, a named version and steps after the last snapshot.
fn sound(dir: &TempDir) -> (Vec<u8>, Ledger) {
    let p = dir.path("sound.ecadproj");
    let mut f = fixture();
    let (mut project, _) = Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, 40).unwrap();
    for round in 0..4 {
        lines(&mut f, 41);
        if round == 1 {
            let (at, name) = (f.ledger.head(), PointName::version("Before the change").unwrap());
            f.commit("Name", vec![Op::NameVersion { name, at, description: None }]);
        }
        project.save(&mut f.ledger).unwrap();
    }
    photo(&mut f);
    lines(&mut f, 35);
    project.save(&mut f.ledger).unwrap();
    drop(project);
    Store::open(&p, true).unwrap().compact().unwrap();
    let truth = Ledger::replay(f.ledger.log().to_vec(), SEED).unwrap();
    (std::fs::read(&p).unwrap(), truth)
}

/// `bytes` with every copy of the stored value `row` damaged, a byte in its middle.
fn damage(bytes: &[u8], row: &[u8], how: How) -> Vec<u8> {
    damage_at(bytes, row, row.len() / 2, how)
}

/// [`damage`], the byte `inside` the row.
fn damage_at(bytes: &[u8], row: &[u8], inside: usize, how: How) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let mut found = 0;
    let needle = &row[..row.len().min(64)];
    for at in (0..bytes.len() - row.len()).filter(|at| bytes[*at..].starts_with(needle)) {
        found += 1;
        match how {
            How::Byte => out[at + inside] ^= 0x10,
            How::Page => out[at / PAGE * PAGE..][..PAGE].fill(0),
        }
    }
    assert!(found > 0, "the row is in the file");
    out
}

/// The stored value of the first row `is` says yes to.
fn row(bytes: &[u8], is: impl Fn(&str, &[u8]) -> bool) -> Vec<u8> {
    let mut found = None;
    let store = Store::from_bytes(bytes.to_vec()).unwrap();
    let each = |table: &str, k: &[u8], v: &[u8]| {
        if found.is_none() && is(table, k) {
            found = Some(v.to_vec());
        }
        Ok(())
    };
    store.reader().unwrap().raw_rows(each).unwrap();
    found.unwrap()
}

/// The stored value of the row that holds step `seq` of `branch`.
fn step_row(bytes: &[u8], branch: BranchId, seq: u64) -> Vec<u8> {
    Store::from_bytes(bytes.to_vec()).unwrap().reader().unwrap().step_rows(branch, seq..=seq).unwrap().remove(0).1
}

fn open(p: &Path) -> std::result::Result<OpenedDisk, DiskError> {
    DiskProject::open(p, SEED, WRITER)
}

/// Open the damaged `bytes` for writing and for reading only and judge both; what opening for writing gave.
fn judge(dir: &TempDir, name: &str, bytes: &[u8], truth: &Ledger) -> Option<ecad_file::Report> {
    let p = dir.path(&format!("{name}.ecadproj"));
    std::fs::write(&p, bytes).unwrap();
    let reading = DiskProject::open_read_only(&p, SEED, WRITER).map(|o| (o.report.clone(), o.ledger.document().clone()));
    let mut o = match open(&p) {
        Ok(o) => o,
        Err(e) => {
            assert!(matches!(e, DiskError::Open { error: OpenFailure::Project(OpenError::NothingSound(_)), .. }), "{name}: {e}");
            assert!(reading.is_err(), "{name}: an agent is refused what a person is");
            assert!(std::fs::read(&p).unwrap() == bytes, "{name}: the damaged file was written to");
            return None;
        }
    };
    let (seen, doc) = reading.unwrap();
    assert_eq!((&seen, &doc), (&o.report, o.ledger.document()), "{name}: an agent sees what a person sees");
    let at = o.report.verified_seq;
    assert_eq!(o.ledger.head(), at, "{name}");
    assert!(o.ledger.document() == &truth.state_at(at).unwrap(), "{name}: the state shown is not the project's at {at}");
    if o.report.damage.is_none() {
        // Nothing the project needs was hit: the whole of it is there.
        assert_eq!(at, truth.head(), "{name}");
        return Some(o.report);
    }
    let shown = o.report.shown.clone().unwrap();
    assert!(shown.missing.is_none_or(|n| n == truth.head() - at), "{name}: {shown:?}");
    assert_eq!(shown.time_ms, truth.transaction(at).unwrap().time_ms, "{name}: when its last change was made");
    assert!(o.project.read_only().is_some() && o.project.save(&mut o.ledger).is_err(), "{name}: nothing is saved into it");

    let copy: PathBuf = dir.path(&format!("{name}-copy.ecadproj"));
    let before = o.ledger.document().clone();
    o.project.save_as(&copy, &mut o.ledger, Some(1), WRITER).unwrap();
    let kept = o.ledger.document().clone();
    drop(o);
    let check = ecad_file::verify::verify(&Store::open(&copy, false).unwrap());
    assert!(check.ok, "{name}: {:?}", check.lines);
    let again = open(&copy).unwrap();
    assert!(again.report.damage.is_none() && again.project.read_only().is_none(), "{name}: {:?}", again.report);
    assert!(again.ledger.document() == &kept, "{name}: the new file holds what was shown");
    if seen.lost_underlays.is_empty() {
        // Without a history to copy, the new file has one step, and no named version of steps it does not hold.
        let but_versions = again.ledger.head() == 1 && ecad_model::document::diff::ops_between(&before, &kept, &|_| true).is_empty();
        assert!(kept == before || but_versions, "{name}: Save As kept everything shown");
    }
    assert!(std::fs::read(&p).unwrap() == bytes, "{name}: the damaged file was written to");
    Some(seen)
}

#[test]
fn one_damaged_place_costs_no_more_than_it_must() {
    let dir = TempDir::in_memory("salvage");
    let (bytes, truth) = sound(&dir);
    let main = BranchId::main_of(PROJECT.0);
    let head = truth.head();
    let store = Store::from_bytes(bytes.clone()).unwrap();
    let r = store.reader().unwrap();
    let newest = r.auto_at_or_before(main, u64::MAX).unwrap().unwrap();
    let older = r.versions(main, RowKind::Auto).unwrap().iter().rev().nth(1).unwrap().point.seq;
    assert!(older > 0 && newest.point.seq < head, "two snapshots and steps after them");
    let chunk = ecad_file::chain::parse_hex(newest.chunks.iter().find(|(k, _)| k.starts_with("page:")).unwrap().1).unwrap();
    let tx = |seq: u64| step_row(&bytes, main, seq);
    let drawing = truth.document().underlays().values().next().unwrap().dxf;
    let picture = ecad_file::schema::asset_hash(&photo_bytes());
    let judged = |what: &str, row: Vec<u8>, how: How| {
        let name = format!("{what}-{how:?}").to_lowercase();
        judge(&dir, &name, &damage(&bytes, &row, how), &truth).unwrap_or_else(|| panic!("{name}: refused"))
    };
    for how in [How::Byte, How::Page] {
        // A part of the newest snapshot: the one before it and the steps after that give the same drawing.
        let o = judged("chunk", row(&bytes, |t, k| t == "chunks" && k == chunk), how);
        assert!(o.damage.is_some() && o.lost_underlays.is_empty(), "{o:?}");
        assert_eq!((o.verified_seq, o.shown.as_ref().unwrap().missing), (head, Some(0)), "{o:?}");
        // A step before the newest snapshot: undo stops there, the drawing does not. A byte of it is found beside the
        // open project (`HistoryCheck`); a page that stops the engine may be.
        let o = judged("middle", tx(older - 30), how);
        assert_eq!(o.verified_seq, head, "{o:?}");
        // The last step, or the page it is on.
        let o = judged("last", tx(head), how);
        let shown = o.shown.clone().unwrap();
        assert!(o.verified_seq < head && o.verified_seq >= newest.point.seq, "{o:?}");
        assert!(how == How::Page || shown.missing == Some(1), "{o:?}");
        // The row of the branch says only where it ends.
        let o = judged("branch", row(&bytes, |t, k| t == "branches" && k == main.0), how);
        assert_eq!(o.verified_seq, head, "{o:?}");
        // The names its steps are read with: each is in the step that used it first.
        let o = judged("names", row(&bytes, |t, k| t == "names" && k == main.0), how);
        assert_eq!(o.verified_seq, head, "{o:?}");
        // An underlay's kept drawing: everything else is there, and it is named.
        let o = judged("asset", row(&bytes, |t, k| t == "assets" && k == drawing.0), how);
        assert_eq!(o.verified_seq, head, "{o:?}");
        assert_eq!(o.lost_underlays, ["1"], "{o:?}");
        // A picture's bytes: they are read when it is shown, so nothing here is lost and the file stays writable. Library ▸
        // Images and Checks name it (`ecad-engine`, `images::commands`). Its first page has its place in the file too, so
        // without that page nothing can be written, and it is named at once.
        let whole = row(&bytes, |t, k| t == "assets" && k == picture);
        for (what, part, stops) in [("image", &whole[..], how == How::Page), ("image-inside", &whole[2 * PAGE..], false)] {
            let o = judged(what, part.to_vec(), how);
            assert_eq!(o.verified_seq, head, "{o:?}");
            assert_eq!(o.damage.is_some(), stops, "{what} {how:?}: {o:?}");
            assert_eq!(o.lost_pictures, if stops { vec!["Photo"] } else { vec![] }, "{what} {how:?}: {o:?}");
            assert!(o.lost_underlays.is_empty(), "{o:?}");
        }
    }
    // A named version that lost a part has it made again from its steps, so Save As keeps the version.
    let versions = r.versions(main, RowKind::VERSION).unwrap();
    let named = versions.iter().max_by_key(|v| v.point.seq).unwrap();
    let part = named.chunks.iter().find(|(k, h)| k.starts_with("page:") && newest.chunks.get(*k) != Some(h)).unwrap().1;
    let part = ecad_file::chain::parse_hex(part).unwrap();
    let twice = damage(&damage(&bytes, &tx(head), How::Byte), &row(&bytes, |t, k| t == "chunks" && k == part), How::Byte);
    judge(&dir, "named", &twice, &truth).unwrap();
    let copy = Store::open(&dir.path("named-copy.ecadproj"), false).unwrap();
    assert_eq!(copy.reader().unwrap().versions(main, RowKind::VERSION).unwrap(), versions);
}

/// A rescued file that lost a part view of the panel says so and keeps the panel's record and the other views, with its
/// history (the last step damaged) and without it (an earlier step damaged).
#[test]
fn a_lost_part_view_is_counted_and_the_other_views_are_kept() {
    let dir = TempDir::new("salvage-views");
    let (bytes, truth) = sound(&dir);
    let main = BranchId::main_of(PROJECT.0);
    let [device, plate, door] = [DEVICE_VIEW, PLATE_VIEW, DOOR_VIEW].map(ecad_file::schema::asset_hash);
    let view = row(&bytes, |t, k| t == "assets" && k == device);
    // Inside its bytes: the media type comes first in the row, and no hash covers it.
    let without_view = damage_at(&bytes, &view, view.len() - 3, How::Byte);
    // By itself it is not looked for: the project opens for writing.
    let o = judge(&dir, "view", &without_view, &truth).unwrap();
    assert!(o.damage.is_none(), "{o:?}");
    for (name, seq, steps_kept) in [("view-last", truth.head(), true), ("view-middle", truth.head() - 60, false)] {
        let step = step_row(&bytes, main, seq);
        let damaged = damage(&without_view, &step, How::Byte);
        let p = dir.path(&format!("{name}.ecadproj"));
        let copy = dir.path(&format!("{name}-copy.ecadproj"));
        std::fs::write(&p, &damaged).unwrap();
        let mut o = open(&p).unwrap();
        // A damaged step before the snapshot is found beside the open project.
        if steps_kept {
            assert_eq!(o.report.lost_views, 1, "{name}: {:?}", o.report);
            assert!(
                o.report.damaged_sentence(|t| t.to_string()).is_some_and(|s| s.contains("A part view of a panel from 3D is lost")),
                "{name}: {:?}",
                o.report
            );
        } else {
            o.project.refuse_damaged_history();
        }
        let shown = o.ledger.document().clone();
        o.project.save_as(&copy, &mut o.ledger, Some(1), WRITER).unwrap();
        drop(o);
        let again = open(&copy).unwrap();
        assert!(again.project.read_only().is_none(), "{name}: {:?}", again.report);
        assert_eq!(again.ledger.head() > 1, steps_kept, "{name}");
        let (a, b) = (again.ledger.document(), &shown);
        assert_eq!((a.enclosures(), a.panel_items(), a.representations()), (b.enclosures(), b.panel_items(), b.representations()), "{name}");
        let has = |hash| again.project.project().has_asset(&AssetHash(hash)).unwrap();
        assert_eq!([has(device), has(plate), has(door)], [false, true, true], "{name}");
    }
}

/// A rescue keeps a file stored packed and one stored as it is, and leaves out the one whose own bytes are damaged.
#[test]
fn a_rescue_reads_packed_and_raw_assets() {
    let dir = TempDir::new("salvage-forms");
    let (bytes, truth) = sound(&dir);
    let p = dir.path("forms.ecadproj");
    std::fs::write(&p, bytes).unwrap();
    let dxf = DXF.repeat(8);
    let picture: Vec<u8> = photo_bytes().into_iter().take(900).collect();
    let store = Store::open(&p, true).unwrap();
    let mut w = store.writer().unwrap();
    let (packed, _) = w.put_asset("image/vnd.dxf", &dxf).unwrap();
    let (raw, _) = w.put_asset("image/png", &picture).unwrap();
    w.commit().unwrap();
    drop(store);
    let bytes = std::fs::read(&p).unwrap();
    let asset = |hash| row(&bytes, |t, k| t == "assets" && k == hash);
    assert_eq!([asset(packed)[0], asset(raw)[0]], [ecad_file::pack::ZSTD, ecad_file::pack::RAW]);

    let damaged = damage(&bytes, &step_row(&bytes, BranchId::main_of(PROJECT.0), truth.head()), How::Byte);
    for (name, lost) in [("none", None), ("packed", Some(packed)), ("raw", Some(raw))] {
        std::fs::write(&p, lost.map_or_else(|| damaged.clone(), |hash| damage(&damaged, &asset(hash), How::Byte))).unwrap();
        let o = open(&p).unwrap();
        assert!(o.report.damage.is_some(), "{name}: {:?}", o.report);
        let r = o.project.project().store().reader().unwrap();
        for (hash, media, bytes) in [(packed, "image/vnd.dxf", &dxf), (raw, "image/png", &picture)] {
            let kept = (lost != Some(hash)).then(|| (media.to_string(), bytes.clone()));
            assert_eq!(r.asset(&hash).unwrap(), kept, "{name}: {media}");
        }
    }
}

#[test]
fn a_damaged_page_anywhere_gives_a_true_state_or_a_refusal() {
    let dir = TempDir::in_memory("salvage-pages");
    let (bytes, truth) = sound(&dir);
    let mut rng = Rng::new(0xF112);
    let (mut shown, mut refused) = (0, 0);
    for i in 0..12 {
        let page = 1 + rng.below((bytes.len() / PAGE) as u64 - 1) as usize;
        let mut b = bytes.clone();
        b[page * PAGE..][..PAGE].fill(0);
        match judge(&dir, &format!("page{i}-{page}"), &b, &truth) {
            Some(_) => shown += 1,
            None => refused += 1,
        }
    }
    assert!(shown > refused, "{shown} shown, {refused} refused");
}

/// Whatever page is damaged, a file that opens for writing takes the next change, named version and picture. One that
/// would not is read-only from the start, says so, and Save As makes a sound copy of it.
#[test]
fn a_file_that_opens_for_writing_can_be_written() {
    let dir = TempDir::in_memory("salvage-writes");
    let (bytes, truth) = sound(&dir);
    let p = dir.path("damaged.ecadproj");
    let (mut written, mut refused) = (0, Vec::new());
    for page in 1..bytes.len() / PAGE {
        let mut b = bytes.clone();
        b[page * PAGE..][..PAGE].fill(0);
        std::fs::write(&p, &b).unwrap();
        let Ok(mut o) = open(&p) else { continue };
        if o.project.read_only().is_some() {
            let at = o.report.verified_seq;
            assert!(o.report.shown.is_some() && o.ledger.document() == &truth.state_at(at).unwrap(), "page {page}");
            refused.push((page, b));
            continue;
        }
        let mut f = fixture();
        f.ledger = o.ledger;
        f.ids = IdAllocator::seeded_after(page as u64, u128::from(truth.head()));
        lines(&mut f, 3);
        let name = PointName::version("After the damage").unwrap();
        let at = f.ledger.head();
        f.commit("Name", vec![Op::NameVersion { name, at, description: None }]);
        o.project.save(&mut f.ledger).unwrap_or_else(|e| panic!("page {page} opened for writing: {e}"));
        written += 1;
    }
    assert!(written > 0 && !refused.is_empty(), "{written} written, {} read-only", refused.len());
    for (page, b) in refused.iter().step_by(refused.len().div_ceil(8)) {
        judge(&dir, &format!("refused-{page}"), b, &truth).unwrap();
    }
}

/// Damage found after the file was opened costs the history only when what is left does not prove the drawing.
#[test]
fn save_as_after_damage_found_late_keeps_a_history_that_still_proves_the_drawing() {
    let dir = TempDir::in_memory("salvage-late");
    let (bytes, truth) = sound(&dir);
    let (p, copy) = (dir.path("late.ecadproj"), dir.path("late-copy.ecadproj"));
    std::fs::write(&p, &bytes).unwrap();
    let mut o = open(&p).unwrap();
    o.project.refuse_damaged_history();
    o.project.save_as(&copy, &mut o.ledger, Some(1), WRITER).unwrap();
    drop(o);
    let o = open(&copy).unwrap();
    assert_eq!((o.ledger.head(), o.ledger.document()), (truth.head(), truth.document()));
    assert!(o.project.read_only().is_none());
}

#[test]
fn a_damaged_file_that_was_not_closed_cleanly_is_not_repaired_in_place() {
    let dir = TempDir::in_memory("salvage-unclean");
    let p = dir.path("open.ecadproj");
    let mut f = fixture();
    let (mut project, _) = Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, 40).unwrap();
    lines(&mut f, 35);
    project.save(&mut f.ledger).unwrap();
    // As the disk has it when the program is killed here.
    let bytes = std::fs::read(&p).unwrap();
    let truth = Ledger::replay(f.ledger.log().to_vec(), SEED).unwrap();
    drop(project);
    let killed = dir.path("killed.ecadproj");
    std::fs::write(&killed, &bytes).unwrap();
    assert!(Store::open_as_is(&killed).is_err(), "the engine wants to repair it");
    let key = ecad_file::schema::tx_key(BranchId::main_of(PROJECT.0), truth.head());
    let last = row(&bytes, |t, k| t == "transactions" && k == key);
    let o = judge(&dir, "unclean", &damage(&bytes, &last, How::Byte), &truth).unwrap();
    assert_eq!(o.shown.unwrap().missing, Some(1));
    // The same file undamaged is repaired and written, as ever.
    let o = open(&killed).unwrap();
    assert!(o.report.damage.is_none() && o.project.read_only().is_none(), "{:?}", o.report);
}

#[test]
fn another_branch_is_shown_only_when_the_one_shown_last_is_lost_and_is_named() {
    let dir = TempDir::in_memory("salvage-branch");
    let p = dir.path("branches.ecadproj");
    let mut f = fixture();
    let (mut project, _) = Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, 40).unwrap();
    let (on_main, seq) = (f.ledger.document().clone(), f.ledger.head());
    let (side, _) = project.create_branch(ecad_store::random_u128(), "Trial", project.branch(), seq, Some(1), None).unwrap();
    (f.ledger, _) = project.switch_to(&f.ledger, side, SEED).unwrap();
    // The first save of a branch writes a snapshot; the second is a step after it.
    for n in [3, 1] {
        lines(&mut f, n);
        project.save(&mut f.ledger).unwrap();
    }
    let on_side = f.ledger.document().clone();
    drop((project, f));
    Store::open(&p, true).unwrap().compact().unwrap();
    let bytes = std::fs::read(&p).unwrap();
    let shown = |name: &str, bytes: &[u8]| {
        let p = dir.path(name);
        std::fs::write(&p, bytes).unwrap();
        let o = open(&p).unwrap();
        (o.ledger.document().clone(), o.report.damaged_sentence(|t| t.to_string()).unwrap())
    };
    // Its last step is lost: it is still the branch shown.
    let step = |seq: u64| row(&bytes, |t, k| t == "transactions" && k == ecad_file::schema::tx_key(side, seq));
    let (doc, said) = shown("step.ecadproj", &damage(&bytes, &step(4), How::Byte));
    assert!(
        doc != on_side && doc != on_main && said.contains("this is the project as it was on") && said.contains("without the change after it"),
        "{said}"
    );
    // Its row is lost: main is shown, and the person is told.
    let its = row(&bytes, |t, k| t == "branches" && k == side.0);
    let (doc, said) = shown("row.ecadproj", &damage_at(&bytes, &its, 0, How::Byte));
    assert!(doc == on_main && said.contains("cannot be read, so this is branch \"main\""), "{said}");
}

#[test]
fn a_file_with_nothing_left_is_refused_in_words_that_say_what_to_do() {
    let dir = TempDir::in_memory("salvage-nothing");
    let (mut bytes, truth) = sound(&dir);
    // Cut short, as by a copy that did not finish: whatever the engine says of it.
    for eighth in 1..8 {
        judge(&dir, &format!("cut-{eighth}"), &bytes[..bytes.len() / 8 * eighth], &truth);
    }
    bytes[PAGE..].fill(0);
    assert!(judge(&dir, "gone", &bytes, &truth).is_none());
    let e = open(&dir.path("gone.ecadproj")).unwrap_err().to_string();
    assert!(e.contains("it was left as it is") && e.contains("Open a copy of it instead"), "{e}");
}
