//! The recovery journal's format: what is written reads back as the file's own transaction records,
//! a torn last frame is the normal crash case, and a damaged, foreign, oversized or diverging
//! journal is refused or cut to its valid prefix, never a panic.

use ecad_file::chain::{self, ChainKind, Hash};
use ecad_file::compact::Names;
use ecad_file::journal::{self, FileHead, Header, JournalError, Writer};
use ecad_file::schema::BranchId;
use ecad_model::*;

use crate::common::*;
use crate::container::files::TempDir;

/// A ledger of the fixture with `n` more lines, one transaction each.
fn ledger(n: usize) -> Ledger {
    let mut f = fixture();
    for i in 0..n {
        let id: ItemId = f.ids.fresh();
        f.commit(
            "LINE",
            vec![Op::AddItem {
                id,
                item: Item::new(
                    f.page,
                    style(f.layer),
                    ItemKind::Primitive(Primitive::Line { a: Pt::new(i as f64, 0.0), b: Pt::new(i as f64, 5.0) }),
                ),
            }],
        );
    }
    f.ledger
}

fn branch() -> [u8; 16] {
    BranchId::main_of(PROJECT.0).0
}

/// The names known after transaction `seq` of `ledger`.
fn names_at(ledger: &Ledger, seq: u64) -> Names {
    let mut names = Names::default();
    for tx in ledger.log().iter().take_while(|t| t.seq <= seq) {
        ecad_file::record::bytes(tx, &mut names).unwrap();
    }
    names
}

/// The chain value after transaction `seq` of `ledger` (from the project's seed).
fn chain_at(ledger: &Ledger, seq: u64) -> Hash {
    let mut prev = chain::seed(ChainKind::Project, PROJECT.0);
    for record in records_of(ledger.log()).iter().take(usize::try_from(seq).unwrap()) {
        prev = chain::tx_hash(&prev, record);
    }
    prev
}

fn head_at(ledger: &Ledger, seq: u64) -> FileHead {
    FileHead { project: PROJECT, branch: branch(), seq, chain: chain_at(ledger, seq), names: names_at(ledger, seq) }
}

/// A journal at `path` continuing `ledger` at `base`, holding every transaction after it.
fn write(path: &std::path::Path, ledger: &Ledger, base: u64) -> Writer {
    let header = Header { project: PROJECT, branch: branch(), base_seq: base, base_chain: chain_at(ledger, base) };
    let mut w = Writer::create(path, &header, names_at(ledger, base)).unwrap();
    w.append(ledger.log()).unwrap();
    w
}

#[test]
fn what_is_written_reads_back_after_the_files_head() {
    let dir = TempDir::new("journal-roundtrip");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(6);
    let head = l.head();
    let w = write(&path, &l, 2);
    assert_eq!(w.head(), head);
    // Saved through 4 after the journal started: only 5.. are offered.
    let r = journal::read(&path, &head_at(&l, 4)).unwrap().unwrap();
    assert_eq!(r.txs, recorded(&l.log()[4..]));
    assert_eq!(r.cut, None);
    // No journal: nothing.
    assert_eq!(journal::read(&dir.path("none.journal"), &head_at(&l, 4)).unwrap(), None);
}

#[test]
fn appending_skips_what_is_written_and_refuses_a_gap() {
    let dir = TempDir::new("journal-append");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(4);
    let mut w = write(&path, &l, 0);
    assert_eq!(w.append(l.log()).unwrap(), 0, "the transactions written already are skipped");
    let more = ledger(6);
    let gap: Vec<Transaction> = more.log().iter().filter(|t| t.seq > l.head() + 1).cloned().collect();
    assert!(matches!(w.append(&gap), Err(JournalError::Gap { .. })));
}

#[test]
fn a_torn_last_frame_ends_the_prefix_without_being_called_damage() {
    let dir = TempDir::new("journal-torn");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(5);
    write(&path, &l, 0);
    let full = std::fs::read(&path).unwrap();
    // Every cut inside the last frame keeps the transactions before it, and never panics.
    let last_start = {
        let shorter = dir.path("b.ecadproj.journal");
        let mut minus: Vec<Transaction> = l.log().to_vec();
        minus.pop();
        let header = Header { project: PROJECT, branch: branch(), base_seq: 0, base_chain: chain_at(&l, 0) };
        Writer::create(&shorter, &header, Names::default()).unwrap().append(&minus).unwrap();
        std::fs::read(&shorter).unwrap().len()
    };
    let head = head_at(&l, 0);
    for end in (last_start..full.len()).step_by(((full.len() - last_start) / 40).max(1)) {
        let r = journal::check(&full[..end], &head).unwrap();
        assert_eq!(r.txs.len() as u64, l.head() - 1, "cut at {end}");
        assert_eq!(r.cut, None, "cut at {end}");
    }
}

#[test]
fn a_damaged_frame_is_cut_with_its_reason() {
    let dir = TempDir::new("journal-flip");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(3);
    write(&path, &l, 0);
    let bytes = std::fs::read(&path).unwrap();
    let header_end = bytes.iter().position(|b| *b == b'\n').unwrap() + 1;
    let head = head_at(&l, 0);
    // A flipped byte anywhere in the frames: a shorter valid prefix with a reason, or the same
    // prefix as torn; never a panic and never a transaction that was not written.
    // About 60 places spread over the frames: every part of a frame is hit.
    for at in (header_end..bytes.len()).step_by(((bytes.len() - header_end) / 60).max(1)) {
        let mut b = bytes.clone();
        b[at] ^= 0x5a;
        let r = journal::check(&b, &head).unwrap();
        assert!((r.txs.len() as u64) < l.head(), "flip at {at}");
        assert_eq!(r.txs, recorded(&l.log()[..r.txs.len()]), "flip at {at}");
    }
}

#[test]
fn a_record_longer_than_the_cap_is_damage() {
    let dir = TempDir::new("journal-long");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(2);
    write(&path, &l, 0);
    let mut b = std::fs::read(&path).unwrap();
    let header_end = b.iter().position(|x| *x == b'\n').unwrap() + 1;
    b[header_end..header_end + 4].copy_from_slice(&(journal::MAX_RECORD + 1).to_le_bytes());
    let r = journal::check(&b, &head_at(&l, 0)).unwrap();
    assert!(r.txs.is_empty());
    assert!(r.cut.unwrap().contains("longer than"));
}

#[test]
fn a_journal_that_does_not_belong_is_refused() {
    let dir = TempDir::new("journal-foreign");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(3);
    write(&path, &l, 1);
    let bytes = std::fs::read(&path).unwrap();
    let head = head_at(&l, 1);
    let cases: Vec<(&str, FileHead, JournalError)> = vec![
        ("another project", FileHead { project: ProjectId(7), ..head.clone() }, JournalError::OtherProject),
        ("another branch", FileHead { branch: [9; 16], ..head.clone() }, JournalError::OtherBranch),
        ("a file older than the journal", FileHead { seq: 0, chain: chain_at(&l, 0), ..head.clone() }, JournalError::Ahead { base: 1, head: 0 }),
        ("another history at the base", FileHead { chain: [3; 32], ..head.clone() }, JournalError::Diverged(1)),
        ("another history later", FileHead { seq: 2, chain: [3; 32], ..head.clone() }, JournalError::Diverged(2)),
    ];
    for (what, file, expected) in cases {
        assert_eq!(journal::check(&bytes, &file).unwrap_err(), expected, "{what}");
    }
    for bad in [&b""[..], b"no header at all", b"ecad-journal/2 x\n", b"ecad-journal/3 x\n", &[0xff; 5000][..]] {
        assert_eq!(journal::check(bad, &head).unwrap_err(), JournalError::Header);
    }
}

#[test]
fn a_journal_larger_than_the_cap_is_refused_unread() {
    let dir = TempDir::new("journal-huge");
    let path = dir.path("a.ecadproj.journal");
    let f = std::fs::File::create(&path).unwrap();
    f.set_len(journal::MAX_JOURNAL + 1).unwrap();
    drop(f);
    let l = ledger(0);
    assert_eq!(journal::read(&path, &head_at(&l, 0)).unwrap_err(), JournalError::TooLarge);
}

#[test]
fn a_journal_whose_work_was_saved_offers_nothing() {
    let dir = TempDir::new("journal-saved");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(3);
    write(&path, &l, 0);
    let r = journal::read(&path, &head_at(&l, l.head())).unwrap().unwrap();
    assert!(r.txs.is_empty());
}

#[test]
fn writing_resumes_after_the_transactions_kept() {
    let dir = TempDir::new("journal-resume");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(5);
    let short: Vec<Transaction> = l.log().iter().filter(|t| t.seq <= 3).cloned().collect();
    let header = Header { project: PROJECT, branch: branch(), base_seq: 0, base_chain: chain_at(&l, 0) };
    Writer::create(&path, &header, Names::default()).unwrap().append(&short).unwrap();
    let r = journal::read(&path, &head_at(&l, 1)).unwrap().unwrap();
    assert_eq!(r.txs.len(), 2);
    // Keep the first of the two, then go on: the second is cut off and written again with the rest.
    let mut w = Writer::resume(&path, &r, 1).unwrap();
    assert_eq!(w.head(), 2);
    w.append(l.log()).unwrap();
    let again = journal::read(&path, &head_at(&l, 1)).unwrap().unwrap();
    assert_eq!(again.txs, recorded(&l.log()[1..]));
}

#[test]
fn a_full_journal_refuses_the_batch_and_keeps_what_it_holds() {
    let dir = TempDir::new("journal-full");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(4);
    let header = Header { project: PROJECT, branch: branch(), base_seq: 0, base_chain: chain_at(&l, 0) };
    let mut w = Writer::create(&path, &header, Names::default()).unwrap();
    w.limit(l.head() - 1);
    let first: Vec<Transaction> = l.log().iter().filter(|t| t.seq < l.head()).cloned().collect();
    w.append(&first).unwrap();
    let before = std::fs::read(&path).unwrap();
    assert_eq!(w.append(l.log()), Err(JournalError::Full));
    assert_eq!(std::fs::read(&path).unwrap(), before, "nothing of the refused batch is written, nothing before it is lost");
    assert_eq!(w.head(), l.head() - 1);
    let r = journal::read(&path, &head_at(&l, 0)).unwrap().unwrap();
    assert_eq!(r.txs.len() as u64, l.head() - 1);
}

#[test]
fn reopening_after_a_failed_write_goes_on_after_what_was_confirmed() {
    let dir = TempDir::new("journal-reopen");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(4);
    let header = Header { project: PROJECT, branch: branch(), base_seq: 0, base_chain: chain_at(&l, 0) };
    let mut w = Writer::create(&path, &header, Names::default()).unwrap();
    let first: Vec<Transaction> = l.log().iter().filter(|t| t.seq <= 2).cloned().collect();
    w.append(&first).unwrap();
    // Part of a write that failed reached the file.
    let mut bytes = std::fs::read(&path).unwrap();
    bytes.extend_from_slice(&[7; 23]);
    std::fs::write(&path, &bytes).unwrap();
    w.reopen().unwrap();
    w.append(l.log()).unwrap();
    let r = journal::read(&path, &head_at(&l, 0)).unwrap().unwrap();
    assert_eq!(r.txs, recorded(l.log()), "every transaction once, nothing lost");
    assert_eq!(r.cut, None);
}

/// What was written and not flushed is the operating system's: the power can go with any part of it on the disk.
#[test]
fn whatever_part_of_an_unflushed_tail_reached_the_disk_the_flushed_changes_read_back() {
    let dir = TempDir::new("journal-power");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(6);
    let header = Header { project: PROJECT, branch: branch(), base_seq: 0, base_chain: chain_at(&l, 0) };
    let mut w = Writer::create(&path, &header, Names::default()).unwrap();
    let first: Vec<Transaction> = l.log().iter().filter(|t| t.seq <= 2).cloned().collect();
    w.append(&first).unwrap();
    let flushed = usize::try_from(w.written_bytes()).unwrap();
    for t in l.log().iter().filter(|t| t.seq > 2) {
        w.write(std::slice::from_ref(t)).unwrap();
    }
    let whole = std::fs::read(&path).unwrap();
    let from = head_at(&l, 0);
    let log = recorded(l.log());
    let read = |b: &[u8]| {
        let r = journal::check(b, &from).unwrap();
        assert!(r.txs.len() >= 2 && log.starts_with(&r.txs), "a run from the first, with all that was flushed");
        r.cut
    };
    for at in (flushed..whole.len()).step_by(41) {
        // Shorter, or as long with zeros for what never came.
        assert_eq!(read(&whole[..at]), None, "cut at {at}");
        let mut zeros = whole.clone();
        zeros[at..].fill(0);
        zeros.extend_from_slice(&[0; 8]);
        assert_eq!(read(&zeros), None, "zeros from {at}");
        // A later part came, an earlier one did not.
        let mut hole = whole.clone();
        hole[at..(at + 100).min(whole.len() - 1)].fill(0);
        read(&hole);
    }
    std::fs::write(&path, vec![0; whole.len()]).unwrap();
    assert_eq!(journal::read(&path, &from).unwrap(), None, "nothing of it came");
}

#[test]
fn a_journal_opened_again_after_a_failed_flush_has_every_change_until_they_are_written_again() {
    let dir = TempDir::new("journal-again");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(4);
    let header = Header { project: PROJECT, branch: branch(), base_seq: 0, base_chain: chain_at(&l, 0) };
    let mut w = Writer::create(&path, &header, Names::default()).unwrap();
    w.write(l.log()).unwrap();
    assert!(w.flush().is_some());
    let whole = std::fs::read(&path).unwrap();
    w.reopen().unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), whole);
    assert_eq!(w.head(), 0, "all of it is to be written again");
    w.append(l.log()).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), whole);
    assert!(w.flush().is_none());
}

#[test]
fn a_damaged_length_before_the_last_frame_is_damage_not_a_torn_end() {
    let dir = TempDir::new("journal-length");
    let path = dir.path("a.ecadproj.journal");
    let l = ledger(3);
    write(&path, &l, 0);
    let mut b = std::fs::read(&path).unwrap();
    let header_end = b.iter().position(|x| *x == b'\n').unwrap() + 1;
    // The first frame's length now reaches past the end of the journal.
    let len = u32::from_le_bytes(b[header_end..header_end + 4].try_into().unwrap());
    let longer = len + b.len() as u32;
    b[header_end..header_end + 4].copy_from_slice(&longer.to_le_bytes());
    let r = journal::check(&b, &head_at(&l, 0)).unwrap();
    assert!(r.txs.is_empty());
    assert!(r.cut.as_deref().is_some_and(|c| c.contains("length is damaged")), "{:?}", r.cut);
}
