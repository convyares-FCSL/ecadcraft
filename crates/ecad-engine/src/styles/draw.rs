//! The canvas side of text styles: the engine's text styles and
//! fonts a page installs, styling a text entity, measuring text in the font it is drawn with, and
//! drawing hidden texts. The rules (kinds, resolved heights, own styles, placement) are
//! [`ecad_drawing_style::text`] and `ecad_electrical::devices::text_place`.

use ecad_model::Document;
use ecad_model::geometry::colour::ColourTable;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use ecad_drawing_style::text::fonts;
use ecad_drawing_style::text::*;
use ecad_electrical::defaults::lines::LineWeights;
use ecad_model::look::TextMetrics;
use ecad_model::look::{OwnStyle, TextKind, TextStyle};
use ecad_model::objects::styles::text::Weight;

/// Write the two canvas text styles of `family` into `d` (an object's own text style's font).
pub(crate) fn install_family(d: &mut ecad_canvas::doc::Drawing, doc: &Document, family: &str) {
    let f = Fonts::for_family(doc, family.to_string());
    put_style(d, &family_style_name(family, Weight::Regular), &f.regular);
    put_style(d, &family_style_name(family, Weight::Bold), &f.bold);
}

/// Style a text entity of `kind` as this project draws it on `sheet` (the one entry point for the
/// other modules): its height, its style name (the project font, or the kind's own font), its
/// style's colour on that sheet, and for bold drawn in the stroke-font fallback the bold lineweight. The drawing must hold the
/// styles: [`install`] (or [`install_draw`]) writes them. A caller styling many entities holds a
/// [`DrawStyles`] and calls [`DrawApply::apply`] instead (one resolution per page, not per entity).
pub fn apply(doc: &Document, e: &mut ecad_canvas::doc::Entity, kind: TextKind, sheet: &ecad_model::palette::Sheet) {
    let s = text_style(doc, kind);
    if let ecad_canvas::doc::EntityKind::Text(t) = &mut e.kind {
        t.height = s.height;
    }
    let bold_lineweight = fonts::Fonts::of_kind_with(doc, kind, &EngineMetrics).bold_lineweight;
    style_entity(e, s, bold_lineweight, (doc.colours(), sheet));
}

/// Set `s`'s style name on a text entity, its colour of the project's `table` on `sheet`, and the bold lineweight when bold
/// is drawn in the stroke font.
fn style_entity(
    e: &mut ecad_canvas::doc::Entity, s: TextStyle, bold_lineweight: Option<u16>, (table, sheet): (&ColourTable, &ecad_model::palette::Sheet),
) {
    if let ecad_canvas::doc::EntityKind::Text(t) = &mut e.kind {
        t.style = s.style_name.to_string();
    }
    // A style's colour (ink otherwise; a mono print prints ink regardless).
    if let Some(rgb) = s.colour.and_then(|c| crate::cables::draw::text_colour_rgb(table, c, sheet)) {
        e.common.color = ecad_canvas::doc::color::Color::True(rgb);
    }
    if let (Weight::Bold, Some(lw)) = (s.weight, bold_lineweight) {
        e.common.lineweight = ecad_canvas::doc::Lineweight::Mm100(lw);
    }
}

/// The sheet font's faces as given to the canvas's font table.
static SHEET_FACES: [ecad_canvas::fonts::ttf::EmbeddedFace; 3] = [
    ecad_canvas::fonts::ttf::EmbeddedFace {
        family: ecad_model::palette::sheet_font::FAMILY,
        style: "Regular",
        bytes: ecad_model::palette::sheet_font::REGULAR,
    },
    ecad_canvas::fonts::ttf::EmbeddedFace {
        family: ecad_model::palette::sheet_font::FAMILY,
        style: "SemiBold",
        bytes: ecad_model::palette::sheet_font::SEMIBOLD,
    },
    ecad_canvas::fonts::ttf::EmbeddedFace {
        family: ecad_model::palette::sheet_font::FAMILY,
        style: "Bold",
        bytes: ecad_model::palette::sheet_font::BOLD,
    },
];

/// Give the canvas's font table the sheet font, Barlow Semi Condensed Regular, SemiBold and Bold,
/// so every page ECAD draws or prints, in the window or headless (MCP,
/// Print Book, release), uses it. Called by [`crate::install`] and before a print; idempotent.
/// Whether the faces are registered (the same faces, or another embedder's, given first).
pub fn register_sheet_font() -> bool {
    ecad_canvas::fonts::ttf::register_faces(&SHEET_FACES).is_ok() || !ecad_canvas::fonts::ttf::embedder_faces().is_empty()
}

/// What a page shows for a sign ECAD writes that its font lacks: the sheet font has no arrows, ticks or Greek phi, and
/// a font's missing sign prints as an empty box. `None`: a sign with no stand-in.
fn stand_in(sign: char) -> Option<&'static str> {
    Some(match sign {
        '\u{25b8}' | '\u{2192}' => ">",
        '\u{21b3}' => "\u{2013}",
        '\u{2713}' => "\u{221a}",
        '\u{21bb}' => "*",
        '\u{2298}' => "\u{d7}",
        '\u{3c6}' => "phi",
        _ => return None,
    })
}

/// `text` as it is drawn in `font`: each sign the font lacks as its [`stand_in`].
fn in_font<'a>(font: &ecad_canvas::fonts::TextFont, text: &'a str) -> std::borrow::Cow<'a, str> {
    let lacks = |c: char| stand_in(c).filter(|_| font.has_glyph(c) == Some(false));
    if !text.chars().any(|c| lacks(c).is_some()) {
        return text.into();
    }
    text.chars()
        .fold(String::with_capacity(text.len()), |mut out, c| {
            match lacks(c) {
                Some(s) => out.push_str(s),
                None => out.push(c),
            }
            out
        })
        .into()
}

/// Write a text ECAD draws with the signs its style's font has ([`in_font`]); `d` holds the text styles.
pub(crate) fn printable(d: &ecad_canvas::doc::Drawing, e: &mut ecad_canvas::doc::Entity) {
    let ecad_canvas::doc::EntityKind::Text(t) = &mut e.kind else { return };
    if !t.value.chars().any(|c| stand_in(c).is_some()) {
        return;
    }
    let Some(style) = d.text_styles.iter().find(|s| s.name.eq_ignore_ascii_case(&t.style)) else { return };
    let font = ecad_canvas::fonts::TextFont::resolve(&style.font);
    if let std::borrow::Cow::Owned(value) = in_font(&font, &t.value) {
        t.value = value;
    }
}

/// The canvas's fonts as the rules' [`TextMetrics`]: a font is found when the canvas's font table
/// has it, and a text's width is the canvas's measure of it in that font.
#[derive(Debug, Clone, Copy, Default)]
pub struct EngineMetrics;

impl TextMetrics for EngineMetrics {
    fn found(&self, name: &str) -> bool {
        ecad_canvas::fonts::ttf::find(name).is_some()
    }

    fn width(&self, name: &str, text: &str, height: f64) -> f64 {
        let font = ecad_canvas::fonts::TextFont::resolve(name);
        ecad_canvas::fonts::text_width(&font, &in_font(&font, text), height, 1.0)
    }

    fn depth(&self, name: &str, height: f64) -> f64 {
        ecad_canvas::fonts::text_depth(&ecad_canvas::fonts::TextFont::resolve(name), height)
    }

    fn stroke_font(&self) -> &str {
        ecad_canvas::fonts::BUILTIN_FONT
    }
}

/// The rules' text look on this machine: their text styles, measured with the canvas's fonts.
pub static LOOK: fonts::FontLook<EngineMetrics> = fonts::FontLook(EngineMetrics);

/// [`fonts::Fonts`] resolved on this machine with the canvas's fonts ([`EngineMetrics`]); it reads
/// as the rules' type ([`std::ops::Deref`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Fonts(pub fonts::Fonts);

impl std::ops::Deref for Fonts {
    type Target = fonts::Fonts;

    fn deref(&self) -> &fonts::Fonts {
        &self.0
    }
}

impl Fonts {
    /// Resolve `doc`'s font on this machine. Never fails: a missing font falls back.
    pub fn resolve(doc: &Document) -> Fonts {
        Fonts(fonts::Fonts::resolve_with(doc, &EngineMetrics))
    }

    /// Resolve the family `wanted` on this machine, with the fallbacks.
    pub fn for_family(doc: &Document, wanted: String) -> Fonts {
        Fonts(fonts::Fonts::for_family_with(doc, wanted, &EngineMetrics))
    }
}

/// Write ECAD's text styles into `d`: `Standard` (the project family, regular)
/// and `ECAD-BOLD` (bold, or as the fallbacks give it), and the two styles of every kind with a font of its own
/// (`ECAD-TAG`, `ECAD-TAG-BOLD`…). Any drawing ECAD builds calls it; a drawing that already has
/// the same styles is unchanged.
pub fn install(d: &mut ecad_canvas::doc::Drawing, doc: &Document) {
    // Style names only: no colour is drawn here.
    install_draw(d, &DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER));
}

/// [`install`] with the look already resolved.
pub(crate) fn install_draw(d: &mut ecad_canvas::doc::Drawing, draw: &fonts::DrawStyles) {
    install_fonts(d, &draw.fonts);
    for (kind, fonts) in TextKind::ALL.iter().zip(draw.kind_fonts.iter()) {
        if let Some(f) = fonts {
            put_style(d, kind_style_name(*kind, Weight::Regular), &f.regular);
            put_style(d, kind_style_name(*kind, Weight::Bold), &f.bold);
        }
    }
}

/// Name each regular text style of `d` (`Standard` and every kind's own) after its family's own regular face
/// instead of its SemiBold: a print or export with regular text ([`TextWeight::Regular`]).
pub fn plain_text(d: &mut ecad_canvas::doc::Drawing, doc: &Document) {
    let draw = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    put_style(d, STYLE_REGULAR, &draw.fonts.plain);
    for (kind, fonts) in TextKind::ALL.iter().zip(draw.kind_fonts.iter()) {
        if let Some(f) = fonts {
            put_style(d, kind_style_name(*kind, Weight::Regular), &f.plain);
        }
    }
}

/// The weight of sheet text in a print or export: semi-bold as on screen (the default), or the family's regular
/// face.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TextWeight {
    /// As on screen: the family's SemiBold face.
    #[default]
    Semibold,
    /// The family's regular face.
    Regular,
}

impl TextWeight {
    /// Regular, else semi-bold.
    pub fn of_regular(regular: bool) -> TextWeight {
        if regular { TextWeight::Regular } else { TextWeight::Semibold }
    }
}

/// Write `Standard` and `ECAD-BOLD` with `fonts` into `d`.
pub(crate) fn install_fonts(d: &mut ecad_canvas::doc::Drawing, f: &fonts::Fonts) {
    put_style(d, STYLE_REGULAR, &f.regular);
    put_style(d, STYLE_BOLD, &f.bold);
}

fn put_style(d: &mut ecad_canvas::doc::Drawing, name: &str, font: &String) {
    match d.text_styles.iter_mut().find(|s| s.name.eq_ignore_ascii_case(name)) {
        Some(s) => {
            if s.font != *font {
                s.font.clone_from(font);
            }
        }
        None => {
            d.text_styles.push(ecad_canvas::doc::TextStyle { name: name.to_string(), font: font.clone(), ..ecad_canvas::doc::TextStyle::default() })
        }
    }
}

/// [`fonts::DrawStyles`] resolved on this machine with the canvas's fonts ([`EngineMetrics`]) for
/// one sheet, and how a derived text entity takes it; it reads as the rules' type
/// ([`std::ops::Deref`]).
#[derive(Debug, Clone, PartialEq)]
pub struct DrawStyles {
    /// Every kind's style and the fonts.
    pub rules: fonts::DrawStyles,
    /// The sheet the texts are drawn on: a style's colour code takes that sheet's colour.
    pub sheet: &'static ecad_model::palette::Sheet,
    /// The colours as the project's libraries have them.
    pub colours: ColourTable,
    /// The colour of a copy of a wire's number; none: as the number.
    pub number_copy: Option<ecad_canvas::doc::color::Rgb>,
    /// The weight of a whole cable's line, hundredths of a millimetre.
    pub cable_weight: u16,
    /// The canvas linetype of a cable's line.
    pub cable_linetype: &'static str,
    /// The weights of the lines of a computed page.
    pub lines: LineWeights,
    /// The distance between the hatch lines of a trunking run, paper millimetres.
    pub hatch_gap: f64,
}

impl std::ops::Deref for DrawStyles {
    type Target = fonts::DrawStyles;

    fn deref(&self) -> &fonts::DrawStyles {
        &self.rules
    }
}

impl DrawStyles {
    /// Resolve every kind's style and the fonts of `doc`, for texts drawn on `sheet`.
    pub fn new(doc: &Document, sheet: &'static ecad_model::palette::Sheet) -> DrawStyles {
        let number_copy = crate::cables::draw::colour_rgb(doc.colours(), &ecad_electrical::defaults::wires::label_copy_colour(doc), sheet);
        let cable_weight = ecad_electrical::defaults::line_weight(doc, &ecad_electrical::defaults::wires::CABLE_WEIGHT);
        let cable_linetype = ecad_electrical::defaults::wires::cable_linetype(doc);
        DrawStyles {
            rules: fonts::DrawStyles::with(doc, &EngineMetrics),
            sheet,
            colours: doc.colours().clone(),
            number_copy,
            cable_weight,
            cable_linetype,
            lines: LineWeights::of(doc),
            hatch_gap: ecad_electrical::defaults::panel::hatch_gap(doc),
        }
    }
}

/// Styling a derived text entity from a page's resolved look.
pub(crate) trait DrawApply {
    /// Give a text entity `kind`'s style name (the project font or the kind's own) and, for bold
    /// in the stroke font, its lineweight, as [`apply`] does from a page's resolved look.
    /// Its height is left as it is (derived texts set their own).
    fn apply(&self, e: &mut ecad_canvas::doc::Entity, kind: TextKind);

    /// [`DrawApply::apply`] with an object's own text style: its weight, colour and
    /// the canvas style naming its font.
    fn apply_own(&self, e: &mut ecad_canvas::doc::Entity, kind: TextKind, own: &OwnStyle);
}

impl DrawApply for DrawStyles {
    fn apply(&self, e: &mut ecad_canvas::doc::Entity, kind: TextKind) {
        style_entity(e, self.style(kind), self.fonts_for(kind).bold_lineweight, (&self.colours, self.sheet));
    }

    fn apply_own(&self, e: &mut ecad_canvas::doc::Entity, kind: TextKind, own: &OwnStyle) {
        style_entity(e, own.style, self.fonts_for(kind).bold_lineweight, (&self.colours, self.sheet));
        if let ecad_canvas::doc::EntityKind::Text(t) = &mut e.kind {
            t.style.clone_from(&own.name);
        }
    }
}

/// A text to show as it prints: words of a kind, at a height and weight, in a project font that may not be written yet.
#[derive(Debug, Clone, PartialEq)]
pub struct TextSample {
    pub kind: TextKind,
    pub words: String,
    /// Cap height, millimetres.
    pub height: f64,
    pub weight: Weight,
    /// The project's font; a kind with a font of its own is drawn in that.
    pub font: String,
}

/// The free paper round a sample, in millimetres.
const SAMPLE_MARGIN: f64 = 0.6;

/// `sample` as a page of `doc` prints it, on `sheet`, `px_per_mm` pixels a millimetre and at most `max_width` pixels wide.
///
/// # Errors
/// No words, or a size no picture can have.
pub fn sample_picture(
    doc: &Document, sample: &TextSample, sheet: &'static ecad_model::palette::Sheet, px_per_mm: f64, max_width: u32,
) -> Result<crate::pages::preview::PreviewImage, crate::ProjectError> {
    let look = DrawStyles::new(doc, sheet);
    let own = TextKind::ALL.iter().position(|k| *k == sample.kind).and_then(|i| look.kind_fonts.get(i)).and_then(Option::as_ref);
    let fonts = own.cloned().unwrap_or_else(|| Fonts::for_family(doc, sample.font.clone()).0);
    let mut d = ecad_canvas::doc::Drawing::default();
    install_fonts(&mut d, &fonts);
    let style_name = if sample.weight == Weight::Bold { STYLE_BOLD } else { STYLE_REGULAR };
    let style = TextStyle { height: sample.height, weight: sample.weight, style_name, ..look.style(sample.kind) };
    let kind = crate::pointer::preview::preview_text_kind(ecad_model::Pt::new(0.0, 0.0), sample.height, sample.words.clone());
    let mut e = ecad_canvas::doc::Entity { handle: ecad_canvas::doc::Handle(0), common: ecad_canvas::doc::Common::default(), kind };
    style_entity(&mut e, style, fonts.bold_lineweight, (doc.colours(), sheet));
    printable(&d, &mut e);
    d.add(e.common, e.kind);
    let (wide, high) = (d.extents().max.x + 2.0 * SAMPLE_MARGIN, sample.height * SAMPLE_LINE + 2.0 * SAMPLE_MARGIN);
    let px = |mm: f64| (mm * px_per_mm).ceil().clamp(1.0, 4096.0) as u32;
    let (width, height) = (px(wide).min(max_width.max(1)), px(high));
    let center = ecad_model::Pt::new(f64::from(width) / px_per_mm / 2.0 - SAMPLE_MARGIN, sample.height / 2.0);
    let view = crate::pages::preview::PreviewView { center, height: f64::from(height) / px_per_mm };
    let paper = sheet.sheet;
    crate::pages::preview::rasterise(&d, view, width, height, [paper.r, paper.g, paper.b], px_per_mm as f32)
}

/// The height of a line with what hangs under it, as a share of its capitals' height, even over and under them.
const SAMPLE_LINE: f64 = 1.6;

/// The width of `value` at `kind`'s height in the font it is drawn with on this machine.
pub fn text_width(doc: &Document, kind: TextKind, value: &str) -> f64 {
    ecad_model::look::Look::text_width(&LOOK, doc, kind, value)
}

/// [`text_width`] with the style and fonts already resolved (from a [`DrawStyles`] the caller holds).
pub fn width_in(f: &fonts::Fonts, s: TextStyle, value: &str) -> f64 {
    fonts::width_in(f, s, value, &EngineMetrics)
}

/// The layer hidden derived texts are drawn on while Show Hidden Text is on: never plotted.
pub const HIDDEN_LAYER: &str = "ECAD-HIDDEN-TEXT";

/// `ecad.hidden-text`: ACI 8.
pub(crate) const HIDDEN_ACI: u8 = 8;

/// Add [`HIDDEN_LAYER`] to `d` when it is missing (not plotted).
pub(crate) fn add_hidden_layer(d: &mut ecad_canvas::doc::Drawing) {
    if d.layer(HIDDEN_LAYER).is_none() {
        let mut l = ecad_canvas::doc::Layer::new(HIDDEN_LAYER);
        l.plot = false;
        l.color = ecad_canvas::doc::color::Color::Index(HIDDEN_ACI);
        d.layers.push(l);
    }
}

/// Draw a derived text entity as a hidden one: on [`HIDDEN_LAYER`], in `ecad.hidden-text`.
pub(crate) fn dim_hidden(e: &mut ecad_canvas::doc::Entity) {
    e.common.layer = HIDDEN_LAYER.to_string();
    e.common.color = ecad_canvas::doc::color::Color::Index(HIDDEN_ACI);
}
