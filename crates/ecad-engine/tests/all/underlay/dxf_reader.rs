//! The shared DXF reader with the underlay's caps: kept shapes keep their layer, blocks are exploded to depth 8
//! (deeper and cyclic ones counted as skipped), hatches, images and xrefs are skipped and counted, and the size
//! and shape caps refuse or stop in words. Never a panic.

use ecad_engine::import::dxf::{Caps, Over, read};
use ecad_model::Primitive;

/// A DXF in text: `blocks` as (name, body) and the model space `entities`.
fn dxf(blocks: &[(&str, String)], entities: &str) -> String {
    let mut s = String::from("0\nSECTION\n2\nBLOCKS\n");
    for (name, body) in blocks {
        s.push_str(&format!("0\nBLOCK\n8\n0\n2\n{name}\n70\n0\n10\n0\n20\n0\n30\n0\n3\n{name}\n{body}0\nENDBLK\n8\n0\n"));
    }
    s.push_str("0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    s.push_str(entities);
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

fn line(layer: &str, x: f64) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{x}\n20\n0\n30\n0\n11\n{x}\n21\n10\n31\n0\n")
}

fn insert(layer: &str, block: &str) -> String {
    format!("0\nINSERT\n8\n{layer}\n2\n{block}\n10\n1\n20\n1\n30\n0\n")
}

#[test]
fn shapes_keep_their_layers() {
    let layers = ["VISIBLE", "THIN", "DASHED", "HIDDEN", "TEXT", "FILL"];
    let mut ents: String = layers.iter().enumerate().map(|(i, l)| line(l, i as f64)).collect();
    ents.push_str("0\nTEXT\n8\nTEXT\n10\n5\n20\n5\n30\n0\n40\n2.5\n1\n-K01\n");
    ents.push_str("0\nMTEXT\n8\nTEXT\n10\n5\n20\n50\n30\n0\n40\n2.5\n1\n{\\fArial|b1;-K02}\\P3RT2016\n");
    // A block drawn on layer 0 takes its reference's layer.
    let blocks = [("B", line("0", 100.0))];
    ents.push_str(&insert("HIDDEN", "B"));
    let r = read(dxf(&blocks, &ents).as_bytes(), &Caps::UNDERLAY).unwrap();
    assert_eq!(r.skipped, 0, "{:?}", r.skipped_kinds);
    let named: Vec<&str> = (0..r.prims.len()).map(|i| r.layer(i)).collect();
    assert_eq!(named, ["VISIBLE", "THIN", "DASHED", "HIDDEN", "TEXT", "FILL", "TEXT", "TEXT", "TEXT", "HIDDEN"]);
    let texts: Vec<&str> = r.prims.iter().filter_map(|p| if let Primitive::Text { value, .. } = p { Some(value.as_str()) } else { None }).collect();
    assert_eq!(texts, ["-K01", "-K02", "3RT2016"]);
}

#[test]
fn deep_and_cyclic_blocks_stop_and_are_counted() {
    // B0 holds B1 … B9 holds a line: ten levels, of which eight are exploded.
    let mut blocks: Vec<(String, String)> = (0..10).map(|i| (format!("B{i}"), insert("0", &format!("B{}", i + 1)))).collect();
    blocks.push(("B10".into(), line("0", 1.0)));
    // C holds D, D holds C.
    blocks.push(("C".into(), insert("0", "D") + &line("0", 2.0)));
    blocks.push(("D".into(), insert("0", "C")));
    let blocks: Vec<(&str, String)> = blocks.iter().map(|(n, b)| (n.as_str(), b.clone())).collect();
    let r = read(dxf(&blocks, &(insert("0", "B0") + &insert("0", "C"))).as_bytes(), &Caps::UNDERLAY).unwrap();
    assert_eq!(r.skipped_kinds.get("blocks nested too deep"), Some(&2), "{:?}", r.skipped_kinds);
    assert_eq!(r.prims.len(), 4, "the cycle's line at depths 1, 3, 5, 7");
}

#[test]
fn block_names_are_the_same_in_any_case() {
    let r = read(dxf(&[("Relay", line("0", 1.0))], &insert("0", "RELAY")).as_bytes(), &Caps::UNDERLAY).unwrap();
    assert_eq!((r.prims.len(), r.skipped), (1, 0), "{:?}", r.skipped_kinds);
}

/// An object drawn from behind (extrusion 0,0,-1) has its x the other way round: it reads as the same object drawn
/// flat with the mirrored numbers.
#[test]
fn an_object_drawn_from_behind_reads_as_its_mirror_image() {
    let blocks = [("B", "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n9\n21\n4\n".to_string())];
    let shapes = |entities: &str| {
        let r = read(dxf(&blocks, entities).as_bytes(), &Caps::UNDERLAY).unwrap();
        assert_eq!((r.prims.len(), r.skipped), (1, 0), "{:?}", r.skipped_kinds);
        // To a millionth: the two ways round differ in the last digits.
        format!("{:.6?}", r.prims)
    };
    let behind = "210\n0\n220\n0\n230\n-1\n";
    let rows = [
        ("circle", "0\nCIRCLE\n8\n0\n10\n30\n20\n5\n40\n4\n", "0\nCIRCLE\n8\n0\n10\n-30\n20\n5\n40\n4\n"),
        ("arc", "0\nARC\n8\n0\n10\n30\n20\n5\n40\n4\n50\n20\n51\n100\n", "0\nARC\n8\n0\n10\n-30\n20\n5\n40\n4\n50\n80\n51\n160\n"),
        (
            "polyline with an arc",
            "0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n10\n20\n0\n42\n0.5\n10\n20\n20\n0\n",
            "0\nLWPOLYLINE\n8\n0\n90\n2\n70\n0\n10\n-10\n20\n0\n42\n-0.5\n10\n-20\n20\n0\n",
        ),
        (
            "text, still readable",
            "0\nTEXT\n8\n0\n10\n30\n20\n5\n40\n2.5\n1\n-K1\n50\n15\n",
            "0\nTEXT\n8\n0\n10\n-30\n20\n5\n11\n-30\n21\n5\n72\n2\n40\n2.5\n1\n-K1\n50\n345\n",
        ),
        ("block", "0\nINSERT\n8\n0\n2\nB\n10\n30\n20\n5\n50\n10\n", "0\nINSERT\n8\n0\n2\nB\n10\n-30\n20\n5\n41\n-1\n50\n-10\n"),
    ];
    for (what, from_behind, flat) in rows {
        assert_eq!(shapes(&format!("{from_behind}{behind}")), shapes(flat), "{what}");
    }
}

#[test]
fn what_is_not_drawn_is_skipped_and_counted() {
    let ents = [
        "0\nHATCH\n8\nFILL\n10\n0\n20\n0\n30\n0\n2\nSOLID\n70\n1\n71\n0\n91\n0\n75\n0\n76\n1\n98\n0\n".to_string(),
        "0\nIMAGE\n8\n0\n10\n0\n20\n0\n30\n0\n11\n1\n21\n0\n31\n0\n12\n0\n22\n1\n32\n0\n13\n10\n23\n10\n".to_string(),
        insert("0", "NOWHERE"),
        line("VISIBLE", 0.0),
        // Beyond the sheet: skipped and counted.
        line("VISIBLE", 20_000.0),
    ]
    .concat();
    let r = read(dxf(&[], &ents).as_bytes(), &Caps::UNDERLAY).unwrap();
    assert_eq!(r.prims.len(), 1, "{:?}", r.skipped_kinds);
    assert_eq!(r.skipped_kinds.get("shapes outside the sheet"), Some(&1), "{:?}", r.skipped_kinds);
    assert_eq!(r.skipped_kinds.get("references to missing blocks"), Some(&1), "{:?}", r.skipped_kinds);
    assert!(r.skipped >= 3, "{:?}", r.skipped_kinds);
    assert!(!r.skipped_words().is_empty());
}

#[test]
fn caps_refuse_or_stop_in_words() {
    let big = vec![b' '; Caps::UNDERLAY.max_bytes + 1];
    let e = read(&big, &Caps::UNDERLAY).unwrap_err().to_string();
    assert!(e.contains("larger than 16 MB"), "{e}");
    let caps = Caps { max_shapes: 100, ..Caps::UNDERLAY };
    let ents: String = (0..101).map(|i| line("0", f64::from(i))).collect();
    let r = read(dxf(&[], &ents).as_bytes(), &caps).unwrap();
    assert_eq!((r.over, r.prims.len()), (Some(Over::Shapes), 100));
    assert_eq!(Over::Shapes.words(&caps), "The drawing has more than 100 shapes.");
    for garbage in [b"\xff\xfe\x00".as_slice(), b"0\nSECTION\n2\nENTITIES\n0\nLINE\n10\nnot a number\n", b""] {
        let _ = read(garbage, &Caps::UNDERLAY);
    }
}

#[test]
fn a_block_that_fans_out_stops_at_the_visit_cap() {
    // A holds ten references to itself: ten to the eighth entities at depth 8 without a visit cap.
    let body: String = (0..10).map(|_| insert("0", "A")).collect();
    let started = std::time::Instant::now();
    let r = read(dxf(&[("A", body)], &insert("0", "A")).as_bytes(), &Caps::UNDERLAY).unwrap();
    assert_eq!(r.over, Some(Over::Visits));
    assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    let words = Over::Visits.words(&Caps::UNDERLAY);
    assert!(words.contains("entities after its blocks are exploded"), "{words}");
}

#[test]
fn references_to_one_long_polyline_stop_at_the_point_cap() {
    let vertices: String = (0..1000)
        .map(|i| {
            format!(
                "10
{}
20
{}
",
                i % 100,
                i / 100
            )
        })
        .collect();
    let poly = format!(
        "0
LWPOLYLINE
8
0
90
1000
70
0
{vertices}"
    );
    let refs: String = (0..10).map(|_| insert("0", "P")).collect();
    let caps = Caps { max_points: 5_000, ..Caps::UNDERLAY };
    let r = read(dxf(&[("P", poly)], &refs).as_bytes(), &caps).unwrap();
    assert_eq!((r.over, r.prims.len()), (Some(Over::Points), 5));
}

#[test]
fn a_16_mb_file_of_short_lines_is_read_within_2_seconds() {
    let mut ents = String::with_capacity(Caps::UNDERLAY.max_bytes);
    let mut i = 0usize;
    loop {
        let l = format!("0\nLINE\n8\nV\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", i % 400, (i / 400) % 280, i % 400 + 1, (i / 400) % 280);
        if ents.len() + l.len() + 64 > Caps::UNDERLAY.max_bytes {
            break;
        }
        ents.push_str(&l);
        i += 1;
    }
    let text = dxf(&[], &ents);
    assert!(text.len() <= Caps::UNDERLAY.max_bytes && text.len() > Caps::UNDERLAY.max_bytes - 1024);
    let started = std::time::Instant::now();
    let r = read(text.as_bytes(), &Caps::UNDERLAY).unwrap();
    let took = started.elapsed();
    assert_eq!((r.over, r.prims.len()), (Some(Over::Shapes), Caps::UNDERLAY.max_shapes));
    // 2 s in an optimised build; an unoptimised test build gets more room.
    let limit = if cfg!(debug_assertions) { 10.0 } else { 2.0 };
    assert!(took.as_secs_f64() < limit, "{took:?}");
}
