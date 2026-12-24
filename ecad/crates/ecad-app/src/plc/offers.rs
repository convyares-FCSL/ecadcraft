//! What a slot's type, a channel's type and a channel's signal are picked from: the lists the slots row, a slot's
//! Properties and the channels table open. The types and signals are the definition's own
//! (`ecad_electrical::plc::rack::slot_types`, `ChannelKind::signals`); here they get their words, groups and colours, and
//! a last row for one of the person's own.

use ecad_text_macros::tr;

use ecad_electrical::plc::rack::{CardType, OWN_TYPE, SlotType, TypeGroup, drive_name, slot_types};
use ecad_electrical::plc::signals::kind_code;
use ecad_model::Word;
use ecad_model::objects::plc::{AnalogSensor, CUSTOM_SIGNAL, ChannelKind, PlcType, Signal};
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
        t => crate::plc::list::plc_type_words(CardType::of_stated(t)),
    }
}

/// The types a slot can be: all of them, or once its symbol is `drawn` those whose symbol has the same terminals.
pub(crate) fn types(colours: &Colours, drawn: bool) -> PickList {
    let group = |g: TypeGroup| match g {
        TypeGroup::Channels => tr!("plc.offers.inputs_and_outputs"),
        TypeGroup::PositionAndDrives => tr!("plc.offers.position_and_drives"),
        TypeGroup::Supply => tr!("plc.offers.supply"),
        TypeGroup::Other => tr!("plc.offers.other"),
    };
    let items = slot_types()
        .into_iter()
        .filter(|(_, _, t)| !drawn || CardType::of_stated(t).is_on_io_body())
        .map(|(word, g, t)| PickItem {
            group: group(g).into(),
            text: type_words(&t),
            value: word.into(),
            swatch: colours.hue(CardType::of_stated(&t)).map(|h| h.shown()),
        })
        .collect();
    PickList { items, own: own(), find: tr!("plc.offers.find_a_type").into() }
}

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
                ChannelKind::DigitalIn => CardType::Di,
                ChannelKind::DigitalOut => CardType::Dq,
                ChannelKind::AnalogIn => CardType::Ai,
                ChannelKind::AnalogOut => CardType::Ao,
                ChannelKind::IoLink => CardType::Iol,
                ChannelKind::Position => CardType::Position,
                ChannelKind::Measurement => CardType::Measurement,
            };
            let text = crate::text::label(ecad_electrical::plc::signals::kind_name(*k));
            let code = kind_code(*k);
            let text = if ty.body().is_some() { format!("{code} \u{b7} {text}") } else { text.to_string() };
            PickItem { group: String::new(), text, value: code.into(), swatch: colours.hue(ty).map(|h| h.shown()) }
        })
        .collect();
    PickList { items, own: own().filter(|_| now != Some(ChannelKind::IoLink)), find: tr!("plc.offers.find_a_channel_type").into() }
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
            PickItem { group: group.into(), text: crate::text::label(s.label()).to_string(), value: s.text(), swatch: None }
        })
        .collect();
    PickList { items, own: own().filter(|_| kind != ChannelKind::IoLink), find: tr!("plc.offers.find_a_signal").into() }
}

/// A signal of the person's own, as a command names it.
pub(crate) fn own_signal(typed: &str) -> String {
    format!("{CUSTOM_SIGNAL} {typed}")
}
