//! The catalogue API: `Starter::quiet` is a `Quiet` enum read through `is_quiet`, `changeover_labels`
//! takes a set, and the prefix is `Starter::prefix()`, read from the defaults registry.

use ecad_electrical::symbols::groups::family_of;
use ecad_electrical::symbols::{self, Kind};
use ecad_model::SymbolFamily;

use ecad_electrical::symbols::anchors::{Anchor, HAlign, TextRole, VAlign};

use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_model::Word;

use crate::symbols::library::catalogue;

fn s(key: &str) -> &'static symbols::Starter {
    symbols::catalogue::by_key(key).unwrap_or_else(|| panic!("{key} missing"))
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn one<'a>(v: &'a [Anchor], f: impl Fn(&TextRole) -> bool, what: &str, key: &str) -> &'a Anchor {
    let m: Vec<&Anchor> = v.iter().filter(|a| f(&a.role)).collect();
    assert_eq!(m.len(), 1, "{key}: one {what} anchor");
    m[0]
}

/// Every entry is in the group of its kind.
#[test]
fn groups() {
    let first = [
        (SymbolFamily::Contacts, vec!["no", "nc", "power3", "pbno", "pbnc", "sel"]),
        (SymbolFamily::Actuators, vec!["coil", "motor3", "motor1", "motordc"]),
        (SymbolFamily::Protection, vec!["mcb1", "mcb2", "fuse"]),
        (SymbolFamily::Supplies, vec!["psu", "trafo"]),
        (SymbolFamily::Signals, vec!["lamp"]),
        (SymbolFamily::Terminals, vec!["terminal_block", "terminal_block_pe"]),
        (SymbolFamily::References, vec!["continuation", "continuation_filled", "continuation_hexagon"]),
        (SymbolFamily::Plc, vec!["di", "do"]),
    ];
    assert_eq!(first.iter().map(|(_, keys)| keys.len()).sum::<usize>(), 23);
    for (group, keys) in first {
        for k in keys {
            assert_eq!(s(k).group, group, "{k}");
        }
    }
    for e in symbols::catalogue::STARTERS.iter() {
        assert_ne!(e.group, SymbolFamily::Other, "{} says what it is", e.key);
        assert_eq!(family_of(e.iso_definition().unwrap()), e.group, "{}: a placed copy is in the same group", e.key);
    }
    for k in ["co", "swco", "power1", "power2", "power4", "ssrin", "ssrout"] {
        assert!(matches!(s(k).group, SymbolFamily::Contacts), "{k}");
    }
    for k in [
        "rcbo2",
        "rcd2",
        "rcd4",
        "fuse_terminal_block",
        "fusebank4",
        "fusebank6",
        "fusebank8",
        "fusebank10",
        "fusebank12",
        "isolator3",
        "mcb3",
        "mpcb3",
        "overload3",
        "ecp2",
        "ecp4",
        "ecp8",
        "ecpfeed",
        "ecpchannel",
        "ecpreset",
    ] {
        assert!(matches!(s(k).group, SymbolFamily::Protection), "{k}");
    }
    for k in [
        "prox3",
        "floatno",
        "floatnc",
        "rollerno",
        "rollernc",
        "interlocknc",
        "interlockno",
        "tc",
        "pressureno",
        "pressurenc",
        "flowno",
        "flownc",
        "photo3",
        "pressuretx",
        "flowtx",
        "leveltx",
        "gastx",
        "rtd3",
    ] {
        assert!(matches!(s(k).group, SymbolFamily::Sensors), "{k}");
    }
    for k in ["valve", "valve2", "heater"] {
        assert!(matches!(s(k).group, SymbolFamily::Actuators | SymbolFamily::Sensors), "{k}");
    }
    for e in catalogue().iter().filter(|e| e.block == 0x300) {
        assert!(matches!(s(&e.key).group, SymbolFamily::Connectors), "{}", e.key);
    }
    for e in catalogue().iter().filter(|e| e.block == 0x400) {
        assert!(matches!(s(&e.key).group, SymbolFamily::Plc), "{}", e.key);
    }
}

/// Each starter's kind: make and break contacts, connector halves, and fixed devices.
#[test]
fn kinds() {
    for k in ["co", "swco", "co_on_delay", "co_off_delay"] {
        assert_eq!(s(k).kind, Kind::ChangeOver, "{k}");
    }
    for k in ["power1", "power2", "power4", "ssrout", "ecpchannel", "ecpreset", "estop1", "estop2", "estop3", "sel3", "drivectl"] {
        assert_eq!(s(k).kind, Kind::Fixed { exclusive: false }, "{k}");
    }
    for k in ["floatno", "rollerno", "interlockno", "pressureno", "flowno", "no_on_delay", "no_off_delay"] {
        assert_eq!(s(k).kind, Kind::Contact { make: true }, "{k}");
    }
    for k in ["floatnc", "rollernc", "interlocknc", "pressurenc", "flownc", "nc_on_delay", "nc_off_delay"] {
        assert_eq!(s(k).kind, Kind::Contact { make: false }, "{k}");
    }
    for e in catalogue() {
        // The 24 mating halves are connector halves.
        if let Kind::ConnectorHalf { .. } = s(&e.key).kind {
            assert!(e.key.contains("socket") || e.key.contains("plug") || e.key.starts_with("dsub") || e.key.starts_with("m12"), "{}", e.key);
            continue;
        }
        let contacts = ["floatno", "rollerno", "interlockno", "floatnc", "rollernc", "interlocknc", "pressureno", "pressurenc", "flowno", "flownc"];
        let timed = ["no_on_delay", "nc_on_delay", "no_off_delay", "nc_off_delay", "co_on_delay", "co_off_delay"];
        if !["co", "swco", "power1", "power2", "power4", "ssrout", "ecpchannel", "ecpreset", "estop1", "estop2", "estop3", "sel3", "drivectl"]
            .iter()
            .chain(&contacts)
            .chain(&timed)
            .any(|k| *k == e.key)
        {
            assert_eq!(s(&e.key).kind, Kind::Fixed { exclusive: true }, "{}", e.key);
        }
    }
}

/// Quiet points per the catalogue's quiet lists; none for every other entry.
#[test]
fn quiet_lists() {
    let cat = catalogue();
    // Connector pins are quiet like connector bodies.
    for st in STARTERS.iter().filter(|s| !matches!(s.key.word(), "pinpair" | "pins" | "pinp")) {
        // PLC slot starters are checked with the PLC symbols.
        if crate::symbols::library::PLC_SLOT_STARTERS.contains(&st.key.word()) {
            continue;
        }
        let Ok(d) = st.iso_definition() else { panic!("{}", st.key) };
        let mut got: Vec<String> =
            d.connection_points.iter().filter(|t| symbols::rules::is_quiet(st, &t.key.to_string())).map(|t| t.key.to_string()).collect();
        got.sort();
        let mut want: Vec<String> = match st.key.word() {
            "ups" => ["13", "14"].map(String::from).to_vec(),
            "netswitch" => ["PE", "P1", "P1-2", "P1-3", "P1-4", "P1-5"].map(String::from).to_vec(),
            "rj45one" | "usbaone" | "usbbone" | "usbcone" => vec!["1".into()],
            "usbc" => d.connection_points.iter().map(|t| t.key.to_string()).collect(),
            "earthbar" => std::iter::once("1".to_string()).chain((2..=10).map(|n| format!("1-{n}"))).collect(),
            // A point of a single-line symbol takes no wire yet.
            _ if !st.goes_on_a_page() => d.connection_points.iter().map(|t| t.key.to_string()).collect(),
            key => cat.iter().find(|e| e.key == key).map(|e| e.quiet.clone()).unwrap_or_default(),
        };
        want.sort();
        assert_eq!(got, want, "{}", st.key);
    }
}

/// Prefixes are per symbol key, the project level is `settings.tag_prefixes`, and ratings have no
/// registry default: every symbol has a registered prefix entry with its built-in value; a project
/// value changes what resolves; a hostile stored value falls back.
#[test]
fn prefixes_are_registered_defaults() {
    use ecad_electrical::defaults;
    for e in catalogue() {
        let entry =
            defaults::symbols::prefix_entry(ecad_model::Word::parse(&e.key).unwrap()).unwrap_or_else(|| panic!("{}: no registry entry", e.key));
        assert_eq!(entry.key, format!("symbol.{}.prefix", e.key));
        assert!(ecad_drawing_style::REGISTRY.find(entry.key).is_some_and(|x| std::ptr::eq(x, entry)), "{}: listed in the registry", e.key);
        assert_eq!(defaults::symbols::builtin_prefix(&ecad_model::Document::default(), entry), e.prefix, "{}", e.key);
        assert_eq!(s(&e.key).prefix(), e.prefix, "{}: Starter::prefix reads the registry", e.key);
    }
    let mut doc = ecad_model::Document::default();
    assert_eq!(defaults::symbols::prefix(&doc, ecad_electrical::symbols::StarterKey::Valve), "MB");
    let valve = ecad_electrical::symbols::catalogue::by_key("valve").unwrap().symbol();
    doc.edit_parts(|parts| {
        parts.settings.tag_prefixes.insert(valve, ecad_model::naming::prefix::TagPrefix::typed("Y").unwrap());
    });
    assert_eq!(defaults::symbols::prefix(&doc, ecad_electrical::symbols::StarterKey::Valve), "Y");
    assert_eq!(defaults::symbols::prefix(&doc, ecad_electrical::symbols::StarterKey::Valve2), "MB", "only that key");
    // A bad prefix cannot be held at all (the file read refuses it).
    for bad in ["", "1", "K\u{0}", "TOOLONGPREFIXX", "\u{1F642}"] {
        assert!(ecad_model::naming::prefix::TagPrefix::typed(bad).is_none(), "{bad:?} refused");
    }
    // A device's rating has no registry default: no entry's key names a device group and one of that
    // group's rating field words (`motor.current`, `rating.motor.voltage`). The settings of the rating
    // checks (`rating.ambient`, `rating.supply_tolerance`) name no group; the rating-line templates
    // (`rating.template.motor`) and the BOM's rating columns name no field word: they say which fields
    // show, not a value.
    let groups = <ecad_model::objects::devices::DeviceGroup as Word>::ALL;
    let is_rating_value = |key: &str| {
        let words: Vec<&str> = key.split('.').collect();
        groups.iter().any(|g| words.contains(&g.word()) && g.rating_fields().iter().any(|f| words.contains(&f.word)))
    };
    for (key, want) in [("motor.current", true), ("rating.motor.voltage", true), ("rating.template.motor", false), ("print.colour", false)] {
        assert_eq!(is_rating_value(key), want, "{key}");
    }
    let rating_values: Vec<&str> = ecad_drawing_style::REGISTRY.entries().map(|x| x.key).filter(|k| is_rating_value(k)).collect();
    assert!(rating_values.is_empty(), "ratings have no registry default: {rating_values:?}");
}

/// The change-over rule itself: s = 1 + the highest sequence digit; refused after 9.
#[test]
fn changeover_rule() {
    let set = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<std::collections::BTreeSet<String>>();
    let used = |v: &[&str]| v.iter().map(|x| (*x).to_string()).collect::<Vec<String>>();
    assert_eq!(symbols::rules::changeover_labels(&set(&["A1", "A2"]), "-K01"), Ok(used(&["11", "12", "14"])));
    assert_eq!(symbols::rules::changeover_labels(&set(&["A1", "A2", "13", "14"]), "-K01"), Ok(used(&["21", "22", "24"])));
    assert_eq!(symbols::rules::changeover_labels(&set(&["81", "82", "84"]), "-K01"), Ok(used(&["91", "92", "94"])));
    assert_eq!(
        symbols::rules::changeover_labels(&set(&["93", "94"]), "-K01").map_err(|e| e.to_string()),
        Err("-K01 already has 9 contacts.".to_string())
    );
    // Only `[1-9][1-4]` counts: odd labels never overflow or count.
    assert_eq!(symbols::rules::changeover_labels(&set(&["99", "15", "0", "1234", "I0.0", "\u{1F642}"]), "-K01"), Ok(used(&["11", "12", "14"])));
}

/// The default rule for the 20 starters (none for the continuation) and every override of the other
/// families.
#[test]
fn anchors() {
    for st in STARTERS.iter() {
        let v = symbols::anchors::anchors(st, st.iso_definition().unwrap());
        // The continuations and the cable marks carry no text.
        if st.key.word().starts_with("continuation")
            || matches!(st.key.word(), "twist" | "screen" | "screenstart" | "screenmiddle" | "screenend" | "screenearth")
        {
            assert!(v.is_empty(), "{}", st.key);
            continue;
        }
        // Connector pins show their half's tag only; PLC channel cells have their own anchors
        // (`plc_contracts`).
        if matches!(st.key.word(), "pinpair" | "pins" | "pinp")
            || (crate::symbols::library::PLC_SLOT_STARTERS.contains(&st.key.word()) && st.key.word().starts_with("ch"))
        {
            continue;
        }
        let Ok(d) = st.iso_definition() else { panic!("{}", st.key) };
        let (lo, hi) = symbols::graphics::bounds(d);
        let mid = (lo.y + hi.y) / 2.0;
        let tag = one(&v, |r| matches!(r, TextRole::Tag), "Tag", st.key.word());
        let desc = one(&v, |r| matches!(r, TextRole::Description), "Description", st.key.word());
        let fam = st.group;
        let key = st.key.word();
        let breaker = matches!(key, "rcbo2" | "rcd" | "rcd2" | "rcd4");
        let slot = matches!(fam, SymbolFamily::Plc) && (st.id.0 >> 8) & 0xff == 4;
        let connector = matches!(fam, SymbolFamily::Connectors);
        if slot {
            assert!(close(tag.at.x, lo.x) && close(tag.at.y, hi.y + 2.0), "{key} tag {:?}", tag.at);
            assert!(matches!((tag.h, tag.v), (HAlign::Left, VAlign::Bottom)), "{key}");
            assert!(close(desc.at.x, -13.0) && close(desc.at.y, 12.0), "{key} description {:?}", desc.at);
            assert!(matches!((desc.h, desc.v), (HAlign::Left, VAlign::Top)), "{key}");
        } else {
            assert!(close(tag.at.x, lo.x - 2.0) && close(tag.at.y, mid), "{key} tag {:?}", tag.at);
            assert!(matches!((tag.h, tag.v), (HAlign::Right, VAlign::Middle)), "{key}");
            let dy = if breaker { mid - 8.0 } else { mid - 4.0 };
            assert!(close(desc.at.x, lo.x - 2.0) && close(desc.at.y, dy), "{key} description {:?}", desc.at);
            assert!(matches!((desc.h, desc.v), (HAlign::Right, VAlign::Top)), "{key}");
        }
        let ratings: Vec<&Anchor> = v.iter().filter(|a| matches!(a.role, TextRole::Rating)).collect();
        if connector {
            assert!(ratings.is_empty(), "{key}: connectors have no Rating anchor");
        } else {
            assert_eq!(ratings.len(), 1, "{key}: one Rating anchor");
            let r = ratings[0];
            if breaker {
                assert!(close(r.at.x, lo.x - 2.0) && close(r.at.y, mid - 4.0), "{key} rating {:?}", r.at);
                assert!(matches!((r.h, r.v), (HAlign::Right, VAlign::Top)), "{key}");
            } else {
                assert!(close(r.at.x, hi.x + 2.0) && close(r.at.y, mid), "{key} rating {:?}", r.at);
                assert!(matches!((r.h, r.v), (HAlign::Left, VAlign::Middle)), "{key}");
            }
        }
        // Fuse banks: one RatingOf per fuse at (x_i + 3, −8), left, middle, rotated 90°.
        let per: Vec<&Anchor> = v.iter().filter(|a| matches!(a.role, TextRole::RatingOf(_))).collect();
        if let Some(n) = key.strip_prefix("fusebank").and_then(|n| n.parse::<usize>().ok()) {
            assert_eq!(per.len(), n, "{key}");
            for i in 1..=n {
                let a =
                    per.iter().find(|a| matches!(&a.role, TextRole::RatingOf(l) if *l == i.to_string())).unwrap_or_else(|| panic!("{key} fuse {i}"));
                assert!(close(a.at.x, 5.0 * (i as f64 - 1.0) + 3.0) && close(a.at.y, -8.0), "{key} fuse {i} {:?}", a.at);
                assert!(matches!((a.h, a.v), (HAlign::Left, VAlign::Middle)) && close(a.rotation, 90.0), "{key} fuse {i}");
            }
        } else {
            assert!(per.is_empty(), "{key}: RatingOf only on fuse banks");
        }
    }
}
