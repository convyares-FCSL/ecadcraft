//! What the picker of a wire's or a core's colour offers ([`ecad_widgets::colour`]): one list for the tool cards, the lists,
//! Properties and Settings.

use std::cell::RefCell;

use ecad_electrical::cables::words::wire_colours;
use ecad_model::geometry::colour::{ColourTable, ConductorColour};
use ecad_model::objects::wire::Colours;
use ecad_model::palette::sheet::PAPER;
use ecad_model::palette::wire::WireColors;
use ecad_text_macros::tr;
use ecad_widgets::colour::Mix;
use ecad_widgets::control::TextEntry;
use ecad_widgets::pick::{PickItem, PickList, PickSelect, Picked};
use eframe::egui;

/// The colours as the open project's libraries have them: how each is drawn and called, and the usual ones.
#[derive(Debug, Clone, Default, PartialEq)]
struct Known {
    table: ColourTable,
    usual: Vec<Colours>,
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::default();
}

/// Shows colours as `doc`'s libraries have them from here on: called at the start of each frame.
pub(crate) fn follow(doc: &ecad_model::Document) {
    let known = Known { table: doc.colours().clone(), usual: ecad_electrical::cables::words::usual_colours(doc) };
    KNOWN.set(known);
}

/// The usual colours, which the open project's libraries name.
pub(crate) fn usual() -> Vec<Colours> {
    KNOWN.with_borrow(|k| k.usual.clone())
}

fn drawn(c: &Colours) -> Option<WireColors> {
    KNOWN.with_borrow(|k| wire_colours(&k.table, c, &PAPER))
}

/// The insulation of a wire or core of colour code `code`, as it is on paper on either theme: black stays black. `None` for
/// text that is no colour.
pub(crate) fn swatch(code: &str) -> Option<WireColors> {
    drawn(&Colours::parse(code)?)
}

/// `Green/yellow`: a colour's name in the language shown; the one a library of the project gives it, where that is another than the program's.
pub(crate) fn name(c: &Colours) -> String {
    let own = |c: ConductorColour| {
        let name = KNOWN.with_borrow(|k| k.table.forms(c).name.to_string());
        (name != ColourTable::default().forms(c).name).then_some(name)
    };
    let shown = |c: &ConductorColour| crate::text::by_id(&format!("printed.colour.{}", c.key())).to_string();
    let words = c.list().iter().map(|c| own(*c).unwrap_or_else(|| shown(c)));
    words.enumerate().map(|(i, w)| if i == 0 { w } else { w.to_lowercase() }).collect::<Vec<_>>().join("/")
}

fn item(group: &str, c: &Colours) -> PickItem {
    PickItem { group: group.into(), text: name(c), value: c.to_string(), swatch: drawn(c), off: None }
}

fn mix(places: usize) -> Mix {
    let words = [tr!("wires.colour.first"), tr!("wires.colour.second"), tr!("wires.colour.third")];
    Mix {
        bases: ConductorColour::ALL.iter().filter_map(|c| Colours::new(vec![*c])).map(|c| item("", &c)).collect(),
        title: tr!("wires.colour.other").into(),
        how: if places > 1 { tr!("wires.colour.up_to_three") } else { "" }.into(),
        places: words.into_iter().take(places).map(str::to_string).collect(),
        none: tr!("cables.editor.none").to_lowercase(),
        take: tr!("checks.panel.use_it").into(),
    }
}

/// The picker: `first` (what a blank means here), then the colours `made` holds under their title, the usual ones, and a mix
/// of up to three. `now` is the code held, empty for none.
pub(crate) fn list(first: Option<PickItem>, made: Option<(String, &[Colours])>, now: String) -> PickList {
    let (title, made) = made.filter(|(_, m)| !m.is_empty()).unwrap_or_default();
    let rest = if made.is_empty() { "" } else { tr!("wires.colour.usual") };
    let usual = usual().into_iter().filter(|c| !made.contains(c));
    let items = first.into_iter().chain(made.iter().map(|c| item(&title, c))).chain(usual.map(|c| item(rest, &c)));
    PickList {
        items: items.collect(),
        find: tr!("settings.potential_wire.type_a_colour").into(),
        typed: Some(now),
        mix: Some(mix(ecad_model::objects::wire::MAX_COLOURS)),
        ..PickList::default()
    }
}

/// The picker of one colour, after `first`: what a line on the page is drawn in.
pub(crate) fn single(first: Vec<PickItem>, now: String) -> PickList {
    let usual = usual().into_iter().filter(|c| c.list().len() == 1);
    PickList {
        items: first.into_iter().chain(usual.map(|c| item("", &c))).collect(),
        find: tr!("wires.colour.type_one").into(),
        typed: Some(now),
        mix: Some(mix(1)),
        ..PickList::default()
    }
}

/// What was picked, as the code a command takes; empty for the blank choice.
pub(crate) fn code(p: Picked) -> String {
    match p {
        Picked::Item(v) | Picked::Own(v) => v,
    }
}

/// The picker of `offers` under `chevron`, the part of a typed entry that opens it. `now` is the text in the entry, `id` its
/// stable id. The code picked.
pub(crate) fn under(ui: &egui::Ui, chevron: &egui::Response, offers: &PickList, now: &str, id: &str) -> Option<String> {
    ecad_widgets::pick::drop_under(ui, chevron, offers, now, id).map(code)
}

/// An entry a colour is typed in, with the picker at its chevron. Its response, and whether the text was picked, not typed.
pub(crate) fn entry(ui: &mut egui::Ui, entry: TextEntry<'_>, offers: &PickList, now: &str, id: &str) -> (egui::Response, Option<String>) {
    let (r, chevron) = entry.author_id(id).show_choice(ui, tr!("inspector.fields.choose"));
    author(&chevron, id);
    let picked = under(ui, &chevron, offers, now, id);
    (r, picked)
}

/// The stable id of the chevron of the entry `id`.
fn author(chevron: &egui::Response, id: &str) {
    ecad_widgets::prim::author_id(chevron, &format!("{id}.choose"));
}

/// The colours of a cable type's cores, `text` as it is stored (`BN,BK,GY,GN/YE`): a box for each core with its colour, and
/// one more that adds the next. The last can be taken off. `id` begins their stable ids. The whole list, once one is
/// picked; empty when none is left.
pub(crate) fn cores(ui: &mut egui::Ui, id: &str, text: &str) -> Option<String> {
    use ecad_model::objects::styles::cable::{CoreColours, MAX_CORES};
    let mut of: Vec<String> = CoreColours::parse(text).map(|c| c.list().iter().map(ToString::to_string).collect()).unwrap_or_default();
    let was = of.len();
    let mut picked = None;
    let words = |i: usize, now: &str| if now.is_empty() { format!("+ {i}") } else { format!("{i} {now}") };
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(CORE_GAP, CORE_GAP);
        for i in 0..(was + 1).min(MAX_CORES) {
            let now = of.get(i).cloned().unwrap_or_default();
            let core = tr!("wires.colour.core_n", n = (i + 1).to_string());
            let last = (i + 1 == was).then(|| PickItem { text: tr!("wires.colour.no_core").into(), ..PickItem::default() });
            let offers = list(last, None, now.clone());
            let shown = words(i + 1, &now);
            let of_core = format!("{id}.{}", i + 1);
            let box_of = PickSelect::new(&offers, &now, &shown, &core).author_id(&of_core).swatch(swatch(&now)).width(CORE_W);
            let shown_whole = ui.allocate_ui(egui::vec2(CORE_W, ecad_widgets::tokens::size::CONTROL), |ui| box_of.show(ui).picked);
            if let Some(p) = shown_whole.inner {
                picked = Some((i, code(p)));
            }
        }
    });
    let (i, code) = picked?;
    match (code.is_empty(), of.get_mut(i)) {
        (true, _) => of.truncate(i),
        (false, Some(c)) => *c = code,
        (false, None) => of.push(code),
    }
    Some(of.join(","))
}

/// The box of one core's colour, and the room between two: two stand beside each other in a style's detail.
const CORE_W: f32 = 84.0;
const CORE_GAP: f32 = 4.0;
