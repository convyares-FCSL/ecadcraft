// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! One line of text as drawn characters, from its start on the baseline.

use std::ops::Range;
use std::sync::Arc;

use craft_font_catalog::{RunInput, shape_run};
use harfrust::{Direction, ShapePlan, ShaperData};
use unicode_bidi::{BidiClass, BidiInfo, Level, bidi_class};

use super::fonts::{Face, Font, Fonts};
use super::line_font::{self, CAP, GAP};
use super::shx::{Letter, ShxFont};
use crate::own::geom::{Bounds2, Vec2};

/// How far below the baseline the square cell of an East Asian character starts, as a part of its em.
const SQUARE_DESCENT: f64 = 0.12;

/// A line, drawn: strokes (the built-in font, SHX fonts, underlines and overlines) and characters of font files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shaped {
    pub strokes: Vec<Vec<Vec2>>,
    pub glyphs: Vec<PlacedGlyph>,
    pub width: f64,
}

/// A character of a font file where it is drawn: the point (u, v) of its [`Glyph`](super::fonts::Glyph) is at
/// `origin + x * u / 1000 + y * v / 1000`.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub face: Face,
    pub id: u32,
    /// What it says, for a file that keeps text as text. Empty for the box of a missing character, and for right-to-left
    /// text, whose characters are not in reading order.
    pub says: String,
    /// Its start on the baseline.
    pub origin: Vec2,
    /// One em along the baseline.
    pub x: Vec2,
    /// One em up.
    pub y: Vec2,
}

impl PlacedGlyph {
    /// Where a point of its [`Glyph`](super::fonts::Glyph) is drawn.
    pub fn at(&self, p: Vec2) -> Vec2 {
        self.origin + self.x * (p.x / 1000.0) + self.y * (p.y / 1000.0)
    }

    /// Its closed outlines where they are drawn.
    pub fn outlines(&self) -> Vec<Vec<Vec2>> {
        self.face.glyph(self.id).outlines.iter().map(|o| o.iter().map(|p| self.at(*p)).collect()).collect()
    }

    /// The four corners of the box its outlines take, turned with it; `None` when it draws nothing.
    pub fn corners(&self) -> Option<[Vec2; 4]> {
        let b = self.face.glyph(self.id).bounds;
        (!b.is_empty()).then(|| b.corners().map(|p| self.at(p)))
    }
}

impl Shaped {
    /// Move every point by `to`, which must keep straight lines straight.
    pub fn map(&mut self, to: impl Fn(Vec2) -> Vec2) {
        for g in &mut self.glyphs {
            let origin = to(g.origin);
            (g.x, g.y, g.origin) = (to(g.origin + g.x) - origin, to(g.origin + g.y) - origin, origin);
        }
        for p in self.strokes.iter_mut().flatten() {
            *p = to(*p);
        }
    }

    /// The lowest and highest drawn point; `None` when nothing is drawn.
    pub(super) fn ink(&self) -> Option<(f64, f64)> {
        let mut b = Bounds2::from_points(self.strokes.iter().flatten().copied());
        for p in self.glyphs.iter().flat_map(PlacedGlyph::outlines).flatten() {
            b.add(p);
        }
        (!b.is_empty()).then_some((b.min.y, b.max.y))
    }
}

/// A character as typed, and whether it is underlined and overlined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Typed {
    pub c: char,
    pub under: bool,
    pub over: bool,
}

/// The characters of `text`, its codes read: `%%d` degree, `%%p` plus or minus, `%%c` diameter, `%%%` percent, `%%` and up
/// to three digits a character by number, `\U+` and four hex digits a Unicode character; `%%u` and `%%o` start and end
/// underlining and overlining.
pub(super) fn typed(text: &str) -> Vec<Typed> {
    let (mut under, mut over) = (false, false);
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let mut say = |c| out.push(Typed { c, under, over });
        if let Some((c, after)) = unicode_code(rest) {
            say(c);
            rest = after;
            continue;
        }
        let Some(code) = rest.strip_prefix("%%") else {
            say(c);
            rest = rest.get(c.len_utf8()..).unwrap_or_default();
            continue;
        };
        let digits = code.bytes().take(3).take_while(u8::is_ascii_digit).count();
        let mut taken = 1;
        match code.chars().next().map(|c| c.to_ascii_lowercase()) {
            Some('d') => say('°'),
            Some('p') => say('±'),
            Some('c') => say('⌀'),
            Some('%') => say('%'),
            Some('u') => under = !under,
            Some('o') => over = !over,
            _ if digits > 0 => {
                let number = code.get(..digits).and_then(|n| n.parse().ok()).unwrap_or(32);
                say(char::from_u32(number).unwrap_or('?'));
                taken = digits;
            }
            _ => {
                say('%');
                rest = rest.get(1..).unwrap_or_default();
                continue;
            }
        }
        rest = code.get(taken..).unwrap_or_default();
    }
    out
}

/// The character of a `\U+XXXX` at the start of `s`, and what follows it.
fn unicode_code(s: &str) -> Option<(char, &str)> {
    let s = s.strip_prefix("\\U+").or_else(|| s.strip_prefix("\\u+"))?;
    let hex = s.get(..4).filter(|h| h.bytes().all(|b| b.is_ascii_hexdigit()))?;
    Some((char::from_u32(u32::from_str_radix(hex, 16).ok()?)?, s.get(4..)?))
}

/// Characters that read as `c` on a drawing, best first: many fonts lack the diameter sign.
fn reads_as(c: char) -> &'static [char] {
    match c {
        '⌀' => &['∅', 'Ø'],
        '∅' => &['⌀', 'Ø'],
        _ => &[],
    }
}

/// Whether `c` shows nothing and takes no room: a mark for joining or for the direction of text.
fn is_hidden(c: char) -> bool {
    matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' | '\u{061C}' | '\u{FEFF}')
}

/// Whether `c` is an East Asian character drawn in a square cell.
fn is_square(c: char) -> bool {
    matches!(u32::from(c), 0x1100..=0x115F | 0x2E80..=0x303E | 0x3041..=0x4DBF | 0x4E00..=0xA4CF | 0xAC00..=0xD7A3
        | 0xF900..=0xFAFF | 0xFE30..=0xFE4F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x20000..=0x3FFFD)
}

/// Whether `c` is drawn by its neighbours too (right-to-left scripts, Thai), so its line goes through the shaper.
fn needs_shaping(c: char) -> bool {
    let right_to_left = matches!(bidi_class(c), BidiClass::R | BidiClass::AL | BidiClass::RLE | BidiClass::RLO | BidiClass::RLI);
    right_to_left || matches!(c, '\u{0E00}'..='\u{0E7F}')
}

/// What draws a character.
#[derive(Clone)]
enum Drawn {
    /// The built-in font's strokes.
    Lines(&'static str),
    /// An SHX font's strokes.
    Shx(Arc<Letter>),
    /// A face's glyph, as this character (a space: it says nothing).
    Glyph(Face, u32, char),
    /// The built-in font's box for what no font has.
    Missing,
    Space,
}

/// How a line is set.
#[derive(Clone, Copy)]
pub(super) struct Set {
    pub height: f64,
    pub width_factor: f64,
    /// How far a point moves right for each unit it is above the baseline.
    pub slant: f64,
}

impl Set {
    /// What a text says, with what cannot be drawn put right: a height above nothing, a width that is a number.
    pub(super) fn new(height: f64, width_factor: f64, oblique: f64) -> Set {
        Set {
            height: if height.is_finite() && height > 0.0 { height } else { 1.0 },
            width_factor: if width_factor.is_finite() && width_factor.abs() > 1e-6 { width_factor } else { 1.0 },
            slant: if oblique.is_finite() { oblique.tan().clamp(-10.0, 10.0) } else { 0.0 },
        }
    }
}

/// A line being set: where the next character goes, and what is drawn so far.
struct Line<'a> {
    fonts: &'a Fonts,
    /// The text's own font when it is a font file's. Without it the built-in one draws, after `shx`.
    font: Option<&'a Face>,
    shx: Option<&'a ShxFont>,
    set: Set,
    out: Shaped,
    x: f64,
    /// Where each character starts and ends, and whether it is underlined and overlined.
    spans: Vec<(f64, f64, bool, bool)>,
    /// Whether the last character left the built-in font's gap after it.
    gap: bool,
}

/// `text` in `font` (`None`: the built-in one), from x = 0 on the baseline y = 0. The built-in font draws what an SHX font lacks. The line runs left to right, with
/// right-to-left words in it the other way, and characters that depend on their neighbours joined.
pub(super) fn set_line(fonts: &Fonts, font: Option<&Font>, text: &str, set: Set) -> Shaped {
    let chars = typed(text);
    let (font, shx) = match font {
        Some(Font::File(face)) => (Some(face), None),
        Some(Font::Shx(shx)) => (None, Some(shx)),
        None => (None, None),
    };
    let mut line = Line { fonts, font, shx, set, out: Shaped::default(), x: 0.0, spans: Vec::with_capacity(chars.len()), gap: false };
    if chars.iter().any(|t| needs_shaping(t.c)) {
        line.shaped(&chars);
    } else {
        for t in &chars {
            line.push(*t);
        }
    }
    line.finish()
}

impl Line<'_> {
    /// What draws `c`: its own font, a character of that font that reads the same, another font, the built-in font, and
    /// for what none of them has its own font's box.
    fn drawn(&self, c: char) -> Drawn {
        if let Some(letter) = self.shx.and_then(|f| f.letter(c)) {
            return Drawn::Shx(letter);
        }
        if c.is_whitespace() {
            return self.font.and_then(|f| Some(Drawn::Glyph(f.clone(), f.glyph_of(c).or_else(|| f.glyph_of(' '))?, ' '))).unwrap_or(Drawn::Space);
        }
        let lines = line_font::glyph(c).map(|(_, strokes)| Drawn::Lines(strokes));
        let Some(font) = self.font else {
            return lines.or_else(|| self.stand_in(c)).unwrap_or(Drawn::Missing);
        };
        let own = std::iter::once(&c).chain(reads_as(c)).find_map(|c| Some(Drawn::Glyph(font.clone(), font.glyph_of(*c)?, *c)));
        own.or_else(|| self.stand_in(c)).or(lines).unwrap_or_else(|| Drawn::Glyph(font.clone(), 0, ' '))
    }

    fn stand_in(&self, c: char) -> Option<Drawn> {
        let f = self.fonts.with_char(c)?;
        let id = f.glyph_of(c)?;
        Some(Drawn::Glyph(f, id, c))
    }

    fn push(&mut self, t: Typed) {
        if !is_hidden(t.c) {
            let drawn = self.drawn(t.c);
            self.draw(&drawn, t);
        }
    }

    /// Draw `t` as `drawn` and move on.
    fn draw(&mut self, drawn: &Drawn, t: Typed) {
        let Set { height, width_factor, slant } = self.set;
        let unit = height / CAP;
        let at = |x: f64, gx: f64, gy: f64| Vec2::new(x + gx * unit * width_factor + gy * unit * slant, gy * unit);
        let mut wide = line_font::glyph(t.c).map_or(if t.c.is_whitespace() { 2.4 } else { 4.0 }, |(w, _)| w) + GAP;
        self.gap = true;
        match drawn {
            Drawn::Lines(strokes) => {
                for s in line_font::strokes(strokes) {
                    self.out.strokes.push(s.iter().map(|(gx, gy)| at(self.x, *gx, *gy)).collect());
                }
            }
            Drawn::Missing => {
                let corners = [(0.0, 0.0), (4.0, 0.0), (4.0, CAP), (0.0, CAP), (0.0, 0.0)];
                self.out.strokes.push(corners.map(|(gx, gy)| at(self.x, gx, gy)).to_vec());
                wide = 4.0 + GAP;
            }
            Drawn::Space => {}
            Drawn::Shx(letter) => {
                for s in &letter.strokes {
                    let to = |p: &Vec2| Vec2::new(self.x + p.x * height * width_factor + p.y * height * slant, p.y * height);
                    self.out.strokes.push(s.iter().map(to).collect());
                }
                self.step(letter.advance * height * width_factor, t);
                self.gap = false;
                return;
            }
            Drawn::Glyph(face, id, shown) => {
                // Among the built-in font's letters a square character fills its cell from the baseline to the text's
                // height; any other is as tall as the text by its capitals.
                let square = self.font.is_none() && is_square(t.c);
                let (em, up) = if square { (height, SQUARE_DESCENT * height) } else { (1000.0 * height / face.cap(), 0.0) };
                let says = if shown.is_whitespace() { String::new() } else { shown.to_string() };
                self.place(face, *id, says, em, Vec2::new(0.0, up));
                self.step(face.glyph(*id).advance / 1000.0 * em * width_factor, t);
                self.gap = false;
                return;
            }
        }
        self.step(wide / CAP * height * width_factor, t);
    }

    fn step(&mut self, by: f64, t: Typed) {
        self.spans.push((self.x, self.x + by, t.under, t.over));
        self.x += by;
    }

    /// Put a glyph `off` from the pen, its em `em` tall.
    fn place(&mut self, face: &Face, id: u32, says: String, em: f64, off: Vec2) {
        if face.glyph(id).outlines.is_empty() && says.is_empty() {
            return;
        }
        self.out.glyphs.push(PlacedGlyph {
            face: face.clone(),
            id,
            says,
            origin: Vec2::new(self.x + off.x + off.y * self.set.slant, off.y),
            x: Vec2::new(em * self.set.width_factor, 0.0),
            y: Vec2::new(em * self.set.slant, em),
        });
    }

    /// Set characters that depend on their neighbours: runs of one direction in the order they are read, and in each the
    /// stretches one font draws.
    fn shaped(&mut self, chars: &[Typed]) {
        let text: String = chars.iter().map(|t| t.c).collect();
        let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).chain([text.len()]).collect();
        let number = |byte: usize| starts.partition_point(|s| *s < byte);
        // A drawing's line runs left to right whatever its first letter.
        let bidi = BidiInfo::new(&text, Some(Level::ltr()));
        for paragraph in &bidi.paragraphs {
            let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
            for run in runs {
                let back = levels.get(run.start).is_some_and(Level::is_rtl);
                let mut parts = self.parts(chars, number(run.start)..number(run.end));
                if back {
                    parts.reverse();
                }
                for (face, part) in parts {
                    let mut each: Vec<Typed> = chars.get(part.clone()).unwrap_or_default().to_vec();
                    match face {
                        Some(face) => {
                            let bytes = starts.get(part.start).copied().unwrap_or(0)..starts.get(part.end).copied().unwrap_or(text.len());
                            self.run(&face, &text, bytes, back, &|byte| chars.get(number(byte)).copied());
                        }
                        None => {
                            if back {
                                each.reverse();
                                each.iter_mut().for_each(|t| t.c = mirrored(t.c));
                            }
                            each.into_iter().for_each(|t| self.push(t));
                        }
                    }
                }
            }
        }
    }

    /// `run` in stretches each drawn by one face, or by the built-in font (`None`). A hidden or joining character stays
    /// with the one before it.
    fn parts(&self, chars: &[Typed], run: Range<usize>) -> Vec<(Option<Face>, Range<usize>)> {
        let mut parts: Vec<(Option<Face>, Range<usize>)> = Vec::new();
        for i in run {
            let Some(c) = chars.get(i).map(|t| t.c) else { continue };
            let before = parts.last().and_then(|(f, _)| f.clone());
            let mark = is_hidden(c) || is_mark(c);
            let has = |f: &Face| f.glyph_of(c).is_some();
            let face = match (before, self.font) {
                (Some(f), _) if mark => Some(f),
                (_, Some(own)) if c.is_whitespace() || has(own) => Some(own.clone()),
                (_, None) if c.is_whitespace() || line_font::glyph(c).is_some() || self.shx.is_some_and(|f| f.letter(c).is_some()) => None,
                (Some(f), _) if has(&f) => Some(f),
                _ => match self.drawn(c) {
                    Drawn::Glyph(f, _, shown) if shown == c => Some(f),
                    _ => None,
                },
            };
            match parts.last_mut() {
                Some((f, r)) if *f == face => r.end = i + 1,
                _ => parts.push((face, i..i + 1)),
            }
        }
        parts
    }

    /// Shape `bytes` of `text` in one face and one direction.
    fn run(&mut self, face: &Face, text: &str, bytes: Range<usize>, back: bool, typed: &dyn Fn(usize) -> Option<Typed>) {
        let Some(font) = face.data().harfrust() else { return };
        let data = ShaperData::new(&font);
        let shaper = data.shaper(&font).build();
        let input = RunInput {
            text: text.get(bytes.clone()).unwrap_or_default(),
            source_start: bytes.start,
            pre_context: "",
            post_context: "",
            direction: if back { Direction::RightToLeft } else { Direction::LeftToRight },
            language: None,
            features: &[],
            character_clusters: false,
            uppercase: false,
        };
        // A line too long to count is refused by the shaper, and draws nothing.
        let shaped = shape_run(&shaper, &input, |c| c, |s, d, script, language, f| Arc::new(ShapePlan::new(s, d, script, language, f)));
        let shaped = shaped.unwrap_or_default();
        let em = 1000.0 * self.set.height / face.cap();
        let unit = em / f64::from(shaper.units_per_em().max(1));
        let byte = |cluster: u32| usize::try_from(cluster).unwrap_or(usize::MAX);
        for (i, g) in shaped.iter().enumerate() {
            let from = byte(g.cluster);
            let first = i.checked_sub(1).and_then(|p| shaped.get(p)).is_none_or(|p| p.cluster != g.cluster);
            let says = if back || !first {
                String::new()
            } else {
                let to = shaped.iter().skip(i).find(|n| n.cluster != g.cluster).map_or(bytes.end, |n| byte(n.cluster));
                text.get(from..to).unwrap_or_default().trim().to_string()
            };
            let off = Vec2::new(f64::from(g.x_offset) * unit * self.set.width_factor, f64::from(g.y_offset) * unit);
            self.place(face, g.glyph_id, says, em, off);
            let t = typed(from).unwrap_or(Typed { c: ' ', under: false, over: false });
            self.step(f64::from(g.x_advance) * unit * self.set.width_factor, t);
            self.gap = false;
        }
    }

    /// The line, with its underlines and overlines.
    fn finish(mut self) -> Shaped {
        let Set { height, width_factor, .. } = self.set;
        // The built-in font's gap after the last character is not part of a line in it.
        let end = if self.gap && self.font.is_none() && self.shx.is_none() { (self.x - GAP / CAP * height * width_factor).max(0.0) } else { self.x };
        for (y, on) in [(-0.2, (|s| s.2) as fn(&(f64, f64, bool, bool)) -> bool), (1.2, |s| s.3)] {
            for part in self.spans.chunk_by(|a, b| on(a) == on(b)).filter(|p| p.first().is_some_and(on)) {
                if let (Some(a), Some(b)) = (part.first(), part.last()) {
                    self.out.strokes.push(vec![Vec2::new(a.0, y * height), Vec2::new(b.1.min(end), y * height)]);
                }
            }
        }
        self.out.width = end;
        self.out
    }
}

/// Whether `c` is drawn on the character before it.
fn is_mark(c: char) -> bool {
    bidi_class(c) == BidiClass::NSM
}

/// A bracket as it faces in right-to-left text.
fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        '‹' => '›',
        '›' => '‹',
        '≤' => '≥',
        '≥' => '≤',
        c => c,
    }
}
