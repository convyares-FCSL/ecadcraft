//! The canvas, the adapter's part: overlay marks in the token colours and sizes,
//! colour codes and wires of two and three colours (screen colours, mono and colour print), overlay never printed, `print.colour`, the sheet each project is
//! shown on, and text heights as cap heights in the sheet font.

use ecad_canvas::doc::EntityKind;
use ecad_canvas::doc::color::{Color, Rgb};
use ecad_canvas::ext::MarkShape;
use ecad_electrical::checks::Kind;
use ecad_engine::cables::draw::{self, Painted};
use ecad_engine::export::printbook;
use ecad_engine::pointer::marks::overlay_marks;
use ecad_model::palette::sheet::PAPER;
use ecad_model::{Pt, WireId};
use serde_json::json;

use crate::common::{H, id, pts, small_project};

fn rgb(c: ecad_model::palette::Color) -> Rgb {
    Rgb(c.r, c.g, c.b)
}

#[test]
fn colour_codes_are_one_or_two_colours() {
    let one = |c: &str| {
        ecad_electrical::cables::words::colour_code(c).map(|(a, b)| {
            (
                ecad_model::geometry::colour::ConductorColour::ALL[a].forms().code2.as_str(),
                b.map(|i| ecad_model::geometry::colour::ConductorColour::ALL[i].forms().code2.as_str()),
            )
        })
    };
    for (code, want) in [
        ("BU", Some(("BU", None))),
        ("blu", Some(("BU", None))),
        ("GNYE", Some(("GN", Some("YE")))),
        ("GN/YE", Some(("GN", Some("YE")))),
        ("grn/yel", Some(("GN", Some("YE")))),
        ("GRNYEL", Some(("GN", Some("YE")))),
        ("RDBU", Some(("RD", Some("BU")))),
        ("YE-BN", Some(("YE", Some("BN")))),
        ("PURPLISH", None),
        ("GNXX", None),
        ("", None),
        ("GN/YE/BU", None),
        ("ГН", None),
    ] {
        assert_eq!(one(code), want, "{code}");
    }
    let gnye = ecad_electrical::cables::words::wire_colours(&Default::default(), &ecad_model::objects::wire::Colours::parse("GNYE").unwrap(), &PAPER)
        .unwrap();
    assert_eq!(
        (gnye.solid, gnye.dashes),
        (ecad_model::palette::wire::PE.paper.solid, ecad_model::palette::wire::PE.paper.dashes),
        "GNYE is the PE look"
    );
    assert_eq!(
        ecad_electrical::cables::words::wire_colours(&Default::default(), &ecad_model::objects::wire::Colours::parse("BU").unwrap(), &PAPER)
            .map(|w| w.solid),
        Some(ecad_model::palette::wire::DC_24V.paper.solid)
    );
    assert_eq!(
        ecad_electrical::cables::words::wire_colours(&Default::default(), &ecad_model::objects::wire::Colours::parse("BK").unwrap(), &PAPER)
            .map(|w| w.solid),
        Some(PAPER.ink),
        "black is ink"
    );
}

#[test]
fn dashes_are_two_on_two_off_round_corners() {
    let d = ecad_electrical::cables::words::dash_segments(&[Pt::new(0.0, 0.0), Pt::new(5.0, 0.0), Pt::new(5.0, 5.0)], 2.0, 2.0);
    let near = |a: Pt, b: Pt| a.dist(b) < 1e-9;
    let want = [
        (Pt::new(0.0, 0.0), Pt::new(2.0, 0.0)),
        (Pt::new(4.0, 0.0), Pt::new(5.0, 0.0)),
        // The dash that began on the first segment goes on round the corner for its last 1 mm.
        (Pt::new(5.0, 0.0), Pt::new(5.0, 1.0)),
        (Pt::new(5.0, 3.0), Pt::new(5.0, 5.0)),
    ];
    assert_eq!(d.len(), want.len(), "{d:?}");
    for ((a, b), (c, e)) in d.iter().zip(want) {
        assert!(near(*a, c) && near(*b, e), "{d:?}");
    }
    assert!(
        ecad_electrical::cables::words::dash_segments(&[Pt::new(0.0, 0.0), Pt::new(1e12, 0.0)], 2.0, 2.0).len()
            <= ecad_electrical::cables::words::MAX_DASHES,
        "bounded"
    );
    assert!(ecad_electrical::cables::words::dash_segments(&[Pt::new(0.0, 0.0), Pt::new(5.0, 0.0)], 0.0, 2.0).is_empty());
    assert!(ecad_electrical::cables::words::dash_segments(&[Pt::new(0.0, 0.0), Pt::new(f64::NAN, 0.0)], 2.0, 2.0).is_empty());
}

#[test]
fn marks_take_the_token_colours_and_sizes() {
    let (mut h, ..) = small_project(0x40_0001);
    h.run("wire", json!({"points": pts(&[(0.0, 60.0), (30.0, 60.0)])})).unwrap();
    let uid = h.s.state().unwrap().uid;
    let marks = h.p(|p| overlay_marks(p, uid));
    let of = |s: MarkShape| marks.iter().filter(|m| m.shape == s).map(|m| (m.color, m.size)).collect::<Vec<_>>();
    assert!(of(MarkShape::Ring).iter().all(|m| *m == (rgb(PAPER.connection_point), 8.0)), "{marks:?}");
    assert!(!of(MarkShape::Dot).is_empty() && of(MarkShape::Dot).iter().all(|m| *m == (rgb(PAPER.wire_end_attached), 5.0)));
    assert_eq!(of(MarkShape::Square), vec![(rgb(PAPER.loose_end), 7.0); 2], "the loose wire's two ends");
}

/// A page with a GNYE wire, a loose wire, a terminal and an end that looks connected (a painted
/// warning): every marker kind this page can show.
fn colour_page(seed: u64, code: &str) -> (H, WireId) {
    let (mut h, ..) = small_project(seed);
    let w: WireId = id(&h.wire_pp(&[(0.0, 60.0), (60.0, 60.0)]).unwrap(), "wire");
    h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": code})).unwrap();
    // An open end lying on the GNYE wire's middle, not joined: looks connected.
    h.run("wire", json!({"points": pts(&[(30.0, 90.0), (30.0, 60.0)]), "join": false})).unwrap();
    (h, w)
}

#[test]
fn a_gnye_wire_draws_both_colours_and_prints_mono_or_colour() {
    let (mut h, w) = colour_page(0x40_0002, "GNYE");
    let page = h.first_page();
    let doc = h.doc();
    let routes = h.p(|p| {
        draw::coloured_routes(
            &doc,
            &ecad_electrical::wires::routes::LineWires::new(&doc),
            page,
            p.pages.get(&page).map(|v| &v.map),
            &PAPER,
            &ecad_electrical::styles::wire::WireDraws::new(&doc),
        )
    });
    let r = routes.iter().find(|r| r.conductor == w).expect("the GNYE wire is coloured");
    assert_eq!((r.colours.solid, r.colours.dashes), (ecad_model::palette::wire::PE.paper.solid, ecad_model::palette::wire::PE.paper.dashes));
    assert!(r.handle.is_some(), "drawn on the page");

    // On the page (the projection, so it is ink: drawn, picked and printed like the wire): the
    // route in green, yellow dashes over it mapped to the conductor; picking a dash picks the wire.
    let (green, yellow) =
        (Color::True(rgb(ecad_model::palette::wire::PE.paper.solid)), Color::True(rgb(ecad_model::palette::wire::PE.paper.dashes.unwrap())));
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let route = r.handle.unwrap();
    assert_eq!(ents.iter().find(|e| e.handle == route).map(|e| e.common.color), Some(green));
    let dashes: Vec<_> = ents.iter().filter(|e| e.common.layer == ecad_electrical::wires::DASH_LAYER).collect();
    assert!(dashes.len() >= 10 && dashes.iter().all(|e| e.common.color == yellow), "{} dashes", dashes.len());
    let dash = dashes[0].handle;
    assert_eq!(h.mapped(page, dash), Some(ecad_engine::project::Mapped::Label(w)));
    assert_eq!(h.p(|p| draw::pick_routes(p, page, &[dash])), Some(vec![route]));
    assert_eq!(h.p(|p| draw::pick_routes(p, page, &[route])), None);
    // The recovery check (a page rebuilt from the document) accepts the coloured route and its
    // dashes: it failed before `verify` knew them, so an opened project's page was unavailable.
    let v = h.pv(|p, pg| {
        let d = pg.drawing_of(p, page).unwrap();
        ecad_engine::dev::verify::verify_page(
            p.ledger.document(),
            page,
            &d,
            &p.pages[&page].map,
            ecad_engine::project::engine_views().report_models(p.ledger.document()).as_ref(),
        )
    });
    assert!(v.ok(), "{}", v.summary());
    // Colour print: the wire and its dashes in their (paper) colours, the rest in ink.
    let fan = Default::default();
    let (colour, _) = printbook::build_in(&doc, &[page], &fan, 0.01, None, false, true).unwrap();
    let printed = |c: Color| colour.model.iter().filter(|e| e.common.color == c).count();
    assert_eq!(printed(yellow), dashes.len(), "the dashes print");
    assert_eq!(printed(green), 1, "the route prints green");
    let wire = |e: &&std::sync::Arc<ecad_canvas::doc::Entity>| e.common.color == green || e.common.color == yellow;
    assert!(colour.model.iter().filter(|e| !wire(e)).all(|e| e.common.color == Color::Index(7)), "the rest in ink");
    // Mono (the default): the wire in ink, no dashes; the label carries the code.
    let (mono, _) = printbook::build_pending(&doc, &[page], &fan, 0.01, None, false).unwrap();
    assert!(mono.model.iter().all(|e| e.common.layer != ecad_electrical::wires::DASH_LAYER), "no dashes in mono");
    assert!(mono.model.iter().all(|e| e.common.color != green), "the route prints in ink");
    let label = mono.model.iter().any(|e| matches!(&e.kind, EntityKind::Text(t) if t.value.contains("GN/YE")));
    assert!(label, "the mono print's wire label says GN/YE");
    assert!(ecad_electrical::defaults::print::mono(&doc), "print.colour is mono by default");
    let read = <ecad_electrical::defaults::print::PrintColour as ecad_electrical::commands::input::Words>::read;
    assert!(!ecad_electrical::defaults::print::mono_of(&doc, read("colour")), "as the print itself says");
    assert!(read("sepia").is_none());
}

/// A wire of three colours is drawn in all three, in the order they are said: the first under dashes of the second and the
/// third, which lie one after the other with the first showing between. A colour print has them; a mono one has none.
#[test]
fn a_wire_of_three_colours_draws_and_prints_all_three() {
    let (mut h, w) = colour_page(0x40_0020, "WH/BU/RD");
    let page = h.first_page();
    let of =
        ecad_electrical::cables::words::wire_colours(&Default::default(), &ecad_model::objects::wire::Colours::parse("WH/BU/RD").unwrap(), &PAPER)
            .unwrap();
    let [white, blue, red] = of.list().map(|c| Color::True(rgb(c))).collect::<Vec<_>>()[..] else { panic!("three colours: {of:?}") };
    assert!(white != blue && blue != red && white != red);
    assert_eq!(route_colour(&mut h, w), Some(white));
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let mut dashes: Vec<(f64, f64, Color)> = ents
        .iter()
        .filter(|e| e.common.layer == ecad_electrical::wires::DASH_LAYER)
        .filter_map(|e| if let EntityKind::Line(l) = &e.kind { Some((l.a.x.min(l.b.x), l.a.x.max(l.b.x), e.common.color)) } else { None })
        .collect();
    dashes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let colours: Vec<Color> = dashes.iter().map(|d| d.2).collect();
    assert!(colours.len() >= 10 && colours.chunks(2).all(|c| c[0] == blue && c.get(1).is_none_or(|c| *c == red)), "{colours:?}");
    for d in dashes.windows(2) {
        let gap = d[1].0 - d[0].1;
        assert!(if d[0].2 == blue { gap.abs() < 1e-6 } else { gap > 1.0 }, "white shows after red only: {d:?}");
    }
    let checked = h.project.debug_projection_inputs(&mut h.s).unwrap();
    assert!(ecad_engine::dev::checks::verify_projection(&checked).ok);
    let (doc, fan) = (h.doc(), Default::default());
    let (colour, _) = printbook::build_in(&doc, &[page], &fan, 0.01, None, false, true).unwrap();
    let printed = |c: Color| colour.model.iter().filter(|e| e.common.color == c).count();
    assert_eq!(printed(white), 1);
    assert_eq!(printed(blue) + printed(red), dashes.len());
    let (mono, _) = printbook::build_pending(&doc, &[page], &fan, 0.01, None, false).unwrap();
    assert!(mono.model.iter().all(|e| ![white, blue, red].contains(&e.common.color)), "a mono print is in ink");
}

/// The colour `w`'s route is drawn in on the open page of `h`.
fn route_colour(h: &mut H, w: WireId) -> Option<Color> {
    let page = h.first_page();
    let doc = h.doc();
    let handle = h
        .p(|p| {
            draw::coloured_routes(
                &doc,
                &ecad_electrical::wires::routes::LineWires::new(&doc),
                page,
                p.pages.get(&page).map(|v| &v.map),
                &PAPER,
                &ecad_electrical::styles::wire::WireDraws::new(&doc),
            )
        })
        .iter()
        .find(|r| r.conductor == w)?
        .handle?;
    h.pv(|p, pg| pg.entities_of(p, page)).iter().find(|e| e.handle == handle).map(|e| e.common.color)
}

/// The sheet is each project's own display state: switching one project to the dark sheet
/// redraws its page and marks in the dark colours and leaves another project in the same process
/// (a window beside an agent session) on paper. The dark page passes the projection check, and a
/// print of it is still on paper.
#[test]
fn each_project_keeps_its_own_sheet() {
    let (mut dark, w) = colour_page(0x40_0010, "GNYE");
    let (mut paper, w2) = colour_page(0x40_0011, "GNYE");
    assert_eq!(dark.run("canvassheet", json!({"sheet": "dark"})).unwrap()["changed"], json!(true));
    assert_eq!(dark.run("canvassheet", json!({"sheet": "dark"})).unwrap()["changed"], json!(false), "already dark");
    let pe = ecad_model::palette::wire::PE;
    assert_eq!(route_colour(&mut dark, w), Some(Color::True(rgb(pe.dark.solid))));
    assert_eq!(route_colour(&mut paper, w2), Some(Color::True(rgb(pe.paper.solid))), "the other project stays on paper");
    let rings = |h: &mut H| {
        let uid = h.s.state().unwrap().uid;
        h.p(|p| overlay_marks(p, uid)).into_iter().filter(|m| m.shape == MarkShape::Ring).map(|m| m.color).collect::<Vec<_>>()
    };
    let (on_dark, on_paper) = (rings(&mut dark), rings(&mut paper));
    assert!(!on_dark.is_empty() && on_dark.iter().all(|c| *c == rgb(ecad_model::palette::sheet::DARK.connection_point)), "{on_dark:?}");
    assert!(!on_paper.is_empty() && on_paper.iter().all(|c| *c == rgb(PAPER.connection_point)), "{on_paper:?}");
    // A fresh projection for the check uses the project's sheet: the dark page passes it.
    let inputs = dark.project.debug_projection_inputs(&mut dark.s).unwrap();
    let check = ecad_engine::dev::checks::verify_projection(&inputs);
    assert!(check.ok, "{:?}", check.lines);
    // A print is on paper whatever the screen shows.
    let (page, doc) = (dark.first_page(), dark.doc());
    let (printed, _) = printbook::build_in(&doc, &[page], &Default::default(), 0.01, None, false, true).unwrap();
    assert!(printed.model.iter().any(|e| e.common.color == Color::True(rgb(pe.paper.solid))), "the print draws the paper green");
    assert!(printed.model.iter().all(|e| e.common.color != Color::True(rgb(pe.dark.solid))), "never the dark one");
    // And back.
    assert_eq!(dark.run("canvassheet", json!({"sheet": "white"})).unwrap()["changed"], json!(true));
    assert_eq!(route_colour(&mut dark, w), Some(Color::True(rgb(pe.paper.solid))));
    let refused = dark.run("canvassheet", json!({"sheet": "cream"})).unwrap_err().to_string();
    assert!(refused.contains("white, dark"), "{refused}");
}

#[test]
fn an_unknown_code_is_refused_wherever_a_colour_is_typed() {
    // A wire's own colours are IEC 60757 colours; anything else is refused.
    let (mut h, w) = colour_page(0x40_0003, "BU");
    let e = h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": "PURPLISH"})).unwrap_err();
    assert!(e.contains("not a colour list"), "{e}");
    h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": null})).unwrap();
    // A wire type's colours are typed too, so an unknown one is refused there as well, and no wire
    // can hold an unknown colour.
    let e = h.run("wiresize", json!({"wire_type": "Panel wire", "size": "1", "colours": [{"colour": "PURPLISH"}]})).unwrap_err();
    assert!(e.contains("PURPLISH"), "{e}");
    assert!(h.doc().wires()[&w].colours.is_none());
}

/// With every marker kind the page can show, neither print (mono or colour) nor the raster export
/// holds an overlay colour: the marks and painted markers are never entities.
#[test]
fn overlay_never_prints() {
    let (mut h, _) = colour_page(0x40_0004, "GNYE");
    let page = h.first_page();
    let uid = h.s.state().unwrap().uid;
    let marks = h.p(|p| overlay_marks(p, uid));
    for s in [MarkShape::Ring, MarkShape::Dot, MarkShape::Square] {
        assert!(marks.iter().any(|m| m.shape == s), "a {s:?} is shown");
    }
    assert!(h.p(|p| draw::painted_marks(p, uid)).iter().any(|m| matches!(m, Painted::Warning(_))), "a warning is shown");
    let overlay: Vec<Rgb> = [
        PAPER.grid,
        PAPER.connection_point,
        PAPER.wire_end_attached,
        PAPER.loose_end,
        PAPER.error,
        PAPER.warning,
        PAPER.selection,
        PAPER.agent_write,
    ]
    .into_iter()
    .map(rgb)
    .collect();
    let doc = h.doc();
    let fan = Default::default();
    for colour in [false, true] {
        let (d, _) = printbook::build_in(&doc, &[page], &fan, 0.01, None, false, colour).unwrap();
        for e in d.model.iter() {
            if let Color::True(c) = e.common.color {
                assert!(!overlay.contains(&c), "an overlay colour prints ({colour}): {c:?}");
            }
        }
    }
    let drawing = h.p(|p| ecad_engine::pages::preview::preview_drawing(p, page)).unwrap();
    let view = ecad_engine::pages::preview::PreviewView::extents(&drawing, 600, 400);
    let img = ecad_engine::pages::preview::rasterise(&drawing, view, 600, 400, [255, 255, 255], 2.0).unwrap();
    let px = img.rgba.chunks(4).filter(|c| c.len() >= 3).map(|c| Rgb(c[0], c[1], c[2]));
    let found: Vec<Rgb> = px.filter(|c| overlay.contains(c)).take(3).collect();
    assert!(found.is_empty(), "overlay colours in the raster export: {found:?}");
}

/// A tag at `text.tag.height` 2.5 is 2.5 mm from the baseline to the top of `K` in the sheet font's
/// Bold. `ecad_engine::install` registers the sheet font, so every project here draws in it.
#[test]
fn a_tag_is_its_height_from_baseline_to_cap_in_the_sheet_font() {
    use ecad_canvas::fonts::ttf;
    let mut h = H::new(0x40_0005);
    let v = h.run("textstyle", json!({})).unwrap();
    assert_eq!((v["font"].as_str(), v["height_is"].as_str()), (Some("Barlow Semi Condensed"), Some("cap height")));
    assert_eq!(v["drawn_with"], "Barlow Semi Condensed", "{v}");
    let tag = v["kinds"].as_array().unwrap().iter().find(|k| k["kind"] == "tag").unwrap().clone();
    assert_eq!((tag["height"].as_f64(), tag["weight"].as_str()), (Some(2.5), Some("bold")));
    let fonts = h.p(|p| ecad_engine::styles::draw::Fonts::resolve(p.ledger.document()));
    assert_eq!(fonts.bold, "Barlow Semi Condensed Bold", "bold is the Bold face");
    assert_eq!(fonts.regular, "Barlow Semi Condensed SemiBold", "and other text the SemiBold face");
    // The plotted geometry of `K` at the tag height: its outline, baseline at y = 0.
    let face = ttf::find(&fonts.bold).expect("the Bold face");
    let ecad_canvas::text::Font::File(face) = face else { panic!("the sheet font has outlines") };
    let glyph = face.glyph(face.glyph_of('K').expect("a K"));
    let (lo, hi) = (glyph.bounds.min.y / face.cap() * 2.0, glyph.bounds.max.y / face.cap() * 2.0);
    assert!((lo - 0.0).abs() < 0.02, "baseline at 0: {lo}");
    assert!((hi - 2.0).abs() < 0.02, "K is 2.0 mm tall: {hi}");
    // A project with its own font keeps it.
    h.run("textstyle", json!({"font": "NoSuchFont 040"})).unwrap();
    let own = h.run("textstyle", json!({})).unwrap();
    assert_eq!(own["font"], "NoSuchFont 040");
    assert_eq!(own["drawn_with"], "Barlow Semi Condensed", "a missing family falls back to the sheet font");
}

/// A hostile page asking for millions of dashes (a 100 km two-colour wire, and more two-colour
/// wires than the page budget covers) draws at most [`draw::MAX_PAGE_DASHES`] dashes, the wires
/// left out keep their first colour, nothing panics, and Checks has one row for the page; it goes
/// when the colours do.
#[test]
fn a_hostile_page_draws_a_bounded_number_of_dashes_and_says_so() {
    let mut h = H::new(0x40_0006);
    let page = h.first_page();
    let mut wires: Vec<WireId> = Vec::new();
    // 6 wires of 15 m: about 3 750 dashes each, so the page budget takes five.
    for k in 0..6 {
        let y = 1000.0 + 10.0 * f64::from(k);
        wires.push(id(&h.wire_pp(&[(0.0, y), (15_000.0, y)]).unwrap(), "wire"));
    }
    // One of 1e8 mm (100 km): 25 million dashes asked for, within the command's coordinate range.
    wires.push(id(&h.wire_pp(&[(0.0, 2000.0), (1e8, 2000.0)]).unwrap(), "wire"));
    for w in &wires {
        h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": "GNYE"})).unwrap();
    }
    let doc = h.doc();
    let budget = ecad_electrical::cables::words::dash_budget(
        &doc,
        &ecad_electrical::wires::routes::LineWires::new(&doc),
        page,
        &ecad_electrical::styles::wire::WireDraws::new(&doc),
    );
    assert_eq!((budget.dashed.len(), budget.left_out.len()), (5, 2), "{budget:?}");
    assert!(budget.left_out.contains(wires.last().unwrap()), "the 100 km wire is left out");
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let dashes = ents.iter().filter(|e| e.common.layer == ecad_electrical::wires::DASH_LAYER).count();
    assert!(dashes > 0 && dashes <= ecad_electrical::cables::words::MAX_PAGE_DASHES, "{dashes} dashes");
    // Every wire still has its first colour.
    let green = Color::True(rgb(ecad_model::palette::wire::PE.paper.solid));
    let handles: Vec<_> = wires.iter().map(|w| h.route_handle(page, *w)).collect();
    let coloured = handles.iter().filter(|r| ents.iter().any(|e| e.handle == **r && e.common.color == green)).count();
    assert_eq!(coloured, wires.len());
    // One Checks row for the page, kept up to date as colours change.
    let full: Vec<_> = ecad_engine::checks::all(&doc, 0.01).into_iter().filter(|c| c.kind == Kind::DashesLeftOut).collect();
    assert_eq!(full.len(), 1, "{full:?}");
    assert_eq!((full[0].page, full[0].which().as_str()), (Some(page), "2 wires"));
    assert_eq!(h.cfg(|p| p.checks().rows().filter(|r| r.kind == Kind::DashesLeftOut).count()), 1, "the live Checks has it");
    for w in &wires[5..] {
        h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": null})).unwrap();
    }
    let doc = h.doc();
    assert!(ecad_engine::checks::all(&doc, 0.01).iter().all(|c| c.kind != Kind::DashesLeftOut), "the row goes");
    assert_eq!(h.cfg(|p| p.checks().rows().filter(|r| r.kind == Kind::DashesLeftOut).count()), 0, "the live Checks dropped it too");
    // Three colours ask for more dashes, and stay in the same budget: seven wires of 10 m, about 3 300 each.
    for k in 0..7 {
        let y = 3000.0 + 10.0 * f64::from(k);
        let w: WireId = id(&h.wire_pp(&[(0.0, y), (10_000.0, y)]).unwrap(), "wire");
        h.run("setprop", json!({"wire": w.hex(), "key": "colours", "value": "WH/BU/RD"})).unwrap();
    }
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let dashes = ents.iter().filter(|e| e.common.layer == ecad_electrical::wires::DASH_LAYER).count();
    assert!(dashes > 0 && dashes <= ecad_electrical::cables::words::MAX_PAGE_DASHES, "{dashes} dashes");
    assert_eq!(h.cfg(|p| p.checks().rows().filter(|r| r.kind == Kind::DashesLeftOut).count()), 1, "and what is left out is said");
}

/// A headless print (no window: the commands installed as `ecad-mcp` does) draws its text in the
/// sheet font, semi-bold as on screen and bold where a text is bold; a print with regular text names the font's regular
/// face, and its bold text stays bold.
#[test]
fn a_headless_print_draws_in_the_sheet_font() {
    ecad_engine::install();
    let (mut h, ..) = small_project(0x40_0007);
    h.run("place", json!({"symbol": "coil", "at": [60, 120]})).unwrap();
    let page = h.first_page();
    let doc = h.doc();
    let printed = printbook::print(
        &doc,
        &[page],
        &Default::default(),
        &Default::default(),
        &Default::default(),
        0.01,
        None,
        printbook::Options::default(),
        None,
        &mut |_, _| true,
    );
    assert!(printed.is_ok_and(|p| p.files.iter().any(|f| f.2 > 0)), "a PDF was made");
    assert!(!ecad_canvas::fonts::ttf::embedder_faces().is_empty(), "the sheet font is registered");
    let (mut scratch, _) = printbook::build_pending(&doc, &[page], &Default::default(), 0.01, None, false).unwrap();
    let font = |d: &ecad_canvas::doc::Drawing, name: &str| d.text_styles.iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(|s| s.font.clone());
    assert_eq!(font(&scratch, "Standard").as_deref(), Some("Barlow Semi Condensed SemiBold"), "sheet text is semi-bold");
    assert_eq!(font(&scratch, "ECAD-BOLD").as_deref(), Some("Barlow Semi Condensed Bold"));
    ecad_engine::styles::draw::plain_text(&mut scratch, &doc);
    assert_eq!(font(&scratch, "Standard").as_deref(), Some("Barlow Semi Condensed"), "regular text: the regular face");
    assert_eq!(font(&scratch, "ECAD-BOLD").as_deref(), Some("Barlow Semi Condensed Bold"), "bold stays bold");
    let regular = printbook::Options { text_weight: ecad_engine::styles::draw::TextWeight::Regular, ..printbook::Options::default() };
    let printed =
        printbook::print(&doc, &[page], &Default::default(), &Default::default(), &Default::default(), 0.01, None, regular, None, &mut |_, _| true);
    assert!(printed.is_ok_and(|p| p.files.iter().any(|f| f.2 > 0)), "a PDF with regular text was made");
}
