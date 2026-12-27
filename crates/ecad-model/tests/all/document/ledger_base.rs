//! A ledger opened from a snapshot: it behaves exactly like one replayed from the root,
//! and reads transactions before its base only when undo, redo or `state_at` reach them.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ecad_model::{
    Author, Base, BranchPoint, Document, History, Layer, LayerId, Ledger, ModelError, ObjectRef, Op, Page, PageId, Passes, RecordedTx, StepPoint,
    Transaction, TxId, TxKind,
};

/// The full log, counting reads.
#[derive(Debug)]
struct Store {
    log: Vec<Transaction>,
    reads: AtomicUsize,
    fail: Mutex<bool>,
}

impl History for Store {
    fn transaction(&self, seq: u64) -> ecad_model::Result<RecordedTx> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        if *self.fail.lock().map_err(|_| ModelError::CorruptLog("poisoned".into()))? {
            return Err(ModelError::CorruptLog("store unreadable".into()));
        }
        self.log.get(seq as usize - 1).cloned().map(Into::into).ok_or(ModelError::CorruptLog(format!("no {seq}")))
    }

    fn state_at(&self, seq: u64) -> ecad_model::Result<Document> {
        Ok(Ledger::replay(self.log[..seq as usize].to_vec(), 0)?.document().clone())
    }
}

fn page(n: u128) -> Op {
    Op::AddPage { id: PageId(n), page: Page::titled(n.to_string()).unwrap(), index: 0 }
}

/// Ten pages added one by one, two undone, one redone, then one more edit and one undo.
fn full() -> Ledger {
    let mut l = Ledger::new(1);
    l.commit(Author::User, "layer", vec![Op::AddLayer { id: LayerId(99), layer: Layer { name: "0".parse().unwrap() } }]).unwrap();
    for n in 1..=10 {
        l.commit(Author::User, &format!("page {n}"), vec![page(n)]).unwrap();
    }
    l.undo(Author::User).unwrap();
    l.undo(Author::User).unwrap();
    l.redo(Author::User).unwrap();
    l
}

fn based(l: &Ledger, at: u64) -> (Ledger, Arc<Store>) {
    based_capped(l, at, usize::MAX)
}

/// A ledger from the snapshot at `at` that recorded only the top `cap` entries of each stack.
fn based_capped(l: &Ledger, at: u64, cap: usize) -> (Ledger, Arc<Store>) {
    let store = Arc::new(Store { log: l.log().to_vec(), reads: AtomicUsize::new(0), fail: Mutex::new(false) });
    let prefix = Ledger::replay(l.log()[..at as usize].to_vec(), 0).unwrap();
    let (undo, redo) = prefix.stacks();
    let top = |s: Vec<(u64, TxId)>| {
        let hidden = s.len().saturating_sub(cap);
        (s[hidden..].to_vec(), hidden as u64)
    };
    let ((undo, undo_hidden), (redo, redo_hidden)) = (top(undo), top(redo));
    let base = Base {
        seq: at,
        doc: prefix.document().clone(),
        undo,
        redo,
        undo_hidden,
        redo_hidden,
        // Read back 1 024 at a time, as written by this build (the record keeps `cap` of them).
        stack_cap: 1_024,
        history: store.clone(),
    };
    let (b, failure) = Ledger::from_base(base, l.log()[at as usize..].iter().cloned().map(Into::into).collect(), 1).unwrap();
    assert!(failure.is_none(), "{failure:?}");
    (b, store)
}

#[test]
fn a_ledger_from_any_snapshot_matches_the_replayed_one_step_for_step() {
    let reference = full();
    for at in 0..=reference.head() {
        let (mut b, store) = based(&reference, at);
        let mut r = reference.clone();
        assert_eq!(b.head(), r.head());
        assert_eq!(b.document(), r.document(), "at {at}");
        assert_eq!(b.stacks(), r.stacks(), "at {at}");
        assert!(!b.is_unsaved());
        // Only stack tops are read: two, plus one per tail step that exposes another.
        assert!(store.reads.load(Ordering::SeqCst) as u64 <= 2 + (r.head() - at));
        // Undo all the way back, then redo all the way forward: the same documents.
        loop {
            let (x, y) = (b.undo(Author::User), r.undo(Author::User));
            assert_eq!(x.is_ok(), y.is_ok(), "at {at}");
            assert_eq!(b.document(), r.document(), "at {at}");
            assert_eq!(b.undo_label(), r.undo_label());
            if x.is_err() {
                break;
            }
        }
        while b.redo(Author::User).is_ok() {
            r.redo(Author::User).unwrap();
            assert_eq!(b.document(), r.document());
        }
        assert!(r.redo(Author::User).is_err());
        for seq in 0..=b.head() {
            assert_eq!(b.state_at(seq).unwrap(), r.state_at(seq).unwrap(), "state_at {seq} from base {at}");
        }
        assert!(b.replay_matches().unwrap());
    }
}

#[test]
fn an_unreadable_history_refuses_undo_past_the_base_and_changes_nothing() {
    let reference = full();
    let (mut b, store) = based(&reference, reference.head());
    // Undo inside what is resident works; reaching an unread step needs the store.
    *store.fail.lock().unwrap() = true;
    let mut ok = 0;
    loop {
        let before = (b.head(), b.document().clone());
        match b.undo(Author::User) {
            Ok(_) => ok += 1,
            Err(e) => {
                assert!(matches!(e, ModelError::CorruptLog(_)), "{e}");
                assert_eq!((b.head(), b.document().clone()), before, "a refused undo changes nothing");
                break;
            }
        }
    }
    assert!(ok >= 1, "the resident top undoes without the store");
    *store.fail.lock().unwrap() = false;
    b.undo(Author::User).unwrap();
}

#[test]
fn inconsistent_snapshot_stacks_are_refused() {
    let reference = full();
    let store = Arc::new(Store { log: reference.log().to_vec(), reads: AtomicUsize::new(0), fail: Mutex::new(false) });
    let (undo, _) = reference.stacks();
    let bad = Base { seq: 3, doc: Document::default(), undo, redo: vec![], undo_hidden: 0, redo_hidden: 0, stack_cap: 0, history: store };
    assert!(matches!(Ledger::from_base(bad, vec![], 1), Err(ModelError::CorruptLog(_))));
}

/// A crafted snapshot whose stack counts exceed its history (up to `u64::MAX`), or that has
/// entries below its stacks but no cap, is refused: never an overflow, allocation or long loop.
#[test]
fn snapshot_stacks_deeper_than_the_history_are_refused() {
    let reference = full();
    let at = reference.head();
    let (undo, redo) = reference.stacks();
    let store = Arc::new(Store { log: reference.log().to_vec(), reads: AtomicUsize::new(0), fail: Mutex::new(false) });
    let crafted = |undo_hidden: u64, redo_hidden: u64, stack_cap: u64| Base {
        seq: at,
        doc: reference.document().clone(),
        undo: undo.clone(),
        redo: redo.clone(),
        undo_hidden,
        redo_hidden,
        stack_cap,
        history: store.clone(),
    };
    for (uh, rh, cap) in [(u64::MAX, 0, 1_024), (0, u64::MAX, 1_024), (at, 0, 1_024), (0, at, 3), (1, 0, 0)] {
        let r = Ledger::from_base(crafted(uh, rh, cap), vec![], 1);
        assert!(matches!(r, Err(ModelError::CorruptLog(_))), "hidden {uh}/{rh}, cap {cap}: {:?}", r.err());
    }
    assert!(Ledger::from_base(crafted(0, 0, 0), vec![], 1).is_ok(), "whole stacks need no cap");
}

/// A snapshot records only the top of each stack. Undo and redo below it read the
/// whole stacks from the history once, and then behave exactly as a replayed ledger.
#[test]
fn stacks_cut_at_the_snapshot_are_read_whole_once_when_undo_goes_below_them() {
    let mut reference = full();
    // More edits than the cut, some undone and redone, so both stacks are deep.
    for n in 20..40 {
        reference.commit(Author::User, &format!("page {n}"), vec![page(n)]).unwrap();
    }
    for _ in 0..12 {
        reference.undo(Author::User).unwrap();
    }
    reference.redo(Author::User).unwrap();
    for (at, cap) in [(reference.head(), 0), (reference.head(), 3), (reference.head() - 5, 2), (20, 1)] {
        let (mut b, store) = based_capped(&reference, at, cap);
        let mut r = reference.clone();
        assert_eq!(b.document(), r.document(), "at {at}, cap {cap}");
        assert_eq!(b.stack_depths(), (r.stacks().0.len() as u64, r.stacks().1.len() as u64), "at {at}, cap {cap}");
        // Redo to the end, then undo to the beginning: every step as the replayed ledger.
        while r.redo(Author::User).is_ok() {
            b.redo(Author::User).unwrap();
            assert_eq!(b.document(), r.document(), "redo, at {at}, cap {cap}");
        }
        assert!(b.redo(Author::User).is_err());
        loop {
            let (x, y) = (b.undo(Author::User), r.undo(Author::User));
            assert_eq!(x.is_ok(), y.is_ok(), "at {at}, cap {cap}");
            assert_eq!(b.document(), r.document(), "undo, at {at}, cap {cap}");
            assert_eq!(b.undo_label(), r.undo_label(), "at {at}, cap {cap}");
            if x.is_err() {
                break;
            }
        }
        assert!(b.stack_rebuilds() <= 2, "one read per stack (shallower than 1 024): {}", b.stack_rebuilds());
        // The same steps on each stack (the new transactions' IDs come from each ledger's seed).
        let seqs = |l: &Ledger| {
            let (u, r) = l.stacks();
            (u.iter().map(|x| x.0).collect::<Vec<_>>(), r.iter().map(|x| x.0).collect::<Vec<_>>())
        };
        assert_eq!(seqs(&b), seqs(&r));
        let _ = store;
    }
    // Stacks shallower than the cut never read the history whole.
    let (mut b, _) = based_capped(&reference, reference.head(), usize::MAX);
    while b.undo(Author::User).is_ok() {}
    assert_eq!(b.stack_rebuilds(), 0);
}

/// Many edits undone before the snapshot, then all redone and all undone again: what each step is about is read from the
/// history once, not once for each step.
#[test]
fn undo_and_redo_far_below_the_snapshot_read_each_older_step_once() {
    const EDITS: u64 = 300;
    let mut reference = Ledger::new(1);
    for n in 0..EDITS {
        let set = Op::SetProperty { object: ObjectRef::Project, key: format!("k{n}"), before: None, after: Some("v".into()) };
        reference.commit(Author::User, "Property", vec![set]).unwrap();
    }
    while reference.undo(Author::User).is_ok() {}
    let at = reference.head();
    let (mut b, store) = based(&reference, at);
    for _ in 0..2 {
        let mut steps = 0;
        while b.redo(Author::User).is_ok() {
            steps += 1;
            assert_eq!(b.first_kind(b.undo_top().unwrap()).unwrap(), TxKind::Edit);
        }
        while b.undo(Author::User).is_ok() {
            steps += 1;
            assert_eq!(b.first_kind(b.redo_top().unwrap()).unwrap(), TxKind::Edit);
        }
        assert_eq!(steps, 2 * EDITS);
    }
    // Each step before the snapshot at most twice: as the top of a stack, and as what a later one is about.
    let reads = store.reads.load(Ordering::SeqCst) as u64;
    assert!(reads <= 2 * at, "{reads} reads of {at} steps");
    assert_eq!(b.nets_compared(), 0, "each is an edit");
}

/// What an undo or a redo is about is the same when it lies before the snapshot, for an edit, a Restore and a merge.
#[test]
fn what_a_step_before_the_snapshot_is_about_is_known_through_its_undos_and_redos() {
    let merge = TxKind::Merge {
        source: [7; 16],
        source_head: StepPoint { seq: 1, chain: [0; 32] },
        ancestor: BranchPoint { branch: [7; 16], seq: 1, chain: [0; 32] },
    };
    let mut reference = Ledger::new(1);
    reference.commit(Author::User, "page 1", vec![page(1)]).unwrap();
    reference.commit_restore(Author::User, "Back", vec![page(2)], None, Passes::default()).unwrap();
    reference.commit_merge(Author::User, "Merge", merge, vec![page(3)], None, Passes::default()).unwrap();
    for _ in 0..3 {
        reference.undo(Author::User).unwrap();
        reference.redo(Author::User).unwrap();
    }
    for at in 0..=reference.head() {
        let (mut b, _) = based(&reference, at);
        for _ in 0..2 {
            for kind in [merge, TxKind::Restore, TxKind::Edit] {
                assert_eq!(b.first_kind(b.undo_top().unwrap()).unwrap(), kind, "undo, at {at}");
                b.undo(Author::User).unwrap();
            }
            for kind in [TxKind::Edit, TxKind::Restore, merge] {
                assert_eq!(b.first_kind(b.redo_top().unwrap()).unwrap(), kind, "redo, at {at}");
                b.redo(Author::User).unwrap();
            }
        }
    }
}
