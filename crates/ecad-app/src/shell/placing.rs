//! Placing a device while Place Symbol runs: the symbol is chosen in the Symbol library card
//! ([`crate::shell::symbol_library`]), and what can be given before the click is set in the Device card
//! ([`crate::inspector::placing_view`]).
//!
//! - **The symbol** ([`Step::Symbol`]): the tool asks for one (Device), or the person wants another (P, Change). The
//!   Symbol library opens where it stands, its search empty and the group of the symbol used last unfolded.
//!   What is typed over the page is typed in its search ([`App::search_keys`]); the page keeps the keyboard. Enter takes
//!   the first tile shown; with no match the tool offers no symbol until one is chosen.
//! - **The point** ([`Step::Point`]): the symbol is on the cursor. The Device card says what the click makes, and sets
//!   what it is placed as, its tag, its contacts and how it is turned. What the tool asks beyond that (a node, a second
//!   coil) is asked in the tool card.
//! - **The cards** opened for it, and the search, are put back as they were once the tool ends ([`Lent`]); one the
//!   person opened or closed meanwhile stays as they left it.
//!
//! Update map: what the symbol can be placed as is read from the project when the symbol or the project's change count
//! moved; the device being placed when the prompt or the page moved too.

use ecad_canvas::Input;
use ecad_electrical::symbols;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{line, radius, space};
use eframe::egui;

use crate::library::browser::Tile;
use crate::library::search::{Choice, Pick};
use crate::shell::app::App;
use crate::shell::cards::{Card, Lent};
use crate::shell::symbol_library::Heading;

/// The words of the tool's options that the Device card sets by.
const DEVICE: &str = "Device";
const NEW: &str = "New";

/// What Place Symbol is at.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    /// It does not run.
    #[default]
    Idle,
    /// A symbol is chosen in the Symbol library.
    Symbol,
    /// The symbol chosen waits for its point, or for an answer about it.
    Point,
}

/// What is typed in the Device card for the device being placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Tag,
    Contacts,
}

/// Something typed there that was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refused {
    pub field: Field,
    pub typed: String,
    pub why: String,
}

/// What is kept of placing between frames.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// The symbol chosen for the running Place Symbol, when the window knows it.
    pub symbol: Option<symbols::StarterKey>,
    /// The project's own symbol chosen instead.
    pub(crate) own: Option<OwnSymbol>,
    /// The person wants another symbol while the tool asks for a point (Change, P).
    pub again: bool,
    /// The Symbol library was opened for the choice being made.
    choosing: bool,
    /// The device was picked in a list, and the tool places the one symbol for it.
    pub(crate) one_device: bool,
    /// The symbol was dragged off the Devices list and the pointer is still down: letting go places it there.
    pub dragged: bool,
    /// The cards as they were before the tool opened some.
    lent: Option<Before>,
    /// What the symbol can be placed as, for (symbol, change count).
    choices: Option<((symbols::StarterKey, u64), Vec<Choice>)>,
    /// How many times that was read from the project (tests).
    pub reads: u64,
    /// What the project says of the device being placed, for the prompt, symbol, page and change count it was read at.
    pub(crate) device: Option<(ReadAt, Read)>,
    /// What was typed in the Device card and refused.
    pub(crate) refused: Option<Refused>,
    /// What is being typed there and not confirmed yet.
    pub(crate) typing: Option<(Field, String)>,
    /// What was typed at the command line last frame while the tool asked for a symbol: the
    /// answer it took when the prompt moved on.
    typed: Option<String>,
}

/// The window as it was before the tool opened cards.
#[derive(Debug, Clone)]
struct Before {
    cards: Lent,
    query: String,
    /// The heading unfolded for the symbol being placed.
    unfolded: Option<Heading>,
}

/// A symbol of the project, as the cards name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OwnSymbol {
    pub key: String,
    pub name: String,
}

/// What [`Read`] was read for: the prompt, the symbol, the page shown and the change count.
type ReadAt = (String, Option<symbols::StarterKey>, Option<ecad_model::PageId>, u64);

/// The device being placed, as the project has it.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Read {
    /// Its contacts, when its kind of device has some.
    pub offer: Option<Offer>,
    /// Its function and location, by where the symbol goes.
    pub at: Option<ecad_electrical::locations::PlacedAspects>,
    /// The description of the device the symbol joins; empty when it has none.
    pub description: String,
    /// The tag a new device gets when none is typed.
    pub next: Option<String>,
}

/// The contacts of the device being placed, which the Device panel sets before the click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Offer {
    /// As written: `1NO+1NC`; empty when it lists none.
    pub contacts: String,
    /// What the parts of the device it joins bring, when none is written.
    pub parts: String,
    /// The numbers a new device's first contact takes from them; empty: the symbol's own.
    pub labels: Vec<String>,
}

/// The built-in symbol a typed answer to "Enter symbol" names: its key, or the one symbol the
/// text finds (as the tool takes one match). `None` for a device tag, a project symbol or an
/// answer that matches several.
pub(crate) fn typed_symbol(letters: &symbols::project::Letters, text: &str) -> Option<symbols::StarterKey> {
    let t = text.trim();
    if let Some(s) = symbols::catalogue::by_key(t) {
        return Some(s.key);
    }
    match letters.search(t).as_slice() {
        [one] => Some(one.key),
        _ => None,
    }
}

/// The tag a Place Symbol prompt names ("… (new device -K02, rotation 0)" or "… (joins -K01 as
/// 13/14, …)"), if it names one: a device it joins by its whole name (`-B01 X01`).
pub(crate) fn tag_in(prompt: &str) -> Option<String> {
    if let Some(name) = joined_in(prompt) {
        return Some(name.to_string());
    }
    let (_, after) = prompt.split_once("new device ")?;
    let tag: String = after.chars().take_while(|c| !c.is_whitespace() && *c != ',' && *c != ')').collect();
    (!tag.is_empty()).then_some(tag)
}

/// The device a Place Symbol prompt says the symbol joins, by its whole printed name (`-B01 K1`).
pub(crate) fn joined_in(prompt: &str) -> Option<&str> {
    let (_, rest) = prompt.split_once("joins ")?;
    let name = rest.split_once(", rotation ").map_or(rest, |(n, _)| n);
    Some(name.split_once(" as ").map_or(name, |(n, _)| n))
}

/// The contacts a Place Symbol prompt says the new device is given (`1/2 NC, 1/2 NC`).
fn contacts_in(prompt: &str) -> Option<&str> {
    prompt.split_once(ecad_engine::devices::WITH_CONTACTS)?.1.rsplit_once(", rotation ").map(|(c, _)| c)
}

/// The labels a Place Symbol prompt says the symbol gets when it joins a device ("… (joins -K01 as 13/14, …)").
pub(crate) fn labels_in(prompt: &str) -> Vec<String> {
    let said = prompt.split_once("joins ").and_then(|(_, rest)| rest.split_once(" as ")).and_then(|(_, rest)| rest.split_once(", rotation "));
    said.map(|(l, _)| l.split('/').map(str::to_string).collect()).filter(|v: &Vec<String>| v.iter().all(|l| !l.contains(' '))).unwrap_or_default()
}

/// How a Place Symbol prompt says the symbol is turned: degrees, and whether it is mirrored.
pub(crate) fn turn_in(prompt: &str) -> (u16, bool) {
    let said = prompt.rsplit_once("rotation ").map_or("", |(_, rest)| rest);
    let degrees: String = said.chars().take_while(char::is_ascii_digit).collect();
    (degrees.parse().unwrap_or(0), said.contains("mirrored"))
}

impl App {
    /// What Place Symbol is at, on a page.
    pub fn placing_step(&self) -> Step {
        let placing = self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("place"));
        if !placing || !self.shell.state.workspace.shows_page(self.shell.state.tab()) {
            return Step::Idle;
        }
        let asks_symbol =
            self.cad.session.current_prompt().is_some_and(|p| p.message.starts_with("Enter symbol") && !p.message.contains(" to add to "));
        if asks_symbol || self.shell.tools.placing.again { Step::Symbol } else { Step::Point }
    }

    /// What the project says of the device being placed, read again when the prompt, the page or the project moved.
    pub(crate) fn sync_placing(&mut self) {
        let prompt = self.cad.session.current_prompt().filter(|_| self.placing_step() != Step::Idle);
        let Some((message, keywords)) = prompt.map(|p| (p.message.clone(), p.keywords.clone())) else {
            let st = &mut self.shell.tools.placing;
            (st.device, st.refused, st.typing) = (None, None, None);
            return;
        };
        let key: ReadAt = (message, self.shell.tools.placing.symbol, self.panel.active, self.change_count());
        if self.shell.tools.placing.device.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let joined = joined_in(&key.0);
        let read = |p: &ecad_engine::Project| {
            use ecad_electrical::devices::traits::DeviceKind;
            let doc = p.ledger.document();
            let c = joined.and_then(|tag| ecad_electrical::devices::tags::device_named(doc, tag).ok());
            let device = c.and_then(|c| doc.devices().get(&c));
            Read {
                offer: device.and_then(|d| {
                    let contacts = d.device_type.as_contacts()?.contacts().to_string();
                    let parts = c.and_then(|c| ecad_electrical::references::devices::parse::from_its_parts(doc, c)).unwrap_or_default();
                    Some(Offer { contacts, parts, labels: Vec::new() })
                }),
                at: key.2.map(|page| ecad_electrical::locations::PlacedAspects::of(doc, c, page)),
                description: device.and_then(|d| d.description.as_ref()).map(ToString::to_string).unwrap_or_default(),
                next: key.1.and_then(|k| ecad_engine::devices::draw::next_tag_preview(p, symbols::catalogue::starter(k))),
            }
        };
        let mut device = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| read(p)).ok()).unwrap_or_default();
        if joined.is_none() && keywords.iter().any(|k| k == ecad_engine::devices::CONTACTS) {
            let contacts = contacts_in(&key.0).unwrap_or_default().to_string();
            let symbol = key.1.map(symbols::catalogue::starter);
            let labels = symbol.and_then(|s| ecad_electrical::devices::placing::first_labels(s, &contacts).ok().flatten()).unwrap_or_default();
            device.offer = Some(Offer { contacts, parts: String::new(), labels });
        }
        self.shell.tools.placing.device = Some((key, device));
        self.shell.tools.placing.refused = None;
    }

    /// The function and location the device being placed has once the page is clicked where the pointer is.
    pub(crate) fn placing_at(&self) -> Option<[ecad_electrical::locations::Located; 2]> {
        let (_, device) = self.shell.tools.placing.device.as_ref()?;
        let at = self.cad.canvas.cursor.map(|p| ecad_model::Pt::new(p.x, p.y));
        Some(device.at.as_ref()?.at(at))
    }

    /// Give the device being placed what was typed in `field` of the Device card. The tool goes on; a refusal is said
    /// under the field.
    pub(crate) fn give_placing(&mut self, field: Field, text: &str) {
        self.sync_placing();
        let text = text.trim();
        let refusal = match field {
            Field::Tag => self.give_tag(text),
            Field::Contacts => self.give_contacts(text),
        };
        self.sync_placing();
        self.command.focus_drawing = refusal.is_none();
        self.shell.tools.placing.refused = refusal.map(|why| Refused { field, typed: text.to_string(), why });
        self.after_logic();
    }

    /// The tag of the new device; empty, the next free one. The tag of a device there is asks whether the symbol joins it.
    /// Why it was refused.
    fn give_tag(&mut self, text: &str) -> Option<String> {
        let refusal = self.answer_all([Input::Keyword(ecad_engine::devices::GIVE_TAG.into()), Input::Text(text.into())])?;
        // Refused, the tool would still ask for one.
        let _ = self.cad.session.input(Input::Enter);
        Some(refusal)
    }

    /// The contacts of the device: a device that exists has them set as its panel does afterwards, a new one gets them
    /// with its first symbol. Why they were refused.
    fn give_contacts(&mut self, text: &str) -> Option<String> {
        let offer = self.shell.tools.placing.device.as_ref().and_then(|(_, d)| d.offer.clone())?;
        // The same contacts written another way are no change.
        let read = ecad_electrical::references::devices::parse::parse_offer;
        if text == offer.contacts || read(text).is_ok_and(|new| read(&offer.contacts).is_ok_and(|old| new == old)) {
            return None;
        }
        // Read first: refused, the tool would still ask for them.
        read(text)
            .err()
            .filter(|_| !text.is_empty())
            .map(|e| e.to_string())
            .or_else(|| self.answer_all([Input::Keyword(ecad_engine::devices::CONTACTS.into()), Input::Text(text.into())]))
    }

    /// Give the running tool `answers` one after another, up to the first it refuses: why, as it says itself, asking the same
    /// again.
    fn answer_all<const N: usize>(&mut self, answers: [Input; N]) -> Option<String> {
        let session = &mut self.cad.session;
        let asked = |s: &ecad_canvas::Session| s.current_prompt().map(|p| p.message);
        for answer in answers {
            let (before, mark) = (asked(session), session.log_mark());
            if let Err(e) = session.input(answer) {
                return Some(e.to_string());
            }
            if let Some(why) = session.log_since(mark).last().filter(|_| asked(session) == before) {
                return Some(why.clone());
            }
        }
        None
    }

    /// What was typed in the Device card and not confirmed is taken when the pointer is pressed, before the page takes the
    /// click: the symbol it places has it.
    pub(crate) fn take_typed_placing(&mut self, ctx: &egui::Context) {
        if self.shell.tools.placing.typing.is_none() || !ctx.input(|i| i.pointer.any_pressed()) {
            return;
        }
        if let Some((field, text)) = self.shell.tools.placing.typing.take() {
            self.give_placing(field, &text);
            if let Some(r) = &self.shell.tools.placing.refused {
                self.cad.session.echo(r.why.clone());
            }
        }
    }

    /// The device the symbol being placed joins (its tag), or a new one, as a running Place Symbol takes it. Why it
    /// was refused.
    pub(crate) fn place_as(&mut self, device: Option<&str>) -> Option<String> {
        let which = device.map_or_else(|| Input::Keyword(NEW.into()), |tag| Input::Text(tag.to_string()));
        self.answer_all([Input::Keyword(DEVICE.into()), which])
    }

    /// Place the symbol as `choice` of the Device card says. How it is turned stays.
    pub(crate) fn take_choice(&mut self, choice: &Choice) {
        self.shell.tools.placing.again = false;
        let waits = self.cad.session.current_prompt().is_some_and(|p| p.keywords.iter().any(|k| k == DEVICE));
        if !waits {
            // The tool still asks for the symbol; what it refuses it says itself.
            let _ = self.start_choice(choice);
            return;
        }
        // What the tool refuses it has said.
        let _ = self.place_as(choice.device.as_deref());
        self.command.focus_drawing = true;
        self.after_logic();
    }

    /// Choose another symbol while placing one (P, Change).
    pub fn change_symbol(&mut self) {
        self.shell.tools.placing.again = true;
        self.shell.tools.placing.choosing = false;
    }

    /// The search found nothing: the tool asks for a symbol again, offers none, and the search stays to be changed.
    pub(crate) fn place_no_symbol(&mut self) {
        self.shell.tools.placing.choosing = true;
        if let Err(e) = self.cad.session.input(Input::Keyword(ecad_engine::devices::NO_SYMBOL.into())) {
            self.cad.session.echo(e.to_string());
        }
        self.after_logic();
    }

    /// What is typed over the page while a symbol is chosen: the Symbol library's search, and Enter takes the first tile
    /// shown. Escape and every other key stay the page's. With that card closed by hand, all of them do.
    pub(crate) fn search_keys(&mut self, ctx: &egui::Context) {
        match self.placing_step() {
            Step::Idle => {}
            Step::Point => {
                // Not where the prompt takes the letter as text (a tag such as -P02).
                if !crate::shell::keys::prompt_takes(self, 'P') && crate::shell::keys::take_exact(ctx, egui::Modifiers::NONE, egui::Key::P) {
                    crate::shell::keys::drop_typed(ctx, 'P');
                    self.change_symbol();
                }
            }
            Step::Symbol => {
                if self.shell.tools.placing.choosing && !self.card_is_open(Card::SymbolLibrary) {
                    return;
                }
                self.placing_state(ctx);
                let query = &mut self.shell.tools.symbol_library.query;
                let was = query.clone();
                let mut enter = false;
                ctx.input_mut(|i| {
                    i.events.retain(|e| match e {
                        // A space before anything else is Enter, as everywhere on the page.
                        egui::Event::Text(t) if !query.is_empty() || t != " " => {
                            query.push_str(t);
                            false
                        }
                        egui::Event::Ime(egui::ImeEvent::Commit(t)) if !t.trim().is_empty() => {
                            query.push_str(t);
                            false
                        }
                        egui::Event::Key { key: egui::Key::Backspace, pressed: true, .. } => {
                            query.pop();
                            false
                        }
                        egui::Event::Key { key: egui::Key::Enter, pressed: true, .. } => {
                            enter = true;
                            false
                        }
                        _ => true,
                    });
                });
                if query.chars().count() > symbols::project::MAX_QUERY {
                    *query = was;
                }
                if enter {
                    self.enter_search();
                }
            }
        }
    }

    /// Which symbol is being placed, and the cards it is chosen and set in, before the tool card is drawn; what the tool
    /// is at.
    pub(crate) fn placing_state(&mut self, ctx: &egui::Context) -> Step {
        let step = self.placing_step();
        if step == Step::Idle {
            if self.put_cards_back() {
                ctx.request_repaint();
            }
            if self.cad.session.running.is_none() {
                self.shell.tools.placing = State::default();
            }
            return step;
        }
        // While the tool asks for a symbol, the default it offers (a
        // click takes it); once it moved on, what was typed if anything was (a tile or Find
        // symbol set it already, through `start_pick`).
        let asks_symbol = self.cad.session.current_prompt().filter(|p| p.message.starts_with("Enter symbol"));
        let buffer = self.cad.cmd.buffer.trim().to_string();
        match asks_symbol {
            Some(p) => {
                self.shell.tools.placing.one_device = false;
                self.choose(p.default.as_deref(), |key| symbols::catalogue::by_key(key).map(|s| s.key));
                self.shell.tools.placing.typed = (!buffer.is_empty()).then_some(buffer);
            }
            None => {
                if let Some(t) = self.shell.tools.placing.typed.take() {
                    self.listed_symbols();
                    let found = typed_symbol(&self.shell.tools.symbol_library.letters, &t);
                    self.choose(Some(&t), |_| found);
                }
            }
        }
        if self.open_for_placing(step) {
            ctx.request_repaint();
        }
        step
    }

    /// Open the cards placing needs, once each: Device as the tool starts, and the Symbol library when a symbol is to be
    /// chosen. Whether any was asked for: the next frame lays them out.
    fn open_for_placing(&mut self, step: Step) -> bool {
        let st = &mut self.shell.tools.placing;
        if step != Step::Symbol {
            st.choosing = false;
        }
        let library = step == Step::Symbol && !std::mem::replace(&mut st.choosing, step == Step::Symbol);
        let first = st.lent.is_none();
        if !first && !library {
            return false;
        }
        let mut before = st.lent.take().unwrap_or_else(|| Before {
            cards: Lent::new(self.shell.state.card_open),
            query: self.shell.tools.symbol_library.query.clone(),
            unfolded: None,
        });
        before.cards.follow(self.shell.state.card_open);
        // A symbol dragged off a list needs the page clear, and has nothing left to give.
        let device = if first { !self.shell.tools.placing.dragged } else { self.card_is_open(Card::Device) };
        if first && device {
            // With Auto-collapse on, the other cards beside it make room for all it has.
            self.open_card(Card::Device);
        }
        if library {
            if !self.card_is_open(Card::SymbolLibrary) {
                self.open_card(Card::SymbolLibrary);
            }
            self.shell.tools.symbol_library.query.clear();
            let group = self.chosen_group().map(Heading::Group);
            if let Some(h) = group.filter(|h| self.shell.tools.symbol_library.open.insert(*h)) {
                self.fold_again(before.unfolded.replace(h));
            }
        }
        // Last: the library opened in the same column folds it.
        if device {
            self.open_inspector();
        }
        before.cards.set(self.shell.state.card_open);
        self.shell.tools.placing.lent = Some(before);
        true
    }

    /// Put the cards and the search back as they were before the tool opened some. Whether it had.
    pub(crate) fn put_cards_back(&mut self) -> bool {
        let Some(before) = self.shell.tools.placing.lent.take() else { return false };
        self.change_cards(|c, _| before.cards.put_back(c));
        self.shell.tools.symbol_library.query = before.query;
        self.fold_again(before.unfolded);
        true
    }

    fn fold_again(&mut self, heading: Option<Heading>) {
        if let Some(h) = heading {
            self.shell.tools.symbol_library.open.remove(&h);
        }
    }

    /// The symbol being placed is the project's own with the key `word`, else the built-in one `word` names.
    pub(crate) fn choose(&mut self, word: Option<&str>, built_in: impl FnOnce(&str) -> Option<symbols::StarterKey>) {
        let own = word.and_then(|w| self.own_symbol(w));
        let st = &mut self.shell.tools.placing;
        st.symbol = word.filter(|_| own.is_none()).and_then(built_in);
        st.own = own;
    }

    /// The symbol that `key` names, of the project or of a library (`library:key`): its tile, its name and its group. One of a library that
    /// the project has a copy of is the project's.
    fn own_tile(&mut self, key: &str) -> Option<(Tile, String, ecad_model::SymbolFamily)> {
        let (key, project) = (key.trim(), self.listed_symbols());
        let library = self.library.libraries.shelf.named(key).and_then(Result::ok);
        let is = |p: &&crate::shell::symbol_library::ProjectSymbol| match &library {
            Some(s) => p.lineage == s.id,
            None => p.key.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(key)),
        };
        let own = project.iter().find(is).map(|p| (p.tile(), p.name.clone(), p.group));
        own.or_else(|| library.as_ref().map(|s| (Tile::Library(s.symbol()), s.about.name.clone(), s.about.group)))
    }

    /// The symbol with the key `key`, of the project or of a library.
    fn own_symbol(&mut self, key: &str) -> Option<OwnSymbol> {
        let (_, name, _) = self.own_tile(key)?;
        Some(OwnSymbol { key: key.trim().to_string(), name })
    }

    /// The symbol being placed, as the list has it.
    pub(crate) fn chosen_tile(&mut self) -> Option<Tile> {
        match self.shell.tools.placing.own.clone() {
            Some(own) => self.own_tile(&own.key).map(|(tile, ..)| tile),
            None => self.shell.tools.placing.symbol.map(Tile::Builtin),
        }
    }

    /// The group the symbol being placed is listed in.
    fn chosen_group(&mut self) -> Option<ecad_model::SymbolFamily> {
        match self.shell.tools.placing.own.clone() {
            Some(own) => self.own_tile(&own.key).map(|(.., group)| group),
            None => self.shell.tools.placing.symbol.map(|k| symbols::catalogue::starter(k).group),
        }
    }

    /// What the symbol being placed can be placed as: a new device, or one more symbol of a device that takes it; none
    /// for a project's own symbol, or where the device was picked in a list. Read again only when the project changed.
    pub(crate) fn placing_choices(&mut self) -> Vec<Choice> {
        let (Some(key), Some(p)) = (self.shell.tools.placing.symbol, self.project.clone()) else { return Vec::new() };
        if self.placing_step() == Step::Idle || self.shell.tools.placing.one_device {
            return Vec::new();
        }
        let count = self.change_count();
        if let Some(((k, n), v)) = &self.shell.tools.placing.choices
            && *k == key
            && *n == count
        {
            return v.clone();
        }
        let v = p.read(&mut self.cad.session, |p, _| crate::library::search::choices(p, &Pick::Symbol(key))).unwrap_or_default();
        self.shell.tools.placing.reads += 1;
        self.shell.tools.placing.choices = Some(((key, count), v.clone()));
        v
    }
}

/// The frame of a card over the page.
pub(crate) fn popover_frame() -> egui::Frame {
    let s = ecad_widgets::SHELL;
    egui::Frame::new()
        .fill(ecad_widgets::color(s.panel))
        .stroke(egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
        .corner_radius(ecad_widgets::style::corner(radius::POPOVER))
        .shadow(ecad_widgets::style::shadow())
        .inner_margin(egui::Margin::same(space::L as i8))
}

/// The name of the symbol being placed, in the language shown: the project's own, or the built-in one.
pub(crate) fn placed_name<'a>(own: Option<&'a OwnSymbol>, symbol: Option<&symbols::Starter>) -> &'a str {
    match (own, symbol) {
        (Some(own), _) => &own.name,
        (None, Some(s)) => crate::text::label(s.name),
        (None, None) => tr!("commands.actions.symbol"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prompt_says_how_the_symbol_is_turned() {
        assert_eq!(turn_in("Specify insertion point (new device -K02, rotation 0)"), (0, false));
        assert_eq!(turn_in("Specify insertion point (joins -K01 as 13/14, rotation 270, mirrored)"), (270, true));
        assert_eq!(turn_in("Enter symbol"), (0, false));
    }

    #[test]
    fn the_tag_is_the_one_the_prompt_names() {
        assert_eq!(tag_in("Specify insertion point (new device -K02, rotation 0)").as_deref(), Some("-K02"));
        assert_eq!(tag_in("Specify insertion point (joins -K01 as 13/14, rotation 90)").as_deref(), Some("-K01"));
        assert_eq!(tag_in("Specify insertion point (rotation 0)"), None);
    }

    #[test]
    fn the_prompt_says_whose_contacts_are_set() {
        assert_eq!(contacts_in("Specify insertion point (new device -S03 with contacts 1/2 NC, 1/2 NC, rotation 0)"), Some("1/2 NC, 1/2 NC"));
        assert_eq!(contacts_in("Specify insertion point (new device -S03, rotation 0)"), None);
        // A sub-part's name has a space: never its parent's contacts.
        assert_eq!(joined_in("Specify insertion point (joins -B01 K1 as 13/14, rotation 0)"), Some("-B01 K1"));
        assert_eq!(joined_in("Specify insertion point (joins -K01, rotation 0)"), Some("-K01"));
    }

    #[test]
    fn a_typed_symbol_is_its_key_or_its_one_match() {
        assert_eq!(typed_symbol(&Default::default(), " lamp "), Some(symbols::StarterKey::Lamp));
        assert_eq!(typed_symbol(&Default::default(), "-K01"), None, "a device tag names no symbol");
    }
}
