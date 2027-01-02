//! Measuring and finding fonts, by the names ECAD uses.

use crate::own::text::{self, Font, Fonts};

pub use crate::own::text::{BUILTIN_FONT, Face, SubsetEmbedding};

/// A font as a text style names it; one that is not found is the built-in font.
#[derive(Clone, Debug)]
pub struct TextFont(Option<Font>);

impl TextFont {
    pub fn resolve(name: &str) -> TextFont {
        TextFont(Fonts::shared().find(name))
    }

    /// Whether the font has a sign for `c`; `None` when it is not a font file's.
    pub fn has_glyph(&self, c: char) -> Option<bool> {
        match self.0.as_ref()? {
            Font::File(face) => Some(face.glyph_of(c).is_some()),
            Font::Shx(_) => None,
        }
    }
}

/// How wide `text` is in `font`.
pub fn text_width(font: &TextFont, text: &str, height: f64, width_factor: f64) -> f64 {
    text::width(Fonts::shared(), font.0.as_ref(), text, height, width_factor)
}

/// How far `font` reaches below the baseline at `height`: a text that stands on its bottom is drawn that much higher.
pub fn text_depth(font: &TextFont, height: f64) -> f64 {
    font.0.as_ref().and_then(Font::descent).unwrap_or(text::DEPTH) * height
}

/// How wide `text` is in the built-in font.
pub fn line_width(text: &str, height: f64, width_factor: f64) -> f64 {
    text::width(Fonts::shared(), None, text, height, width_factor)
}

/// TrueType fonts, installed or the program's own.
pub mod ttf {
    use std::sync::OnceLock;

    use super::{Font, Fonts};

    pub use crate::own::text::OwnFace as EmbeddedFace;

    /// The program's own faces are given once.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
    #[error("the program's own fonts were given before")]
    pub struct FacesAlreadyRegistered;

    static FACES: OnceLock<&'static [EmbeddedFace]> = OnceLock::new();

    /// Gives the program's own faces, before any text is drawn. No installed font is read for it.
    ///
    /// # Errors
    /// They were given before; the first ones stay.
    pub fn register_faces(faces: &'static [EmbeddedFace]) -> Result<(), FacesAlreadyRegistered> {
        FACES.set(faces).map_err(|_| FacesAlreadyRegistered)?;
        Fonts::shared().carry(faces);
        Ok(())
    }

    /// Starts listing the installed fonts on a thread of its own, so that who first asks for one does not wait for all of it.
    /// It opens every font file of the computer: a window calls it once its first page is shown.
    pub fn list_installed_ahead() {
        Fonts::shared().list_ahead();
    }

    /// Whether the installed fonts have been listed.
    pub fn installed_listed() -> bool {
        Fonts::shared().listed()
    }

    /// The faces given with [`register_faces`].
    pub fn embedder_faces() -> &'static [EmbeddedFace] {
        FACES.get().copied().unwrap_or(&[])
    }

    /// The font file's face called `name`.
    pub fn find(name: &str) -> Option<Font> {
        Fonts::shared().find(name).filter(|f| matches!(f, Font::File(_)))
    }
}
