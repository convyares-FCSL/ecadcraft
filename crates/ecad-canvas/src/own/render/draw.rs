// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Turning shapes into marks.

use super::areas::{self, FillRule, WideLine};
use super::dashes::{Dashes, Layout};
use super::{DisplayList, Kind, MAX_TRANSPARENCY, Mark, Options, Placed, PlotText, Room, glyphs};
use crate::own::doc::color::{Color, Ground, Rgb};
use crate::own::doc::{
    Common, DOT, Drawing, Entity, EntityKind, FillPattern, Handle, Insert, Layer, Linetype, Lineweight, LwPolyline, MAX_BLOCK_DEPTH, Transparency,
    fill_dots, fill_lines,
};
use crate::own::doc::{HAlign, Picture, Text, VAlign};
use crate::own::geom::{Bounds2, Mat3, Polyline, Vec2, Vec3};
use crate::own::text::{Detail, Fonts, PlacedGlyph, drawn, place};

/// How much shapes on a locked layer are faded on the screen, in percent.
const LOCKED_FADE: u8 = 50;

/// The thickness of a line set to the default, in millimetres, when the drawing does not say.
const DEFAULT_LINEWEIGHT: f32 = 0.25;

pub(super) fn draw<'a>(d: &Drawing, shapes: impl IntoIterator<Item = &'a Entity>, options: &Options) -> DisplayList {
    let mut b = Builder { d, options, fonts: Fonts::shared(), list: DisplayList::default(), room: Room::new(), pass: Pass::Rest };
    let page = Place {
        to_page: Mat3::IDENTITY,
        color: Color::Index(7),
        layer: "0",
        lineweight: Lineweight::Default,
        linetype: "Continuous",
        transparency: 0,
        ltscale: 1.0,
        depth: 0,
    };
    let shapes: Vec<&Entity> = shapes.into_iter().collect();
    b.pass = Pass::Pictures;
    let pictures = shapes.iter().filter(|e| matches!(e.kind, EntityKind::Picture(_)));
    pictures.take_while(|_| !options.cancelled()).for_each(|e| b.entity(&page, e.handle, e));
    b.pass = Pass::Rest;
    let filled = |e: &Entity| e.kind.fill().is_some_and(|f| !f.in_place);
    if shapes.iter().any(|e| filled(e)) || d.blocks.values().any(|block| block.entities.iter().any(|e| filled(e))) {
        b.pass = Pass::Fills;
        shapes.iter().take_while(|_| !options.cancelled()).for_each(|e| b.entity(&page, e.handle, e));
        b.pass = Pass::Rest;
        b.room.in_blocks = Room::new().in_blocks;
    }
    shapes.iter().take_while(|_| !options.cancelled()).for_each(|e| b.entity(&page, e.handle, e));
    b.list.undashed = b.room.undashed;
    b.list.truncated |= b.room.undashed > 0;
    b.list
}

/// Where a shape stands: on the page, or in a placed block, whose look is what "by block" means in it.
#[derive(Clone, Copy)]
struct Place<'a> {
    to_page: Mat3,
    color: Color,
    /// The layer that layer 0 stands for.
    layer: &'a str,
    lineweight: Lineweight,
    linetype: &'a str,
    transparency: u8,
    /// The line type scale of the blocks it is in.
    ltscale: f64,
    /// How many blocks it is in.
    depth: usize,
}

/// A colour to draw with.
#[derive(Clone, Copy)]
struct Ink {
    rgb: Rgb,
    ground: Ground,
}

/// How a shape looks, its "by layer" and "by block" worked out.
#[derive(Clone, Copy)]
struct Look<'a> {
    handle: Handle,
    layer: Option<u32>,
    ink: Ink,
    lw: f32,
    /// Its line type, unless it is solid.
    dashes: Option<Dashes<'a>>,
    transparency: u8,
    to_page: Mat3,
}

struct Builder<'a> {
    d: &'a Drawing,
    options: &'a Options,
    fonts: &'static Fonts,
    list: DisplayList,
    room: Room,
    pass: Pass,
}

/// What is being drawn: each lies under the ones after it. A fill in place is drawn with the rest.
#[derive(Clone, Copy, PartialEq)]
enum Pass {
    Pictures,
    Fills,
    Rest,
}

/// The height of a lost picture's name, in millimetres, where the picture leaves room for it.
const LOST_NAME: f64 = 2.5;

/// A length on the page in the units of a block placed with `m`.
fn within(m: &Mat3, length: f64) -> f64 {
    length / m.scale_factor().max(1e-12)
}

impl<'a> Builder<'a> {
    /// The layer a shape in `at` is on: its name, its place in the table, and its entry.
    fn layer<'e: 'p, 'p>(&self, at: &Place<'p>, c: &'e Common) -> (&'p str, Option<(u32, &'a Layer)>) {
        let name = if c.layer == "0" { at.layer } else { c.layer.as_str() };
        let entry = self.d.layers.iter().position(|l| l.name.eq_ignore_ascii_case(name));
        (name, entry.and_then(|i| Some((u32::try_from(i).ok()?, self.d.layers.get(i)?))))
    }

    fn entity(&mut self, at: &Place<'_>, handle: Handle, e: &Entity) {
        if self.room.points == 0 {
            self.list.truncated = true;
            return;
        }
        let c = &e.common;
        let (layer_name, entry) = self.layer(at, c);
        let (index, layer) = (entry.map(|(i, _)| i), entry.map(|(_, l)| l));
        if !c.visible || layer.is_some_and(|l| !l.visible() || (self.options.printing && !l.plot)) {
            return;
        }
        let resolved = |c: Color| match c {
            Color::ByLayer => layer.map_or(Color::Index(7), |l| l.color),
            Color::ByBlock => at.color,
            own => own,
        };
        let color = resolved(c.color);
        let fill = e.kind.fill();
        if self.pass == Pass::Fills && fill.is_none_or(|f| f.in_place) && !matches!(e.kind, EntityKind::Insert(_)) {
            return;
        }
        let lineweight = match c.lineweight {
            Lineweight::ByLayer => layer.map_or(Lineweight::Default, |l| l.lineweight),
            Lineweight::ByBlock => at.lineweight,
            own => own,
        };
        let linetype = match c.linetype.as_str() {
            n if n.eq_ignore_ascii_case("bylayer") => layer.map_or("Continuous", |l| l.linetype.as_str()),
            n if n.eq_ignore_ascii_case("byblock") => at.linetype,
            own => own,
        };
        let own_transparency = match c.transparency {
            _ if !self.options.transparency => 0,
            Transparency::Percent(p) => p.min(MAX_TRANSPARENCY),
            Transparency::ByBlock => at.transparency,
            Transparency::ByLayer => layer.map_or(0, |l| l.transparency.min(MAX_TRANSPARENCY)),
        };
        if let EntityKind::Insert(i) = &e.kind {
            let scale = if c.ltscale.is_finite() && c.ltscale > 0.0 { c.ltscale } else { 1.0 };
            let inside = Place {
                color,
                layer: layer_name,
                lineweight,
                linetype,
                transparency: own_transparency,
                ltscale: at.ltscale * scale,
                depth: at.depth + 1,
                to_page: at.to_page,
            };
            self.insert(inside, handle, i);
            return;
        }
        let faded = self.options.on_screen && layer.is_some_and(|l| l.locked);
        let linetype = self.d.linetype(linetype).filter(|l| self.options.linetypes && !l.pattern.is_empty());
        let look = Look {
            handle,
            layer: index,
            ink: self.ink(color),
            lw: if self.options.lineweights { self.millimetres(lineweight) } else { 0.0 },
            dashes: linetype.map(|linetype: &Linetype| Dashes {
                linetype,
                scale: self.d.header.f64("LTSCALE", 1.0) * c.ltscale * at.ltscale,
                smallest: within(&at.to_page, self.options.min_dash),
            }),
            transparency: if faded { own_transparency.max(LOCKED_FADE) } else { own_transparency },
            to_page: at.to_page,
        };
        if let Some(f) = fill.filter(|f| f.in_place != (self.pass == Pass::Fills)) {
            self.fill(&Look { ink: self.fill_ink(f.pattern, resolved(f.color)), dashes: None, ..look }, &e.kind, f.pattern);
        }
        if self.pass != Pass::Fills {
            self.shape(&look, &e.kind);
        }
    }

    /// What a fill is drawn with. Printed black, one colour becomes its grey, so text over it stays readable.
    fn fill_ink(&self, pattern: FillPattern, c: Color) -> Ink {
        let ink = self.ink(c);
        match c {
            Color::Index(7) | Color::ByLayer | Color::ByBlock => ink,
            c if self.options.mono && pattern == FillPattern::Solid => {
                let grey = (c.resolve(c, c).luma() * 255.0).round().clamp(0.0, 255.0) as u8;
                Ink { rgb: Rgb(grey, grey, grey), ground: Ground::Same }
            }
            _ => ink,
        }
    }

    fn fill(&mut self, look: &Look<'_>, kind: &EntityKind, pattern: FillPattern) {
        let outline = kind.fill_outline(within(&look.to_page, self.options.tolerance));
        let drawn = match pattern {
            FillPattern::Solid => areas::filled(&[outline], FillRule::EvenOdd).map(|area| self.mark(look, Kind::Tris, 0.0, &area)),
            FillPattern::Lines { spacing } => fill_lines(&outline, spacing).map(|lines| lines.iter().for_each(|l| self.line(look, l))),
            FillPattern::Dots { spacing } => fill_dots(&outline, spacing).map(|dots| {
                let corner = |i: usize| Vec2::from_angle(i as f64 * std::f64::consts::FRAC_PI_3) * (DOT / 2.0);
                let dot = |p: &Vec2| (0..6).flat_map(|i| [Vec2::ZERO, corner(i), corner(i + 1)]).map(|c| *p + c).collect::<Vec<_>>();
                self.mark(look, Kind::Tris, 0.0, &dots.iter().flat_map(dot).collect::<Vec<_>>());
            }),
        };
        self.list.truncated |= drawn.is_none();
    }

    fn insert(&mut self, at: Place<'_>, handle: Handle, i: &Insert) {
        let Some(block) = self.d.block(&i.block).filter(|_| at.depth <= MAX_BLOCK_DEPTH) else { return };
        let to_page = at.to_page.then_before(i.transform(block.base.xy()));
        for e in block.entities.iter() {
            let Some(left) = self.room.in_blocks.checked_sub(1).filter(|_| !self.options.cancelled()) else {
                self.list.truncated = true;
                return;
            };
            self.room.in_blocks = left;
            self.entity(&Place { to_page, ..at }, handle, e);
        }
    }

    fn ink(&self, c: Color) -> Ink {
        // A layer or block that is itself "by layer" has the standard colour.
        let ground = Ground::of(c);
        match c {
            Color::True(rgb) => Ink { rgb, ground: Ground::Same },
            _ if self.options.mono => Ink { rgb: Rgb::BLACK, ground: Ground::Same },
            c => Ink { rgb: c.resolve(Color::Index(7), Color::Index(7)), ground },
        }
    }

    fn millimetres(&self, w: Lineweight) -> f32 {
        match w {
            Lineweight::Mm100(v) => f32::from(v) / 100.0,
            _ => match self.d.header.i64("LWDEFAULT", 25) {
                v @ 0..=211 => v as f32 / 100.0,
                _ => DEFAULT_LINEWEIGHT,
            },
        }
    }

    fn shape(&mut self, look: &Look<'_>, kind: &EntityKind) {
        let tolerance = within(&look.to_page, self.options.tolerance);
        match kind {
            EntityKind::Line(l) => self.stroke(look, &[l.a.xy(), l.b.xy()], Layout::Open),
            EntityKind::Arc(_) => {
                for prim in kind.prims() {
                    if let crate::own::doc::Prim::Seg(s) = prim {
                        let mut pts = Vec::new();
                        s.tessellate(tolerance, &mut pts);
                        self.stroke(look, &pts, Layout::Open);
                    }
                }
            }
            EntityKind::Circle(c) => {
                let mut pts = Vec::new();
                crate::own::geom::Circle::new(c.center.xy(), c.radius).tessellate(tolerance, &mut pts);
                self.stroke(look, &pts, Layout::Closed);
            }
            EntityKind::Point(p) => self.mark(look, Kind::Point, 0.0, &[p.p.xy()]),
            EntityKind::LwPolyline(p) => self.polyline(look, p, tolerance),
            EntityKind::Text(_) | EntityKind::Paragraph(_) => {
                let Some(t) = drawn(self.fonts, self.d, kind) else { return };
                let placed = place(self.fonts, self.d, &t);
                for s in &placed.shaped.strokes {
                    self.line(look, s);
                }
                for g in placed.shaped.glyphs {
                    self.glyph(look, g);
                }
            }
            EntityKind::Solid(s) => {
                let [a, b, d, c] = s.corners.map(Vec3::xy);
                self.mark(look, Kind::Tris, 0.0, &[a, b, c, a, c, d]);
            }
            EntityKind::Wipeout(w) => {
                let outlines: Vec<Vec<Vec2>> = w.outlines().map(|o| o.points(tolerance)).collect();
                match areas::filled(&outlines, FillRule::EvenOdd) {
                    Some(area) => self.mark(look, Kind::Mask, 0.0, &area),
                    None => self.list.truncated = true,
                }
                outlines.iter().filter(|_| w.line).for_each(|o| self.line(look, o));
            }
            EntityKind::Picture(p) if self.pass == Pass::Pictures => self.picture(look, p),
            EntityKind::Picture(_) => {}
            // Drawn by `insert`.
            EntityKind::Insert(_) => {}
        }
    }

    /// A picture, or the frame and the name of a lost one.
    fn picture(&mut self, look: &Look<'_>, p: &Picture) {
        let [a, b, c, d] = p.corners();
        let round = [a, b, c, d, a];
        let at = self.list.marks.len();
        if p.source.bytes.is_none() {
            self.mark(look, Kind::Polyline, look.lw, &round);
            let letters = p.name.chars().count().max(1) as f64;
            let height = LOST_NAME.min(p.size.y * 0.3).min(p.size.x * 1.4 / letters);
            let middle = p.center.to3(0.0);
            let name = Text {
                insert: middle,
                align_pt: Some(middle),
                height,
                value: p.name.clone(),
                rotation: p.rotation,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: HAlign::Center,
                valign: VAlign::Middle,
                backwards: false,
                upside_down: false,
            };
            return self.shape(look, &EntityKind::Text(name));
        }
        self.mark(look, Kind::Picture, 0.0, &round);
        if self.list.marks.len() > at
            && let Ok(mark) = u32::try_from(at)
        {
            self.list.pictures.push(Placed { mark, picture: p.clone() });
        }
    }

    fn polyline(&mut self, look: &Look<'_>, p: &LwPolyline, tolerance: f64) {
        let outline = Polyline { vertices: p.vertices.clone(), closed: p.closed };
        let has_width = p.const_width > 0.0 || p.vertices.iter().any(|v| v.start_width > 0.0 || v.end_width > 0.0);
        if has_width {
            // On the screen a band thinner than a pixel can fall between the pixels, so its middle is drawn as well.
            let middle = self.options.min_dash > 0.0 && !self.options.printing && look.transparency == 0;
            let band = match &look.dashes {
                Some(dashes) => areas::wide_dashed(p, tolerance, dashes, &mut self.room),
                None => WideLine { triangles: areas::wide(p, tolerance), middles: vec![outline.tessellate(tolerance)], dots: Vec::new() },
            };
            self.mark(look, Kind::Tris, 0.0, &band.triangles);
            for m in band.middles.iter().filter(|_| middle) {
                self.mark(look, Kind::Polyline, 0.0, m);
            }
            band.dots.iter().for_each(|d| self.line(look, d));
        } else if look.dashes.is_none() {
            self.line(look, &outline.tessellate(tolerance));
        } else {
            // The pattern starts again at every corner.
            for piece in outline.segments() {
                let mut pts = Vec::new();
                piece.tessellate(tolerance, &mut pts);
                self.stroke(look, &pts, Layout::Open);
            }
        }
    }

    /// A line in the shape's line type.
    fn stroke(&mut self, look: &Look<'_>, pts: &[Vec2], how: Layout) {
        match look.dashes.as_ref().and_then(|d| d.cut(pts, how, &mut self.room)) {
            Some(dashes) => dashes.iter().for_each(|d| self.line(look, d)),
            None => self.line(look, pts),
        }
    }

    /// A solid line, or a dot when it is one point.
    fn line(&mut self, look: &Look<'_>, pts: &[Vec2]) {
        match pts {
            [_] => self.mark(look, Kind::Point, 0.0, pts),
            _ => self.mark(look, Kind::Polyline, look.lw, pts),
        }
    }

    fn glyph(&mut self, look: &Look<'_>, g: PlacedGlyph) {
        let m = look.to_page;
        let g = PlacedGlyph { origin: m.apply(g.origin), x: m.apply_vec(g.x), y: m.apply_vec(g.y), ..g };
        let Some(corners) = g.corners() else { return };
        let seen = |view: &Bounds2| Bounds2::from_points(corners).intersects(view);
        if !self.options.view.as_ref().is_none_or(seen) {
            return;
        }
        // A printed character goes with the picture as itself: its mark is only the box it takes.
        let detail = if self.options.printing { Detail::Box } else { glyphs::detail(&g, self.options.min_dash / 2.0) };
        let area: Vec<Vec2> = glyphs::triangles(&g, detail).iter().map(|p| g.at(*p)).collect();
        let at = self.list.marks.len();
        self.mark(&Look { to_page: Mat3::IDENTITY, ..*look }, Kind::Tris, 0.0, &area);
        if self.options.printing
            && self.list.marks.len() > at
            && let Ok(mark) = u32::try_from(at)
        {
            self.list.texts.push(PlotText { mark, glyph: g });
        }
    }

    /// Adds a mark. A line of less than two points and an area of less than three are nothing.
    fn mark(&mut self, look: &Look<'_>, kind: Kind, lw: f32, pts: &[Vec2]) {
        let area = matches!(kind, Kind::Tris | Kind::Mask);
        let least = if area { 3 } else { 1 + usize::from(matches!(kind, Kind::Polyline | Kind::Picture)) };
        if pts.len() < least {
            return;
        }
        let list = &mut self.list;
        let to = if area { &mut list.tris } else { &mut list.verts };
        let (Some(left), Ok(start), Ok(len)) = (self.room.points.checked_sub(pts.len()), u32::try_from(to.len()), u32::try_from(pts.len())) else {
            self.room.points = 0;
            list.truncated = true;
            return;
        };
        self.room.points = left;
        for p in pts {
            let p = look.to_page.apply(*p);
            list.bounds.add(p);
            to.push(p);
        }
        let Ink { rgb: color, ground } = look.ink;
        list.marks.push(Mark { handle: look.handle, color, ground, lw, transparency: look.transparency, kind, start, len, layer: look.layer });
    }
}
