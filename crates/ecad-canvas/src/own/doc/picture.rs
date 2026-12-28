//! A picture on the page: a photo or a logo, with what is needed to draw it.
//!
//! # Semantics
//! - A picture is told from others by [`Source::key`]; two with one key show the same.
//! - Its file's bytes are held, not its pixels: [`crate::own::pictures`] reads those when it is drawn.
//! - Without bytes the picture is lost. It is still there: a frame with its name is drawn in its place.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::own::geom::{EPS, Vec2};

/// The files of pictures, by the key of each ([`Source::key`]).
pub type PictureFiles = BTreeMap<[u8; 32], Arc<[u8]>>;

/// A picture as it lies on the page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    /// Its middle.
    pub center: Vec2,
    /// Its width and height before it is turned.
    pub size: Vec2,
    #[serde(default)]
    pub rotation: f64,
    pub name: String,
    #[serde(skip)]
    pub source: Source,
}

/// Where a picture's pixels come from.
#[derive(Clone, Default)]
pub struct Source {
    /// Names the bytes: the same key, the same bytes.
    pub key: [u8; 32],
    /// How many pixels it is wide and high.
    pub px: [u32; 2],
    /// A PNG or JPEG file; `None`: lost.
    pub bytes: Option<Arc<[u8]>>,
}

impl PartialEq for Source {
    fn eq(&self, o: &Source) -> bool {
        (self.key, self.px, self.bytes.is_some()) == (o.key, o.px, o.bytes.is_some())
    }
}

impl std::fmt::Debug for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, ..] = self.key;
        write!(f, "Source({a:02x}{b:02x}, {:?}, {:?} bytes)", self.px, self.bytes.as_ref().map(|b| b.len()))
    }
}

/// Which way from the middle each corner lies: the upper left one, then clockwise.
const CORNERS: [(f64, f64); 4] = [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)];

impl Picture {
    /// Its corners on the page: the picture's own upper left one, then clockwise.
    pub fn corners(&self) -> [Vec2; 4] {
        CORNERS.map(|(x, y)| self.center + Vec2::new(self.size.x * x / 2.0, self.size.y * y / 2.0).rotate(self.rotation))
    }

    /// It with corner `corner` (in the order of [`Picture::corners`]) dragged to `to`, the opposite one staying where it
    /// is. It keeps its shape unless `free`. `None`: nothing would be left of it.
    pub fn with_corner(&self, corner: usize, to: Vec2, free: bool) -> Option<Picture> {
        let (x, y) = *CORNERS.get(corner)?;
        let fixed = *self.corners().get((corner + 2) % 4)?;
        let to = (to - fixed).rotate(-self.rotation);
        let dragged = Vec2::new(to.x * x, to.y * y);
        let size = if free {
            dragged
        } else {
            // As far as the dragged point reaches along the diagonal.
            let along = dragged.dot(self.size) / self.size.dot(self.size);
            self.size * along
        };
        let there = size.is_finite() && size.x > EPS && size.y > EPS;
        let center = fixed + Vec2::new(size.x * x / 2.0, size.y * y / 2.0).rotate(self.rotation);
        there.then(|| Picture { center, size, ..self.clone() })
    }
}
