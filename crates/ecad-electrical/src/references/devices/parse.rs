//! The grammar of what a part offers and where its contact table goes: `3P+1NO+1NC`, `at 12,-30`.

use std::borrow::Cow;

use crate::CmdError;
use crate::devices::traits::DeviceKind;
use crate::symbols::rules::contact_digits;
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::devices::contacts::{DELAYED, MAX_OFFSET_MM, MAX_POLES};
use ecad_model::objects::devices::{ContactEntry, ContactLabel, ContactPoles, ContactSet, ContactTable, OwnTable, TableDescriptions, TableRows};
use ecad_model::{ContactMirror, Device as StoredDevice, DeviceId, Document, Pt};

/// The `setprop` key of the contacts a part offers: `3P+1NO+1NC`. A typed field, never in a
/// property bag.
pub const CONTACTS_KEY: &str = "contacts";
/// The `setprop` key of where a switching device's contact table goes. A typed field.
pub const MIRROR_KEY: &str = "mirror";

// ---------------------------------------------------------------- offer grammar

/// One pole a part offers, with its labels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferedPole {
    /// Two labels (NO, NC), or three for a change-over (common, NC side, NO side).
    pub labels: Vec<String>,
    pub kind: PoleKind,
    /// A power (main) pole rather than an auxiliary contact.
    pub power: bool,
    /// It moves after the time of its timer.
    pub delayed: bool,
}

impl OfferedPole {
    /// What sort of contact it is.
    pub(crate) fn sort(&self) -> crate::symbols::delayed::Sort {
        crate::symbols::delayed::Sort { power: self.power, kind: self.kind, delayed: self.delayed }
    }
}

/// The refusal of an unreadable offer.
pub(crate) fn not_a_contact_list(text: &str) -> String {
    let shown: String = text.trim().chars().take(40).collect();
    format!("\"{shown}\" is not a contact list. Write it like 3P+1NO+1NC+1CO, or 13/14 NO, 21/22 NC, 11/12/14 CO.")
}

/// The refusal of an entry that says a delay in another way than the list has it.
fn not_delayed_so(entry: &str) -> CmdError {
    let shown: String = entry.trim().chars().take(40).collect();
    CmdError::refused(format!(
        "\"{shown}\" is not a delayed contact. Write delayed after the contact, like 17/18 NO delayed or 1CO delayed. Whether it is on-delay or off-delay is the timer function of the device."
    ))
}

/// Read a typed offer: entries separated by `+` or `,`, case-insensitive, spaces
/// ignored. `3P` (power NO poles), `1PNC` (power NC poles), `1NO` / `2NC` (auxiliary contacts), or
/// one contact with explicit labels: `13/14 NO`, `21/22 NC`, `L1/T1 P`, `1/2 PNC`; change-over contacts `2CO` or
/// `11/12/14 CO` (common, NC side, NO side). `delayed` after an auxiliary contact is one that moves after its timer's time:
/// `17/18 NO delayed`, `1CO delayed`. It is never told from a contact's numbers.
///
/// # Errors
/// Unreadable text, no poles, or more than [`MAX_POLES`].
pub(crate) fn parse_set(text: &str) -> Result<ContactSet, CmdError> {
    let bad = || CmdError::refused(not_a_contact_list(text));
    let too_many = || CmdError::refused(format!("A part offers at most {MAX_POLES} contacts."));
    let mut out: Vec<ContactEntry> = Vec::new();
    for entry in text.split(['+', ',']) {
        let e: String = entry.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_ascii_uppercase();
        if e.is_empty() {
            return Err(bad());
        }
        let (e, delayed) = e.strip_suffix(&DELAYED.to_ascii_uppercase()).map_or((e.as_str(), false), |e| (e, true));
        if e.is_empty() || e.contains("DELAY") {
            return Err(not_delayed_so(entry));
        }
        let (body, kind, power) = if let Some(b) = e.strip_suffix("PNC") {
            (b, PoleKind::Nc, true)
        } else if let Some(b) = e.strip_suffix("CO") {
            (b, PoleKind::Co, false)
        } else if let Some(b) = e.strip_suffix("NO") {
            (b, PoleKind::No, false)
        } else if let Some(b) = e.strip_suffix("NC") {
            (b, PoleKind::Nc, false)
        } else if let Some(b) = e.strip_suffix('P') {
            (b, PoleKind::No, true)
        } else {
            return Err(bad());
        };
        if power && delayed {
            return Err(CmdError::refused(format!("\"{}\" is a main contact: only an auxiliary contact can be delayed.", entry.trim())));
        }
        let label = |l: &str| {
            let ok = !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
            if ok { ContactLabel::new(l).ok() } else { None }
        };
        let parts: Vec<&str> = body.split('/').collect();
        let poles = if let [a, b, c] = parts.as_slice() {
            // Three labels: a change-over (common, NC side, NO side).
            if kind != PoleKind::Co {
                return Err(bad());
            }
            ContactPoles::Changeover([label(a).ok_or_else(bad)?, label(b).ok_or_else(bad)?, label(c).ok_or_else(bad)?])
        } else if let [a, b] = parts.as_slice() {
            if kind == PoleKind::Co {
                return Err(bad());
            }
            ContactPoles::Labels([label(a).ok_or_else(bad)?, label(b).ok_or_else(bad)?])
        } else if parts.len() > 1 {
            return Err(bad());
        } else {
            let n: usize = body.parse().map_err(|_| bad())?;
            if n == 0 {
                return Err(bad());
            }
            ContactPoles::Count(u8::try_from(n).ok().and_then(std::num::NonZeroU8::new).ok_or_else(too_many)?)
        };
        out.push(ContactEntry { poles, kind, power, delayed });
        if out.iter().map(ContactEntry::len).sum::<usize>() > MAX_POLES {
            return Err(too_many());
        }
    }
    if out.is_empty() {
        return Err(bad());
    }
    Ok(ContactSet::new(out))
}

/// The poles `set` offers, numbered: power NO poles `1/2`, `3/4`…, power NC poles
/// continuing the power numbering, auxiliary contacts with the IEC sequence digit in written order
/// (`13/14` NO, `21/22` NC, `31/32/34` CO), which a delayed one shares and ends with 5 to 8 (`17/18`, [`contact_digits`]). A counted
/// pole skips labels already offered, and the sequence digit of a delayed contact is no other's.
pub(crate) fn poles_offered(set: &ContactSet) -> Vec<OfferedPole> {
    let mut out: Vec<OfferedPole> = Vec::new();
    let (mut power_n, mut seq) = (0u32, 0u32);
    for e in set.entries() {
        let (kind, power, delayed) = (e.kind, e.power, e.delayed);
        let listed = |ls: &[ContactLabel]| OfferedPole { labels: ls.iter().map(ToString::to_string).collect(), kind, power, delayed };
        match &e.poles {
            ContactPoles::Labels(ls) => out.push(listed(ls)),
            ContactPoles::Changeover(ls) => out.push(listed(ls)),
            ContactPoles::Count(n) => {
                for _ in 0..n.get() {
                    let labels = loop {
                        let labels = if power {
                            power_n += 1;
                            vec![(2 * power_n - 1).to_string(), (2 * power_n).to_string()]
                        } else {
                            seq += 1;
                            contact_digits(kind, delayed).iter().map(|d| format!("{seq}{d}")).collect::<Vec<_>>()
                        };
                        let sequence = |l: &str| l.len() == 2 && l.starts_with(|d: char| d.to_digit(10) == Some(seq));
                        let is_taken = |o: &OfferedPole| {
                            let by_digit = !power && !o.power && (delayed || o.delayed);
                            o.labels.iter().any(|l| labels.contains(l) || (by_digit && sequence(l)))
                        };
                        if !out.iter().any(is_taken) {
                            break labels;
                        }
                    };
                    out.push(OfferedPole { labels, kind, power, delayed });
                }
            }
        }
    }
    out
}

/// Read an offer and number its poles ([`parse_set`], [`poles_offered`]).
///
/// # Errors
/// As [`parse_set`].
pub fn parse_offer(text: &str) -> Result<Vec<OfferedPole>, CmdError> {
    parse_set(text).map(|s| poles_offered(&s))
}

/// The contacts component `c` offers: its typed set ([`crate::devices::traits::Contacts`]); `None` when its
/// group has no contacts.
pub(crate) fn contacts_of(doc: &Document, c: DeviceId) -> Option<&ContactSet> {
    doc.devices().get(&c)?.device_type.as_contacts().map(|x| x.contacts())
}

/// The contacts device `d` offers: the list typed on it, else what its parts bring together
/// ([`StoredDevice::part_contacts`]); none for a group with no contacts.
pub(crate) fn offered(d: &StoredDevice) -> Option<Cow<'_, ContactSet>> {
    let own = d.device_type.as_contacts()?.contacts();
    let set = if own.is_empty() { Cow::Owned(d.part_contacts().unwrap_or_default()) } else { Cow::Borrowed(own) };
    (!set.is_empty()).then_some(set)
}

/// `set`, what device `d` offers, in words: as typed when one list says it all, whether the device's or one part's; added
/// up when several parts bring it.
fn offer_words(d: &StoredDevice, set: &ContactSet) -> String {
    let own = d.device_type.as_contacts().map(|x| x.contacts());
    let mut typed = own.into_iter().chain(d.main.iter().map(|m| &m.contacts)).chain(d.accessories.iter().map(|a| &a.line.contacts));
    if typed.any(|t| t == set) { set.to_string() } else { set.added_up().to_string() }
}

/// The contacts the parts of device `c` bring, in words, when no list is typed on it: what its panel shows as the
/// part's.
pub fn from_its_parts(doc: &Document, c: DeviceId) -> Option<String> {
    let d = doc.devices().get(&c)?;
    d.device_type.as_contacts().filter(|x| x.contacts().is_empty())?;
    offered(d).map(|s| offer_words(d, &s))
}

/// What component `c` offers, in words and numbered, when it offers any.
pub fn offer_of(doc: &Document, c: DeviceId) -> Option<(String, Vec<OfferedPole>)> {
    let d = doc.devices().get(&c)?;
    offered(d).map(|s| (offer_words(d, &s), poles_offered(&s)))
}

/// The contacts typed for a part of device `d` (named `who`); blank clears them.
///
/// # Errors
/// A device whose group has no contacts; as [`parse_set`].
pub(crate) fn part_contacts(d: &StoredDevice, who: &str, text: Option<&str>) -> Result<ContactSet, CmdError> {
    match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => Ok(ContactSet::default()),
        Some(_) if d.device_type.as_contacts().is_none() => Err(no_contacts(d, who)),
        Some(t) => parse_set(t),
    }
}

/// Refuses device `d` (named `who`) when its parts bring more contacts together than a device has.
///
/// # Errors
/// They do, in words.
pub(crate) fn parts_fit(d: &StoredDevice, who: &str) -> Result<(), CmdError> {
    d.part_contacts().map(drop).map_err(|why| CmdError::refused(format!("{who}: {why}.")))
}

fn no_contacts(d: &StoredDevice, who: &str) -> CmdError {
    CmdError::refused(format!("{who} is a {}: it has no contacts.", d.device_type.group().label().to_lowercase()))
}

/// Device `d` (named `who` in refusals) with its contacts set to the typed `text` (`None` or blank
/// clears them).
///
/// # Errors
/// A device whose group has no contacts; as [`parse_set`].
pub fn with_contacts(d: &StoredDevice, who: &str, text: Option<&str>) -> Result<StoredDevice, CmdError> {
    let set = match text.map(str::trim).filter(|t| !t.is_empty()) {
        None => ContactSet::default(),
        Some(t) => parse_set(t)?,
    };
    let mut out = d.clone();
    match out.device_type.as_contacts_mut() {
        Some(x) => *x.contacts_mut() = set,
        None if set.is_empty() => {}
        None => {
            return Err(no_contacts(d, who));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- placement

/// Where a device's table goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Placement {
    /// Under the head, at the project's distance.
    Below,
    Right,
    Off,
    /// Millimetres from the head symbol's insertion point (Move Mirror Table).
    At(Pt),
}

impl Placement {
    /// Its stored word: `below`, `right`, `off`, `at 12,-30`.
    pub fn word(self) -> String {
        match self {
            Placement::Below => "below".into(),
            Placement::Right => "right".into(),
            Placement::Off => "off".into(),
            Placement::At(p) => format!("at {},{}", trim_num(p.x), trim_num(p.y)),
        }
    }

    /// The placement a stored [`ContactTable`] says.
    pub(crate) fn of_table(t: ContactTable) -> Placement {
        match t {
            ContactTable::Below => Placement::Below,
            ContactTable::Right => Placement::Right,
            ContactTable::Off => Placement::Off,
            ContactTable::At { dx, dy } => Placement::At(Pt::new(dx, dy)),
        }
    }

    /// Its stored form.
    pub fn table(self) -> ContactTable {
        match self {
            Placement::Below => ContactTable::Below,
            Placement::Right => ContactTable::Right,
            Placement::Off => ContactTable::Off,
            Placement::At(p) => ContactTable::At { dx: p.x, dy: p.y },
        }
    }

    fn of_default(m: ContactMirror) -> Placement {
        match m {
            ContactMirror::Below => Placement::Below,
            ContactMirror::Right => Placement::Right,
            ContactMirror::Off => Placement::Off,
        }
    }
}

/// A number without trailing zeros (`12`, `-3.5`), rounded to a hundredth of a millimetre.
fn trim_num(v: f64) -> String {
    let r = (v * 100.0).round() / 100.0;
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r}")
}

/// The refusal of an unreadable `mirror` value.
pub(crate) fn not_a_placement(text: &str) -> String {
    let shown: String = text.trim().chars().take(40).collect();
    format!("\"{shown}\" is not a table placement. Use below, right, off, or at dx,dy in millimetres.")
}

/// Read a `mirror` value.
///
/// # Errors
/// Not one of the words, or an offset that is not two finite numbers within [`MAX_OFFSET_MM`].
pub fn parse_mirror(text: &str) -> Result<Placement, CmdError> {
    let t = text.trim();
    if let Some(m) = <ContactMirror as ecad_model::Word>::parse(t) {
        return Ok(Placement::of_default(m));
    }
    let lower = t.to_ascii_lowercase();
    let rest = lower.strip_prefix("at").ok_or_else(|| CmdError::refused(not_a_placement(t)))?.trim();
    let (a, b) = rest.split_once(',').ok_or_else(|| CmdError::refused(not_a_placement(t)))?;
    let (x, y) = (
        a.trim().parse::<f64>().map_err(|_| CmdError::refused(not_a_placement(t)))?,
        b.trim().parse::<f64>().map_err(|_| CmdError::refused(not_a_placement(t)))?,
    );
    if !(x.is_finite() && y.is_finite() && x.abs() <= MAX_OFFSET_MM && y.abs() <= MAX_OFFSET_MM) {
        return Err(CmdError::refused(not_a_placement(t)));
    }
    Ok(Placement::At(Pt::new(x, y)))
}

/// The table placement a typed `mirror` value says; `None` for empty, `default` or `project
/// default` (the project's default).
///
/// # Errors
/// As [`parse_mirror`].
pub fn table_of_typed(text: Option<&str>) -> Result<Option<ContactTable>, CmdError> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else { return Ok(None) };
    if t.eq_ignore_ascii_case("default") || t.to_ascii_lowercase().starts_with("project default") {
        return Ok(None);
    }
    Ok(Some(parse_mirror(t)?.table()))
}

/// Device `d` (named `who` in refusals) with its contact table placed at `table` (`None`: the
/// project's default).
///
/// # Errors
/// [`set_table`]'s.
pub(crate) fn with_table(d: &StoredDevice, who: &str, table: Option<ContactTable>) -> Result<StoredDevice, CmdError> {
    set_table(d, who, table.is_none(), |t| t.place = table)
}

/// Device `d` (named `who` in refusals) with what it says of its contact table changed by `set`. `clears`: it gives back the project's
/// default, which every device has already.
///
/// # Errors
/// A device whose type keeps nothing of a contact table: it is no switching device and no protection with contacts.
fn set_table(d: &StoredDevice, who: &str, clears: bool, set: impl FnOnce(&mut OwnTable)) -> Result<StoredDevice, CmdError> {
    let mut out = d.clone();
    match out.device_type.as_contacts_mut().and_then(|x| Some((x.table()?, x))) {
        Some((mut table, x)) => {
            set(&mut table);
            x.set_table(table);
        }
        None if clears => {}
        None => {
            return Err(CmdError::refused(format!(
                "{who} says nothing of its own about a contact table: only a switching device and a breaker or relay that protects do. Where it \
                 has one, the project's settings place it."
            )));
        }
    }
    Ok(out)
}

/// What device `c` says of its contact table.
fn own_table(doc: &Document, c: DeviceId) -> OwnTable {
    doc.devices().get(&c).and_then(|x| x.device_type.as_contacts()).and_then(|x| x.table()).unwrap_or_default()
}

/// Where `c`'s table goes and whether the device says so itself (else the project default).
pub fn placement_of(doc: &Document, c: DeviceId) -> (Placement, bool) {
    match own_table(doc, c).place {
        Some(t) => (Placement::of_table(t), true),
        None => (Placement::of_default(doc.settings().contact_mirror), false),
    }
}

/// The property key of whether a device's contact table prints its device's description beside each contact
/// (`shown`, `hidden`, or null for the project's default).
pub const DESCRIPTIONS_KEY: &str = "contact_descriptions";

/// Device `d` (named `who`) with its table's descriptions set to `value` (`shown`, `hidden`, none: the project's
/// default).
///
/// # Errors
/// A word that is not `shown` or `hidden`, or a device whose type keeps nothing of a contact table.
pub(crate) fn with_descriptions(d: &StoredDevice, who: &str, value: Option<&str>) -> Result<StoredDevice, CmdError> {
    let v = match value.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(<TableDescriptions as ecad_model::Word>::parse(t).ok_or_else(|| {
            CmdError::refused(format!("\"{t}\" is not a choice for contact table descriptions: say shown or hidden, or null for the project's."))
        })?),
        None => None,
    };
    set_table(d, who, v.is_none(), |t| t.descriptions = v)
}

/// What device `c` says itself of the descriptions in its contact table.
pub(crate) fn own_descriptions(doc: &Document, c: DeviceId) -> Option<TableDescriptions> {
    own_table(doc, c).descriptions
}

/// Whether device `c`'s contact table prints its device's description beside each contact: its own setting, else the project's.
pub fn descriptions_shown(doc: &Document, c: DeviceId) -> bool {
    let shown = own_descriptions(doc, c).map(|t| t == TableDescriptions::Shown);
    shown.unwrap_or_else(|| {
        ecad_model::registry::resolve(doc, &crate::defaults::print::CONTACT_TABLE_DESCRIPTIONS, ecad_model::registry::Scope::project()).word()
            != "hidden"
    })
}

/// The property key of which contacts a device's contact table lists (`used`, `all`, or null for the
/// project's default).
pub const ROWS_KEY: &str = "contact_rows";

/// Device `d` (named `who`) with its table listing the contacts `value` says (`used`, `all`, none: the project's
/// default).
///
/// # Errors
/// A word that is not `used` or `all`, or a device whose type keeps nothing of a contact table.
pub(crate) fn with_rows(d: &StoredDevice, who: &str, value: Option<&str>) -> Result<StoredDevice, CmdError> {
    let v = match value.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(<TableRows as ecad_model::Word>::parse(t).ok_or_else(|| {
            CmdError::refused(format!("\"{t}\" is not a choice of contacts for the contact table: say used or all, or null for the project's."))
        })?),
        None => None,
    };
    set_table(d, who, v.is_none(), |t| t.rows = v)
}

/// Which contacts device `c`'s contact table lists, and whether the device says so itself (else the project's default).
pub fn rows_listed(doc: &Document, c: DeviceId) -> (TableRows, bool) {
    if let Some(own) = own_table(doc, c).rows {
        return (own, true);
    }
    let project = ecad_model::registry::resolve(doc, &crate::defaults::print::CONTACT_TABLE_ROWS, ecad_model::registry::Scope::project());
    (<TableRows as ecad_model::Word>::parse(project.word()).unwrap_or(TableRows::All), false)
}
