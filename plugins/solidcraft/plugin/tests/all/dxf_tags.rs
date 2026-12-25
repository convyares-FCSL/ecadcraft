//! Tags added to SolidCraft's DXF: where and how high each sits, and that the file stays well formed.

use ecad_solidcraft_plugin::Error;
use ecad_solidcraft_plugin::dxf_tags::{LAYER, MAX_HEIGHT_MM, MIN_HEIGHT_MM, TITLE_HEIGHT_MM, TITLE_LAYER, Tag, add, tag_in, title_under};

use crate::common::{dxf_texts, sheet_dxf};

fn square(lo: [f64; 2], side: f64) -> Vec<[f64; 2]> {
    vec![lo, [lo[0] + side, lo[1]], [lo[0] + side, lo[1] + side], [lo[0], lo[1] + side]]
}

/// For each group `0`/`after` (or header variable `after`), the value of the first group with `code` after it.
fn value_after(dxf: &str, after: &str, code: &str) -> Vec<String> {
    let lines: Vec<&str> = dxf.lines().collect();
    let groups: Vec<(&str, &str)> = lines.chunks(2).filter(|c| c.len() == 2).map(|c| (c[0].trim(), c[1].trim())).collect();
    let starts = |g: &(&str, &str)| *g == ("0", after) || (after.starts_with('$') && *g == ("9", after));
    (0..groups.len())
        .filter(|&i| starts(&groups[i]))
        .filter_map(|i| groups.iter().skip(i + 1).find(|x| x.0 == code).map(|v| v.1.to_string()))
        .collect()
}

#[test]
fn a_tag_is_centred_in_its_outline_as_high_as_fits_within_the_readable_range() {
    let big = tag_in("-K01", &square([100.0, 100.0], 40.0)).unwrap();
    assert_eq!(big.at, [120.0, 120.0]);
    assert_eq!(big.height, MAX_HEIGHT_MM, "a large outline gets the largest tag");
    let mid = tag_in("-K01", &square([0.0, 0.0], 8.0)).unwrap();
    assert!(mid.height > MIN_HEIGHT_MM && mid.height < MAX_HEIGHT_MM, "a small outline a smaller tag: {}", mid.height);
    assert!(mid.height * 0.7 * 4.0 <= 8.0, "it fits across its outline");
    let tiny = tag_in("-K01", &square([0.0, 0.0], 1.0)).unwrap();
    assert_eq!(tiny.height, MIN_HEIGHT_MM, "never smaller than can be read");
    assert!(tag_in("", &square([0.0, 0.0], 10.0)).is_none() && tag_in("-K1", &[]).is_none());
}

#[test]
fn tags_are_text_on_their_own_layer_with_fresh_handles_and_the_rest_of_the_file_kept() {
    let dxf = sheet_dxf(0);
    let tags = [Tag { text: "-K01".into(), at: [120.0, 80.5], height: 3.5 }, Tag { text: "-S1 Ü^".into(), at: [300.0, 150.0], height: 2.0 }];
    let out = add(&dxf, &tags, &[]).unwrap();
    let texts = dxf_texts(&out);
    assert_eq!(texts.len(), 2);
    assert_eq!((texts[0].0.as_str(), texts[0].1.as_str(), texts[0].2, texts[0].3), (LAYER, "-K01", [120.0, 80.5], 3.5));
    assert_eq!(texts[1].1, r"-S1 \U+00DC^", "outside ASCII escaped, a caret kept from being a control code");
    // The tags' layer is in the table, which counts it.
    assert!(value_after(&out, "LAYER", "2").contains(&LAYER.to_string()));
    assert_eq!(value_after(&out, "TABLE", "70")[0], "2");
    // Handles: three new ones (the layer, then the two texts) from the seed on, and the seed moved past them.
    let handles: Vec<String> = value_after(&out, "TEXT", "5");
    assert_eq!(handles, ["20F", "210"], "the layer took 20E, the seed");
    assert_eq!(value_after(&out, "$HANDSEED", "5"), ["211"]);
    assert!(out.contains("\r\n") && !out.replace("\r\n", "").contains('\n'), "line ends kept as SolidCraft wrote them");
    assert!(out.contains(" 10\r\n410.0\r\n"), "SolidCraft's entities are kept");
    assert!(out.trim_end().ends_with("EOF"));
    assert_eq!(add(&dxf, &[], &[]).unwrap(), dxf, "no tags, no change");
}

#[test]
fn a_dxf_without_what_tags_need_is_refused_in_words() {
    let tag = [Tag { text: "-K01".into(), at: [1.0, 1.0], height: 2.5 }];
    for (what, dxf) in [
        ("handle seed", sheet_dxf(0).replace("$HANDSEED", "$NOTHING")),
        ("layer table", sheet_dxf(0).replace("  2\r\nLAYER", "  2\r\nLAYERS")),
        ("model space", sheet_dxf(0).replace("*Model_Space", "*Elsewhere")),
        ("entities section", sheet_dxf(0).replace("ENTITIES", "OBJECTS")),
    ] {
        let r = add(&dxf, &tag, &[]);
        assert!(matches!(&r, Err(Error::Command { reason, .. }) if reason.contains(what)), "{what}: {r:?}");
    }
}

#[test]
fn a_view_title_sits_under_its_view_on_a_layer_of_its_own() {
    let t = title_under("Door", [200.0, 60.0], [300.0, 240.0], 15.0);
    assert_eq!(t.at[0], 250.0, "centred under the view");
    assert!(t.at[1] + t.height / 2.0 < 60.0, "below the view's lowest line: {t:?}");
    assert!(TITLE_HEIGHT_MM >= 2.5 && t.height == TITLE_HEIGHT_MM, "read easily on printed A3");
    let low = title_under("Door", [200.0, 14.0], [300.0, 240.0], 15.0);
    assert_eq!(low.at[1], 15.0, "never below the floor, so never in the sheet's border");

    let dxf = sheet_dxf(0);
    let tag = [Tag { text: "-K01".into(), at: [120.0, 80.0], height: 3.5 }];
    let out = add(&dxf, &tag, std::slice::from_ref(&t)).unwrap();
    let texts = dxf_texts(&out);
    assert_eq!(texts.iter().map(|x| (x.0.as_str(), x.1.as_str())).collect::<Vec<_>>(), [(LAYER, "-K01"), (TITLE_LAYER, "Door")]);
    let layers = value_after(&out, "LAYER", "2");
    assert!(layers.contains(&LAYER.to_string()) && layers.contains(&TITLE_LAYER.to_string()));
    assert_eq!(value_after(&out, "TABLE", "70")[0], "3", "both layers counted");
    assert_eq!(value_after(&out, "TEXT", "5"), ["210", "211"], "two layers took 20E and 20F");
    assert_eq!(value_after(&out, "$HANDSEED", "5"), ["212"]);
    let only_titles = add(&dxf, &[], &[t]).unwrap();
    assert!(!value_after(&only_titles, "LAYER", "2").contains(&LAYER.to_string()), "a layer with nothing on it is not added");
}
