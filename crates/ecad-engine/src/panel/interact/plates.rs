//! `fittedplate` by clicks: what the plate is for and its size, then its middle on any view; repeats until Enter or Esc.
//!
//! # Semantics
//! The use and size are the last fitted plate's on this panel, else a gland plate of 200 x 100 mm; the prompt shows both before a
//! click, and a keyword changes either.

use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::panel::geometry::Rect;
use ecad_model::Word;
use ecad_model::geometry::units::number_text;
use ecad_model::objects::panel::{Face, PanelItemKind, PlateUse, Size2};
use serde_json::json;

use super::{PanelPage, face_keyword};
use crate::pointer::pick::{can_start, pt, read};
use crate::properties::forms::{R, Safe, commit, other, safely};

/// `fittedplate`: the click-based form.
pub(crate) fn fittedplate(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    let last = read(s, |p, _| {
        let on = p.ledger.document().panel_items().values().filter(|it| it.enclosure == page.id);
        let mut plates = on.filter_map(|it| if let PanelItemKind::FittedPlate { usage, size, .. } = it.kind { Some((usage, size)) } else { None });
        Ok(plates.next_back())
    });
    let (usage, size) = last.map_err(other)?.unwrap_or((PlateUse::Gland, Size2::new(200.0, 100.0)));
    let typed = page.first_face();
    Ok(Box::new(Safe(PlateForm { page, usage, size, typed, asking: false })))
}

/// The option of `fittedplate` for a gland plate, given to the tool by a button that draws one.
pub const GLAND: &str = "gland";

struct PlateForm {
    page: PanelPage,
    usage: PlateUse,
    size: Size2,
    /// The face typed points are on.
    typed: Face,
    /// The size prompt is showing.
    asking: bool,
}

impl PlateForm {
    fn size_text(&self) -> String {
        format!("{}x{}", number_text(self.size.width.0, ""), number_text(self.size.height.0, ""))
    }

    fn keyword(&mut self, k: &str) -> R<Step> {
        if let Some(face) = face_keyword(k) {
            self.typed = self.page.has(face)?;
            return Ok(Step::Continue);
        }
        match k.trim().to_ascii_lowercase().as_str() {
            "size" | "s" => self.asking = true,
            GLAND | "g" => self.usage = PlateUse::Gland,
            "connector" | "c" => self.usage = PlateUse::Connector,
            "mounting" | "m" => self.usage = PlateUse::Mounting,
            word => return Err(other(format!("\"{word}\" is not an option here."))),
        }
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => return Ok(Step::Cancel),
            Input::Enter if self.asking => self.asking = false,
            Input::Enter => return Ok(Step::Done),
            Input::Text(t) | Input::Keyword(t) if self.asking => {
                self.size = Size2::read(t.trim()).ok_or_else(|| other("Type width x height in mm, e.g. 200x100."))?;
                self.asking = false;
            }
            Input::Keyword(k) | Input::Text(k) => return self.keyword(&k),
            Input::Point(p) if !self.asking => {
                let (face, at) = self.page.point(s, p, self.typed).ok_or_else(|| other(super::OFF_FACES))?;
                let params = json!({
                    "location": self.page.code,
                    "face": face.word(),
                    "at": [at.x.0, at.y.0],
                    "size": format!("{}x{}", self.size.width.0, self.size.height.0),
                    "use": self.usage.word(),
                });
                if let Err(e) = commit(s, "fittedplate", &params) {
                    s.echo(e.to_string());
                }
            }
            _ => {}
        }
        Ok(Step::Continue)
    }
}

impl Interactive for PlateForm {
    fn name(&self) -> &'static str {
        "FITTEDPLATE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let size = self.size_text();
        if self.asking {
            return Prompt::new(format!("Size, width x height in mm <{size}>"), Accept::TEXT).default(size);
        }
        let name = self.usage.name();
        let name = format!("{}{}", name.get(..1).unwrap_or_default().to_uppercase(), name.get(1..).unwrap_or_default());
        let words = format!("{name} {size}: centre or [Gland/Connector/Mounting/Size/Door/Plate] <{}>", self.typed.name());
        Prompt::new(words, Accept::POINT).kw(&["Gland", "Connector", "Mounting", "Size", "Door", "Plate"])
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "fittedplate", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let Some((face, c)) = self.page.layout.from_page(&self.page.enclosure, pt(cursor)) else { return Vec::new() };
        self.page.outline(face, &Rect::centred(c, self.size)).into_iter().collect()
    }
}
