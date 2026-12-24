//! Awkward shapes drawn by our canvas and by CADCraft's: the marks and the pixels. Line types that start with a gap or are
//! all gaps, wide and tapering lines, blocks in blocks with every "by block" and "by layer", layers that are locked, off, see-through or
//! do not print. The demo's pages go the same way in `ecad-app`.

use std::sync::Arc as Shared;

use ecad_canvas::cadcraft::doc::color::{Color, Rgb};
use ecad_canvas::cadcraft::doc::{
    Arc, Block, Circle, Common, Drawing, Entity, EntityKind, HAlign, Handle, Insert, Layer, Line, Linetype, Lineweight, LwPolyline, Solid, Space,
    Text, TextStyle, Transparency, VAlign, Wipeout,
};
use ecad_canvas::cadcraft::geom::{PolyVertex, Vec2, Vec3};
use ecad_canvas::own::compare::{image_differences, picture_differences, same_stand_ins};

const LINETYPES: [(&str, &[f64]); 6] = [
    ("dashes", &[6.0, -3.0]),
    ("dash dot", &[8.0, -2.0, 0.0, -2.0]),
    ("dots", &[0.0, -1.5]),
    ("gap first", &[-2.0, 5.0, -1.0]),
    ("gaps", &[-2.0]),
    ("tiny", &[0.02, -0.01]),
];

fn v(x: f64, y: f64) -> Vec3 {
    Vec3::new(x, y, 0.0)
}

fn polyline(points: &[(f64, f64, f64, f64, f64)], closed: bool, const_width: f64) -> EntityKind {
    let vertices = points.iter().map(|(x, y, bulge, start_width, end_width)| PolyVertex {
        p: Vec2::new(*x, *y),
        bulge: *bulge,
        start_width: *start_width,
        end_width: *end_width,
    });
    EntityKind::LwPolyline(LwPolyline { vertices: vertices.collect(), closed, const_width, elevation: 0.0, plinegen: false })
}

fn shapes() -> Vec<EntityKind> {
    let square = [(0.0, 0.0), (8.0, 0.0), (8.0, 6.0), (0.0, 6.0)].map(|(x, y)| Vec2::new(x, y));
    let bow = [(0.0, 0.0), (8.0, 6.0), (8.0, 0.0), (0.0, 6.0)].map(|(x, y)| Vec2::new(x, y));
    vec![
        EntityKind::Line(Line { a: v(0.0, 0.0), b: v(37.0, 11.0) }),
        EntityKind::Line(Line { a: v(0.0, 0.0), b: v(2.0, 0.0) }),
        EntityKind::Line(Line { a: v(3.0, 3.0), b: v(3.0, 3.0) }),
        EntityKind::Arc(Arc { center: v(10.0, 10.0), radius: 9.0, start: 0.4, end: 5.0 }),
        EntityKind::Circle(Circle { center: v(12.0, 6.0), radius: 7.0 }),
        polyline(&[(0.0, 0.0, 0.0, 0.0, 0.0), (20.0, 0.0, 0.6, 0.0, 0.0), (20.0, 15.0, 0.0, 0.0, 0.0), (5.0, 9.0, -0.3, 0.0, 0.0)], true, 0.0),
        polyline(&[(0.0, 0.0, 0.0, 1.0, 1.0), (20.0, 0.0, 0.6, 1.0, 3.0), (20.0, 15.0, 0.0, 3.0, 0.0), (1.0, 1.0, 0.0, 0.0, 0.0)], false, 0.0),
        polyline(&[(0.0, 0.0, 0.0, 0.0, 0.0), (20.0, 0.0, 0.0, 0.0, 0.0), (20.0, 0.0, 0.0, 0.0, 0.0), (0.5, 1.5, 0.0, 0.0, 0.0)], true, 1.5),
        polyline(&[(4.0, 4.0, 0.0, 0.0, 0.0)], false, 1.0),
        EntityKind::Wipeout(Wipeout { boundary: square.to_vec() }),
        EntityKind::Wipeout(Wipeout { boundary: bow.to_vec() }),
        EntityKind::Wipeout(Wipeout { boundary: Vec::new() }),
        EntityKind::Solid(Solid { corners: [v(0.0, 0.0), v(6.0, 0.0), v(1.0, 3.0), v(5.0, 4.0)] }),
        EntityKind::Text(Text {
            insert: v(2.0, 2.0),
            align_pt: None,
            height: 3.5,
            value: "=A1-X2:14 ß8".into(),
            rotation: 0.2,
            width_factor: 1.0,
            oblique: 0.0,
            style: "sans".into(),
            halign: HAlign::Left,
            valign: VAlign::Baseline,
            backwards: false,
            upside_down: false,
        }),
    ]
}

fn dressed(handle: u64, kind: EntityKind, common: Common) -> Entity {
    let mut e = Entity::new(Handle(handle), kind);
    e.common = common;
    e
}

/// Looks that go through every kind of colour, thickness, line type and transparency, one after the other.
fn look(i: usize) -> Common {
    let layers = ["0", "power", "locked", "off", "not printed", "nowhere"];
    let colors = [Color::ByLayer, Color::ByBlock, Color::Index(7), Color::Index(1), Color::True(Rgb(10, 120, 200)), Color::Index(250)];
    let weights = [Lineweight::ByLayer, Lineweight::ByBlock, Lineweight::Default, Lineweight::Mm100(70)];
    let types = ["ByLayer", "ByBlock", "dashes", "dash dot", "dots", "gap first", "gaps", "tiny", "Continuous", "no such type"];
    let transparency = [Transparency::ByLayer, Transparency::ByBlock, Transparency::Percent(30), Transparency::Percent(200)];
    Common {
        layer: layers[i % 6].into(),
        color: colors[i / 2 % 6],
        lineweight: weights[i / 3 % 4],
        linetype: types[i % 10].into(),
        transparency: transparency[i / 5 % 4],
        ltscale: [1.0, 0.5, 2.0][i % 3],
        visible: i % 17 != 3,
        ..Common::default()
    }
}

pub(crate) fn page() -> Drawing {
    let mut d = Drawing::new_metric();
    for (name, pattern) in LINETYPES {
        d.linetypes.push(Linetype::simple(name, "", pattern));
    }
    let layer = |name: &str| Layer { name: name.into(), ..Layer::default() };
    d.layers.push(Layer {
        color: Color::Index(3),
        linetype: "dash dot".into(),
        lineweight: Lineweight::Mm100(50),
        transparency: 40,
        ..layer("power")
    });
    d.layers.push(Layer { locked: true, ..layer("locked") });
    d.layers.push(Layer { on: false, ..layer("off") });
    d.layers.push(Layer { plot: false, color: Color::True(Rgb(200, 30, 30)), ..layer("not printed") });
    d.text_styles.push(TextStyle { name: "sans".into(), font: "Arial".into(), ..TextStyle::default() });
    d.header.set_f64("LTSCALE", 0.7);
    let mut symbol = Block::new("symbol");
    let mut outer = Block::new("outer");
    symbol.base = v(1.0, 2.0);
    for (i, kind) in (0..).zip(shapes().into_iter().cycle().take(60)) {
        symbol.entities.push(dressed(1000 + i, kind, look(i as usize)));
    }
    let placed = |block: &str, x: f64, y: f64, scale: Vec3, rotation: f64| {
        EntityKind::Insert(Insert { block: block.into(), insert: v(x, y), scale, rotation, ..Insert::default() })
    };
    for i in 0..6_u32 {
        let scale = [Vec3::new(1.0, 1.0, 1.0), Vec3::new(-2.0, 2.0, 2.0), Vec3::new(0.5, 1.5, 1.0)][i as usize % 3];
        outer.entities.push(dressed(2000 + u64::from(i), placed("symbol", f64::from(i) * 45.0, 0.0, scale, f64::from(i)), look(i as usize * 7)));
    }
    d.blocks.insert("symbol".into(), Shared::new(symbol));
    d.blocks.insert("outer".into(), Shared::new(outer));
    for (i, kind) in shapes().into_iter().cycle().take(420).enumerate() {
        let mut e = Entity::new(Handle(0), kind);
        e.kind.transform(&ecad_canvas::cadcraft::geom::Mat3::translate(Vec2::new((i % 20) as f64 * 42.0, (i / 20) as f64 * 25.0)));
        d.add(&Space::Model, look(i), e.kind).unwrap();
    }
    for i in 0..12_u32 {
        d.add(&Space::Model, look(i as usize * 5), placed("outer", f64::from(i) * 60.0, -80.0, Vec3::new(1.0, 1.0, 1.0), f64::from(i) * 0.5))
            .unwrap();
    }
    d
}

#[test]
fn awkward_shapes_are_drawn_the_same() {
    same_stand_ins();
    let mut found = picture_differences(&page(), 2e-3);
    found.truncate(12);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn awkward_shapes_make_the_same_image() {
    same_stand_ins();
    let found = image_differences(&page(), 900, 24, 0);
    assert!(found.is_empty(), "{}", found.join("\n"));
}
