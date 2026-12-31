//! Devices with electronics in them, which do nothing without their supply: sensors with a switched output, and PLC cards.
//!
//! # Semantics
//! - They feel their supply come and go, and a card its inputs, at the next step of time.
//! - An input that is forced reads what it is forced to, whatever its card has. Without its supply a card reads 0 at the others.
//! - An input that expects a test pulse reads 1 while just that comes to it, and 0 at anything else.
//! - The value of an output is the program's: it stays when the card loses its supply, and the output opens.

use std::collections::{BTreeMap, BTreeSet};

use super::super::model::{Card, Feed, Figures, Input, Moves, Point, Rated, Way};
use super::super::pulses::PulseAt;
use super::super::solve::{CLEAR_VOLTS, Solution};
use super::Refused;
use super::felt::{Felt, Over, Taker, across, is_dc, wrong_sort};
use super::notices::What;
use super::safety::wrong_pulse;
use super::values::ValueChannels;

/// Where a device is fed, and whether it has its supply.
#[derive(Debug, Clone)]
pub(super) struct FeedPart {
    /// `None`: nothing says where, and it counts as fed.
    made: Option<Taker>,
    fed: bool,
    broken: Option<Over>,
}

impl FeedPart {
    pub(super) fn new(made: Option<Feed>, marked: &BTreeSet<[Point; 2]>) -> FeedPart {
        let made = made.map(|feed| Taker::new(feed.ends, feed.rated, marked));
        FeedPart { made, fed: made.is_none(), broken: None }
    }

    /// Fed as `made` says.
    pub(super) fn by(made: Taker) -> FeedPart {
        FeedPart { made: Some(made), fed: false, broken: None }
    }

    pub(super) fn is_fed(&self) -> bool {
        self.fed
    }

    pub(super) fn broken(&self) -> Option<Over> {
        self.broken
    }

    pub(super) fn breaks(&mut self, over: Over) {
        self.broken = Some(over);
        self.fed = false;
    }

    pub(super) fn mend(&mut self) {
        self.broken = None;
    }

    pub(super) fn voltage(&self, now: &Solution) -> Option<Felt> {
        self.made.map(|feed| feed.felt(now))
    }

    /// Feels its supply. Whether it came or went.
    pub(super) fn pass(&mut self, now: &Solution, figures: &Figures) -> bool {
        let was = self.fed;
        self.fed = self.has_supply(now, figures);
        self.fed != was
    }

    /// Whether it has its supply at this very moment. It feels that at the next step only.
    pub(super) fn has_supply(&self, now: &Solution, figures: &Figures) -> bool {
        self.broken.is_none() && self.made.is_none_or(|feed| feed.feeds(now, figures.pull_in))
    }
}

/// A sensor with a switched output.
#[derive(Debug, Clone)]
pub(super) struct SensorPart {
    pub(super) feed: FeedPart,
    /// It senses something.
    pub(super) on: bool,
}

#[derive(Debug, Clone)]
pub(super) struct CardPart {
    pub(super) feed: FeedPart,
    outputs: BTreeMap<u32, bool>,
    inputs: Vec<InputPart>,
    pub(super) values: ValueChannels,
}

#[derive(Debug, Clone)]
struct InputPart {
    made: Input,
    reads: bool,
    forced: Option<bool>,
}

impl CardPart {
    pub(super) fn new(made: &Card, ways: &[Way], marked: &BTreeSet<[Point; 2]>) -> CardPart {
        let channel = |way: &Way| match way.moves {
            Moves::Channel(channel) => Some((channel, false)),
            Moves::WithDevice | Moves::OnTrip | Moves::Never | Moves::AfterItsTime | Moves::InPositions(_) => None,
        };
        CardPart {
            feed: FeedPart::new(made.feed, marked),
            outputs: ways.iter().filter_map(channel).collect(),
            inputs: made.inputs.iter().map(|made| InputPart { made: *made, reads: false, forced: None }).collect(),
            values: ValueChannels::new(made),
        }
    }

    pub(super) fn pass(&mut self, now: &Solution, figures: &Figures) -> bool {
        let changed = self.feed.pass(now, figures);
        for input in &mut self.inputs {
            input.reads = self.feed.is_fed() && input.level(now, figures).unwrap_or(input.reads);
        }
        changed
    }

    /// Whether the ways of an output have moved.
    pub(super) fn gives(&self, channel: u32) -> bool {
        self.feed.is_fed() && self.output(channel) == Some(true)
    }

    pub(super) fn output(&self, channel: u32) -> Option<bool> {
        self.outputs.get(&channel).copied()
    }

    pub(super) fn set_output(&mut self, channel: u32, on: bool) -> Result<(), Refused> {
        *self.outputs.get_mut(&channel).ok_or(Refused::NoSuchChannel)? = on;
        Ok(())
    }

    pub(super) fn input(&self, channel: u32) -> Option<bool> {
        self.inputs.iter().find(|i| i.made.channel == channel).map(|i| i.forced.unwrap_or(i.reads))
    }

    pub(super) fn forced(&self, channel: u32) -> Option<bool> {
        self.inputs.iter().find(|i| i.made.channel == channel)?.forced
    }

    pub(super) fn force(&mut self, channel: u32, value: Option<bool>) -> Result<(), Refused> {
        if self.values.has(channel) {
            return if value.is_none() && self.values.let_go(channel) { Ok(()) } else { Err(Refused::NotThisKind) };
        }
        self.inputs.iter_mut().find(|i| i.made.channel == channel).ok_or(Refused::NoSuchChannel)?.forced = value;
        Ok(())
    }

    /// The volts of each input, and what it is made for.
    pub(super) fn readings(&self, now: &Solution) -> Vec<Felt> {
        let felt = |i: &InputPart| Felt { volts: across(now, i.made.ends), rated: i.made.rated, polarised: false, least: 1.0 };
        self.inputs.iter().map(felt).collect()
    }

    /// What is wrong with the test pulses that come to its inputs, each with its number. Without its supply it looks at none.
    pub(super) fn wrong_pulses<'n>(&'n self, now: &'n Solution) -> impl Iterator<Item = (u32, What)> + 'n {
        let inputs = self.inputs.iter().filter(|_| self.feed.is_fed()).map(|i| i.made);
        inputs.filter_map(|made| Some((made.channel, wrong_pulse(now, made.ends, PulseAt::Input(made.channel))?)))
    }

    /// The inputs with a voltage between their 0 and their 1.
    pub(super) fn unclear(&self, now: &Solution, figures: &Figures) -> Vec<What> {
        let unclear = self.inputs.iter().filter(|i| i.level(now, figures).is_none());
        let what = unclear
            .filter_map(|i| Some(What::InputUnclear { channel: i.made.channel, volts: across(now, i.made.ends).size(), rated: i.made.rated.volts? }));
        what.collect()
    }
}

impl InputPart {
    /// What its voltage says. `None`: neither 0 nor 1.
    fn level(&self, now: &Solution, figures: &Figures) -> Option<bool> {
        if self.made.ends.iter().any(|at| now.sees(*at).is_some()) {
            return Some(now.comes_back(self.made.ends));
        }
        let Rated { volts: nominal, dc, .. } = self.made.rated;
        let volts = across(now, self.made.ends);
        if wrong_sort(volts, dc).is_some() {
            return Some(false);
        }
        let signed = if is_dc(volts) { volts.dc } else { volts.size() };
        let (on, off) = nominal.map_or((CLEAR_VOLTS, CLEAR_VOLTS), |n| (figures.input_on * n, figures.input_off * n));
        if signed >= on {
            Some(true)
        } else if signed < off {
            Some(false)
        } else {
            None
        }
    }
}
