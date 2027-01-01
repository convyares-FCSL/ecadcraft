//! The Terminal tool: one terminal at a click or a line across wires, on the strip and of the type last used
//! (docs/user/terminal-strips.md, "Place terminal blocks").

use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::terminal_strips::terminal_blocks::by_word;
use ecad_engine::terminal_strips::next::{Choice, Onto};
use ecad_model::{DeviceId, Document};
use serde_json::json;

use super::items::rail;
use crate::common::H;

/// Wires down the page at each of `xs`.
fn wires(seed: u64, xs: &[f64]) -> H {
    let mut h = H::new(seed);
    h.first_page();
    for x in xs {
        h.wire_pp(&[(*x, 100.0), (*x, 0.0)]).unwrap();
    }
    h
}

fn set(h: &mut H, f: impl FnOnce(&mut Choice)) {
    h.cfg(|p| f(&mut p.defaults.terminals));
}

fn now(h: &mut H) -> Choice {
    h.p(|p| p.defaults.terminals.clone())
}

fn click(h: &mut H, x: f64, y: f64) {
    h.s.input(Input::Point(Vec2::new(x, y))).unwrap();
}

/// Each strip by its tag, with what is on its rail.
fn strips(doc: &Document) -> Vec<(String, String)> {
    let of: Vec<DeviceId> = doc.devices().iter().filter(|(_, d)| d.device_type.as_strip().is_some()).map(|(c, _)| *c).collect();
    let mut out: Vec<_> = of.into_iter().map(|c| (ecad_electrical::devices::tags::tag_words(doc, c), rail(doc, c))).collect();
    out.sort();
    out
}

fn on(tag: &str, rail: &str) -> Vec<(String, String)> {
    vec![(tag.to_string(), rail.to_string())]
}

#[test]
fn one_terminal_at_each_click_until_the_tool_is_ended() {
    let mut h = wires(0x2100_1001, &[0.0, 40.0, 80.0]);
    h.s.start("terminalblocks").unwrap();
    set(&mut h, |c| c.across = false);
    let nets = |h: &mut H| h.doc().routes().len();
    let before = nets(&mut h);
    // Beside the wire: it lands on it.
    click(&mut h, 0.4, 50.0);
    click(&mut h, 40.0, 50.0);
    assert_eq!(nets(&mut h), before + 2, "each splits its wire");
    // On no wire it stands by itself.
    click(&mut h, 120.0, 50.0);
    assert!(h.s.running.is_some());
    assert_eq!(strips(&h.doc()), on("-X01", "1 2 3"));
    // Where one is already, nothing is placed, and the tool says so.
    click(&mut h, 40.0, 50.0);
    assert!(h.s.log.iter().any(|l| l.contains("already there")), "{:?}", h.s.log);
    assert_eq!(strips(&h.doc()), on("-X01", "1 2 3"));
    h.s.input(Input::Enter).unwrap();
    assert!(h.s.running.is_none());
    h.check();
    h.cmdline("u");
    assert_eq!(strips(&h.doc()), on("-X01", "1 2"), "each is one step of undo");
    h.check();
}

#[test]
fn a_number_typed_is_counted_on_from() {
    let mut h = wires(0x2100_1002, &[0.0, 40.0, 80.0, 120.0]);
    h.s.start("terminalblocks").unwrap();
    set(&mut h, |c| {
        c.across = false;
        c.position = Some("5".into());
    });
    click(&mut h, 0.0, 50.0);
    click(&mut h, 40.0, 50.0);
    assert_eq!(now(&mut h).position.as_deref(), Some("7"));
    set(&mut h, |c| c.position = Some("4".into()));
    click(&mut h, 80.0, 50.0);
    assert_eq!(now(&mut h).position, None, "5 is taken: the next free one again");
    click(&mut h, 120.0, 50.0);
    assert_eq!(strips(&h.doc()), on("-X01", "4 5 6 7"));
    h.check();
}

#[test]
fn a_new_strip_takes_the_tag_typed_for_it() {
    for across in [false, true] {
        let mut h = wires(0x2100_1003, &[0.0, 40.0]);
        h.s.start("terminalblocks").unwrap();
        // Typed at the prompt; the page's place after it.
        h.cmdline("-X7");
        assert_eq!(now(&mut h).strip, Onto::New(Some("-X07".into())));
        set(&mut h, |c| c.across = across);
        click(&mut h, if across { -10.0 } else { 0.0 }, 50.0);
        if across {
            click(&mut h, 50.0, 50.0);
        }
        let made = strips(&h.doc());
        assert_eq!(made, on("-X07", if across { "1 2" } else { "1" }), "across {across}");
        h.check();
        h.s.cancel();
        h.cmdline("u");
        assert!(strips(&h.doc()).is_empty(), "the strip came with its first terminal: one step of undo");
        h.check();
    }
}

#[test]
fn a_tag_that_is_no_strips_is_refused() {
    let mut h = wires(0x2100_1004, &[0.0]);
    h.run("place", json!({"symbol": "coil", "at": [200, 50], "tag": "-K1"})).unwrap();
    h.s.start("terminalblocks").unwrap();
    for text in ["-K1", "nonsense words"] {
        h.s.input(Input::Text(text.into())).unwrap();
        assert!(h.s.log.last().unwrap().contains("No terminal strip"), "{text}: {:?}", h.s.log.last());
        assert_eq!(now(&mut h).strip, Onto::New(None));
    }
}

#[test]
fn the_strip_and_the_type_are_those_last_used() {
    let mut h = wires(0x2100_1005, &[0.0, 40.0]);
    h.s.start("terminalblocks").unwrap();
    set(&mut h, |c| {
        c.across = false;
        c.take_type(by_word(&ecad_model::Document::default(), "FUSE").unwrap());
    });
    click(&mut h, 0.0, 50.0);
    h.s.cancel();
    // Another tool in between.
    h.run("place", json!({"symbol": "coil", "at": [200, 50]})).unwrap();
    h.s.start("terminalblocks").unwrap();
    assert_eq!(now(&mut h).ty.offer, "FUSE");
    click(&mut h, 40.0, 50.0);
    assert_eq!(strips(&h.doc()), on("-X01", "1 2"));
    // The strip taken back: the next one is new again.
    h.s.cancel();
    for _ in 0..3 {
        h.cmdline("u");
    }
    assert!(strips(&h.doc()).is_empty());
    h.s.start("terminalblocks").unwrap();
    let said = h.p(|p| p.defaults.terminals.tag(p));
    click(&mut h, 40.0, 50.0);
    assert_eq!(strips(&h.doc()), on(&said, "1"), "the tag the card says");
    h.check();
}

/// Every type can be placed at a click, on a wire and beside it, by a level and whole.
#[test]
fn every_type_is_placed_at_a_click() {
    let mut h = wires(0x2100_1006, &[]);
    let types: Vec<_> = h.p(|p| ecad_electrical::terminal_strips::terminal_blocks::types(p.ledger.document()).to_vec());
    h.s.start("terminalblocks").unwrap();
    for (i, ty) in types.into_iter().enumerate() {
        let x = 60.0 * i as f64;
        for (level, y) in [(Some(1), 0.0), (None, 200.0)].into_iter().filter(|(l, _)| l.is_some() || ty.multi()) {
            h.s.cancel();
            h.wire_pp(&[(x, y + 100.0), (x, y)]).unwrap();
            h.s.start("terminalblocks").unwrap();
            for at in [(x, y + 50.0), (x + 30.0, y + 50.0)] {
                set(&mut h, |c| {
                    c.across = false;
                    c.take_type(ty);
                    c.level = level;
                });
                let was = h.doc().connection_points().len();
                click(&mut h, at.0, at.1);
                assert!(h.doc().connection_points().len() > was, "{} {level:?} at {at:?}: {:?}", ty.name, h.s.log.last());
            }
        }
    }
    h.check();
}
