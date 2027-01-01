//! Defaults for multi-level terminal blocks: the level separator, the level
//! names of each multi-level type and each type's BOM description.
//!
//! # Semantics
//! - `terminal_block.level.separator`: what goes between a position and a level name in a shown label
//!   (`1.L`). Strip → project → built-in `.`; the word `none` is no separator (`1L`), which is how
//!   `setprop … ""` on a strip or the project stores it.
//! - `terminal_block.<code>.levels`: the level names of one deck of a multi-level type, comma-separated, exactly
//!   the deck's level count, each 1–6 characters. A value with the wrong count is absent. On a type of more than
//!   one deck a level is named by its deck number and that name (`1S`, `2-`).
//! - `terminal_block.<code>.description`: a type's BOM description, project → built-in (its name).
//!
//! - `terminal_block.rule.*`: which end stops, end plates and partitions a strip gets by rule, each yes or no, built-in no.
//!
//! - `terminal_block.<key>.prefix`: the tag prefix of each starter:
//!   the `connection_point` area, following the pattern of `symbol.<key>.prefix`, not its
//!   area). The project level is the project's `tag_prefixes` setting, keyed by the starter's identity, as for
//!   the symbol entries. A strip's tag comes from the starter that made it; later levels join it and
//!   take no prefix of their own.
//!
//! The built-in level names and description of a type are those of its row in the library ([`of_types`]).

use std::fmt::Write;
use std::sync::LazyLock;

use ecad_model::ProjectSettings;

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Value};

use crate::CmdError;
use crate::terminal_strips::terminal_blocks::TYPES;

const GROUP: &str = "Terminals";
/// A standard (reserved), the project and the strip may override.
const SPO: &[Level] = &[Level::Standard, Level::Project, Level::Object];
/// A standard (reserved) and the project may override.
const SP: &[Level] = &[Level::Standard, Level::Project];

/// The stored word for "no separator".
pub(crate) const NO_SEPARATOR: &str = "none";

fn separator_ok(t: &str) -> bool {
    t.eq_ignore_ascii_case(NO_SEPARATOR) || (t.chars().count() <= 3 && !t.chars().any(|c| c.is_whitespace() || c.is_ascii_alphanumeric() || c == ','))
}

/// Level names a jumper bar can never misread: exactly `n` names, each 1–6
/// characters with no `.`, `,` or space, all different (ignoring case), and a name made of digits
/// only is its own level number (`1,2,3` on a three-level terminal; never `2,1,3`). So on a jumper bar
/// `1.2` is always level 2, whichever names the type has.
fn names_ok(t: &str, n: usize) -> bool {
    let parts: Vec<&str> = t.split(',').map(str::trim).collect();
    let mut seen = std::collections::BTreeSet::new();
    parts.len() == n
        && parts.iter().enumerate().all(|(i, p)| {
            let digits = ecad_model::naming::words::is_digits(p);
            !p.is_empty()
                && p.chars().count() <= 6
                && !p.chars().any(|c| c == '.' || c == ',' || c.is_whitespace() || c.is_control())
                && (!digits || p.parse::<usize>().ok() == Some(i + 1))
                && seen.insert(p.to_lowercase())
        })
}

fn names2_ok(t: &str) -> bool {
    names_ok(t, 2)
}

fn names3_ok(t: &str) -> bool {
    names_ok(t, 3)
}

pub(crate) static SEPARATOR: Entry = Entry {
    key: "terminal_block.level.separator",
    label: "Level separator in terminal labels",
    group: GROUP,

    kind: Kind::Parsed { max_chars: 4, parse: separator_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

/// One part of the rule that says which end stops, end plates and partitions a strip gets
/// ([`crate::terminal_strips::rule`]).
macro_rules! rules {
    ($($name:ident $key:literal, $label:literal;)*) => {
        $(
            pub(crate) static $name: Entry = Entry {
                key: concat!("terminal_block.rule.", $key),
                label: $label,
                group: GROUP,

                kind: Kind::Flag,
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SPO,
                project: ProjectSource::Property,
            };
        )*
    };
}

rules! {
    RULE_END_STOPS "end_stops", "Rule: an end stop at each end of a strip";
    RULE_END_PLATES "end_plates", "Rule: an end plate after each row of one terminal type";
    RULE_POTENTIALS "between_potentials", "Rule: a partition between two potentials";
    RULE_TYPES "between_types", "Rule: a partition between two terminal types";
}

/// A prefix as Tag Settings accepts it.
fn prefix_ok(t: &str) -> bool {
    crate::devices::prefixes::valid_prefix(t).is_some()
}

macro_rules! prefixes {
    ($($name:ident = $var:ident $key:literal, $symbol:literal;)*) => {
        $(
            pub(crate) static $name: Entry = Entry {
                key: concat!("terminal_block.", $key, ".prefix"),
                label: concat!("Tag prefix: ", $symbol),
                group: "Tag prefixes",

                kind: Kind::Parsed { max_chars: crate::devices::prefixes::MAX_PREFIX_LETTERS + 1, parse: prefix_ok },
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SP,
                project: ProjectSource::Settings({
                    fn read(s: &ProjectSettings) -> Option<Value<'_>> {
                        crate::devices::prefixes::starter_prefix(s, $key).map(|p| Value::Text(p.as_str()))
                    }
                    read
                }),
            };
        )*

        /// The prefix entry of the terminal starter `key`.
        pub(crate) fn prefix_entry(key: crate::symbols::StarterKey) -> Option<&'static Entry> {
            match key {
                $(crate::symbols::StarterKey::$var => Some(&$name),)*
                _ => None,
            }
        }
    };
}

prefixes! {
    TERMINAL_BLOCK2_1 = TerminalBlock2L1 "terminal_block2.1", "Two-level terminal, level 1";
    TERMINAL_BLOCK2_2 = TerminalBlock2L2 "terminal_block2.2", "Two-level terminal, level 2";
    TERMINAL_BLOCK2 = TerminalBlock2 "terminal_block2", "Two-level terminal";
    TERMINAL_BLOCK2_BRIDGED_1 = TerminalBlock2BridgedL1 "terminal_block2_bridged.1", "Two-level terminal, bridged, level 1";
    TERMINAL_BLOCK2_BRIDGED_2 = TerminalBlock2BridgedL2 "terminal_block2_bridged.2", "Two-level terminal, bridged, level 2";
    TERMINAL_BLOCK2_BRIDGED = TerminalBlock2Bridged "terminal_block2_bridged", "Two-level terminal, bridged";
    TERMINAL_BLOCK3_BRIDGED_1 = TerminalBlock3BridgedL1 "terminal_block3_bridged.1", "Three-level terminal, bridged, level 1";
    TERMINAL_BLOCK3_BRIDGED_2 = TerminalBlock3BridgedL2 "terminal_block3_bridged.2", "Three-level terminal, bridged, level 2";
    TERMINAL_BLOCK3_BRIDGED_3 = TerminalBlock3BridgedL3 "terminal_block3_bridged.3", "Three-level terminal, bridged, level 3";
    TERMINAL_BLOCK3_BRIDGED = TerminalBlock3Bridged "terminal_block3_bridged", "Three-level terminal, bridged";
    TERMINAL_BLOCK3_1 = TerminalBlock3L1 "terminal_block3.1", "Three-level terminal, level 1";
    TERMINAL_BLOCK3_2 = TerminalBlock3L2 "terminal_block3.2", "Three-level terminal, level 2";
    TERMINAL_BLOCK3_3 = TerminalBlock3L3 "terminal_block3.3", "Three-level terminal, level 3";
    TERMINAL_BLOCK3 = TerminalBlock3 "terminal_block3", "Three-level terminal";
    TERMINAL_BLOCK_LNPE_1 = TerminalBlockLnpeL1 "terminal_block_lnpe.1", "L/N/PE terminal, level L";
    TERMINAL_BLOCK_LNPE_2 = TerminalBlockLnpeL2 "terminal_block_lnpe.2", "L/N/PE terminal, level N";
    TERMINAL_BLOCK_LNPE_3 = TerminalBlockLnpeL3 "terminal_block_lnpe.3", "L/N/PE terminal, level PE";
    TERMINAL_BLOCK_LNPE = TerminalBlockLnpe "terminal_block_lnpe", "L/N/PE terminal";
    TERMINAL_BLOCK_SENSOR_1 = TerminalBlockSensorL1 "terminal_block_sensor.1", "Sensor terminal, level S";
    TERMINAL_BLOCK_SENSOR_2 = TerminalBlockSensorL2 "terminal_block_sensor.2", "Sensor terminal, level +";
    TERMINAL_BLOCK_SENSOR_3 = TerminalBlockSensorL3 "terminal_block_sensor.3", "Sensor terminal, level -";
    TERMINAL_BLOCK_SENSOR = TerminalBlockSensor "terminal_block_sensor", "Sensor terminal";
    TERMINAL_BLOCK_SENSOR2_1 = TerminalBlockSensor2L1 "terminal_block_sensor2.1", "Sensor terminal, two decks, level 1S";
    TERMINAL_BLOCK_SENSOR2_2 = TerminalBlockSensor2L2 "terminal_block_sensor2.2", "Sensor terminal, two decks, level 1+";
    TERMINAL_BLOCK_SENSOR2_3 = TerminalBlockSensor2L3 "terminal_block_sensor2.3", "Sensor terminal, two decks, level 1-";
    TERMINAL_BLOCK_SENSOR2_4 = TerminalBlockSensor2L4 "terminal_block_sensor2.4", "Sensor terminal, two decks, level 2S";
    TERMINAL_BLOCK_SENSOR2_5 = TerminalBlockSensor2L5 "terminal_block_sensor2.5", "Sensor terminal, two decks, level 2+";
    TERMINAL_BLOCK_SENSOR2_6 = TerminalBlockSensor2L6 "terminal_block_sensor2.6", "Sensor terminal, two decks, level 2-";
    TERMINAL_BLOCK_SENSOR2 = TerminalBlockSensor2 "terminal_block_sensor2", "Sensor terminal, two decks";
    TERMINAL_BLOCK_DISCONNECT = TerminalBlockDisconnect "terminal_block_disconnect", "Disconnect terminal";
    TERMINAL_BLOCK_FUSE = TerminalBlockFuse "terminal_block_fuse", "Fuse terminal (strip position)";
}

macro_rules! levels {
    ($($name:ident = $code:literal, $parse:ident, $label:literal;)*) => {
        $(
            pub(crate) static $name: Entry = Entry {
                key: concat!("terminal_block.", $code, ".levels"),
                label: $label,
                group: GROUP,

                kind: Kind::Parsed { max_chars: 64, parse: $parse },
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SPO,
                project: ProjectSource::Property,
            };
        )*

        /// The level-names entry of a multi-level type, by key word (`terminal_block2`).
        pub(crate) fn levels_entry(code: &str) -> Option<&'static Entry> {
            match code {
                $($code => Some(&$name),)*
                _ => None,
            }
        }
    };
}

levels! {
    LEVELS_TERMINAL_BLOCK2 = "terminal_block2", names2_ok, "Level names: two-level terminal";
    LEVELS_TERMINAL_BLOCK2_BRIDGED = "terminal_block2_bridged", names2_ok, "Level names: two-level terminal, bridged";
    LEVELS_TERMINAL_BLOCK3 = "terminal_block3", names3_ok, "Level names: three-level terminal";
    LEVELS_TERMINAL_BLOCK3_BRIDGED = "terminal_block3_bridged", names3_ok, "Level names: three-level terminal, bridged";
    LEVELS_TERMINAL_BLOCK_LNPE = "terminal_block_lnpe", names3_ok, "Level names: L/N/PE terminal";
    LEVELS_TERMINAL_BLOCK_SENSOR = "terminal_block_sensor", names3_ok, "Level names: sensor terminal";
    LEVELS_TERMINAL_BLOCK_SENSOR2 = "terminal_block_sensor2", names3_ok, "Level names: sensor terminal, two decks (each deck)";
}

macro_rules! descriptions {
    ($($name:ident = $code:literal, $builtin:literal;)*) => {
        $(
            pub(crate) static $name: Entry = Entry {
                key: concat!("terminal_block.", $code, ".description"),
                label: concat!("BOM description: ", $builtin),
                group: GROUP,

                kind: Kind::Text { max_chars: 64 },
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SP,
                project: ProjectSource::Property,
            };
        )*

        /// The description entry of a type, by key word (`terminal_block2`).
        pub(crate) fn description_entry(code: &str) -> Option<&'static Entry> {
            match code {
                $($code => Some(&$name),)*
                _ => None,
            }
        }

        /// Every entry of this file, in the order `defaults` lists them.
        pub(crate) static ENTRIES: &[&Entry] = &[
            &RULE_END_STOPS, &RULE_END_PLATES, &RULE_POTENTIALS, &RULE_TYPES, &SEPARATOR, &LEVELS_TERMINAL_BLOCK2, &LEVELS_TERMINAL_BLOCK2_BRIDGED, &LEVELS_TERMINAL_BLOCK3, &LEVELS_TERMINAL_BLOCK3_BRIDGED, &LEVELS_TERMINAL_BLOCK_LNPE, &LEVELS_TERMINAL_BLOCK_SENSOR, &LEVELS_TERMINAL_BLOCK_SENSOR2, $(&$name,)*
            &TERMINAL_BLOCK2_1, &TERMINAL_BLOCK2_2, &TERMINAL_BLOCK2,
            &TERMINAL_BLOCK2_BRIDGED_1, &TERMINAL_BLOCK2_BRIDGED_2, &TERMINAL_BLOCK2_BRIDGED,
            &TERMINAL_BLOCK3_1, &TERMINAL_BLOCK3_2, &TERMINAL_BLOCK3_3, &TERMINAL_BLOCK3,
            &TERMINAL_BLOCK3_BRIDGED_1, &TERMINAL_BLOCK3_BRIDGED_2, &TERMINAL_BLOCK3_BRIDGED_3, &TERMINAL_BLOCK3_BRIDGED,
            &TERMINAL_BLOCK_LNPE_1, &TERMINAL_BLOCK_LNPE_2, &TERMINAL_BLOCK_LNPE_3, &TERMINAL_BLOCK_LNPE,
            &TERMINAL_BLOCK_SENSOR_1, &TERMINAL_BLOCK_SENSOR_2, &TERMINAL_BLOCK_SENSOR_3, &TERMINAL_BLOCK_SENSOR,
            &TERMINAL_BLOCK_SENSOR2_1, &TERMINAL_BLOCK_SENSOR2_2, &TERMINAL_BLOCK_SENSOR2_3,
            &TERMINAL_BLOCK_SENSOR2_4, &TERMINAL_BLOCK_SENSOR2_5, &TERMINAL_BLOCK_SENSOR2_6, &TERMINAL_BLOCK_SENSOR2,
            &TERMINAL_BLOCK_DISCONNECT, &TERMINAL_BLOCK_FUSE,
        ];
    };
}

descriptions! {
    DESC_TERMINAL_BLOCK = "terminal_block", "Feed-through terminal";
    DESC_TERMINAL_BLOCK_PE = "terminal_block_pe", "PE terminal";
    DESC_TERMINAL_BLOCK2 = "terminal_block2", "Two-level terminal";
    DESC_TERMINAL_BLOCK2_BRIDGED = "terminal_block2_bridged", "Two-level terminal, bridged";
    DESC_TERMINAL_BLOCK3 = "terminal_block3", "Three-level terminal";
    DESC_TERMINAL_BLOCK3_BRIDGED = "terminal_block3_bridged", "Three-level terminal, bridged";
    DESC_TERMINAL_BLOCK_LNPE = "terminal_block_lnpe", "L/N/PE terminal";
    DESC_TERMINAL_BLOCK_SENSOR = "terminal_block_sensor", "Sensor terminal";
    DESC_TERMINAL_BLOCK_SENSOR2 = "terminal_block_sensor2", "Sensor terminal, two decks";
    DESC_TERMINAL_BLOCK_DISCONNECT = "terminal_block_disconnect", "Disconnect terminal";
    DESC_TERMINAL_BLOCK_FUSE = "terminal_block_fuse", "Fuse terminal";
}

/// The level names and the description of each terminal type as a file of values, from the types of the ISO library.
pub(super) fn of_types() -> &'static str {
    static TEXT: LazyLock<String> = LazyLock::new(|| {
        let mut out = String::from("[values]\n");
        for t in TYPES.iter() {
            let _ = writeln!(out, "\"terminal_block.{}.description\" = {:?}", t.key_word(), t.name);
            if t.multi() {
                let _ = writeln!(out, "\"terminal_block.{}.levels\" = {:?}", t.key_word(), t.levels.join(","));
            }
        }
        out
    });
    &TEXT
}

/// The value `setprop` stores for `key` (`""` on the separator is `none`), or `None` when the key
/// is not this file's.
///
/// # Errors
/// A value the entry does not accept, in words.
pub(crate) fn setprop_value(key: &str, value: Option<&str>) -> Option<Result<Option<String>, CmdError>> {
    let e = crate::defaults::find(key).filter(|e| ecad_model::naming::keys::in_area(e.key, ecad_model::naming::keys::Area::TerminalBlock))?;
    Some(match value {
        None => Ok(None),
        Some(v) if v.trim().is_empty() && e.key == SEPARATOR.key => Ok(Some(NO_SEPARATOR.into())),
        Some(v) if v.trim().is_empty() => Ok(None),
        Some(v) => match e.parse(v) {
            Some(_) => Ok(Some(v.trim().to_string())),
            None if e.key == SEPARATOR.key => {
                Err(CmdError::refused("A level separator is 1 to 3 characters that are not letters, digits, spaces or commas, or empty for none."))
            }
            None if e.key.ends_with(".levels") => Err(CmdError::refused(format!(
                "`{key}` is the level names, comma-separated, one per level, each 1 to 6 characters without dots or spaces, all different; \
a name of digits only must be its level's number (so 1.2 on a jumper bar is always level 2)."
            ))),
            None if matches!(e.kind, Kind::Flag) => Err(CmdError::refused(format!("`{key}` is yes or no."))),
            None => Err(CmdError::refused(format!("`{key}` is 1 to 64 characters, with no control characters."))),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_has_its_entries() {
        for t in TYPES.iter() {
            assert!(description_entry(t.key_word()).is_some(), "{}", t.key_word());
            assert_eq!(levels_entry(t.key_word()).is_some(), t.multi(), "{}", t.key_word());
            if let Some(e) = levels_entry(t.key_word()) {
                assert_eq!(e.builtin(), Value::Text(Box::leak(t.levels.join(",").into_boxed_str())));
            }
        }
        assert_eq!(setprop_value("terminal_block.level.separator", Some("")), Some(Ok(Some("none".into()))));
        assert!(setprop_value("terminal_block.terminal_block_lnpe.levels", Some("L,N")).is_some_and(|r| r.is_err()));
        assert!(setprop_value("terminal_block.terminal_block_lnpe.levels", Some(&"x".repeat(10_000))).is_some_and(|r| r.is_err()));
        assert_eq!(setprop_value("text.tag.height", Some("3")), None);
        // Names a jumper bar could misread are refused, in jumper bar words.
        for bad in ["2,1,3", "L,N,L", "L.1,N,PE", "L N,N,PE", "1,X,1"] {
            let why = setprop_value("terminal_block.terminal_block_lnpe.levels", Some(bad))
                .and_then(|r| r.err())
                .map(|e| e.to_string())
                .unwrap_or_default();
            assert!(why.contains("so 1.2 on a jumper bar is always level 2"), "{bad}: {why}");
        }
        assert_eq!(setprop_value("terminal_block.terminal_block_lnpe.levels", Some("1,N,3")), Some(Ok(Some("1,N,3".into()))));
    }
}
