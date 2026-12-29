//! The demo project tried whole.

use ecad_electrical::circuits::simulation::model::{Figures, Kind, Part};
use ecad_electrical::circuits::simulation::read::read;
use ecad_electrical::circuits::simulation::run::{Act, Run};
use ecad_mcp::{EcadMcp, Options, demo};

#[test]
fn explore() {
    let mut mcp = EcadMcp::in_memory("demo", 0xDE30, Options { write: true, agent: None }).unwrap();
    demo::run(&mut mcp, demo::COMMANDS).unwrap_or_else(|e| panic!("{e}"));
    mcp.with_session(|s, p| {
        p.read(s, |p, _| {
            let doc = p.ledger.document();
            let r = read(doc);
            let name = |i: usize| {
                let d = &r.circuit.devices[i];
                format!("{} {}", ecad_electrical::devices::tags::tag_words(doc, d.id), r.part_of(i).unwrap_or(""))
            };
            eprintln!(
                "points {} wires {} joins {} devices {}",
                r.circuit.points,
                r.circuit.wires.len(),
                r.circuit.joins.len(),
                r.circuit.devices.len()
            );
            for m in &r.circuit.mains {
                eprintln!(
                    "mains {:?}",
                    m.lines
                        .iter()
                        .map(|l| (doc.settings().wiring.by_id(l.potential).map(|p| p.name.to_string()), l.volts.size()))
                        .collect::<Vec<_>>()
                );
            }
            let mut run = Run::new(r.circuit.clone(), Figures::default());
            run.advance(6_000);
            for (i, d) in r.circuit.devices.iter().enumerate() {
                eprintln!(
                    "{:<14} {:?} ways {} unknown {:?} state {:?} drawn {:?}",
                    name(i),
                    d.kind,
                    d.ways.len(),
                    d.unknown,
                    run.state(d.id),
                    run.drawn(d.id)
                );
            }
            for n in run.notices() {
                eprintln!("NOTICE {:?} {}", n.about, n.what);
            }
            for (i, d) in r.circuit.devices.iter().enumerate() {
                if matches!(d.kind, Some(Kind::Hand(_) | Kind::Sensor)) {
                    let mut run = Run::new(r.circuit.clone(), Figures::default());
                    run.advance(1_000);
                    let before: Vec<_> = r.circuit.devices.iter().enumerate().map(|(j, _)| run.state(Part(j))).collect();
                    let _ = if matches!(d.kind, Some(Kind::Sensor)) {
                        run.act(Act::Sense { device: Part(i), on: true })
                    } else {
                        run.act(Act::Press(Part(i)))
                    };
                    run.advance(6_000);
                    let changed: Vec<_> = r
                        .circuit
                        .devices
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i && run.state(Part(*j)) != before[*j])
                        .map(|(j, _)| format!("{}→{:?}", name(j), run.state(Part(j))))
                        .collect();
                    eprintln!("PRESS {}: {:?} {:?}", name(i), changed, run.notices().iter().map(|n| n.what.to_string()).collect::<Vec<_>>());
                }
            }
        })
    })
    .unwrap()
    .unwrap();
}
