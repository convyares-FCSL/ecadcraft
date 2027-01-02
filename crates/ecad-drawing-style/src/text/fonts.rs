//! The fonts a project's texts are drawn with, and their widths.
//!
//! Which fonts a machine has and how wide a text is drawn are the drawing engine's knowledge. It
//! reaches this module through one trait, [`TextMetrics`]: is a font found, and how wide is a text
//! in it. ecad-engine implements it over the canvas's fonts. [`FontLook`] answers the rules'
//! [`ecad_model::look::Look`] with it.
//!
//! This module looks nothing up itself and makes no OS call.

use ecad_model::Document;

use crate::defaults::text as d;
use crate::text::{default_family, kind_font, own_style, own_style_of, style_of, text_shown, text_style, text_style_at};
use ecad_model::LengthUnit;
use ecad_model::document::sheet::{Margins, SheetSpec, height_mm};
use ecad_model::look::{
    FrameBlock, FrameDraw, FrameText, OwnStyle, PlaceSide, Shown, SmallLines, TextDraw, TextKind, TextMetrics, TextStyle, TextTarget,
};
use ecad_model::objects::styles::text::Weight;
use ecad_model::registry::Scope;
use ecad_model::{PageId, StyleRef};

/// The rules' [`ecad_model::look::Look`] over the font metrics it holds: a kind's style is its
/// text style ([`text_style_at`]), and a width is measured in the fonts the metrics find.
#[derive(Debug, Clone, Copy, Default)]
pub struct FontLook<M>(pub M);

impl<M: TextMetrics> ecad_model::look::Look for FontLook<M> {
    fn style(&self, doc: &Document, kind: TextKind, at: Scope) -> TextStyle {
        text_style_at(doc, kind, at)
    }

    fn style_ref(&self, doc: &Document, kind: TextKind, at: Scope) -> StyleRef {
        style_of(doc, kind, at)
    }

    fn own_style(&self, doc: &Document, kind: TextKind, at: Scope, props: &ecad_model::Properties) -> Option<OwnStyle> {
        own_style(doc, kind, at, props)
    }

    fn own_style_of(&self, doc: &Document, id: &StyleRef) -> OwnStyle {
        own_style_of(doc, id)
    }

    fn shown(&self, doc: &Document, target: TextTarget, kind: TextKind) -> Shown {
        text_shown(doc, target, kind)
    }

    fn small_lines(&self, doc: &Document, target: TextTarget, first: bool) -> SmallLines {
        crate::text::small_lines(doc, target, first)
    }

    fn place_side(&self, doc: &Document) -> PlaceSide {
        ecad_model::registry::resolve(doc, &d::PLACE_SIDE, Scope::project()).choice().unwrap_or_default()
    }

    fn frame_text(&self, doc: &Document) -> FrameText {
        frame_text_with(doc, &self.0)
    }

    fn frame_draw(&self, doc: &Document, page: PageId) -> FrameDraw {
        crate::catalogues::frame::frame_draw(doc, page)
    }

    fn title_block(&self, doc: &Document, id: &StyleRef, spec: &SheetSpec, margins: &Margins, text: &FrameText) -> FrameBlock {
        crate::title_blocks::block_of(doc, id, spec, margins, text)
    }

    fn width(&self, doc: &Document, kind: TextKind, s: TextStyle, value: &str) -> f64 {
        width_in(&Fonts::of_kind_with(doc, kind, &self.0), s, value, &self.0)
    }

    fn family_width(&self, doc: &Document, family: Option<&str>, s: TextStyle, value: &str) -> f64 {
        let fonts = match family {
            Some(f) => Fonts::for_family_with(doc, f.to_string(), &self.0),
            None => Fonts::resolve_with(doc, &self.0),
        };
        width_in(&fonts, s, value, &self.0)
    }

    fn family_depth(&self, doc: &Document, family: Option<&str>, s: TextStyle) -> f64 {
        let fonts = match family {
            Some(f) => Fonts::for_family_with(doc, f.to_string(), &self.0),
            None => Fonts::resolve_with(doc, &self.0),
        };
        let depth = self.0.depth(fonts.face(s.weight), s.height);
        if depth.is_finite() && depth >= 0.0 { depth } else { 0.0 }
    }

    fn stroke_width(&self, value: &str, height: f64) -> f64 {
        let w = self.0.width(self.0.stroke_font(), value, height);
        if w.is_finite() && w >= 0.0 { w } else { 0.0 }
    }
}

impl Fonts {
    /// The font a text of `weight` is drawn in.
    fn face(&self, weight: Weight) -> &str {
        match weight {
            Weight::Bold => &self.bold,
            Weight::Regular => &self.regular,
        }
    }
}

/// The fonts a project's texts are drawn with on this machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Fonts {
    /// The family the project asks for (`text.font`, or the default).
    pub wanted: String,
    /// The font name the regular style names: the family's SemiBold face where it has one (sheet text is drawn
    /// semi-bold on screen and in print), else the wanted family, the default family, or the stroke font.
    pub regular: String,
    /// The family's own regular face: what the regular style names when a print or export asks for regular text
    /// ([`Fonts::regular`] otherwise).
    pub plain: String,
    /// The font name the bold style names: the family's bold face, else [`Fonts::regular`].
    pub bold: String,
    /// What the texts are drawn with, in words for `textstyle {}` and the status line: a family
    /// name, or `stroke`.
    pub drawn_with: String,
    /// Bold drawn in the stroke font: the lineweight (hundredths of a millimetre) that makes it
    /// bold (`text.bold_stroke_weight`); `None` with an outline font.
    pub bold_lineweight: Option<u16>,
}

impl Fonts {
    /// Resolve `doc`'s font with `m`. Never fails: a missing font falls back.
    pub fn resolve_with(doc: &Document, m: &dyn TextMetrics) -> Fonts {
        let wanted = match ecad_model::registry::resolve(doc, &d::FONT, Scope::project()).value {
            ecad_model::registry::Value::Text(t) => t.to_string(),
            _ => default_family(doc).to_string(),
        };
        Fonts::for_family_with(doc, wanted, m)
    }

    /// Resolve the family `wanted` with `m`, with the fallbacks below.
    pub fn for_family_with(doc: &Document, wanted: String, m: &dyn TextMetrics) -> Fonts {
        // The wanted family, the sheet font (registered by the app), then the
        // built-in font, then the stroke font.
        let family = [wanted.as_str(), default_family(doc), d::FALLBACK_FONT].into_iter().find(|f| m.found(f)).map(str::to_string);
        match family {
            Some(f) => {
                // Text is drawn in the family's SemiBold (the sheet font's 600) where it has one; bold is its Bold
                // face, else that SemiBold.
                let semi = format!("{f} SemiBold");
                let regular = if m.found(&semi) { semi } else { f.clone() };
                let bold = [format!("{f} Bold"), regular.clone()].into_iter().find(|n| m.found(n)).unwrap_or_else(|| f.clone());
                Fonts { wanted, regular, plain: f.clone(), bold, drawn_with: f, bold_lineweight: None }
            }
            None => {
                let w = ecad_model::registry::resolve(doc, &d::BOLD_STROKE_WEIGHT, Scope::project()).number();
                // A lineweight is hundredths of a millimetre, at most 2.11 mm (the entry's range).
                let lw = (w * 100.0).round().clamp(0.0, 211.0) as u16;
                let stroke = m.stroke_font().to_string();
                Fonts { wanted, regular: stroke.clone(), plain: stroke.clone(), bold: stroke, drawn_with: "stroke".into(), bold_lineweight: Some(lw) }
            }
        }
    }

    /// The fonts `kind` is drawn with: its own family, else the project's.
    pub fn of_kind_with(doc: &Document, kind: TextKind, m: &dyn TextMetrics) -> Fonts {
        match kind_font(doc, kind) {
            Some(f) => Fonts::for_family_with(doc, f.to_string(), m),
            None => Fonts::resolve_with(doc, m),
        }
    }

    /// Whether the project's family is the one drawn.
    pub fn is_wanted(&self) -> bool {
        self.drawn_with == self.wanted
    }

    /// The status words: `drawn with <family>`, or why another font is used.
    pub fn status(&self) -> String {
        if self.is_wanted() {
            format!("drawn with {}", self.drawn_with)
        } else if self.drawn_with == "stroke" {
            format!("{} is not available here; drawn with the stroke font", self.wanted)
        } else {
            format!("{} is not available here; drawn with {}", self.wanted, self.drawn_with)
        }
    }
}

/// Every style of a page, resolved once per draw, and the fonts: what a derived text entity needs.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawStyles {
    styles: [TextStyle; TextKind::ALL.len()],
    pub fonts: Fonts,
    /// The fonts of kinds with a font of their own, in the order of [`TextKind::ALL`].
    pub kind_fonts: [Option<Fonts>; TextKind::ALL.len()],
}

impl DrawStyles {
    /// Resolve every kind's style and the fonts of `doc` with `m`.
    pub fn with(doc: &Document, m: &dyn TextMetrics) -> DrawStyles {
        DrawStyles {
            styles: TextKind::ALL.map(|k| text_style(doc, k)),
            fonts: Fonts::resolve_with(doc, m),
            kind_fonts: TextKind::ALL.map(|k| kind_font(doc, k).map(|f| Fonts::for_family_with(doc, f.to_string(), m))),
        }
    }

    /// The fonts `kind` is drawn with: its own, else the project's.
    pub fn fonts_for(&self, kind: TextKind) -> &Fonts {
        let i = TextKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        self.kind_fonts.get(i).and_then(Option::as_ref).unwrap_or(&self.fonts)
    }

    /// The style of `kind`.
    pub fn style(&self, kind: TextKind) -> TextStyle {
        let i = TextKind::ALL.iter().position(|k| *k == kind).unwrap_or(0);
        self.styles.get(i).copied().unwrap_or(TextStyle {
            height: 1.0,
            weight: Weight::Regular,
            style_name: crate::text::STYLE_REGULAR,
            colour: None,
        })
    }
}

/// The width of `value` in `fonts` and `s`; a non-finite or negative width counts as
/// `chars × height × 0.8`.
pub fn width_in(fonts: &Fonts, s: TextStyle, value: &str, m: &dyn TextMetrics) -> f64 {
    let w = m.width(fonts.face(s.weight), value, s.height);
    if w.is_finite() && w >= 0.0 { w } else { value.chars().count() as f64 * s.height * ROUGH_WIDTH }
}

/// A character's width as a share of the height, for a width no font could give (a guard).
const ROUGH_WIDTH: f64 = 0.8;

/// `kind`'s style in a project of length unit `unit`, from its resolved `draw`.
pub fn text_draw_of(draw: &DrawStyles, kind: TextKind, unit: LengthUnit) -> TextDraw {
    let s = draw.style(kind);
    let mm = height_mm(s.height, unit);
    // The per-kind fonts decide whether bold is drawn as a heavier stroke
    // as the engine's `DrawApply::apply` does.
    let weight = match s.weight {
        Weight::Bold => draw.fonts_for(kind).bold_lineweight,
        Weight::Regular => None,
    };
    TextDraw { mm, style: s.style_name, weight }
}

/// The text styles of `doc`'s frame, with the fonts `m` finds.
pub(crate) fn frame_text_with(doc: &Document, m: &dyn TextMetrics) -> FrameText {
    let draw = DrawStyles::with(doc, m);
    let u = doc.settings().length_unit;
    let t = |k| text_draw_of(&draw, k, u);
    FrameText {
        grid: t(TextKind::Grid),
        caption: t(TextKind::TitleCaption),
        value: t(TextKind::TitleValue),
        main: t(TextKind::TitleMain),
        page: t(TextKind::TitlePage),
        rev: t(TextKind::TitleRev),
        number: t(TextKind::TitleNumber),
        bold_weight: draw.fonts_for(TextKind::TitleMain).bold_lineweight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::look::FixedWidth;
    use ecad_model::look::Look as _;

    #[test]
    fn a_fixed_width_text_is_its_characters_times_the_share() {
        let doc = Document::default();
        let w = FontLook(FixedWidth).text_width(&doc, TextKind::Tag, "ABC");
        let h = text_style(&doc, TextKind::Tag).height;
        assert!((w - 3.0 * h * FixedWidth::SHARE).abs() < 1e-9);
        assert_eq!(Fonts::resolve_with(&doc, &FixedWidth).bold_lineweight, None);
    }
}
