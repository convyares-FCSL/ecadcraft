//! PLC ▸ I/O list: every channel of every slot, with its address, its terminal and where its wire goes. It is the I/O list on
//! screen ([`ecad_electrical::plc::iolist`]); a channel is changed on PLC, and its variable here too while a
//! PLC is connected.
//!
//! **Update map.** That of [`crate::reports::plain_list`].

use ecad_electrical::reports::kept::RowsOf;
use ecad_model::objects::report::ChannelColumn;
use ecad_text_macros::tr;
use ecad_widgets::table::Holds;

use crate::plc_link::listed::Key;
use crate::reports::plain_list::{PlainRows, RowAt, Words};

impl PlainRows for ChannelColumn {
    const TABLE: (&'static str, &'static str) = ("ecad.lists.channels", "channels");
    const NAMES: &'static [Self] = &[ChannelColumn::Node, ChannelColumn::Slot, ChannelColumn::Channel, ChannelColumn::Address];

    const VARIABLE: Option<Self> = Some(ChannelColumn::PlcVariable);

    fn channels(of: &RowsOf) -> Vec<Key> {
        let RowsOf::PlcChannels(_, rows) = of else { return Vec::new() };
        rows.iter().map(|r| (r.row.slot, r.row.index)).collect()
    }

    fn words() -> Words {
        Words {
            empty: tr!("printed.no_slots"),
            pick_first: tr!("plc.list.pick_a_channel_first"),
            not_drawn: tr!("plc.io_list.channel_not_drawn"),
            read_only: tr!("plc.io_list.changed_on_plc"),
            count: |n| tr!("plc.io_list.n_channel", n = n),
        }
    }

    /// A channel of a slot.
    fn at(of: &RowsOf) -> Vec<RowAt> {
        let RowsOf::PlcChannels(_, rows) = of else { return Vec::new() };
        rows.iter()
            .map(|r| RowAt {
                device: r.row.slot,
                part: r.row.index.to_string(),
                is: r.row.of(),
                points: r.row.points.clone(),
                go: r.row.page.zip(r.row.at),
            })
            .collect()
    }

    /// The test pulses, where a channel is a safety channel.
    fn also_opens(of: &RowsOf) -> &'static [Self] {
        match of {
            RowsOf::PlcChannels(_, rows) if rows.iter().any(|r| r.row.is_safety()) => &[ChannelColumn::TestPulse],
            _ => &[],
        }
    }

    fn wide(self) -> f32 {
        use ChannelColumn as C;
        match self {
            C::Channel | C::Slot | C::Wire => 70.0,
            C::PlcVariable | C::Description | C::GoesTo => 180.0,
            C::ManufacturerPartNo => 130.0,
            C::TestPulse => 160.0,
            // Short values: the columns after them, up to Checks, are in view beside the arrow of a connected PLC too.
            C::Address | C::Signal | C::Safety => 80.0,
            C::Range | C::SafeState => 90.0,
            _ => 100.0,
        }
    }

    fn holds(self) -> Holds {
        use ChannelColumn as C;
        match self {
            C::Node | C::Slot | C::SlotTag | C::Channel | C::Address => Holds::Item,
            C::Description => Holds::Description,
            C::Manufacturer => Holds::Manufacturer,
            C::ManufacturerPartNo => Holds::PartNo,
            C::Location => Holds::Location,
            C::Page => Holds::Page,
            _ => Holds::Own,
        }
    }
}
