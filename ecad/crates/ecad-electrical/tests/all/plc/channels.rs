//! Rules of `plc::channels` (moved from its unit tests): a document or text in, a result out.

use ecad_electrical::plc::channels::*;
use ecad_electrical::plc::rack::CardType;
use ecad_model::*;
use std::collections::BTreeSet;

#[test]
fn keys_parse_only_their_own_form() {
    let parse = |k: &str| k.parse::<PointKey>().ok().and_then(|k| k.channel());
    assert_eq!(parse(".3.in"), Some((3, ChannelRole::In)));
    assert_eq!(parse(".0.+"), Some((0, ChannelRole::Plus)));
    assert_eq!(parse(".2.C/Q"), Some((2, ChannelRole::Cq)));
    for bad in [".3", ".-1.in", ".3.nope", ".99999.in", "3.in", "..in", ".3.in.x", ""] {
        assert_eq!(parse(bad), None, "{bad}");
    }
    assert_eq!(key(3, ChannelRole::In).map(|k| k.to_string()).as_deref(), Some(".3.in"));
    assert_eq!(key(MAX_INDEX + 1, ChannelRole::In), None);
    assert_eq!(parse_ch_key("plc.ch.12.text"), Some((12, "text")));
    assert_eq!(parse_ch_key("plc.ch.x.text"), None);
    assert_eq!(parse_ch_key("plc.ch.1.other"), None);
}

#[test]
fn pin_layouts() {
    let doc = Document::default();
    let mut used = BTreeSet::new();
    assert_eq!(pins_for(&doc, None, 4, 0, &[ChannelRole::Plus, ChannelRole::Minus], &mut used), ["1", "5"]);
    assert_eq!(pins_for(&doc, None, 4, 1, &[ChannelRole::Plus, ChannelRole::Minus], &mut used), ["2", "6"]);
    let mut used = BTreeSet::new();
    assert_eq!(pins_for(&doc, None, 16, 3, &[ChannelRole::In], &mut used), ["4"]);
    // A taken pin moves on to the next free whole number.
    let mut used: BTreeSet<String> = ["4".to_string()].into();
    assert_eq!(pins_for(&doc, None, 16, 3, &[ChannelRole::In], &mut used), ["5"]);
}

/// The built-in card types' channel points read, and each (card type, signal) the data lists has a
/// cell drawing exactly its points, one point pitch apart.
#[test]
fn card_points_data_reads() {
    use ecad_electrical::plc::points;
    let data = points::read(points::DATA_TEXT).unwrap_or_else(|e| panic!("plc_cards.toml: {e}"));
    assert_eq!(&data, points::table(), "the table is the data");
    let mut cells = 0;
    for (t, signal, want) in data.entries() {
        let cell = points::cell_for(t, signal).unwrap_or_else(|| panic!("{t:?} {signal:?} has no cell"));
        assert_eq!(points::cell_of(cell), Some((t, signal)), "{t:?} {signal:?} is drawn by a cell of another signal");
        let (w, at) = points::cell_shape(cell).unwrap_or_else(|| panic!("{cell} has no shape"));
        let drawn: Vec<ChannelRole> = at.iter().map(|(r, _)| *r).collect();
        assert_eq!(drawn, want, "{cell} draws its card's points in order");
        assert!(at.windows(2).all(|p| (p[1].1 - p[0].1 - points::POINT_PITCH).abs() < 1e-9), "{cell}: one pitch apart");
        assert!(at.iter().all(|(_, x)| x.abs() < w / 2.0), "{cell}: points inside the cell");
        cells += 1;
    }
    assert!(cells > CardType::ALL.iter().filter(|t| t.has_channels()).count(), "a signal of its own is listed");
    // A signal the data does not list takes the card type's own points.
    assert_eq!(data.of(CardType::Rtd, Some(ecad_model::objects::plc::Signal::Rtd)), data.of(CardType::Rtd, None));
    assert_ne!(data.of(CardType::Rtd, Some(ecad_model::objects::plc::Signal::Thermocouple)), data.of(CardType::Rtd, None));
    for bad in [
        "[ai]\npoints = [\"U+\", \"U+\"]",
        "[ai]\npoints = [\"V+\"]",
        "[xx]\npoints = [\"in\"]",
        "[rtd]\npoints = [\"+\"]\n[rtd.signals]\ncold = [\"+\"]",
        "[ai]\npoints = []",
        "[ai]\nroles = [\"in\"]",
    ] {
        assert!(points::read(bad).is_err(), "{bad}");
    }
}
