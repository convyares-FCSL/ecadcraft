//! The device checks: a device's tag, parts, function and location.

use super::*;
use crate::circuits::paths::Paths;

/// The checks of component `c`, reading the book and grids through `places`, shared across a Checks
/// pass so the book is built at most once.
pub(crate) fn component_checks_in(places: &mut Places<'_>, c: DeviceId, m: &dyn Look) -> Vec<Check> {
    let doc = places.doc();
    let mut out = Vec::new();
    designation_checks(places, c, &mut out);
    // A provisional tag, and a tag a cable holds too.
    if let Some(device) = doc.devices().get(&c)
        && let (Some(key), Some(t)) = (device.tag_key(), device.tag_shown())
        && (device.is_provisional() || !doc.cables_with(&key).is_empty())
    {
        // Located only when there is a row to show (a build visits every device).
        let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
        if device.is_provisional() {
            out.push(Check {
                kind: Kind::ProvisionalTag,
                page,
                at,
                object: Object::Device(c),
                said: Sentence::subject(Fill::own(t.clone())),
                fix: Some(Fix::Finalise),
            });
        }
        if !doc.cables_with(&key).is_empty() {
            out.push(Check {
                kind: Kind::DuplicateTag,
                page,
                at,
                object: Object::Device(c),
                said: Sentence::new("A cable and a device share {tag}").with("tag", Fill::own(t.clone())),
                fix: None,
            });
        }
    }
    crate::devices::network::checks(places, c, &mut out);
    // A sub-part whose device is gone or belongs to it in turn; a name its device uses twice.
    if let Some(p) = doc.devices().get(&c).and_then(|d| d.part_of.as_ref()) {
        let who = crate::devices::tags::tag_words(doc, c);
        let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
        let parent = doc.devices().get(&p.device);
        let orphan = match parent {
            None => Some(Sentence::new("{who} belongs to a device that no longer exists").with("who", Fill::own(who.clone()))),
            Some(_) if doc.all_sub_parts_of(c).contains(&p.device) => Some(
                Sentence::new("{who} belongs to {parent}, which belongs to it")
                    .with("who", Fill::own(who.clone()))
                    .with("parent", Fill::name(About::Device(p.device), crate::devices::tags::tag_words(doc, p.device))),
            ),
            Some(_) => None,
        };
        if let Some(said) = orphan {
            out.push(Check { kind: Kind::SubpartOrphan, page, at, object: Object::Device(c), said, fix: None });
        }
        let key = ecad_model::objects::sub_part::name_key(p.name.as_str());
        let twice = doc.sub_parts_of(p.device).any(|s| {
            s != c
                && doc
                    .devices()
                    .get(&s)
                    .and_then(|d| d.part_of.as_ref())
                    .is_some_and(|q| ecad_model::objects::sub_part::name_key(q.name.as_str()) == key)
        });
        if parent.is_some() && twice {
            let said = Sentence::new("{who} has two sub-parts named {name}")
                .with("who", Fill::name(About::Device(p.device), crate::devices::tags::tag_words(doc, p.device)))
                .with("name", p.name.to_string());
            out.push(Check { kind: Kind::SubpartTwice, page, at, object: Object::Device(c), said, fix: None });
        }
    }
    // Drawn beyond the part's offer, ringed at the first such pole.
    for (said, page, at) in crate::references::devices::read::count_checks(doc, c) {
        out.push(Check { kind: Kind::TooManyContacts, page, at, object: Object::Device(c), said, fix: None });
    }
    // Checks read only the typed rating; a note is not a rating.
    if let Some(d) = doc.devices().get(&c)
        && d.has_no_rating()
    {
        let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
        let tag = crate::devices::tags::tag_words(doc, c);
        let said = match &d.rating_note {
            Some(n) => Sentence::new("{tag} has no rating ('{note}' is a note)").with("tag", Fill::own(tag)).with("note", n.to_string()),
            None => Sentence::new("{tag} has no rating").with("tag", Fill::own(tag)),
        };
        out.push(Check { kind: Kind::NoRating, page, at, object: Object::Device(c), said, fix: None });
    }
    out.extend(super::coils::nothing_works_it(places, c));
    out.extend(super::coils::second_coil(places, c));
    // A busbar is drawn by its runs: one with none is in the BOM but on no page.
    if doc.devices().get(&c).is_some_and(|d| matches!(d.device_type, ecad_model::DeviceType::Busbar(_))) && doc.runs_of(c).next().is_none() {
        let said = Sentence::new("{tag} has no runs drawn").with("tag", Fill::own(crate::devices::tags::tag_words(doc, c)));
        out.push(Check { kind: Kind::BusbarNotDrawn, page: None, at: None, object: Object::Device(c), said, fix: None });
    }
    out.extend(kinds_differ(places, c));
    part_differs(places, c, &mut out);
    delays_differ(places, c, &mut out);
    // Data stored from the symbol at placement, against the symbol drawn now.
    if let Some((stored, drawn)) = crate::symbols::rules::bank_ways_mismatch(doc, c) {
        let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
        let said = Sentence::new("{who} has {stored} ways; its symbol draws {drawn}")
            .with("who", Fill::own(crate::devices::tags::tag_words(doc, c)))
            .with("stored", stored)
            .with("drawn", drawn);
        out.push(Check { kind: Kind::SymbolMismatch, page, at, object: Object::Device(c), said, fix: None });
    }
    if let Some((stored, drawn)) = crate::symbols::rules::channels_past(doc, c) {
        let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
        let said = Sentence::new("{who} draws channel {drawn}; its Channels is {stored}")
            .with("who", Fill::own(crate::devices::tags::tag_words(doc, c)))
            .with("stored", stored)
            .with("drawn", drawn);
        out.push(Check { kind: Kind::SymbolMismatch, page, at, object: Object::Device(c), said, fix: None });
    }
    for (t, stored) in crate::symbols::rules::pe_mismatches(doc, c) {
        let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
        let point = format!("{}:{}", crate::devices::tags::tag_words(doc, c), crate::devices::merge::label_of(doc, t));
        let said = if stored {
            Sentence::new("{point} is a protective earth point; its symbol draws none").with("point", Fill::name(About::ConnectionPoint(t), point))
        } else {
            Sentence::new("{point} is not a protective earth point; its symbol draws one").with("point", Fill::name(About::ConnectionPoint(t), point))
        };
        out.push(Check { kind: Kind::SymbolMismatch, page, at, object: Object::Device(c), said, fix: None });
    }
    // A connector's mating checks.
    out.extend(crate::connectors::checks(doc, c));
    // A table the user placed over the title block stays there.
    if let Some((said, page, at)) = crate::references::devices::read::title_check(doc, c, m) {
        out.push(Check { kind: Kind::TableOverTitle, page: Some(page), at: Some(at), object: Object::Device(c), said, fix: Some(Fix::MoveTable(c)) });
    }
    out
}

/// The rows for component `c`: a stored function or location naming no entry
/// (devices and boxes); for a device, a value none of its symbols' contexts has, and two heads.
/// O(its representations and their pages' boxes).
pub(super) fn designation_checks(places: &mut Places<'_>, c: DeviceId, out: &mut Vec<Check>) {
    use crate::locations::designations::{self as d, Aspect};
    let doc = places.doc();
    let Some(comp) = doc.devices().get(&c) else { return };
    if !crate::locations::is_device(doc, c) {
        return;
    }
    let who = crate::devices::tags::tag_words(doc, c);
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    for (k, v) in d::device_keys(comp) {
        let Some(a) = Aspect::of_property(&k) else { continue };
        if d::designation_of(doc, a, &v).is_none() {
            out.push(Check {
                kind: Kind::DesignationMissing,
                page,
                at,
                object: Object::Device(c),
                said: Sentence::new("{who}'s {aspect} is no longer in the list")
                    .with("who", Fill::own(who.clone()))
                    .with("aspect", Fill::Word(a.word())),
                fix: Some(Fix::SetDesignation(c, a)),
            });
        }
    }
    let symbols: Vec<(ecad_model::RepresentationId, &ecad_model::Representation)> = doc.representations_of(Subject::Device(c)).collect();
    let reps: Vec<&ecad_model::Representation> = symbols.iter().map(|(_, r)| *r).collect();
    if reps.is_empty() {
        return;
    }
    let mut cache = crate::locations::BoxCache::default();
    for a in Aspect::ALL {
        let own = crate::locations::resolve_in(doc, c, a);
        // A sub-part drawn away from its device (a plug on a panel page) is still where its device is.
        if matches!(own.source, crate::locations::Source::Parent(_)) {
            continue;
        }
        let (Some(key), Some(tag)) = (own.key.clone(), own.value.clone()) else { continue };
        let contexts: Vec<crate::locations::Located> = reps.iter().map(|r| crate::locations::rep_context_in(doc, a, r, &mut cache)).collect();
        if contexts.iter().any(|x| x.key.as_deref() == Some(key.as_str())) {
            continue;
        }
        // Symbols in no location say nothing against the one typed.
        if a == Aspect::Location && contexts.iter().all(|x| x.key.is_none()) {
            continue;
        }
        // **Use +CP1** when every symbol is in one context that has a value.
        let shared = contexts.first().filter(|f| f.value.is_some() && contexts.iter().all(|x| x.key == f.key)).and_then(|f| f.value.clone());
        // The entry by its id: its tag may change.
        let shared_key = contexts.first().and_then(|f| f.key.clone()).unwrap_or_default();
        let base = || {
            Sentence::new("{who} is {tag}, but none of its symbols is in {tag}")
                .with("who", Fill::own(who.clone()))
                .with("tag", Fill::own(tag.clone()))
                .also(Fill::names(d::about_key(a, &key), ""))
        };
        let said = match shared {
            Some(s) => Sentence::new("{who} is {tag}, but none of its symbols is in {tag} (all of them are in {shared})")
                .with("who", Fill::own(who.clone()))
                .with("tag", Fill::own(tag.clone()))
                .with("shared", Fill::own(s))
                .also(Fill::names(d::about_key(a, &key), ""))
                .also(Fill::names(d::about_key(a, &shared_key), "")),
            None => base(),
        };
        out.push(Check {
            kind: if a == Aspect::Location { Kind::LocationUnused } else { Kind::FunctionUnused },
            page,
            at,
            object: Object::Device(c),
            said,
            fix: contexts.first().filter(|f| f.value.is_some() && contexts.iter().all(|x| x.key == f.key)).map(|_| Fix::UseContext(c, a)),
        });
    }
    // A value set by hand, and a box of another value holding one of the
    // device's symbols: the error goes on every placed symbol of the device, with one message.
    for a in Aspect::ALL {
        let Some(own) = d::device_key(comp, a).filter(|_| d::device_fixed(comp, a)) else { continue };
        let boxed = |r: &ecad_model::Representation, cache: &mut crate::locations::BoxCache| {
            let at = crate::locations::anchor(doc, r)?;
            crate::locations::innermost_in(cache.on(doc, r.page), a, at).and_then(|b| b.key(a)).map(str::to_string)
        };
        if !reps.iter().any(|r| boxed(r, &mut cache).is_some_and(|k| k != own)) {
            continue;
        }
        let words = if a == Aspect::Location { Kind::TiedLocations } else { Kind::TiedFunctions };
        for (id, r) in &symbols {
            out.push(Check {
                kind: words,
                page: Some(r.page),
                at: crate::locations::anchor(doc, r),
                object: Object::Device(c),
                said: Sentence::new("{who}: {kind}")
                    .with("who", Fill::own(who.clone()))
                    .with("kind", Fill::Word(words.words()))
                    .also(Fill::names(d::about_key(a, &own), ""))
                    .also(Fill::name(About::Symbol(*id), "")),
                fix: Some(Fix::SetDesignation(c, a)),
            });
        }
    }
    let heads = crate::symbols::reps::heads(doc, c);
    if let [_, second, ..] = heads.as_slice()
        && let Some(r) = doc.representations().get(second)
    {
        let mut xp = crate::references::devices::places::Places::new(doc);
        let wheres: Vec<String> = heads
            .iter()
            .filter_map(|h| doc.representations().get(h).map(|x| xp.text(x.page, crate::references::devices::classify::anchor(doc, x))))
            .collect();
        out.push(Check {
            kind: Kind::TwoHeads,
            page: Some(r.page),
            at: crate::references::devices::classify::anchor(doc, r),
            object: Object::Device(c),
            said: Sentence::new("{who} has two {nouns} ({places})")
                .with("who", Fill::own(who.clone()))
                .with("nouns", Fill::Word(crate::devices::tags::head_nouns(doc, *second)))
                .with("places", Fill::names(heads.iter().map(|h| About::Symbol(*h)), wheres.join(", "))),
            fix: None,
        });
    }
    // Additional main symbols left without their main one: offer to make the first the main one.
    if let Some(first) = crate::symbols::reps::additional(doc, c).first()
        && crate::symbols::reps::main_symbol(doc, c).is_none()
        && let Some(r) = doc.representations().get(first)
    {
        out.push(Check {
            kind: Kind::AdditionalAlone,
            page: Some(r.page),
            at: crate::references::devices::classify::anchor(doc, r),
            object: Object::Device(c),
            said: Sentence::new("{who} has additional main symbols but no main symbol").with("who", Fill::own(who.clone())),
            fix: Some(Fix::MainSymbol(*first)),
        });
    }
}

/// The row of overcurrent protective device `c` when nothing says which of its points are its poles: it protects nothing.
pub(super) fn no_poles(doc: &Document, c: DeviceId) -> Vec<Check> {
    use crate::symbols::poles;
    let points = poles::not_marked(doc, c);
    let Some(first) = points.first() else { return Vec::new() };
    let tag = Fill::own(crate::devices::tags::tag_words(doc, c));
    let by_output = matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(ecad_model::DeviceType::Protection(p)) if p.kind().by_output());
    let offered = poles::offered(doc, c);
    let said = match &offered {
        Some(p) => Sentence::new("{tag} has no poles marked: ECAD can't tell what it protects. Is it fed at {in}, with {out} to the load?")
            .with("in", p.fed_at.join(", "))
            .with("out", p.feeds.join(", ")),
        None if by_output => Sentence::new(
            "{tag} has no output marked: ECAD can't tell what it protects. Label each output with its number, and set its side to Output in Symbol properties, under Connection points",
        ),
        None => Sentence::new(
            "{tag} has no poles marked: ECAD can't tell what it protects. Set the side of its points in Symbol properties, under Connection points",
        ),
    };
    let (page, at) = super::places::connection_point_place(doc, *first);
    vec![Check { kind: Kind::NoPoles, page, at, object: Object::Device(c), said: said.with("tag", tag), fix: offered.map(|_| Fix::MarkPoles(c)) }]
}

/// The row of device `c` when its rating does not suit the supply that feeds it, and the nets read to tell.
pub(super) fn supply_mismatch(doc: &Paths<'_>, c: DeviceId) -> (Vec<Check>, BTreeSet<NetKey>) {
    use crate::devices::supply;
    let (said, nets) = match supply::motor_of(doc, c) {
        Some(m) => {
            let traced = supply::traced(doc, c);
            let fed = traced.fed.filter(|_| !traced.left_out);
            let said = fed.and_then(|fed| supply::motor_mismatch(&crate::devices::tags::tag_words(doc, c), m, &fed, supply::tolerance(doc)));
            (said, traced.nets)
        }
        None => supply::mismatch(doc, c, supply::tolerance(doc)),
    };
    let row = |said| {
        let (page, at) = crate::symbols::reps::goto_place(doc, c).map_or((None, None), |(p, a)| (Some(p), a));
        Check { kind: Kind::SupplyMismatch, page, at, object: Object::Device(c), said, fix: None }
    };
    (said.map(row).into_iter().collect(), nets)
}

/// The row of a device whose main part says it is of another kind than its symbol says. None once the device says one itself.
fn kinds_differ(places: &mut Places<'_>, c: DeviceId) -> Option<Check> {
    let doc = places.doc();
    let device = doc.devices().get(&c)?;
    let part = device.main.as_ref()?.behaviour.as_ref()?.main.kind?;
    if device.behaviour.as_ref().is_some_and(|said| said.main.kind.is_some()) {
        return None;
    }
    let kind = |(_, r)| crate::devices::tags::rep_definition(doc, r)?.0.behaviour.main.kind;
    let symbol = doc.representations_of(Subject::Device(c)).filter_map(kind).next().filter(|symbol| *symbol != part)?;
    let said = Sentence::new("{who}: its part says {part}, its symbol {symbol}; the part's holds")
        .with("who", Fill::own(crate::devices::tags::tag_words(doc, c)))
        .with("part", Fill::Word(part.name()))
        .with("symbol", Fill::Word(symbol.name()));
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    Some(Check { kind: Kind::KindsDiffer, page, at, object: Object::Device(c), said, fix: None })
}

/// A row for each value typed on device `c` that is not what its part says, where the project keeps what a library says of it.
fn part_differs(places: &mut Places<'_>, c: DeviceId, out: &mut Vec<Check>) {
    let doc = places.doc();
    let differs = crate::libraries::parts::differs(doc, c);
    if differs.is_empty() {
        return;
    }
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    let number = doc.devices().get(&c).and_then(ecad_model::Device::manufacturer_part_no).unwrap_or_default();
    out.extend(differs.into_iter().map(|d| {
        let said = Sentence::new("{tag}: {field} is {typed}, and its part {part} says {says}")
            .with("tag", Fill::own(crate::devices::tags::tag_words(doc, c)))
            .with("field", Fill::Word(d.label))
            .with("typed", Fill::own(d.typed))
            .with("part", Fill::own(number.to_string()))
            .with("says", Fill::own(d.part));
        Check { kind: Kind::PartDiffers, page, at, object: Object::Device(c), said, fix: None }
    }));
}

/// The rows of device `c` whose delayed contacts are drawn for another timer than it has; and one when its list has a delayed contact that is not
/// drawn, and what it is drawn with says that it is no timer.
fn delays_differ(places: &mut Places<'_>, c: DeviceId, out: &mut Vec<Check>) {
    use crate::devices::timers::{self, Timer, words};
    let doc = places.doc();
    let tag = || Fill::own(crate::devices::tags::tag_words(doc, c));
    let timer = || timers::of(doc, c);
    for (rep, drawn_for) in timers::misdrawn(doc, c) {
        let Some(r) = doc.representations().get(&rep) else { continue };
        let labels: Vec<String> = crate::references::devices::classify::connection_point_points(doc, c, r)
            .into_iter()
            .map(|(t, _)| crate::devices::merge::label_of(doc, t))
            .collect();
        let said = match timer() {
            Timer::Does(does) => {
                Sentence::new("{tag}: contact {contact} is drawn {drawn}, and its timer is {timer}").with("timer", Fill::Word(words(does)))
            }
            Timer::Unset => Sentence::new("{tag}: contact {contact} is drawn {drawn}, and nothing says what its timer does"),
            Timer::NotSaid | Timer::Other(_) => Sentence::new("{tag}: contact {contact} is drawn {drawn}, and the device is no timer"),
        };
        let said = said.with("tag", tag()).with("contact", labels.join("/")).with("drawn", Fill::Word(words(drawn_for)));
        let at = crate::references::devices::classify::anchor(doc, r);
        out.push(Check { kind: Kind::DelayDiffers, page: Some(r.page), at, object: Object::Device(c), said, fix: None });
    }
    let Some(listed) = listed_with_no_delay(doc, c) else { return };
    let said = if let Timer::Does(does) = timer() {
        Sentence::new("{tag}: its list has the delayed contact {contact}, and its timer is {timer}").with("timer", Fill::Word(words(does)))
    } else {
        Sentence::new("{tag}: its list has the delayed contact {contact}, and the device is no timer")
    };
    let said = said.with("tag", tag()).with("contact", listed);
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    out.push(Check { kind: Kind::DelayDiffers, page, at, object: Object::Device(c), said, fix: None });
}

/// The first delayed contact in the list of device `c` that is not drawn, when its main symbol is and nothing says that it has a delay.
fn listed_with_no_delay(doc: &Document, c: DeviceId) -> Option<String> {
    use crate::references::devices::{classify, parse, table};
    let (_, offer) = parse::offer_of(doc, c)?;
    if !offer.iter().any(|o| o.delayed) || crate::devices::timers::of(doc, c).may_delay() {
        return None;
    }
    let device = classify::device(doc, c);
    device.head?;
    let rows = table::rows(&mut crate::references::devices::places::Places::new(doc), &device, Some(&offer));
    rows.iter().find(|r| r.delayed && r.state == table::State::Spare).map(table::Row::label_pair)
}
