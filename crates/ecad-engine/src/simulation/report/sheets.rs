//! What the pages of the test results are put together from: texts as wide as they are drawn, broken at their words, rules, and the place where the
//! next thing stands. In paper millimetres, y upwards, as the report pages of the project ([`Draw`]).

use ecad_canvas::doc::{Drawing, HAlign, TextStyle};
use ecad_model::Document;
use ecad_model::look::{TextDraw, TextKind, TextMetrics};
use ecad_simulation::printed::{Run, strong};

use crate::pages::frame::FrameInput;
use crate::pages::generated::Draw;
use ecad_electrical::defaults::lines::LineWeights;

use crate::styles::draw::{DrawStyles, EngineMetrics};

/// The weights of the rules, in hundredths of a millimetre: a mark in the ground, a rule, a frame round something, a line of the graph, and one that is to be seen first.
pub(super) const FAINT: u16 = 5;
/// From one line of a text to the next, and how high a row of a table is at least, as parts of the text's height.
const LINE: f64 = 1.75;
const ROW: f64 = 2.3;
/// How much larger the title of a page is than the headings on it.
const TITLE: f64 = 1.75;
/// How far a fact is from its name at most.
const FACT: f64 = 34.0;

/// The text style of what is not strong: the tables' own family in its regular face. The other texts of a sheet are half bold, and nothing told
/// what matters from the rest.
const PLAIN: &str = "ECAD-TESTS";

/// Gives `d` the text styles of the pages.
pub(super) fn install(d: &mut Drawing, doc: &Document) {
    let styles = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    crate::styles::draw::install(d, doc);
    crate::locations::draw::add_linetype(doc, d);
    let font = styles.fonts_for(TextKind::Table).plain.clone();
    d.text_styles.push(TextStyle { name: PLAIN.to_string(), font, ..TextStyle::default() });
}

/// How a text is drawn, and the font it is measured in.
#[derive(Debug, Clone)]
pub(super) struct Type {
    pub(super) draw: TextDraw,
    font: String,
}

impl Type {
    pub(super) fn wide(&self, text: &str) -> f64 {
        let wide = EngineMetrics.width(&self.font, text, self.draw.mm);
        if wide.is_finite() && wide >= 0.0 { wide } else { ecad_electrical::pages::frames::wide(text, self.draw.mm) }
    }
}

/// The two weights of a size.
#[derive(Debug, Clone)]
pub(super) struct Size {
    pub(super) plain: Type,
    pub(super) strong: Type,
}

impl Size {
    pub(super) fn of(&self, is_strong: bool) -> &Type {
        if is_strong { &self.strong } else { &self.plain }
    }

    /// From one line to the next.
    pub(super) fn line(&self) -> f64 {
        self.plain.draw.mm * LINE
    }
}

/// Pages being filled from the top down.
pub(super) struct Sheets<'a> {
    doc: &'a Document,
    /// The weights of its lines.
    pub(super) weights: LineWeights,
    unit: f64,
    pub(super) left: f64,
    pub(super) right: f64,
    bottom: f64,
    top: f64,
    pub(super) body: Size,
    pub(super) heading: Size,
    pub(super) title: Size,
    /// How high a row of one line is.
    pub(super) row: f64,
    done: Vec<Draw>,
    page: Draw,
    /// Where the next thing begins.
    pub(super) y: f64,
}

impl<'a> Sheets<'a> {
    pub(super) fn new(doc: &'a Document, input: &FrameInput) -> Sheets<'a> {
        let styles = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
        let table = ecad_drawing_style::text::fonts::text_draw_of(&styles, TextKind::Table, input.unit);
        let header = ecad_drawing_style::text::fonts::text_draw_of(&styles, TextKind::TableHeading, input.unit);
        // What is strong is drawn as the heads of the tables are.
        let head = ecad_drawing_style::text::fonts::text_draw_of(&styles, TextKind::TableHeader, input.unit);
        let fonts = styles.fonts_for(TextKind::TableHeader);
        let of_head = if head.bold() { &fonts.bold } else { &fonts.regular };
        let of_table = &styles.fonts_for(TextKind::Table).plain;
        let size = |mm: f64| Size {
            plain: Type { draw: TextDraw { mm, style: PLAIN, weight: None }, font: of_table.clone() },
            strong: Type { draw: TextDraw { mm, ..head }, font: of_head.clone() },
        };
        let unit = ecad_model::document::sheet::unit_scale(input.unit);
        let (left, bottom, right, top) = ecad_electrical::pages::generated::area(input);
        let heading = size(header.mm.max(table.mm));
        Sheets {
            doc,
            weights: styles.lines,
            unit,
            left,
            right,
            bottom,
            top,
            body: size(table.mm),
            title: size(heading.plain.draw.mm * TITLE),
            heading,
            row: table.mm * ROW,
            done: Vec::new(),
            page: Draw::new(doc, unit, 0.0),
            y: top,
        }
    }

    /// How wide the pages are inside their frames.
    pub(super) fn wide(&self) -> f64 {
        self.right - self.left
    }

    /// Whether so much more has room on this page.
    pub(super) fn has(&self, high: f64) -> bool {
        self.y - high >= self.bottom
    }

    /// What is left of this page.
    pub(super) fn left_over(&self) -> f64 {
        self.y - self.bottom
    }

    /// The most that has room on a page.
    pub(super) fn most(&self) -> f64 {
        self.top - self.bottom
    }

    /// Goes on at the foot of the page, for something so high.
    pub(super) fn at_foot(&mut self, high: f64) {
        self.y = self.bottom + high;
    }

    pub(super) fn new_page(&mut self) {
        self.done.push(std::mem::replace(&mut self.page, Draw::new(self.doc, self.unit, 0.0)));
        self.y = self.top;
    }

    /// How many pages there are, with the one being filled.
    pub(super) fn count(&self) -> usize {
        self.done.len() + 1
    }

    pub(super) fn into_pages(mut self) -> Vec<Draw> {
        self.done.push(self.page);
        self.done
    }

    /// One line of text at `x`, its middle at `y`.
    pub(super) fn text(&mut self, [x, y]: [f64; 2], of: &Type, text: &str, align: HAlign) {
        self.page.text((x, y), of.draw, text, align, None, None);
    }

    pub(super) fn rule(&mut self, a: [f64; 2], b: [f64; 2], weight: u16) {
        self.page.rule((a[0], a[1]), (b[0], b[1]), weight);
    }

    pub(super) fn frame(&mut self, a: [f64; 2], b: [f64; 2], weight: u16) {
        self.page.rect((a[0], a[1]), (b[0], b[1]), weight, None);
    }

    /// A black bar from the corner `a` to the corner `b`.
    pub(super) fn bar(&mut self, a: [f64; 2], b: [f64; 2]) {
        self.page.bar((a[0], a[1]), (b[0], b[1]));
    }

    /// A dotted line, straight up or down: one that leads the eye and says nothing.
    pub(super) fn dots(&mut self, x: f64, [from, to]: [f64; 2]) {
        const EVERY: f64 = 1.0;
        let (mut y, end) = (from.min(to), from.max(to));
        while y < end {
            self.rule([x, y], [x, (y + EVERY / 6.0).min(end)], FAINT);
            y += EVERY;
        }
    }

    /// A line through `points`.
    pub(super) fn line(&mut self, points: &[[f64; 2]], weight: u16) {
        self.page.path(&points.iter().map(|p| (p[0], p[1])).collect::<Vec<_>>(), weight);
    }

    /// `words` in a frame that ends at `right` and `top`, with a tick, a cross or nothing before them; a cross has a heavy frame. How wide it is.
    pub(super) fn mark(&mut self, [right, top]: [f64; 2], words: &str, sign: Option<bool>) -> f64 {
        let of = self.heading.strong.clone();
        let (pad, high) = (of.draw.mm, of.draw.mm * 2.8);
        let before = if sign.is_some() { of.draw.mm * 1.4 } else { 0.0 };
        let wide = of.wide(words) + before + 2.0 * pad;
        let (left, y) = (right - wide, top - high / 2.0);
        self.frame([left, top], [right, top - high], if sign == Some(false) { self.weights.heavy } else { self.weights.thin });
        match sign {
            Some(true) => _ = self.tick([left + pad, y], of.draw.mm),
            Some(false) => _ = self.cross([left + pad, y], of.draw.mm),
            None => {}
        }
        self.text([left + pad + before, y], &of, words, HAlign::Left);
        wide
    }

    /// A fact by its name at `label`, in lines from `value` to `end`, all from the left edge.
    pub(super) fn fact(&mut self, [label, value, end]: [f64; 3], name: &str, is: &str) {
        // On a wide sheet the two stay near each other.
        let value = value.min(label + FACT);
        let size = self.body.clone();
        let y = self.y - self.row * 0.5;
        self.text([self.left + label, y], &size.plain, name, HAlign::Left);
        let lines = Sheets::lines(&size, &[strong(is)], end - value);
        self.write([self.left + value, y], &size, &lines);
        self.y -= self.row * 0.95 + size.line() * (lines.len().max(1) - 1) as f64;
    }

    /// A dashed line, straight up or down.
    pub(super) fn dashes(&mut self, x: f64, [from, to]: [f64; 2], weight: u16) {
        const DASH: f64 = 1.2;
        let mut y = from.min(to);
        while y < from.max(to) {
            self.rule([x, y], [x, (y + DASH).min(from.max(to))], weight);
            y += 2.0 * DASH;
        }
    }

    /// `text` in lines no wider than `wide`: broken at its spaces, and a word that is wider alone where the line is full.
    pub(super) fn lines(size: &Size, text: &[Run], wide: f64) -> Vec<Vec<Run>> {
        let mut out: Vec<Vec<Run>> = vec![Vec::new()];
        let mut x = 0.0;
        for (text, is_strong) in text {
            let of = size.of(*is_strong);
            for part in text.split_inclusive(' ') {
                let mut rest = part.to_string();
                if x > 0.0 && x + of.wide(rest.trim_end()) > wide {
                    out.push(Vec::new());
                    x = 0.0;
                }
                while of.wide(rest.trim_end()) > wide && rest.trim_end().chars().count() > 1 {
                    let ends = rest.char_indices().map(|(at, c)| at + c.len_utf8());
                    let most = ends.take_while(|end| rest.get(..*end).is_some_and(|head| of.wide(head) <= wide)).last();
                    // One letter at least.
                    let at = most.or_else(|| rest.chars().next().map(char::len_utf8)).unwrap_or(rest.len());
                    let tail = rest.split_off(at);
                    if let Some(line) = out.last_mut() {
                        line.push((rest, *is_strong));
                    }
                    out.push(Vec::new());
                    rest = tail;
                }
                x += of.wide(&rest);
                match out.last_mut().map(|line| (line.last_mut().filter(|last| last.1 == *is_strong).map(|last| last.0.push_str(&rest)), line)) {
                    Some((None, line)) if !rest.is_empty() => line.push((rest, *is_strong)),
                    Some(_) | None => {}
                }
            }
        }
        out.retain(|line| !line.is_empty());
        out
    }

    /// Writes `lines` from `x` on, the middle of the first at `y`.
    pub(super) fn write(&mut self, [x, y]: [f64; 2], size: &Size, lines: &[Vec<Run>]) {
        for (i, line) in lines.iter().enumerate() {
            let mut x = x;
            for (text, is_strong) in line {
                let of = size.of(*is_strong);
                self.text([x, y - i as f64 * size.line()], of, text.trim_end(), HAlign::Left);
                x += of.wide(text);
            }
        }
    }

    /// A tick with its middle at `y`, from `x` on, for a text so high. How wide it is with the gap after it.
    pub(super) fn tick(&mut self, [x, y]: [f64; 2], high: f64) -> f64 {
        let (h, weight) = (high / 2.0, if high > 2.5 { 40 } else { self.weights.thin });
        self.rule([x, y - h * 0.1], [x + h * 0.6, y - h * 0.9], weight);
        self.rule([x + h * 0.6, y - h * 0.9], [x + h * 1.8, y + h], weight);
        high * 1.4
    }

    /// A cross, as [`Sheets::tick`].
    pub(super) fn cross(&mut self, [x, y]: [f64; 2], high: f64) -> f64 {
        let (h, weight) = (high / 2.0, if high > 2.5 { 50 } else { 35 });
        self.rule([x, y - h * 0.85], [x + h * 1.7, y + h * 0.85], weight);
        self.rule([x, y + h * 0.85], [x + h * 1.7, y - h * 0.85], weight);
        high * 1.4
    }
}
