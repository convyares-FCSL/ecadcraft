//! What a connection point or a PLC channel does with a test pulse, picked: the one list that the channels' table, a slot's
//! Properties and a point's own settings open. A pick gives or expects a pulse, by its name and the device that sends it;
//! the device itself where no other is named. Every pick is one `testpulse`.
//!
//! **Update map:** none. [`Offers`] is two passes over the project's points and channels, made by the list or the panel that
//! shows them.

use std::collections::BTreeSet;

use ecad_electrical::CmdError;
use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::commands::request::line;
use ecad_electrical::devices::commands::test_pulse::{Testpulse, TestpulseParams};
use ecad_electrical::wires::pulses::{self, Shown};
use ecad_model::objects::test_pulse::PulseUse;
use ecad_model::{DeviceId, Document, Word};
use ecad_text_macros::tr;
use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
use eframe::egui;

/// The names always offered, those most safety relays print.
const NAMES: [&str; 2] = ["T1", "T2"];
/// Between a pulse's name and its device in a pick's value, which a command reads the same in every language.
const OF: &str = " of ";

/// The pulses of the project, to pick one of.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Offers {
    /// Each name, given or expected.
    names: BTreeSet<String>,
    /// Each device that sends one, its tag and the name.
    from: Vec<(DeviceId, String, String)>,
}

impl Offers {
    pub(crate) fn read(doc: &Document) -> Offers {
        let known = pulses::known(doc);
        let names = NAMES.iter().map(ToString::to_string).chain(pulses::names(doc)).collect();
        let mut from: Vec<(DeviceId, String, String)> = known
            .iter()
            .filter_map(|p| Some((p.from.filter(|d| doc.devices().contains_key(d))?, p.name.to_string())))
            .map(|(d, name)| (d, ecad_electrical::devices::tags::tag_words(doc, d), name))
            .collect();
        from.sort_by_cached_key(|(_, tag, name)| ecad_electrical::references::devices::table::natural_key(&format!("{tag} {name}")));
        Offers { names, from }
    }

    /// What a point or a channel of device `own` can do.
    pub(crate) fn list(&self, own: DeviceId) -> PickList {
        let item = |p: Shown| PickItem { text: words(&p), value: value(&p), ..PickItem::default() };
        let of_own = |pulse_use: PulseUse| self.names.iter().map(move |n| Shown { pulse_use, name: n.clone(), from: None });
        let others = self.from.iter().filter(|(d, ..)| *d != own);
        let others = others.map(|(d, tag, name)| Shown { pulse_use: PulseUse::Expects, name: name.clone(), from: Some((*d, Some(tag.clone()))) });
        let none = PickItem { text: tr!("cables.editor.none").into(), ..PickItem::default() };
        PickList {
            items: std::iter::once(none).chain(of_own(PulseUse::Gives).chain(of_own(PulseUse::Expects)).chain(others).map(item)).collect(),
            own: Some(Own { label: tr!("plc.offers.custom").into(), ask: tr!("devices.test_pulse.type_one").into() }),
            find: tr!("settings.potential_wire.find_a_pulse").into(),
            typed: None,
            mix: None,
        }
    }
}

/// `gives T1`, `expects T1 of -K3`, in the language shown.
pub(crate) fn words(p: &Shown) -> String {
    crate::text::said(&p.said())
}

/// How a list names it: its device by its ID, which no other has.
fn value(p: &Shown) -> String {
    let from = p.from.as_ref().map(|(d, _)| format!("{OF}{}", d.hex())).unwrap_or_default();
    format!("{} {}{from}", p.pulse_use.word(), p.name)
}

/// Whose pulse is set.
pub(crate) enum On<'a> {
    Point(&'a str),
    /// By the numbers shown.
    Channels(&'a [u32]),
}

/// The line that sets what was picked or typed (`expects T1 of -K3`) on `on` of device `own`, which has `now`; blank takes it
/// off. Typed without saying which, it gives or expects as `now` does; with nothing there, the command says that it must be said.
///
/// # Errors
/// The line could not be written.
pub(crate) fn set_line(own: DeviceId, on: &On<'_>, now: Option<&Shown>, typed: &str) -> Result<String, CmdError> {
    let text = typed.trim();
    let mut p = TestpulseParams { device: own.hex(), ..TestpulseParams::default() };
    match on {
        On::Point(name) => p.point = Some((*name).to_string()),
        On::Channels([one]) => p.channel = Some(TextOrNumber::Number((*one).into())),
        On::Channels(many) => p.channels = Some(many.iter().map(|n| TextOrNumber::Number((*n).into())).collect()),
    }
    if !text.is_empty() {
        let shown =
            [(PulseUse::Gives, tr!("checks.which.gives_pulse", pulse = "")), (PulseUse::Expects, tr!("checks.which.expects_pulse", pulse = ""))];
        let is = |w: &str, first: &str| w.trim().to_lowercase() == first.to_lowercase();
        let said = text.split_once(char::is_whitespace).and_then(|(first, rest)| {
            let u = shown.iter().find(|(u, w)| is(u.word(), first) || is(w, first))?.0;
            Some((u, rest))
        });
        let (pulse_use, rest) = said.map_or((now.map(|n| n.pulse_use), text), |(u, rest)| (Some(u), rest));
        let of = tr!("checks.which.pulse_of_device", pulse = "", device = "");
        let split = rest.split_once(OF).or_else(|| rest.split_once(of.as_str()));
        let (name, from) = split.map_or((rest, None), |(name, from)| (name, Some(from.trim().to_string())));
        (p.pulse_use, p.name, p.from) = (pulse_use, Some(name.trim().to_string()), from);
    }
    line::<Testpulse>(&p)
}

/// The box of what `now` says, opening `offers` for device `own`; `label` is its accessible name and `id` its stable id. What
/// was picked or typed, when it is another.
pub(crate) fn show(
    ui: &mut egui::Ui, offers: &Offers, own: DeviceId, now: Option<&Shown>, (label, id): (&str, &str), writable: bool,
) -> Option<String> {
    let list = offers.list(own);
    let (current, shown) = now.map(|p| (value(p), words(p))).unwrap_or_default();
    let shown = if shown.is_empty() { crate::reports::report::DASH.to_string() } else { shown };
    let pick = PickSelect::new(&list, &current, &shown, label).author_id(id);
    let picked = ui.add_enabled_ui(writable, |ui| pick.show(ui)).inner.picked?;
    let (Picked::Item(v) | Picked::Own(v)) = picked;
    (v != current).then_some(v)
}
