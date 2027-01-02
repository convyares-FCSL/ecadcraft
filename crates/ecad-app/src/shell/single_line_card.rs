//! The single-line tools' lines in the tool card: which symbol goes down and for which device; what a line stands for, and the
//! conductors its mark shows; the name of the supply, a way or a busbar, and what each carries.
//!
//! The choice is the tools' ([`ecad_engine::single_line::next::Choice`], a session default of the project), so what is under the
//! pointer follows it at once, and what is typed at the prompt shows here.
//!
//! Update map: what the lines say is read from the project when its change count, the libraries or the cable chosen moved.

use ecad_electrical::single_line::{CONDUCTORS, commands, conductor_words};
use ecad_engine::single_line::next::{CableChosen, Choice, DeviceChosen, offered};
use ecad_model::objects::single_line::Conductors;
use ecad_model::{CableId, DeviceId};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, read_text, row};
use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
use ecad_widgets::prim::{self, Segmented, Tone};
use eframe::egui;

use crate::shell::app::App;

/// The commands whose choice this is.
const SYMBOL_TOOL: &str = "singlelinesymbol";
const SUPPLY_TOOL: &str = "singlelinesupply";
const WAY_TOOL: &str = "singlelineway";
const LINE_TOOL: &str = "singlelinefeed";
const BUSBAR_TOOL: &str = "singlelinebusbar";
/// The prompt's option the card has no line for.
const TURN: &str = "Turn";

/// The stable ids of the lines.
pub const SYMBOL: &str = "ecad.singleline.card.symbol";
pub const WHICH_DEVICE: &str = "ecad.singleline.card.whichdevice";
pub const DEVICE: &str = "ecad.singleline.card.device";
pub const DEVICE_TAG: &str = "ecad.singleline.card.devicetag";
pub const WHICH_CABLE: &str = "ecad.singleline.card.whichcable";
pub const CABLE: &str = "ecad.singleline.card.cable";
pub const CABLE_TAG: &str = "ecad.singleline.card.cabletag";
pub const TYPE: &str = "ecad.singleline.card.type";
pub const LENGTH: &str = "ecad.singleline.card.length";
pub const PICK_CONDUCTORS: &str = "ecad.singleline.card.conductors";
pub const NAME: &str = "ecad.singleline.card.name";
pub const SUPPLY: &str = "ecad.singleline.card.supply";
pub const RATED: &str = "ecad.singleline.card.rated";
pub const POWER: &str = "ecad.singleline.card.power";
pub const CURRENT: &str = "ecad.singleline.card.current";
pub const SPARE: &str = "ecad.singleline.card.spare";

/// What the lines offer, and what it was read from.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    at: (u64, u64, CableChosen),
    symbols: PickList,
    devices: PickList,
    cables: PickList,
    types: PickList,
    by_type: Option<Conductors>,
    /// The project's incoming supply, where it has one.
    incoming: Option<String>,
}

fn list(items: Vec<PickItem>) -> PickList {
    PickList { items, ..PickList::default() }
}

fn item(value: String, text: String) -> PickItem {
    PickItem { value, text, ..PickItem::default() }
}

/// The text of the item of `l` picked as `value`.
fn shown<'a>(l: &'a PickList, value: &str) -> &'a str {
    l.items.iter().find(|i| i.value == value).map_or("", |i| i.text.as_str())
}

impl Read {
    fn of(p: &ecad_engine::Project, page: Option<ecad_model::PageId>, at: (u64, u64, CableChosen)) -> Read {
        let doc = p.ledger.document();
        // Those not on a single-line page yet come first.
        let group = |there: bool| if there { tr!("single_line.on_a_page") } else { tr!("single_line.not_on_a_page") }.to_string();
        let mut devices: Vec<(bool, PickItem)> = doc
            .devices()
            .iter()
            .map(|(id, d)| {
                let tag = ecad_electrical::devices::tags::tag_words(doc, *id);
                let text = d.description.as_ref().map_or_else(|| tag.clone(), |w| format!("{tag}  {w}"));
                let there = !doc.single_line_symbols_of(*id).is_empty();
                (there, PickItem { group: group(there), ..item(id.hex(), text) })
            })
            .collect();
        devices.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| ecad_model::naming::order::natural_cmp(&a.1.text, &b.1.text)));
        let mut cables: Vec<(bool, PickItem)> = page
            .map(|page| ecad_electrical::cables::commands::cables::picker(doc, page))
            .unwrap_or_default()
            .into_iter()
            .map(|c| {
                let there = !doc.single_lines_of(c.cable).is_empty();
                (there, PickItem { group: group(there), ..item(c.cable.hex(), c.line) })
            })
            .collect();
        cables.sort_by_key(|c| c.0);
        let types = ecad_model::registry::styles::rows(doc, &ecad_electrical::styles::cable::CATALOGUE);
        let own = Own { label: tr!("cables.editor.new_type").into(), ask: tr!("cables.editor.new_type_name").into() };
        let choice = Choice { cable: at.2.clone(), ..Choice::default() };
        Read {
            symbols: list(offered(p).into_iter().map(|o| item(o.key, crate::text::label(&o.name).to_string())).collect()),
            devices: list(devices.into_iter().map(|d| d.1).collect()),
            cables: list(cables.into_iter().map(|c| c.1).collect()),
            types: PickList { own: Some(own), ..list(types.into_iter().map(|r| item(r.name.clone(), r.name)).collect()) },
            by_type: choice.by_type(doc),
            incoming: ecad_electrical::single_line::incoming_words(doc),
            at,
        }
    }
}

impl App {
    /// Whether a single-line tool runs.
    pub(crate) fn single_line_running(&self) -> bool {
        let is = |id: &str| [SYMBOL_TOOL, SUPPLY_TOOL, WAY_TOOL, LINE_TOOL, BUSBAR_TOOL].iter().any(|t| id.eq_ignore_ascii_case(t));
        self.cad.session.running.as_ref().is_some_and(|r| is(&r.id))
    }

    /// The lines of `tool`, one of those.
    pub(crate) fn single_line_lines(&mut self, ui: &mut egui::Ui, tool: &str, prompt: &ecad_canvas::Prompt) {
        let (kept, page) = (self.shell.tools.single_line.take(), self.panel.active);
        let Some(project) = self.project.clone() else { return };
        let read = project.configure(&mut self.cad.session, |p| {
            let choice = p.defaults.single_line.clone();
            let at = (p.change_count(), p.display.libraries.serial(), choice.cable.clone());
            (kept.filter(|k| k.at == at).unwrap_or_else(|| Read::of(p, page, at)), choice)
        });
        let Ok((read, was)) = read else { return };
        let mut choice = was.clone();
        match tool {
            SYMBOL_TOOL => {
                self.symbol_lines(ui, &read, &mut choice);
                let own: Vec<&str> = prompt.keywords.iter().map(String::as_str).filter(|k| *k != TURN).collect();
                self.asked(ui, prompt, &own, false);
            }
            LINE_TOOL => self.line_lines(ui, &read, &mut choice),
            SUPPLY_TOOL => {
                self.typed(ui, tr!("library.images.name"), &mut choice.name, NAME, |e| e.char_limit(32));
                let label = tr!("single_line.supply");
                match &read.incoming {
                    Some(words) => row(ui, label, |ui| read_text(ui, words, ecad_widgets::control::Decor::default(), label)),
                    None => row(ui, label, |ui| prim::note(ui, tr!("single_line.no_incoming"), Tone::Neutral)),
                };
            }
            WAY_TOOL => self.way_lines(ui, &mut choice),
            _ => {
                self.typed(ui, tr!("library.images.name"), &mut choice.name, NAME, |e| e.char_limit(32));
                let wrong = commands::busbar(None, Some(&choice.supply), None).err().map(|e| e.to_string());
                let says = wrong.as_deref().map(crate::text::label);
                self.typed(ui, tr!("single_line.supply"), &mut choice.supply, SUPPLY, |e| {
                    e.placeholder(tr!("single_line.supply_example")).invalid(says)
                });
                if let Some(says) = says {
                    row(ui, "", |ui| prim::note(ui, says, Tone::Error));
                }
                let wrong = commands::busbar(None, None, Some(&choice.rated)).is_err();
                self.figure(ui, tr!("fields.rated_current"), "A", &mut choice.rated, RATED, wrong);
            }
        }
        self.shell.tools.single_line = Some(read);
        if choice != was {
            let _ = project.configure(&mut self.cad.session, |p| p.defaults.single_line = choice);
            ui.ctx().request_repaint();
        }
    }

    fn typed<'a>(&mut self, ui: &mut egui::Ui, label: &'a str, text: &'a mut String, id: &'a str, with: impl FnOnce(TextEntry<'a>) -> TextEntry<'a>) {
        row(ui, label, |ui| {
            let r = with(TextEntry::new(text, label)).author_id(id).width(ui.available_width()).show(ui);
            self.gives_the_keyboard_back(ui, &r);
        });
    }

    /// A line for a figure in `unit`.
    fn figure(&mut self, ui: &mut egui::Ui, label: &str, unit: &'static str, text: &mut String, id: &str, wrong: bool) {
        let says = wrong.then(|| tr!("single_line.a_figure"));
        self.typed(ui, label, text, id, |e| e.number(unit).invalid(says));
    }

    fn way_lines(&mut self, ui: &mut egui::Ui, choice: &mut Choice) {
        let label = tr!("single_line.button.way");
        let mut at = usize::from(choice.spare);
        row(ui, label, |ui| {
            Segmented::new(&mut at, &[tr!("single_line.to_a_load"), tr!("single_line.spare")]).name(SPARE).show(ui);
        });
        choice.spare = at == 1;
        self.typed(ui, tr!("library.images.name"), &mut choice.name, NAME, |e| e.char_limit(32));
        let wrong = commands::way(None, Some(&choice.power), None, false).is_err();
        self.figure(ui, tr!("fields.rated_power"), "W", &mut choice.power, POWER, wrong);
        let wrong = commands::way(None, None, Some(&choice.current), false).is_err();
        self.figure(ui, tr!("fields.rated_current"), "A", &mut choice.current, CURRENT, wrong);
    }

    fn symbol_lines(&mut self, ui: &mut egui::Ui, read: &Read, choice: &mut Choice) {
        let label = tr!("single_line.button.symbol");
        if read.symbols.items.is_empty() {
            row(ui, label, |ui| prim::note(ui, tr!("single_line.no_symbols"), Tone::Neutral));
        } else if let Some(key) = pick(ui, label, &read.symbols, choice.symbol.as_deref().unwrap_or_default(), SYMBOL) {
            choice.symbol = Some(key);
        }
        let device = tr!("commands.actions.device");
        let mut at = usize::from(matches!(choice.device, DeviceChosen::Of(_)));
        let was = at;
        row(ui, device, |ui| {
            Segmented::new(&mut at, &[tr!("single_line.new"), tr!("single_line.of_the_project")]).name(WHICH_DEVICE).show(ui);
        });
        if at != was {
            choice.device = if at == 1 { DeviceChosen::Of(None) } else { DeviceChosen::New(String::new()) };
        }
        match &mut choice.device {
            DeviceChosen::New(tag) => {
                self.typed(ui, tr!("single_line.tag"), tag, DEVICE_TAG, |e| e.placeholder(tr!("single_line.next_tag")));
                row(ui, "", |ui| prim::note(ui, tr!("single_line.still_to_draw"), Tone::Neutral));
            }
            DeviceChosen::Of(d) => {
                let now = d.map(|d| d.hex()).unwrap_or_default();
                if let Some(id) = pick(ui, "", &read.devices, &now, DEVICE).and_then(|v| DeviceId::parse(&v)) {
                    *d = Some(id);
                }
            }
        }
    }

    fn line_lines(&mut self, ui: &mut egui::Ui, read: &Read, choice: &mut Choice) {
        let mut at = match choice.cable {
            CableChosen::New { .. } => 0,
            CableChosen::Of(_) => 1,
            CableChosen::Feed => 2,
        };
        let was = at;
        row(ui, tr!("cables.list.cable"), |ui| {
            let words = [tr!("single_line.new"), tr!("single_line.of_the_project"), tr!("devices.network.no_cable")];
            Segmented::new(&mut at, &words).name(WHICH_CABLE).show(ui);
        });
        if at != was {
            choice.cable = match at {
                0 => CableChosen::New { tag: String::new(), cable_type: String::new(), length: String::new() },
                1 => CableChosen::Of(None),
                _ => CableChosen::Feed,
            };
        }
        match &mut choice.cable {
            CableChosen::New { tag, cable_type, length } => {
                self.typed(ui, tr!("single_line.tag"), tag, CABLE_TAG, |e| e.placeholder(tr!("single_line.next_tag")));
                let now = cable_type.clone();
                let words = if now.is_empty() { tr!("cables.editor.none") } else { now.as_str() };
                row(ui, tr!("cables.editor.cable_type"), |ui| {
                    let select = PickSelect::new(&read.types, &now, words, tr!("cables.editor.cable_type"));
                    match select.author_id(TYPE).width(ui.available_width()).show(ui).picked {
                        Some(Picked::Item(name) | Picked::Own(name)) => *cable_type = name,
                        None => {}
                    }
                });
                self.typed(ui, tr!("cables.editor.length"), length, LENGTH, |e| e.number("m"));
            }
            CableChosen::Of(k) => {
                let now = k.map(|k| k.hex()).unwrap_or_default();
                if let Some(id) = pick(ui, "", &read.cables, &now, CABLE).and_then(|v| CableId::parse(&v)) {
                    *k = Some(id);
                }
            }
            CableChosen::Feed => {}
        }
        let label = tr!("single_line.conductors");
        // What the cable's type says is read, not picked.
        if let Some(c) = read.by_type.filter(|_| read.at.2 == choice.cable) {
            let words = tr!("single_line.by_type", conductors = conductor_words(c));
            row(ui, label, |ui| read_text(ui, &words, ecad_widgets::control::Decor::default(), label));
            return;
        }
        let none = item(String::new(), tr!("single_line.no_mark").to_string());
        let all = list(std::iter::once(none).chain(CONDUCTORS.iter().map(|(w, _)| item((*w).to_string(), (*w).to_string()))).collect());
        let now = choice.conductors.map(conductor_words).unwrap_or_default();
        if let Some(v) = pick(ui, label, &all, &now, PICK_CONDUCTORS) {
            choice.conductors = CONDUCTORS.iter().find(|(w, _)| *w == v).map(|(_, c)| *c);
        }
    }
}

/// A line with a list to pick from: what was picked.
fn pick(ui: &mut egui::Ui, label: &str, of: &PickList, now: &str, id: &str) -> Option<String> {
    let words = match shown(of, now) {
        "" => tr!("simulation.kind.pick"),
        w => w,
    };
    let name = if label.is_empty() { tr!("simulation.kind.pick") } else { label };
    let mut out = None;
    row(ui, label, |ui| out = PickSelect::new(of, now, words, name).author_id(id).width(ui.available_width()).show(ui).picked);
    match out? {
        Picked::Item(v) | Picked::Own(v) => Some(v),
    }
}
