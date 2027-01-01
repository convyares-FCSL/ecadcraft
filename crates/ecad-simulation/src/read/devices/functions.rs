//! The functions of a device that is drawn with several built-in symbols: a push button with a lamp in it.

use super::*;

/// What a built-in symbol does by itself, when a device can have it beside something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Function {
    ByHand,
    Lamp,
    Coil,
    Motor,
    Load,
    Sensor,
    Protection,
    Supply,
}

impl Function {
    fn of(device: &DeviceType) -> Option<Function> {
        Some(match device {
            DeviceType::Switching(s) => match s.operator {
                Operator::Manual => Function::ByHand,
                Operator::Coil(_) | Operator::SolidState(_) => Function::Coil,
            },
            DeviceType::Indicator(_) => Function::Lamp,
            DeviceType::Motor(_) => Function::Motor,
            DeviceType::Load(_) => Function::Load,
            DeviceType::Sensor(_) => Function::Sensor,
            DeviceType::Protection(_) => Function::Protection,
            DeviceType::PowerSupply(_) => Function::Supply,
            DeviceType::TerminalStrip(_)
            | DeviceType::Connector(_)
            | DeviceType::Busbar(_)
            | DeviceType::PlcNode(_)
            | DeviceType::PlcSlot(_)
            | DeviceType::General => return None,
        })
    }
}

impl Drawn<'_, '_> {
    /// Each function it is drawn with, the device itself first.
    pub(super) fn functions(self) -> Vec<Self> {
        let Some(stored) = Function::of(&self.is) else { return vec![self] };
        let own = |s: &Symbol<'_>| {
            let says = s.says.filter(|x| x.is_known())?;
            if says.by_hand().is_some() {
                return Some(Function::ByHand);
            }
            // What is marked as an output is one of the device itself, whatever symbol it is drawn with.
            let gives = |t: &ConnectionPointId| self.source.doc.point_role(*t) == Some(PointRole::Output);
            let function = Function::of(says.device_type)?;
            let is_own = function != Function::Supply && s.points.iter().any(gives);
            (!says.is_contact() && !is_own).then_some(function)
        };
        let works = self.symbols.iter().any(|s| own(s) == Some(Function::ByHand));
        // A lamp in a button, whichever of the two the device is stored as.
        let first = if works && stored == Function::Lamp { Function::ByHand } else { stored };
        if !self.symbols.iter().any(|s| own(s).is_none_or(|function| function == first)) {
            // It is stored as something else than what it is drawn with: that is what it is.
            return vec![self];
        }
        let functions: Vec<Option<Function>> = self.symbols.iter().map(|s| own(s).filter(|function| *function != first)).collect();
        let Drawn { source, id, is, symbols, poles, said, .. } = self;
        let typed = is.clone();
        let mut groups: Vec<(Function, DeviceType, Vec<Symbol<'_>>)> = vec![(first, if first == stored { is } else { by_hand() }, Vec::new())];
        for (symbol, function) in symbols.into_iter().zip(functions) {
            let Some(function) = function else {
                groups[0].2.push(symbol);
                continue;
            };
            if let Some((.., symbols)) = groups.iter_mut().skip(1).find(|(met, ..)| *met == function) {
                symbols.push(symbol);
                continue;
            }
            let drawn = symbol.says.map(|s| s.device_type.clone());
            let is = if function == Function::ByHand {
                by_hand()
            } else if function == stored {
                typed.clone()
            } else {
                drawn.unwrap_or_default()
            };
            groups.push((function, is, vec![symbol]));
        }
        let make = |(function, is, symbols)| {
            // A coil in a breaker is no relay.
            let is_release = first == Function::Protection && function == Function::Coil;
            // What is said is of the device itself.
            let said = if function == first { said.clone() } else { Said::default() };
            Drawn {
                source,
                id,
                is: if is_release { DeviceType::General } else { is },
                symbols,
                poles: poles.clone(),
                said,
                has_figures: function == stored,
                is_release,
            }
        };
        groups.into_iter().map(make).collect()
    }

    /// What a function that is not the device itself is called: by its points.
    pub(super) fn called(&self) -> String {
        let label = |t: &ConnectionPointId| ecad_electrical::devices::merge::label_of(&self.source.doc, *t);
        let points: Vec<String> = self.symbols.iter().flat_map(|s| &s.points).map(label).collect();
        points.join("/")
    }
}
