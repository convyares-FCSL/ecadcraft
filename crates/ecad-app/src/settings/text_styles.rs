//! The project's font and the height and weight of each kind of text on Settings ▸ Text and tags: a copy of `textstyle {}`,
//! which [`crate::settings::texts`] draws as a table. What changed is written when its field is left, by one `textstyle` call
//! (one transaction, "Text styles"); a row that cannot be written stays as typed.

use crate::AppError;
use ecad_drawing_style::text::commands::{KindRowParams, Textstyle, TextstyleParams, TextstyleReply};
use ecad_electrical::commands::input::Bounded;
use ecad_model::Word as _;
use ecad_model::look::TextKind;
use ecad_model::objects::styles::text::Weight;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Tone};
use eframe::egui;

/// A font family in the menu: a button row and its gap, the menu's width and its height; and the font's box.
const FAMILY_ROW_H: f32 = 26.0;
const FAMILY_W: f32 = 220.0;
const FAMILY_LIST_H: f32 = 240.0;
const FONT_WIDTH: f32 = 240.0;

/// The height refusal under a field.
pub(crate) const BAD_HEIGHT: &str = ecad_electrical::styles::commands::text::BAD_HEIGHT;

/// One row: a kind's fields as shown and as they were.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub kind: TextKind,
    pub label: &'static str,
    pub height: String,
    height_orig: String,
    builtin_height: String,
    pub bold: bool,
    bold_orig: bool,
    builtin_bold: bool,
}

impl Row {
    /// Its height as the project has it, whatever is typed.
    pub(crate) fn written_height(&self) -> &str {
        &self.height_orig
    }

    /// Why it cannot be written.
    fn error(&self) -> Option<&'static str> {
        ecad_electrical::fields::text_height(&self.height).is_err().then_some(BAD_HEIGHT)
    }

    fn changed(&self) -> bool {
        self.height != self.height_orig || self.bold != self.bold_orig
    }
}

/// The Text section's state.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSection {
    pub font: String,
    font_orig: String,
    /// `drawn with …` or why another font is used.
    pub status: String,
    status_for: String,
    /// The font is not drawn as named (the status line is a warning).
    pub warn: bool,
    pub rows: Vec<Row>,
    /// Families offered by the drop-down: those the build and the machine can find.
    pub families: Vec<String>,
}

/// The words of a kind's row.
pub(crate) fn label_of(k: TextKind) -> &'static str {
    match k {
        TextKind::Tag => tr!("cables.editor.tag"),
        TextKind::PointLabel => tr!("library.builder.connection_point"),
        TextKind::Description => tr!("cables.editor.description"),
        TextKind::ManufacturerPartNo => crate::text::label(ecad_model::objects::fields::FieldId::ManufacturerPartNo.label()),
        TextKind::ContinuationName => tr!("settings.text_styles.continuation_name"),
        TextKind::Reference => tr!("inspector.device.reference"),
        TextKind::ContinuationCaption => tr!("settings.text_styles.continuation_caption"),
        TextKind::WireLabel => tr!("settings.text_styles.wire_label"),
        TextKind::CableText => tr!("settings.text_styles.cable_text"),
        TextKind::LocationLabel => tr!("settings.text_styles.location_label"),
        TextKind::TitleValue => tr!("settings.text_styles.title_block_value"),
        TextKind::TitleCaption => tr!("settings.text_styles.title_block_caption"),
        TextKind::TitleMain => tr!("settings.project.title"),
        TextKind::Grid => tr!("settings.text_styles.grid_label"),
        TextKind::Table => tr!("settings.text_styles.table_text"),
        TextKind::TableHeader => tr!("settings.text_styles.table_header"),
        TextKind::Free => tr!("settings.text_styles.free_text"),
        TextKind::TitlePage => tr!("settings.text_styles.page_number_box"),
        TextKind::TitleRev => tr!("settings.text_styles.revision_box"),
        TextKind::TitleNumber => tr!("settings.text_styles.drawing_number_box"),
        TextKind::TableHeading => tr!("settings.text_styles.table_heading"),
        TextKind::Cover => tr!("settings.text_styles.cover_title"),
        TextKind::ChannelText => tr!("settings.text_styles.plc_channel_text"),
        TextKind::Address => tr!("settings.text_styles.plc_address"),
        TextKind::ChannelNumber => tr!("settings.text_styles.plc_channel_number"),
        TextKind::TerminalText => tr!("settings.text_styles.terminal_text"),
        TextKind::CableLength => tr!("settings.text_styles.cable_length"),
        TextKind::PanelTag => tr!("settings.text_styles.panel_tag"),
    }
}

/// A number as a field shows it.
fn number(x: f64) -> String {
    format!("{x}")
}

impl TextSection {
    /// The section filled from `textstyle {}`'s reply.
    pub fn from_reply(v: &TextstyleReply) -> Self {
        let mut rows = Vec::new();
        for k in &v.kinds {
            rows.push(Row {
                kind: k.kind,
                label: label_of(k.kind),
                height: number(k.height),
                height_orig: number(k.height),
                builtin_height: number(k.builtin.height),
                bold: k.weight == Weight::Bold.word(),
                bold_orig: k.weight == Weight::Bold.word(),
                builtin_bold: k.builtin.weight == Weight::Bold.word(),
            });
        }
        let font = v.font.clone();
        let mut families = ecad_canvas::text::Fonts::shared().families();
        families.truncate(MAX_FAMILIES);
        let warn = v.drawn_with != font;
        TextSection { font_orig: font.clone(), status: v.status.clone(), status_for: font.clone(), font, warn, rows, families }
    }

    /// Why a row or the font cannot be written, if one cannot.
    pub fn error(&self) -> Option<&'static str> {
        if let Some(why) = self.rows.iter().find_map(Row::error) {
            return Some(why);
        }
        if ecad_drawing_style::defaults::text::FONT.parse(&self.font).is_none() {
            return Some(ecad_drawing_style::text::commands::BAD_FONT);
        }
        None
    }

    /// Take what `old` holds and the project does not: the rows and the font that cannot be written, and unless it was
    /// `written`, the rest of what is typed.
    pub(crate) fn keep(&mut self, old: Self, written: bool) {
        for (now, was) in self.rows.iter_mut().zip(old.rows) {
            if now.kind == was.kind && (was.error().is_some() || (!written && was.changed())) {
                (now.height, now.bold) = (was.height, was.bold);
            }
        }
        let unreadable = ecad_drawing_style::defaults::text::FONT.parse(&old.font).is_none();
        if unreadable || (!written && old.font.trim() != old.font_orig) {
            self.font = old.font;
        }
    }

    /// The `textstyle` call writing what changed in the rows that can be written; `None` when nothing did. A field set back
    /// to its default is written as `null` (the project keeps no key for it).
    pub fn params(&self) -> Result<Option<TextstyleParams>, AppError> {
        let mut p = TextstyleParams::default();
        if self.font.trim() != self.font_orig && ecad_drawing_style::defaults::text::FONT.parse(&self.font).is_some() {
            p.font = Some(Some(self.font.trim().to_string()));
        }
        let mut kinds = Vec::new();
        for r in self.rows.iter().filter(|r| r.error().is_none()) {
            let mut k = KindRowParams::default();
            if r.height.trim() != r.height_orig {
                let h = ecad_electrical::fields::text_height(&r.height).map_err(|_| BAD_HEIGHT).map_err(AppError::refused)?;
                k.height = Some((r.height.trim() != r.builtin_height).then_some(h));
            }
            if r.bold != r.bold_orig {
                k.weight = Some((r.bold != r.builtin_bold).then_some(if r.bold { Weight::Bold } else { Weight::Regular }));
            }
            if k.height.is_some() || k.weight.is_some() {
                k.kind = Some(r.kind);
                kinds.push(k);
            }
        }
        if !kinds.is_empty() {
            p.kinds = Some(Some(Bounded(kinds)));
        }
        Ok((p.font.is_some() || p.kinds.is_some()).then_some(p))
    }

    /// The `textstyle` line writing what changed; `None` when nothing did.
    pub fn line(&self) -> Result<Option<String>, AppError> {
        match self.params()? {
            Some(p) => ecad_engine::commands::line::<Textstyle>(&p).map(Some).map_err(AppError::from),
            None => Ok(None),
        }
    }

    /// Keep the status line in step with the typed font name.
    fn refresh_status(&mut self) {
        if self.status_for == self.font {
            return;
        }
        let mut doc = ecad_model::Document::default();
        doc.edit_parts(|parts| {
            parts.display.insert(ecad_drawing_style::defaults::text::FONT.key.into(), self.font.trim().to_string());
        });
        let f = ecad_engine::styles::draw::Fonts::resolve(&doc);
        self.status = f.status();
        self.warn = !f.is_wanted();
        self.status_for.clone_from(&self.font);
    }

    /// Draw the font of the project's texts: typed, or picked from the list; and what it is drawn with here.
    pub fn show(&mut self, ui: &mut egui::Ui, read_only: bool, warn: egui::Color32, _error: egui::Color32) {
        self.refresh_status();
        crate::settings::page::group_row(ui, tr!("settings.text_styles.font"), |ui| {
            ui.add_enabled_ui(!read_only, |ui| {
                let entry = TextEntry::new(&mut self.font, tr!("settings.text_styles.font"));
                let (_, list) = entry.author_id("ecad.projectsettings.text.font").width(FONT_WIDTH).show_choice(ui, tr!("settings.texts.pick_font"));
                egui::Popup::menu(&list).show(|ui| {
                    ui.allocate_ui(egui::vec2(FAMILY_W, FAMILY_LIST_H), |ui| {
                        let id = egui::Id::unique("settings.text.families");
                        ecad_widgets::paging::list(ui, id, self.families.len(), FAMILY_ROW_H, None, |ui, i| {
                            if let Some(f) = self.families.get(i)
                                && ui.button(f).clicked()
                            {
                                self.font.clone_from(f);
                                ui.close();
                            }
                        });
                    });
                });
            });
            // Said only where another font than the one picked is drawn.
            if self.warn {
                let status = ui.label(egui::RichText::new(&self.status).small().color(warn));
                prim::author_id(&status, "ecad.projectsettings.text.font.status");
            }
        });
        if let Some(e) = self.error() {
            prim::note(ui, e, Tone::Error);
        }
    }
}

/// Most font families the drop-down lists (a machine may have thousands).
const MAX_FAMILIES: usize = 400;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn read() -> TextSection {
        let doc = ecad_model::Document::default();
        let fonts = ecad_engine::styles::draw::Fonts::resolve(&doc);
        TextSection::from_reply(&ecad_drawing_style::text::commands::textstyle_reply(&doc, &fonts, false))
    }

    fn written(t: &TextSection) -> Value {
        serde_json::from_str(t.line().unwrap().unwrap().strip_prefix("textstyle ").unwrap()).unwrap()
    }

    #[test]
    fn nothing_changed_writes_nothing_and_a_change_is_one_line() {
        let mut t = read();
        assert_eq!(t.line(), Ok(None));
        assert!(t.rows.iter().any(|r| r.kind == TextKind::Free), "new texts start at its height");
        let tag = t.rows.iter_mut().find(|r| r.kind == TextKind::Tag).unwrap();
        tag.height = "3".into();
        tag.bold = false;
        let pl = t.rows.iter_mut().find(|r| r.kind == TextKind::PointLabel).unwrap();
        pl.height = "2".into();
        assert_eq!(written(&t), json!({"kinds": [{"kind": "tag", "height": 3.0, "weight": "regular"}, {"kind": "point_label", "height": 2.0}]}));
        for r in &mut t.rows {
            (r.height, r.bold) = (r.height_orig.clone(), r.bold_orig);
        }
        assert_eq!(t.line(), Ok(None));
    }

    #[test]
    fn an_out_of_range_height_is_not_written_and_the_other_rows_are() {
        let mut t = read();
        t.rows[0].height = "11".into();
        assert_eq!(t.error(), Some(BAD_HEIGHT));
        assert_eq!(t.line(), Ok(None));
        t.rows[1].height = "4".into();
        assert_eq!(written(&t)["kinds"].as_array().map(Vec::len), Some(1));
        let mut fresh = read();
        fresh.keep(t, true);
        assert_eq!((fresh.rows[0].height.as_str(), fresh.rows[1].height.as_str()), ("11", fresh.rows[1].height_orig.as_str()));
    }
}
