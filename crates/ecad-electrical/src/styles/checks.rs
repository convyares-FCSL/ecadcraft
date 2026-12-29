//! The style rows of the Checks list.
//!
//! - `style-unknown` (Note): an object's (or the project's, or the standard's) style choice names
//!   no style of its catalogue; the object is drawn with the next level's style. A cable's
//!   `cable_type` naming no cable type is one too, and so is an accessory's listed part type.
//! - `style-limits` (Note): style records past the bounds, which are ignored.
//! - `defaults-damaged` (Warning): a built-in default failed to load.
//!
//! # Update map
//! The rows are worked out on open, reload or first show, and again only after an effect
//! [`touches`] names: a style record or the standard, a style choice on any object (a wire's or a
//! cable's type included, a location box's own style), or what the page type and folder
//! rows read (`crate::pages::page_types::touches_checks`: a page added, removed, renumbered, moved to
//! another folder or given another type, a folder, the page number step). Every other effect leaves them. Working them out reads the
//! style-choice index (explicit choices only), the location boxes' own styles, the project's
//! properties and the style records.

use ecad_model::document::effect::Effect;
use ecad_model::objects::styles::{MAX_NAME_CHARS, MAX_STYLES_PER_CATALOGUE, StyleLayer, StyleRef, is_choice_key, is_name};
use ecad_model::registry::data::Registry;
use ecad_model::registry::styles::Catalogue;
use ecad_model::{Document, ObjectRef, Properties};

use crate::checks::{About, Check, Fill, Fix, Kind, Object, Sentence};

/// Whether `effect` can change the style rows: its own rows ([`touches_own`]) or the page type and
/// folder rows they include ([`crate::pages::page_types::touches_checks`]).
pub(crate) fn touches(effect: &Effect<'_>) -> bool {
    touches_own(effect) || crate::pages::page_types::touches_checks(effect)
}

/// Whether `effect` can change the style rows other than the page type and folder rows.
fn touches_own(effect: &Effect<'_>) -> bool {
    match effect {
        Effect::Style { .. } | Effect::Standard { .. } => true,
        Effect::FieldRule { .. } | Effect::CheckChoice | Effect::BomOrder | Effect::OutputSet | Effect::Report => false,
        // A potential's name is shown in the wire-type-potential-twice row.
        Effect::Settings { before, after } => before.wiring.potentials != after.wiring.potentials,
        // The BOM's setup says which wire types it buys.
        Effect::Prop { key, .. } => is_choice_key(key.raw) || key.raw == crate::defaults::bom::WIRES.key,
        // A deleted object takes its choices with it.
        Effect::Device { before: Some(component), after: None, .. } => {
            component.properties.keys().any(|k| is_choice_key(k)) || component.accessories.iter().any(|a| a.listed_type().is_some())
        }
        Effect::Wire { before: Some(wire), after: None, .. } => wire.wire_type.is_some() || wire.display.keys().any(|k| is_choice_key(k)),
        Effect::Wire { before: Some(before), after: Some(after), .. } => before.wire_type != after.wire_type || before.display != after.display,
        // A removed page takes its choices with it; a page's type is a choice.
        Effect::Page { before: Some(page), after: None, .. } => page.page_type.is_some() || page.display.keys().any(|k| is_choice_key(k)),
        Effect::Page { before: Some(before), after: Some(after), .. } => before.page_type != after.page_type,
        // A cable's type (a dangling one is a row).
        Effect::Cable { before: Some(before), after: Some(after), .. } => before.cable_type != after.cable_type,
        Effect::Cable { before, after, .. } => before.or(*after).is_some_and(|c| c.cable_type.is_some()),
        // An accessory's listed part type.
        Effect::Device { before, after, .. } => {
            let listed = |d: Option<&ecad_model::Device>| -> Vec<StyleRef> {
                d.map_or_else(Vec::new, |d| d.accessories.iter().filter_map(|a| a.listed_type().cloned()).collect())
            };
            listed(*before) != listed(*after)
        }
        // A location box's own style.
        Effect::Aid { before, after, .. } => {
            before.and_then(|a| a.as_box()).and_then(|b| b.style.as_ref()) != after.and_then(|a| a.as_box()).and_then(|b| b.style.as_ref())
        }
        Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Definition { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The catalogue a choice key names a style of, for the keys this check covers: a cable's type and glands,
/// and the text, location and frame choices (a wire's `wire.type` has its own check,
/// a page's type its own rows).
fn catalogue_of(registry: &Registry, key: &str) -> Option<&'static Catalogue> {
    if key == crate::styles::cable::CABLE_TYPE {
        return Some(&crate::styles::cable::CATALOGUE);
    }
    if key == crate::styles::gland::PICKED {
        return Some(&crate::styles::gland::CATALOGUE);
    }
    if key == ecad_model::objects::parts::PART_TYPE_KEY {
        return Some(&crate::styles::parttype::CATALOGUE);
    }
    match registry.find(key)?.kind {
        ecad_model::registry::Kind::Style(c)
            if matches!(c.catalogue, ecad_model::StyleCatalogue::Text | ecad_model::StyleCatalogue::Location | ecad_model::StyleCatalogue::Frame) =>
        {
            Some(c)
        }
        _ => None,
    }
}

/// Whether a stored choice is dangling.
fn dangling(doc: &Document, cat: &Catalogue, value: &str) -> bool {
    StyleRef::parse(value).is_none_or(|id| !ecad_model::registry::styles::exists(doc, cat, &id))
}

/// `Not found: drawn as Tag` words for a dangling choice of `key` of `cat`.
fn words(doc: &Document, registry: &Registry, cat: &Catalogue, key: &str, value: &str, whose: Fill) -> Sentence {
    let next = registry.find(key).map(|e| {
        let id = ecad_model::registry::styles::chosen(doc, e, ecad_model::registry::Scope::project());
        ecad_model::registry::styles::name(doc, cat, &id)
    });
    match next {
        Some(n) => Sentence::new("{whose}: {kind} {value} not found; drawn as {used}").with("used", n),
        None => Sentence::new("{whose}: {kind} {value} not found"),
    }
    .with("whose", whose)
    .with("kind", Fill::Word(cat.one))
    .with("value", format!("{value:?}"))
    .also(key.to_string())
}

/// The style rows as a [`crate::checks::CheckSource`]: kept on pages with checks off.
pub(crate) struct StyleRows;

impl crate::checks::CheckSource for StyleRows {
    fn key(&self) -> crate::checks::Key {
        crate::checks::Key::Styles
    }
    fn touched(&self, scope: &crate::checks::Scope) -> bool {
        scope.styles
    }
    fn kept_on_pages_off(&self) -> bool {
        true
    }
    fn checks(&self, doc: &Document, registry: &ecad_model::registry::data::Registry, _look: &dyn ecad_model::look::Look) -> Vec<Check> {
        rows(doc, registry)
    }
}

/// Every style row of `doc`.
pub(crate) fn rows(doc: &Document, registry: &Registry) -> Vec<Check> {
    let mut out = Vec::new();
    // One drawing order for the rows' go-to places: the book is built at most once.
    let mut places = ecad_model::naming::numbering::Places::new(doc);
    // A built-in default that failed to load. Never in a tested build.
    if let Some(first) = registry.problems().next() {
        out.push(Check {
            kind: Kind::DefaultsDamaged,
            page: None,
            at: None,
            object: Object::None,
            said: Sentence::new("Built-in defaults damaged ({first}): safe values used").with("first", first.to_string()),
            fix: None,
        });
    }
    // Two wire types default for one potential.
    for (pot, ids) in &crate::styles::wire::WireDraws::new(doc).twice {
        let names: Vec<String> = ids.iter().map(|id| ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, id)).collect();
        let shown = doc.settings().wiring.potential(pot).map_or_else(|| pot.clone(), |p| p.name.to_string());
        out.push(Check {
            kind: Kind::WireTypePotentialTwice,
            page: None,
            at: None,
            object: Object::None,
            said: Sentence::new("Two wire types are the default for {potential} ({names}); the first is used")
                .with("potential", Fill::names(doc.settings().wiring.potential(pot).map(|p| About::Potential(p.id)), shown))
                .with("names", Fill::own(names.join(", ")))
                .also(ids.iter().map(StyleRef::text).collect::<Vec<_>>().join(", ")),
            fix: Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Wire)),
        });
    }
    // A wire type on the BOM (a part number, and listed) with no allowance.
    let setup = crate::reports::bom::Setup::of(doc);
    for row in ecad_model::registry::styles::rows(doc, &crate::styles::wire::CATALOGUE) {
        let f = |k: &str| ecad_model::registry::styles::field_of(doc, &crate::styles::wire::CATALOGUE, &row.id, k, None);
        let listed = crate::reports::supply::WirePart::of(doc, &row.id).is_some_and(|p| p.listed(setup));
        if listed && f("allowance").is_some_and(|r| r.number() <= 0.0) {
            out.push(Check {
                kind: Kind::WireAllowance,
                page: None,
                at: None,
                object: Object::None,
                said: Sentence::new("Wire length not set for {wire_type} (set an allowance in Standards)")
                    .with("wire_type", Fill::own(row.name.to_string()))
                    .also(row.id.text()),
                fix: Some(Fix::OpenStandards(ecad_model::StyleCatalogue::Wire)),
            });
        }
    }
    // Dangling choices held by objects (through the index).
    for (value, key, o) in doc.style_choices() {
        if key == ecad_model::connectivity::wiring::WIRE_TYPE {
            if let ObjectRef::Wire(c) = o
                && dangling(doc, &crate::styles::wire::CATALOGUE, value)
            {
                let page = ecad_model::naming::numbering::rep_anchor_in(&mut places, ecad_model::Subject::Wire(c)).map(|(p, _)| p);
                out.push(Check { kind: Kind::WireTypeUnknown, page, at: None, object: Object::Wire(c), said: Sentence::none(), fix: None });
            }
            continue;
        }
        // A page's own type has its own row (`crate::pages::page_types::check_rows`).
        if key == ecad_model::document::sheet::PAGE_TYPE_KEY {
            continue;
        }
        let Some(cat) = catalogue_of(registry, key) else { continue };
        if !dangling(doc, cat, value) {
            continue;
        }
        let (object, page, whose) = match o {
            ObjectRef::Device(c) => {
                let page = crate::symbols::reps::goto_place_in(&mut places, c).map(|(p, _)| p);
                (Object::Device(c), page, Fill::own(crate::devices::tags::tag_words(doc, c)))
            }
            ObjectRef::Wire(c) => {
                let page = ecad_model::naming::numbering::rep_anchor_in(&mut places, ecad_model::Subject::Wire(c)).map(|(p, _)| p);
                (Object::Wire(c), page, Fill::own(Fill::Word("Wire")))
            }
            ObjectRef::Page(p) => (
                Object::None,
                Some(p),
                Fill::from(Sentence::new("Page {page}").with("page", Fill::own(ecad_model::document::book::page_number(doc, p)))),
            ),
            ObjectRef::Cable(k) => {
                let page = ecad_model::naming::numbering::rep_anchor_in(&mut places, ecad_model::Subject::Cable(k)).map(|(p, _)| p);
                (Object::Cable(k), page, Fill::own(crate::cables::cable_title(doc, k)))
            }
            _ => continue,
        };
        out.push(Check { kind: Kind::StyleUnknown, page, at: None, object, said: words(doc, registry, cat, key, value, whose), fix: None });
    }
    // A location box's own style naming no location style (boxes are few: one pass).
    let location = registry.catalogue(ecad_model::StyleCatalogue::Location);
    for (a, x) in doc.aids() {
        let Some(value) = x.as_box().and_then(|b| b.style.as_ref()).map(StyleRef::text) else { continue };
        let Some(location) = location.filter(|c| dangling(doc, c, &value)) else { continue };
        let page = doc.representations_of(ecad_model::Subject::Aid(*a)).next().map(|(_, r)| r.page);
        let said = words(doc, registry, location, "location.style", &value, Fill::own(Fill::Word("A location box")));
        out.push(Check { kind: Kind::StyleUnknown, page, at: None, object: Object::Aid(*a), said, fix: None });
    }
    // Dangling choices of the project and the standard.
    let level = |props: &Properties, whose: &'static str, out: &mut Vec<Check>| {
        for (key, value) in props.iter().filter(|(k, _)| is_choice_key(k)) {
            let Some(cat) = catalogue_of(registry, key) else { continue };
            if dangling(doc, cat, value) {
                out.push(Check {
                    kind: Kind::StyleUnknown,
                    page: None,
                    at: None,
                    object: Object::None,
                    said: words(doc, registry, cat, key, value, Fill::Word(whose)),
                    fix: Some(Fix::OpenStandards(cat.catalogue)),
                });
            }
        }
    };
    level(doc.display(), "Project", &mut out);
    if let Some(s) = &doc.standard() {
        level(&s.values, "Standard", &mut out);
    }
    // Bounds.
    let mut past = 0usize;
    let mut cats: Vec<ecad_model::StyleCatalogue> = Vec::new();
    for layer in [StyleLayer::Standard, StyleLayer::Project] {
        let Some(layer_cats) = ecad_model::objects::styles::layer_of(doc, layer) else { continue };
        for (cat, styles) in layer_cats {
            let mut bad = styles.len().saturating_sub(MAX_STYLES_PER_CATALOGUE);
            for r in styles.values().take(MAX_STYLES_PER_CATALOGUE) {
                let named_badly = r.name.as_ref().is_some_and(|n| !is_name(n.as_str()));
                // A record's fields are typed and bounded by their types.
                bad += usize::from(named_badly);
            }
            if bad > 0 {
                past += bad;
                if !cats.contains(cat) {
                    cats.push(*cat);
                }
            }
        }
    }
    // Page types and folder start numbers.
    out.extend(crate::pages::page_types::check_rows(doc));
    if past > 0 {
        let first = cats.first().copied().unwrap_or(ecad_model::StyleCatalogue::Text);
        out.push(Check {
            kind: Kind::StyleLimits,
            page: None,
            at: None,
            object: Object::None,
            said: if past == 1 {
                Sentence::new("1 style record past the limits ignored ({catalogues}): at most {styles} styles per catalogue, names of 1 to {chars} characters")
            } else {
                Sentence::new("{n} style records past the limits ignored ({catalogues}): at most {styles} styles per catalogue, names of 1 to {chars} characters").with("n", past)
            }
            .with("catalogues", cats.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "))
            .with("styles", MAX_STYLES_PER_CATALOGUE)
            .with("chars", MAX_NAME_CHARS),
            fix: Some(Fix::OpenStandards(first)),
        });
    }
    out
}
