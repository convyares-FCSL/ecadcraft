//! A box square to the design, in its millimetres.
//!
//! # Semantics
//! - x is to the right, z is up and the front looks towards negative y: the cabinet's own directions, whichever the design has them (`front`).

/// A box square to the design, named as its body.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub name: String,
    pub min: [f64; 3],
    pub max: [f64; 3],
}

impl Block {
    /// The box round `blocks`, named `name`; `None` round nothing.
    pub fn around<'a>(name: &str, blocks: impl Iterator<Item = &'a Block>) -> Option<Block> {
        blocks.fold(None, |all: Option<Block>, b| {
            let (min, max) = all.map_or((b.min, b.max), |a| (a.min, a.max));
            let low = [min[0].min(b.min[0]), min[1].min(b.min[1]), min[2].min(b.min[2])];
            let high = [max[0].max(b.max[0]), max[1].max(b.max[1]), max[2].max(b.max[2])];
            Some(Block { name: name.to_string(), min: low, max: high })
        })
    }

    /// Length (x), width (y) and height (z).
    pub fn size(&self) -> [f64; 3] {
        [self.max[0] - self.min[0], self.max[1] - self.min[1], self.max[2] - self.min[2]]
    }

    pub fn centre(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| (self.min[k] + self.max[k]) / 2.0)
    }
}
