//! Reading a drawing and naming what is on it takes no more than so many steps for each device, however large the drawing is.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::geometry::units::Volts;
use ecad_model::{DeviceType, Document};
use ecad_simulation::names::Named;
use ecad_simulation::read::read;
use ecad_simulation::read::steps::{Step, taken};

use super::fed_side::protects;
use super::grey::line;
use super::reader::{At, Board};

/// A project of so many `cells`, each with a power supply, lines of its own behind a fuse and a contact, a device nothing is known of and a
/// motor. All of them are on the arrows of L1, N and 0V, on one terminal strip and on one common alarm.
pub(super) fn plant(cells: usize) -> Document {
    let dc = Some(Supply::Dc { nominal: Volts(24.0) });
    let mut b = Board::new();
    b.incoming();
    b.potential("0V", |p| p.kind = Some(PotentialKind::Dc0V));
    b.potential("PE", |p| p.kind = Some(PotentialKind::Earth));
    let x0 = b.terminal(1, K::TerminalBlock2, None, "1");
    let q0 = b.place(1, K::Isolator3);
    b.wire(1, &[(x0, "1"), (q0, "1")]);
    b.arrow_to(1, "L1", (q0, "2"));
    let alarm = b.place(1, K::Lamp);
    b.arrow_to(1, "0V", (alarm, "X2"));
    // One line on earth, by a button.
    line(&mut b, "24V_PE", dc);
    let to_earth = b.place(1, K::Pbno);
    b.arrow_to(1, "24V_PE", (to_earth, "13"));
    b.arrow_to(1, "PE", (to_earth, "14"));
    let mut strip = None;
    // A test ends with its names.
    let name = |of: &str, i: usize| -> &'static str { Box::leak(format!("{of}{i}").into_boxed_str()) };
    for i in 0..cells {
        let [main, fused, safe, own] = ["24V_", "24V_F", "24V_S", "24V_X"].map(|of| name(of, i));
        for (line_name, supply) in [(main, dc), (fused, None), (safe, dc), (own, dc)] {
            line(&mut b, line_name, supply);
        }
        let to_0v = |b: &mut Board, at: At| b.arrow_to(1, "0V", at);
        // L1 through a breaker to a power supply, which makes the first line.
        let (f, psu) = (protects(&mut b, K::Mcb1), b.place(1, K::Psu));
        b.arrow_to(1, "L1", (f, "1"));
        b.wire(1, &[(f, "2"), (psu, "L")]);
        b.arrow_to(1, "N", (psu, "N"));
        b.arrow_to(1, main, (psu, "+"));
        to_0v(&mut b, (psu, "-"));
        let fuse = protects(&mut b, K::Fuse);
        b.arrow_to(1, main, (fuse, "1"));
        b.arrow_to(1, fused, (fuse, "2"));
        if i % 2 == 0 {
            b.potential(main, move |p| p.fed_by = Some(psu));
            b.potential(fused, move |p| p.fed_by = Some(fuse));
        }
        // A button and a coil, and the contacts of that: to a line of their own, to the alarm of all, and to the motor.
        let (press, coil) = (b.place(1, K::Pbno), b.place(1, K::Coil));
        b.arrow_to(1, fused, (press, "13"));
        b.wire(1, &[(press, "14"), (coil, "A1")]);
        to_0v(&mut b, (coil, "A2"));
        let [to_safe, to_alarm, to_motor] = [K::No, K::No, K::Power1].map(|key| b.add(1, key, coil));
        for (ends, from, to) in [(&to_safe, main, Some(safe)), (&to_alarm, safe, None)] {
            let arrow = b.arrow(1, from);
            b.line(1, arrow, ends[0]);
            let to = if let Some(to) = to { b.arrow(1, to) } else { b.point((alarm, "X1")) };
            b.line(1, ends[1], to);
        }
        let motor_breaker = protects(&mut b, K::Mcb1);
        b.arrow_to(1, "L1", (motor_breaker, "1"));
        let out = b.point((motor_breaker, "2"));
        b.line(1, out, to_motor[0]);
        let position: &'static str = name("", i + 1);
        let x = b.terminal(1, K::TerminalBlock2, strip, position);
        strip = Some(x);
        let there = b.doc().connection_points_of(x).find(|(_, p)| p.label.as_deref() == Some(position)).unwrap().0;
        b.line(1, to_motor[1], there);
        // What nothing is known of, to a lamp, whose way back is on a terminal of its own.
        let (unknown, lamp) = (b.own(1, "box", &["A", "K"]), b.place(1, K::Lamp));
        b.arrow_to(1, safe, (unknown, "A"));
        b.wire(1, &[(unknown, "K"), (lamp, "X1")]);
        let y = b.terminal(1, K::TerminalBlock2, None, "1");
        b.wire(1, &[(lamp, "X2"), (y, "1")]);
        b.carries((lamp, "X2"), "0V");
        // A line that comes in at a terminal and could be led to.
        let (over, z) = (b.place(1, K::Swco), b.terminal(1, K::TerminalBlock2, None, "1"));
        b.wire(1, &[(z, "1"), (over, "12")]);
        b.carries((over, "12"), own);
        b.arrow_to(1, main, (over, "14"));
        let last = b.place(1, K::Lamp);
        b.wire(1, &[(over, "11"), (last, "X1")]);
        to_0v(&mut b, (last, "X2"));
    }
    b.finish()
}

/// What names lead past, so many times: a feeder from the arrows of L1 and L2 out to terminals, which look like the way in, with two poles on L1; two breakers onto
/// one name, and one beside them that is wired to the first; a generator that a change-over chooses instead of L1, and a motor on two lines of one
/// phase each.
fn looped(cells: usize) -> Document {
    let one_phase = Some(Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None });
    let mut b = Board::new();
    b.incoming();
    let name = |of: &str, i: usize| -> &'static str { Box::leak(format!("{of}{i}").into_boxed_str()) };
    ["U1", "U2"].into_iter().for_each(|of| line(&mut b, of, one_phase));
    for i in 0..cells {
        let feeder = b.place(1, K::Isolator3);
        for (line, [up, down]) in [("L1", ["1", "2"]), ("L1", ["3", "4"]), ("L2", ["5", "6"])] {
            let x = b.terminal(1, K::TerminalBlock2, None, "1");
            b.wire(1, &[(x, "1"), (feeder, up)]);
            b.arrow_to(1, line, (feeder, down));
        }
        let [behind, generator] = ["1L", "G"].map(|of| name(of, i));
        line(&mut b, behind, None);
        line(&mut b, generator, one_phase);
        let three = [K::Mcb1; 3].map(|key| protects(&mut b, key));
        three.into_iter().for_each(|breaker| b.arrow_to(1, "L1", (breaker, "1")));
        [three[0], three[1]].into_iter().for_each(|breaker| b.arrow_to(1, behind, (breaker, "2")));
        b.wire(1, &[(three[0], "2"), (three[2], "2")]);
        let (over, lamp) = (b.place(1, K::Swco), b.place(1, K::Lamp));
        b.arrow_to(1, "L1", (over, "12"));
        b.arrow_to(1, generator, (over, "14"));
        b.wire(1, &[(over, "11"), (lamp, "X1")]);
        b.arrow_to(1, "N", (lamp, "X2"));
        let between = b.place(1, K::Lamp);
        b.arrow_to(1, "U1", (between, "X1"));
        b.arrow_to(1, "U2", (between, "X2"));
    }
    b.finish()
}

/// What is said of the plant beside the drawing.
#[derive(Debug, Clone, Copy)]
enum Said {
    AsDrawn,
    /// L1 is typed as fed by the terminals it comes in at.
    FedBy,
    /// No line has a voltage typed, and none comes in.
    Nothing,
}

fn steps(doc: &Document, said: Said) -> Vec<(Step, u64)> {
    let mut doc = doc.clone();
    let first = doc.devices().iter().find(|(_, d)| matches!(d.device_type, DeviceType::TerminalStrip(_))).map(|(c, _)| *c);
    doc.edit_parts(|p| {
        for line in &mut p.settings.wiring.potentials {
            match said {
                Said::AsDrawn => {}
                Said::FedBy if line.name.as_str() == "L1" => line.fed_by = first,
                Said::FedBy => {}
                Said::Nothing => (line.supply, line.follows_incoming) = (None, false),
            }
        }
    });
    let before = taken();
    let read = read(&doc);
    assert!(!read.behind.is_empty() || !read.doubts.is_empty());
    taken().into_iter().zip(before).map(|((step, now), (_, before))| (step, now - before)).collect()
}

/// Each wire is looked at once for the numbers of all, also where one 0 V goes through the whole project.
#[test]
fn the_steps_of_naming_the_wires_grow_with_the_wires_and_not_with_their_nets() {
    let of = |cells| {
        let doc = plant(cells);
        let read = read(&doc);
        let count = || taken().into_iter().find(|(step, _)| *step == Step::Numbers).unwrap().1;
        let before = count();
        Named::of(&doc, &read);
        let longest = doc.connectivity().nets().map(|(_, net)| net.wires.len()).max().unwrap();
        (count() - before, doc.wires().len() as u64, longest)
    };
    let (small, large) = (of(1), of(10));
    assert!(large.2 >= small.2 * 5, "one net with many times the wires: {small:?}, {large:?}");
    for (steps, wires, _) in [small, large] {
        assert!(steps > 0 && steps <= wires, "{steps} steps for {wires} wires");
    }
}

/// Five times the project takes at most five times the steps, of every sort.
#[test]
fn the_steps_of_a_reading_grow_no_faster_than_the_drawing() {
    let [small, large] = [2, 10].map(plant);
    for said in [Said::AsDrawn, Said::FedBy, Said::Nothing] {
        let (one, five) = (steps(&small, said), steps(&large, said));
        let all: Vec<String> = one.iter().zip(&five).map(|((step, one), (_, five))| format!("{step:?} {one} {five}")).collect();
        for ((step, one), (_, five)) in one.iter().zip(&five) {
            assert!(*five <= *one * 5, "{said:?}, {step:?}: {all:#?}");
        }
    }
}

/// Of loops that names close four more take as many steps as the four before them, to a twentieth: twice as many where it grew with the square. The first of a
/// name has none to close a loop with, so what a whole drawing takes says less here.
#[test]
fn the_steps_for_what_names_lead_past_grow_no_faster_than_the_drawing() {
    let all = [1, 5, 9].map(looped);
    for said in [Said::AsDrawn, Said::Nothing] {
        let [first, second, third] = [0, 1, 2].map(|i| steps(&all[i], said));
        for (((step, first), (_, second)), (_, third)) in first.iter().zip(&second).zip(&third) {
            let [before, after] = [second - first, third - second];
            assert!(after <= before + before / 20, "{said:?}, {step:?}: {first} {second} {third}");
        }
        assert!(first.iter().any(|(step, n)| *step == Step::Past && *n > 0));
    }
}
