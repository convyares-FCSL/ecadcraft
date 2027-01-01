//! A sheet as it is set in boxes: its paper, a size of the list or a width and height, and its columns and rows, each as
//! numbers or letters. The project's sheet and the own sheet of a frame are set with the same ones.

use ecad_model::document::papers::presets;
use ecad_model::{GridLabels, LengthUnit, SheetSpec};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, Checkbox};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

use crate::AppError;
use crate::settings::page::named_row;
use crate::settings::sheets::size_words;
use crate::settings::standards_list::{millimetres_text, typed_millimetres};

/// Stable ids (author ids).
pub const SIZE: &str = "ecad.projectprops.size";
pub const WIDTH: &str = "ecad.projectprops.width";
pub const HEIGHT: &str = "ecad.projectprops.height";
pub const COLUMNS: &str = "ecad.projectprops.columns";
pub const ROWS: &str = "ecad.projectprops.rows";

/// The list of sizes, a side, and a count.
const SIZE_W: f32 = size::LABEL_COLUMN * 1.5;
const SIDE_W: f32 = size::LABEL_COLUMN * 0.75;
const COUNT_W: f32 = size::LABEL_COLUMN / 2.0;

/// The paper size chosen in the list: a preset by name, or a custom width and height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetSize {
    /// One of [`presets`], by its name.
    Preset(&'static str),
    /// The width and height boxes give the size.
    Custom,
}

/// A sheet as typed.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetEdit {
    unit: LengthUnit,
    pub size: SheetSize,
    pub width: String,
    pub height: String,
    pub columns: String,
    pub rows: String,
    pub column_letters: bool,
    pub row_letters: bool,
}

impl SheetEdit {
    /// The boxes holding `sheet`, its sides in `unit`.
    pub fn of(sheet: &SheetSpec, unit: LengthUnit) -> SheetEdit {
        SheetEdit {
            unit,
            size: sheet.preset_name().map_or(SheetSize::Custom, SheetSize::Preset),
            width: millimetres_text(f64::from(sheet.width), unit),
            height: millimetres_text(f64::from(sheet.height), unit),
            columns: sheet.columns.to_string(),
            rows: sheet.rows.to_string(),
            column_letters: sheet.column_labels == GridLabels::Letters,
            row_letters: sheet.row_labels == GridLabels::Letters,
        }
    }

    /// The sheet the boxes describe.
    ///
    /// # Errors
    /// Why it cannot be.
    pub fn sheet(&self) -> Result<SheetSpec, AppError> {
        let words = |letters: bool| if letters { "letters" } else { "numbers" };
        // A sheet is a whole number of millimetres; what is no length goes on as typed, to be refused.
        let side = |typed: &str| typed_millimetres(typed, self.unit).0.map_or_else(|| typed.trim().to_string(), |mm| format!("{mm:.0}"));
        let size = match self.size {
            SheetSize::Preset(name) => name.to_string(),
            SheetSize::Custom => format!("{}x{}", side(&self.width), side(&self.height)),
        };
        let grid = format!("{}x{}", self.columns.trim(), self.rows.trim());
        // The spec is command text, read by `SheetSpec::parse`: never looked up.
        SheetSpec::parse(&[size.as_str(), grid.as_str(), words(self.column_letters), words(self.row_letters)].join(" ")).map_err(|e| match e {
            // The boxes are a size and grid; text that does not read is a value out of range.
            ecad_model::ParseError::UnknownSheet(_) => AppError::refused(tr!("settings.sheets.width_and_height_210_to_2400_mm")),
            e => e.into(),
        })
    }

    /// The rows that set it, their names in a column `names` wide. Whether something was picked or a box was left.
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, names: f32) -> bool {
        let mut left = named_row(ui, tr!("publish.paper"), names, |ui| self.paper(ui));
        if self.size == SheetSize::Custom {
            left |= named_row(ui, "", names, |ui| {
                let w = TextEntry::new(&mut self.width, tr!("settings.sheets.width")).author_id(WIDTH).width(SIDE_W).show(ui);
                prim::body(ui, "\u{d7}", true);
                let h = TextEntry::new(&mut self.height, tr!("settings.text_styles.height")).author_id(HEIGHT).width(SIDE_W).show(ui);
                w.lost_focus() || h.lost_focus()
            });
        }
        left |= count(ui, names, tr!("reports.detail.columns"), COLUMNS, &mut self.columns, &mut self.column_letters);
        left | count(ui, names, tr!("inspector.layout_tab.rows"), ROWS, &mut self.rows, &mut self.row_letters)
    }

    /// The list of sizes. One picked brings its own columns and rows.
    fn paper(&mut self, ui: &mut egui::Ui) -> bool {
        let names: Vec<String> = presets().iter().map(|p| size_words(&p.name)).collect();
        let labels: Vec<&str> = names.iter().map(String::as_str).chain([tr!("settings.sheets.custom")]).collect();
        let mut at = match self.size {
            SheetSize::Preset(name) => presets().iter().position(|p| p.name == name).unwrap_or(usize::MAX),
            SheetSize::Custom => presets().len(),
        };
        if !Select::new(&mut at, &labels, tr!("cables.list.size")).author_id(SIZE).width(SIZE_W).show(ui).changed() {
            return false;
        }
        match presets().get(at).and_then(|p| SheetSpec::preset(&p.name)) {
            Some(sheet) => {
                let (column_letters, row_letters) = (self.column_letters, self.row_letters);
                *self = SheetEdit { column_letters, row_letters, ..SheetEdit::of(&sheet, self.unit) };
            }
            None => self.size = SheetSize::Custom,
        }
        true
    }
}

/// How many columns or rows there are, and whether they are letters.
fn count(ui: &mut egui::Ui, names: f32, name: &str, id: &str, count: &mut String, letters: &mut bool) -> bool {
    named_row(ui, name, names, |ui| {
        let typed = TextEntry::new(count, name).author_id(id).width(COUNT_W).show(ui);
        ui.add_space(space::S);
        let r = Checkbox::new(letters, tr!("settings.sheets.letters")).show(ui);
        prim::author_id(&r, &format!("{id}.letters"));
        typed.lost_focus() || r.changed()
    })
}
