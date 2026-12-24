//! A project's creation (its first page and the layer everything is drawn on) is not taken back by Undo, a Restore or a
//! branch from before it: the file would not open again. A file saved that way opens with both put back.

use ecad_model::Author;
use serde_json::{Value, json};

use crate::common::{H, close_all, reopen};
use crate::history::branches_and_versions::{TempDir, raw, verify};

/// A new project saved at `path` as soon as it is made.
fn new_file(d: &TempDir, seed: u64) -> (H, String) {
    let mut h = H::new(seed);
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let path = d.path("new.ecad");
    h.run("saveas", json!({"path": path})).unwrap();
    (h, path)
}

fn draw(h: &mut H) {
    h.run("place", json!({"symbol": "coil", "at": [100.0, 200.0]})).unwrap();
}

/// Closed as it is and opened again.
fn opened_again(mut h: H, path: &str) -> H {
    close_all(&mut h.s);
    drop(h);
    verify(path);
    reopen(path, 7)
}

#[test]
fn undo_stops_at_the_new_project() {
    let d = TempDir::new("made-undo");
    let (mut h, path) = new_file(&d, 2711);
    let made = h.doc();
    draw(&mut h);
    for _ in 0..3 {
        h.run("u", Value::Null).unwrap();
        h.cmdline("undo 1");
    }
    assert_eq!((h.head(), h.doc()), (3, made.clone()), "the drawing undone, and no step more");
    h.run("qsave", Value::Null).unwrap();
    let mut h = opened_again(h, &path);
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc(), made, "nor once it is opened again");
    draw(&mut h);
    close_all(&mut h.s);
}

#[test]
fn no_restore_or_branch_goes_to_before_the_project() {
    let d = TempDir::new("made-restore");
    let (mut h, _path) = new_file(&d, 2712);
    draw(&mut h);
    let (head, drawn) = (h.head(), h.doc());
    for e in [h.run("restore", json!({"seq": 0})), h.run("branch", json!({"name": "B", "from": {"seq": 0}}))].map(Result::unwrap_err) {
        assert!(e.contains("Step 1 is the project as created"), "{e}");
    }
    assert_eq!((h.head(), h.doc()), (head, drawn));
    h.run("restore", json!({"seq": 1})).unwrap();
    assert!(h.doc().devices().is_empty(), "the project as created");
}

/// As such a file was written before Undo stopped there.
#[test]
fn a_file_saved_with_its_creation_undone_opens_and_can_be_drawn_in() {
    let d = TempDir::new("made-undone");
    let (mut h, path) = new_file(&d, 2713);
    draw(&mut h);
    let drawn = h.doc();
    h.cfg(|p| {
        p.ledger.undo(Author::User).unwrap();
        p.ledger.undo(Author::User).unwrap();
        assert!(p.ledger.document().layers().is_empty());
    });
    let v = h.s.execute("qsave", &Value::Null);
    assert!(v.is_ok(), "{v:?}");
    let mut h = opened_again(h, &path);
    assert_eq!(h.doc().pages(), drawn.pages(), "its first page is back");
    draw(&mut h);
    h.check();
    h.run("restore", json!({"seq": 2})).unwrap();
    assert_eq!(h.doc().devices(), drawn.devices(), "and what was drawn before can be restored");
    draw(&mut h);
    h.run("qsave", Value::Null).unwrap();
    let saved = h.doc();
    let mut h = opened_again(h, &path);
    assert_eq!(h.doc(), saved);
    close_all(&mut h.s);
}

#[test]
fn a_branch_from_before_the_project_is_shown_with_a_page() {
    let d = TempDir::new("made-branch");
    let (mut h, path) = new_file(&d, 2714);
    let made = h.doc();
    h.cfg(|p| {
        let main = ecad_engine::history::main_of(p);
        p.storage.file.project_mut().unwrap().create_branch("B", main, 0, None, None).unwrap();
    });
    raw(&mut h, "switchbranch", json!({"branch": "B"})).unwrap();
    assert_eq!((h.doc().pages(), h.doc().layers()), (made.pages(), made.layers()));
    draw(&mut h);
    h.run("qsave", Value::Null).unwrap();
    let mut h = opened_again(h, &path);
    assert_eq!(h.doc().devices().len(), 1);
    close_all(&mut h.s);
}
