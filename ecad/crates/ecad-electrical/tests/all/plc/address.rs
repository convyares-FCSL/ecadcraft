//! Rules of `plc::address` (moved from its unit tests): a document or text in, a result out.

use ecad_electrical::plc::address::*;

#[test]
fn automatic_addresses_follow_each_address_style() {
    let word = |at| Place::Bytes { at, size: 2 };
    let b = Block { input: Some((2, 2)), output: None, pinned: false, overflow: false };
    assert_eq!(automatic(Style::ByteBit, &b, 3, Place::Bit(11), 11, false).as_deref(), Some("I3.3"));
    assert_eq!(automatic(Style::Iec, &b, 3, Place::Bit(11), 11, false).as_deref(), Some("%IX3.3"));
    assert_eq!(automatic(Style::Slot, &b, 3, Place::Bit(4), 4, false).as_deref(), Some("I:3/04"));
    assert_eq!(automatic(Style::None, &b, 3, Place::Bit(4), 4, false), None);
    assert_eq!(automatic(Style::ByteBit, &b, 3, Place::Bit(16), 16, false), None, "past the block");
    let a = Block { input: Some((4, 8)), output: None, pinned: false, overflow: false };
    assert_eq!(automatic(Style::ByteBit, &a, 4, word(4), 2, false).as_deref(), Some("IW8"));
    assert_eq!(automatic(Style::Iec, &a, 4, word(6), 3, false).as_deref(), Some("%IW10"));
    let q = Block { input: None, output: Some((8, 2)), pinned: false, overflow: false };
    assert_eq!(automatic(Style::Slot, &q, 6, Place::Bit(1), 1, true).as_deref(), Some("O:6/01"));
    assert_eq!(block_words(Style::ByteBit, false, (2, 2)), "I2–I3");
    // Hostile arithmetic: no panic, no address.
    let edge = Block { input: Some((MAX_BYTE, 1)), output: None, pinned: true, overflow: false };
    assert_eq!(automatic(Style::ByteBit, &edge, 1, word(18), 9, false), None);
}

/// A slot of several kinds of channel counts each direction by itself: its bits, then its values, group after group;
/// two channels never share a place.
#[test]
fn a_mixed_slots_channels_have_places_of_their_own() {
    use ecad_model::objects::plc::*;
    let group = |s: Signal, n| ChannelGroup::new(s, n);
    let mut m = PlcModule::new(
        PlcType::Mixed,
        vec![
            group(Signal::DigitalIn(DigitalSignal::Dc24v), 8),
            group(Signal::DigitalOut(DigitalSignal::Dc24v), 4),
            group(Signal::AnalogIn(AnalogSignal::Pt100), 2),
        ],
    );
    let bytes = ChannelBytes { port: 4, other: 2 };
    let places = |m: &PlcModule| (0..m.channel_count()).map(|i| Layout::new(m, bytes).places(i)).collect::<Vec<_>>();
    let all = places(&m);
    assert_eq!(all[7], (Some(Place::Bit(7)), None));
    assert_eq!(all[8], (None, Some(Place::Bit(0))), "outputs count by themselves");
    assert_eq!(all[12], (Some(Place::Bytes { at: 2, size: 2 }), None), "the values come after the bits, from an even byte");
    // One input turned into an output leaves every other channel where it was.
    m.edit_channel(3, |c| c.signal = Some(Signal::DigitalOut(DigitalSignal::Relay)));
    let turned = places(&m);
    assert!(turned[3].0.is_none() && turned[3].1.is_some());
    assert_eq!(turned[4], all[4]);
    let outputs: Vec<Place> = turned.iter().filter_map(|p| p.1).collect();
    let distinct = outputs.iter().enumerate().all(|(n, p)| !outputs[..n].contains(p));
    assert!(distinct, "{outputs:?}");
    // A value among the bits takes its own bytes only.
    let mut di = PlcModule::new(PlcType::DigitalIn, vec![group(Signal::DigitalIn(DigitalSignal::Dc24v), 8)]);
    for i in [6, 7] {
        di.edit_channel(i, |c| c.signal = Some(Signal::AnalogIn(AnalogSignal::Pt100)));
    }
    let at = |i: usize| places(&di)[i].0;
    assert_eq!((at(6), at(7)), (Some(Place::Bytes { at: 2, size: 2 }), Some(Place::Bytes { at: 4, size: 2 })));
}

/// A slot with groups of inputs and of outputs starts each from its own bit 0; one whose channels are each set as an
/// input or an output addresses a channel by its place. Changing between the two loses nothing said of a channel.
#[test]
fn a_slots_groups_say_whether_its_outputs_start_from_bit_0_or_follow_the_channels_place() {
    use ecad_model::objects::plc::*;
    let digital_in = || Signal::DigitalIn(DigitalSignal::Dc24v);
    let mut m = PlcModule::new(PlcType::Mixed, vec![ChannelGroup::new(digital_in(), 8)]);
    let bytes = ChannelBytes { port: 4, other: 2 };
    let bits = |m: &PlcModule| -> Vec<(bool, u32)> {
        let layout = Layout::new(m, bytes);
        let bit = |p| if let Some(Place::Bit(b)) = p { Some(b) } else { None };
        (0..m.channel_count()).map(|i| layout.places(i)).map(|(i, o)| bit(i).map(|b| (false, b)).or(bit(o).map(|b| (true, b))).unwrap()).collect()
    };
    for i in 4..8 {
        m.edit_channel(i, |c| c.signal = Some(Signal::DigitalOut(DigitalSignal::Relay)));
    }
    m.edit_channel(6, |c| c.text = Some(ChannelText::new("Pump").unwrap()));
    assert!(m.is_by_place());
    assert_eq!(bits(&m)[4..], [(true, 4), (true, 5), (true, 6), (true, 7)], "by the channel's place");
    m.group_by_kind();
    assert!(!m.is_by_place());
    assert_eq!(bits(&m)[..4], [(false, 0), (false, 1), (false, 2), (false, 3)]);
    assert_eq!(bits(&m)[4..], [(true, 0), (true, 1), (true, 2), (true, 3)], "the outputs from their own bit 0");
    let said = |m: &PlcModule| (m.signal_of(6).cloned(), m.channel(6).and_then(|c| c.text.as_ref()).map(ToString::to_string));
    assert_eq!(said(&m), (Some(Signal::DigitalOut(DigitalSignal::Relay)), Some("Pump".into())));
    m.group_by_place();
    assert!(m.is_by_place() && bits(&m)[4] == (true, 4));
    assert_eq!(said(&m), (Some(Signal::DigitalOut(DigitalSignal::Relay)), Some("Pump".into())));
}
