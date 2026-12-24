//! The colour each PLC type is marked with on screen (Settings ▸ Content ▸ PLC): on a slot's tile, on the buttons that
//! add one, beside its type in Properties and in the channels table. Its words are always beside it.

use ecad_electrical::defaults::plc::TypeColour;
use ecad_electrical::plc::rack::CardType;
use ecad_model::Document;
use ecad_widgets::tokens::hue::{self, Hue};

/// Every type's hue as the project sets it; a type set to `none` has none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Colours(Vec<(CardType, Hue)>);

impl Colours {
    pub fn of(doc: &Document) -> Self {
        const OTHERS: [CardType; 6] =
            [CardType::Mixed, CardType::Position, CardType::Drive, CardType::Measurement, CardType::SafetyLogic, CardType::Custom];
        Self(CardType::ALL.into_iter().chain(OTHERS).filter_map(|t| Some((t, hue_of(t.colour(doc))?))).collect())
    }

    pub fn hue(&self, t: CardType) -> Option<Hue> {
        self.0.iter().find(|(x, _)| *x == t).map(|(_, h)| *h)
    }

    /// The hue of the type whose code is `code` (`DQ`).
    pub(crate) fn of_code(&self, code: &str) -> Option<Hue> {
        self.0.iter().find(|(x, _)| x.code() == code).map(|(_, h)| *h)
    }
}

/// The hue a colour's word names.
pub(crate) fn hue_of(c: TypeColour) -> Option<Hue> {
    Some(match c {
        TypeColour::None => return None,
        TypeColour::Blue => hue::BLUE,
        TypeColour::Green => hue::GREEN,
        TypeColour::Teal => hue::TEAL,
        TypeColour::Yellow => hue::YELLOW,
        TypeColour::Orange => hue::ORANGE,
        TypeColour::Brown => hue::BROWN,
        TypeColour::Purple => hue::PURPLE,
        TypeColour::Grey => hue::GREY,
    })
}
