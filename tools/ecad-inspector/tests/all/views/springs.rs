//! How a selector goes back by itself, that it stays in every position, and that nobody has said it are three things in the inspector's Readable
//! view; the Raw view is the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::behaviour::{Figures, FunctionKind, Said, SaidFunction, Spring, Springs};
use ecad_model::{Author, Device, IdAllocator, Op};

use crate::common::*;

#[test]
fn the_springs_of_a_selector_are_shown_raw_and_readable() {
    let dir = TempDir::new("springs");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x94);
    let springs = [Some(Springs::Back(vec![Spring { from: 0, to: 1 }, Spring { from: 2, to: 1 }])), Some(Springs::AllStay), None];
    let ops = springs.map(|springs| {
        let figures = Figures { positions: Some(3), springs, ..Figures::default() };
        let said = Said { main: SaidFunction { kind: Some(FunctionKind::Selector), figures, ..SaidFunction::default() }, ..Said::default() };
        Op::CreateDevice { id: ids.fresh(), device: Device { behaviour: Some(Box::new(said)), ..Device::default() } }
    });
    l.commit(Author::User, "selectors", ops.into()).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let row = |form: &str| ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": form}));
    let readable = row("readable");
    let shown = [0, 1, 2].map(|i| readable["ok"]["decoded"]["record"]["ops"][i]["device"].to_string());
    assert!(shown[0].contains(r#""springs":[{"from":0,"to":1},{"from":2,"to":1}]"#), "{}", shown[0]);
    assert!(shown[1].contains(r#""springs":"all_stay""#), "{}", shown[1]);
    assert!(shown[2].contains(r#""positions":3"#) && !shown[2].contains("springs"), "{}", shown[2]);
    let raw = row("raw");
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
