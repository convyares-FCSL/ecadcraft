//! Tables: columns, units and cells.

use ecad_library::With;
use ecad_library::contents::Part;
use ecad_model::objects::devices::{DeviceGroup, Protection};
use ecad_model::{DeviceType, Word};

use crate::common::{checked, empty, found, lines};

/// The parts of one file, and what was found.
fn parts(text: &str) -> (Vec<Part>, Vec<String>) {
    let read = checked(&[&empty().with("parts/a.csv", text)], &With::default()).remove(0);
    let said = lines(&read);
    (read.contents.parts.into_iter().map(|p| p.is).collect(), said)
}

#[test]
fn a_column_without_a_unit_it_can_have_is_not_read_and_the_row_is() {
    for (head, want) in [
        ("rated_current", "rated_current has no unit. Write rated_current (A)."),
        ("width", "width has no unit. Write width (mm)."),
        ("width (A)", "`A` is not a unit of width. Write one of mm, cm, m, in, ft."),
        ("width (cubit)", "`cubit` is not a unit of width. Write one of mm, cm, m, in, ft."),
        ("poles (A)", "poles takes no unit. Write poles."),
    ] {
        let (read, said) = parts(&format!("manufacturer_part_no,device_type,{head}\nEX-1,protection.mcb,1\n"));
        assert_eq!(said, [format!("left out: parts/a.csv, column 3: {want}")]);
        assert_eq!((read.len(), read[0].width), (1, None));
        assert_eq!(read[0].device_type.as_ref().unwrap().rating(), None);
    }
    let (_, said) = parts("Manufacturer Part No,manufacturer_part_no,colour of the box,description.latin\nEX-1,EX-1,red,\n");
    assert_eq!(
        said,
        [
            "note: parts/a.csv, column 1: `Manufacturer Part No` is not a column that is known, and is not read. Write manufacturer_part_no.",
            "note: parts/a.csv, column 3: `colour of the box` is not a column that is known, and is not read. Correct it, or leave it for people.",
            "left out: parts/a.csv, column 4: `latin` is not a language. Write one of english, german, french.",
        ]
    );
}

#[test]
fn a_figure_is_changed_to_the_programs_own_unit() {
    let width = |head: &str, cell: &str| parts(&format!("manufacturer_part_no,width ({head})\nEX-1,\"{cell}\"\n")).0[0].width.map(|w| w.0);
    assert_eq!(width("mm", "17.5"), Some(17.5));
    assert_eq!(width("in", "1.75"), Some(44.45));
    assert_eq!(width("mm", "2 in"), Some(50.8), "the unit of the cell counts");
    assert_eq!(width("mm", "6 A"), None);
    assert_eq!(width("mm", "1,234"), None);
    assert_eq!(width("mm", "0"), None);
    let rating = |ty: &str, head: &str, cell: &str| {
        let (read, said) = parts(&format!("manufacturer_part_no,device_type,{head}\nEX-1,{ty},\"{cell}\"\n"));
        read[0].device_type.as_ref().and_then(DeviceType::rating).ok_or(said)
    };
    assert_eq!(rating("motor", "rated_power (kW)", "7.5"), Ok("7.5 kW".into()));
    assert_eq!(rating("motor", "rated_power (hp)", "10"), Ok("7.457 kW".into()));
    assert_eq!(rating("motor", "rated_frequency (Hz)", "50/60"), Ok("50/60 Hz".into()));
    assert_eq!(rating("protection.rcd", "residual (A)", "0.03"), Ok("30 mA".into()));
    assert_eq!(rating("protection.motor_breaker", "current_range (A)", "2.5-4"), Ok("2.5–4 A".into()));
    assert_eq!(rating("power_supply.transformer", "rated_power (kVA)", "0.25"), Ok("250 VA".into()));
    assert_eq!(rating("power_supply.psu", "voltages", "230 V AC / 24 V DC"), Ok("230 V AC / 24 V DC".into()));
    assert_eq!(rating("indicator", "rated_current (mA)", "20"), Ok("20 mA".into()));
    let at = "left out: parts/a.csv, row 2, column 3:";
    for (ty, head, cell, want) in [
        ("load", "rated_voltage (V)", "24", "rated_voltage: `24` can't be read. Write a voltage with AC or DC, such as 24 V DC."),
        ("motor", "rated_power (VA)", "5", "rated_power: a device of the group motor has it in W."),
        ("protection.fuse", "curve", "B", "curve: a device of the group protection has none here. Leave it blank."),
        ("", "rated_current (A)", "5", "rated_current: the row has no device_type to say what it rates. Fill in device_type."),
        ("protection.mcb", "rated_current (A)", "90000", "rated_current: "),
        ("protection.mcb", "rated_current (A)", "1,234", "rated_current: `1,234` may be a thousand or a decimal."),
    ] {
        let said = rating(ty, head, cell).unwrap_err();
        assert!(said[0].starts_with(&format!("{at} {want}")), "{said:#?}");
    }
}

/// Every rating field a device type has can be a column, and every kind of device can be named.
#[test]
fn every_device_type_can_be_written() {
    for g in DeviceGroup::ALL {
        let (read, said) = parts(&format!("manufacturer_part_no,device_type\nEX-1,{}\n", g.word()));
        assert_eq!(read[0].device_type.as_ref().map(DeviceType::group), Some(*g), "{said:?}");
    }
    let kinds = [
        ("protection", "fuse fuse_terminal_block mcb rcd rcbo fuse_bank motor_breaker overload electronic_protector"),
        ("power_supply", "psu transformer"),
        ("switching", "coil solid_state manual"),
        ("motor", "three_phase dc"),
        ("sensor", "proximity"),
        ("indicator", "steady"),
    ];
    for (group, kinds) in kinds {
        for kind in kinds.split(' ') {
            let (read, said) = parts(&format!("manufacturer_part_no,device_type\nEX-1,{group}.{kind}\n"));
            assert_eq!(said, Vec::<String>::new(), "{group}.{kind}");
            assert_eq!(read[0].device_type.as_ref().map(|t| t.group().word()), Some(group));
        }
    }
    let (read, _) = parts("manufacturer_part_no,device_type\nEX-1,protection.rcbo\n");
    assert!(matches!(read[0].device_type, Some(DeviceType::Protection(Protection::Rcbo(_)))));
    let (_, said) = parts("manufacturer_part_no,device_type\nEX-1,protection.magic\n");
    assert!(said[0].contains("device_type: `protection.magic` can't be read"), "{said:?}");
    // The heads of the fields, as `docs/reference/fields.md` stores them.
    let known = "rated_current (A),rated_voltage (V),rated_power (W),rated_frequency (Hz),rated_speed (rpm),output_current (A),output_power (W),\
                 input_current (A),efficiency (%),impedance_voltage (%),residual (mA),breaking (kA),ac3_current (A),ac3_power (kW),\
                 thermal_current (A),insulation_voltage (V),operational_voltage (V),no_load_current (mA),power (W),supply (V),poles,curve,\
                 trip_class,class,size,residual_type,phases,ip_rating,colour,starting,duty,connection,power_factor,efficiency_class,\
                 ratio,vector_group";
    assert_eq!(parts(&format!("manufacturer_part_no,{known}\nEX-1\n")).1, Vec::<String>::new());
}

/// A rating the model gives a unit this table does not have would be read as a word.
#[test]
fn every_unit_of_a_rating_is_known() {
    for f in DeviceGroup::ALL.iter().flat_map(|g| g.rating_fields()).filter(|f| !f.ty.unit().is_empty()) {
        assert!(ecad_library::units::known(f.ty.unit()).is_some(), "{}: {}", f.word, f.ty.unit());
    }
}

#[test]
fn rows_and_cells_are_read_as_a_spreadsheet_writes_them() {
    let (read, said) = parts("\u{feff}manufacturer_part_no;description;width (mm)\r\nEX-1;\"a \"\"b\"\"; c\";17,5\r\n\r\nEX-2;d;1.5\r\n");
    assert_eq!(said, Vec::<String>::new());
    assert_eq!(read[0].line.description.as_ref().unwrap().as_str(), "a \"b\"; c");
    assert_eq!((read[0].width.unwrap().0, read[1].width.unwrap().0), (17.5, 1.5));
    let (read, said) = parts("manufacturer_part_no,width (mm)\n,1\nEX-2,17,5\nEX-3,1\nEX-4,\"2\n");
    assert_eq!(
        said,
        [
            "left out: parts/a.csv, row 2: there is no manufacturer_part_no. Fill it in.",
            "left out: parts/a.csv, row 3: it has 3 cells, and the head has 2. Put quotation marks around a cell with a comma in it.",
            "left out: parts/a.csv, row 5: a quotation mark is never closed, and nothing after it is read. Close it, or take it out.",
        ]
    );
    assert_eq!(read.len(), 1);
    assert_eq!(
        found(&empty().with("parts/a.csv", "\n")),
        ["left out: parts/a.csv: there is nothing in it. Write the names of its columns in the first row."]
    );
}
