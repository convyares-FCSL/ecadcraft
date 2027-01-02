//! The symbols a reference arrow can be drawn with, each as its picture: the Symbol line of Add Reference's card and of an
//! arrow's Properties, with the button that opens the chosen one in the Library.
//!
//! Update map: the pictures are made again when the project's symbols were read again.

use std::rc::Rc;

use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{Definition, Placement, Pt};
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, IconButton};
use ecad_widgets::tokens::Icon;
use ecad_widgets::tokens::{line, radius, space};
use eframe::egui::{self, Rect, Sense, vec2};

use crate::library::browser::Tile;
use crate::shell::app::App;
use crate::shell::symbol_library::ProjectSymbol;

/// A picture's button, px: an arrow lies along it, as on a level wire.
const TILE: egui::Vec2 = vec2(50.0, 28.0);

/// One symbol an arrow can be drawn with.
#[derive(Debug, Clone)]
pub(crate) struct ArrowSymbol {
    /// What `addreference` and an arrow's `symbol` property take.
    pub key: String,
    /// Its name, in the language shown.
    pub name: String,
    pub tile: Tile,
    /// What it draws, turned to point to the right.
    picture: Definition,
}

/// The symbols as last read, and the project symbols and the language they were read from.
#[derive(Debug, Clone, Default)]
pub(crate) struct Arrows {
    from: Option<(Rc<Vec<ProjectSymbol>>, &'static str)>,
    list: Rc<Vec<ArrowSymbol>>,
}

/// What the line asks for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Asked {
    /// Draw with the symbol of this key.
    Take(String),
    /// Show this one in the Library.
    GoTo(Tile),
}

impl App {
    /// The symbols a reference arrow can be drawn with: those of the project's standard, then the project's own.
    pub(crate) fn arrow_symbols(&mut self) -> Rc<Vec<ArrowSymbol>> {
        let (own, language) = (self.listed_symbols(), crate::text::current());
        let project = self.project.clone();
        let kept = &mut self.shell.tools.arrows;
        if !kept.from.as_ref().is_some_and(|(of, l)| Rc::ptr_eq(of, &own) && *l == language) {
            let of_standard = |doc: &ecad_model::Document| -> Vec<ArrowSymbol> {
                let arrows = ecad_electrical::continuations::built_in_arrows();
                let drawn = arrows.filter_map(|(key, k)| {
                    let s = ecad_electrical::symbols::catalogue::starter(k);
                    let d = ecad_electrical::symbols::drawn::drawn(doc, s).ok()?;
                    Some(ArrowSymbol {
                        key: key.into(),
                        name: crate::text::label(s.name).to_string(),
                        tile: Tile::Builtin(k),
                        picture: pointing_right(&d),
                    })
                });
                drawn.collect()
            };
            let built_in = project.and_then(|p| p.read(&mut self.cad.session, |p, _| of_standard(p.ledger.document())).ok());
            let built_in = built_in.unwrap_or_else(|| of_standard(ecad_engine::project::no_project()));
            let is_own = |d: &Definition| ecad_electrical::symbols::catalogue::of_definition(d).is_none();
            let own_arrows =
                own.iter().filter(|p| is_own(&p.def) && ecad_electrical::continuations::check_arrow_definition(&p.def).is_ok()).filter_map(|p| {
                    Some(ArrowSymbol { key: p.key.clone()?, name: p.name.clone(), tile: Tile::Project(p.lineage), picture: pointing_right(&p.def) })
                });
            kept.list = Rc::new(built_in.into_iter().chain(own_arrows).collect());
            kept.from = Some((own, language));
        }
        kept.list.clone()
    }
}

/// What `d` draws, turned a quarter: an arrow's own symbol points down.
fn pointing_right(d: &Definition) -> Definition {
    let turned = Placement { origin: Pt::new(0.0, 0.0), rotation: Radians::from(Degrees(90.0)), mirror: false, scale: 1.0 };
    let graphics = d.graphics.iter().filter_map(|g| ecad_model::geometry::geom::placed(&g.shape, &turned)).map(Into::into).collect();
    Definition { graphics, ..Definition::new(d.name.clone()) }
}

/// The line: a picture for each of `arrows`, the one of key `chosen` lit, and the button to the Library. `id` starts their stable ids.
pub(crate) fn symbol_line(ui: &mut egui::Ui, id: &str, arrows: &[ArrowSymbol], chosen: Option<&str>) -> Option<Asked> {
    let mut asked = None;
    let is_on = |a: &ArrowSymbol| chosen.is_some_and(|c| c.eq_ignore_ascii_case(&a.key));
    ecad_widgets::control::row(ui, tr!("commands.actions.symbol"), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::splat(space::XS);
            for a in arrows {
                if tile(ui, a, is_on(a), &format!("{id}.{}", a.key)) && !is_on(a) {
                    asked = Some(Asked::Take(a.key.clone()));
                }
            }
            if let Some(a) = arrows.iter().find(|a| is_on(a)) {
                let r = ui.add(IconButton::new(Icon::GoTo, tr!("shell.reference_card.open_symbol_in_library")));
                prim::author_id(&r, &format!("{id}.library"));
                if r.clicked() {
                    asked = Some(Asked::GoTo(a.tile));
                }
            }
        });
    });
    asked
}

/// One symbol as its picture on the sheet. Whether it was pressed.
fn tile(ui: &mut egui::Ui, a: &ArrowSymbol, on: bool, id: &str) -> bool {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(TILE, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &a.name));
    prim::author_id(&resp, id);
    if ui.is_rect_visible(r) {
        let sheet = &ecad_model::palette::sheet::PAPER;
        let corner = ecad_widgets::style::corner(radius::CHIP);
        ui.painter().rect_filled(r, corner, ecad_widgets::color(sheet.sheet));
        let picture: Rect = r.shrink(space::XS);
        crate::library::browser::paint_symbol(ui.painter(), picture, &a.picture, ecad_widgets::color(sheet.ink), None);
        let (width, edge) = if on || resp.has_focus() {
            (line::FOCUS_RING_PX, s.accent)
        } else if resp.hovered() {
            (line::HAIRLINE_PX, s.line_strong)
        } else {
            (line::HAIRLINE_PX, s.line)
        };
        ui.painter().rect_stroke(r, corner, egui::Stroke::new(width, ecad_widgets::color(edge)), egui::StrokeKind::Inside);
    }
    resp.on_hover_text(&a.name).clicked()
}
