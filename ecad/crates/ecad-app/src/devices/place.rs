//! Placing from the Devices list: a row's click, its Place button, a drag onto the page and the ribbon's Place all start
//! Place Symbol for the device's next symbol ([`next_symbol`]) and end after it, so each is one undo step.
//!
//! A drag starts the same tool as a click does. The row lets go of the drag and the drawing takes it over once the pointer
//! is over the page ([`App::drop_dragged`]), so the page shows the symbol at the cursor, snapped, as it does for a click;
//! letting go there answers the tool's point.

use ecad_canvas::Input;
use ecad_electrical::devices::next_symbol::{self, Next, NextSymbol, NoSymbol, NoneLeft, What};
use ecad_electrical::symbols::StarterKey;
use ecad_model::{DeviceId, Document, PageId};
use ecad_text_macros::tr;
use eframe::egui;

use crate::error::AppError;
use crate::library::search::Pick;
use crate::shell::app::App;

/// Whether a device's symbols are drawn on page `page`: a schematic or single-line page, not a panel layout or a report.
pub(crate) fn takes_symbols(doc: &Document, page: PageId) -> bool {
    matches!(doc.pages().get(&page).map(|x| &x.kind), Some(ecad_model::PageKind::Schematic))
        && ecad_electrical::styles::page::type_of(doc, page) != ecad_model::StyleRef::Builtin(ecad_electrical::styles::page::REPORT.into())
}

/// Why a device has nothing to place, for a greyed button.
pub(crate) fn why_words(why: NoneLeft) -> &'static str {
    match why {
        NoneLeft::Drawn => tr!("devices.place.fully_drawn"),
        NoneLeft::FewMain => tr!("devices.place.few_main"),
        NoneLeft::NoContactsListed => tr!("devices.place.no_contacts_listed"),
        NoneLeft::Strip => tr!("devices.place.a_strip"),
        NoneLeft::Busbar => tr!("devices.place.a_busbar"),
    }
}

/// Why a contact of a device's list cannot be placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CannotPlace {
    Contact(NoSymbol),
    /// The page shown is a panel layout or a report.
    Page,
}

impl CannotPlace {
    /// For its greyed row.
    pub(crate) fn words(&self) -> String {
        match self {
            CannotPlace::Contact(NoSymbol::FewMain) => tr!("devices.place.few_main").to_string(),
            CannotPlace::Contact(NoSymbol::Kind) => tr!("devices.place.no_symbol_draws_it").to_string(),
            CannotPlace::Contact(NoSymbol::Taken(l)) => tr!("devices.place.number_taken", n = l.clone()),
            CannotPlace::Page => tr!("devices.place.open_a_schematic_page").to_string(),
        }
    }
}

/// A symbol in words: `NO contact 13/14`.
pub(crate) fn words(n: &NextSymbol) -> String {
    let name = match &n.what {
        What::Starter(_) => crate::text::label(n.name()).to_string(),
        What::Project { name, .. } => name.clone(),
    };
    if let Some(pin) = &n.pin {
        return format!("{name} {pin}");
    }
    // A half's pins as a span: their names are on the page.
    match n.labels.as_slice() {
        [] => name,
        [first, .., last] if n.labels.len() > 3 => format!("{name} {first}\u{2026}{last}"),
        some => format!("{name} {}", some.join("/")),
    }
}

/// What a device has still to draw, in words: `NO contact 13/14`, or each choice.
pub(crate) fn next_words(next: &Next) -> Option<String> {
    match next {
        Next::Symbols(v) => Some(v.iter().map(words).collect::<Vec<_>>().join(tr!("devices.place.or"))),
        Next::Any => Some(tr!("devices.place.any_symbol").to_string()),
        Next::None(_) => None,
    }
}

/// [`next_words`] for a list's row, short: a contact by its numbers (`NO 13/14`), a choice by its names (`NO or NC`).
pub(crate) fn row_words(next: &Next) -> Option<String> {
    let short = |n: &NextSymbol| match n.what {
        What::Starter(StarterKey::No) => "NO".to_string(),
        What::Starter(StarterKey::Nc) => "NC".to_string(),
        What::Starter(StarterKey::Co) => "CO".to_string(),
        // A channel by its number: its symbol's name fills the row.
        What::Starter(k) if ecad_electrical::plc::points::cell_of(k).is_some() && n.pin.is_some() => {
            tr!("devices.place.channel_n", n = n.pin.clone().unwrap_or_default())
        }
        _ => words(&NextSymbol { labels: Vec::new(), ..n.clone() }),
    };
    match next.symbols() {
        [] => next_words(next),
        [n] if matches!(n.what, What::Starter(StarterKey::No | StarterKey::Nc | StarterKey::Co)) => {
            Some(format!("{} {}", short(n), n.labels.join("/")))
        }
        several => Some(several.iter().map(short).collect::<Vec<_>>().join(tr!("devices.place.or"))),
    }
}

impl App {
    /// Place what device `d` has still to draw on the page shown: its one symbol goes to the cursor, and a choice of
    /// several opens in the symbol search's second step.
    pub(crate) fn place_device(&mut self, d: DeviceId, dragged: bool) {
        let Some(p) = self.project.clone() else { return };
        let Ok(next) = p.read(&mut self.cad.session, |p, _| next_symbol::next(p.ledger.document(), d)) else { return };
        match next {
            Next::Symbols(v) if v.len() == 1 => {
                let Some(n) = v.first() else { return };
                let key = match n.what {
                    What::Starter(k) => Some(k),
                    What::Project { .. } => None,
                };
                let what = n.pin.clone().unwrap_or_else(|| n.key());
                self.shell.tools.placing.dragged = self.start_next(d, &what, key).is_ok() && dragged;
            }
            Next::Symbols(_) | Next::Any => {
                if self.cad.session.running.is_some() {
                    self.cad.session.cancel();
                }
                self.search.open = true;
                self.search.focus = true;
                self.search.picked = Some(Pick::Next(d));
            }
            Next::None(why) => self.cad.session.echo(why_words(why)),
        }
    }

    /// Place the contact `pin` (`21/22`) of device `d`'s list, which `symbol` draws: it goes to the cursor.
    pub(crate) fn place_contact(&mut self, d: DeviceId, pin: &str, symbol: StarterKey, dragged: bool) {
        self.shell.tools.placing.dragged = self.start_next(d, pin, Some(symbol)).is_ok() && dragged;
    }

    /// Start Place Symbol with the one symbol `key` of device `d`, or a contact, terminal or channel of it by its number (`21/22`): the next point places it and ends the tool.
    ///
    /// # Errors
    /// The command's refusal, echoed too.
    pub(crate) fn start_next(&mut self, d: DeviceId, key: &str, symbol: Option<StarterKey>) -> Result<(), AppError> {
        if self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        self.shell.tools.placing.symbol = symbol;
        let answers = [Input::Keyword(ecad_engine::devices::ONE_SYMBOL.into()), Input::Text(d.hex()), Input::Text(key.to_string())];
        let r =
            self.cad.session.start("place").and_then(|()| answers.into_iter().try_for_each(|a| self.cad.session.input(a))).map_err(|e| e.to_string());
        if let Err(e) = &r {
            self.cad.session.cancel();
            self.cad.session.echo(e.clone());
        }
        self.command.focus_drawing = true;
        self.after_logic();
        r.map_err(AppError::refused)
    }

    /// The pointer let go of a symbol dragged off the Devices list: over the page it is placed where the cursor is,
    /// snapped as a click is; anywhere else the tool ends and nothing changes.
    pub(crate) fn drop_dragged(&mut self, ctx: &egui::Context, page: Option<egui::Rect>) {
        if !self.shell.tools.placing.dragged {
            return;
        }
        let placing = self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("place"));
        let (down, at) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.interact_pos()));
        let over =
            at.is_some_and(|at| page.is_some_and(|r| r.contains(at)) && ctx.layer_id_at(at).is_none_or(|l| l.order == egui::Order::Background));
        if placing && down {
            // Only the widget being dragged follows the pointer while its button is down: over the page, the drawing.
            if over && let Some(drawing) = ctx.viewport(|v| v.hits.drag.map(|w| w.id)) {
                ctx.set_dragged_id(drawing);
            }
            return;
        }
        self.shell.tools.placing.dragged = false;
        if !placing {
            return;
        }
        let r = match self.cad.canvas.cursor {
            Some(p) if over => self.cad.session.input(Input::Point(p)),
            _ => {
                self.cad.session.cancel();
                Ok(())
            }
        };
        if let Err(e) = r {
            self.cad.session.echo(e.to_string());
        }
        self.after_logic();
    }
}
