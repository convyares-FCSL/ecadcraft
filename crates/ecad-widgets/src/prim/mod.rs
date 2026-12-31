//! The nine primitives: [`fn@button`], [`icon_button`], [`pill`], [`chip`],
//! [`badge`], [`fn@field`], [`fn@segmented`], [`keycap`], [`fn@row`]; and the set-versus-read pair
//! [`read_value`] (a value read from the drawing: plain text, a go-to) and [`provisional`].
//!
//! Each returns an `egui::Response` (or a small struct holding one) and carries an accessible
//! label, so tests and the control channel find it by label. Sizes, radii, colours and fonts come
//! from `ecad-widgets` only.
//!
//! The [`kit`] module: [`SectionHeader`], [`property_row`] and [`PropertyGrid`],
//! [`ListRow`], [`caption`], [`heading`], [`body`] and [`note`], [`Checkbox`], [`Radio`] and
//! [`SearchField`].
//!
//! [`choice_cards`]: a radio group drawn as [`ChoiceCard`]s, a title and one line each ([`choice_cards_stacked`]: always one above the other).
//!
//! [`fn@tabs`]: the named tabs of a page or a panel with several subjects.
//!
//! The [`mod@mark`] module: the status [`Mark`], a shape that carries a state beside its colour.
//!
//! A primitive's [`Look`] can be forced (hover, pressed, focus) so the showcase and screenshots
//! show every state without a pointer; ordinary code leaves it at [`Look::Auto`].

pub(crate) mod button;
pub(crate) mod choice_card;
pub(crate) mod field;
pub(crate) mod kit;
pub(crate) mod label;
pub mod mark;
pub(crate) mod row;
pub(crate) mod segmented;
pub(crate) mod tabs;

pub use button::{Button, IconButton, Kind, button, icon_button};
pub use choice_card::{CARD_MIN, ChoiceCard, choice_cards, choice_cards_stacked};
pub use field::{Field, FieldKind, field};
pub use kit::{
    Checkbox, GridRows, ListRow, PropertyGrid, Radio, SearchField, SectionHeader, SectionResponse, body, caption, heading, note, property_row,
};
pub use label::{Chip, ChipResponse, KeycapSize, badge, chip, keycap, keycap_width, paint_keycap, pill};
pub use mark::{Mark, mark};
pub use row::{RowKind, RowSpec, picked, picked_bar, provisional, read_value, row};
pub use segmented::{Segmented, SegmentedResponse, segmented};
pub use tabs::{Tab, tabs};

use crate::tokens::ui_type::TypeStyle;
use ecad_model::palette::Color;
use egui::{Color32, Galley, Response, Ui, WidgetInfo};
use std::sync::Arc;

/// A state a primitive is drawn in. `Auto` follows the pointer and keyboard; the others force a
/// look (the showcase draws every state with them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Auto,
    Hover,
    Pressed,
    Focus,
}

impl Look {
    pub(crate) fn hovered(self, r: &Response) -> bool {
        match self {
            Look::Auto => r.hovered(),
            Look::Hover => true,
            Look::Pressed | Look::Focus => false,
        }
    }
    pub(crate) fn pressed(self, r: &Response) -> bool {
        match self {
            Look::Auto => r.is_pointer_button_down_on(),
            Look::Pressed => true,
            Look::Hover | Look::Focus => false,
        }
    }
    pub(crate) fn focused(self, r: &Response) -> bool {
        match self {
            Look::Auto => r.has_focus(),
            Look::Focus => true,
            Look::Hover | Look::Pressed => false,
        }
    }
}

/// The status tone of a pill or badge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Ok,
    Warning,
    Error,
    Provisional,
    Agent,
}

impl Tone {
    pub const ALL: [Tone; 6] = [Tone::Neutral, Tone::Ok, Tone::Warning, Tone::Error, Tone::Provisional, Tone::Agent];

    /// The tone's text colour.
    pub fn text(self) -> Color {
        let s = crate::SHELL;
        match self {
            Tone::Neutral => s.text_2,
            Tone::Ok => s.ok,
            Tone::Warning => s.warning,
            Tone::Error => s.error,
            Tone::Provisional => s.provisional,
            Tone::Agent => s.agent,
        }
    }

    /// The tone's ground: `raised` when neutral, else its colour at the soft opacity.
    pub fn ground(self) -> Color {
        match self {
            Tone::Neutral => crate::SHELL.raised,
            t => t.text().at_percent(crate::SHELL.pill_percent),
        }
    }

    /// A readable name ("warning").
    pub fn name(self) -> &'static str {
        match self {
            Tone::Neutral => "neutral",
            Tone::Ok => "ok",
            Tone::Warning => "warning",
            Tone::Error => "error",
            Tone::Provisional => "provisional",
            Tone::Agent => "agent",
        }
    }
}

/// `text` laid out on one line in a UI type style; its colour is given when it is painted.
pub(crate) fn galley(ui: &Ui, text: &str, style: TypeStyle) -> Arc<Galley> {
    let font = crate::fonts::font(ui.ctx(), style);
    ui.painter().layout_no_wrap(text.to_string(), font, Color32::PLACEHOLDER)
}

/// Give `response`'s accessibility node the app's own stable id (AccessKit's author id). Tests and the control
/// channel find a control by it, while its accessible name stays the translated words a screen reader says.
pub fn author_id(response: &Response, id: &str) {
    let id = id.to_string();
    response.ctx.accesskit_node_builder(response.id, |node| node.set_author_id(id));
}

/// Give `response` its accessible role, state and label, and an optional description (a disabled
/// control's reason, an invalid field's message).
pub(crate) fn accessible(response: &Response, info: impl Fn() -> WidgetInfo, description: Option<&str>) {
    response.widget_info(info);
    if let Some(d) = description {
        let d = d.to_string();
        response.ctx.accesskit_node_builder(response.id, |node| node.set_description(d));
    }
}
