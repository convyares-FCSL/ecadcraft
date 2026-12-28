//! Placing an image by hand: `placeimage` with no parameters.
//!
//! # Semantics
//! - The picture itself follows the cursor at the size it is placed at; one click puts it down and ends the command.
//! - It starts with the first image by name. **Next** takes the one after it, and a name or an id takes that one.
//! - **Rotate** turns it a quarter anticlockwise.

use std::sync::Arc;

use ecad_canvas::doc::{Common, Entity, EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::commands::input::{OUT_OF_RANGE, Point};
use ecad_electrical::images::commands::{Placeimage, PlaceimageParams};
use ecad_electrical::images::{by_name, image_named, placed_size};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::{Image, ImageId};

use super::draw::picture;
use crate::pointer::pick::{can_start, in_range, pt, read};
use crate::properties::forms::{R, Safe, commit_of, other, safely};

/// Said when the project keeps no image.
pub(crate) const NONE_YET: &str = "The project has no images yet; add one in Library \u{25b8} Images.";

/// `placeimage`: the click-based form.
pub(crate) fn placeimage(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let first = read(s, |p, _| Ok(by_name(p.ledger.document()).first().copied())).map_err(other)?;
    let image = first.ok_or_else(|| other(NONE_YET))?;
    Ok(Box::new(Safe(PlaceForm::of(s, image)?)))
}

struct PlaceForm {
    image: ImageId,
    turn: QuarterTurn,
    /// The picture's file, held while it follows the cursor.
    bytes: Option<Arc<[u8]>>,
}

impl PlaceForm {
    fn of(s: &Session, image: ImageId) -> R<PlaceForm> {
        let bytes = read(s, |p, _| Ok(p.ledger.document().images().get(&image).and_then(|i| p.image_bytes(&i.hash)))).map_err(other)?;
        Ok(PlaceForm { image, turn: QuarterTurn::R0, bytes })
    }

    /// The image taken now, with its size on the page.
    fn now<T>(&self, s: &Session, f: impl FnOnce(&Image, [f64; 2]) -> T) -> Option<T> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            Ok(doc.images().get(&self.image).map(|i| f(i, placed_size(doc, page, i, self.turn))))
        })
        .ok()
        .flatten()
    }

    fn take(&mut self, s: &Session, image: ImageId) -> R<Step> {
        *self = PlaceForm { turn: self.turn, ..PlaceForm::of(s, image)? };
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Enter => Ok(Step::Done),
            Input::Point(p) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            Input::Point(p) => {
                let params = PlaceimageParams {
                    image: self.image,
                    page: None,
                    at: Some(Point(pt(p))),
                    width: None,
                    height: None,
                    turn: Some(self.turn),
                    layer: None,
                };
                commit_of::<Placeimage>(s, &params)?;
                Ok(Step::Done)
            }
            Input::Keyword(k) | Input::Text(k) => {
                let word = k.trim().to_ascii_lowercase();
                match word.as_str() {
                    "" => Ok(Step::Continue),
                    "rotate" => {
                        self.turn = self.turn.next();
                        Ok(Step::Continue)
                    }
                    "next" => {
                        let all = read(s, |p, _| Ok(by_name(p.ledger.document()))).map_err(other)?;
                        let after = all.iter().position(|x| *x == self.image).map_or(0, |n| n + 1);
                        let next = all.get(after).or(all.first()).copied().ok_or_else(|| other(NONE_YET))?;
                        self.take(s, next)
                    }
                    _ => {
                        let found = read(s, |p, _| {
                            let doc = p.ledger.document();
                            let id = ImageId::parse(&word).filter(|x| doc.images().contains_key(x));
                            Ok(id.map_or_else(|| image_named(doc, &k), Ok))
                        });
                        let image = found.map_err(other)?.map_err(other)?;
                        self.take(s, image)
                    }
                }
            }
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for PlaceForm {
    fn name(&self) -> &'static str {
        "PLACEIMAGE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let words = self.now(s, |i, [w, h]| format!("Place image {} ({w:.0} \u{d7} {h:.0} mm): click where its middle goes [Rotate/Next]", i.name));
        Prompt::new(words.unwrap_or_else(|| NONE_YET.into()), Accept { text: true, ..Accept::POINT }).kw(&["Rotate", "Next"])
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "placeimage", |s| self.step(s, i))
    }
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let shown = self.now(s, |i, size| picture(i, self.bytes.clone(), pt(cursor), size, self.turn));
        shown.into_iter().map(|p| Entity { handle: Handle(0), common: Common::default(), kind: EntityKind::Picture(p) }).collect()
    }
}
