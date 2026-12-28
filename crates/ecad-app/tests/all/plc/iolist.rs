//! In the app: Lists ▸ I/O is a read-only column set over the I/O rows; after a
//! commit it patches only the slots whose rows changed, and a commit touching no PLC data patches
//! nothing.

use ecad_app::plc::list::IoView;
use ecad_canvas::Session;
use ecad_engine::{Project, ProjectHandle};
use ecad_widgets::table::TableSource;
use serde_json::json;

fn run(s: &mut Session, cmd: &str, params: serde_json::Value) -> serde_json::Value {
    s.execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

fn sync(view: &mut IoView, s: &mut Session, p: &ProjectHandle) {
    p.configure(s, |p| {
        let doc = p.ledger.document();
        view.sync(1, p.change_count(), doc, p.derived().plc(doc), true);
    })
    .unwrap();
}

#[test]
fn lists_io_shows_every_channel_and_patches_only_the_touched_slot() {
    ecad_engine::install();
    let mut s = Session::empty();
    let p = Project::create(&mut s, "IO", 4561).unwrap();
    run(&mut s, "place", json!({"symbol": "plccpu", "at": [50, 400]}));
    let di = run(&mut s, "place", json!({"symbol": "plcdi", "at": [100, 400]}));
    run(&mut s, "place", json!({"symbol": "plcai", "at": [140, 400]}));
    let di = di["device"].as_str().unwrap().to_string();
    // Lists ▸ PLC opens on the first slot; every slot here.
    let mut view = IoView::default();
    view.all_slots = true;
    sync(&mut view, &mut s, &p);
    assert_eq!(view.source.keys().len(), 16 + 4);
    assert_eq!(view.rebuilds, 1);
    run(&mut s, "plcchannel", json!({"slot": di, "channel": 2, "text": "Door closed"}));
    sync(&mut view, &mut s, &p);
    assert_eq!((view.rebuilds, view.patched), (1, 1), "one slot patched");
    let key = view.source.keys()[2];
    assert_eq!(view.source.row(key).and_then(|r| r.text.clone()).as_deref(), Some("Door closed"));
    run(&mut s, "wire", json!({"points": [[0, 0], [0, 50]]}));
    sync(&mut view, &mut s, &p);
    assert_eq!((view.rebuilds, view.patched), (1, 1), "no PLC data: nothing patched");
    let current = p.configure(&mut s, |p| p.derived().reports_current()).unwrap();
    assert!(!current, "the list followed each edit with no other report worked out");
}
