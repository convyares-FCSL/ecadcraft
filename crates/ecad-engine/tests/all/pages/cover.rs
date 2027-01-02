//! The order of the cover's blocks and the side of its logo, for a project and for its company (docs/user/pages.md, "The cover"): on the
//! page, with the widths each share gives, and what a wrong order is told.

use ecad_electrical::defaults::cover::Block;
use ecad_electrical::defaults::cover::Order;
use ecad_engine::pages::preview::{CoverPicture, cover_picture};
use ecad_model::{PageId, Word};
use serde_json::{Value, json};

use crate::common::{H, id};

const DEFAULT: &str = "notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1";

/// A project with a cover, every block on.
fn with_cover(seed: u64) -> (H, PageId) {
    let mut h = H::new(seed);
    h.run("projectprops", json!({"title": "Pump station", "customer": "Northfield", "props": {"cover.notes": "a\nb"}})).unwrap();
    let cover = id(&h.run("newpage", json!({"generated": "cover"})).unwrap(), "page");
    set(&mut h, "structure_tags", json!("yes"));
    (h, cover)
}

fn set(h: &mut H, key: &str, value: Value) {
    h.run("setdefault", json!({"key": format!("front.cover.{key}"), "value": value})).unwrap();
}

fn picture(h: &mut H) -> CoverPicture {
    h.p(|p| cover_picture(p).expect("a cover"))
}

/// Where block `b` is: left, bottom, right, top.
fn of(c: &CoverPicture, b: Block) -> [f64; 4] {
    c.blocks.iter().find(|(x, _)| *x == b).unwrap_or_else(|| panic!("{b:?} is on")).1
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

/// A block is stored in the order by the last word of the key that turns it on.
#[test]
fn a_block_has_one_word() {
    for block in Block::ALL {
        assert_eq!(block.entry().key, format!("front.cover.{}", block.word()));
    }
}

#[test]
fn an_order_reads_back_as_it_is_written_and_a_wrong_one_is_none() {
    for text in [
        DEFAULT,
        "symbol_legend; notes 9, wire_colours 1, revisions 3, structure_tags 1",
        "structure_tags 1; revisions 1; notes 1; symbol_legend; wire_colours 1",
    ] {
        assert_eq!(Order::parse(text).unwrap().to_string(), text);
    }
    assert_eq!(Order::parse(" Notes,wire_colours 1 ;symbol_legend;revisions 2,structure_tags").unwrap().to_string(), DEFAULT);
    for wrong in [
        "",
        "notes 1",
        "notes 1, notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1",
        "notes 0, wire_colours 1; symbol_legend; revisions 2, structure_tags 1",
        "notes 10, wire_colours 1; symbol_legend; revisions 2, structure_tags 1",
        "notes 1, symbol_legend; wire_colours 1; revisions 2, structure_tags 1",
        "notes 1, wire_colours 1; symbol_legend 2; revisions 2, structure_tags 1",
        "notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1;",
        "notes 1, wire_colours 1; symbol_legend; revisions 2, structure_tags 1; customer_site 1",
    ] {
        assert_eq!(Order::parse(wrong), None, "{wrong}");
    }
}

#[test]
fn a_block_moves_in_the_list_and_the_legend_trades_with_a_whole_line() {
    let order = Order::parse(DEFAULT).unwrap();
    let said = |o: Option<Order>| o.map(|o| o.to_string());
    assert_eq!(said(order.moved(Block::Notes, false)), None, "it is the first");
    assert_eq!(said(order.moved(Block::StructureTags, true)), None, "it is the last");
    let swapped = "wire_colours 1, notes 1; symbol_legend; revisions 2, structure_tags 1";
    assert_eq!(said(order.moved(Block::Notes, true)).as_deref(), Some(swapped));
    assert_eq!(
        said(order.moved(Block::StructureTags, false)).as_deref(),
        Some("notes 1, wire_colours 1; symbol_legend; structure_tags 1, revisions 2")
    );
    let down = "notes 1, wire_colours 1; revisions 2, structure_tags 1; symbol_legend";
    assert_eq!(said(order.moved(Block::SymbolLegend, true)).as_deref(), Some(down));
    assert_eq!(said(order.moved(Block::Revisions, false)).as_deref(), Some(down), "past the legend with its line");

    // Beside the one above, and on a line of its own.
    assert_eq!(said(order.beside(Block::Notes, true)), None);
    assert_eq!(said(order.beside(Block::SymbolLegend, true)), None);
    assert_eq!(said(order.beside(Block::Revisions, true)), None, "the one above it is the legend");
    let apart = order.beside(Block::WireColours, false).unwrap();
    assert_eq!(apart.to_string(), "notes 1; wire_colours 1; symbol_legend; revisions 2, structure_tags 1");
    assert_eq!(apart.beside(Block::WireColours, true).unwrap(), order);
    let all = Order::parse(down).unwrap().beside(Block::Revisions, true).unwrap();
    assert_eq!(all.to_string(), "notes 1, wire_colours 1, revisions 2, structure_tags 1; symbol_legend");
    assert_eq!(said(order.shared(Block::Notes, 10)), None);
    assert_eq!(said(order.shared(Block::SymbolLegend, 2)), None);
}

#[test]
fn the_blocks_stand_in_their_order_with_the_logo_at_its_side() {
    let (mut h, cover) = with_cover(0x0c01);
    let was = picture(&mut h);
    let [notes, colours, legend, revisions, tags] = Block::PLACED.map(|b| of(&was, b));
    assert!(near(notes[3], colours[3]) && legend[3] < notes[1] && revisions[3] < legend[1] && near(revisions[3], tags[3]));
    assert!(near(notes[2] - notes[0], colours[2] - colours[0]), "equal shares are equally wide");
    assert!(near(notes[0], legend[0]) && near(colours[2], legend[2]) && near(tags[2], legend[2]), "each line from edge to edge");

    let head = h.head();
    set(&mut h, "blocks", json!("revisions 2, structure_tags 1; wire_colours 1, notes 2; symbol_legend"));
    assert_eq!(h.head(), head + 1, "one step");
    h.check();
    let now = picture(&mut h);
    let [notes, colours, legend, revisions, tags] = Block::PLACED.map(|b| of(&now, b));
    assert!(near(revisions[3], was.blocks[0].1[3]), "the first line starts where it did");
    assert!(revisions[2] < tags[0] && colours[3] < revisions[1] && colours[2] < notes[0] && legend[3] < notes[1]);
    assert!(near(notes[2] - notes[0], revisions[2] - revisions[0]), "two of three at the right are as wide as at the left");

    // The page is drawn by the same order.
    let drawn = h.p(|p| ecad_engine::pages::preview::preview_drawing(p, cover).unwrap());
    let at = |words: &str| {
        let text = drawn.model.iter().find_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) if t.value == words => Some(t.insert),
            _ => None,
        });
        text.unwrap_or_else(|| panic!("{words}"))
    };
    assert!(at("Revisions").y > at("Notes").y && at("Notes").x > at("Wire colours").x && at("Symbol legend").y < at("Notes").y);
    h.run("u", Value::Null).unwrap();
    assert_eq!(picture(&mut h).blocks, was.blocks);
}

/// Turning a block off moves nothing sideways; a line with nothing on takes no room.
#[test]
fn a_block_that_is_off_keeps_its_place_empty() {
    let (mut h, _) = with_cover(0x0c02);
    let was = picture(&mut h);
    set(&mut h, "notes", json!("no"));
    let now = picture(&mut h);
    assert!(now.blocks.iter().all(|(b, _)| *b != Block::Notes));
    assert_eq!(
        (of(&now, Block::WireColours)[0], of(&now, Block::WireColours)[2]),
        (of(&was, Block::WireColours)[0], of(&was, Block::WireColours)[2])
    );
    set(&mut h, "wire_colours", json!("no"));
    assert!(near(of(&picture(&mut h), Block::SymbolLegend)[3], of(&was, Block::Notes)[3]), "the legend moves up");
}

#[test]
fn any_shares_give_every_block_room() {
    let (mut h, _) = with_cover(0x0c03);
    set(&mut h, "block_gap", json!(20));
    for order in [
        "notes 9, wire_colours 1, revisions 9, structure_tags 9; symbol_legend",
        "notes 1, wire_colours 9; symbol_legend; revisions 9, structure_tags 1",
        "notes 1; wire_colours 1; revisions 1; structure_tags 1; symbol_legend",
    ] {
        set(&mut h, "blocks", json!(order));
        let c = picture(&mut h);
        let legend = of(&c, Block::SymbolLegend);
        for (b, [l, _, r, _]) in &c.blocks {
            assert!(r - l > 2.0 && *l >= legend[0] - 1e-9 && *r <= legend[2] + 1e-9, "{order}: {b:?} from {l} to {r}");
        }
        for ((a, [_, ab, ar, _]), (b, [bl, _, _, bt])) in c.blocks.iter().zip(c.blocks.iter().skip(1)) {
            assert!(bl > ar || bt < ab, "{order}: {a:?} and {b:?} are apart");
        }
    }
}

/// The company's order is that of its projects, until a project has its own.
#[test]
fn a_company_has_an_order_and_a_wrong_one_is_refused() {
    let (mut h, _) = with_cover(0x0c04);
    h.run("standard", json!({"new": "Northfield"})).unwrap();
    let company = "symbol_legend; notes 1, wire_colours 1; revisions 2, structure_tags 1";
    h.run("setdefault", json!({"key": "front.cover.blocks", "value": company, "level": "standard"})).unwrap();
    h.run("setdefault", json!({"key": "front.cover.logo_side", "value": "right", "level": "standard"})).unwrap();
    assert_eq!(Order::of(&h.doc()).to_string(), company);
    set(&mut h, "blocks", json!(DEFAULT));
    assert_eq!(Order::of(&h.doc()).to_string(), DEFAULT);
    let head = h.head();
    for (key, wrong) in [("blocks", "notes 1"), ("logo_side", "middle")] {
        let why = h.run("setdefault", json!({"key": format!("front.cover.{key}"), "value": wrong})).unwrap_err();
        assert!(why.contains(key), "{why}");
    }
    assert_eq!(h.head(), head, "nothing is written");
}

/// A project with no cover has its picture in the frame of the first page.
#[test]
fn the_picture_is_there_before_the_cover_is() {
    let mut h = H::new(0x0c05);
    let head = h.head();
    let c = picture(&mut h);
    assert_eq!(c.blocks.len(), 4, "structure tags are off");
    assert!(c.drawing.model.iter().any(|e| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == "Symbol legend")));
    assert_eq!(h.head(), head);
}
