// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! Named entries of a drawing: layers, line types, text styles, blocks and groups, and the tables they are kept in.

use std::collections::BTreeMap;
use std::ops::{Deref, DerefMut};

use serde::{Deserialize, Serialize};

use super::color::Color;
use super::{EntityStore, Handle, Lineweight};
use crate::own::geom::Vec3;

/// A layer: how the shapes on it look when they say "by layer", and whether they show, print and can be changed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Layer {
    pub name: String,
    /// A colour of its own, never "by layer" or "by block".
    pub color: Color,
    pub linetype: String,
    pub lineweight: Lineweight,
    pub on: bool,
    pub frozen: bool,
    pub locked: bool,
    pub plot: bool,
    /// Percent, 0 to 90.
    pub transparency: u8,
    pub description: String,
    /// An upright rectangle on it stays one when a grip of it is dragged.
    pub keeps_rectangles: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Layer {
            name: "0".into(),
            color: Color::Index(7),
            linetype: "Continuous".into(),
            lineweight: Lineweight::Default,
            on: true,
            frozen: false,
            locked: false,
            plot: true,
            transparency: 0,
            description: String::new(),
            keeps_rectangles: false,
        }
    }
}

impl Layer {
    /// A layer with every property at its default.
    pub fn new(name: &str) -> Self {
        Layer { name: name.into(), ..Default::default() }
    }

    /// Whether its shapes show.
    pub fn visible(&self) -> bool {
        self.on && !self.frozen
    }
}

/// A line type: its dashes (above 0), gaps (below 0) and dots (0) in drawing units, repeated along the line. Empty: solid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Linetype {
    pub name: String,
    pub description: String,
    pub pattern: Vec<f64>,
}

impl Linetype {
    /// The solid line.
    pub fn continuous() -> Self {
        Linetype::simple("Continuous", "Solid line", &[])
    }

    /// A line type of these dashes, gaps and dots.
    pub fn simple(name: &str, description: &str, pattern: &[f64]) -> Self {
        Linetype { name: name.into(), description: description.into(), pattern: pattern.to_vec() }
    }

    /// How long the pattern is before it repeats.
    pub fn pattern_length(&self) -> f64 {
        self.pattern.iter().map(|d| d.abs()).sum()
    }
}

/// A text style: the font, and what new text in it starts with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TextStyle {
    pub name: String,
    /// A font file, a font family, or the drafting font's name.
    pub font: String,
    /// 0: each text has its own.
    pub height: f64,
    pub width_factor: f64,
    /// Slant in radians.
    pub oblique: f64,
    pub backwards: bool,
    pub upside_down: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle {
            name: super::entity::standard(),
            font: crate::own::text::BUILTIN_FONT.into(),
            height: 0.0,
            width_factor: 1.0,
            oblique: 0.0,
            backwards: false,
            upside_down: false,
        }
    }
}

/// A block: shapes drawn as one wherever it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub name: String,
    /// The point of the block that lands on a placed symbol's position.
    pub base: Vec3,
    pub entities: EntityStore,
    pub description: String,
    /// Whether Explode may take a placed one apart.
    pub explodable: bool,
}

impl Block {
    /// An empty block with its base at the origin.
    pub fn new(name: &str) -> Self {
        Block { name: name.into(), base: Vec3::ZERO, entities: EntityStore::new(), description: String::new(), explodable: true }
    }
}

/// Shapes selected together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub name: String,
    pub description: String,
    /// Whether picking one of them picks them all.
    pub selectable: bool,
    pub members: Vec<Handle>,
}

/// An entry of a [`NamedList`].
pub trait Named {
    /// What it is looked up by.
    fn name(&self) -> &str;
}

macro_rules! named_by_field {
    ($($t:ty),*) => {$(
        impl Named for $t {
            fn name(&self) -> &str {
                &self.name
            }
        }
    )*};
}
named_by_field!(Layer, Linetype, TextStyle);

/// Named entries in their own order. It reads and changes as a `Vec`, and finds the first entry of a name without case.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedList<T>(Vec<T>);

impl<T: Named> NamedList<T> {
    /// The first entry named `name`.
    pub fn by_name(&self, name: &str) -> Option<&T> {
        self.0.iter().find(|t| t.name().eq_ignore_ascii_case(name))
    }

    /// The first entry named `name`, to change.
    pub fn by_name_mut(&mut self, name: &str) -> Option<&mut T> {
        self.0.iter_mut().find(|t| t.name().eq_ignore_ascii_case(name))
    }
}

impl<T> Deref for NamedList<T> {
    type Target = Vec<T>;
    fn deref(&self) -> &Vec<T> {
        &self.0
    }
}

impl<T> DerefMut for NamedList<T> {
    fn deref_mut(&mut self) -> &mut Vec<T> {
        &mut self.0
    }
}

impl<T> From<Vec<T>> for NamedList<T> {
    fn from(list: Vec<T>) -> Self {
        NamedList(list)
    }
}

impl<T> FromIterator<T> for NamedList<T> {
    fn from_iter<I: IntoIterator<Item = T>>(it: I) -> Self {
        NamedList(it.into_iter().collect())
    }
}

impl<'a, T> IntoIterator for &'a NamedList<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

/// Entries by name. It reads and changes as a `BTreeMap`; [`NamedMap::by_name`] looks without case.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedMap<V>(BTreeMap<String, V>);

impl<V> NamedMap<V> {
    /// The entry named exactly `name`, else the first in name order that differs only by case.
    pub fn by_name(&self, name: &str) -> Option<&V> {
        self.0.get(name).or_else(|| self.0.iter().find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v))
    }
}

impl<V> Default for NamedMap<V> {
    fn default() -> Self {
        NamedMap(BTreeMap::new())
    }
}

impl<V> Deref for NamedMap<V> {
    type Target = BTreeMap<String, V>;
    fn deref(&self) -> &BTreeMap<String, V> {
        &self.0
    }
}

impl<V> DerefMut for NamedMap<V> {
    fn deref_mut(&mut self) -> &mut BTreeMap<String, V> {
        &mut self.0
    }
}

impl<V> FromIterator<(String, V)> for NamedMap<V> {
    fn from_iter<I: IntoIterator<Item = (String, V)>>(it: I) -> Self {
        NamedMap(it.into_iter().collect())
    }
}
