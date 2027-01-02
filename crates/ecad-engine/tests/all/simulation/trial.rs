//! A motor starter drawn with the program's own commands and tried on its pages: what they show, what a click means, that nothing of
//! the project can change meanwhile, and that nothing of the trial stays.

use std::sync::Arc;
use std::time::Duration;

use ecad_electrical::{CmdError, ErrorKind};
use ecad_engine::Persistence;
use ecad_engine::commands::take_refusal;
use ecad_engine::simulation::graph::{GraphRow, Graphed, Traces, point_ms};
use ecad_engine::simulation::{CALCULATED_IN_MS, MOST_MS, Picture, REFUSAL, Shows, Trial};
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::connectivity::wiring::default_potential_id;
use ecad_model::geometry::geom::nearest_on_segment;
use ecad_model::{Author, DeviceId, PageId, Pt};
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::page::{Line, Symbol};
use ecad_simulation::record::Shown;
use ecad_simulation::run::{Act, State};
use ecad_simulation::solve::Flow;
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::history::branches_and_versions::{TempDir, raw};

/// How near a click has to be, in millimetres.
const PICK: f64 = 1.0;
/// A slice of real time that is never over: all of a frame is done, however slow the computer is.
const WHOLE: Duration = Duration::MAX;

/// The power circuit on page 1; the coil, the buttons and the holding contact on page 2.
pub(crate) struct Starter {
    pub(crate) h: H,
    pub(crate) power: PageId,
    pub(crate) control: PageId,
    pub(crate) breaker: DeviceId,
    pub(crate) contactor: DeviceId,
    overload: DeviceId,
    pub(crate) motor: DeviceId,
    pub(super) stop: DeviceId,
    pub(crate) start: DeviceId,
    /// On the line from the stop button to the start button, where the holding contact is joined to it.
    joint: Pt,
}

fn place(h: &mut H, symbol: &str, at: (f64, f64)) -> DeviceId {
    id(&h.run("place", json!({"symbol": symbol, "at": [at.0, at.1]})).unwrap_or_else(|e| panic!("place {symbol}: {e}")), "device")
}

fn add(h: &mut H, symbol: &str, of: DeviceId, at: (f64, f64)) {
    h.run("place", json!({"symbol": symbol, "device": of.hex(), "at": [at.0, at.1]})).unwrap_or_else(|e| panic!("add {symbol}: {e}"));
}

/// An arrow named `name` at `from`, and a line from it to `to`.
fn arrow(h: &mut H, name: &str, from: Pt, to: Pt) {
    h.run("place", json!({"symbol": "continuation", "name": name, "at": [from.x, from.y]})).unwrap_or_else(|e| panic!("arrow {name}: {e}"));
    line(h, &[from, to]);
}

fn set(h: &mut H, c: DeviceId, key: &str, value: &str) {
    h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap_or_else(|e| panic!("{key} {value}: {e}"));
}

/// The two points of `c` drawn in line at `x` on `page`, the upper one first.
fn ends(h: &mut H, page: PageId, c: DeviceId, x: f64) -> [Pt; 2] {
    let doc = h.doc();
    let is_it = |t, p: Pt| doc.connection_points()[&t].device() == Some(c) && (p.x - x).abs() < 0.1;
    let mut of: Vec<Pt> = connection_point_positions(&doc, page).into_iter().filter(|(t, _, p)| is_it(*t, *p)).map(|(_, _, p)| p).collect();
    of.sort_by(|a, b| b.y.total_cmp(&a.y));
    let [upper, lower] = of.as_slice() else { panic!("two points at {x}: {of:?}") };
    [*upper, *lower]
}

fn line(h: &mut H, points: &[Pt]) {
    let to: Vec<[f64; 2]> = points.iter().map(|p| [p.x, p.y]).collect();
    h.run("wire", json!({"points": to})).unwrap_or_else(|e| panic!("wire {points:?}: {e}"));
}

fn middle(a: Pt, b: Pt) -> Pt {
    Pt::new(f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y))
}

impl Starter {
    pub(crate) fn drawn(seed: u64) -> Starter {
        let mut made = H::new(seed);
        let h = &mut made;
        h.run("setdefault", json!({"key": "wiring.incoming_supply", "value": "400/230 V 3~ 50 Hz"})).unwrap();
        let power = h.first_page();
        let control: PageId = id(&h.run("newpage", json!({"title": "Control"})).unwrap(), "page");

        h.activate(control);
        let fuse = place(h, "mcb1", (50.0, 260.0));
        set(h, fuse, "rating", "2A B");
        let stop = place(h, "pbnc", (50.0, 190.0));
        let start = place(h, "pbno", (50.0, 150.0));
        let contactor = place(h, "coil", (50.0, 90.0));
        set(h, contactor, "rating", "230VAC 12W");
        add(h, "no", contactor, (90.0, 150.0));

        h.activate(power);
        let breaker = place(h, "mcb3", (50.0, 220.0));
        set(h, breaker, "rating", "6A C");
        add(h, "power3", contactor, (50.0, 180.0));
        let overload = place(h, "overload3", (50.0, 140.0));
        let motor = place(h, "motor3", (50.0, 90.0));
        set(h, motor, "rating.voltage", "400 V");
        set(h, motor, "rating.current", "4 A");
        let doc = h.doc();
        let tops = connection_point_positions(&doc, power).into_iter().filter(|(t, ..)| doc.connection_points()[t].device() == Some(motor));
        let mut phases: Vec<Pt> = tops.filter(|(t, ..)| !doc.connection_points()[t].protective_earth).map(|(_, _, p)| p).collect();
        phases.sort_by(|a, b| a.x.total_cmp(&b.x));
        assert_eq!(phases.len(), 3);
        for (name, winding) in ["L1", "L2", "L3"].into_iter().zip(phases) {
            let [feed, out] = ends(h, power, breaker, winding.x);
            arrow(h, name, Pt::new(feed.x, 260.0), feed);
            let [k_in, k_out] = ends(h, power, contactor, winding.x);
            line(h, &[out, k_in]);
            let [f_in, f_out] = ends(h, power, overload, winding.x);
            line(h, &[k_out, f_in]);
            line(h, &[f_out, winding]);
        }

        h.activate(control);
        add(h, "nc", overload, (50.0, 225.0));
        let [[fuse_in, fuse_out], [trip_in, trip_out], [stop_in, stop_out], [start_in, start_out], [a1, a2]] =
            [fuse, overload, stop, start, contactor].map(|c| ends(h, control, c, 50.0));
        let [hold_in, hold_out] = ends(h, control, contactor, 90.0);
        arrow(h, "L1", Pt::new(50.0, 285.0), fuse_in);
        line(h, &[fuse_out, trip_in]);
        line(h, &[trip_out, stop_in]);
        line(h, &[stop_out, start_in]);
        line(h, &[start_out, a1]);
        let (joint, below) = (middle(stop_out, start_in), middle(start_out, a1));
        line(h, &[hold_in, Pt::new(hold_in.x, joint.y), joint]);
        line(h, &[hold_out, Pt::new(hold_out.x, below.y), below]);
        arrow(h, "N", Pt::new(50.0, 60.0), a2);
        Starter { h: made, power, control, breaker, contactor, overload, motor, stop, start, joint }
    }

    fn started(seed: u64) -> Starter {
        let mut s = Starter::drawn(seed);
        s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
        s
    }

    fn first_part(h: &mut H, c: DeviceId) -> Part {
        h.p(|p| Part(p.trial().unwrap().read().devices_of(c)[0]))
    }

    fn part(&mut self, c: DeviceId) -> Part {
        Starter::first_part(&mut self.h, c)
    }

    fn state(&mut self, c: DeviceId) -> State {
        let part = self.part(c);
        self.h.p(|p| p.trial().unwrap().run().state(part).unwrap())
    }

    /// Lets time pass as a window does, frame by frame.
    fn wait(&mut self, frames: usize) {
        self.h.cfg(|p| (0..frames).for_each(|_| _ = p.trial_mut().unwrap().advance_within(20.0, WHOLE)));
    }

    fn picture(&mut self, page: PageId) -> Arc<Picture> {
        self.h.cfg(|p| p.trial_picture(page)).unwrap()
    }

    fn thing_at(&mut self, page: PageId, at: Pt) -> Option<Thing> {
        self.h.cfg(|p| p.trial_thing_at(page, at, PICK))
    }

    /// Clicks on `c` on the page shown, and holds the button of the mouse for ten frames.
    pub(crate) fn click(&mut self, page: PageId, c: DeviceId) {
        let symbol = self.symbol(page, c);
        let thing = self.thing_at(page, middle(symbol.at.lo, symbol.at.hi)).expect("something is there");
        let part = self.part(c);
        assert_eq!(thing, Thing::Part(part));
        let offer = self.h.p(|p| p.trial().unwrap().offers(thing)).into_iter().find(|o| o.on_click).expect("a click works it");
        self.act(offer.act);
        self.wait(10);
        if let Some(act) = offer.let_go {
            self.act(act);
        }
        self.wait(100);
    }

    fn act(&mut self, act: Act) {
        self.h.cfg(|p| p.trial_mut().unwrap().act(act)).unwrap();
    }

    fn symbol(&mut self, page: PageId, c: DeviceId) -> Symbol {
        let part = self.part(c);
        self.picture(page).symbols.iter().find(|s| s.part == part).expect("it is drawn on the page").clone()
    }

    /// The piece of a line nearest to `at` on `page`.
    fn line(&mut self, page: PageId, at: Pt) -> Line {
        let far = |l: &Line| {
            let legs = l.points.iter().zip(l.points.iter().skip(1));
            legs.map(|(a, b)| nearest_on_segment(at, *a, *b).dist(at)).fold(f64::INFINITY, f64::min)
        };
        let picture = self.picture(page);
        picture.conductors.lines.iter().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap().clone()
    }

    fn ends(&mut self, page: PageId, c: DeviceId, x: f64) -> [Pt; 2] {
        ends(&mut self.h, page, c, x)
    }
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.02 * b, "{a} is not {b}");
}

#[test]
fn a_motor_is_started_by_a_click_and_its_pages_show_it() {
    let mut s = Starter::started(0x51);
    let (power, control) = (s.power, s.control);
    let below = s.ends(power, s.overload, 50.0)[1];
    let to_motor = Pt::new(below.x, below.y - 1.0);
    let l2 = Some(default_potential_id("L2"));
    let feed = s.ends(power, s.breaker, 50.0)[0];
    let before = (s.line(power, feed), s.line(power, to_motor));
    assert_eq!((before.0.live, before.0.potential, before.0.flow), (true, l2, None), "up to the breaker");
    assert_eq!((before.1.live, before.1.potential), (false, None), "not past the open contactor");

    s.click(control, s.start);
    assert_eq!((s.state(s.contactor), s.state(s.motor)), (State::PulledIn, State::Turning { forward: true, speed: 1.0 }));
    let line = s.line(power, to_motor);
    assert_eq!((line.live, line.potential, line.flow.is_some(), line.wires.len()), (true, l2, true, 1));
    near(line.amps, 4.0);
    let arrow = s.line(power, Pt::new(feed.x, feed.y + 1.0));
    near(arrow.amps, 4.0);
    assert!(s.picture(power).conductors.figures.iter().any(|f| f.to_string() == "231 V  4.00 A"));

    // The contactor's contacts on both pages.
    for (page, poles) in [(power, 3), (control, 1)] {
        let part = s.part(s.contactor);
        let picture = s.picture(page);
        let contacts: Vec<bool> = picture.symbols.iter().filter(|x| x.part == part).flat_map(|x| &x.contacts).map(|c| c.closed).collect();
        assert_eq!(contacts, vec![true; poles]);
    }
    assert_eq!(s.symbol(power, s.motor).text.as_deref(), Some("forward 100 %"));

    s.click(control, s.stop);
    assert_eq!(s.state(s.contactor), State::Off);
    assert!(!s.line(power, to_motor).live);
}

#[test]
fn a_line_shared_by_two_wires_shows_the_sum() {
    let mut s = Starter::started(0x52);
    let (control, joint) = (s.control, s.joint);
    // Over the joint the wire to the start button and what goes on to the holding contact, whichever two of the three are joined.
    let button = s.part(s.start);
    s.act(Act::Press(button));
    s.wait(20);
    let shared = s.line(control, Pt::new(joint.x, joint.y + 1.0));
    let [down, across] = [Pt::new(joint.x, joint.y - 1.0), Pt::new(joint.x + 1.0, joint.y)].map(|at| s.line(control, at));
    assert!(shared.live && down.live && across.live);
    let coil = s.ends(control, s.contactor, 50.0)[0];
    let all = s.line(control, Pt::new(coil.x, coil.y + 1.0)).amps;
    assert!(all > 0.0);
    near(shared.amps, all);
    near(down.amps + across.amps, all);
    s.act(Act::LetGo(button));
    s.wait(20);
    let [down, across] = [Pt::new(joint.x, joint.y - 1.0), Pt::new(joint.x + 1.0, joint.y)].map(|at| s.line(control, at));
    assert!(down.live && down.flow.is_none(), "the open start button takes nothing: {down:?}");
    near(across.amps, all);
    let to_contact = across.points[across.points.len() - 1].near(joint, 1e-6);
    assert_eq!(across.flow, Some(if to_contact { Flow::Back } else { Flow::Ahead }), "from the joint to the holding contact");
}

#[test]
fn lines_that_go_round_say_nothing_of_what_runs_along_them() {
    let mut h = H::new(0x5a);
    h.run("setdefault", json!({"key": "wiring.incoming_supply", "value": "400/230 V 3~ 50 Hz"})).unwrap();
    let page = h.first_page();
    let (lamp, breaker) = (place(&mut h, "lamp", (50.0, 100.0)), place(&mut h, "mcb1", (50.0, 200.0)));
    let ([feed, out], [upper, lower]) = (ends(&mut h, page, breaker, 50.0), ends(&mut h, page, lamp, 50.0));
    arrow(&mut h, "L1", Pt::new(50.0, 240.0), feed);
    line(&mut h, &[out, upper]);
    arrow(&mut h, "N", Pt::new(50.0, 60.0), lower);
    // Off the line and back on to it.
    let [high, low] = [150.0, 130.0].map(|y| Pt::new(50.0, y));
    line(&mut h, &[high, Pt::new(90.0, high.y), Pt::new(90.0, low.y), low]);
    h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    let picture = h.cfg(|p| p.trial_picture(page)).unwrap();
    let (looped, plain): (Vec<&Line>, Vec<&Line>) = picture.conductors.lines.iter().partition(|l| l.looped);
    assert_eq!((looped.len(), plain.len()), (2, 4), "{:?}", picture.conductors.lines);
    assert!(looped.iter().all(|l| l.live && l.wires.is_empty() && l.flow.is_none()));
    assert!(plain.iter().all(|l| l.flow.is_some()));
}

/// The project refuses the command in the words of the trial, and its kind goes with it.
fn refused(h: &mut H, command: &str, params: Value) {
    assert_eq!(raw(h, command, params), Err(REFUSAL.to_string()), "{command}");
    assert_eq!(take_refusal(&mut h.s).as_ref().map(CmdError::kind), Some(ErrorKind::ReadOnly), "{command}");
}

#[test]
fn nothing_of_the_project_changes_while_it_runs() {
    let mut s = Starter::drawn(0x53);
    let (power, motor) = (s.power, s.motor);
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    let before = (s.h.head(), s.h.doc());
    // By the person and by an agent: a command on data, one that draws, undo.
    for author in [Author::User, Author::Agent("robot".parse().unwrap())] {
        s.h.cfg(|p| p.caller.author = author.clone());
        let prop = json!({"device": motor.hex(), "key": "rating.current", "value": "1 A"});
        refused(&mut s.h, "setprop", prop);
        refused(&mut s.h, "place", json!({"symbol": "lamp", "at": [200, 200]}));
        refused(&mut s.h, "wire", json!({"points": [[200, 200], [240, 200]]}));
        refused(&mut s.h, "undo", json!({}));
    }
    s.h.cfg(|p| p.caller.author = Author::User);
    // Drawn by hand: taken back.
    let by_hand = |h: &mut H| {
        let _ = h.s.cmdline("line 300,300 340,300");
        h.s.cancel();
    };
    by_hand(&mut s.h);
    assert_eq!((s.h.head(), s.h.doc()), before);
    s.h.check();

    // Stopped, all of it is possible again: undo, redo refused by a new trial, redo.
    s.h.cfg(|p| p.stop_trial());
    s.h.cmdline("u");
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    refused(&mut s.h, "redo", json!({}));
    s.h.cfg(|p| p.stop_trial());
    raw(&mut s.h, "redo", json!({})).unwrap();
    assert_eq!(s.h.doc(), before.1);
    s.h.activate(power);
    by_hand(&mut s.h);
    assert_ne!(s.h.doc(), before.1, "the line drawn by hand is taken now");
}

#[test]
fn a_trial_leaves_the_file_and_the_history_as_they_were() {
    let d = TempDir::new("trial");
    let path = d.path("starter.ecadproj");
    let mut s = Starter::drawn(0x54);
    s.h.cfg(|p| p.storage.persistence = Persistence::File);
    s.h.run("saveas", json!({"path": path})).unwrap();
    s.h.write().unwrap();
    let kept = |s: &mut Starter| (std::fs::read(&path).unwrap(), s.h.p(|p| (p.ledger.log().to_vec(), p.ledger.document().clone(), p.unsaved())));
    let before = kept(&mut s);
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    let (control, motor) = (s.control, s.part(s.motor));
    s.click(control, s.start);
    let [_, below] = s.ends(control, s.stop, 50.0);
    let Some(Thing::Wire(wire)) = s.thing_at(control, Pt::new(below.x, below.y - 3.0)) else { panic!("a wire") };
    s.act(Act::Cut(wire));
    s.act(Act::Fail { thing: Thing::Part(motor), fault: ecad_simulation::run::Fault::BurntOut });
    s.wait(100);
    assert_eq!(s.picture(control).conductors.cuts.len(), 1);
    s.h.cfg(|p| p.stop_trial());
    assert!(s.h.p(|p| p.trial().is_none()));
    s.h.write().unwrap();
    assert!(kept(&mut s) == before, "the file, the history and the drawing are as before");
    s.h.close_all();
}

#[test]
fn a_click_means_what_the_page_draws_there() {
    let mut s = Starter::started(0x55);
    let (power, control, joint) = (s.power, s.control, s.joint);
    let contactor = Thing::Part(s.part(s.contactor));
    // The holding contact is the contactor's; the coil too.
    for x in [50.0, 90.0] {
        let [a, b] = s.ends(control, s.contactor, x);
        assert_eq!(s.thing_at(control, middle(a, b)), Some(contactor));
    }
    // Each piece at the joint leads to the wire that is along it.
    for at in [Pt::new(joint.x, joint.y - 3.0), Pt::new(joint.x + 10.0, joint.y)] {
        let along = s.line(control, at).wires;
        let Some(Thing::Wire(wire)) = s.thing_at(control, at) else { panic!("a wire at {at:?}") };
        assert!(along.contains(&wire));
        assert_eq!(s.h.p(|p| p.trial().unwrap().offers(Thing::Wire(wire))).iter().map(|o| o.act).collect::<Vec<_>>(), [Act::Cut(wire)]);
    }
    assert_eq!(s.thing_at(control, Pt::new(350.0, 20.0)), None);
    // A page that is not in the window: by its symbols.
    let symbol = s.symbol(power, s.motor);
    let motor = Thing::Part(s.part(s.motor));
    assert_eq!(s.thing_at(power, middle(symbol.at.lo, symbol.at.hi)), Some(motor));
    s.h.activate(power);
    assert_eq!(s.thing_at(power, middle(symbol.at.lo, symbol.at.hi)), Some(motor));
}

#[test]
fn what_tripped_flashes_and_says_why() {
    let mut s = Starter::started(0x56);
    let (power, control) = (s.power, s.control);
    s.click(control, s.start);
    s.click(power, s.overload);
    assert_eq!(s.state(s.contactor), State::Off);
    for page in [power, control] {
        let symbol = s.symbol(page, s.overload);
        assert!(symbol.flashes && !symbol.says.is_empty(), "{symbol:?}");
    }
    s.click(power, s.overload);
    assert!(!s.symbol(power, s.overload).flashes, "a second click resets it");
}

#[test]
fn time_passes_at_its_speed_and_never_much_at_once() {
    let mut s = Starter::started(0x57);
    s.h.cfg(|p| {
        let trial = p.trial_mut().unwrap();
        assert!(trial.advance_within(1_000_000.0, WHOLE));
        assert_eq!(trial.run().now_ms(), u64::from(MOST_MS));
        trial.reset();
        trial.set_speed(0.25);
        let passed: Vec<bool> = (0..8).map(|_| trial.advance(2.0)).collect();
        assert_eq!((trial.run().now_ms(), passed.iter().filter(|p| **p).count()), (4, 4), "half a millisecond at a time");
        for bad in [f64::NAN, f64::INFINITY, -5.0, 0.0] {
            assert!(!trial.advance(bad));
        }
        trial.set_speed(f64::NAN);
        assert!((trial.speed() - 0.25).abs() < 1e-9);
        trial.is_running = false;
        assert!(!trial.advance(1_000.0));
        assert_eq!(trial.run().now_ms(), 4);
        trial.step();
        assert_eq!(trial.run().now_ms(), 24);
        assert_eq!(trial.shows, Shows { flow: true, potentials: true, figures: true });
    });
}

/// A relay in series with its own break contact, tried: it switches itself off and on again as long as it has a supply.
fn chattering(seed: u64) -> (H, DeviceId) {
    let mut made = H::new(seed);
    let h = &mut made;
    h.run("setdefault", json!({"key": "wiring.incoming_supply", "value": "400/230 V 3~ 50 Hz"})).unwrap();
    let page = h.first_page();
    let relay = place(h, "coil", (50.0, 90.0));
    set(h, relay, "rating", "230VAC 12W");
    add(h, "nc", relay, (50.0, 150.0));
    let mut at: Vec<Pt> = connection_point_positions(&h.doc(), page).into_iter().map(|(_, _, p)| p).collect();
    at.sort_by(|a, b| b.y.total_cmp(&a.y));
    let [feed, out, a1, a2] = at.as_slice() else { panic!("a contact over a coil: {at:?}") };
    arrow(h, "L1", Pt::new(50.0, 200.0), *feed);
    line(h, &[*out, *a1]);
    arrow(h, "N", Pt::new(50.0, 60.0), *a2);
    h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    (made, relay)
}

/// A frame ends when its slice of real time is over, and what was not done of it never comes later.
#[test]
fn a_relay_that_chatters_holds_no_frame_up() {
    let (mut h, _) = chattering(0x60);
    h.cfg(|p| {
        let trial = p.trial_mut().unwrap();
        let before = trial.run().solved();
        assert!(trial.advance_within(1_000_000.0, WHOLE));
        assert_eq!(trial.run().now_ms(), u64::from(MOST_MS));
        assert!(trial.run().solved() > before + 10, "it has to be worked out again and again");

        trial.reset();
        trial.set_speed(10.0);
        for frame in 1..=20 {
            let (moved, solved) = (trial.moved(), trial.run().solved());
            assert!(trial.advance_within(100.0, Duration::ZERO));
            assert_eq!(trial.run().now_ms(), frame * 5, "the least that passes, and nothing of the frames before");
            assert!(trial.run().solved() <= solved + 1 && trial.moved() > moved);
        }
        assert!(trial.advance_within(2.0, WHOLE));
        assert_eq!(trial.run().now_ms(), 120, "with time enough again it goes on at its speed, and catches up on nothing");

        // One step is a person's, and is done whole.
        trial.step_ms = MOST_MS;
        trial.step();
        assert_eq!(trial.run().now_ms(), 120 + u64::from(MOST_MS));
    });
}

#[test]
fn a_trial_that_can_not_keep_up_says_how_fast_it_goes() {
    let (mut h, _) = chattering(0x61);
    h.cfg(|p| {
        let trial = p.trial_mut().unwrap();
        let frames = |trial: &mut Trial, slice| (0..15).for_each(|_| _ = trial.advance_within(100.0, slice));
        frames(trial, WHOLE);
        assert_eq!(trial.lags(), None);
        // Of each 100 ms there is time for the first 5.
        frames(trial, Duration::ZERO);
        assert!((trial.lags().unwrap() - 0.05).abs() < 1e-9);
        frames(trial, WHOLE);
        assert_eq!(trial.lags(), None, "it is back");

        frames(trial, Duration::ZERO);
        trial.set_speed(0.05);
        assert_eq!(trial.lags(), None, "another speed is another matter");
        frames(trial, Duration::ZERO);
        assert_eq!(trial.lags(), None, "so much there is time for");
        trial.set_speed(1.0);
        frames(trial, Duration::ZERO);
        trial.is_running = false;
        assert!(!trial.advance(100.0) && trial.lags().is_none(), "a paused one does not lag");
    });
}

/// The starter works in each of the steps that can be set, in frames that are no whole one; what is none of them is the usual one.
#[test]
fn a_starter_holds_itself_in_every_step_the_circuit_can_be_worked_out_in() {
    for ms in CALCULATED_IN_MS {
        let mut s = Starter::started(0x62);
        let (start, stop, contactor) = (s.part(s.start), s.part(s.stop), s.contactor);
        s.h.cfg(|p| p.trial_mut().unwrap().calculate_in(ms));
        // For so many frames of 16 ms, and when the contactor was as `is` first.
        let run = |s: &mut Starter, is: State| {
            let from = s.h.p(|p| p.trial().unwrap().run().now_ms());
            let mut first = None;
            for _ in 0..12 {
                s.h.cfg(|p| p.trial_mut().unwrap().advance_within(16.0, WHOLE));
                let now = s.h.p(|p| p.trial().unwrap().run().now_ms());
                assert!(ms == 5 || now.is_multiple_of(u64::from(ms)), "only whole steps of {ms} ms: {now}");
                first = first.or((s.state(contactor) == is).then_some(now - from));
            }
            first.unwrap_or_else(|| panic!("never {is:?} in steps of {ms} ms"))
        };
        s.act(Act::Press(start));
        assert!(run(&mut s, State::PulledIn) >= 20, "steps of {ms} ms");
        s.act(Act::LetGo(start));
        s.wait(20);
        assert_eq!(s.state(contactor), State::PulledIn, "it holds itself in steps of {ms} ms");
        s.act(Act::Press(stop));
        assert!(run(&mut s, State::Off) >= 10, "steps of {ms} ms");
        s.act(Act::LetGo(stop));
        s.wait(20);
        assert_eq!(s.state(contactor), State::Off, "steps of {ms} ms");
    }
    let mut s = Starter::started(0x63);
    let took = s.h.cfg(|p| {
        let trial = p.trial_mut().unwrap();
        trial.calculate_in(7);
        trial.calculated_in()
    });
    assert_eq!(took, CALCULATED_IN_MS[0]);
}

/// How much of each frame there was time for, and how long the frames are, make a test longer to watch and change nothing of what comes of it.
#[test]
fn what_comes_of_a_test_hangs_on_no_computers_speed() {
    use ecad_engine::simulation::batch::Batch;
    use ecad_engine::simulation::drawn::Drawn;
    use ecad_simulation::script::Script;
    use ecad_simulation::setup::Setup;
    let (mut h, relay) = chattering(0x61);
    let relay = ecad_electrical::devices::tags::tag_shown_of(&h.doc(), relay).unwrap();
    // Times that are no whole steps, and one check that fails at the end.
    let steps = json!([{"wait_ms": 3}, {"check": relay, "is": "on", "within_ms": 200}, {"check": relay, "is": "off", "within_ms": 201},
        {"wait_ms": 333}, {"do": "lose", "what": "L1"}, {"wait_ms": 52}, {"check": relay, "is": "on", "within_ms": 101}]);
    let test = Script::from_json(&json!({"format": "ecad-test/1", "test": "chatters", "steps": steps}).to_string()).unwrap();
    let mut batch = Batch::one(Drawn::new(h.p(|p| p.ledger.shared()), None, &[]), &test, &Setup::default(), &[]).unwrap();
    let came = (0..1_000).find_map(|_| batch.go_on(Duration::ZERO).unwrap()).expect("it ends");
    let want = &came.tests()[0];
    assert_eq!(want.steps.iter().map(|s| s.ok).collect::<Vec<_>>().last(), Some(&Some(false)), "{want:?}");
    assert!(want.steps.iter().rev().skip(1).all(|s| s.ok != Some(false) && s.at_ms.is_some()), "every other step is done: {want:?}");

    let mut frames = Vec::new();
    for (real_ms, slice) in [(17.0, WHOLE), (17.0, Duration::ZERO), (500.0, WHOLE), (500.0, Duration::ZERO), (0.7, WHOLE)] {
        let (came, took) = h.cfg(|p| {
            let trial = p.trial_mut().unwrap();
            // What is set for the screen is not for a test.
            trial.calculate_in(50);
            trial.begin_test(&test).unwrap();
            assert_eq!(trial.calculated_in(), CALCULATED_IN_MS[0]);
            let took = (1..5_000).find(|_| {
                trial.advance_within(real_ms, slice);
                !trial.is_testing()
            });
            (trial.outcome().unwrap().clone(), took.expect("it ends"))
        });
        assert_eq!(&*came, want, "frames of {real_ms} ms, {slice:?} for each");
        frames.push(took);
    }
    assert!(frames[1] > frames[0] && frames[3] > frames[2], "it is only spread over more frames: {frames:?}");
}

#[test]
fn the_picture_is_made_again_only_when_something_moved() {
    let mut s = Starter::started(0x58);
    let (power, control) = (s.power, s.control);
    s.click(control, s.start);
    let first = s.picture(power);
    assert!(Arc::ptr_eq(&first, &s.picture(power)));
    s.wait(10);
    assert!(Arc::ptr_eq(&first, &s.picture(power)), "time passed and nothing moved");
    s.click(control, s.stop);
    let then = s.picture(power);
    assert!(!Arc::ptr_eq(&first.conductors, &then.conductors));
    // While the motor runs down its speed changes, and no line does.
    s.click(control, s.start);
    let stop = s.part(s.stop);
    s.act(Act::Press(stop));
    s.wait(10);
    let slower = s.picture(power);
    s.wait(10);
    let slowest = s.picture(power);
    assert!(Arc::ptr_eq(&slower.conductors, &slowest.conductors));
    assert_ne!(slower.symbols, slowest.symbols);
}

#[test]
fn a_revision_a_merge_and_closing_end_it() {
    let mut s = Starter::drawn(0x59);
    s.h.run("projectprops", json!({"props": {"rev.pending.description": "First issue", "rev.pending.drawn": "AB"}})).unwrap_or(Value::Null);
    let d = TempDir::new("trial-ends");
    s.h.cfg(|p| p.storage.persistence = Persistence::File);
    s.h.run("saveas", json!({"path": d.path("ends.ecadproj")})).unwrap();
    let head = s.h.head();
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    raw(&mut s.h, "showpoint", json!({"seq": head})).unwrap();
    assert!(s.h.p(|p| p.trial().is_none()));
    let e = s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap_err();
    assert!(e.to_string().contains("earlier state"), "{e}");
    raw(&mut s.h, "closepoint", json!({})).unwrap();

    raw(&mut s.h, "branch", json!({"name": "S"})).unwrap();
    raw(&mut s.h, "place", json!({"symbol": "lamp", "at": [250, 250]})).unwrap();
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    raw(&mut s.h, "switchbranch", json!({"branch": "main"})).unwrap();
    assert!(s.h.p(|p| p.trial().is_none()), "another branch ends it");
    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    raw(&mut s.h, "merge", json!({"from": "S", "preview": true})).unwrap();
    assert!(s.h.p(|p| p.trial().is_some()), "looking at what a merge would do leaves it");
    raw(&mut s.h, "merge", json!({"from": "S"})).unwrap();
    assert!(s.h.p(|p| p.trial().is_none()));

    s.h.cfg(|p| p.start_trial().map(|_| ())).unwrap();
    let project = s.h.project.clone();
    s.h.close_all();
    assert!(!project.is_attached(&s.h.s));
}

/// While a test runs a person can do nothing to the circuit. When it is over the faults it made are there, and can be mended.
#[test]
fn a_test_drives_the_circuit_shown_and_leaves_its_faults() {
    use ecad_engine::simulation::NotDone;
    use ecad_simulation::script::Script;
    let mut s = Starter::started(0x5b);
    let (motor, stop) = (s.part(s.motor), s.part(s.stop));
    let name = s.h.p(|p| p.trial().unwrap().name(Thing::Part(motor)));
    let text = format!(
        r#"{{ "format": "ecad-test/1", "test": "faults", "steps": [ {{ "do": "fail", "what": "{name}", "fault": "burnt_out" }},
            {{ "wait_ms": 100 }}, {{ "do": "lose", "what": "L1" }}, {{ "wait_ms": 100 }} ] }}"#
    );
    let script = Script::from_json(&text).unwrap();
    s.act(Act::Press(stop));
    s.wait(5);
    s.h.cfg(|p| {
        let trial = p.trial_mut().unwrap();
        trial.begin_test(&script).unwrap();
        trial.advance_within(50.0, WHOLE);
        assert_eq!((trial.is_testing(), trial.test_step(), trial.run().now_ms()), (true, Some(1), 50), "it begins at time 0");
        assert_eq!((trial.run().state(stop), trial.run().state(motor)), (Some(State::Off), Some(State::Broken)));
        assert_eq!(trial.act(Act::Press(stop)), Err(NotDone::TestRuns));
        trial.mend_all();
        assert_eq!(trial.run().state(motor), Some(State::Broken));
        trial.advance_within(500.0, WHOLE);
        assert!(!trial.is_testing() && trial.outcome().unwrap().passed);
        assert_eq!(trial.run().state(motor), Some(State::Broken), "it stands as the test left it");
        assert!(trial.sources().iter().any(|(_, there)| !there));
        trial.mend_all();
        assert!(!trial.is_faulty() && trial.sources().iter().all(|(_, there)| *there));
        assert_ne!(trial.run().state(motor), Some(State::Broken));
        assert!(trial.outcome().is_none(), "a person went on by hand");
    });
}

/// A test read before a trial and one read after it began get the same ids. The device can be called otherwise then, and when it is
/// deleted the test says so and does not begin.
#[test]
fn a_test_follows_its_device_and_says_when_it_is_deleted() {
    use ecad_engine::simulation::batch::Batch;
    use ecad_engine::simulation::drawn::Drawn;
    use ecad_simulation::script::{Refusal, Script, Wrong, WrongStep};
    use ecad_simulation::setup::Setup;
    let mut s = Starter::drawn(0x5d);
    let none = Setup::default();
    let drawn = |s: &mut Starter| Drawn::new(s.h.p(|p| p.ledger.shared()), None, &[]);
    let begun = |s: &mut Starter, script: &Script| s.h.cfg(|p| p.start_trial().unwrap().begin_test(script));
    let [motor, start] = [s.motor, s.start].map(|c| ecad_electrical::devices::tags::tag_shown_of(&s.h.doc(), c).unwrap());
    let steps = json!([{"do": "press", "what": start}, {"check": motor, "is": "on", "within_ms": 200}]);
    let by_name = Script::from_json(&json!({"format": "ecad-test/1", "test": "runs", "steps": steps}).to_string()).unwrap();

    let before = drawn(&mut s).held(std::slice::from_ref(&by_name), &none).remove(0);
    assert_ne!(before, by_name);
    let after = s.h.cfg(|p| p.start_trial().unwrap().held(&by_name));
    assert_eq!(after, before);
    s.h.cfg(|p| p.stop_trial());

    s.h.run("setprop", json!({"device": s.motor.hex(), "key": "tag", "value": "-M77"})).unwrap();
    let on = drawn(&mut s);
    assert_eq!(on.held(std::slice::from_ref(&before), &none)[0].steps[1].step.to_string(), "check -M77 is on within 200 ms");
    assert!(on.check_test(&before, &none).is_ok() && on.check_test(&by_name, &none).is_err());
    assert_eq!(begun(&mut s, &before), Ok(()));
    let said = s.h.cfg(|p| p.trial().unwrap().outcome().unwrap().steps[1].step.clone());
    assert_eq!(said, "check -M77 is on within 200 ms");
    s.h.cfg(|p| p.stop_trial());

    s.h.activate(s.power);
    let symbols = s.h.rep_handles(s.power, s.motor);
    s.h.run("erase", json!({"handles": symbols})).unwrap();
    let held = drawn(&mut s).held(std::slice::from_ref(&before), &none).remove(0);
    assert_eq!(held, before, "the step stays, with its last name");
    let gone = Refusal::Steps(vec![WrongStep { step: 2, why: Wrong::Gone(motor) }]);
    assert_eq!(begun(&mut s, &before), Err(gone.clone()));
    assert!(!s.h.p(|p| p.trial().unwrap().is_testing()));
    assert_eq!(Batch::one(drawn(&mut s), &before, &none, &[]).err(), Some(gone));
}

/// Of several tests every one runs that can, and of each other one it is said why it did not.
#[test]
fn a_bad_test_holds_up_none_of_the_others() {
    use ecad_engine::simulation::batch::Batch;
    use ecad_engine::simulation::drawn::Drawn;
    use ecad_simulation::script::Script;
    use ecad_simulation::setup::Setup;
    let mut s = Starter::drawn(0x5e);
    let start = ecad_electrical::devices::tags::tag_shown_of(&s.h.doc(), s.start).unwrap();
    let test = |name: &str, steps: serde_json::Value| {
        Script::from_json(&json!({"format": "ecad-test/1", "test": name, "steps": steps}).to_string()).unwrap()
    };
    let press = |what: &str| json!([{"do": "press", "what": what}]);
    let tests = [
        test("first", press(&start)),
        test("nothing", json!([])),
        test("gone", press("-S99")),
        test("twin", press(&start)),
        test("twin", json!([{"wait_ms": 5}])),
        test("last", json!([{"wait_ms": 5}])),
    ];
    let drawn = Drawn::new(s.h.p(|p| p.ledger.shared()), None, &[]);
    let mut batch = Batch::all(drawn, &tests, &Setup::default(), &[]);
    let came = (0..100).find_map(|_| batch.go_on(std::time::Duration::from_millis(50)).unwrap()).expect("they end");
    assert_eq!(came.tests().iter().map(|t| (t.test.as_str(), t.passed)).collect::<Vec<_>>(), [("first", true), ("last", true)]);
    let why: Vec<(&str, &str)> = came.not_run().iter().map(|t| (t.test.as_str(), t.why[0].as_str())).collect();
    let twice = ("twin", "another test has this name");
    let unknown = ("gone", "step 1: nothing is called -S99, or more than one thing is");
    assert_eq!(why, [("nothing", "it has no steps yet"), unknown, twice, twice]);
    assert!(!came.passed(), "one that did not run is no pass");
    // The file of it has them too.
    assert!(came.to_json().unwrap().contains("it has no steps yet"));
}

/// What went wrong is written at every step, with from when to when, and stays until it is cleared.
#[test]
fn what_went_wrong_is_kept_with_its_times_until_it_is_cleared() {
    use ecad_engine::simulation::wrongs::{Cause, Wrong};
    let mut s = Starter::started(0x5c);
    let wrongs = |s: &mut Starter| s.h.p(|p| p.trial().unwrap().wrongs().to_vec());
    assert_eq!(wrongs(&mut s), []);
    s.wait(5);
    let breaker = {
        let c = s.breaker;
        s.part(c)
    };
    s.act(Act::Trip(breaker));
    s.wait(5);
    let trip = Wrong { thing: Thing::Part(breaker), cause: Cause::Tripped, from_ms: 100, to_ms: None };
    assert!(wrongs(&mut s).contains(&trip), "{:?}", wrongs(&mut s));
    s.act(Act::Reset(breaker));
    assert!(wrongs(&mut s).contains(&Wrong { to_ms: Some(200), ..trip }));
    s.h.cfg(|p| p.trial_mut().unwrap().clear_wrongs());
    assert!(wrongs(&mut s).iter().all(|w| w.to_ms.is_none()));

    {
        let c = s.breaker;
        assert_eq!(s.state(c), State::Off);
    }
    s.h.cfg(|p| p.trial_mut().unwrap().switch_all(true)).unwrap();
    {
        let c = s.breaker;
        assert_eq!(s.state(c), State::On);
    }
    s.h.cfg(|p| p.trial_mut().unwrap().switch_all(false)).unwrap();
    assert!(s.h.p(|p| p.trial().unwrap().is_all_off()));
}

/// The lines of a long trial are made for the points there are, and what was drawn is not read again in every frame.
#[test]
fn a_long_graph_reads_its_changes_once_a_point() {
    let (mut h, relay) = chattering(0x61);
    let relay = Starter::first_part(&mut h, relay);
    h.cfg(|p| {
        let trial = p.trial_mut().unwrap();
        let row = GraphRow::new(trial.kept(Thing::Part(relay)).unwrap(), Shown::OnOff);
        let rows = [row];
        trial.follow_rows(&rows);
        trial.step_ms = MOST_MS;
        (0..200).for_each(|_| trial.step());
        let now = trial.record().now_ms();
        let count = trial.row_of(&rows[0]).unwrap().between(0, now).len();
        assert!(count > 1_000, "it chattered: {count}");

        const WIDE: f64 = 1_000.0;
        let mut traces = Traces::default();
        // A minute more is shown than there is: 160 ms to a point.
        let time = [0, now + 60_000];
        let made = traces.of(trial, 1, &rows, time, WIDE)[0].clone().expect("it has the row");
        let places: usize = made.lines.iter().map(Vec::len).sum();
        assert!(places as f64 <= 5.0 * WIDE, "{places} places on {WIDE} points");
        let once = traces.taken();
        assert_eq!(once, count);
        // Nothing of it is read again while it stands, and once for each point as it goes on.
        (0..50).for_each(|_| _ = traces.of(trial, 1, &rows, time, WIDE));
        assert_eq!(traces.taken(), once);
        trial.is_running = true;
        for _ in 0..100 {
            assert!(trial.advance_within(10.0, WHOLE));
            traces.of(trial, 1, &rows, time, WIDE);
        }
        let points = 1_000 / point_ms(time[1] as f64, WIDE) as usize + 1;
        assert!(traces.taken() - once <= points * (count + 100), "{} of {count} changes in a second", traces.taken() - once);
        // Another width, time or trial is another graph.
        for (trial_no, time, width) in [(1, time, WIDE / 2.0), (1, [0, now], WIDE), (2, time, WIDE)] {
            let before = traces.taken();
            traces.of(trial, trial_no, &rows, time, width);
            assert!(traces.taken() > before);
        }
        // Begun again, nothing of what was before stays.
        trial.reset();
        let made = traces.of(trial, 2, &rows, time, WIDE)[0].clone().unwrap();
        assert!(made.lines.iter().flatten().all(|[x, _]| *x < 1.0), "{:?}", made.lines);
    });
}
