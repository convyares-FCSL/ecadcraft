//! Defaults (PLC nodes and slots): area `plc`, group "PLC". Owned by
//!
//! # Semantics
//! - A node's slots, first slot and first input/output byte, and a slot's first channel, pin layout
//!   and bytes a channel, are project defaults here; a node or slot that sets its own holds it in a
//!   typed field ([`ecad_model::objects::plc::PlcNode`], [`ecad_model::objects::plc::PlcSlot`]),
//!   never in its property bag. Slot display entries (`plc.text.caption.show`) may be overridden on
//!   the slot device (object level).
//! - `plc.<type>.channels`: how many channels a new slot of that type gets; from then on the count
//!   is the slot's own.
//! - `plc.<type>.colour`: the colour a slot of that type is marked with on screen, beside its type's word; never printed.
//! - `plc.address.style`: the project's; a node may store its own.
//! - `plc.slot.caption`: the caption under a slot body when the slot is in a node; `{node}` is the
//!   node's tag, `{slot_number}` the slot number, `{slot_number:02}` the slot padded to two digits. Nothing else
//!   in braces is accepted, so a stored pattern can never name something the code does not fill.
//! - `plc.slot.tag`: whether a slot in a node is named by its own tag (`own`) or by its node's tag and
//!   `plc.slot.name` run together (`slot`: `-N01S02`); a slot not in a node keeps its own tag.
//! - `plc.slot.first.show`: off leaves the number of each node's first slot out of its tag on a page (`-N01` for `-N01S00`).
//! - `plc.test.spares`: off leaves the spare and not used channels out of the I/O test sheet.
//! - `plc.node.prefix`: the tag prefix of a new node.
//! - `plc.<key>.prefix`: the tag prefix of the PLC starters (the symbol pattern, project level
//!   in the project's `tag_prefixes`, keyed by the starter's identity).
//!
//! Hostile-input bounds (999 slots, 256 channels) are constants beside the code they guard
//! ([`crate::plc::node`]), not entries.

use ecad_model::ProjectSettings;

use ecad_model::registry::data::Slot;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource, Value};

use ecad_model::objects::plc::AddressStyle;
pub use ecad_model::objects::plc::{FirstNumber, PinLayout};
ecad_model::word_enum! {
    /// How a slot is drawn on its page.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SlotRotation {
        #[strum(serialize = "90")]
        Quarter,
        #[strum(serialize = "0")]
        Upright,
    }
}
ecad_model::word_enum! {
    /// A digital output's safe state.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SafeState {
        Off,
        On,
        Hold,
    }
}

ecad_model::word_enum! {
    /// The edge of a slot its terminals stand on, on its page.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PointsEdge {
        Top,
        Bottom,
    }
}

/// The keys of the entries a node or slot may also hold in a typed field of its own.
pub const SLOTS_KEY: &str = "plc.slots";
pub const SLOT_FIRST_KEY: &str = "plc.slot.first";
pub const CHANNEL_FIRST_KEY: &str = "plc.channel.first";
pub const PINS_KEY: &str = "plc.pins";
pub const START_INPUT_KEY: &str = "plc.address.start.input";
pub const START_OUTPUT_KEY: &str = "plc.address.start.output";
pub const ANALOG_BYTES_KEY: &str = "plc.address.analog.bytes";
pub const IOL_BYTES_KEY: &str = "plc.address.iol.bytes";

const GROUP: &str = "PLC";
/// A standard (reserved), the project and the object (node or slot) may override.
const SPO: &[Level] = &[Level::Standard, Level::Project, Level::Object];
/// A standard (reserved) and the project may override.
const SP: &[Level] = &[Level::Standard, Level::Project];

pub static SLOTS: Entry = Entry {
    key: SLOTS_KEY,
    label: "Slots in a node",
    group: GROUP,

    kind: Kind::Number { min: 1.0, max: 999.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static SLOT_FIRST: Entry = Entry {
    key: SLOT_FIRST_KEY,
    label: "Number of a node's first slot",
    group: GROUP,

    kind: Kind::Choice(<FirstNumber as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

macro_rules! channels {
    ($($name:ident = $code:literal, $label:literal;)*) => {
        $(
            pub static $name: Entry = Entry {
                key: concat!("plc.", $code, ".channels"),
                label: concat!("Channels of ", $label, " slot"),
                group: GROUP,

                kind: Kind::Number { min: 0.0, max: 256.0 },
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SP,
                project: ProjectSource::Property,
            };
        )*

        /// The channel-count entry of a slot type, by its registry code (`di`, `ai`…).
        pub fn channels_entry(code: &str) -> Option<&'static Entry> {
            match code {
                $($code => Some(&$name),)*
                _ => None,
            }
        }
    };
}

channels! {
    CHANNELS_DI = "di", "a DI";
    CHANNELS_DQ = "dq", "a DQ";
    CHANNELS_AI = "ai", "an AI";
    CHANNELS_AO = "ao", "an AO";
    CHANNELS_IOL = "iol", "an IO-Link";
}

ecad_model::word_enum! {
    /// The colour a PLC type is marked with on screen.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TypeColour {
        None,
        Blue,
        Green,
        Teal,
        Yellow,
        Orange,
        Brown,
        Purple,
        Grey,
    }
}

macro_rules! colours {
    ($($name:ident = $code:literal, $label:literal;)*) => {
        $(
            pub static $name: Entry = Entry {
                key: concat!("plc.", $code, ".colour"),
                label: concat!("Colour of ", $label),
                group: GROUP,

                kind: Kind::Choice(<TypeColour as ecad_model::Word>::WORDS),
                slot: Slot::new(&crate::defaults::data::DATA),
                levels: SP,
                project: ProjectSource::Property,
            };
        )*

        /// The colour entry of a PLC type, by its registry code (`di`, `ai`…).
        pub fn colour_entry(code: &str) -> Option<&'static Entry> {
            match code {
                $($code => Some(&$name),)*
                _ => None,
            }
        }
    };
}

colours! {
    COLOUR_CPU = "cpu", "a CPU";
    COLOUR_IM = "im", "a bus coupler";
    COLOUR_DI = "di", "a DI slot";
    COLOUR_DQ = "dq", "a DQ slot";
    COLOUR_AI = "ai", "an AI slot";
    COLOUR_AO = "ao", "an AO slot";
    COLOUR_IOL = "iol", "an IO-Link slot";
    COLOUR_PS = "ps", "a power supply slot";
    COLOUR_PM = "pm", "a power feed slot";
    COLOUR_CM = "cm", "a communication slot";
    COLOUR_MOD = "mod", "a slot of another type";
}

/// Whether `t` is a caption pattern: text whose only `{…}` parts are `{node}`, `{slot_number}` and
/// `{slot_number:02}`, with no stray brace.
pub fn caption_ok(t: &str) -> bool {
    let mut rest = t;
    // At most one pass over the (length-capped) text.
    while let Some(i) = rest.find(['{', '}']) {
        let after = rest.get(i..).unwrap_or_default();
        if after.starts_with('}') {
            return false;
        }
        let Some(end) = after.find('}') else { return false };
        let name = after.get(1..end).unwrap_or_default();
        if !matches!(name, "node" | "slot_number" | "slot_number:02") {
            return false;
        }
        rest = after.get(end + 1..).unwrap_or_default();
    }
    true
}

pub static CAPTION: Entry = Entry {
    key: "plc.slot.caption",
    label: "Slot caption",
    group: GROUP,

    kind: Kind::Parsed { max_chars: 40, parse: caption_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static CAPTION_SHOW: Entry = Entry {
    key: "plc.text.caption.show",
    label: "Show the slot caption",
    group: GROUP,

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

ecad_model::word_enum! {
    /// How a slot in a node is named: by its own tag (`-A01`), or by its node and slot number (`-N01S02`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SlotTag {
        Own,
        Slot,
    }
}

pub static SLOT_TAG: Entry = Entry {
    key: "plc.slot.tag",
    label: "A slot is tagged by",
    group: GROUP,

    kind: Kind::Choice(<SlotTag as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Whether `t` is a slot-name pattern: 1 to 24 characters with no space, `.` or `:`, whose only
/// `{…}` parts are `{slot_number}` and `{slot_number:02}`.
pub fn slot_name_ok(t: &str) -> bool {
    caption_ok(t) && !t.contains("{node}") && ecad_model::objects::sub_part::name_ok(&t.replace("{slot_number:02}", "").replace("{slot_number}", ""))
}

pub static SLOT_NAME: Entry = Entry {
    key: "plc.slot.name",
    label: "Slot name in its node",
    group: GROUP,

    kind: Kind::Parsed { max_chars: 24, parse: slot_name_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// A prefix as Tag Settings accepts it.
fn prefix_ok(t: &str) -> bool {
    crate::devices::prefixes::valid_prefix(t).is_some()
}

macro_rules! prefixes {
    ($($name:ident = $var:ident $key:literal, $symbol:literal;)*) => {
        $(
            pub static $name: Entry = Entry {
                key: concat!("plc.", $key, ".prefix"),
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

        /// The prefix entry of PLC starter `key`.
        pub fn prefix_entry(key: crate::symbols::StarterKey) -> Option<&'static Entry> {
            match key {
                $(crate::symbols::StarterKey::$var => Some(&$name),)*
                _ => None,
            }
        }
    };
}

pub static NODE_PREFIX: Entry = Entry {
    key: "plc.node.prefix",
    label: "Tag prefix: PLC node",
    group: "Tag prefixes",

    kind: Kind::Parsed { max_chars: crate::devices::prefixes::MAX_PREFIX_LETTERS + 1, parse: prefix_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// Whether the first slot of a node prints its number: off, `-N01S00` prints as `-N01` on a page, and nowhere else.
pub static SLOT_FIRST_SHOW: Entry = Entry {
    key: "plc.slot.first.show",
    label: "Show the first slot's number on the drawing",
    group: GROUP,

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static TEST_SPARES: Entry = Entry {
    key: "plc.test.spares",
    label: "Spare channels on the I/O test sheet",
    group: GROUP,

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

prefixes! {
    PLCIM = Plcim "plcim", "PLC bus coupler";
    PLCPM = Plcpm "plcpm", "PLC power feed slot";
    PLCCM = Plccm "plccm", "PLC communication slot";
    CHDI = Chdi "chdi", "PLC digital input channel";
    CHDQ = Chdq "chdq", "PLC digital output channel";
    CHAI = Chai "chai", "PLC analogue input channel";
    CHAO = Chao "chao", "PLC analogue output channel";
    CHRTD = Chrtd "chrtd", "PLC RTD channel";
    CHTC = Chtc "chtc", "PLC thermocouple channel";
    CHIOL = Chiol "chiol", "PLC IO-Link port";
}

pub static CHANNEL_FIRST: Entry = Entry {
    key: CHANNEL_FIRST_KEY,
    label: "Number of a slot's first channel",
    group: GROUP,

    kind: Kind::Choice(<FirstNumber as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static PINS: Entry = Entry {
    key: PINS_KEY,
    label: "Pin layout of a slot",
    group: GROUP,

    kind: Kind::Choice(<PinLayout as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static ADDRESS_STYLE: Entry = Entry {
    key: "plc.address.style",
    label: "Address style",
    group: GROUP,

    kind: Kind::Choice(<AddressStyle as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static START_INPUT: Entry = Entry {
    key: START_INPUT_KEY,
    label: "First input byte of a node",
    group: GROUP,

    kind: Kind::Number { min: 0.0, max: 65535.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static START_OUTPUT: Entry = Entry {
    key: START_OUTPUT_KEY,
    label: "First output byte of a node",
    group: GROUP,

    kind: Kind::Number { min: 0.0, max: 65535.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static ANALOG_BYTES: Entry = Entry {
    key: ANALOG_BYTES_KEY,
    label: "Bytes per analogue channel",
    group: GROUP,

    kind: Kind::Number { min: 1.0, max: 16.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static IOL_BYTES: Entry = Entry {
    key: IOL_BYTES_KEY,
    label: "Bytes per IO-Link port",
    group: GROUP,

    kind: Kind::Number { min: 1.0, max: 32.0 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static SPARE_TEXT: Entry = Entry {
    key: "plc.spare.text",
    label: "Text under a spare channel",
    group: GROUP,

    kind: Kind::Text { max_chars: 16 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static NOT_USED_TEXT: Entry = Entry {
    key: "plc.not_used.text",
    label: "Text under a channel marked not used",
    group: GROUP,

    kind: Kind::Text { max_chars: 16 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

pub static ADDRESS_SHOW: Entry = Entry {
    key: "plc.text.address.show",
    label: "Show addresses on channels",
    group: GROUP,

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

pub static ROTATION: Entry = Entry {
    key: "plc.text.channel.rotation",
    label: "Channel description rotation",
    group: GROUP,

    kind: Kind::Choice(<SlotRotation as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

/// `plc.points.inputs`: the edge the terminals of a slot of inputs stand on when its page is made; a slot of inputs and
/// outputs goes by it too.
pub static POINTS_INPUTS: Entry = Entry {
    key: "plc.points.inputs",
    label: "Terminals of input slots",
    group: GROUP,

    kind: Kind::Choice(<PointsEdge as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// `plc.points.outputs`: the same for a slot of outputs alone.
pub static POINTS_OUTPUTS: Entry = Entry {
    key: "plc.points.outputs",
    label: "Terminals of output slots",
    group: GROUP,

    kind: Kind::Choice(<PointsEdge as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

// ----------------------------------------------------------------

/// Whether `t` is a page-title pattern: text whose only `{…}` parts are `{tag}`, `{plc_type}`,
/// `{channels}`, `{node}`, `{slot_number}` and `{slot_number:02}`, with no stray brace.
pub fn page_title_ok(t: &str) -> bool {
    let mut rest = t;
    while let Some(i) = rest.find(['{', '}']) {
        let after = rest.get(i..).unwrap_or_default();
        if after.starts_with('}') {
            return false;
        }
        let Some(end) = after.find('}') else { return false };
        let name = after.get(1..end).unwrap_or_default();
        if !matches!(name, "tag" | "plc_type" | "channels" | "node" | "slot_number" | "slot_number:02") {
            return false;
        }
        rest = after.get(end + 1..).unwrap_or_default();
    }
    true
}

pub static FRAME_SHOW: Entry = Entry {
    key: "plc.frame.show",
    label: "Draw a frame around a slot's cells",
    group: GROUP,

    kind: Kind::Flag,
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

pub static PAGE_TITLE: Entry = Entry {
    key: "plc.page.title",
    label: "Description of a slot's page (Add to project)",
    group: GROUP,

    kind: Kind::Parsed { max_chars: 40, parse: page_title_ok },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SP,
    project: ProjectSource::Property,
};

/// What a digital output does when the PLC stops.
pub static SAFE_DQ: Entry = Entry {
    key: "plc.safe.dq",
    label: "Safe state of a digital output",
    group: GROUP,

    kind: Kind::Choice(<SafeState as ecad_model::Word>::WORDS),
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

/// What an analogue output does when the PLC stops: `hold`, `min`, `max` or a value.
pub static SAFE_AO: Entry = Entry {
    key: "plc.safe.ao",
    label: "Safe state of an analogue output",
    group: GROUP,

    kind: Kind::Text { max_chars: 16 },
    slot: Slot::new(&crate::defaults::data::DATA),
    levels: SPO,
    project: ProjectSource::Property,
};

const fn size(key: &'static str, label: &'static str, kind: Kind) -> Entry {
    Entry { key, label, group: GROUP, kind, slot: Slot::new(&crate::defaults::data::DATA), levels: SP, project: ProjectSource::Property }
}

/// The tile of a slot on the PLC nodes page and in an overview, and the room between tiles and between rows of them.
pub(crate) static TILE_WIDTH: Entry = size("plc.tile.width", "Width of a slot's tile", Kind::Length { min: 38.0, max: 80.0 });
pub(crate) static TILE_HEIGHT: Entry = size("plc.tile.height", "Height of a slot's tile", Kind::Length { min: 45.0, max: 80.0 });
pub(crate) static TILE_GAP: Entry = size("plc.tile.gap", "Room between tiles", Kind::Length { min: 0.0, max: 20.0 });
pub(crate) static TILE_ROW_GAP: Entry = size("plc.tile.row_gap", "Room between rows of tiles", Kind::Length { min: 0.0, max: 30.0 });

/// The height of a line to sign on and the least height of a channel's row on the I/O test sheet, room to write by hand: in rows of one line.
pub(crate) static SIGN_ROW: Entry =
    size("plc.test_sheet.sign_row", "Height of a line to sign on (in rows of text)", Kind::Number { min: 1.0, max: 5.0 });
pub(crate) static LEAST_ROW: Entry =
    size("plc.test_sheet.least_row", "Least height of a channel's row (in rows of text)", Kind::Number { min: 1.0, max: 4.0 });

/// Every entry of this file, in the order `defaults` lists them.
pub static ENTRIES: &[&Entry] = &[
    &TILE_WIDTH,
    &TILE_HEIGHT,
    &TILE_GAP,
    &TILE_ROW_GAP,
    &SIGN_ROW,
    &LEAST_ROW,
    &SLOTS,
    &SLOT_FIRST,
    &CHANNELS_DI,
    &CHANNELS_DQ,
    &CHANNELS_AI,
    &CHANNELS_AO,
    &CHANNELS_IOL,
    &CAPTION,
    &CAPTION_SHOW,
    &SLOT_TAG,
    &SLOT_NAME,
    &SLOT_FIRST_SHOW,
    &TEST_SPARES,
    &NODE_PREFIX,
    &PLCIM,
    &PLCPM,
    &PLCCM,
    &CHANNEL_FIRST,
    &PINS,
    &ADDRESS_STYLE,
    &START_INPUT,
    &START_OUTPUT,
    &ANALOG_BYTES,
    &IOL_BYTES,
    &SPARE_TEXT,
    &NOT_USED_TEXT,
    &ADDRESS_SHOW,
    &ROTATION,
    &POINTS_INPUTS,
    &POINTS_OUTPUTS,
    &CHDI,
    &CHDQ,
    &CHAI,
    &CHAO,
    &CHRTD,
    &CHTC,
    &CHIOL,
    &FRAME_SHOW,
    &PAGE_TITLE,
    &SAFE_DQ,
    &SAFE_AO,
    &COLOUR_CPU,
    &COLOUR_IM,
    &COLOUR_DI,
    &COLOUR_DQ,
    &COLOUR_AI,
    &COLOUR_AO,
    &COLOUR_IOL,
    &COLOUR_PS,
    &COLOUR_PM,
    &COLOUR_CM,
    &COLOUR_MOD,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caption_patterns_name_only_node_and_slot() {
        for ok in ["{node} slot {slot_number}", "{node} Slot{slot_number:02}", "Slot", "{slot_number}"] {
            assert!(caption_ok(ok), "{ok}");
        }
        for bad in ["{node}{nope}", "{node", "node}", "{}", "{{node}}", "{slot_number:03}"] {
            assert!(!caption_ok(bad), "{bad}");
        }
        assert!(CAPTION.parse(&"x".repeat(10_000)).is_none());
    }
}
