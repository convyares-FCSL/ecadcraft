//! The way to a TwinCAT PLC, for a session of `ecad-plc-link`: Beckhoff's own library, through `twincat-ads`.
//!
//! # Semantics
//! - Nothing is looked for before the first connection. Without TwinCAT the program starts and runs, and connecting says
//!   [`Trouble::NotInstalled`].
//! - A name is read or written only if the PLC listed it on this connection with the same type, and still has the size of that type.
//! - The cycles of the program are those of its first task, from the list of system variables that TwinCAT gives every PLC project.
//! - Each request ends within [`LIMIT`].
//! - The app gets it as a [`PlcWay`] on Windows alone, where there is a TwinCAT ([`way`]).

mod here;

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::Duration;

use ecad_app::plc_link::way::{PlcWay, ThisComputer};
use ecad_plc_link::address::{Address, AdsAddress, Approved};
use ecad_plc_link::plc::{Assignment, Channel, CycleNames, PlcConnection, PlcDriver, PlcReader, PlcState, Trouble, Variable, VariableKind};
use ecad_plc_link::value::{Value, ValueType};
use twincat_ads::{AmsAddress, Elementary, Fault, Kind, State, TwinCat};

/// How long a request to the PLC may take.
const LIMIT: Duration = Duration::from_secs(2);

/// What TwinCAT calls the number of cycles of the first task, and the time one is set to take, in steps of 100 ns.
const CYCLE_COUNT: &str = "TwinCAT_SystemInfoVarList._TaskInfo[1].CycleCount";
const CYCLE_TIME: &str = "TwinCAT_SystemInfoVarList._TaskInfo[1].CycleTime";
const CYCLE_UNIT: Duration = Duration::from_nanos(100);

/// The way the app has to a TwinCAT, one driver after the other.
struct Way;

impl PlcWay for Way {
    fn driver(&self) -> Box<dyn PlcDriver> {
        Box::new(TwinCatDriver::default())
    }

    fn here(&self) -> ThisComputer {
        here::here()
    }
}

/// The way to a PLC there is on this system. `None`: TwinCAT runs on Windows only, so the app says that there is none.
pub fn way() -> Option<Arc<dyn PlcWay>> {
    cfg!(windows).then(|| Arc::new(Way) as Arc<dyn PlcWay>)
}

/// The way to TwinCAT.
#[derive(Default)]
pub struct TwinCatDriver {
    twincat: Option<TwinCat>,
}

impl PlcDriver for TwinCatDriver {
    fn connect(&mut self, to: &Approved) -> Result<Box<dyn PlcConnection>, Trouble> {
        Ok(Box::new(self.reach(to.address())?))
    }

    fn look(&mut self, at: Address) -> Result<Box<dyn PlcReader>, Trouble> {
        Ok(Box::new(self.reach(at)?))
    }
}

impl TwinCatDriver {
    fn reach(&mut self, address: Address) -> Result<Connection, Trouble> {
        let Address::Ads(AdsAddress { net_id, port }) = address else { return Err(Trouble::NoRoute(address)) };
        let twincat = match self.twincat.take() {
            Some(twincat) => twincat,
            None => TwinCat::find().map_err(|missing| Trouble::NotInstalled { looked_for: missing.to_string() })?,
        };
        let ads = self.twincat.insert(twincat).connect(AmsAddress { net_id, port }, LIMIT).map_err(|fault| trouble(fault, &address))?;
        Ok(Connection { ads, address, listed: HashMap::new() })
    }
}

struct Connection {
    ads: twincat_ads::Connection,
    address: Address,
    /// What the PLC last listed.
    listed: HashMap<String, VariableKind>,
}

impl PlcReader for Connection {
    fn state(&mut self) -> Result<PlcState, Trouble> {
        self.ads.state().map(plc_state).map_err(|fault| trouble(fault, &self.address))
    }

    fn names(&mut self) -> Result<Vec<Variable>, Trouble> {
        let list: Vec<Variable> = self.ads.variables().map_err(|fault| trouble(fault, &self.address))?.into_iter().map(variable).collect();
        self.listed = list.iter().map(|variable| (variable.name.clone(), variable.kind.clone())).collect();
        Ok(list)
    }

    fn program(&mut self) -> Result<u64, Trouble> {
        let version = self.ads.version().map_err(|fault| trouble(fault, &self.address))?;
        let mut hasher = DefaultHasher::new();
        version.hash(&mut hasher);
        Ok(hasher.finish())
    }

    fn read(&mut self, wanted: &[Channel]) -> Result<Vec<Value>, Trouble> {
        listed(&self.listed, wanted.iter().map(|channel| (channel.name.as_str(), channel.kind)))?;
        let sized: Vec<(&str, usize)> = wanted.iter().map(|channel| (channel.name.as_str(), channel.kind.size())).collect();
        let values = self.ads.read(&sized).map_err(|fault| trouble(fault, &self.address))?;
        let values: Option<Vec<Value>> = wanted.iter().zip(&values).map(|(channel, bytes)| channel.kind.from_bytes(bytes)).collect();
        values.ok_or_else(|| Trouble::NotUnderstood("the values read".to_owned()))
    }

    fn cycles(&self) -> Option<CycleNames> {
        Some(CycleNames { count: CYCLE_COUNT.to_owned(), length: CYCLE_TIME.to_owned(), unit: CYCLE_UNIT })
    }
}

impl PlcConnection for Connection {
    fn write(&mut self, values: &[Assignment]) -> Result<(), Trouble> {
        listed(&self.listed, values.iter().map(|given| (given.name.as_str(), given.value.kind())))?;
        let bytes: Vec<(&str, Vec<u8>)> = values.iter().map(|given| (given.name.as_str(), given.value.to_bytes())).collect();
        let bytes: Vec<(&str, &[u8])> = bytes.iter().map(|(name, bytes)| (*name, bytes.as_slice())).collect();
        self.ads.write(&bytes).map_err(|fault| trouble(fault, &self.address))
    }
}

/// Whether the PLC listed each of these names with that type.
fn listed<'a>(list: &HashMap<String, VariableKind>, mut wanted: impl Iterator<Item = (&'a str, ValueType)>) -> Result<(), Trouble> {
    wanted.try_for_each(|(name, wanted)| {
        let found = match list.get(name) {
            None => return Err(Trouble::NoSuchName(name.to_owned())),
            Some(VariableKind::Usable(found)) if *found == wanted => return Ok(()),
            Some(VariableKind::Usable(found)) => found.to_string(),
            Some(VariableKind::NotUsable(found)) => found.clone(),
        };
        Err(Trouble::WrongType { name: name.to_owned(), wanted, found })
    })
}

fn variable(found: twincat_ads::Variable) -> Variable {
    let kind = match found.kind {
        Kind::Elementary(kind) => VariableKind::Usable(value_type(kind)),
        Kind::Other(name) => VariableKind::NotUsable(name),
    };
    Variable { name: found.name, kind, size: found.size, constant: found.read_only, read_only: false }
}

fn value_type(kind: Elementary) -> ValueType {
    match kind {
        Elementary::Bool => ValueType::Bool,
        Elementary::Bit => ValueType::Bit,
        Elementary::Sint => ValueType::Sint,
        Elementary::Usint => ValueType::Usint,
        Elementary::Int => ValueType::Int,
        Elementary::Uint => ValueType::Uint,
        Elementary::Dint => ValueType::Dint,
        Elementary::Udint => ValueType::Udint,
        Elementary::Lint => ValueType::Lint,
        Elementary::Ulint => ValueType::Ulint,
        Elementary::Real => ValueType::Real,
        Elementary::Lreal => ValueType::Lreal,
    }
}

fn plc_state(state: State) -> PlcState {
    match state {
        State::Run => PlcState::Running,
        State::Stop => PlcState::Stopped,
        State::Config => PlcState::Config,
        State::NoProgram => PlcState::NoProgram,
        State::Other(number) => PlcState::Other(number),
    }
}

fn trouble(fault: Fault, address: &Address) -> Trouble {
    match fault {
        Fault::NoRouter => Trouble::NotStarted,
        Fault::NoMachine => Trouble::NoRoute(address.clone()),
        Fault::NoPort => Trouble::NotRunning(PlcState::NoProgram),
        Fault::TimedOut => Trouble::GoneAway,
        Fault::NoSuchName(name) => Trouble::NoSuchName(name),
        // The size was that of the type when the names were listed, so the program is another one by now.
        Fault::Restarted | Fault::OtherSize { .. } => Trouble::ProgramChanged,
        Fault::Number { .. } | Fault::NotUnderstood(_) | Fault::TooLarge => Trouble::NotUnderstood(fault.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_mean_the_same_type_by_a_name() {
        let names =
            ["BOOL", "BIT", "SINT", "USINT", "BYTE", "INT", "UINT", "WORD", "DINT", "UDINT", "DWORD", "LINT", "ULINT", "LWORD", "REAL", "LREAL"];
        for name in names {
            let kind = Elementary::from_plc_name(name).unwrap();
            assert_eq!(Some(value_type(kind)), ValueType::from_plc_name(name), "{name}");
            assert_eq!(kind.size() as usize, value_type(kind).size(), "{name}");
        }
        for name in ["STRING(80)", "TIME", "E_Mode"] {
            assert_eq!((Elementary::from_plc_name(name), ValueType::from_plc_name(name)), (None, None), "{name}");
        }
    }

    #[test]
    fn a_name_is_used_only_as_the_plc_listed_it() {
        let list = HashMap::from([
            ("G.on".to_owned(), VariableKind::Usable(ValueType::Bool)),
            ("G.text".to_owned(), VariableKind::NotUsable("STRING(80)".to_owned())),
        ]);
        let wrong = |name: &str, wanted, found: &str| Err(Trouble::WrongType { name: name.to_owned(), wanted, found: found.to_owned() });
        assert_eq!(listed(&list, [("G.on", ValueType::Bool)].into_iter()), Ok(()));
        assert_eq!(listed(&list, [("G.on", ValueType::Usint)].into_iter()), wrong("G.on", ValueType::Usint, "BOOL"));
        assert_eq!(listed(&list, [("G.text", ValueType::Bool)].into_iter()), wrong("G.text", ValueType::Bool, "STRING(80)"));
        assert_eq!(listed(&list, [("G.off", ValueType::Bool)].into_iter()), Err(Trouble::NoSuchName("G.off".to_owned())));
    }
}
