//! Every table of connectors, colours, supplies, wires and PLC points that the program brings, held to `built_in.txt`: a line for each row, as
//! the program gives it. The default values and the terminal types have a record of their own in `ecad-drawing-style`.

use ecad_electrical::cables::words::{drawn, usual_colours};
use ecad_electrical::checks::Sentence;
use ecad_electrical::connectors::FamilyRules;
use ecad_electrical::connectors::families::{families, read, stored};
use ecad_electrical::devices::tags::{busbar_prefix, cable_prefix};
use ecad_electrical::plc::points::Wiring;
use ecad_electrical::styles::cable::scheme_colours;
use ecad_electrical::styles::wire::offered_sizes;
use ecad_electrical::symbols::Side;
use ecad_electrical::terminal_strips::accessories::bar_of;
use ecad_electrical::wires::incoming::{for_a_trial, usual};
use ecad_model::connectivity::potential_names::said_by;
use ecad_model::connectivity::wiring::default_potentials;
use ecad_model::geometry::colour::ConductorColour;
use ecad_model::objects::styles::cable::{CoreScheme, MAX_CORES};
use ecad_model::objects::wire::Colours;
use ecad_model::palette::sheet::{DARK, PAPER};
use ecad_model::{Document, Word};

/// More pins than any family has.
const PINS: usize = 65;

fn joined<T: ToString>(all: impl IntoIterator<Item = T>) -> String {
    all.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

fn now() -> Vec<String> {
    let (doc, mut out) = (Document::default(), Vec::new());
    for f in families() {
        let of = stored(f);
        out.push(format!("family {} | {:?} | {} | pins {:?} | one piece {:?}", f.row.key, f.name, f.group, of.sizes(), of.bulkhead()));
        out.extend((0..PINS).filter_map(|n| of.usual_names(n).map(|names| format!("  {n} pins {}", joined(names)))));
        for (side, called) in [(Side::Socket, "socket"), (Side::Plug, "plug")] {
            let says = |n| Sentence::english(&of.description(side, n));
            let drawn = (0..PINS).filter_map(|n| of.half_key(side, n));
            out.push(format!("  {called} {:?} {:?} | {}", says(4), says(25), joined(drawn)));
        }
    }
    for typed in ["c13", "C14", "c19", "c20", "subd", "sub-d", "M12 A-coded", "7/8\"", "ethernet"] {
        out.push(format!("family typed {typed:?}: {:?}", read(typed).map(|f| f.word().to_string()).ok()));
    }
    for c in ConductorColour::ALL {
        let (paper, dark) = (drawn(doc.colours(), *c, &PAPER), drawn(doc.colours(), *c, &DARK));
        out.push(format!("colour {} {:?} | on paper {paper:?} | on the dark sheet {dark:?}", c.key(), c.forms()));
    }
    out.push(format!("colours offered first {}", joined(usual_colours(&doc))));
    for s in <CoreScheme as Word>::ALL {
        for earth in [true, false] {
            for n in (0..8).chain([35, 36, 37, 38, 60, 61, 62, MAX_CORES]) {
                let cores = scheme_colours(&doc, *s, n, earth).map(joined::<Colours>);
                out.push(format!("scheme {} {n}{} {}", s.word(), if earth { "G" } else { "X" }, cores.as_deref().unwrap_or("none")));
            }
        }
    }
    out.extend(usual().iter().map(|s| format!("supply {} | {}", s.supply, s.source)));
    out.push(format!("supplies of a trial {}", joined(for_a_trial())));
    for w in Wiring::ALL {
        out.push(format!("channel {} {}", w.word(), joined(w.points(&doc).iter().map(|r| r.word()))));
    }
    out.extend(default_potentials().iter().map(|p| format!("potential {}", serde_json::to_string(p).unwrap())));
    for name in ["L", "L1", "L2", "L3", "N", "PE", "FE", "PEN", "l1", " pen ", "L4", "N1", "24V", "0V", "-10V", "230V", "X", "GND", ""] {
        out.push(format!("name {name:?} {:?}", said_by(doc.known_potentials(), name)));
    }
    out.push(format!("sizes {} | {}", joined(offered_sizes(false)), joined(offered_sizes(true))));
    out.push(format!("letters {} {}", cable_prefix(&doc), busbar_prefix(&doc)));
    out.push(format!("jumper bar {}", bar_of(&doc, &Default::default(), &Default::default())));
    out
}

#[test]
fn every_built_in_table_is_what_the_record_says() {
    let now = now();
    let record: Vec<&str> = include_str!("built_in.txt").lines().collect();
    let changed: Vec<String> = now.iter().zip(&record).filter(|(n, r)| n != *r).map(|(n, r)| format!("  is  {n}\n  was {r}")).collect();
    assert!(changed.is_empty(), "changed; if it is meant, put the new line in built_in.txt:\n{}", changed.join("\n"));
    assert_eq!(now.len(), record.len(), "one line for each:\n{}", now.join("\n"));
}
