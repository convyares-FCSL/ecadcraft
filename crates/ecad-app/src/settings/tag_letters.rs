//! The table of tag letters on Settings ▸ Text and tags: each letter with what it stands for, how its tags are numbered, the
//! next tag it would give and how many tags have it. The last row adds one.
//!
//! # Semantics
//! - A letter a symbol gives is in the table whatever is typed; one of your own is there for its words, and goes with them. One that
//!   tags have stays: taking it off asks first, says how many, and leaves the tags as they are.
//! - The numbers of a tag run the same way for every letter ([`ecad_electrical::devices::padding`]).

use ecad_electrical::devices::commands::devices::{Tagsettings, TagsettingsParams};
use ecad_electrical::devices::type_letters::LetterKind;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{author_id, icon_button};
use ecad_widgets::table::read;
use ecad_widgets::tokens::{Icon, size, ui_type};
use eframe::egui::{self, Rect, vec2};

use crate::settings::page::PageView;
use crate::settings::texts::{within, write};
use crate::shell::app::App;
use crate::shell::sure::Act;

/// Stable ids: the boxes that add a letter, and what takes one off (followed by `.` and the letter).
pub const NEW: &str = "ecad.settings.letter.new";
pub const NEW_WORDS: &str = "ecad.settings.letter.new.words";
pub const REMOVE: &str = "ecad.settings.letter.remove";

/// The columns: the letter, what it stands for, how it is numbered, the next tag, how many tags have it, and what takes it off.
const COLUMNS: [f32; 6] = [90.0, 420.0, 130.0, 130.0, 90.0, 48.0];
const LETTER_W: f32 = 60.0;
/// The table's pages.
const PAGES: &str = "ecad.settings.letters";

/// A letter as its row shows it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Row {
    letter: String,
    /// What its devices are, said where nothing is typed.
    kinds: String,
    /// One of the project's own, which can be taken off.
    own: bool,
    /// How many tags have it.
    tags: usize,
    numbers: String,
    next: String,
}

/// What a letter stands for in general, where the project has no words of its own for it.
fn kind_words(kind: LetterKind) -> &'static str {
    match kind {
        LetterKind::PlcNode => tr!("devices.type.plc_node"),
        LetterKind::PowerSupply => tr!("symbols.name.psu"),
        LetterKind::Transformer => tr!("symbols.name.trafo"),
        LetterKind::Relay => tr!("settings.letters.relay"),
        LetterKind::Switch => tr!("settings.letters.switch"),
        LetterKind::Protection => tr!("library.browser.protection"),
        LetterKind::Sensor => tr!("devices.type.sensor"),
        LetterKind::Motor => tr!("devices.type.motor"),
        LetterKind::Load => tr!("settings.letters.load"),
        LetterKind::Lamp => tr!("settings.letters.lamp"),
        LetterKind::Terminal => tr!("settings.letters.terminal"),
        LetterKind::Busbar => tr!("cmd.busbar"),
        LetterKind::Cable => tr!("cables.list.cable"),
    }
}

fn read_rows(t: &mut App) -> Vec<Row> {
    let Some(p) = t.project.clone() else { return Vec::new() };
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let digits = usize::from(ecad_electrical::devices::padding(doc));
        let numbers = (1..=3).map(|n| format!("{n:0digits$}")).collect::<Vec<_>>().join(", ");
        let row = |(letter, l): (String, ecad_electrical::devices::type_letters::TypeLetter)| Row {
            kinds: l.kinds.iter().map(|k| kind_words(*k)).collect::<Vec<_>>().join(", "),
            own: !l.given && l.words.is_some(),
            tags: l.tags,
            numbers: numbers.clone(),
            next: ecad_engine::devices::draw::next_tag_of_letter(p, &letter).unwrap_or_default(),
            letter,
        };
        ecad_electrical::devices::type_letters::table(doc).into_iter().map(row).collect()
    })
    .unwrap_or_default()
}

impl PageView {
    /// The table.
    pub(super) fn tag_letters(&mut self, t: &mut App, ui: &mut egui::Ui) {
        let rows = self.kept.letters.take().unwrap_or_else(|| read_rows(t));
        let on = t.writable();
        let s = ecad_widgets::SHELL;
        let wide = ui.available_width();
        let titles = [
            tr!("settings.letters.letter"),
            tr!("cables.editor.description"),
            tr!("settings.rev_scheme.numbers"),
            tr!("settings.letters.next"),
            tr!("settings.letters.used"),
            "",
        ];
        // A column is at least as wide as its heading; what the page is wider than the columns goes to the words.
        let mut widths = COLUMNS;
        for (width, title) in widths.iter_mut().zip(titles) {
            *width = width.max(crate::shell::bar::text_width(ui, title, ui_type::CAPTION).ceil() + 2.0 * read::PAD.x);
        }
        widths[1] = (wide - (widths.iter().sum::<f32>() - widths[1])).clamp(160.0, COLUMNS[1]);
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_at = |ui: &mut egui::Ui| {
            let (rect, _) = ui.allocate_exact_size(vec2(wide, size::ROW_TABLE), egui::Sense::hover());
            (rect, read::cells_of(rect, &widths).map(|c| c.shrink2(vec2(read::PAD.x, 0.0))).collect::<Vec<Rect>>())
        };
        let (head, _) = row_at(ui);
        read::head(ui, head, &widths, &titles);
        let mut off = None;
        // The row that adds a letter stands under the pages.
        let room = self.room_for_table(ui, size::ROW_TABLE);
        // One just added is shown, whatever page it is on.
        let added = egui::Id::unique(PAGES).with("added");
        let new: Option<String> = ui.data(|d| d.get_temp(added));
        let jump = new.and_then(|new| rows.iter().position(|r| r.letter.eq_ignore_ascii_case(&new)));
        if jump.is_some() {
            ui.data_mut(|d| d.remove::<String>(added));
        }
        ecad_widgets::paging::uneven(ui, egui::Id::unique(PAGES), &vec![size::ROW_TABLE; rows.len()], room, jump, |ui, i| {
            let Some(row) = rows.get(i) else { return };
            let (rect, cell) = row_at(ui);
            read::ground(ui, rect, false);
            let [letter, stands, numbers, next, tags, remove] = cell.as_slice() else { return };
            write(ui, *letter, &row.letter, s.text);
            if let Some(d) = t.dialogs.project_props.as_mut() {
                let name = tr!("settings.sheets.letter_stands_for", letter = row.letter.clone());
                let id = format!("ecad.projectsettings.letter.{}", row.letter);
                let words = d.letters.entry(row.letter.clone()).or_default();
                within(ui, *stands, &id, |ui| {
                    let entry = TextEntry::new(words, &name).author_id(&id).placeholder(&row.kinds).width(stands.width());
                    ui.add_enabled_ui(on, |ui| entry.show(ui))
                });
            }
            write(ui, *numbers, &row.numbers, s.text_2);
            write(ui, *next, &row.next, s.text);
            write(ui, *tags, &row.tags.to_string(), s.text_2);
            if row.own {
                let name = tr!("settings.letters.remove", letter = row.letter.clone());
                let r = within(ui, *remove, &row.letter, |ui| ui.add_enabled_ui(on, |ui| icon_button(ui, Icon::Close, &name)).inner);
                author_id(&r, &format!("{REMOVE}.{}", row.letter));
                if r.clicked() {
                    off = Some((row.letter.clone(), row.tags));
                }
            }
        });
        let (rect, cell) = row_at(ui);
        read::ground(ui, rect, false);
        let mut left = false;
        if let [letter, stands, ..] = cell.as_slice() {
            let (new, words) = &mut self.new_letter;
            let hint = tr!("settings.letters.add");
            for (cell, text, name, id, hint, width) in [
                (letter, new, tr!("settings.letters.letter"), NEW, "+", LETTER_W),
                (stands, words, tr!("cables.editor.description"), NEW_WORDS, hint, stands.width()),
            ] {
                let entry = TextEntry::new(text, name).author_id(id).placeholder(hint).width(width);
                left |= within(ui, *cell, id, |ui| ui.add_enabled_ui(on, |ui| entry.show(ui)).inner).lost_focus();
            }
        }
        if let Some(d) = &t.dialogs.project_props {
            for why in d.refused.iter().filter(|r| matches!(r.part, crate::settings::sheets::Part::Letter(_))) {
                ecad_widgets::prim::note(ui, &why.why, ecad_widgets::prim::Tone::Error);
            }
        }
        self.kept.letters = Some(rows);
        if left && ecad_widgets::keys::take_escape(ui.ctx()) {
            self.new_letter = Default::default();
        } else if left && !self.new_letter.0.trim().is_empty() && !self.new_letter.1.trim().is_empty() {
            let (letter, words) = self.new_letter.clone();
            if t.set_letter_words(letter.trim(), Some(words.trim())) {
                self.new_letter = Default::default();
                ui.data_mut(|d| d.insert_temp(added, letter.trim().to_string()));
            }
        }
        match off {
            Some((letter, 0)) => {
                t.set_letter_words(&letter, None);
            }
            Some((letter, n)) => {
                let lines = vec![tr!("settings.letters.in_use", n = n as u64, letter = letter.clone()), tr!("panels.delete.undo").to_string()];
                t.ask_with(lines, Act::RemoveLetter(letter));
            }
            None => {}
        }
    }
}

impl App {
    /// Set what the tag letter `letter` stands for; none takes it away. Whether it was written: a refusal is said in a notice.
    pub(crate) fn set_letter_words(&mut self, letter: &str, words: Option<&str>) -> bool {
        let one = [(letter.to_string(), words.map(str::to_string))].into();
        let refused = self.run_typed::<Tagsettings>(&TagsettingsParams { letter_words: Some(one), ..TagsettingsParams::default() });
        let written = refused.is_none();
        if !written {
            self.dialogs.notice = refused;
        }
        written
    }
}
