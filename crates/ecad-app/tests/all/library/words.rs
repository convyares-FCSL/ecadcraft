//! Library ▸ Libraries and the symbol builder in German and French, with the parts that only show when something was opened, picked or drawn:
//! no English word is left on them.

use ecad_app::library::libraries::{IN_PROJECT, Part};
use ecad_app::library::sides::{self, Side};
use ecad_app::library::works::{self, Is};
use ecad_app::shell::Tab;
use ecad_engine::dev::test_library::{MadeUp, ON_ISO};
use ecad_model::{Primitive, Pt};

use super::libraries::Desk;
use super::smart_symbols::{draft, new_symbol, press, side};
use super::symbol_builder::H;
use crate::common::press_id;
use crate::settings::languages::{Surfaces, all_words, english_left_in};

/// Library ▸ Libraries with a library that is whole, one with a fault and one that is no library: each picked, with each of its parts.
fn libraries(language: &'static str) -> Surfaces {
    let mut d = Desk::new(1920.0, 1080.0);
    d.h.state_mut().language_command(&format!("ui.language {language}"));
    d.tab(Tab::Libraries);
    let mut out = vec![("ISO alone".to_string(), all_words(&mut d.h))];
    let whole = d.open("house.ecadlib", &MadeUp { parts: 4, stands_on: ON_ISO, ..MadeUp::house(ON_ISO) });
    let faulty = d.open("example.ecadlib", &MadeUp { id: 'b', short: "faulty", name: "Example Faults", faults: true, parts: 2, ..MadeUp::default() });
    let other = d.dir.path().join("notes.ecadlib");
    std::fs::write(&other, "not a library").unwrap();
    d.open_file(&other);
    for (what, file) in [("whole", &whole), ("faulty", &faulty), ("unreadable", &other)] {
        d.h.state_mut().library.libraries.picked = Some(file.clone());
        for part in [Part::Holds, Part::Used, Part::LeftOut] {
            d.h.state_mut().library.libraries.part = part;
            d.h.run_steps(4);
            out.push((format!("{what}, {part:?}"), all_words(&mut d.h)));
        }
    }
    press_id(&mut d.h, IN_PROJECT);
    d.h.run_steps(4);
    out.push(("In this project".to_string(), all_words(&mut d.h)));
    out
}

/// The builder's three sides: of an empty symbol, of one with contacts, of each kind it can be, and with a part that repeats picked.
fn builder(language: &'static str) -> Surfaces {
    let mut h = new_symbol();
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.run_steps(3);
    let mut out = Surfaces::new();
    let each_side = |h: &mut H, what: &str, out: &mut Surfaces| {
        for s in Side::ALL {
            ecad_app::text::scope(language, || side(h, s));
            out.push((format!("{what}, {s:?}"), all_words(h)));
        }
    };
    each_side(&mut h, "empty", &mut out);
    draft(&mut h).add_graphic(Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(0.0, 5.0) });
    draft(&mut h).add_point(Pt::new(0.0, 5.0)).unwrap();
    draft(&mut h).add_slot("tag", Pt::new(-15.0, 0.0)).unwrap();
    each_side(&mut h, "drawn", &mut out);
    for is in [Is::Switch, Is::Breaker, Is::Coil, Is::Lamp, Is::Motor, Is::Load, Is::Sensor] {
        works::set_is(&mut draft(&mut h).shape, is);
        h.run_steps(3);
        out.push((format!("{is:?}"), all_words(&mut h)));
    }
    ecad_app::text::scope(language, || side(&mut h, Side::Symbol));
    press(&mut h, sides::ADD_CONTACTS);
    press(&mut h, sides::MORE);
    each_side(&mut h, "contacts", &mut out);
    press(&mut h, "library.works.is.switch");
    press(&mut h, "library.works.ready.1");
    out.push(("selector".to_string(), all_words(&mut h)));
    out
}

#[test]
fn the_symbol_builder_leaves_no_english_words() {
    let en = builder("en");
    let of = |language| english_left_in(language, &en, &builder(language)).into_iter().map(move |w| format!("{language}, {w}"));
    let left: Vec<String> = ["de", "fr"].into_iter().flat_map(of).collect();
    assert!(left.is_empty(), "{left:#?}");
}

/// What a library says of itself, and what its check says, stay in the library's own words.
#[test]
fn the_list_of_libraries_leaves_no_english_words() {
    let en = libraries("en");
    let own = ["Example", "The ECADCraft contributors", "notes.ecadlib", "part_900002", "Take one out", "the number 0x", ": English", ": Base"];
    let of = |language| english_left_in(language, &en, &libraries(language)).into_iter().map(move |w| format!("{language}, {w}"));
    let left: Vec<String> = ["de", "fr"].into_iter().flat_map(of).filter(|w| !own.iter().any(|o| w.contains(o))).collect();
    assert!(left.is_empty(), "{left:#?}");
}
