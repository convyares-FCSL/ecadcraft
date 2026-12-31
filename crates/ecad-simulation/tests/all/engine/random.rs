//! Random circuits: what flows into a point flows out of it, and every load has the current its voltage gives.

use ecad_simulation::solve::{Setting, solve};

use super::*;

/// The same numbers on every run.
pub(super) struct Dice(pub(super) u64);

impl Dice {
    pub(super) fn throw(&mut self, sides: usize) -> usize {
        // SplitMix64.
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) % sides as u64) as usize
    }

    fn of<'a>(&mut self, names: &'a [String]) -> &'a str {
        &names[self.throw(names.len())]
    }
}

pub(super) fn random(seed: u64) -> Circuit {
    let mut dice = Dice(seed);
    let mut d = Drawing::default();
    let count = 4 + dice.throw(if seed.is_multiple_of(50) { 600 } else { 40 });
    let mut names: Vec<String> = (0..count).map(|i| format!("p{i}")).collect();
    d.three_phases();
    names.extend(["L1", "L2", "L3", "N"].map(String::from));
    for _ in 0..dice.throw(count) {
        d.wire(dice.of(&names), dice.of(&names));
    }
    for _ in 0..dice.throw(4) {
        let ends = [d.point(dice.of(&names)), d.point(dice.of(&names))];
        d.circuit.joins.push(ends);
    }
    for _ in 0..dice.throw(count) {
        let amps = (dice.throw(5) > 0).then(|| (1 + dice.throw(2_000)) as f64 / 100.0);
        d.lamp(dice.of(&names), dice.of(&names), [24.0, 230.0, 400.0][dice.throw(3)], amps);
    }
    for _ in 0..dice.throw(5) {
        d.load(Shows::Turns, &[dice.of(&names), dice.of(&names), dice.of(&names)], rated(400.0, Some(5.0)));
    }
    for _ in 0..dice.throw(6) {
        let way = if dice.throw(2) == 0 { NO } else { NC };
        d.hand(Hand::Stays, dice.of(&names), dice.of(&names), way);
    }
    for _ in 0..dice.throw(4) {
        let amps = (dice.throw(2) == 0).then_some(10.0);
        d.supply_24v([dice.of(&names), dice.of(&names)], [dice.of(&names), dice.of(&names)], amps);
    }
    d.circuit
}

#[test]
fn what_flows_into_every_point_flows_out_of_it() {
    let mut carried = 0;
    for seed in 0..400 {
        let circuit = random(seed);
        let setting = Setting::at_rest(&circuit);
        let solution = solve(&circuit, &setting, None);

        let mut left = vec![[0.0; 3]; circuit.points];
        let mut most: f64 = 1.0;
        let mut add = |point: Point, ac: [f64; 2], dc: f64, sign: f64| {
            most = most.max(ac[0].abs()).max(ac[1].abs()).max(dc.abs());
            for (sum, x) in left[point].iter_mut().zip([ac[0], ac[1], dc]) {
                *sum += sign * x;
            }
        };
        for t in solution.taken() {
            add(t.point, t.ac, t.dc, 1.0);
        }
        let wires = circuit.wires.iter().enumerate().map(|(i, w)| (w.ends, solution.wire(i)));
        let joins = circuit.joins.iter().enumerate().map(|(i, ends)| (*ends, solution.join(i)));
        let ways = circuit.devices.iter().enumerate().flat_map(|(d, x)| x.ways.iter().enumerate().map(move |(w, way)| (way.ends, (d, w))));
        let ways = ways.map(|(ends, (d, w))| (ends, solution.way(d, w)));
        for (ends, current) in wires.chain(joins).chain(ways) {
            add(ends[0], current.ac, current.dc, 1.0);
            add(ends[1], current.ac, current.dc, -1.0);
            carried += usize::from(current.flow.is_some());
        }
        for (point, sum) in left.iter().enumerate() {
            assert!(sum.iter().all(|x| x.abs() <= 1e-8 * most), "seed {seed}, point {point}: {sum:?} of {most}");
        }

        for (i, device) in circuit.devices.iter().enumerate() {
            if let Some(Kind::Load(Load { ends, rated: Rated { volts: Some(volts), amps: Some(amps), .. }, .. })) = &device.kind
                && let [a, b] = ends[..]
            {
                let should = amps / volts * solution.between(a, b).map_or(0.0, Volts::size);
                assert!((solution.drawn(i).amps - should).abs() <= 1e-8 * most, "seed {seed}, load {i}");
            }
        }
    }
    assert!(carried > 1_000, "the circuits carry current: {carried}");
}

/// What wires, joins and closed ways hold together and nothing lands on has no current anywhere, and nothing about it is in doubt.
#[test]
fn what_nothing_lands_on_carries_nothing() {
    let mut idle = 0;
    for seed in 0..400 {
        let circuit = random(seed);
        let solution = solve(&circuit, &Setting::at_rest(&circuit), None);
        let wires = circuit.wires.iter().enumerate().map(|(i, w)| (w.ends, solution.wire(i)));
        let joins = circuit.joins.iter().enumerate().map(|(i, ends)| (*ends, solution.join(i)));
        let ways = circuit.devices.iter().enumerate().flat_map(|(d, x)| x.ways.iter().enumerate().map(move |(w, way)| (d, w, way)));
        let ways = ways.filter(|(_, _, way)| way.closed_at_rest).map(|(d, w, way)| (way.ends, solution.way(d, w)));
        let links: Vec<_> = wires.chain(joins).chain(ways).collect();

        let mut lands = vec![false; circuit.points];
        solution.taken().iter().for_each(|t| lands[t.point] = true);
        while let Some((ends, _)) = links.iter().find(|(ends, _)| lands[ends[0]] != lands[ends[1]]) {
            ends.iter().for_each(|p| lands[*p] = true);
        }
        for (ends, current) in links.iter().filter(|(ends, _)| !lands[ends[0]]) {
            assert_eq!((current.amps(), current.complete, current.flow), (0.0, true, None), "seed {seed}, {ends:?}");
            idle += 1;
        }
    }
    assert!(idle > 100, "some links have nothing on them: {idle}");
}
