//! Tag numbering and the words about a device.

use super::*;
use crate::checks::Sentence;
use crate::commands::names::DeviceOrHalf;
use crate::defaults::unlisted;

/// The highest number each tag prefix has had, from the project's history.
///
/// # Semantics
/// Built from the ledger's log on first use and then only from transactions added since
/// ([`TagHigh::catch_up`]), so its cost follows the change. Every tag a transaction wrote or
/// removed counts, undone ones included, so the next automatic number is never one a device has
/// had (highest + 1, deleted tags are not reused).
#[derive(Debug, Clone, Default)]
pub struct TagHigh {
    seen: usize,
    high: BTreeMap<String, u64>,
    /// The high-water mark at the ledger's base (a version 2 snapshot carries it): the
    /// history before the base is never read for it.
    base: tag::HighWater,
    /// Provisional numbers given out since the last transaction, so two new devices of
    /// one edit never share one; cleared when a transaction is read.
    prov: BTreeMap<String, u64>,
}

impl TagHigh {
    /// Starting from `base`, the high-water mark at the ledger's base (empty for a ledger
    /// replayed from the root).
    pub fn starting_at(base: tag::HighWater) -> Self {
        Self { seen: 0, high: base.clone(), base, prov: BTreeMap::new() }
    }

    /// Read the transactions added to `ledger`'s log since the last call.
    pub fn catch_up(&mut self, ledger: &Ledger) {
        let log = ledger.log();
        if self.seen > log.len() {
            *self = TagHigh::starting_at(self.base.clone());
        }
        for tx in log.get(self.seen..).unwrap_or_default() {
            tag::note_ops(&mut self.high, &tx.ops);
        }
        if self.seen != log.len() {
            self.prov.clear();
        }
        self.seen = log.len();
    }

    /// Count the tag `text` as used, though no device has it yet: a list's own tags stay free for its rows.
    pub(crate) fn note(&mut self, text: &str) {
        tag::note(&mut self.high, text);
    }

    /// The highest number of each prefix (the high-water mark), as read so far.
    pub fn marks(&self) -> &tag::HighWater {
        &self.high
    }

    /// The next automatic tag for `prefix`: provisional (`-K?3`) when the project has
    /// provisional tags on, else [`TagHigh::next`].
    ///
    /// # Errors
    /// As [`TagHigh::next`].
    pub fn next_auto(&mut self, ledger: &Ledger, prefix: &str) -> Result<tag::Given, CmdError> {
        self.catch_up(ledger);
        self.next_auto_in(ledger.document(), prefix)
    }

    /// The tag a new object gets: the typed one, `-K?` as the next provisional number, or the next
    /// automatic one of `prefix` when none was typed.
    ///
    /// # Errors
    /// As [`TagHigh::next`].
    pub fn given(&mut self, ledger: &Ledger, typed: Option<tag::Entry>, prefix: &str) -> Result<tag::Given, CmdError> {
        self.catch_up(ledger);
        let doc = ledger.document();
        match typed {
            Some(tag::Entry::Tag(g)) => Ok(g.placed()),
            Some(tag::Entry::Next(p)) => Ok(tag::Given::new(self.next_provisional_in(doc, &p), tag::TagState::Provisional)),
            None => {
                // The log is read, so a prefix given out in this edit counts on without reading the tags in use again.
                let p = prefix.trim_start_matches('-').to_ascii_uppercase();
                if ecad_model::naming::numbering::provisional_on(doc)
                    && let Some(n) = self.prov.get_mut(&p)
                {
                    *n = n.saturating_add(1);
                    return Ok(tag::Given::new(crate::defaults::print::tag_style(doc).provisional(&p, *n), tag::TagState::Provisional));
                }
                self.next_auto_in(doc, prefix)
            }
        }
    }

    /// [`TagHigh::next_auto`] without reading the log first.
    ///
    /// # Errors
    /// As [`TagHigh::next`].
    pub fn next_auto_in(&mut self, doc: &Document, prefix: &str) -> Result<tag::Given, CmdError> {
        if ecad_model::naming::numbering::provisional_on(doc) {
            Ok(tag::Given::new(self.next_provisional_in(doc, prefix), tag::TagState::Provisional))
        } else {
            self.next_in(doc, prefix).map(|t| tag::Given::new(t, tag::TagState::Automatic))
        }
    }

    /// The stored text of the next provisional tag of `prefix` (`-K3`, shown `-K?3`): the highest provisional number in use, or
    /// given out in this edit, + 1. Counts as given.
    pub fn next_provisional_in(&mut self, doc: &Document, prefix: &str) -> String {
        let p = prefix.trim_start_matches('-').to_ascii_uppercase();
        let in_use = tag::parse(&ecad_model::naming::numbering::next_provisional(doc, &p)).map_or(1, |(_, n)| n);
        let n = in_use.max(self.prov.get(&p).map_or(0, |g| g.saturating_add(1)));
        self.prov.insert(p.clone(), n);
        crate::defaults::print::tag_style(doc).provisional(&p, n)
    }

    /// The automatic tag a new device of `prefix` would get, without using it up (prompts).
    ///
    /// # Errors
    /// As [`TagHigh::next`].
    pub fn peek_auto(&self, doc: &Document, prefix: &str) -> Result<String, CmdError> {
        if ecad_model::naming::numbering::provisional_on(doc) {
            Ok(tag::shown(&ecad_model::naming::numbering::next_provisional(doc, prefix), tag::TagState::Provisional))
        } else {
            self.peek(doc, prefix)
        }
    }

    /// The next automatic tag for `prefix`: its highest number + 1, skipping (boundedly) any tag a
    /// device holds now.
    ///
    /// # Errors
    /// The prefix has no number left.
    pub fn next(&mut self, ledger: &Ledger, prefix: &str) -> Result<String, CmdError> {
        self.catch_up(ledger);
        self.next_in(ledger.document(), prefix)
    }

    /// [`TagHigh::next`] without reading the log first (the caller caught up). The number given
    /// counts as used, so a second call in the same edit gives the next one.
    ///
    /// # Errors
    /// As [`TagHigh::next`].
    pub fn next_in(&mut self, doc: &Document, prefix: &str) -> Result<String, CmdError> {
        let (prefix, n, t) = self.first_free(doc, prefix)?;
        self.high.insert(prefix, n);
        Ok(t)
    }

    /// The tag [`TagHigh::next_in`] would give, without using it up and without reading the log
    /// (for prompts, previews and pick lists, which run every frame). The project keeps its copy
    /// caught up on every change, so this never reads the log.
    ///
    /// # Errors
    /// As [`TagHigh::next`].
    pub fn peek(&self, doc: &Document, prefix: &str) -> Result<String, CmdError> {
        self.first_free(doc, prefix).map(|(_, _, t)| t)
    }

    fn first_free(&self, doc: &Document, prefix: &str) -> Result<(String, u64, String), CmdError> {
        let prefix = prefix.trim_start_matches('-').to_ascii_uppercase();
        let first = self.high.get(&prefix).copied().unwrap_or(0).saturating_add(1);
        // Bounded: a hostile file may hold many tags above the highest the log shows.
        for n in (first..=tag::MAX_TAG_NUMBER).take(10_000) {
            let t = tag::format(&prefix, n, crate::defaults::print::tag_style(doc));
            // Devices and cables share one namespace.
            if !doc.tag_taken(&t) {
                return Ok((prefix, n, t));
            }
        }
        Err(CmdError::refused(format!("No tag number is left for -{prefix}; type a tag.")))
    }
}

// ---------------------------------------------------------------- words

/// A component's tag as stored.
pub fn tag_of(doc: &Document, c: DeviceId) -> Option<&str> {
    doc.devices().get(&c)?.tag()
}

/// A component's tag as drawn: a provisional one with its `?`; a sub-part as its parent's printed tag, the
/// sub-part separator and its own name (`-B07 X01`, `-B07 X01 A1`; `?` for a parent that is gone); a slot the
/// project names by its slot number as its node's tag and slot name ([`crate::plc::slot_tag`]). The one
/// place a device's printed name is made: drawings, hover, reports and answers read it.
pub fn tag_shown_of(doc: &Document, c: DeviceId) -> Option<String> {
    let d = doc.devices().get(&c)?;
    if d.part_of.is_some() {
        let above = doc.belongs_to(c);
        let own = above.last().and_then(|p| doc.devices().get(p)).filter(|p| p.part_of.is_none());
        let mut tag = own.and_then(ecad_model::Device::tag_shown).unwrap_or_else(|| "?".into());
        for p in above.iter().rev().chain([&c]).filter_map(|x| doc.devices().get(x)?.part_of.as_ref()) {
            tag.push_str(&crate::defaults::print::sub_separator(doc));
            tag.push_str(p.name.as_str());
        }
        return Some(tag);
    }
    if matches!(d.device_type, ecad_model::DeviceType::PlcSlot(_))
        && let Some(t) = crate::plc::slot_tag(doc, c)
    {
        return Some(t);
    }
    d.tag_shown()
}

/// A device's tag as a page prints it: as [`tag_shown_of`], but for a node's first slot where the project leaves its number
/// off the drawing (`-N01` for `-N01S00`).
pub fn tag_printed_of(doc: &Document, c: DeviceId) -> Option<String> {
    crate::plc::first_slot_tag(doc, c).or_else(|| tag_shown_of(doc, c))
}

/// The devices whose shown tag has the tag of `c` in it ([`tag_shown_of`]): a node's slots, and every sub-part of
/// it and of them.
pub(crate) fn named_by(doc: &Document, c: DeviceId) -> Vec<DeviceId> {
    let mut out: Vec<DeviceId> = doc.all_sub_parts_of(c);
    for id in doc.plc_slots(c) {
        out.push(id);
        out.extend(doc.all_sub_parts_of(id));
    }
    out
}

/// Whether the project's value `key` says how a device named by another's tag is named ([`tag_shown_of`]).
pub(crate) fn names_by_device(key: &str) -> bool {
    [crate::defaults::print::SUB_SEPARATOR.key, crate::defaults::plc::SLOT_TAG.key, crate::defaults::plc::SLOT_NAME.key].contains(&key)
}

/// A component's tag as drawn, or `(no tag)`.
pub fn tag_words(doc: &Document, c: DeviceId) -> String {
    tag_shown_of(doc, c).unwrap_or_else(|| "(no tag)".into())
}

/// The starter symbol a representation shows, when it shows one.
pub fn rep_starter(doc: &Document, r: &Representation) -> Option<&'static Starter> {
    let item = doc.items().get(r.items.first()?)?;
    let ItemKind::Symbol(inst) = &item.kind else { return None };
    symbols::catalogue::of_definition(doc.definitions().get(&inst.definition)?)
}

/// The definition a representation's symbol shows, with what is drawn of it there.
pub fn rep_definition<'a>(doc: &'a Document, r: &Representation) -> Option<(&'a Definition, Placement)> {
    let item = doc.items().get(r.items.first()?)?;
    let ItemKind::Symbol(inst) = &item.kind else { return None };
    Some((doc.drawn_symbol(*r.items.first()?)?, inst.placement))
}

/// A device's description: its `description`, else its symbol's name ([`symbol_name`]), else `no description`.
pub fn description(doc: &Document, c: DeviceId) -> String {
    description_words(doc, c).english()
}

/// [`description`] as words: a built-in symbol's name reads in the language it is shown in, what a person typed as typed.
pub(crate) fn description_words(doc: &Document, c: DeviceId) -> Sentence {
    if let Some(d) = doc.devices().get(&c).and_then(|x| x.description.as_ref()) {
        return Sentence::subject(d.to_string());
    }
    symbol_words(doc, c).unwrap_or_else(|| Sentence::new("no description"))
}

/// The name of `c`'s own symbol (the definition it was made from; a built-in symbol by its catalogue name), else of
/// the first symbol it is drawn with: what a device with no description is shown as, worked out when shown and
/// never stored.
pub fn symbol_name(doc: &Document, c: DeviceId) -> Option<String> {
    symbol_words(doc, c).map(|w| w.english())
}

/// [`symbol_name`] as words: a built-in symbol's name is ECAD's, any other is as a person typed it.
pub(crate) fn symbol_words(doc: &Document, c: DeviceId) -> Option<Sentence> {
    // A symbol of another library has the name it has there.
    let ours =
        |d: &Definition| symbols::catalogue::built_in(d).or_else(|| symbols::catalogue::of_definition(d).filter(|s| s.name == d.name.as_str()));
    let named = |d: &Definition| ours(d).map_or_else(|| Sentence::subject(d.name.to_string()), |s| Sentence::new(s.name));
    let own = doc.devices().get(&c).and_then(|x| x.definition).and_then(|d| doc.definitions().get(&d));
    own.map(named).or_else(|| doc.representations_of(Subject::Device(c)).find_map(|(_, r)| rep_definition(doc, r).map(|(d, _)| named(d))))
}

/// 1-based page numbers a device is drawn on, in page order, each once.
pub fn page_numbers(doc: &Document, c: DeviceId) -> Vec<usize> {
    let pages: BTreeSet<PageId> = doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect();
    doc.page_order().iter().enumerate().filter(|(_, p)| pages.contains(p)).map(|(i, _)| i + 1).collect()
}

/// `pages 1, 2` or `page 1`.
pub fn pages_words(doc: &Document, c: DeviceId) -> String {
    let n = page_numbers(doc, c);
    let list = n.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
    if n.len() == 1 { format!("page {list}") } else { format!("pages {list}") }
}

/// The page of a device's first representation in page order.
fn first_page(doc: &Document, c: DeviceId) -> Option<PageId> {
    let pages: BTreeSet<PageId> = doc.representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect();
    doc.page_order().iter().find(|p| pages.contains(p)).copied()
}

/// `-K01 (Contactor / relay coil, page 1 "Supply")`.
pub fn holder_words(doc: &Document, c: DeviceId) -> String {
    let page = first_page(doc, c).map(|p| format!(", {}", crate::references::cables::page_words(doc, p))).unwrap_or_default();
    format!("{} ({}{page})", tag_words(doc, c), description(doc, c))
}

/// The device other than `except` that holds tag identity `k` (the same tag), if any.
pub fn holder_of(doc: &Document, k: &tag::Key, except: Option<DeviceId>) -> Option<DeviceId> {
    doc.components_with(k).into_iter().find(|c| Some(*c) != except)
}

/// What holds a tag: a device or a cable (one namespace).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holder {
    Device(DeviceId),
    Cable(ecad_model::CableId),
}

impl Holder {
    /// The holder as an object reference.
    pub fn object(self) -> ecad_model::ObjectRef {
        match self {
            Holder::Device(c) => ecad_model::ObjectRef::Device(c),
            Holder::Cable(c) => ecad_model::ObjectRef::Cable(c),
        }
    }
}

/// The device or cable other than `except` holding tag identity `k`, devices first.
pub(crate) fn variable_holder(doc: &Document, k: &tag::Key, except: Option<ecad_model::ObjectRef>) -> Option<Holder> {
    doc.components_with(k)
        .into_iter()
        .map(Holder::Device)
        .chain(doc.cables_with(k).into_iter().map(Holder::Cable))
        .find(|h| Some(h.object()) != except)
}

/// A cable's tag as drawn.
pub fn cable_tag_shown_of(doc: &Document, k: ecad_model::CableId) -> Option<String> {
    doc.cables().get(&k)?.tag_shown()
}

/// `-K03 (Contactor / relay coil, 101-C-1)` or `-W01 (cable, 3 wires)`.
pub(crate) fn holder_words_of(doc: &Document, h: Holder) -> String {
    match h {
        Holder::Device(c) => holder_words(doc, c),
        Holder::Cable(k) => {
            let n = doc.cables().get(&k).map_or(0, |c| c.cores.len());
            format!("{} (cable, {n} wire{})", cable_tag_shown_of(doc, k).as_deref().unwrap_or("(no tag)"), if n == 1 { "" } else { "s" })
        }
    }
}

/// The prefix of new cable tags: the project's `cable_prefix`, else the library's.
pub fn cable_prefix(doc: &Document) -> String {
    doc.settings().cable_prefix.as_ref().map_or_else(|| unlisted::text(doc, &unlisted::CABLE_PREFIX).to_string(), |p| p.to_string())
}

/// The prefix of new busbar tags: the project's `busbar_prefix`, else the library's.
pub fn busbar_prefix(doc: &Document) -> String {
    doc.settings().busbar_prefix.as_ref().map_or_else(|| unlisted::text(doc, &unlisted::BUSBAR_PREFIX).to_string(), |p| p.to_string())
}

/// The tag a new cable gets: `typed` as stored (normalised; `-W?` is the next
/// provisional), else the next automatic one (`-W01`, or `-W?1` with provisional tags on).
///
/// # Errors
/// A typed tag that cannot be stored, or that a device or cable holds (with the next free one).
pub fn new_cable_tag(ledger: &Ledger, high: &mut TagHigh, typed: Option<&str>) -> Result<tag::Given, CmdError> {
    high.catch_up(ledger);
    let doc = ledger.document();
    match typed {
        Some(t) => {
            let given = match tag::enter(t, crate::defaults::print::tag_style(doc))? {
                tag::Entry::Next(p) => return Ok(tag::Given::new(high.next_provisional_in(doc, &p), tag::TagState::Provisional)),
                tag::Entry::Tag(g) => g,
            };
            if let Some(h) = variable_holder(doc, &given.key(), None) {
                let next = tag::prefix_of(&given.text).and_then(|p| high.peek(doc, &p).ok());
                let way = next.map_or_else(|| "Choose another tag.".to_string(), |n| format!("Choose another tag (the next free one is {n})."));
                return Err(CmdError::in_use(
                    holder_words_of(doc, h),
                    format!("Tag {} is already used by {}. {way}", given.shown(), holder_words_of(doc, h)),
                ));
            }
            Ok(given.placed())
        }
        None => high.next_auto_in(doc, &cable_prefix(doc)),
    }
}

/// The refusal of a duplicate, with the ways forward.
pub(crate) fn duplicate_words(doc: &Document, t: &str, holder: DeviceId, way: &str) -> String {
    format!("Tag {t} is already used by {}. {way}", holder_words(doc, holder))
}

/// The noun of an exclusive kind, for "already has a …".
pub(super) fn noun(s: &Starter) -> &'static str {
    match s.key {
        key if key.is_coil() => "coil",
        K::Mcb1 | K::Mcb2 | K::Mcb1n => "MCB",
        K::Fuse => "fuse",
        K::Psu | K::Psuok1 | K::Psuok3 | K::Psu3 | K::Ups | K::Dcdc => "power supply",
        K::Lamp => "lamp",
        K::Motor3 | K::Motor1 | K::Motordc | K::Motor6 | K::Fan1 | K::Fan3 => "motor",
        K::Trafo | K::Trafoct | K::Trafo3 | K::Trafotap => "transformer",
        _ => "head symbol",
    }
}

/// The plural of [`noun`].
pub(super) fn noun_plural(s: &Starter) -> &'static str {
    match s.key {
        key if key.is_coil() => "coils",
        K::Mcb1 | K::Mcb2 | K::Mcb1n => "MCBs",
        K::Fuse => "fuses",
        K::Psu | K::Psuok1 | K::Psuok3 | K::Psu3 | K::Ups | K::Dcdc => "power supplies",
        K::Lamp => "lamps",
        K::Motor3 | K::Motor1 | K::Motordc | K::Motor6 | K::Fan1 | K::Fan3 => "motors",
        K::Trafo | K::Trafoct | K::Trafo3 | K::Trafotap => "transformers",
        _ => "head symbols",
    }
}

/// The plural noun of head representation `h`, for "has two …".
pub(crate) fn head_nouns(doc: &Document, h: RepresentationId) -> &'static str {
    doc.representations().get(&h).and_then(|r| rep_starter(doc, r)).map_or("head symbols", noun_plural)
}

/// The device printed as `t` where that is not its own tag ([`tag_shown_of`]): a sub-part (`-B07 X01`) or a
/// slot named by its slot number (`-N01S03`), case and a leading `-` ignored. A scan of those devices: for
/// commands only.
pub fn printed_named(doc: &Document, t: &str) -> Option<DeviceId> {
    let bare = |s: &str| s.trim().trim_start_matches('-').to_lowercase();
    let want = bare(t);
    doc.devices()
        .iter()
        .filter(|(_, d)| d.part_of.is_some() || matches!(d.device_type, DeviceType::PlcSlot(_)))
        .map(|(id, _)| *id)
        .find(|id| tag_shown_of(doc, *id).is_some_and(|s| bare(&s) == want))
}

/// A device named by `t`: a hex ID (32 digits) of a device, else any name the app prints for it
/// ([`tag_shown_of`]): its own tag (a provisional `-K?3` included), a sub-part's `-B07 X01`, a slot's
/// `-N01S03`, a connector's half (`-X10.S`), each also with its function and location in front
/// (`=F1+CP1-K01`). The one reader of a device typed into a command ([`device_or_half_named`] keeps the half).
///
/// # Errors
/// No device of that name ("No device -A9."; one in another place than typed included), or two devices with
/// that tag ("Two devices are tagged -A9: name one by its ID.").
pub fn device_named(doc: &Document, t: &str) -> Result<DeviceId, CmdError> {
    device_or_half_named(doc, t).map(|d| d.device)
}

/// [`device_named`], with the half when `t` is a connector half's name: for a command with a value per half.
///
/// # Errors
/// As [`device_named`].
pub fn device_or_half_named(doc: &Document, t: &str) -> Result<DeviceOrHalf, CmdError> {
    let t = t.trim();
    if let Some(d) = DeviceOrHalf::parse(t).filter(|d| doc.devices().contains_key(&d.device)) {
        return Ok(d);
    }
    let style = crate::defaults::print::tag_style(doc);
    if let Some(c) = tagged(doc, t)? {
        return Ok(c);
    }
    // The place in front of a tag ends at one of its `-` (a location may hold others).
    if t.starts_with(['=', '+']) {
        for (i, _) in t.match_indices('-') {
            let (place, tag) = t.split_at(i);
            if let Some(c) = tagged(doc, tag)?
                && printed_place(doc, c.device, place)
            {
                return Ok(c);
            }
        }
    }
    Err(CmdError::not_found("device", format!("No device {}.", tag::normalise(t, style).unwrap_or_else(|_| t.to_string()))))
}

/// The device with tag, printed name or connector half `t`, no place in front.
fn tagged(doc: &Document, t: &str) -> Result<Option<DeviceOrHalf>, CmdError> {
    if let Ok(tag::Entry::Tag(given)) = tag::enter(t, crate::defaults::print::tag_style(doc)) {
        match doc.components_with(&given.key()).as_slice() {
            [] => {}
            [one] => return Ok(Some((*one).into())),
            _ => return Err(CmdError::refused(format!("Two devices are tagged {}: name one by its ID.", given.shown()))),
        }
    }
    if let Some(c) = printed_named(doc, t) {
        return Ok(Some(c.into()));
    }
    Ok(match crate::connectors::resolve(doc, t) {
        Some(Ok((device, Some(side), None))) => Some(DeviceOrHalf { device, half: side.key().and_then(|k| k.side()) }),
        _ => None,
    })
}

/// Whether `place` is what the drawing may print in front of `c`'s tag: its function, the location of the
/// device or of one of its symbols, or both, each as its full designation or its own level alone
/// ([`crate::locations::shown_tag`]).
fn printed_place(doc: &Document, c: DeviceId, place: &str) -> bool {
    use crate::locations::designations::{Aspect, designation_of, level_of};
    let written = |a: Aspect, keys: Vec<String>| {
        let shown = keys.into_iter().flat_map(move |k| [designation_of(doc, a, &k), level_of(doc, a, &k)]).flatten();
        std::iter::once(String::new()).chain(shown).collect::<Vec<_>>()
    };
    let functions = written(Aspect::Function, crate::locations::resolve_function(doc, c).key.into_iter().collect());
    let of_symbols = doc.representations_of(Subject::Device(c)).filter_map(|(_, r)| crate::locations::rep_location(doc, c, r).key);
    let locations = written(Aspect::Location, crate::locations::resolve(doc, c).key.into_iter().chain(of_symbols).collect());
    let want = place.trim().to_lowercase();
    functions.iter().any(|f| locations.iter().any(|l| want == format!("{f}{l}").to_lowercase()))
}

/// A connection point named by `t`: its hex ID, else the name the app prints for it: `-K01:A1`, a terminal's
/// `-X01:3` (`-X01:3.L` for a level), a connector pin's `-X10.S:3`, on a sub-part too (`-B07 X01.P:3`). The
/// sides of one terminal print one name, which gives its first side.
///
/// # Errors
/// No device or connection point of that name, or two that print it.
pub fn point_named(doc: &Document, t: &str) -> Result<ConnectionPointId, CmdError> {
    let t = t.trim();
    if let Some(p) = ConnectionPointId::parse(t).filter(|p| doc.connection_points().contains_key(p)) {
        return Ok(p);
    }
    if let Some(named) = crate::connectors::resolve(doc, t)
        && let (_, _, Some(p)) = named?
    {
        return Ok(p);
    }
    let Some((device, name)) = t.split_once(':') else {
        return Err(CmdError::not_found("connection point", format!("No connection point {t}: name one by its device and point, such as -K01:A1.")));
    };
    let (c, name) = (device_named(doc, device)?, name.trim());
    let printed = |p: ConnectionPointId| crate::terminal_strips::terminal_blocks::connection_point_name(doc, p);
    let stored = |p: ConnectionPointId| crate::devices::merge::label_of(doc, p);
    let lower = name.to_lowercase();
    // As printed, then as stored (a terminal's position, a point's key), then either in another case.
    let ways: [&dyn Fn(ConnectionPointId) -> bool; 4] =
        [&|p| printed(p) == name, &|p| stored(p) == name, &|p| printed(p).to_lowercase() == lower, &|p| stored(p).to_lowercase() == lower];
    let points = |is: &dyn Fn(ConnectionPointId) -> bool| -> Vec<ConnectionPointId> {
        doc.connection_points_of(c).map(|(p, _)| p).filter(|p| is(*p)).collect()
    };
    let mut found = ways.into_iter().map(points).find(|v| !v.is_empty()).unwrap_or_default();
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        // The sides of one drawn terminal level print one name; a level drawn twice is two terminals.
        let blocks = crate::terminal_strips::terminal_blocks::drawings(doc, &found);
        let levels: BTreeSet<u32> = found.iter().map(|p| crate::terminal_strips::terminal_blocks::level_of(doc, *p).0).collect();
        if blocks.len() == 1 && levels.len() == 1 {
            found.sort_by_key(|p| doc.connection_points().get(p).and_then(|x| x.key.clone()));
            found.truncate(1);
        }
    }
    match found.as_slice() {
        [one] => Ok(*one),
        [] => Err(CmdError::refused(format!("{} has no connection point {name}.", tag_words(doc, c)))),
        _ => Err(CmdError::refused(format!("{} has more than one connection point {name}: name one by its ID.", tag_words(doc, c)))),
    }
}
