//! The lists: a row that can't be what it says is named with its file, its row and its column.

use ecad_library::With;
use ecad_library::source::Opened;

use crate::common::{built_in, checked, empty, lines};

fn read(file: &str, text: &str) -> Opened {
    checked(&[&empty().with(file, text)], &With { built_in: built_in(), ..With::default() }).remove(0)
}

/// What is said of the row `row` under `head`.
fn said(file: &str, head: &str, row: &str) -> Vec<String> {
    lines(&read(file, &format!("{head}\n{row}\n")))
}

#[test]
fn a_wrong_connector_family_is_named() {
    let of = |row: &str| said("connector_families.csv", "key,name,pins,pin_names,picture,one_piece", row);
    assert_eq!(of("ex,Example,\"2,3\",\"L,N\",m12,"), Vec::<String>::new());
    let row = "left out: connector_families.csv, row 2";
    assert_eq!(of("ex,Example,,,,"), [format!("{row}: the connector family `ex` has no pins. Fill in pins, or one_piece.")]);
    assert_eq!(of("ex,Example,2,,,coil"), [format!("{row}: it is one piece, and has pins. Fill in one of the two.")]);
    assert_eq!(
        of("ex,Example,2,\"L,N,PE\",,"),
        [format!("{row}: pin_names has 3 names, and it has no such number of pins. Correct pin_names or pins.")]
    );
    assert_eq!(of("ex,Example,2,,round,"), [format!("{row}, column 5: picture: `round` can't be read. Write plain, m12 or dsub.")]);
    let gone = of("ex,Example,,,,standard:no_such");
    assert_eq!(
        gone,
        ["note: connector_families.csv, row 2: there is no symbol `standard:no_such`. A person will have to pick one."],
        "its symbol is looked for"
    );
}

#[test]
fn a_wrong_supply_is_named() {
    let head = "key,phases,line_to_line (V AC),line_to_neutral (V AC),frequency (Hz),direct (V DC)";
    let of = |row: &str| said("supplies.csv", head, row);
    for sound in ["a,3,400,230,50,", "a,1,,230,50,", "a,1,240,120,60,", "a,,,,,24", "a,3,0.4 kV,,,"] {
        assert_eq!(of(sound), Vec::<String>::new(), "{sound}");
    }
    let row = "left out: supplies.csv, row 2";
    assert_eq!(of("a,3,230,400,50,"), [format!("{row}: A supply's line-to-neutral voltage is below its line-to-line voltage. Correct it.")]);
    assert!(of("a,3,-400,230,50,")[0].starts_with(&format!("{row}: A supply's voltage is more than 0")));
    for odd in ["a,3,,230,50,", "a,,400,230,50,", "a,3,400,230,50,24", "a,,,,,"] {
        assert!(of(odd)[0].starts_with(&format!("{row}: its phases and voltages do not go together.")), "{odd}");
    }
    assert_eq!(of("a,2,400,230,50,")[0], format!("{row}, column 2: phases: `2` can't be read. Write 1 or 3, or leave it blank for a direct one."));
    assert_eq!(of("a,,,,,24 V AC")[0], format!("{row}, column 6: direct: it is in V AC. Write it in V DC."));
}

#[test]
fn a_wrong_colour_scheme_size_potential_and_point_are_named() {
    let colour = |row: &str| said("conductor_colours.csv", "key,name,code,code3,swatch,on_paper,on_dark", row);
    assert_eq!(colour("blue,Blue,BU,BLU,#0000FF,ink,#8FB0FF"), Vec::<String>::new());
    let mauve = colour("mauve,Mauve,MV,MAV,#0000FF,ink,ink");
    assert!(mauve[0].starts_with("left out: conductor_colours.csv, row 2, column 1: key: `mauve` is not a colour that is known. Write black,"));
    assert!(colour("blue,Blue,BU,BLU,0000FF,ink,ink")[0].contains("row 2, column 5: swatch: `0000FF` can't be read. Write a colour as #RRGGBB."));
    let scheme = |row: &str| said("core_schemes.csv", "key,with_earth,sequence,then", row);
    assert!(scheme("numbered,,\"BK,XX\",")[0].contains("row 2, column 3: sequence: `BK,XX` can't be read. Write the codes of colours"));
    assert!(scheme("rainbow,,BK,")[0].contains("row 2, column 1: key: `rainbow` can't be read. Write one of harmonised,"));
    assert!(scheme("numbered,\"BN,BU;BK,GY\",,")[0].contains("column 2: with_earth: it has two lists of 2 cores. Take one out."));
    assert!(said("wire_sizes.csv", "size", "2.50")[0].contains("row 2, column 1: size: `2.50` can't be read."));
    let potential = |row: &str| said("potentials.csv", "name,kind,colours,smallest_size,line_weight (mm)", row);
    assert_eq!(potential("L9,phase,BN,2.5,0.35"), Vec::<String>::new());
    assert!(potential("L9,live,BN,2.5,")[0].contains("row 2, column 2: kind: `live` can't be read. Write one of phase,"));
    assert!(potential("L9,phase,XX,2.5,")[0].contains("row 2, column 3: colours: `XX` can't be read."));
    assert!(potential("L9,phase,BN,2.5,9")[0].contains("row 2, column 5: line_weight: `9` can't be read. Write a line weight"));
    let points = |row: &str| said("channel_points.csv", "key,points", row);
    assert!(points("ai,V+")[0].contains("row 2, column 2: points: `V+` is no point of a channel."));
    assert!(points("ai,\"U+,U+\"")[0].contains("row 2, column 2: points: `U+` is there twice. Take one out."));
    assert!(points("ai,")[0].contains("row 2: it has no points."));
}

/// Two rows with one key are both left out, and a row that is there below is a mistake unless it says that it replaces that.
#[test]
fn a_key_is_there_once() {
    let twice = lines(&read("supplies.csv", "key,direct (V DC)\na,24\na,48\n"));
    assert_eq!(
        twice,
        ["left out: supplies.csv, row 3: the supply `a` is in supplies.csv, row 2 already, and neither is used. Take one out, or change its key."]
    );
    let base = built_in().iter().find(|l| l.header().short == "base").unwrap().header().id.hex();
    let over = |replaces: &str| {
        let header = crate::common::header('b', &format!("stands_on = \"{base}\"\n{}", crate::common::PARTS));
        let library = empty().with("library.toml", &header).with("wire_sizes.csv", &format!("size,order,replaces\n2.5,1,{replaces}\n"));
        let read = checked(&[&library], &With { built_in: built_in(), ..With::default() }).remove(0);
        (read.contents.wire_sizes.len(), lines(&read))
    };
    let (kept, said) = over("");
    assert_eq!(kept, 0);
    assert!(said[0].starts_with("left out: wire_sizes.csv, row 2: a library below has the wire size `2.5`, which stays in use."), "{said:?}");
    assert_eq!(over("2.5"), (1, Vec::new()));
}
