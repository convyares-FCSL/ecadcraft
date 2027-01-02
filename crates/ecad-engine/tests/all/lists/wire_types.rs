//! A manufacturer's table of wire as the sizes of wire types (docs/user/wires.md, "Bring in a manufacturer's table").

use ecad_electrical::styles::wire::{CATALOGUE, size_lines};
use ecad_model::objects::styles::wire_sizes::SizeLine;
use serde_json::{Value, json};

use super::devices::{import, problem, state};
use crate::common::H;

fn lines(h: &mut H, name: &str) -> Vec<SizeLine> {
    let doc = h.doc();
    size_lines(&doc, &ecad_electrical::styles::find(&doc, &CATALOGUE, name).unwrap())
}

fn table(h: &mut H, text: &str, more: Value) -> Value {
    let mut p = json!({"kind": "wire_types"});
    p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    import(h, text, p).unwrap()
}

const TABLE: &str = "Cross-section mm²;Colour;Part number;Outer diameter mm;Weight kg/km;Copper weight (kg/km);Ampacity (A);Resistance Ω/km;Packing\n\
                     1;BK;T-1-BK;3;20;10;11;20;x\n\
                     1;GN/YE;T-1-GNYE;3;20;10;11;20;x\n\
                     2,5;BK, BU;;4;40;25;21;8;x\n\
                     Figures at 20 °C;;;;;;;;\n";

#[test]
fn a_table_is_the_sizes_of_the_type_it_is_brought_into() {
    let mut h = H::new(0x0109_0001);
    let before = h.doc();
    let seen = table(&mut h, TABLE, json!({"wire_type": "Trial wire", "dry_run": true}));
    assert_eq!(h.doc(), before, "a preview writes nothing");
    assert_eq!([2, 3, 4, 5].map(|r| state(&seen, r).to_string()), ["new", "changed", "new", "unread"], "{seen}");
    assert!(seen["message"].as_str().unwrap().contains("I (Packing)"), "{seen}");
    let head = h.head();
    let done = table(&mut h, TABLE, json!({"wire_type": "Trial wire", "based_on": seen["based_on"]}));
    assert_eq!((done["rows"] == seen["rows"], h.head()), (true, head + 1));
    let got = lines(&mut h, "Trial wire");
    let said: Vec<String> = got.iter().map(ToString::to_string).collect();
    assert_eq!(got.len(), 2, "one line a size: {said:?}");
    let one = &got[0];
    assert_eq!((one.amps.unwrap().0, one.resistance.unwrap().0), (11.0, 20.0));
    assert_eq!((one.outside_diameter.unwrap().0, one.weight.unwrap().0, one.copper.unwrap().0), (3.0, 20.0, 10.0));
    let sold: Vec<(String, Option<String>)> =
        one.colours.iter().map(|c| (c.colours.to_string(), c.manufacturer_part_no.as_ref().map(ToString::to_string))).collect();
    assert_eq!(sold, [("BK".into(), Some("T-1-BK".into())), ("GN/YE".into(), Some("T-1-GNYE".into()))]);
    assert_eq!(got[1].colours.len(), 2);

    // The same table again changes nothing, and writes nothing.
    let head = h.head();
    let again = table(&mut h, TABLE, json!({"wire_type": "trial wire"}));
    assert_eq!(([2, 3, 4].map(|r| state(&again, r).to_string()), h.head()), (["same", "same", "same"].map(str::to_string), head), "{again}");
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc(), before);
}

#[test]
fn the_rows_say_the_type_and_a_blank_or_a_wrong_cell_leaves_what_was() {
    let mut h = H::new(0x0109_0002);
    h.run("setstyle", json!({"catalogue": "wire", "new": true, "name": "Trial A"})).unwrap();
    h.run("wiresize", json!({"wire_type": "Trial A", "size": "1", "amps": 9, "weight": 15})).unwrap();
    let list = "Type,Size,Amps,Weight,Diameter\nTrial A,1,12,,3\nTrial B,18 AWG,7,,\nTrial A,1,13,,\nTrial A,1,,heavy,\n,1,5,,\nTrial C,thick,5,,\n";
    let done = table(&mut h, list, json!({}));
    assert_eq!([2, 3, 6, 7].map(|r| state(&done, r).to_string()), ["changed", "new", "unread", "unread"], "{done}");
    assert_eq!(problem(&done, 4), ("C".into(), "Row 2 gives another: the first stands.".into()));
    assert_eq!(problem(&done, 5).0, "D");
    let a = &lines(&mut h, "Trial A")[0];
    assert_eq!((a.amps.unwrap().0, a.weight.unwrap().0, a.outside_diameter.unwrap().0), (12.0, 15.0, 3.0));
    assert_eq!(lines(&mut h, "Trial B")[0].size.to_string(), "18 AWG");
    assert!(ecad_electrical::styles::find(&h.doc(), &CATALOGUE, "Trial C").is_err(), "a row that is not read makes no type");
    h.check();
}

#[test]
fn a_figure_is_read_in_the_unit_of_its_heading_and_one_not_known_is_said() {
    let mut h = H::new(0x0109_0003);
    let list = "AWG,OD (in),Weight (lb/1000 ft),Resistance (ohm/kft),Copper (stone)\n18,0.1,10,3.048,4\n1/0,,,,\n";
    let done = table(&mut h, list, json!({"wire_type": "Trial US"}));
    assert_eq!(problem(&done, 2), ("E".into(), "The unit stone is not known here: give kg/km.".into()));
    let got = lines(&mut h, "Trial US");
    assert_eq!(got.iter().map(|l| l.size.to_string()).collect::<Vec<_>>(), ["18 AWG", "1/0 AWG"]);
    let l = &got[0];
    assert_eq!((l.outside_diameter.unwrap().0, l.weight.unwrap().0, l.resistance.unwrap().0, l.copper), (2.54, 14.8816, 10.0, None));
}

#[test]
fn a_bare_size_is_read_in_the_us_unit_its_heading_names() {
    let mut h = H::new(0x0109_0004);
    for (name, list) in
        [("Trial kcmil", "Size (kcmil),Amps\n500,380\n250 MCM,255\n"), ("Trial both", "Size (AWG/kcmil),Amps\n250,255\n1/0,150\n500,380\n")]
    {
        table(&mut h, list, json!({"wire_type": name}));
        let got = lines(&mut h, name).iter().filter(|l| l.size.to_string() != "1/0 AWG").map(|l| l.size.to_string()).collect::<Vec<_>>();
        assert_eq!(got, ["250 kcmil", "500 kcmil"], "{name}");
    }
}
