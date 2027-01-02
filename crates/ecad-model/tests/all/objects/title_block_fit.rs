//! A title block laid out on a sheet: its columns and rows, its arrangement for a narrow sheet, its text styles; and what it may say.

use ecad_model::objects::title_block::{BlockItem, BlockText, Fit, Fitted, TitleBlockLayout, TrackSize};
use serde_json::{Value, json};

fn block(body: Value) -> TitleBlockLayout {
    serde_json::from_value(body).unwrap()
}

/// `b` on a frame `width` millimetres wide: the column of the Rev box is 20 mm, the top row 12 mm, a title 5 mm high and bold.
fn on(b: &TitleBlockLayout, width: f64) -> Fitted {
    let length = |t: TrackSize| match t {
        TrackSize::RevBox => 20.0,
        TrackSize::TopRow => 12.0,
        other => panic!("{other:?} is not asked for"),
    };
    let text = |t: BlockText| if t == BlockText::Title { (5.0, true) } else { (2.5, false) };
    b.fitted(&Fit { width, length: &length, text: &text, revision_rows: 6 })
}

fn strip() -> Value {
    let cell =
        |x: f64, w: f64| json!({"kind": "text", "at": {"x": x, "y": 30, "w": w, "h": 10}, "text": "x", "draw": {"style": "title", "lines": 2}});
    json!({
        "size": [200, 40],
        "columns": [{"from": 0, "size": "rest", "least": 50}, {"from": 100}, {"from": 170, "size": "rev_box"}],
        "rows": [{"from": 0, "size": "rest"}, {"from": 30, "size": "top_row"}],
        "items": [
            {"kind": "rev_table", "at": {"x": 0, "y": 0, "w": 100, "h": 40}, "rows": "settings"},
            cell(100.0, 70.0), cell(170.0, 30.0),
            {"kind": "line", "a": [100, 0], "b": [100, 40]}
        ]
    })
}

#[test]
fn columns_and_rows_take_their_sizes_and_the_rest_of_the_frame() {
    let b = block(strip());
    b.check().unwrap();
    assert!(b.spans_the_frame());
    let f = on(&b, 300.0);
    assert_eq!((f.layout.size, f.from.as_slice(), f.narrow), ((300.0, 40.0), &[0, 1, 2, 3][..], false));
    let at = |i: usize| f.layout.items[i].bounds().map(|r| (r.x, r.y, r.w, r.h)).unwrap();
    assert_eq!(at(0), (0.0, 0.0, 210.0, 40.0), "what the others leave");
    assert_eq!(at(1), (210.0, 28.0, 70.0, 12.0), "as wide as it is drawn, as high as Settings say");
    assert_eq!(at(2), (280.0, 28.0, 20.0, 12.0));
    let BlockItem::Text { draw, .. } = &f.layout.items[1] else { panic!() };
    assert_eq!((draw.size, draw.bold, draw.style, draw.lines), (5.0, true, None, 2));
    assert!(matches!(f.layout.items[0], BlockItem::RevTable { rows, .. } if rows.count(0) == 6));
    f.layout.check().unwrap();
}

/// Where the rest of the frame is less than the column needs, the column goes with what is wholly in it, and the others share the width. The
/// number of an item in the stored block is still known.
#[test]
fn a_column_with_no_room_is_left_out() {
    let f = on(&block(strip()), 135.0);
    assert_eq!((f.layout.size, f.from), ((135.0, 40.0), vec![1, 2, 3]));
    let of = |i: usize| f.layout.items[i].bounds().unwrap();
    assert!((of(0).x, of(0).w, of(1).w) == (0.0, 105.0, 30.0), "{:?}", f.layout.items);
}

#[test]
fn a_narrow_sheet_has_an_arrangement_of_its_own() {
    let mut body = strip();
    let low = json!({"size": [190, 66], "items": [{"kind": "line", "a": [0, 5], "b": [190, 5]}]});
    body["narrow"] = json!({"below": 250, "block": low});
    let b = block(body.clone());
    b.check().unwrap();
    assert_eq!(
        serde_json::to_value(&b).unwrap()["narrow"],
        json!({"below": 250.0, "block": {"size": [190.0, 66.0], "items": [{"kind": "line", "a": [0.0, 5.0], "b": [190.0, 5.0]}]}})
    );
    let narrow = on(&b, 249.0);
    assert_eq!((narrow.layout.size, narrow.narrow), ((190.0, 66.0), true));
    assert!(!on(&b, 250.0).narrow);
    // It has none of its own, and its faults are told.
    for (at, with, want) in
        [("narrow", json!({"below": 100, "block": low}), "none of its own"), ("size", json!([190, 900]), "narrow sheets: A block is")]
    {
        let mut wrong = body.clone();
        wrong["narrow"]["block"][at] = with;
        let e = block(wrong).check().unwrap_err().to_string();
        assert!(e.contains(want), "{e}");
    }
}

/// What a block does not say it does not store, and what does not fit together is refused in words.
#[test]
fn what_a_block_says_is_checked_and_what_it_does_not_is_left_out() {
    let plain = json!({"size": [180.0, 40.0], "items": [{"kind": "text", "at": {"x": 0.0, "y": 0.0, "w": 9.0, "h": 5.0}, "text": "x", "draw": {"size": 2.5}}]});
    assert_eq!(serde_json::to_value(block(plain.clone())).unwrap(), plain);
    let mut bad = plain.clone();
    for draw in [
        json!({"size": 2.5, "style": "title"}),
        json!({"style": "title", "bold": true}),
        json!({"size": 2.5, "lines": 5}),
        json!({"size": 2.5, "wide": 1}),
        json!({}),
    ] {
        bad["items"][0]["draw"] = draw.clone();
        assert!(serde_json::from_value::<TitleBlockLayout>(bad.clone()).is_err(), "{draw}");
    }
    for (columns, want) in [
        (json!([{"from": 5}]), "starts at 0"),
        (json!([{"from": 0}, {"from": 180}]), "starts at 0"),
        (json!([{"from": 0, "size": "rest"}, {"from": 50, "size": "rest"}]), "Only one column"),
        (json!([{"from": 0, "size": "top_row"}]), "not the size of a column"),
        (json!([{"from": 0, "least": 10}]), "least width"),
    ] {
        let mut b = plain.clone();
        b["columns"] = columns;
        let b = block(b);
        let e = b.check().unwrap_err().to_string();
        assert!(e.contains(want), "{want}: {e}");
        assert_eq!(on(&b, 300.0).layout.size, (180.0, 40.0), "{want}: it is drawn as it is");
    }
}

/// An item goes back to the block from where it stands on the sheet: what stays there keeps its figures, also beside a column that was left
/// out, and what is moved stands where it was put.
#[test]
fn what_stands_on_the_sheet_goes_back_to_the_block() {
    let mut body = strip();
    body["items"].as_array_mut().unwrap().push(json!({"kind": "line", "a": [0, 0], "b": [200, 0]}));
    let b = block(body);
    for width in [300.0, 135.0, 211.3] {
        let f = on(&b, width);
        for (shown, i) in f.layout.items.iter().zip(&f.from) {
            let back = f.stored(shown.clone(), Some(&b.items[*i]));
            assert_eq!(back.bounds(), b.items[*i].bounds(), "item {i} on {width}");
        }
    }
    let f = on(&b, 135.0);
    // The bottom line, drawn up by 10: its left end stays at the block's edge, under the column that is not there.
    let up = BlockItem::Line { a: (0.0, 10.0), b: (135.0, 10.0), weight: Default::default() };
    let BlockItem::Line { a, b: to, .. } = f.stored(up, b.items.last()) else { panic!() };
    assert_eq!((a.0, to.0), (0.0, 200.0));
    // What is put in the squeezed column is there again when the block is laid out.
    let new = BlockItem::Line { a: (30.0, 0.0), b: (30.0, 20.0), weight: Default::default() };
    let mut with = b.clone();
    with.items.push(f.stored(new.clone(), None));
    let again = on(&with, 135.0);
    let (got, want) = (again.layout.items.last().unwrap().bounds().unwrap(), new.bounds().unwrap());
    assert!((got.x - want.x).abs() < 0.001 && (got.h - want.h).abs() < 0.001, "{got:?}");
}

/// Columns and rows as a person changes them in the editor: sizes from elsewhere, typed ones, one made two, two made one, and an edge moved.
#[test]
fn columns_and_rows_are_changed_one_at_a_time() {
    use ecad_model::objects::title_block::Axis::{Columns, Rows};
    let b = block(strip());
    let asks = |b: &TitleBlockLayout| on(b, 300.0).columns.iter().map(|s| s.size()).collect::<Vec<_>>();
    let froms = |b: &TitleBlockLayout| b.columns.iter().map(|t| (t.from, t.size)).collect::<Vec<_>>();
    assert_eq!(asks(&b), [210.0, 70.0, 20.0]);

    // A typed width: what lies beyond moves along, and the block is as much wider.
    let wide = b.track_drawn(Columns, 1, 90.0).unwrap();
    assert_eq!((wide.size.0, wide.items[2].bounds().unwrap().x), (220.0, 190.0));
    assert_eq!(wide.track_drawn(Columns, 1, 70.0).unwrap(), b, "and back");

    // Another takes what is left: the one that did is as wide as it was on the sheet.
    let other = b.track_from(Columns, 1, TrackSize::Rest, &asks(&b)).unwrap();
    assert_eq!(froms(&other), [(0.0, TrackSize::Drawn), (210.0, TrackSize::Rest), (280.0, TrackSize::RevBox)]);
    assert_eq!(asks(&other), asks(&b), "nothing moves on this sheet");
    assert_eq!(other.columns[0].least, None);

    // Made two and one again.
    let two = b.track_split(Columns, 1, &asks(&b)).unwrap();
    assert_eq!(froms(&two)[1..3], [(100.0, TrackSize::Drawn), (135.0, TrackSize::Drawn)]);
    assert_eq!((&two.items, two.track_joined(Columns, 2).unwrap()), (&b.items, b.clone()));
    // An edge is where the next line is: nothing drawn moves.
    let moved = two.track_edge(Columns, 2, 150.0).unwrap();
    assert_eq!((moved.columns[2].from, &moved.items), (150.0, &b.items));
    assert_eq!(two.track_edge(Columns, 2, 500.0).unwrap().columns[2].from, 169.5, "no further than the next one");
    // The first is joined to the next, and goes on taking what is left.
    let joined = b.track_joined(Columns, 0).unwrap();
    assert_eq!(froms(&joined), [(0.0, TrackSize::Rest), (170.0, TrackSize::RevBox)]);

    // A rule that would be broken is told, and a block that says nothing of its columns still says nothing.
    assert!(b.track_joined(Rows, 1).unwrap().rows[0].size == TrackSize::Rest);
    let refused = b.track_from(Rows, 0, TrackSize::Drawn, &[28.0, 12.0]).unwrap_err().to_string();
    assert!(refused.contains("One row takes what is left"), "{refused}");
    let bare = TitleBlockLayout { columns: Vec::new(), rows: Vec::new(), ..b.clone() };
    assert_eq!(bare.track_split(Columns, 0, &[200.0]).unwrap().track_joined(Columns, 1).unwrap(), bare);
}
