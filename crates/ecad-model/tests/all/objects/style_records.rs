//! Style records hold a typed
//! body of their own catalogue. A wire type reads and writes its typed fields, refuses an unknown
//! field or a value in a form it does not store, and cannot be filed under another catalogue.

use ecad_model::geometry::units::Mm;
use ecad_model::objects::styles::wire::{Insulation, LineColour, LineLook};
use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine, WireSizes};
use ecad_model::objects::styles::{StyleBody, WireType};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{Author, Ledger, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef};

/// One size, in one colour.
fn sized(size: &str, colours: &str) -> WireSizes {
    let mut all = WireSizes::default();
    let colour = SizeColour::new(Colours::parse(colours).unwrap());
    all.put(SizeLine { colours: vec![colour], ..SizeLine::new(WireSize::parse(size).unwrap()) }).unwrap();
    all
}

fn earth() -> WireType {
    WireType {
        manufacturer: Some("Wire Works".parse().unwrap()),
        sizes: sized("6", "GN/YE"),
        insulation: Some(Insulation::Pvc),
        look: LineLook { line_colour: Some(LineColour::Wire), line_weight: Some(Mm(0.35)), ..LineLook::default() },
        ..WireType::default()
    }
}

#[test]
fn a_wire_type_round_trips_as_its_typed_fields() {
    let rec = StyleRecord::new("Earth 6", StyleBody::Wire(earth()));
    let v = serde_json::to_value(&rec).unwrap();
    assert_eq!(v["body"]["wire"]["sizes"][0]["colours"][0]["colours"], "GN/YE", "{v}");
    assert_eq!(v["body"]["wire"]["insulation"], "pvc", "{v}");
    assert_eq!(v["body"]["wire"]["sizes"][0]["size"], "6", "{v}");
    let back: StyleRecord = serde_json::from_value(v).unwrap();
    assert_eq!(back, rec);
    assert_eq!(back.catalogue(), StyleCatalogue::Wire);
}

#[test]
fn a_wire_type_with_an_unknown_field_or_word_does_not_read() {
    let good = serde_json::to_value(StyleRecord::new("Earth", StyleBody::Wire(earth()))).unwrap();
    let cases = [
        ("an unknown field", serde_json::json!({"colour": "BU"})),
        ("a size of its own", serde_json::json!({"size": "6"})),
        ("a potential of its own", serde_json::json!({"potential": ecad_model::connectivity::wiring::default_potential_id("PE")})),
        ("an unknown insulation", serde_json::json!({"insulation": "paper"})),
        ("a colour not in its stored form", serde_json::json!({"look": {"line_colour": "blue"}})),
        ("text with a hidden character", serde_json::json!({"manufacturer": "Wire\u{200b} Works"})),
    ];
    for (what, patch) in cases {
        let mut v = good.clone();
        for (k, x) in patch.as_object().unwrap() {
            v["body"]["wire"][k] = x.clone();
        }
        assert!(serde_json::from_value::<StyleRecord>(v).is_err(), "{what} is refused");
    }
    // A body of no catalogue is refused too.
    let mut v = good;
    v["body"] = serde_json::json!({"stamp": {}});
    assert!(serde_json::from_value::<StyleRecord>(v).is_err());
}

#[test]
fn a_record_is_filed_only_under_its_own_catalogue() {
    let mut l = Ledger::new(72);
    let id = StyleRef::Own(7);
    let set = |catalogue| Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue,
        id: id.clone(),
        before: None,
        after: Some(StyleRecord::new("Earth", StyleBody::Wire(earth()))),
    };
    assert!(l.commit(Author::User, "wrong", vec![set(StyleCatalogue::Text)]).is_err(), "a wire type is no text style");
    l.commit(Author::User, "right", vec![set(StyleCatalogue::Wire)]).unwrap();
    let r = ecad_model::objects::styles::record(l.document(), StyleLayer::Project, StyleCatalogue::Wire, &id).unwrap();
    assert_eq!(r.body.wire().and_then(|w| w.insulation), Some(Insulation::Pvc));
}

/// Text styles: typed font, cap height, weight and colour; a value in any other
/// form does not read.
#[test]
fn a_text_style_reads_its_typed_fields_only() {
    use ecad_model::objects::styles::TextStyle;
    use ecad_model::objects::styles::text::{Font, StyleColour, Weight};
    let t = TextStyle { font: Font::parse("Plex"), height: Some(Mm(3.5)), weight: Some(Weight::Bold), colour: StyleColour::parse("#C62828") };
    let v = serde_json::to_value(StyleRecord::new("Big", StyleBody::Text(t.clone()))).unwrap();
    assert_eq!(v["body"]["text"], serde_json::json!({"font": "Plex", "height": 3.5, "weight": "bold", "colour": "#c62828"}));
    assert_eq!(serde_json::from_value::<StyleRecord>(v.clone()).unwrap().body, StyleBody::Text(t));
    for (k, bad) in [
        ("height", serde_json::json!("3")),
        ("weight", serde_json::json!("heavy")),
        ("colour", serde_json::json!("blue")),
        ("size", serde_json::json!(1)),
    ] {
        let mut w = v.clone();
        w["body"]["text"][k] = bad;
        assert!(serde_json::from_value::<StyleRecord>(w).is_err(), "{k}");
    }
    assert_eq!(StyleColour::parse("none"), Some(StyleColour::None));
    assert_eq!(StyleColour::parse("blu").map(|c| c.to_string()).as_deref(), Some("BU"));
}

/// Location styles: typed line, colours and label style; strict read.
#[test]
fn a_location_style_reads_its_typed_fields_only() {
    use ecad_model::objects::styles::LocationStyle;
    use ecad_model::objects::styles::text::StyleColour;
    use ecad_model::objects::styles::wire::LineType;
    let l = LocationStyle {
        line_type: Some(LineType::Dashdot),
        line_weight: Some(Mm(0.5)),
        line_colour: StyleColour::parse("RD"),
        label_style: StyleRef::parse("tag"),
        fill: Some(StyleColour::None),
    };
    let v = serde_json::to_value(StyleRecord::new("Panel", StyleBody::Location(l.clone()))).unwrap();
    assert_eq!(v["body"]["location"]["label_style"], "tag");
    assert_eq!(serde_json::from_value::<StyleRecord>(v.clone()).unwrap().body, StyleBody::Location(l));
    for (k, bad) in [("line_type", serde_json::json!("wavy")), ("label_style", serde_json::json!("Tag!")), ("glow", serde_json::json!(1))] {
        let mut w = v.clone();
        w["body"]["location"][k] = bad;
        assert!(serde_json::from_value::<StyleRecord>(w).is_err(), "{k}");
    }
}

/// Rating tables: the source is one line, the rows validated text; strict read.
#[test]
fn a_rating_table_reads_its_typed_fields_only() {
    use ecad_model::naming::text::{LongText, Text};
    use ecad_model::objects::styles::RatingTable;
    let t = RatingTable { source: Text::new("made up").ok(), rows: LongText::new("kind,a\ncapacity,1").ok() };
    let v = serde_json::to_value(StyleRecord::new("T1", StyleBody::RatingTable(t.clone()))).unwrap();
    assert_eq!(serde_json::from_value::<StyleRecord>(v.clone()).unwrap().body, StyleBody::RatingTable(t));
    for (k, bad) in [("source", serde_json::json!("two\nlines")), ("rows", serde_json::json!("a\u{202e}b")), ("rated", serde_json::json!(1))] {
        let mut w = v.clone();
        w["body"]["ratingtable"][k] = bad;
        assert!(serde_json::from_value::<StyleRecord>(w).is_err(), "{k}");
    }
}

/// Page types: typed sheet, frame, title block, switches and holds; strict read.
#[test]
fn a_page_type_reads_its_typed_fields_only() {
    use ecad_model::objects::styles::PageType;
    use ecad_model::objects::styles::page::{Holds, TypeBlock, TypeFrame, TypeSheet};
    let t = PageType {
        sheet: TypeSheet::parse("A2"),
        frame: TypeFrame::parse("project"),
        title_block: TypeBlock::parse("frame"),
        zones: Some(false),
        checks: Some(true),
        holds: Some(Holds::Report),
        scale: Some(ecad_model::objects::panel::Scale::S5),
    };
    let v = serde_json::to_value(StyleRecord::new("Wide", StyleBody::Page(t.clone()))).unwrap();
    assert_eq!(v["body"]["page"]["frame"], "project");
    assert_eq!(serde_json::from_value::<StyleRecord>(v.clone()).unwrap().body, StyleBody::Page(t));
    assert_eq!(v["body"]["page"]["scale"], "1:5");
    for (k, bad) in [
        ("zones", serde_json::json!("maybe")),
        ("holds", serde_json::json!("x")),
        ("title_block", serde_json::json!("Big!")),
        ("scale", serde_json::json!("1:3")),
    ] {
        let mut w = v.clone();
        w["body"]["page"][k] = bad;
        assert!(serde_json::from_value::<StyleRecord>(w).is_err(), "{k}");
    }
}

/// Frame styles: typed weights, colour, switches, sheet, margins, block and title
/// block; strict read.
#[test]
fn a_frame_style_reads_its_typed_fields_only() {
    use ecad_model::objects::styles::FrameStyle;
    use ecad_model::objects::styles::frame::{BlockAt, FrameMargins, FrameSheet};
    let f = FrameStyle {
        border_weight: Some(Mm(0.7)),
        grid_labels: Some(false),
        sheet: FrameSheet::parse("page"),
        margins: ecad_model::document::sheet::parse_margins("15,10,12,8").map(FrameMargins),
        block: Some(BlockAt::BottomRight),
        title_block: Some(ecad_model::objects::title_block::TitleBlockLayout::blank(180.0, 40.0)),
        ..FrameStyle::default()
    };
    let v = serde_json::to_value(StyleRecord::new("A2", StyleBody::Frame(f.clone()))).unwrap();
    assert_eq!(v["body"]["frame"]["margins"], "15,10,12,8");
    assert_eq!(serde_json::from_value::<StyleRecord>(v.clone()).unwrap().body, StyleBody::Frame(f));
    for (k, bad) in [
        ("margins", serde_json::json!("1,2")),
        ("sheet", serde_json::json!("A9")),
        ("block", serde_json::json!("top")),
        ("stamp", serde_json::json!({})),
    ] {
        let mut w = v.clone();
        w["body"]["frame"][k] = bad;
        assert!(serde_json::from_value::<StyleRecord>(w).is_err(), "{k}");
    }
}

/// Cable types: typed size, rating, core colours or scheme, part, offer,
/// shield, armour and diameter; strict read.
#[test]
fn a_cable_type_reads_its_typed_fields_only() {
    use ecad_model::objects::styles::CableType;
    use ecad_model::objects::styles::cable::{CoreColours, CoreOffer, CoreScheme, Earth, Shield};
    let c = CableType {
        size: WireSize::parse("1.5"),
        core_colours: CoreColours::parse("BN,BK,GY,GNYE"),
        core_scheme: Some(CoreScheme::Harmonised),
        cores: Some(CoreOffer::Counted { n: 4, earth: Earth::With, size: None }),
        shield: Some(Shield::OverallAndPairs),
        outer_diameter: Some(Mm(9.5)),
        armoured: Some(true),
        ..CableType::default()
    };
    let v = serde_json::to_value(StyleRecord::new("H07", StyleBody::Cable(c.clone()))).unwrap();
    assert_eq!(v["body"]["cable"]["core_colours"], "BN,BK,GY,GN/YE");
    assert_eq!(v["body"]["cable"]["cores"], serde_json::json!({"counted": {"n": 4, "earth": "with"}}));
    assert_eq!(v["body"]["cable"]["shield"], "overall+pairs");
    assert_eq!(serde_json::from_value::<StyleRecord>(v.clone()).unwrap().body, StyleBody::Cable(c));
    for (k, bad) in [
        ("core_scheme", serde_json::json!("rainbow")),
        ("core_colours", serde_json::json!("BN,GNYE")),
        ("cross_section", serde_json::json!("1.5")),
        ("gland", serde_json::json!("M20")),
    ] {
        let mut w = v.clone();
        w["body"]["cable"][k] = bad;
        assert!(serde_json::from_value::<StyleRecord>(w).is_err(), "{k}");
    }
}

/// A core offer is typed: a count with its earth and size, groups, or labels as typed; it shows as written.
#[test]
fn a_core_offer_names_its_cores() {
    use ecad_model::objects::styles::cable::{CoreOffer, Earth};
    let counted = CoreOffer::Counted { n: 7, earth: Earth::With, size: WireSize::parse("1.5") };
    assert_eq!(counted.to_string(), "7G1.5");
    let cores = counted.cores();
    assert_eq!(cores.len(), 7);
    assert_eq!(cores.iter().filter(|c| c.earth).count(), 1);
    assert_eq!(counted.size(), WireSize::parse("1.5"));
    let grouped = CoreOffer::Grouped { groups: 4, per_group: 2, size: WireSize::parse("0.25") };
    assert_eq!(grouped.to_string(), "4x2x0.25");
    assert_eq!(grouped.labels(), ["1a", "1b", "2a", "2b", "3a", "3b", "4a", "4b"]);
    assert_eq!(grouped.cores().iter().filter_map(|c| c.group).collect::<Vec<_>>(), [1, 1, 2, 2, 3, 3, 4, 4]);
    let listed: CoreOffer = serde_json::from_value(serde_json::json!({"listed": ["2"]})).unwrap();
    assert_eq!(listed.labels(), ["2"]);
    assert_eq!(serde_json::to_value(&counted).unwrap(), serde_json::json!({"counted": {"n": 7, "earth": "with", "size": "1.5"}}));
    assert_eq!(CoreOffer::Counted { n: 3, earth: Earth::Unsaid, size: WireSize::parse("2.5") }.to_string(), "3x2.5");
}

/// Cores of more than one size: each core has the size of its part, and what no cable has does not read.
#[test]
fn a_core_offer_by_size_gives_each_core_its_size() {
    use ecad_model::objects::styles::cable::CoreOffer;
    let stored = serde_json::json!({"by_size": [{"n": 2, "per_group": 2, "size": "0.5"}, {"n": 3, "earth": "with", "size": "1.5"}]});
    let offer: CoreOffer = serde_json::from_value(stored.clone()).unwrap();
    assert_eq!((offer.to_string().as_str(), offer.size()), ("2x2x0.5+3G1.5", None));
    let cores: Vec<String> = offer.cores().iter().map(|c| format!("{} {}", c.label, c.size.unwrap())).collect();
    assert_eq!(cores, ["1a 0.5", "1b 0.5", "2a 0.5", "2b 0.5", "1 1.5", "2 1.5", "GNYE 1.5"]);
    assert_eq!(serde_json::to_value(&offer).unwrap(), stored);
    for bad in [
        serde_json::json!([{"n": 4, "size": "2.5"}]),
        serde_json::json!([{"n": 4, "size": "2.5"}, {"n": 0, "size": "1.5"}]),
        serde_json::json!([{"n": 4, "size": "2.5"}, {"n": 2, "per_group": 4, "size": "1.5"}]),
        serde_json::json!([{"n": 4, "earth": "with", "size": "2.5"}, {"n": 2, "earth": "with", "size": "1.5"}]),
        serde_json::json!([{"n": 90, "size": "2.5"}, {"n": 20, "size": "1.5"}]),
    ] {
        assert!(serde_json::from_value::<CoreOffer>(serde_json::json!({"by_size": bad})).is_err(), "{bad}");
    }
}
