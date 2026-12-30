//! What a slot's type, a channel's type and a channel's signal are picked from: the lists the slots row, a slot's
//! Properties and the channels table open. The types and signals are the definition's own
//! (`ecad_electrical::plc::node::slot_types`, `ChannelKind::signals`); here they get their words, groups and colours, and
//! a last row for one of the person's own.

use ecad_text_macros::tr;

use ecad_electrical::plc::node::{OWN_TYPE, SlotKind, SlotType, TypeGroup, drive_name, slot_types};
use ecad_electrical::plc::signals::{AS_ITS_SLOT, AS_SLOT, kind_code};
use ecad_model::Word;
use ecad_model::objects::plc::{AnalogSensor, CUSTOM_SIGNAL, ChannelKind, ChannelSafety, PlcType, Signal};
use ecad_model::objects::signal_range::{CUSTOM_UNIT, EngineeringUnit, Quantity, SignalRange};
use ecad_widgets::pick::{Own, PickItem, PickList, Picked};

use crate::plc::colours::Colours;

/// The row for one of the person's own, last in a list.
fn own() -> Option<Own> {
    Some(Own { label: tr!("plc.offers.custom").into(), ask: tr!("plc.offers.its_name").into() })
}

/// A PLC type as a list offers it: its code and what it is.
pub(crate) fn type_words(t: &PlcType) -> String {
    match t {
        PlcType::Drive(d) => crate::text::label(drive_name(d.kind)).to_string(),
        PlcType::Custom(name) => name.to_string(),
        t => crate::plc::list::plc_type_words(SlotKind::of_stated(t)),
    }
}

/// The types a slot can be: all of them, or once its symbol is `drawn` those whose symbol has the same terminals.
pub(crate) fn types(colours: &Colours, drawn: bool) -> PickList {
    let group = |g: TypeGroup| match g {
        TypeGroup::Controllers => tr!("plc.offers.controllers"),
        TypeGroup::Channels => tr!("plc.offers.inputs_and_outputs"),
        TypeGroup::PositionAndDrives => tr!("plc.offers.position_and_drives"),
        TypeGroup::Supply => tr!("plc.offers.supply"),
        TypeGroup::Other => tr!("plc.offers.other"),
    };
    let items = slot_types()
        .into_iter()
        .filter(|(_, _, t)| !drawn || SlotKind::of_stated(t).is_on_io_body())
        .map(|(word, g, t)| PickItem {
            group: group(g).into(),
            text: type_words(&t),
            value: word.into(),
            swatch: colours.hue(SlotKind::of_stated(&t)).map(|h| ecad_model::palette::wire::WireColors::one(h.shown())),
            off: None,
        })
        .collect();
    PickList { items, own: own(), find: tr!("plc.offers.find_a_type").into(), ..PickList::default() }
}

/// What a new node can start with.
pub(crate) const NODE_STARTS: [SlotKind; 2] = [SlotKind::Cpu, SlotKind::Im];

/// The slot type `picked`, as a command names it.
pub(crate) fn picked_type(picked: Picked) -> String {
    match picked {
        Picked::Item(word) => word,
        Picked::Own(name) => format!("{OWN_TYPE} {name}"),
    }
}

/// How a list names the type a slot has.
pub(crate) fn value_of(t: &PlcType) -> String {
    SlotType(t.clone()).text()
}

/// The kinds a channel can be; its own signal, where its present kind takes one, is last.
pub(crate) fn kinds(colours: &Colours, now: Option<ChannelKind>) -> PickList {
    let items = ChannelKind::ALL
        .iter()
        .map(|k| {
            let ty = match k {
                ChannelKind::DigitalIn => SlotKind::Di,
                ChannelKind::DigitalOut => SlotKind::Dq,
                ChannelKind::AnalogIn => SlotKind::Ai,
                ChannelKind::AnalogOut => SlotKind::Ao,
                ChannelKind::IoLink => SlotKind::Iol,
                ChannelKind::Position => SlotKind::Position,
                ChannelKind::Measurement => SlotKind::Measurement,
            };
            let text = crate::text::label(ecad_electrical::plc::signals::kind_name(*k));
            let code = kind_code(*k);
            let text = if ty.body().is_some() { format!("{code} \u{b7} {text}") } else { text.to_string() };
            PickItem {
                group: String::new(),
                text,
                value: code.into(),
                swatch: colours.hue(ty).map(|h| ecad_model::palette::wire::WireColors::one(h.shown())),
                off: None,
            }
        })
        .collect();
    PickList {
        items,
        own: own().filter(|_| now != Some(ChannelKind::IoLink)),
        find: tr!("plc.offers.find_a_channel_type").into(),
        ..PickList::default()
    }
}

/// The signals a channel of `kind` can carry.
pub(crate) fn signals(kind: ChannelKind) -> PickList {
    let items = kind
        .signals()
        .iter()
        .map(|s| {
            let group = match s {
                Signal::AnalogIn(a) => match a.sensor() {
                    AnalogSensor::Electrical => tr!("plc.offers.current_and_voltage"),
                    AnalogSensor::Rtd => tr!("plc.offers.rtd"),
                    AnalogSensor::Thermocouple => tr!("plc.offers.thermocouples"),
                },
                _ => "",
            };
            PickItem { group: group.into(), text: crate::text::label(s.label()).to_string(), value: s.text(), swatch: None, off: None }
        })
        .collect();
    PickList { items, own: own().filter(|_| kind != ChannelKind::IoLink), find: tr!("plc.offers.find_a_signal").into(), ..PickList::default() }
}

/// The units a range can be in.
pub(crate) fn units() -> PickList {
    let group = |q: Option<Quantity>| match q {
        Some(Quantity::Temperature) => tr!("plc.offers.temperature"),
        Some(Quantity::Pressure) => tr!("plc.offers.pressure"),
        Some(Quantity::Flow) => tr!("plc.offers.flow"),
        Some(Quantity::Ratio) => tr!("plc.offers.ratio"),
        Some(Quantity::Length) => tr!("plc.offers.length"),
        Some(Quantity::Speed) => tr!("plc.offers.speed"),
        Some(Quantity::Electrical) => tr!("plc.offers.electrical"),
        Some(Quantity::Force) => tr!("plc.offers.force"),
        Some(Quantity::Volume) => tr!("plc.offers.volume"),
        None => "",
    };
    let items = EngineeringUnit::LISTED
        .iter()
        .map(|u| PickItem { group: group(u.quantity()).into(), text: u.label().into(), value: u.text(), swatch: None, off: None })
        .collect();
    PickList { items, own: own(), find: tr!("plc.offers.find_a_unit").into(), ..PickList::default() }
}

/// A unit of the person's own, or a whole range typed in the unit's list, as a command names it.
pub(crate) fn own_unit(typed: &str) -> String {
    match SignalRange::has_ends(typed) {
        true => typed.to_string(),
        false => EngineeringUnit::parse(typed).map_or_else(|| format!("{CUSTOM_UNIT} {typed}"), |u| u.text()),
    }
}

/// A channel's safety, in the language shown.
pub(crate) fn safety_words(s: ChannelSafety) -> &'static str {
    match s {
        ChannelSafety::Safety => tr!("plc.list.safety"),
        ChannelSafety::Standard => tr!("plc.list.standard_channel"),
    }
}

/// What a channel's safety can be: its own, or its slot's.
pub(crate) fn safety() -> PickList {
    let item = |text: &str, value: &str| PickItem { text: text.into(), value: value.into(), ..PickItem::default() };
    let own = ChannelSafety::ALL.iter().map(|s| item(safety_words(*s), s.word()));
    let items = own.chain([item(crate::text::label(AS_ITS_SLOT), AS_SLOT)]).collect();
    PickList { items, own: None, find: tr!("plc.offers.find").into(), ..PickList::default() }
}

/// A signal of the person's own, as a command names it.
pub(crate) fn own_signal(typed: &str) -> String {
    format!("{CUSTOM_SIGNAL} {typed}")
}
