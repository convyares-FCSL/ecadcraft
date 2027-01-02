//! The lists of a library that a drawing is read by, and its title blocks, as a project keeps them in its copy of a layer ([`LayerList`]).
//!
//! # Semantics
//! - A row is its cells as they were written, by the word of the column, so the reader of a list reads it there too. The first column is
//!   the row's key, and stands there alone. A figure is in the unit the program has it in, since a project keeps no units beside its figures.
//! - A row that does not read is left out of the copy, as it is out of the list.

use std::collections::BTreeMap;

use ecad_model::objects::shipped_title_block;
use ecad_model::objects::title_block::TitleBlockLayout;
use ecad_model::{LayerList, Properties, RowKey};

use super::{Kind, LIST, LibraryError, LibraryFile};
use crate::contents::{Contents, Written};
use crate::lists::{ChannelPoints, Colour, Listing, Potential, Scheme};
use crate::table::{Is, Record, Value};
use crate::units;

type Rows = BTreeMap<RowKey, Properties>;

impl LibraryFile {
    /// Its lists for a project's copy of it ([`ecad_model::LayerCopy::lists`]); one with no rows is left out.
    ///
    /// # Errors
    /// The rows can't be read.
    pub fn copied_lists(&self) -> Result<BTreeMap<LayerList, Rows>, LibraryError> {
        let all = [
            (LayerList::ConductorColours, self.copied::<Colour>()?),
            (LayerList::CoreSchemes, self.copied::<Scheme>()?),
            (LayerList::ChannelPoints, self.copied::<ChannelPoints>()?),
            (LayerList::Potentials, self.copied::<Potential>()?),
        ];
        Ok(all.into_iter().filter(|(_, rows)| !rows.is_empty()).collect())
    }

    /// Its title blocks, each under the frame whose block it is, for a project's copy of it. Of two for one frame the first by its file's name
    /// is taken; one that does not read is left out.
    ///
    /// # Errors
    /// The rows can't be read.
    pub fn title_blocks(&self) -> Result<BTreeMap<String, TitleBlockLayout>, LibraryError> {
        let (start, mut files) = (Kind::File.key("title_blocks/"), Vec::new());
        self.rows()?.text_rows_from(LIST, &start, &mut |key, _| {
            files.push(key.to_string());
            Ok(())
        })?;
        let mut out = BTreeMap::new();
        for key in files {
            let says = self.thing(&key)?;
            let text = says.as_ref().and_then(|t| t.get("text")).and_then(toml::Value::as_str);
            if let Some(block) = text.and_then(|t| shipped_title_block::read(t).ok()) {
                out.entry(block.frame).or_insert(block.block);
            }
        }
        Ok(out)
    }

    fn copied<T: Listing>(&self) -> Result<Rows, LibraryError> {
        Ok(rows(self.list::<T>()?.0.iter()))
    }
}

impl Contents {
    /// As [`LibraryFile::title_blocks`].
    #[must_use]
    pub fn title_blocks(&self) -> BTreeMap<String, TitleBlockLayout> {
        let mut out = BTreeMap::new();
        for kept in self.kept.iter().filter(|k| k.file.starts_with("title_blocks/")) {
            if let Ok(block) = shipped_title_block::read(&kept.is.text) {
                out.entry(block.frame).or_insert(block.block);
            }
        }
        out
    }

    /// The same lists of a library that was read and checked, without what the check left out.
    #[must_use]
    pub fn copied_lists(&self) -> BTreeMap<LayerList, Rows> {
        fn of<T: Listing>(c: &Contents) -> Rows {
            rows(T::of(c).iter().map(|placed| &placed.is))
        }
        let all = [
            (LayerList::ConductorColours, of::<Colour>(self)),
            (LayerList::CoreSchemes, of::<Scheme>(self)),
            (LayerList::ChannelPoints, of::<ChannelPoints>(self)),
            (LayerList::Potentials, of::<Potential>(self)),
        ];
        all.into_iter().filter(|(_, rows)| !rows.is_empty()).collect()
    }

    /// Its default values as the text of a `defaults.toml`, without what the check left out.
    #[must_use]
    pub fn defaults_text(&self) -> String {
        crate::text::defaults(self.defaults.iter().map(|d| (d.is.key.as_str(), &d.is.is)))
    }
}

/// `of` as a project keeps the rows.
fn rows<'r, T: Listing>(of: impl Iterator<Item = &'r T>) -> Rows {
    let key = T::COLUMNS.first().copied().unwrap_or_default();
    let cells = |r: &T| r.cells().iter().filter(|(word, _)| *word != key).map(|(word, w)| (word.clone(), text::<T>(word, w))).collect();
    of.filter_map(|r| Some((r.key().parse().ok()?, cells(r)))).collect()
}

/// The rows of a copied list, as the library itself would read them. What does not read is not in them.
fn read<T: Listing>(rows: &Rows) -> Vec<T> {
    let row = |(key, cells): (&RowKey, &Properties)| {
        let mut row = T::default();
        let first = T::COLUMNS.first().copied().unwrap_or_default();
        row.set(first, Value::Words(key.as_str())).ok()?;
        cells.iter().all(|(word, text)| row.set(word, Value::Words(text)).is_ok()).then_some(row)
    };
    rows.iter().filter_map(row).collect()
}

/// The colour schemes of cores that a project's copy has.
#[must_use]
pub fn copied_schemes(rows: &BTreeMap<RowKey, Properties>) -> Vec<Scheme> {
    read(rows)
}

/// The points of a PLC channel that a project's copy has, by how it is wired.
#[must_use]
pub fn copied_channel_points(rows: &BTreeMap<RowKey, Properties>) -> Vec<ChannelPoints> {
    read(rows)
}

/// The cell `w` of column `word`, a figure in the program's unit.
fn text<T: Record>(word: &str, w: &Written) -> String {
    let own = match T::column(word) {
        Some(Is::Figure(own)) => units::known(own),
        _ => None,
    };
    let figure = own.zip(w.unit).and_then(|(own, unit)| unit.to(w.text.parse().ok()?, own));
    figure.map_or_else(|| w.text.clone(), |x| x.to_string())
}
