//! Rules of `terminal_strips::accessories` (moved from its unit tests): a document or text in, a result out.

use ecad_electrical::terminal_strips::accessories::*;
use ecad_model::objects::devices::{GapItem, StripPart};

#[test]
fn places_and_values() {
    assert_eq!(parse_items(" End plate , end-stop ", false).ok(), Some(vec![Acc::Gap(GapItem::EndPlate), Acc::Gap(GapItem::EndStop)]));
    assert_eq!(parse_items(" ", false).ok(), Some(Vec::new()));
    assert!(parse_items("plate", false).unwrap_err().to_string().contains("Write one of end_stop, end_plate, partition, strip_label"));
    assert!(parse_items("partition", true).unwrap_err().to_string().contains("Only marker goes on a position"));
    assert!(parse_items("marker", false).is_err());
    assert!(parse_items(&"end_stop,".repeat(9), false).is_err());
    assert!(parse_items(&"end_stop,".repeat(1000), false).is_err());
    // One of a name of its own, which is the built-in when that is its name; a name is a name.
    assert_eq!(
        parse_items("custom: Cable foot, custom:End stop", false).unwrap().iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["custom:Cable foot", "end_stop"]
    );
    assert!(parse_items("custom:", false).is_err());
    // A gap item and the part it is bought as: an end plate after a PE position is the PE end plate.
    assert_eq!(Acc::Gap(GapItem::EndPlate).part(true), StripPart::EndPlatePe);
    assert_eq!(Acc::Gap(GapItem::EndPlate).part(false), StripPart::EndPlate);
    assert!(check_label(&"x".repeat(17)).is_err());
}
