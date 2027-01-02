//! Which shade a colour code draws in follows the sheet's own `dark` flag, never its colours.

use ecad_electrical::cables::words::{code_drawn, drawn};
use ecad_model::geometry::colour::{ColourTable, ConductorColour};
use ecad_model::palette::Color;
use ecad_model::palette::sheet::{DARK, PAPER, Sheet};

#[test]
fn a_recoloured_sheet_keeps_its_shade() {
    let recoloured_dark = Sheet { sheet: Color::hex(0x202830), ..DARK };
    let paper_like_dark = Sheet { sheet: DARK.sheet, ..PAPER };
    let table = ColourTable::default();
    for (i, colour) in ConductorColour::ALL.iter().enumerate() {
        let (paper, on_dark) = (&table.drawn(*colour, false), &table.drawn(*colour, true));
        assert_ne!(paper, on_dark, "{colour:?} has a shade for each");
        assert_eq!(code_drawn(&table, i, &recoloured_dark), Some(*on_dark), "{colour:?} on a recoloured dark sheet");
        assert_eq!(drawn(&table, *colour, &recoloured_dark), *on_dark, "{colour:?} on a recoloured dark sheet");
        assert_eq!(code_drawn(&table, i, &paper_like_dark), Some(*paper), "{colour:?} on paper with the dark sheet's colour");
        assert_eq!(drawn(&table, *colour, &PAPER), *paper, "{colour:?} on paper");
    }
}
