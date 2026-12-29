//! What the things of a circuit did over time.

use ecad_electrical::circuits::simulation::model::{Figures, Names, Part, Thing};
use ecad_electrical::circuits::simulation::record::{Change, Record, Row, Shown, shown_of};
use ecad_electrical::circuits::simulation::run::{Act, Run, Source};
use ecad_electrical::circuits::simulation::script::{Measure, Runner};
use ecad_electrical::circuits::simulation::setup::Setup;

use super::engine::whole::machine;
use super::script::{Called, analogue, called, motor, script};

/// A circuit being tried and recorded.
struct Watched {
    run: Run,
    names: Called,
    record: Record,
}

impl Watched {
    fn of((circuit, names): (ecad_electrical::circuits::simulation::model::Circuit, Called), record: Record) -> Watched {
        Watched { run: Run::new(circuit, Figures::default()), names, record }
    }

    fn thing(&self, name: &str) -> Thing {
        self.names.find(name).unwrap()
    }

    fn part(&self, name: &str) -> Part {
        let Thing::Part(part) = self.thing(name) else { panic!("{name}") };
        part
    }

    fn add(&mut self, name: &str, shown: Option<Shown>) -> Option<usize> {
        self.record.add(&self.run, &self.names, self.thing(name), shown)
    }

    fn act(&mut self, act: Act) {
        self.run.act(act).unwrap();
        self.record.take(&self.run);
    }

    fn advance(&mut self, ms: u32) {
        self.run.advance_with(ms, |run| self.record.take(run));
    }
}

fn plain(changes: &[Change]) -> Vec<(u64, Option<f64>)> {
    changes.iter().map(|c| (c.at_ms, c.is)).collect()
}

fn all(row: &Row) -> Vec<(u64, Option<f64>)> {
    plain(&row.between(0, u64::MAX))
}

const ON: Option<f64> = Some(1.0);
const OFF: Option<f64> = Some(0.0);

#[test]
fn a_pulse_shorter_than_a_step_of_the_screen_is_kept() {
    let mut w = Watched::of(motor(), Record::new());
    w.add("-K1", None);
    w.act(Act::Press(w.part("-S2")));
    w.advance(15);
    let Thing::Wire(wire) = w.thing("W4") else { panic!() };
    w.advance(5);
    w.act(Act::Cut(wire));
    w.advance(250);
    assert_eq!(all(&w.record.rows()[0]), [(0, OFF), (20, ON), (30, OFF)], "10 ms of a frame of 250");
}

#[test]
fn what_stands_still_is_kept_once_and_the_oldest_goes_when_it_is_full() {
    let mut w = Watched::of(motor(), Record::with_most(3));
    let breaker = w.part("-Q1");
    w.add("-Q1", None);
    w.add("-S1", None);
    w.advance(60_000);
    assert_eq!(all(&w.record.rows()[0]), [(0, ON)]);
    for on in [false, true, false, true] {
        w.act(Act::Switch { device: breaker, on });
        w.advance(100);
    }
    let [switched, still] = w.record.rows() else { panic!() };
    assert_eq!((switched.whole_from_ms(), all(switched)), (60_100, vec![(60_100, ON), (60_200, OFF), (60_300, ON)]));
    assert_eq!((switched.at(60_099), switched.at(60_150).unwrap().is), (None, ON));
    assert_eq!((still.whole_from_ms(), all(still)), (0, vec![(0, OFF)]), "one that chatters pushes nothing of another out");
}

#[test]
fn a_row_is_read_between_two_times_and_from_edge_to_edge() {
    let mut w = Watched::of(motor(), Record::new());
    w.add("-S2", None);
    let start = w.part("-S2");
    for (wait, act) in [(100, Act::Press(start)), (100, Act::LetGo(start)), (100, Act::Press(start))] {
        w.advance(wait);
        w.act(act);
    }
    w.advance(50);
    let row = &w.record.rows()[0];
    assert_eq!(plain(&row.between(150, 300)), [(150, ON), (200, OFF), (300, ON)]);
    assert_eq!(plain(&row.between(210, 290)), [(210, OFF)]);
    assert_eq!((row.between(300, 200), row.between(351, 400)), (vec![], vec![]), "nothing is known after now");
    assert_eq!((row.at(99).unwrap().is, row.at(100).unwrap().at_ms, row.at(350).unwrap().is, row.at(351)), (OFF, 100, ON, None));
    let ahead: Vec<_> = [0, 99, 100, 250, 300].map(|ms| row.next_edge(ms).map(|c| c.at_ms)).into();
    assert_eq!(ahead, [Some(100), Some(100), Some(200), Some(300), None]);
    let back: Vec<_> = [100, 101, 200, 350].map(|ms| row.last_edge(ms).map(|c| c.at_ms)).into();
    assert_eq!(back, [None, Some(100), Some(100), Some(300)], "what it began with is no edge");
}

#[test]
fn the_row_that_says_most_is_picked_by_itself() {
    let mut w = Watched::of(motor(), Record::new());
    let speed = Shown::Figure(Measure::Speed);
    for (name, shown, title) in
        [("-M1", speed, "-M1 speed (%)"), ("-K1", Shown::OnOff, "-K1 (0/1)"), ("-S1", Shown::OnOff, "-S1 (0/1)"), ("W0", Shown::OnOff, "W0 (0/1)")]
    {
        let place = w.add(name, None).unwrap();
        let row = &w.record.rows()[place];
        assert_eq!((row.shown, row.title().as_str()), (shown, title));
    }
    let amps = Shown::Figure(Measure::Amps);
    let place = w.add("-M1", Some(amps)).unwrap();
    assert_eq!((place, w.record.rows()[place].title().as_str(), w.add("-M1", Some(amps))), (4, "-M1 amps (A)", Some(4)), "a second one, once");
    assert_eq!((w.add("-K1", Some(speed)), w.add("-S1", Some(Shown::Figure(Measure::Volts)))), (None, None));
    assert_eq!(shown_of(&w.run, w.thing("-M1")), [speed, Shown::OnOff, amps, Shown::Figure(Measure::Volts)]);

    let mut w = Watched::of(analogue(), Record::new());
    let titles = ["-B1", "%IW2"].map(|name| w.add(name, None).map(|place| w.record.rows()[place].title()).unwrap());
    assert_eq!(titles, ["-B1 (bar)", "%IW2 (mA)"]);
    let (b, [_, _, card, ..]) = machine();
    let run = b.run;
    assert_eq!([Thing::Output(card, 0), Thing::Input(card, 0)].map(|t| shown_of(&run, t)[0]), [Shown::OnOff; 2]);
}

#[test]
fn a_row_moves_with_all_it_had() {
    let mut w = Watched::of(motor(), Record::new());
    for name in ["-K1", "-S1", "-S2"] {
        w.add(name, None);
    }
    w.advance(20);
    w.act(Act::Press(w.part("-S2")));
    w.advance(100);
    let before = w.record.rows().to_vec();
    let order = |w: &Watched| w.record.rows().iter().map(|r| r.name.clone()).collect::<Vec<_>>();
    w.record.move_row(2, 0);
    assert_eq!(order(&w), ["-S2", "-K1", "-S1"]);
    assert_eq!(w.record.rows()[0], before[2]);
    w.record.move_row(0, 9);
    w.record.move_row(9, 0);
    assert_eq!(w.record.rows(), [before[0].clone(), before[1].clone(), before[2].clone()]);
}

#[test]
fn a_row_comes_and_goes_while_it_runs_and_a_reset_empties_all() {
    let mut w = Watched::of(motor(), Record::new());
    w.add("-K1", None);
    w.advance(100);
    w.add("-S2", None);
    w.act(Act::Press(w.part("-S2")));
    w.advance(100);
    assert_eq!((w.record.rows()[1].whole_from_ms(), w.record.now_ms()), (100, 200));
    w.record.remove(0);
    w.record.remove(7);
    assert_eq!(w.record.rows().iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["-S2"]);
    w.run.reset();
    w.record.reset(&w.run);
    assert_eq!((all(&w.record.rows()[0]), w.record.now_ms()), (vec![(0, OFF)], 0));
    // One that nobody reset begins anew all the same.
    w.advance(100);
    w.run.reset();
    w.advance(5);
    assert_eq!(all(&w.record.rows()[0]), [(5, OFF)]);
}

#[test]
fn as_csv_what_is_not_known_is_empty_and_names_are_quoted() {
    let (circuit, mut names) = analogue();
    let sensor = names.0.remove("-B1").unwrap();
    names.0.insert("-B1, \"left\"".to_string(), sensor);
    let mut w = Watched::of((circuit, names), Record::new());
    w.add("-B1, \"left\"", None);
    w.advance(5);
    w.add("%IW2", None);
    w.act(Act::Set { thing: sensor, to: 2.5 });
    w.advance(5);
    w.act(Act::Lose(Source::Mains(0)));
    w.advance(5);
    let csv = w.record.to_csv(false);
    let lines: Vec<&str> = csv.trim_start_matches('\u{feff}').lines().collect();
    assert_eq!(lines[0], "time (ms),\"-B1, \"\"left\"\" (bar)\",%IW2 (mA)");
    assert_eq!(lines[1], "0,,", "at the first moment nothing has its supply");
    assert_eq!(lines[2], "5,2.5,8", "of several changes at one moment the last");
    assert_eq!(lines.last(), Some(&"15,,"), "{csv}");
    assert!(w.record.to_csv(true).contains("\"'-B1, "), "{}", w.record.to_csv(true));
}

#[test]
fn amps_that_are_known_in_part_are_told_so_and_are_no_figure() {
    // A lamp of 0.05 A beside one that does not say what it draws.
    let (mut circuit, names) = {
        let (b, [breaker, supply, card, _, _, _, lamp]) = machine();
        (b.run.circuit().clone(), called(&[("-Q1", breaker), ("-T1", supply), ("-A1", card), ("-H1", lamp)]))
    };
    let Some(ecad_electrical::circuits::simulation::model::Kind::Card(card)) = &mut circuit.devices[2].kind else { panic!() };
    card.feed.as_mut().unwrap().rated.amps = None;
    let mut w = Watched::of((circuit, names), Record::new());
    let amps = Some(Shown::Figure(Measure::Amps));
    w.add("-T1", amps);
    w.add("-A1", amps);
    w.advance(20);
    let last = |row: &Row| row.at(20).unwrap();
    let [supply, card] = w.record.rows() else { panic!() };
    assert!(last(supply).at_least && last(supply).is.is_some_and(|a| a > 0.0), "{:?}", last(supply));
    assert!(last(card).at_least, "{:?}", last(card));
    let csv = w.record.to_csv(false);
    assert!(csv.lines().last().is_some_and(|l| l.ends_with(",,")), "{csv}");
}

#[test]
fn a_test_that_is_followed_is_recorded_step_by_step() {
    let (circuit, names) = motor();
    let steps = r#"{"wait_ms":7}, {"do":"press","what":"-S2"}, {"wait_ms":3}, {"do":"let_go","what":"-S2"}, {"wait_ms":40}"#;
    let mut runner = Runner::new(&circuit, &Setup::default(), script(steps), &names).unwrap();
    let mut record = Record::new();
    record.add(runner.run(), &names, names.find("-S2").unwrap(), None);
    runner.advance_with(1_000, |run| record.take(run));
    assert!(runner.is_over());
    assert_eq!(all(&record.rows()[0]), [(0, OFF), (7, ON), (10, OFF)]);
    // The same steps without a record come to the same.
    let mut other = Runner::new(&circuit, &Setup::default(), script(steps), &names).unwrap();
    assert_eq!(other.run_to_end(), runner.outcome());
}
