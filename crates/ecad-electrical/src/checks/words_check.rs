//! The words check run once when a project is opened.
//!
//! A typed field with an unknown word already fails its record's decode. This check finds the
//! words inside values that stay text: a stored value of a defaults choice that is not one of its
//! words, a defaults switch ([`Kind::Flag`]) or a yes/no key ([`keys::ValueSpec::Flag`]) holding anything but `yes` or `no`, a
//! `tag_prefixes` key that is not a built-in symbol, and a property that became a struct field
//! ([`ecad_model::naming::keys::RESERVED`]), and a device's or cable's key that nothing reads. Typed input may say `true`, `1` or `on`; a file holds only the
//! words the program writes. Anything found opens the project read-only, naming the
//! word, the setting and where it is; the file is never changed.
//!
//! It reads the whole document, so it runs on open (and on reload) only, never per commit. It
//! changes nothing and excludes values that are not words: an out-of-range length or a malformed
//! style ID reads as absent, and is a row of the Checks list ([`super::stored`]).

use ecad_model::document::strict::{UnknownWord, WordPlace};
use ecad_model::{Document, Properties, RepresentationId};
use {ecad_model::naming::keys, ecad_model::naming::words};

use ecad_model::registry::data::Registry;
use ecad_model::registry::{Entry, Kind, Level, ProjectSource};

/// Every unknown word in `doc`, in a stable order (by place, then setting).
///
/// # Example
/// ```
/// use ecad_model::Document;
/// use ecad_model::registry::data::Registry;
/// static REGISTRY: Registry = Registry::new(&[&ecad_electrical::defaults::data::DATA]);
/// let mut doc = Document::default();
/// assert!(ecad_electrical::checks::words_check::check(&doc, &REGISTRY).is_empty());
/// doc.edit_parts(|parts| parts.display.insert("wire.join".into(), "maybe".into()));
/// let found = ecad_electrical::checks::words_check::check(&doc, &REGISTRY);
/// assert_eq!(found.len(), 1);
/// assert!(found[0].to_string().contains("`maybe`"));
/// ```
pub fn check(doc: &Document, registry: &Registry) -> Vec<UnknownWord> {
    let mut out = Vec::new();
    bag(registry, doc.display(), WordPlace::Project, Level::Project, &mut out);
    if let Some(std) = &doc.standard() {
        bag(registry, &std.values, WordPlace::Standard, Level::Standard, &mut out);
    }
    for (id, p) in doc.pages() {
        bag(registry, &p.display, WordPlace::Page(*id), Level::Page, &mut out);
    }
    for (id, c) in doc.devices() {
        bag(registry, &c.properties, WordPlace::Device(*id), Level::Object, &mut out);
        unknown(registry, &c.properties, WordPlace::Device(*id), &mut out);
    }
    for (id, c) in doc.wires() {
        bag(registry, &c.display, WordPlace::Wire(*id), Level::Object, &mut out);
    }
    for (id, c) in doc.cables() {
        reserved(&c.properties, WordPlace::Cable(*id), &mut out);
        unknown(registry, &c.properties, WordPlace::Cable(*id), &mut out);
    }
    // A prefix's symbol is a starter of the catalogue or a project symbol the project holds, by
    // identity (the row's form is read strictly with the file).
    for id in doc.settings().tag_prefixes.keys() {
        let known = crate::symbols::catalogue::by_symbol(*id).is_some() || crate::symbols::project::holds_project_symbol(doc, *id);
        if !known {
            out.push(UnknownWord::Value { place: WordPlace::Settings, setting: "tag_prefixes".into(), word: id.to_string(), allowed: Vec::new() });
        }
    }
    out.sort();
    out
}

/// The unknown words of one property bag held at `level`.
fn bag(registry: &Registry, props: &Properties, place: WordPlace, level: Level, out: &mut Vec<UnknownWord>) {
    reserved(props, place, out);
    flags(props, place, out);
    for (key, value) in props {
        let Some((entry, level)) = entry_of(registry, key, level) else { continue };
        let words = match entry.kind {
            Kind::Choice(words) => words,
            // Stored strictly as `yes` or `no`.
            Kind::Flag => words::FLAG_WORDS,
            Kind::Length { .. } | Kind::Number { .. } | Kind::Text { .. } | Kind::Parsed { .. } | Kind::Style(_) => continue,
        };
        // A project value an entry keeps in the settings is typed there, not stored as a word.
        let in_settings = level == Level::Project && matches!(entry.project, ProjectSource::Settings(_));
        let stored_here = entry.allows(level) && !in_settings;
        if stored_here && entry.parse(value).is_none() {
            out.push(UnknownWord::Value { place, setting: key.clone(), word: value.clone(), allowed: words.to_vec() });
        }
    }
}

/// The yes/no keys of [`keys::KEYS`] holding anything but the written words `yes` and `no`.
fn flags(props: &Properties, place: WordPlace, out: &mut Vec<UnknownWord>) {
    let written = [words::flag_word(true), words::flag_word(false)];
    for (key, value) in props {
        let flag = keys::spec(key).is_some_and(|s| matches!(s.value, keys::ValueSpec::Flag));
        if flag && !written.contains(&value.as_str()) {
            out.push(UnknownWord::Value { place, setting: key.clone(), word: value.clone(), allowed: written.to_vec() });
        }
    }
}

/// A property that became a struct field.
fn reserved(props: &Properties, place: WordPlace, out: &mut Vec<UnknownWord>) {
    out.extend(props.keys().filter(|k| is_field(place, k)).map(|k| UnknownWord::ReservedKey { place, key: k.clone() }));
}

/// Whether `key` became a struct field of what is at `place`.
fn is_field(place: WordPlace, key: &str) -> bool {
    let holder = match place {
        WordPlace::Project => Some(keys::Holder::Project),
        WordPlace::Page(_) => Some(keys::Holder::Page),
        WordPlace::Device(_) => Some(keys::Holder::Device),
        WordPlace::Wire(_) => Some(keys::Holder::Wire),
        WordPlace::Cable(_) => Some(keys::Holder::Cable),
        WordPlace::Settings | WordPlace::Standard | WordPlace::File => None,
    };
    holder.map_or_else(|| keys::is_reserved(key), |h| keys::is_reserved_on(h, key))
}

/// A device's or cable's key that is neither how a text of it is shown nor its own value of the defaults registry: no
/// rule reads it.
fn unknown(registry: &Registry, props: &Properties, place: WordPlace, out: &mut Vec<UnknownWord>) {
    let known = |k: &str| ecad_model::look::is_reserved_key(k) || entry_of(registry, k, Level::Object).is_some_and(|(e, _)| e.allows(Level::Object));
    let left = props.keys().filter(|k| !known(k) && !is_field(place, k));
    out.extend(left.map(|k| UnknownWord::UnknownKey { place, key: k.clone() }));
}

/// The registry entry stored under `key` at `level`: the entry itself, or on an object a
/// symbol's own value of it (`text.<rep>.tag.show`, [`ecad_model::registry::symbol_key`]).
pub(super) fn entry_of(registry: &Registry, key: &str, level: Level) -> Option<(&'static Entry, Level)> {
    if let Some(e) = registry.find(key) {
        return Some((e, level));
    }
    if level != Level::Object {
        return None;
    }
    let mut parts = key.splitn(3, '.');
    let (area, rep, rest) = (parts.next()?, parts.next()?, parts.next());
    RepresentationId::parse(rep).filter(|_| rep.len() == 32)?;
    let generic = match rest {
        Some(rest) => format!("{area}.{rest}"),
        None => area.to_string(),
    };
    registry.find(&generic).map(|e| (e, Level::Object))
}
