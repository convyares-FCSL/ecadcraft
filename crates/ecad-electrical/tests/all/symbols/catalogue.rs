//! The starter catalogue and the symbol rules (formerly the inline tests of `symbols`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::symbols::groups::family_of;
use ecad_electrical::symbols::{anchors::*, catalogue::*, project::*, rules::*, *};
use ecad_model::SymbolFamily;
use ecad_model::{Pt, Word};

/// The first definition id of the starter catalogue.
const DEF_BASE: u128 = 0x0000_ecad_0018_5ea1_0000_0000_0001_0000;

#[test]
fn starters_are_keyed_in_order() {
    // One row per StarterKey, in variant order, and each key reads back from its word.
    assert_eq!(STARTERS.len(), StarterKey::ALL.len());
    for (i, (s, k)) in STARTERS.iter().zip(StarterKey::ALL).enumerate() {
        assert_eq!(s.key, *k, "row {i}");
        assert_eq!(starter(*k).key, *k);
        assert_eq!(StarterKey::parse(k.word()), Some(*k));
        assert_eq!(by_key(&k.word().to_uppercase()).map(|x| x.key), Some(*k));
    }
    assert!(by_key("nosuch").is_none());
}

/// Every built-in starter's identity, word by word. A project stores a starter by this ID (its tag
/// prefix, its placed copies' origin), so an ID is assigned once: a row here never changes, never
/// moves to another starter and is never reused. A new starter adds a row with a new ID; a renamed
/// starter keeps its ID and changes only its word.
const STARTER_IDS: &[(&str, u128)] = &[
    ("coil", 0x0000_ecad_0018_5ea1_0000_0000_0001_0001),
    ("no", 0x0000_ecad_0018_5ea1_0000_0000_0001_0002),
    ("nc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0003),
    ("power3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0004),
    ("mcb1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0005),
    ("mcb2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0006),
    ("fuse", 0x0000_ecad_0018_5ea1_0000_0000_0001_0007),
    ("psu", 0x0000_ecad_0018_5ea1_0000_0000_0001_0008),
    ("pbno", 0x0000_ecad_0018_5ea1_0000_0000_0001_0009),
    ("pbnc", 0x0000_ecad_0018_5ea1_0000_0000_0001_000a),
    ("sel", 0x0000_ecad_0018_5ea1_0000_0000_0001_000b),
    ("lamp", 0x0000_ecad_0018_5ea1_0000_0000_0001_000c),
    ("motor3", 0x0000_ecad_0018_5ea1_0000_0000_0001_000d),
    ("motor1", 0x0000_ecad_0018_5ea1_0000_0000_0001_000e),
    ("motordc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0017),
    ("trafo", 0x0000_ecad_0018_5ea1_0000_0000_0001_000f),
    ("terminal_block", 0x0000_ecad_0018_5ea1_0000_0000_0001_0010),
    ("terminal_block_pe", 0x0000_ecad_0018_5ea1_0000_0000_0001_0015),
    ("di", 0x0000_ecad_0018_5ea1_0000_0000_0001_0011),
    ("do", 0x0000_ecad_0018_5ea1_0000_0000_0001_0012),
    ("continuation", 0x0000_ecad_0018_5ea1_0000_0000_0001_0014),
    ("continuation_filled", 0x0000_ecad_0018_5ea1_0000_0000_0001_0016),
    ("continuation_hexagon", 0x0000_ecad_0018_5ea1_0000_0000_0001_0018),
    ("co", 0x0000_ecad_0018_5ea1_0000_0000_0001_0101),
    ("swco", 0x0000_ecad_0018_5ea1_0000_0000_0001_0102),
    ("power1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0113),
    ("power2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0114),
    ("power4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0103),
    ("rcbo2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0104),
    ("rcd2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0105),
    ("rcd4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0106),
    ("ssrin", 0x0000_ecad_0018_5ea1_0000_0000_0001_0107),
    ("ssrout", 0x0000_ecad_0018_5ea1_0000_0000_0001_0108),
    ("fuse_terminal_block", 0x0000_ecad_0018_5ea1_0000_0000_0001_0109),
    ("fusebank4", 0x0000_ecad_0018_5ea1_0000_0000_0001_010a),
    ("fusebank6", 0x0000_ecad_0018_5ea1_0000_0000_0001_010b),
    ("fusebank8", 0x0000_ecad_0018_5ea1_0000_0000_0001_010c),
    ("fusebank10", 0x0000_ecad_0018_5ea1_0000_0000_0001_010d),
    ("fusebank12", 0x0000_ecad_0018_5ea1_0000_0000_0001_010e),
    ("isolator3", 0x0000_ecad_0018_5ea1_0000_0000_0001_010f),
    ("mcb3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0110),
    ("mpcb3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0111),
    ("overload3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0112),
    ("ecp2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0115),
    ("ecp4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0116),
    ("ecp8", 0x0000_ecad_0018_5ea1_0000_0000_0001_0117),
    ("ecpfeed", 0x0000_ecad_0018_5ea1_0000_0000_0001_0118),
    ("ecpchannel", 0x0000_ecad_0018_5ea1_0000_0000_0001_0119),
    ("ecpreset", 0x0000_ecad_0018_5ea1_0000_0000_0001_011a),
    ("prox3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0201),
    ("floatno", 0x0000_ecad_0018_5ea1_0000_0000_0001_0202),
    ("floatnc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0203),
    ("rollerno", 0x0000_ecad_0018_5ea1_0000_0000_0001_0204),
    ("rollernc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0205),
    ("interlocknc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0206),
    ("interlockno", 0x0000_ecad_0018_5ea1_0000_0000_0001_0207),
    ("valve", 0x0000_ecad_0018_5ea1_0000_0000_0001_0208),
    ("valve2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0209),
    ("tc", 0x0000_ecad_0018_5ea1_0000_0000_0001_020a),
    ("pressureno", 0x0000_ecad_0018_5ea1_0000_0000_0001_020c),
    ("pressurenc", 0x0000_ecad_0018_5ea1_0000_0000_0001_020d),
    ("flowno", 0x0000_ecad_0018_5ea1_0000_0000_0001_020e),
    ("flownc", 0x0000_ecad_0018_5ea1_0000_0000_0001_020f),
    ("photo3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0210),
    ("pressuretx", 0x0000_ecad_0018_5ea1_0000_0000_0001_0211),
    ("flowtx", 0x0000_ecad_0018_5ea1_0000_0000_0001_0212),
    ("leveltx", 0x0000_ecad_0018_5ea1_0000_0000_0001_0213),
    ("gastx", 0x0000_ecad_0018_5ea1_0000_0000_0001_0214),
    ("rtd3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0215),
    ("heater", 0x0000_ecad_0018_5ea1_0000_0000_0001_020b),
    ("socket2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0301),
    ("socket3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0302),
    ("socket4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0303),
    ("socket6", 0x0000_ecad_0018_5ea1_0000_0000_0001_0304),
    ("socket8", 0x0000_ecad_0018_5ea1_0000_0000_0001_0305),
    ("socket12", 0x0000_ecad_0018_5ea1_0000_0000_0001_0306),
    ("plug2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0307),
    ("plug3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0308),
    ("plug4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0309),
    ("plug6", 0x0000_ecad_0018_5ea1_0000_0000_0001_030a),
    ("plug8", 0x0000_ecad_0018_5ea1_0000_0000_0001_030b),
    ("plug12", 0x0000_ecad_0018_5ea1_0000_0000_0001_030c),
    ("dsub9s", 0x0000_ecad_0018_5ea1_0000_0000_0001_030d),
    ("dsub15s", 0x0000_ecad_0018_5ea1_0000_0000_0001_030e),
    ("dsub25s", 0x0000_ecad_0018_5ea1_0000_0000_0001_030f),
    ("dsub9p", 0x0000_ecad_0018_5ea1_0000_0000_0001_0310),
    ("dsub15p", 0x0000_ecad_0018_5ea1_0000_0000_0001_0311),
    ("dsub25p", 0x0000_ecad_0018_5ea1_0000_0000_0001_0312),
    ("m12s4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0313),
    ("m12s5", 0x0000_ecad_0018_5ea1_0000_0000_0001_0314),
    ("m12s8", 0x0000_ecad_0018_5ea1_0000_0000_0001_0315),
    ("m12p4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0316),
    ("m12p5", 0x0000_ecad_0018_5ea1_0000_0000_0001_0317),
    ("m12p8", 0x0000_ecad_0018_5ea1_0000_0000_0001_0318),
    ("rj45", 0x0000_ecad_0018_5ea1_0000_0000_0001_0319),
    ("usba", 0x0000_ecad_0018_5ea1_0000_0000_0001_031a),
    ("usbb", 0x0000_ecad_0018_5ea1_0000_0000_0001_031b),
    ("pinpair", 0x0000_ecad_0018_5ea1_0000_0000_0001_031c),
    ("pins", 0x0000_ecad_0018_5ea1_0000_0000_0001_031d),
    ("pinp", 0x0000_ecad_0018_5ea1_0000_0000_0001_031e),
    ("twist", 0x0000_ecad_0018_5ea1_0000_0000_0001_031f),
    ("screen", 0x0000_ecad_0018_5ea1_0000_0000_0001_0320),
    ("plccpu", 0x0000_ecad_0018_5ea1_0000_0000_0001_0401),
    ("plcps", 0x0000_ecad_0018_5ea1_0000_0000_0001_0402),
    ("plcdi", 0x0000_ecad_0018_5ea1_0000_0000_0001_0403),
    ("plcdq", 0x0000_ecad_0018_5ea1_0000_0000_0001_0404),
    ("plcai", 0x0000_ecad_0018_5ea1_0000_0000_0001_0405),
    ("plcao", 0x0000_ecad_0018_5ea1_0000_0000_0001_0406),
    ("plcrtd", 0x0000_ecad_0018_5ea1_0000_0000_0001_0407),
    ("plciol", 0x0000_ecad_0018_5ea1_0000_0000_0001_0408),
    ("terminal_block2.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0501),
    ("terminal_block2.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0502),
    ("terminal_block2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0503),
    ("terminal_block2_bridged.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0504),
    ("terminal_block2_bridged.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0505),
    ("terminal_block2_bridged", 0x0000_ecad_0018_5ea1_0000_0000_0001_0506),
    ("terminal_block3.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0507),
    ("terminal_block3.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0508),
    ("terminal_block3.3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0509),
    ("terminal_block3", 0x0000_ecad_0018_5ea1_0000_0000_0001_050a),
    ("terminal_block_lnpe.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_050b),
    ("terminal_block_lnpe.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_050c),
    ("terminal_block_lnpe.3", 0x0000_ecad_0018_5ea1_0000_0000_0001_050d),
    ("terminal_block_lnpe", 0x0000_ecad_0018_5ea1_0000_0000_0001_050e),
    ("terminal_block_sensor.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_050f),
    ("terminal_block_sensor.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0510),
    ("terminal_block_sensor.3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0511),
    ("terminal_block_sensor", 0x0000_ecad_0018_5ea1_0000_0000_0001_0512),
    ("terminal_block_disconnect", 0x0000_ecad_0018_5ea1_0000_0000_0001_0513),
    ("terminal_block_fuse", 0x0000_ecad_0018_5ea1_0000_0000_0001_0514),
    ("terminal_block_sensor2.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0515),
    ("terminal_block_sensor2.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0516),
    ("terminal_block_sensor2.3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0517),
    ("terminal_block_sensor2.4", 0x0000_ecad_0018_5ea1_0000_0000_0001_0518),
    ("terminal_block_sensor2.5", 0x0000_ecad_0018_5ea1_0000_0000_0001_0519),
    ("terminal_block_sensor2.6", 0x0000_ecad_0018_5ea1_0000_0000_0001_051a),
    ("terminal_block_sensor2", 0x0000_ecad_0018_5ea1_0000_0000_0001_051b),
    ("terminal_block3_bridged.1", 0x0000_ecad_0018_5ea1_0000_0000_0001_051c),
    ("terminal_block3_bridged.2", 0x0000_ecad_0018_5ea1_0000_0000_0001_051d),
    ("terminal_block3_bridged.3", 0x0000_ecad_0018_5ea1_0000_0000_0001_051e),
    ("terminal_block3_bridged", 0x0000_ecad_0018_5ea1_0000_0000_0001_051f),
    ("plcim", 0x0000_ecad_0018_5ea1_0000_0000_0001_0409),
    ("plcpm", 0x0000_ecad_0018_5ea1_0000_0000_0001_040a),
    ("plccm", 0x0000_ecad_0018_5ea1_0000_0000_0001_040b),
    ("chdi", 0x0000_ecad_0018_5ea1_0000_0000_0001_040c),
    ("chdq", 0x0000_ecad_0018_5ea1_0000_0000_0001_040d),
    ("chai", 0x0000_ecad_0018_5ea1_0000_0000_0001_040e),
    ("chao", 0x0000_ecad_0018_5ea1_0000_0000_0001_040f),
    ("chrtd", 0x0000_ecad_0018_5ea1_0000_0000_0001_0410),
    ("chiol", 0x0000_ecad_0018_5ea1_0000_0000_0001_0411),
    ("chtc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0412),
    ("chterm", 0x0000_ecad_0018_5ea1_0000_0000_0001_0413),
    ("estop1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0601),
    ("estop2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0602),
    ("estop3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0603),
    ("sel3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0604),
    ("safetyrelay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0605),
    ("safetyhead", 0x0000_ecad_0018_5ea1_0000_0000_0001_0606),
    ("drive3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0607),
    ("drive1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0608),
    ("drivectl", 0x0000_ecad_0018_5ea1_0000_0000_0001_0609),
    ("earth", 0x0000_ecad_0018_5ea1_0000_0000_0001_060a),
    ("earthpe", 0x0000_ecad_0018_5ea1_0000_0000_0001_060b),
    ("earthbar5", 0x0000_ecad_0018_5ea1_0000_0000_0001_060c),
    ("earthbar10", 0x0000_ecad_0018_5ea1_0000_0000_0001_060d),
    ("earthbar20", 0x0000_ecad_0018_5ea1_0000_0000_0001_060e),
    ("blackbox", 0x0000_ecad_0018_5ea1_0000_0000_0001_060f),
    ("psuok1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0610),
    ("psuok3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0611),
    ("psu3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0612),
    ("coil_on_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0613),
    ("coil_off_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0614),
    ("no_on_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0615),
    ("nc_on_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0616),
    ("no_off_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0617),
    ("nc_off_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_0618),
    ("co_on_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_061a),
    ("co_off_delay", 0x0000_ecad_0018_5ea1_0000_0000_0001_061b),
    ("coil_pulse", 0x0000_ecad_0018_5ea1_0000_0000_0001_061c),
    ("coil_latching", 0x0000_ecad_0018_5ea1_0000_0000_0001_061d),
    ("coil_ac", 0x0000_ecad_0018_5ea1_0000_0000_0001_061e),
    ("estop", 0x0000_ecad_0018_5ea1_0000_0000_0001_0680),
    ("latchno", 0x0000_ecad_0018_5ea1_0000_0000_0001_0681),
    ("latchnc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0682),
    ("latchnonc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0683),
    ("selnc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0684),
    ("selnonc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0685),
    ("keyno", 0x0000_ecad_0018_5ea1_0000_0000_0001_0686),
    ("keynonc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0687),
    ("sel3back", 0x0000_ecad_0018_5ea1_0000_0000_0001_0688),
    ("sel3back2", 0x0000_ecad_0018_5ea1_0000_0000_0001_0689),
    ("power", 0x0000_ecad_0018_5ea1_0000_0000_0001_068a),
    ("otripnc", 0x0000_ecad_0018_5ea1_0000_0000_0001_068b),
    ("otripno", 0x0000_ecad_0018_5ea1_0000_0000_0001_068c),
    ("mcb1n", 0x0000_ecad_0018_5ea1_0000_0000_0001_068d),
    ("mccb", 0x0000_ecad_0018_5ea1_0000_0000_0001_068e),
    ("isolator", 0x0000_ecad_0018_5ea1_0000_0000_0001_068f),
    ("isolatorfuse", 0x0000_ecad_0018_5ea1_0000_0000_0001_0690),
    ("rcd", 0x0000_ecad_0018_5ea1_0000_0000_0001_0691),
    ("ups", 0x0000_ecad_0018_5ea1_0000_0000_0001_0692),
    ("battery", 0x0000_ecad_0018_5ea1_0000_0000_0001_0693),
    ("dcdc", 0x0000_ecad_0018_5ea1_0000_0000_0001_0694),
    ("trafoct", 0x0000_ecad_0018_5ea1_0000_0000_0001_0695),
    ("trafo3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0696),
    ("trafotap", 0x0000_ecad_0018_5ea1_0000_0000_0001_0697),
    ("filter1", 0x0000_ecad_0018_5ea1_0000_0000_0001_0698),
    ("filter3", 0x0000_ecad_0018_5ea1_0000_0000_0001_0699),
    ("outlet", 0x0000_ecad_0018_5ea1_0000_0000_0001_069a),
    ("motor6", 0x0000_ecad_0018_5ea1_0000_0000_0001_069b),
    ("fan1", 0x0000_ecad_0018_5ea1_0000_0000_0001_069c),
    ("fan3", 0x0000_ecad_0018_5ea1_0000_0000_0001_069d),
    ("horn", 0x0000_ecad_0018_5ea1_0000_0000_0001_069e),
    ("buzzer", 0x0000_ecad_0018_5ea1_0000_0000_0001_069f),
    ("beacon", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a0),
    ("prox2", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a1),
    ("photo4", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a2),
    ("lightemitter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a3),
    ("lightreceiver", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a4),
    ("rtd2", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a5),
    ("rtd4", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a6),
    ("temptx", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a7),
    ("tempno", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a8),
    ("tempnc", 0x0000_ecad_0018_5ea1_0000_0000_0001_06a9),
    ("resistor", 0x0000_ecad_0018_5ea1_0000_0000_0001_06aa),
    ("diode", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ab),
    ("varistor", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ac),
    ("ptc", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ad),
    ("rj45one", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ae),
    ("usbaone", 0x0000_ecad_0018_5ea1_0000_0000_0001_06af),
    ("usbbone", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b0),
    ("screenstart", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b1),
    ("screenmiddle", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b2),
    ("screenend", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b3),
    ("screenearth", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b4),
    ("earthbar", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b5),
    ("netswitch", 0x0000_ecad_0018_5ea1_0000_0000_0001_06b6),
    ("slsupply", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c0),
    ("slbusbar", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c1),
    ("sltrafo", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c3),
    ("slgenerator", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c4),
    ("slchangeover", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c5),
    ("slsurge", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c6),
    ("slisolator", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c7),
    ("slisolatorfuse", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c8),
    ("slfuse", 0x0000_ecad_0018_5ea1_0000_0000_0001_06c9),
    ("slmcb", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ca),
    ("slmccb", 0x0000_ecad_0018_5ea1_0000_0000_0001_06cb),
    ("slrcd", 0x0000_ecad_0018_5ea1_0000_0000_0001_06cc),
    ("slrcbo", 0x0000_ecad_0018_5ea1_0000_0000_0001_06cd),
    ("slmpcb", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ce),
    ("slcontactor", 0x0000_ecad_0018_5ea1_0000_0000_0001_06cf),
    ("sloverload", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d0),
    ("slstarter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d1),
    ("slreversing", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d2),
    ("slstardelta", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d3),
    ("slsoftstarter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d4),
    ("sldrive", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d5),
    ("slmotor", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d6),
    ("slheater", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d7),
    ("sloutlet", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d8),
    ("slpsu", 0x0000_ecad_0018_5ea1_0000_0000_0001_06d9),
    ("slups", 0x0000_ecad_0018_5ea1_0000_0000_0001_06da),
    ("slload", 0x0000_ecad_0018_5ea1_0000_0000_0001_06db),
    ("slct", 0x0000_ecad_0018_5ea1_0000_0000_0001_06dc),
    ("slmeter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06dd),
    ("sldevice", 0x0000_ecad_0018_5ea1_0000_0000_0001_06de),
    ("coil_set", 0x0000_ecad_0018_5ea1_0000_0000_0001_061f),
    ("coil_reset", 0x0000_ecad_0018_5ea1_0000_0000_0001_0620),
    ("capacitor", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e0),
    ("capacitorpol", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e1),
    ("potentiometer", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e2),
    ("inductor", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e3),
    ("bridge", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e4),
    ("rc", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e5),
    ("surge", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e6),
    ("led", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e7),
    ("ammeter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e8),
    ("voltmeter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06e9),
    ("hourmeter", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ea),
    ("ct", 0x0000_ecad_0018_5ea1_0000_0000_0001_06eb),
    ("earthfe", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ec),
    ("frame", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ed),
    ("usbcone", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ee),
    ("usbc", 0x0000_ecad_0018_5ea1_0000_0000_0001_06ef),
];

#[test]
fn every_starter_keeps_its_fixed_id() {
    let mut ids = BTreeSet::new();
    for (word, id) in STARTER_IDS {
        assert!(ids.insert(*id), "{word}: ID {id:032x} given twice");
        let s = by_key(word).unwrap_or_else(|| panic!("{word} is no starter"));
        assert_eq!(s.id.0, *id, "{word} changed its ID");
        assert_eq!(s.symbol().library, STARTER_LIBRARY);
        assert_eq!(by_symbol(s.symbol()).map(|x| x.key), Some(s.key), "{word} by its ID");
    }
    assert_eq!(STARTER_IDS.len(), STARTERS.len(), "a starter without a row in STARTER_IDS");
}

/// The coils of a latching relay are found by what they do and by what the relay is called, in English, German and French.
#[test]
fn the_two_coils_of_a_latching_relay_are_found_by_what_they_do() {
    let found = |q: &str, key: &str| search(&ecad_model::Document::default(), q).iter().any(|s| s.key.word() == key);
    for q in ["latching", "haftrelais", "accrochage", "bistable"] {
        assert!(found(q, "coil_set") && found(q, "coil_reset"), "{q}");
    }
    for (set, reset) in [("set coil", "reset coil"), ("setzen", "rücksetzen"), ("enclenchement", "déclenchement")] {
        assert!(found(set, "coil_set") && found(reset, "coil_reset"), "{set}, {reset}");
    }
    assert!(found("set", "coil_set") && found("reset", "coil_reset"));
}

#[test]
fn every_starter_is_valid_and_on_the_grid() {
    let mut keys = std::collections::BTreeSet::new();
    let mut ids = std::collections::BTreeSet::new();
    for s in STARTERS.iter() {
        assert!(keys.insert(s.key) && ids.insert(s.id), "{} repeated", s.key);
        let d = s.iso_definition().unwrap();
        // A cable mark is drawn on cores and never touches a net: it has no connection points.
        assert!(!d.graphics.is_empty() && d.connection_points.is_empty() == (s.kind == Kind::CableMark), "{}", s.key);
        for t in &d.connection_points {
            let on = |v: f64| (v / SYMBOL_GRID_MM - (v / SYMBOL_GRID_MM).round()).abs() < 1e-9;
            if t.key.edge().is_some() {
                // A terminal's sides sit on its Ø 2 circle around an origin on the grid.
                assert!((t.at.x.hypot(t.at.y) - 1.0).abs() < 1e-9, "{} side {} off its circle", s.key, t.key);
                continue;
            }
            let one_level = ecad_electrical::terminal_strips::terminal_blocks::of_starter(s.key).is_some_and(|(ty, n)| ty.multi() && n.is_some());
            if one_level {
                // One level drawn alone: its clamps sit on the top and bottom of its Ø 3 circle around an origin on the grid.
                assert!((t.at.x.hypot(t.at.y) - 1.5).abs() < 1e-9, "{} clamp {} off its circle", s.key, t.key);
                continue;
            }
            assert!(on(t.at.x) && on(t.at.y), "{} terminal {} off the grid", s.key, t.key);
        }
        assert_eq!(of_definition(d).map(|x| x.key), Some(s.key));
        // The origin's hash is the content's.
        let o = d.origin.clone().unwrap();
        let mut bare = d.clone();
        bare.origin = None;
        assert_eq!(ecad_file::definition_hash(&bare).unwrap(), o.content_hash);
    }
    // The 23 basic symbols (with the three continuations and the PE terminal block), the families'
    // 20 + 21 + 27 + 8, the electronic circuit protector (6), the multi-level terminal blocks (31), connector pins (3), cable marks (2),
    // PLC modules (3), channel cells (7), a slot's terminal (1), what controls a machine: emergency stops to earth (18), timers (8),
    // coils of their own sort (5), the rest of the ISO set (55), single-line symbols (30), and the everyday parts (16).
    assert_eq!(STARTERS.len(), 23 + 20 + 21 + 27 + 8 + 6 + 31 + 3 + 2 + 3 + 7 + 1 + 18 + 8 + 5 + 55 + 30 + 16);
    // A definition ID's block says which groups it holds; the first block holds the first symbols, of any.
    for s in STARTERS.iter() {
        let n = s.id.0 - DEF_BASE;
        let groups: &[SymbolFamily] = match n >> 8 {
            0 => SymbolFamily::ALL,
            1 => &[SymbolFamily::Contacts, SymbolFamily::Protection],
            2 => &[SymbolFamily::Sensors, SymbolFamily::Actuators],
            3 => &[SymbolFamily::Connectors],
            4 => &[SymbolFamily::Plc],
            5 => &[SymbolFamily::Terminals],
            6 if n < 0x680 => &[SymbolFamily::Contacts, SymbolFamily::Actuators, SymbolFamily::Supplies, SymbolFamily::Terminals, SymbolFamily::Plc],
            // The rest of the ISO set and the single-line symbols are of every kind.
            6 => SymbolFamily::ALL,
            _ => &[],
        };
        assert!(groups.contains(&s.group), "{} id {n:#x} outside its block", s.key);
    }
}

/// Each new symbol's box (width, height) and labels in definition order.
const NEW: &[(&str, f64, f64, &str)] = &[
    ("co", 5.0, 10.0, "11/12/14"),
    ("swco", 13.0, 10.0, "11/12/14"),
    ("power1", 2.0, 10.0, "1/2"),
    ("power2", 7.0, 10.0, "1/2/3/4"),
    ("power4", 17.0, 10.0, "1/2/3/4/5/6/7/8"),
    ("rcbo2", 11.5, 20.0, "1/2/N1/N2"),
    ("rcd2", 11.5, 20.0, "1/2/N1/N2"),
    ("rcd4", 21.5, 20.0, "1/2/3/4/5/6/N1/N2"),
    ("ssrin", 5.0, 10.0, "A1/A2"),
    ("ssrout", 4.5, 10.0, "1/2"),
    ("fuse_terminal_block", 3.5, 10.0, "1/2"),
    ("fusebank4", 25.0, 35.0, "L+/M/1/2/3/4"),
    ("fusebank6", 35.0, 35.0, "L+/M/1/2/3/4/5/6"),
    ("fusebank8", 45.0, 35.0, "L+/M/1/2/3/4/5/6/7/8"),
    ("fusebank10", 55.0, 35.0, "L+/M/1/2/3/4/5/6/7/8/9/10"),
    ("fusebank12", 65.0, 35.0, "L+/M/1/2/3/4/5/6/7/8/9/10/11/12"),
    ("isolator3", 13.25, 10.0, "1/2/3/4/5/6"),
    ("mcb3", 12.75, 15.0, "1/2/3/4/5/6"),
    ("mpcb3", 13.5, 15.0, "1/2/3/4/5/6"),
    ("overload3", 14.0, 10.0, "1/2/3/4/5/6"),
    ("ecp2", 32.5, 30.0, "L+/M/1/2"),
    ("ecp4", 52.5, 30.0, "L+/M/1/2/3/4"),
    ("ecp8", 92.5, 30.0, "L+/M/1/2/3/4/5/6/7/8"),
    ("ecpfeed", 14.0, 30.0, "L+/M"),
    ("ecpchannel", 15.0, 26.0, "1"),
    ("ecpreset", 5.0, 7.5, "RST"),
    ("prox3", 20.0, 10.0, "1/3/4"),
    ("floatno", 4.75, 10.0, "13/14"),
    ("floatnc", 5.75, 10.0, "11/12"),
    ("rollerno", 4.6, 10.0, "13/14"),
    ("rollernc", 5.6, 10.0, "11/12"),
    ("interlocknc", 8.5, 10.0, "11/12"),
    ("interlockno", 6.5, 10.0, "13/14"),
    ("valve", 8.5, 10.0, "A1/A2"),
    ("valve2", 16.0, 10.0, "A1/A2/B1/B2"),
    ("tc", 10.5, 7.75, "+/-"),
    ("pressureno", 6.5, 10.0, "13/14"),
    ("pressurenc", 8.5, 10.0, "11/12"),
    ("flowno", 6.5, 10.0, "13/14"),
    ("flownc", 8.5, 10.0, "11/12"),
    ("photo3", 20.0, 10.0, "1/3/4"),
    ("pressuretx", 20.0, 10.0, "+/-"),
    ("flowtx", 20.0, 10.0, "+/-"),
    ("leveltx", 20.0, 10.0, "+/-"),
    ("gastx", 20.0, 10.0, "+/-/S"),
    ("rtd3", 10.332, 9.2, "1/2/3"),
    ("heater", 2.5, 10.0, "1/2"),
    ("socket2", 12.0, 7.5, "1/2"),
    ("socket3", 17.0, 7.5, "1/2/3"),
    ("socket4", 22.0, 7.5, "1/2/3/4"),
    ("socket6", 32.0, 7.5, "1/2/3/4/5/6"),
    ("socket8", 42.0, 7.5, "1/2/3/4/5/6/7/8"),
    ("socket12", 62.0, 7.5, "1/2/3/4/5/6/7/8/9/10/11/12"),
    ("plug2", 12.0, 7.5, "1/2"),
    ("plug3", 17.0, 7.5, "1/2/3"),
    ("plug4", 22.0, 7.5, "1/2/3/4"),
    ("plug6", 32.0, 7.5, "1/2/3/4/5/6"),
    ("plug8", 42.0, 7.5, "1/2/3/4/5/6/7/8"),
    ("plug12", 62.0, 7.5, "1/2/3/4/5/6/7/8/9/10/11/12"),
    ("dsub9s", 47.0, 7.5, "1/2/3/4/5/6/7/8/9"),
    ("dsub15s", 77.0, 7.5, "1/2/3/4/5/6/7/8/9/10/11/12/13/14/15"),
    ("dsub25s", 127.0, 7.5, "1/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16/17/18/19/20/21/22/23/24/25"),
    ("dsub9p", 47.0, 7.5, "1/2/3/4/5/6/7/8/9"),
    ("dsub15p", 77.0, 7.5, "1/2/3/4/5/6/7/8/9/10/11/12/13/14/15"),
    ("dsub25p", 127.0, 7.5, "1/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16/17/18/19/20/21/22/23/24/25"),
    ("m12s4", 27.0, 7.5, "1/2/3/4"),
    ("m12s5", 32.0, 7.5, "1/2/3/4/5"),
    ("m12s8", 47.0, 7.5, "1/2/3/4/5/6/7/8"),
    ("m12p4", 27.0, 7.5, "1/2/3/4"),
    ("m12p5", 32.0, 7.5, "1/2/3/4/5"),
    ("m12p8", 47.0, 7.5, "1/2/3/4/5/6/7/8"),
    ("rj45", 50.0, 10.0, "1/2/3/4/5/6/7/8/SH"),
    ("usba", 30.0, 10.0, "1/2/3/4/SH"),
    ("usbb", 30.0, 10.0, "1/2/3/4/SH"),
    // Cells at the pack's pitch, bodies as power ends.
    ("plccpu", 40.0, 10.0, "L+/M"),
    ("plcps", 60.0, 50.0, "L/N/PE/L+/M"),
    ("plcdi", 40.0, 10.0, "L+/M"),
    ("plcdq", 40.0, 10.0, "L+/M"),
    ("plcai", 40.0, 10.0, "L+/M"),
    ("plcao", 40.0, 10.0, "L+/M"),
    ("plcrtd", 40.0, 10.0, "L+/M"),
    ("plciol", 40.0, 10.0, "L+/M"),
    // PLC modules.
    ("plcim", 40.0, 10.0, "L+/M"),
    ("plcpm", 40.0, 10.0, "L+/M"),
    ("plccm", 40.0, 10.0, "P1/P2"),
    ("chdi", 20.0, 19.0, ".in"),
    ("chdq", 20.0, 19.0, ".out"),
    ("chai", 80.0, 20.5, ".U+/.U-/.Uv/.I+"),
    ("chao", 40.0, 20.5, ".+/.-"),
    ("chrtd", 80.0, 19.0, ".I+/.S+/.S-/.I-"),
    ("chtc", 40.0, 19.0, ".+/.-"),
    ("chiol", 80.0, 19.0, ".C/.RES/.US/.M"),
    ("chterm", 20.0, 1.5, "1"),
    // The definition keys are the side keys.
    ("pinpair", 3.0, 10.0, ".s/.p"),
    ("pins", 3.0, 5.0, ".s"),
    ("pinp", 1.0, 6.0, ".p"),
    // Cable marks: drawn on two cores 5 apart, no connection points.
    ("twist", 5.0, 12.0, ""),
    ("screen", 8.0, 2.0, ""),
    // What controls a machine.
    ("estop1", 12.1, 10.0, "11/12"),
    ("estop2", 22.1, 10.0, "11/12/21/22"),
    ("estop3", 30.1, 10.0, "11/12/21/22/33/34"),
    ("sel3", 20.44, 10.6, "13/14/23/24"),
    ("safetyrelay", 125.0, 20.0, "A1/A2/S11/S21/S12/S22/S34/Y32/13/14/23/24/33/34/41/42"),
    ("safetyhead", 65.0, 20.0, "A1/A2/S11/S21/S12/S22/S34/Y32"),
    ("drive3", 25.0, 30.0, "L1/L2/L3/PE/U/V/W/PE2"),
    ("drive1", 25.0, 30.0, "L/N/PE/U/V/W/PE2"),
    ("drivectl", 62.5, 20.0, "24V/EN/DIR/STO1/STO2/AI+/AI-/0V/13/14"),
    ("earth", 5.0, 4.3, "PE"),
    ("earthpe", 5.2, 7.3, "PE"),
    ("earthbar5", 29.8, 3.6, "1/2/3/4/5"),
    ("earthbar10", 54.8, 3.6, "1/2/3/4/5/6/7/8/9/10"),
    ("earthbar20", 104.8, 3.6, "1/2/3/4/5/6/7/8/9/10/11/12/13/14/15/16/17/18/19/20"),
    ("blackbox", 25.0, 20.0, "1/2/3/4/5/6/7/8"),
    ("psuok1", 35.0, 30.0, "L/N/PE/+1/+2/-1/-2/13/14"),
    ("psuok3", 35.0, 30.0, "L1/L2/L3/PE/+1/+2/-1/-2/13/14"),
    ("psu3", 20.0, 15.0, "L1/L2/L3/PE/+/-"),
    // Timers: as wide as the plain coil and contacts, and the mark of a delay.
    ("coil_on_delay", 5.0, 10.0, "A1/A2"),
    ("coil_off_delay", 5.0, 10.0, "A1/A2"),
    ("no_on_delay", 3.0, 10.0, "17/18"),
    ("nc_on_delay", 5.0, 10.0, "15/16"),
    ("no_off_delay", 3.0, 10.0, "17/18"),
    ("nc_off_delay", 5.0, 10.0, "15/16"),
    ("co_on_delay", 5.0, 10.0, "15/16/18"),
    ("co_off_delay", 5.0, 10.0, "15/16/18"),
    ("coil_pulse", 5.0, 10.0, "A1/A2"),
    ("coil_latching", 5.0, 10.0, "A1/A2"),
    ("coil_ac", 5.0, 10.0, "A1/A2"),
    ("estop", 22.1, 10.0, "11/12/21/22"),
    ("latchno", 8.0, 10.0, "13/14"),
    ("latchnc", 10.0, 10.0, "11/12"),
    ("latchnonc", 20.0, 10.0, "13/14/21/22"),
    ("selnc", 8.0, 10.0, "11/12"),
    ("selnonc", 18.0, 10.0, "13/14/21/22"),
    ("keyno", 9.05, 10.0, "13/14"),
    ("keynonc", 21.05, 10.0, "13/14/21/22"),
    ("sel3back", 18.24, 10.6, "13/14/23/24"),
    ("sel3back2", 18.24, 10.6, "13/14/23/24"),
    ("power", 12.0, 10.0, "L1/T1/L2/T2/L3/T3"),
    ("otripnc", 10.2, 10.0, "95/96"),
    ("otripno", 8.2, 10.0, "97/98"),
    ("mcb1n", 7.0, 15.0, "1/2/N1/N2"),
    ("mccb", 28.2, 20.0, "1/2/3/4/5/6"),
    ("isolator", 18.25, 10.0, "1/2/3/4/5/6"),
    ("isolatorfuse", 18.5, 20.0, "1/2/3/4/5/6"),
    ("rcd", 11.5, 20.0, "N1/N2/1/2"),
    ("ups", 35.0, 30.0, "+/-/B+/B-/OUT+/OUT-/13/14"),
    ("battery", 4.0, 10.0, "+/-"),
    ("dcdc", 15.0, 25.0, "+IN/-IN/+/-"),
    ("trafoct", 10.0, 20.0, "1U1/1U2/2U1/0/2U2"),
    ("trafo3", 14.0, 30.0, "1U/1V/1W/2U/2V/2W"),
    ("trafotap", 10.0, 20.0, "0/230/400/0V/24V"),
    ("filter1", 25.0, 30.0, "L/N/PE/L'/N'"),
    ("filter3", 25.0, 30.0, "L1/L2/L3/PE/L1'/L2'/L3'"),
    ("outlet", 14.0, 10.0, "L/N/PE"),
    ("motor6", 16.0, 20.0, "U1/V1/W1/PE/W2/U2/V2"),
    ("fan1", 16.0, 16.0, "L/N/PE"),
    ("fan3", 16.0, 16.0, "U/V/W/PE"),
    ("horn", 6.0, 10.0, "X1/X2"),
    ("buzzer", 2.6, 10.0, "X1/X2"),
    ("beacon", 8.8, 10.0, "X1/X2"),
    ("prox2", 20.0, 10.0, "1/4"),
    ("photo4", 20.0, 10.0, "1/3/2/4"),
    ("lightemitter", 10.0, 10.0, "1/3"),
    ("lightreceiver", 15.0, 10.0, "1/3/4"),
    ("rtd2", 10.332, 9.2, "1/2"),
    ("rtd4", 15.4, 9.2, "1/2/3/4"),
    ("temptx", 20.0, 10.0, "+/-"),
    ("tempno", 6.5, 10.0, "13/14"),
    ("tempnc", 8.5, 10.0, "11/12"),
    ("resistor", 2.0, 10.0, "1/2"),
    ("diode", 2.8, 10.0, "A/K"),
    ("varistor", 5.2, 10.0, "1/2"),
    ("ptc", 5.1, 10.0, "T1/T2"),
    ("rj45one", 10.0, 15.0, "1"),
    ("usbaone", 12.0, 12.5, "1"),
    ("usbbone", 8.0, 14.0, "1"),
    ("screenstart", 9.0, 13.3, ""),
    ("screenmiddle", 9.0, 15.75, ""),
    ("screenend", 9.0, 13.3, ""),
    ("screenearth", 13.8, 14.8, ""),
    ("earthbar", 54.8, 3.6, "1/2/3/4/5/6/7/8/9/10"),
    ("netswitch", 55.0, 25.0, "+/-/PE/P1/P2/P3/P4/P5"),
    ("slsupply", 3.05, 17.4, "SL-P"),
    ("slbusbar", 30.0, 10.0, "SL-IN/SL-OUT1/SL-OUT2/SL-OUT3"),
    ("sltrafo", 6.0, 20.0, "SL-IN/SL-OUT"),
    ("slgenerator", 9.0, 14.5, "SL-P"),
    ("slchangeover", 11.6, 20.0, "SL-IN1/SL-IN2/SL-OUT"),
    ("slsurge", 4.0, 16.6, "SL-P"),
    ("slisolator", 3.2, 20.0, "SL-IN/SL-OUT"),
    ("slisolatorfuse", 3.4, 20.0, "SL-IN/SL-OUT"),
    ("slfuse", 2.4, 20.0, "SL-IN/SL-OUT"),
    ("slmcb", 3.1, 20.0, "SL-IN/SL-OUT"),
    ("slmccb", 6.3, 20.0, "SL-IN/SL-OUT"),
    ("slrcd", 9.2696, 20.0, "SL-IN/SL-OUT"),
    ("slrcbo", 9.2696, 20.0, "SL-IN/SL-OUT"),
    ("slmpcb", 4.7896, 20.0, "SL-IN/SL-OUT"),
    ("slcontactor", 3.191, 20.0, "SL-IN/SL-OUT"),
    ("sloverload", 3.2, 20.0, "SL-IN/SL-OUT"),
    ("slstarter", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("slreversing", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("slstardelta", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("slsoftstarter", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("sldrive", 10.8528, 20.0, "SL-IN/SL-OUT"),
    ("slmotor", 10.0, 15.0, "SL-P"),
    ("slheater", 3.2, 14.0, "SL-P"),
    ("sloutlet", 6.8, 10.0, "SL-P"),
    ("slpsu", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("slups", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("slload", 2.4, 14.0, "SL-P"),
    ("slct", 6.8, 20.0, "SL-IN/SL-OUT/SL-S"),
    ("slmeter", 6.0, 13.0, "SL-P"),
    ("sldevice", 10.0, 20.0, "SL-IN/SL-OUT"),
    ("coil_set", 5.0, 10.0, "A1/A2"),
    ("coil_reset", 5.0, 10.0, "B1/B2"),
    ("capacitor", 4.0, 10.0, "1/2"),
    ("capacitorpol", 4.0, 10.0, "+/-"),
    ("potentiometer", 6.0, 10.0, "1/3/2"),
    ("inductor", 0.6, 10.0, "1/2"),
    ("bridge", 10.0, 10.0, "AC1/AC2/+/-"),
    ("rc", 5.0, 10.0, "1/2"),
    ("surge", 3.6, 10.0, "L/PE"),
    ("led", 4.7, 10.0, "A/K"),
    ("ammeter", 6.0, 10.0, "1/2"),
    ("voltmeter", 6.0, 10.0, "1/2"),
    ("hourmeter", 6.0, 10.0, "1/2"),
    ("ct", 6.8, 10.0, "P1/P2/S1/S2"),
    ("earthfe", 5.2, 5.7, "FE"),
    ("frame", 5.8, 4.6, "1"),
    ("usbcone", 12.0, 12.5, "1"),
    ("usbc", 131.0, 11.0, "A1/A2/A3/A4/A5/A6/A7/A8/A9/A10/A11/A12/B1/B2/B3/B4/B5/B6/B7/B8/B9/B10/B11/B12/SH"),
];

#[test]
fn new_symbols_have_the_designed_box_and_labels() {
    let mut wrong = Vec::new();
    for (key, w, h, _) in NEW {
        let (sw, sh) = by_key(key).unwrap().iso_size();
        if (sw - w).abs() > 1e-6 || (sh - h).abs() > 1e-6 {
            wrong.push(format!("{key}: box {sw}×{sh}, want {w}×{h}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
    for (key, _, _, labels) in NEW {
        let s = by_key(key).unwrap();
        assert_eq!(s.iso_labels().join("/"), *labels, "{key}");
    }
    assert_eq!(STARTERS.iter().filter(|s| !matches!((s.id.0 - DEF_BASE) >> 8, 0 | 5)).count(), NEW.len());
}

/// The 21 basic starters keep their content hashes
/// (a changed hash would make every project's embedded copy a different symbol).
#[test]
fn the_basic_starters_keep_their_content_hashes() {
    let want: &[(&str, &str)] = &[
        ("coil", "681a2b9380f45a3408dc673889647a02574ea3e0fa9e1325bcabbfcffa074abe"),
        ("no", "c9f116f1840b6a226401284b3b1cc5861751eb6ef7b695388c5d20eb7a5cab14"),
        ("nc", "c489f5378abab93c3d380009936e7e226ee9d8dbe0fda88af5e2a94773bb84b6"),
        ("power3", "470942847bc5177090e8f0bb743b3d9d2e5c0470efc9b1916fd5e13a80d34b33"),
        ("mcb1", "6b334244026f0cbe2b42ee454830ae703d745c746331c8ee7dce6ee17f11c0a4"),
        ("mcb2", "4bfaa1c278f8afc4a86308ee319ea89e179c374fd1825fbcd9f2ed9e4c8f61d6"),
        ("fuse", "707278eac282814d1890f6eaaeb39066f1a632398168343c25ab19960b8802eb"),
        ("psu", "0f11586dd297a1f8d24c5ef8fb52bdb614cdccd9bbdd120e602400eaf898d979"),
        ("pbno", "a19fb480afcf21e95437f39d5db1b4483802ef46188d56c92e4009868ceeb28b"),
        ("pbnc", "3f2612439e6bcb99dce1d6e3eb1eb2143f8bada897ed8b8411ef38f1f682a4da"),
        ("sel", "3a7f9c6348e0d01c569a8eb2c3e7250de17ecaf0a48569e8fbb0bc0e03895145"),
        ("lamp", "6ab791bbb9f284108c4a51f34e3ddeebe679afd29509e121d57fa2208a14da31"),
        ("motor3", "9a25ffbd2709895e1eba9b1537b0232225c5d99cfc929ada96897cd1643dd16b"),
        ("motor1", "cfeefe7bc01ceb5b5ae55be14a27140453b335f697af1e580bdeca0913ca5dd2"),
        ("motordc", "f15fbbf6ff109370bd0359d6adca370e05f0ce028814e93c53fe52f01a2cdb89"),
        ("trafo", "bc6f0ef26c18ee2e22946a38f98a9993905fc063665dd2dd5523c34a92cb5617"),
        ("terminal_block", "6221936a737f2eb2e90eef4970c939b7a389fe1d81f969fc0353c57178067d8e"),
        ("terminal_block_pe", "e7f61dddc0138b367ab1f4b614403994c9cb5e770a8cf21e2d364d181c27ac05"),
        ("di", "182d8b933e07e2e673e1e537cd76e15b601cfc6154f2d2a2d1510363b4590539"),
        ("do", "91a035785d36de6713a2f83ed3ea3b8b74451df61c5bd56d53d3a31d92cd08fb"),
        ("continuation", "12effdd99dc4889b8f1d65a14743fd75e6ca80a5269e586297df9c647c723be5"),
        ("continuation_filled", "9ed210d4b6b489989b28b09a9276b0109f1645c4e6c3d273c719be288a15ffa4"),
        ("continuation_hexagon", "483ee3d97420ea170be75d8ca50c5c1414b4342158f7fce34a2e604f347303e4"),
    ];
    // The hashes pinned here are the basic starters'.
    let basic: Vec<_> = STARTERS.iter().filter(|s| (s.id.0 - DEF_BASE) >> 8 == 0).collect();
    assert_eq!(basic.len(), want.len());
    let changed: Vec<String> = want
        .iter()
        .filter_map(|(key, hash)| {
            let got = by_key(key).unwrap().iso_definition().unwrap().origin.clone().unwrap().content_hash.hex();
            (got != *hash).then(|| format!("(\"{key}\", \"{got}\"),"))
        })
        .collect();
    assert!(changed.is_empty(), "content hashes changed:\n{}", changed.join("\n"));
}

/// Definition IDs are unique within each block (and overall: `every_starter_is_valid…`).
#[test]
fn ids_are_unique_within_their_blocks() {
    let mut by_block: BTreeMap<u128, BTreeSet<u128>> = BTreeMap::new();
    for s in STARTERS.iter() {
        let n = s.id.0 - DEF_BASE;
        assert!(by_block.entry(n & !0xff).or_default().insert(n & 0xff), "{} repeats an ID in its block", s.key);
    }
}

#[test]
fn changeover_labels_follow_the_sequence_digit() {
    let set = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(changeover_labels(&set(&["A1", "A2"]), "-K01").unwrap(), ["11", "12", "14"]);
    assert_eq!(changeover_labels(&set(&["A1", "11", "12", "14", "23", "24"]), "-K01").unwrap(), ["31", "32", "34"]);
    assert_eq!(changeover_labels(&set(&["91", "92"]), "-K01").unwrap_err().to_string(), "-K01 already has 9 contacts.");
    // Interplay with the NO/NC digits, both ways: a change-over after NO and NC takes the
    // next digit, and its `s1`/`s2`/`s4` count as that digit for later contacts.
    assert_eq!(changeover_labels(&set(&["13", "14", "21", "22"]), "-K01").unwrap(), ["31", "32", "34"]);
    assert_eq!(changeover_labels(&set(&["11", "12", "14", "23", "24"]), "-K01").unwrap(), ["31", "32", "34"]);
    // A fuse bank's outputs are skipped for the digit, and their labels are never reused.
    let bank12 = set(&["L+", "M", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"]);
    let outs = set(&["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12"]);
    assert_eq!(sequence_labels(&bank12, &outs, &['3', '4'], "-F01").unwrap(), ["13", "14"]);
    assert_eq!(sequence_labels(&bank12, &outs, &['1', '2'], "-F01").unwrap(), ["21", "22"]);
    assert_eq!(sequence_labels(&bank12, &outs, &['1', '2', '4'], "-F01").unwrap(), ["21", "22", "24"]);
    // Without the skip, outputs 11 and 12 would count as contact 1.
    assert_eq!(sequence_labels(&bank12, &BTreeSet::new(), &['3', '4'], "-F01").unwrap(), ["23", "24"]);
    // Labels that are not sequence labels do not count.
    assert_eq!(changeover_labels(&set(&["15", "x1", "1"]), "-K01").unwrap(), ["11", "12", "14"]);
}

#[test]
fn quiet_points_table() {
    let quiet = |key: &str| by_key(key).map(|s| s.iso_labels().into_iter().filter(|l| is_quiet(s, l)).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(quiet("fusebank4"), ["M", "1", "2", "3", "4"]);
    assert_eq!(quiet("ecp2"), ["M", "1", "2"]);
    assert_eq!(quiet("rj45").len(), 9);
    assert!(quiet("co").is_empty());
    assert!(quiet("coil").is_empty());
}

#[test]
fn every_tagged_starter_has_anchors() {
    let of_iso = |s: &Starter| anchors(s, s.iso_definition().unwrap());
    for s in STARTERS.iter() {
        let a = of_iso(s);
        if matches!(s.kind, Kind::Tagless | Kind::CableMark) {
            assert!(a.is_empty(), "{}", s.key);
            continue;
        }
        assert!(a.iter().any(|x| x.role == TextRole::Tag), "{}", s.key);
        assert!(a.iter().all(|x| x.at.is_finite()), "{}", s.key);
    }
    let coil = of_iso(by_key("coil").unwrap());
    assert_eq!(coil[0], Anchor { role: TextRole::Tag, at: Pt::new(-4.5, 0.0), h: HAlign::Right, v: VAlign::Middle, rotation: 0.0 });
    let bank = of_iso(by_key("fusebank4").unwrap());
    let fuse3 = bank.iter().find(|x| x.role == TextRole::RatingOf("3".into())).unwrap();
    assert_eq!((fuse3.at.x, fuse3.at.y, fuse3.rotation), (13.0, -8.0, 90.0));
    assert_eq!(bank.iter().filter(|x| matches!(x.role, TextRole::RatingOf(_))).count(), 4);
    // RCBO: rating under the tag, description under that.
    let rcbo = of_iso(by_key("rcbo2").unwrap());
    let rating = rcbo.iter().find(|x| x.role == TextRole::Rating).unwrap();
    let tag = rcbo.iter().find(|x| x.role == TextRole::Tag).unwrap();
    assert!(rating.at.y < tag.at.y && rating.at.x == tag.at.x);
}

#[test]
fn search_table() {
    let keys = |q: &str| search(&ecad_model::Document::default(), q).into_iter().map(|s| s.key.word()).collect::<Vec<_>>();
    assert_eq!(keys("-Q"), ["mcb1", "rcbo2", "mpcb3", "mcb1n", "mccb", "isolator", "isolatorfuse", "rcd"]);
    // A bare letter is also a substring of an alias (`dq`, `frequency converter`).
    assert_eq!(
        keys("q"),
        ["mcb1", "rcbo2", "mpcb3", "plcdq", "chdq", "drive3", "drive1", "drivectl", "mcb1n", "mccb", "isolator", "isolatorfuse", "rcd"]
    );
    assert_eq!(
        keys("plc"),
        [
            "di",
            "do",
            "plccpu",
            "plcps",
            "plcdi",
            "plcdq",
            "plcai",
            "plcao",
            "plcrtd",
            "plciol",
            "plcim",
            "plcpm",
            "plccm",
            "chdi",
            "chdq",
            "chai",
            "chao",
            "chrtd",
            "chtc",
            "chiol",
            "chterm",
            "blackbox",
            "netswitch"
        ]
    );
    assert_eq!(
        keys("contact"),
        [
            "coil",
            "no",
            "nc",
            "pbno",
            "pbnc",
            "sel",
            "co",
            "swco",
            "ssrin",
            "ssrout",
            "estop3",
            "sel3",
            "safetyhead",
            "psuok1",
            "psuok3",
            "no_on_delay",
            "nc_on_delay",
            "no_off_delay",
            "nc_off_delay",
            "co_on_delay",
            "co_off_delay",
            "coil_ac",
            "estop",
            "latchno",
            "latchnc",
            "latchnonc",
            "selnc",
            "selnonc",
            "keyno",
            "keynonc",
            "sel3back",
            "sel3back2",
            "power",
            "otripnc",
            "otripno"
        ]
    );
    assert_eq!(
        keys("fuse"),
        [
            "fuse",
            "fuse_terminal_block",
            "fusebank4",
            "fusebank6",
            "fusebank8",
            "fusebank10",
            "fusebank12",
            "ecp2",
            "ecp4",
            "ecp8",
            "ecpfeed",
            "ecpchannel",
            "ecpreset",
            "terminal_block_fuse",
            "isolatorfuse"
        ]
    );
    assert_eq!(
        keys("protection"),
        [
            "mcb1",
            "fuse",
            "rcbo2",
            "fuse_terminal_block",
            "fusebank4",
            "fusebank6",
            "fusebank8",
            "fusebank10",
            "fusebank12",
            "mpcb3",
            "overload3",
            "ecp2",
            "ecp4",
            "ecp8",
            "ecpfeed",
            "ecpchannel",
            "ecpreset",
            "mcb1n",
            "mccb",
            "isolator",
            "isolatorfuse",
            "rcd",
            "diode",
            "varistor",
            "bridge",
            "rc",
            "surge"
        ]
    );
    assert!(keys("xyz").is_empty());
    assert!(keys("basic").is_empty());
    assert_eq!(keys("").len(), STARTERS.iter().filter(|s| s.is_offered()).count());
    assert!(keys(&"z".repeat(10_000)).is_empty());
}

/// Where the poles of `s` stand across, left to right: a column with a point at the line side and one at the load side,
/// or each phase lead of a motor. Empty for a symbol that is no switching or protective device and no motor.
fn pole_columns(s: &Starter) -> Vec<f64> {
    use ecad_model::DeviceGroup as G;
    let d = s.iso_definition().unwrap();
    let motor = s.key.device_group() == G::Motor;
    // The contacts of an emergency stop or a safety relay stand as far apart as the circuits they are in, not as the phases of a motor.
    // Nor do the poles of an MCCB: each has its trip unit under it, which takes 10 mm.
    let in_a_power_circuit = ["power", "mcb1n", "isolator", "isolatorfuse", "rcd", "motor6"].contains(&s.key.word());
    let is_control = (s.id.0 - DEF_BASE) >> 8 == 6 && !in_a_power_circuit;
    if is_control || (!motor && !matches!(s.key.device_group(), G::Protection | G::Switching)) {
        return Vec::new();
    }
    let at: Vec<(Pt, bool)> = d.connection_points.iter().map(|c| (c.at, c.label.as_ref().is_some_and(|l| l.as_str() == "PE"))).collect();
    let pole = |p: &Pt| p.y > 0.0 && (motor || at.iter().any(|(q, _)| q.x == p.x && q.y < 0.0));
    let mut xs: Vec<f64> = at.iter().filter(|(p, pe)| !pe && pole(p)).map(|(p, _)| p.x).collect();
    xs.sort_by(f64::total_cmp);
    xs
}

#[test]
fn the_poles_of_every_symbol_line_up() {
    let mut seen = BTreeMap::new();
    for s in STARTERS.iter() {
        let xs = pole_columns(s);
        // The same columns for every symbol with as many poles, so that a breaker, a contactor, an overload relay and a
        // motor placed at one x are joined by straight wires.
        let want: &[f64] = match xs.len() {
            0 | 1 => continue,
            2 => &[0.0, 5.0],
            3 => &[-5.0, 0.0, 5.0],
            _ => &[-5.0, 0.0, 5.0, 10.0],
        };
        assert_eq!(xs, want, "{}", s.key);
        for c in &s.iso_definition().unwrap().connection_points {
            assert_eq!((c.at.x % SYMBOL_GRID_MM, c.at.y % SYMBOL_GRID_MM), (0.0, 0.0), "{} is off the grid", s.key);
        }
        seen.entry(xs.len()).or_insert_with(Vec::new).push(s.key.word());
    }
    assert_eq!(seen[&2], ["mcb2", "motor1", "motordc", "power2", "rcbo2", "rcd2", "mcb1n", "rcd"]);
    assert_eq!(seen[&3], ["power3", "motor3", "isolator3", "mcb3", "mpcb3", "overload3", "power", "isolator", "isolatorfuse", "motor6"]);
    assert_eq!(seen[&4], ["power4", "rcd4"]);
}

/// A built-in symbol is found by the names people have for it, and by words in another order than anybody wrote them. What
/// is found as it was typed is not mixed with what only has the words.
#[test]
fn a_built_in_symbol_is_found_by_its_everyday_names_and_word_by_word() {
    let found = |q: &str| search(&ecad_model::Document::default(), q).iter().map(|s| s.key.word()).collect::<Vec<_>>();
    for (q, key) in [
        ("changeover contact", "co"),
        ("normally open contact", "no"),
        ("contact normally closed", "nc"),
        ("start button", "pbno"),
        ("pushbutton", "pbnc"),
        ("solid-state relay", "ssrin"),
        ("miniature circuit breaker", "mcb1"),
        ("earth leakage", "rcd"),
        ("limit switch", "rollerno"),
        ("safety switch", "interlocknc"),
        ("terminal block", "terminal_block"),
        ("db9", "dsub9s"),
        ("off-page connector", "continuation"),
        ("analog input card", "plcai"),
        ("e-stop", "estop"),
        ("dual channel safety relay", "safetyrelay"),
        ("vfd", "drive3"),
        ("ground bar", "earthbar"),
        ("hand-off-auto", "sel3"),
    ] {
        assert!(found(q).contains(&key), "{q:?} finds {key}: {:?}", found(q));
    }
    assert!(!found("rtd input").contains(&"chtc") && !found("thermocouple input").contains(&"chrtd"), "each measures its own");
    assert_eq!(found("mcb1")[0], "mcb1", "a key comes first");
    assert!(found("contact zzz").is_empty() && found(",").iter().all(|k| *k != "coil"), "each word must be there");
}

/// A project's symbol is found by what it says of itself, as a built-in one is, and is in the group it says or came from.
#[test]
fn a_projects_symbol_is_found_and_grouped_by_what_it_says_of_itself() {
    use ecad_model::{Definition, SymbolDefault, SymbolDefaults};
    let mut defaults = SymbolDefaults::default();
    for (which, value) in [(SymbolDefault::Key, "lvl1"), (SymbolDefault::Prefix, "B"), (SymbolDefault::Aliases, "tank, probe")] {
        defaults.set(which, value).unwrap();
    }
    let lamp = by_key("lamp").unwrap().iso_definition().unwrap();
    let mut d = Definition { defaults, derived_from: lamp.origin.clone(), origin: None, ..lamp.clone() };
    d.name = "Level switch".parse().unwrap();
    for (q, found) in [
        ("LEVEL", true),
        ("lvl", true),
        ("probe", true),
        ("-b", true),
        ("", true),
        ("signals", true),
        ("fuse", false),
        ("-k", false),
        ("probe tank", true),
        ("switch signals", true),
        ("tank fuse", false),
    ] {
        assert_eq!(search_finds(&d, q), found, "{q:?}");
    }
    assert_eq!(family_of(&d), SymbolFamily::Signals, "as the lamp it was drawn from");
    for family in SymbolFamily::ALL {
        d.defaults.family = Some(*family);
        assert_eq!(family_of(&d), *family, "its own kind, not the lamp's");
    }
    (d.defaults.family, d.derived_from) = (None, None);
    assert_eq!(family_of(&d), SymbolFamily::Other, "nothing says its kind");
}
