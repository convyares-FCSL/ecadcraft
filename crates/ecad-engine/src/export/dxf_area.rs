//! A blank area in a DXF file, written and read back.
//!
//! # Semantics
//! - DXF has a wipeout for it: a picture without a file, cut to one outline of straight pieces. Curves are followed to
//!   within [`TOLERANCE`], and a hole is joined to the outside by a cut without width, so what is behind shows through.
//! - Whether wipeouts draw their outlines is one setting for the whole file. A file whose areas are all plain (straight,
//!   without holes, with their line) leaves it on. Any other turns it off, and there an area with a line is followed by its
//!   outlines as circles and polylines, their arcs round.
//! - In such a file a wipeout also carries the area as it is here, as data under our name, and is read from it. When the
//!   data no longer fits the wipeout, because another program changed one of them, or the area was too long to carry
//!   ([`MOST_DATA`]), it is read as the wipeout has it: it looks the same, in short straight pieces and with the cuts.

use craft_dxf::Tag as DxfTag;
use craft_dxf::model::write::{Drawing as Out, Format, fixed};
use craft_dxf::model::{self as m, Document, parse_handle, xdata};
use ecad_canvas::doc::{Common, Corner, Drawing, Entity, EntityKind, Outline, Wipeout};
use ecad_canvas::geom::{Bounds2, Circle, Vec2};

/// How far a straight piece may be from the curve it stands for, in millimetres.
pub(super) const TOLERANCE: f64 = 0.01;
/// The name our data has in the file.
const OURS: &str = "ECADCRAFT";
/// The most bytes of data an area carries; a DXF object holds 16 KB from all programs together.
const MOST_DATA: usize = 15_000;
/// How far apart two points that are the same may be after a file, in millimetres.
const SAME: f64 = 1e-6;

/// The blank areas of `d`, in the order a file has them: the blocks', then the page's.
fn areas(d: &Drawing) -> impl Iterator<Item = &Wipeout> {
    let blocks = d.blocks.values().flat_map(|b| b.entities.iter());
    blocks.chain(d.model.iter()).filter_map(|e| if let EntityKind::Wipeout(w) = &e.kind { Some(w) } else { None })
}

/// Whether a wipeout with its outline drawn is all of `w`.
fn is_plain(w: &Wipeout) -> bool {
    w.line && w.holes.is_empty() && w.boundary.is_straight()
}

/// How the areas of one file are written.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Areas {
    None,
    /// The wipeouts draw their own outlines.
    Plain,
    /// The wipeouts draw no outlines, and carry our data.
    Shaped,
}

impl Areas {
    pub(super) fn of(d: &Drawing) -> Areas {
        match (areas(d).next().is_some(), areas(d).all(is_plain)) {
            (false, _) => Areas::None,
            (true, true) => Areas::Plain,
            (true, false) => Areas::Shaped,
        }
    }

    /// The lines that follow `w`, which looks like `common`.
    pub(super) fn lines(self, w: &Wipeout, common: &Common) -> Vec<Entity> {
        let drawn = self == Areas::Shaped && w.line;
        w.outlines().filter(|_| drawn).map(|o| line_of(o, common)).collect()
    }

    /// What `out` declares and sets for them. `free` is a handle nothing has.
    pub(super) fn declare(self, d: &Drawing, out: &mut Out<'_>, free: u64) {
        if self == Areas::None {
            return;
        }
        out.raw_classes = class("WIPEOUT", "AcDbWipeout", (127, 1), areas(d).count(), out.format);
        if self == Areas::Shaped {
            out.raw_classes.extend(class("WIPEOUTVARIABLES", "AcDbWipeoutVariables", (0, 0), 1, out.format));
            out.raw_objects = vec![
                DxfTag::s(0, "WIPEOUTVARIABLES"),
                DxfTag::s(5, format!("{free:X}")),
                DxfTag::s(330, format!("{:X}", fixed::ROOT)),
                DxfTag::s(100, "AcDbWipeoutVariables"),
                DxfTag::i(70, 0),
            ];
            out.root_entries = vec![("ACAD_WIPEOUT_VARS".into(), free)];
        }
    }

    /// Gives each wipeout of `tags` its area as it is here.
    pub(super) fn carry(self, d: &Drawing, tags: &mut Vec<DxfTag>) {
        if self != Areas::Shaped {
            return;
        }
        register(tags);
        let mut out = Vec::with_capacity(tags.len());
        let mut areas = areas(d);
        let mut data: Vec<DxfTag> = Vec::new();
        for t in tags.drain(..) {
            if t.code == 0 {
                out.append(&mut data);
                if t.str_ref() == Some("WIPEOUT") {
                    data = areas.next().map(data_of).unwrap_or_default();
                }
            }
            out.push(t);
        }
        *tags = out;
    }
}

/// What a program needs to know about a kind of object before it reads one: DXF has these as additions, which a file
/// declares, with how many it holds.
fn class(name: &str, class: &str, (flags, drawn): (i64, i64), count: usize, format: Format) -> Vec<DxfTag> {
    let mut out = vec![DxfTag::s(0, "CLASS"), DxfTag::s(1, name), DxfTag::s(2, class), DxfTag::s(3, "ObjectDBX Classes"), DxfTag::i(90, flags)];
    if format >= Format::R2004 {
        out.push(DxfTag::i(91, i64::try_from(count).unwrap_or(0)));
    }
    out.extend([DxfTag::i(280, 0), DxfTag::i(281, drawn)]);
    out
}

/// Lists [`OURS`] among the names of programs with data in the file, under the file's next handle.
fn register(tags: &mut Vec<DxfTag>) {
    let is = |t: &DxfTag, code: i32, value: &str| t.code == code && t.str_ref() == Some(value);
    let Some(seed) = tags.iter().position(|t| is(t, 9, "$HANDSEED")).map(|i| i + 1) else { return };
    let Some(handle) = tags.get(seed).and_then(|t| parse_handle(&t.str())) else { return };
    let Some(table) = tags.windows(2).position(|w| matches!(w, [a, b] if is(a, 0, "TABLE") && is(b, 2, "APPID"))) else { return };
    let Some(end) = tags.iter().skip(table).position(|t| is(t, 0, "ENDTAB")).map(|n| table + n) else { return };
    if let Some(count) = tags.iter_mut().skip(table).find(|t| t.code == 70) {
        *count = DxfTag::i(70, count.i64() + 1);
    }
    if let Some(next) = tags.get_mut(seed) {
        *next = DxfTag::s(5, format!("{:X}", handle.saturating_add(1)));
    }
    let record = [
        DxfTag::s(0, "APPID"),
        DxfTag::s(5, format!("{handle:X}")),
        DxfTag::s(330, format!("{:X}", fixed::APPID_TABLE)),
        DxfTag::s(100, "AcDbSymbolTableRecord"),
        DxfTag::s(100, "AcDbRegAppTableRecord"),
        DxfTag::s(2, OURS),
        DxfTag::i(70, 0),
    ];
    tags.splice(end..end, record);
}

/// The outline as a line that looks like `common`. A blank area's line is solid.
fn line_of(o: &Outline, common: &Common) -> Entity {
    let common = Common { linetype: "Continuous".into(), ..common.clone() };
    Entity { common, ..Entity::new(ecad_canvas::doc::Handle(0), o.line()) }
}

/// `w` as one closed outline of straight pieces, its last point where its first is.
fn cut(w: &Wipeout) -> Vec<Vec2> {
    let mut outline = w.boundary.points(TOLERANCE);
    let mut holes: Vec<Vec<Vec2>> = w.holes.iter().map(|h| h.points(TOLERANCE)).filter(|h| h.len() > 3).collect();
    if holes.is_empty() || outline.len() < 4 {
        return outline;
    }
    let turns_left = twice_area(&outline) > 0.0;
    // Rightmost first: straight to the right of a hole there is then only what is joined already.
    let right = |h: &Vec<Vec2>| h.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    holes.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for mut hole in holes {
        // A hole runs the other way round, for a program that goes by that.
        if (twice_area(&hole) > 0.0) == turns_left {
            hole.reverse();
        }
        hole.pop();
        let far = hole.iter().enumerate().max_by(|a, b| a.1.x.total_cmp(&b.1.x)).map_or(0, |(i, _)| i);
        hole.rotate_left(far);
        let Some(from) = hole.first().copied() else { continue };
        let (after, at) = to_the_right(&outline, from).unwrap_or_else(|| nearest_corner(&outline, from));
        let there_and_back = std::iter::once(at).chain(hole).chain([from, at]);
        outline.splice(after..after, there_and_back);
    }
    outline
}

fn twice_area(closed: &[Vec2]) -> f64 {
    let origin = closed.first().copied().unwrap_or(Vec2::ZERO);
    closed.iter().zip(closed.iter().skip(1)).map(|(a, b)| (*a - origin).cross(*b - origin)).sum()
}

/// Where a line straight to the right from `p` first meets `closed`, and the place in it of the point after that.
fn to_the_right(closed: &[Vec2], p: Vec2) -> Option<(usize, Vec2)> {
    let sides = (1..).zip(closed.iter().zip(closed.iter().skip(1)));
    let meets = sides.filter(|(_, (a, b))| (a.y > p.y) != (b.y > p.y)).map(|(after, (a, b))| {
        let x = a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y);
        (after, Vec2::new(x, p.y))
    });
    meets.filter(|(_, at)| at.x >= p.x).min_by(|a, b| a.1.x.total_cmp(&b.1.x))
}

/// For a hole that is not inside: any cut without width leaves the area as it is.
fn nearest_corner(closed: &[Vec2], p: Vec2) -> (usize, Vec2) {
    let near = (1..).zip(closed).min_by(|a, b| a.1.dist(p).total_cmp(&b.1.dist(p)));
    near.map_or((0, p), |(after, at)| (after, *at))
}

/// A blank area as DXF holds it: a picture of one pixel over the area's extents, without a file, cut to its outline.
pub(super) fn wipeout(w: &Wipeout) -> m::Image {
    let outline = cut(w);
    let b = Bounds2::from_points(outline.iter().copied());
    let lo = if b.is_empty() { Vec2::ZERO } else { b.min };
    let side = |length: f64| if length > 0.0 { length } else { 1.0 };
    let (width, height) = (side(b.width()), side(b.height()));
    m::Image {
        insert: [lo.x, lo.y, 0.0],
        u: [width, 0.0, 0.0],
        v: [0.0, height, 0.0],
        size: [1.0, 1.0],
        image_def: None,
        // Shown, at any angle, cut to the outline.
        display: 7,
        clipping: true,
        brightness: 50,
        contrast: 50,
        fade: 0,
        clip_type: 2,
        // In pixels from the middle of the top left one, y down.
        clip: outline.iter().map(|p| [(p.x - lo.x) / width - 0.5, 0.5 - (p.y - lo.y) / height]).collect(),
        clip_inverted: false,
    }
}

/// The outline of a wipeout of a file, as [`wipeout`] writes it.
fn clip_of(i: &m::Image) -> Vec<Vec2> {
    let flat = |p: m::Point| Vec2::new(p[0], p[1]);
    let (o, u, v) = (flat(i.insert), flat(i.u), flat(i.v));
    i.clip.iter().map(|[x, y]| o + u * (x + 0.5) + v * (0.5 - y)).collect()
}

/// A wipeout of a file as it stands there, with its line.
pub(crate) fn area(i: &m::Image) -> Wipeout {
    Wipeout::new(clip_of(i))
}

/// `w` as data: a word for the line, then each outline by its name and its numbers. Nothing when it is too long.
fn data_of(w: &Wipeout) -> Vec<DxfTag> {
    let point = |p: Vec2| [DxfTag::f(1010, p.x), DxfTag::f(1020, p.y), DxfTag::f(1030, 0.0)];
    let mut out = vec![DxfTag::s(1001, OURS), DxfTag::s(1000, if w.line { "lined area" } else { "area" })];
    for o in w.outlines() {
        match o {
            Outline::Circle(c) => {
                out.push(DxfTag::s(1000, "circle"));
                out.extend(point(c.center));
                out.push(DxfTag::f(1040, c.radius));
            }
            Outline::Path(corners) => {
                out.push(DxfTag::s(1000, "path"));
                out.extend(corners.iter().flat_map(|c| point(c.p).into_iter().chain([DxfTag::f(1040, c.bulge)])));
            }
        }
    }
    // A number takes eight bytes and its code one, the longest word here two more.
    if out.len() * 11 > MOST_DATA { Vec::new() } else { out }
}

/// The area `data` holds, when it is one of [`data_of`].
fn of_data(data: &[DxfTag]) -> Option<Wipeout> {
    let [word, rest @ ..] = data else { return None };
    let line = match word.str_ref()? {
        "lined area" => true,
        "area" => false,
        _ => return None,
    };
    let mut outlines: Vec<Outline> = Vec::new();
    for part in rest.chunk_by(|_, next| next.code != 1000) {
        let [name, numbers @ ..] = part else { return None };
        let (corners, []) = numbers.as_chunks::<4>() else { return None };
        let corner = |[x, y, _, n]: &[DxfTag; 4]| (Vec2::new(x.f64(), y.f64()), n.f64());
        outlines.push(match (name.str_ref()?, corners) {
            ("circle", [c]) => Outline::Circle(Circle::new(corner(c).0, corner(c).1)),
            ("path", corners) => Outline::Path(corners.iter().map(corner).map(|(p, bulge)| Corner { p, bulge }).collect()),
            _ => return None,
        });
    }
    let mut outlines = outlines.into_iter();
    Some(Wipeout { boundary: outlines.next()?, holes: outlines.collect(), line })
}

/// Reads the wipeouts of one file.
pub(crate) struct Reader {
    /// Whether they draw their outlines.
    outlined: bool,
}

impl Reader {
    pub(crate) fn of(doc: &Document<'_>) -> Reader {
        Reader { outlined: doc.objects_of("WIPEOUTVARIABLES").next().is_none_or(|v| v.groups().i_or(70, 1) != 0) }
    }

    /// The wipeout `i`, with the groups `tags`: the area as it was here before it was written, or as it stands there. With
    /// it whether its lines should follow it ([`with_lines`]).
    pub(crate) fn read(&self, i: &m::Image, tags: &[DxfTag]) -> (Wipeout, bool) {
        let there = clip_of(i);
        let fits = |w: &Wipeout| {
            let was = cut(w);
            was.len() == there.len() && was.iter().zip(&there).all(|(a, b)| a.dist(*b) <= SAME)
        };
        match of_data(xdata(tags, OURS)).filter(fits) {
            Some(ours) => {
                let lines_follow = ours.line;
                (ours, lines_follow)
            }
            None => (Wipeout { line: self.outlined, ..Wipeout::new(there) }, false),
        }
    }
}

/// `read`, each with whether its lines should follow it, with those lines taken into their areas. An area whose lines are
/// not all there as they were written has no line, and what is there stays.
pub(crate) fn with_lines(read: Vec<(Entity, bool)>) -> Vec<Entity> {
    let mut out: Vec<Entity> = Vec::with_capacity(read.len());
    let mut read = std::collections::VecDeque::from(read);
    while let Some((mut e, follow)) = read.pop_front() {
        if let EntityKind::Wipeout(w) = &mut e.kind
            && follow
        {
            let lines: Vec<Entity> = w.outlines().map(|o| line_of(o, &e.common)).collect();
            w.line = read.len() >= lines.len() && lines.iter().zip(&read).all(|(line, (there, _))| same_line(line, there));
            if w.line {
                read.drain(..lines.len());
            }
        }
        out.push(e);
    }
    out
}

fn same_line(a: &Entity, b: &Entity) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= SAME;
    a.common == b.common
        && match (&a.kind, &b.kind) {
            (EntityKind::Circle(a), EntityKind::Circle(b)) => a.center.xy().dist(b.center.xy()) <= SAME && near(a.radius, b.radius),
            (EntityKind::LwPolyline(a), EntityKind::LwPolyline(b)) => {
                let same = |(a, b): (&ecad_canvas::geom::PolyVertex, &ecad_canvas::geom::PolyVertex)| a.p.dist(b.p) <= SAME && near(a.bulge, b.bulge);
                b.closed && a.const_width == b.const_width && a.vertices.len() == b.vertices.len() && a.vertices.iter().zip(&b.vertices).all(same)
            }
            _ => false,
        }
}

#[cfg(test)]
mod tests;
