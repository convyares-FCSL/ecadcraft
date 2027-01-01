//! Rules of `terminal_strips` (moved from its unit tests): a document or text in, a result out.

use ecad_electrical::cables::cores::*;
use ecad_electrical::terminal_strips::*;
use ecad_model::Core;
use ecad_model::*;

#[test]
fn offers_read_and_refuse_with_a_way_forward() {
    let pos = |t: &str| parse_offer(&Document::default(), t).map(|o| (o.positions, o.pe));
    assert_eq!(pos("12"), Ok((12, 0)));
    assert_eq!(pos(" 12 + 2pe "), Ok((14, 2)), "12 feed-through and 2 PE");
    assert_eq!(pos("0+2PE"), Ok((2, 2)));
    assert_eq!(pos("12+2PE+4x3"), Ok((18, 2)), "type codes");
    assert!(parse_offer(&Document::default(), "990+10PE").is_err(), "999 in all");
    assert_eq!(parse_offer(&Document::default(), "12 + 2 PE").map(|o| o.text()), Ok("12+2PE".into()), "written as typed codes, no spaces");
    assert!(parse_offer(&Document::default(), "12X").unwrap_err().to_string().contains("Write 12, 12+2PE or 12+4x3"));
    assert!(parse_offer(&Document::default(), "1000").is_err());
    assert!(parse_offer(&Document::default(), "0").is_err());
    assert_eq!(parse_offer(&Document::default(), "2+3PE").map(|o| o.text()), Ok("2+3PE".into()));
    assert!(parse_offer(&Document::default(), &"9".repeat(10_000)).is_err());
}

#[test]
fn core_offers_from_cores_and_from_type() {
    let labels = |t: &str| parse_core_offer(t).map(|o| o.labels());
    let shown = |t: &str| parse_core_offer(t).map(|o| o.to_string());
    assert_eq!(labels("3").unwrap(), ["1", "2", "3"]);
    assert_eq!(labels("3g").unwrap(), ["1", "2", GNYE]);
    assert_eq!(labels("3X").unwrap(), ["1", "2", "3"]);
    assert_eq!(labels("BN, BK ,GNYE").unwrap(), ["BN", "BK", "GNYE"]);
    assert!(parse_core_offer("7Q").unwrap_err().to_string().contains("Write 7, 7G, 5X, 4x2x0.25 (pairs)"));
    assert!(parse_core_offer("1000").is_err());
    assert!(parse_core_offer("BN,BN").is_err());
    assert!(parse_core_offer("BN,,BK").is_err());
    assert!(parse_core_offer("2,").is_err(), "no trailing comma: a list of one is the record");
    assert_eq!(labels("2").unwrap(), ["1", "2"], "a bare number is a count");
    assert_eq!(labels(r#"{"listed": ["2"]}"#).unwrap(), ["2"]);
    assert_eq!(shown("7g"), Ok("7G".into()));
    assert_eq!(shown("7G1.5"), Ok("7G1.5".into()));
    assert_eq!(shown("5X"), Ok("5X".into()));
    assert_eq!(shown("3x2.5"), Ok("3x2.5".into()));
    assert_eq!(shown("4x2x0.25"), Ok("4x2x0.25".into()));
    assert_eq!(shown("BN,BK"), Ok("BN, BK".into()));
    let one = parse_core_offer(r#"{"listed": ["2"]}"#).unwrap();
    assert_eq!(parse_core_offer(&offer_record(&one)), Ok(one), "the record reads back exactly");
    assert_eq!(type_offer("YSLY-JZ 7G1.5").map(|o| o.to_string()).as_deref(), Some("7G1.5"));
    assert_eq!(type_offer("H07RN-F"), None);
    assert_eq!(type_offer("12G"), None);
}

/// The core notations of a cable type.
#[test]
fn cable_type_notations() {
    let cores = |t: &str| {
        let n = type_notation(t).unwrap_or_else(|| panic!("no count in {t}"));
        (n.cores(), n.labels().iter().filter(|l| *l == GNYE).count(), n.group)
    };
    assert_eq!(cores("12G0.5"), (12, 1, 1));
    assert_eq!(cores("12X0.5"), (12, 0, 1));
    assert_eq!(cores("4(2x0.25)"), (8, 0, 2), "4 pairs, never 2 cores");
    assert_eq!(cores("4x2x0.25"), (8, 0, 2));
    assert_eq!(cores("4 x 2 x 0.25"), (8, 0, 2));
    assert_eq!(cores("3x1.5"), (3, 0, 1));
    assert_eq!(cores("3x2.5"), (3, 0, 1), "2.5 mm² is no pair");
    assert_eq!(cores("LiYCY (TP) 4x2x0.25"), (8, 0, 2));
    assert_eq!(cores("YSLY-JZ 7G1.5"), (7, 1, 1));
    assert_eq!(cores("YSLY-OZ 7X1.5"), (7, 0, 1));
    assert_eq!(cores("YSLY-JZ 7x1.5"), (7, 1, 1), "-JZ means G");
    assert_eq!(cores("YSLY-OZ 7x1.5"), (7, 0, 1), "-OZ means X");
    assert_eq!(cores("LiYY 3(3x0.5)"), (9, 0, 3));
    let pairs = type_notation("4(2x0.25)").map(Notation::labels).unwrap_or_default();
    assert_eq!(pairs.get(..3), Some(&["1a".to_string(), "1b".to_string(), "2a".to_string()][..]));
    assert_eq!(type_offer("4x2x0.25").map(|o| o.to_string()).as_deref(), Some("4x2x0.25"));
    assert_eq!(parse_core_offer("4(2x0.25)").map(|o| o.labels().len()), Ok(8));
    assert!(type_notation(&"9".repeat(10_000)).is_none());
    assert!(type_notation("60x2x0.5").is_none(), "120 cores is past the cap");
}

#[test]
fn stored_cores_meet_the_offer_by_label() {
    let m = |core: Option<&str>| Core::on_wire(WireId(1), core.and_then(|c| ecad_model::CoreLabel::new(c).ok()));
    let free = |core: &str| Core::unplaced(ecad_model::CoreLabel::new(core).ok());
    let offer = |t: &str| Some((parse_core_offer(t).unwrap().labels(), OfferSource::Cores, t.to_string()));
    let c = count_cores(offer("7G"), &[m(Some("1")), m(Some("2")), m(Some("3")), m(Some("4")), m(Some("5")), free("6"), free(GNYE)]);
    assert_eq!(c.used(), 5);
    assert_eq!(c.spare, ["6", GNYE]);
    assert_eq!(c.spare_text().as_deref(), Some("2 (6, GNYE)"));
    assert_eq!(c.matched[2].as_deref(), Some("3"));
    assert_eq!(c.matched[5], None, "an unplaced core is on no line");
    // No order-based matching: an unlabelled placed core is over, never given a free label.
    let c = count_cores(offer("3"), &[m(Some("1")), m(Some("1")), m(None), free("2")]);
    assert_eq!(c.twice, [1]);
    assert_eq!(c.over, [1, 2]);
    assert_eq!(c.spare, ["2"]);
    let c = count_cores(None, &[m(None), m(None)]);
    assert_eq!(c.used(), 2);
    assert_eq!(c.spare_text(), None);
}
