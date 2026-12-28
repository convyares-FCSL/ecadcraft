//! The words a wire or net is shown in.

use super::*;

/// Most connection points a net line names before `+n`.
pub(crate) const MAX_POINTS_SHOWN: usize = 6;

/// A wire after the word "wire", as people read it: its net's number (`24V-05`), else its own number, else where it runs
/// ([`wire_ends`]).
pub(crate) fn wire_words(doc: &Document, w: WireId) -> String {
    ecad_model::connectivity::wiring::wire_number(doc, w).unwrap_or_else(|| crate::cables::slash::bare_wire_name(doc, w))
}

/// Where wire `w` runs, which names one with no number: `-K1:A1 to -X1:3`.
pub(crate) fn wire_ends(doc: &Document, w: WireId) -> String {
    doc.wires().get(&w).map(|x| x.ends.map(|p| point_words(doc, p)).join(" to ")).unwrap_or_default()
}

/// Wire `w` from its end at `t`, where that end is said already: `wire 24V-05`, else `wire to -X1:3`.
pub(crate) fn wire_from(doc: &Document, w: WireId, t: ConnectionPointId) -> String {
    let Some(x) = doc.wires().get(&w) else { return String::new() };
    let far = if x.ends[0] == t { x.ends[1] } else { x.ends[0] };
    x.number_text().map_or_else(|| format!("wire to {}", point_words(doc, far)), |n| format!("wire {n}"))
}

/// The number a person knows wire `w` by: its net's, else its own (a cable's core, when cores are not numbered); `None`
/// when it has neither.
pub(crate) fn number_known(doc: &Document, w: WireId) -> Option<String> {
    ecad_model::connectivity::wiring::wire_number(doc, w).or_else(|| doc.wires().get(&w)?.number_text().map(str::to_string))
}

/// The wire `text` names: an ID, or the number the app prints for it, through the index of numbers.
///
/// # Errors
/// No wire of that number, or a number more than one wire has, with where each runs.
pub fn wire_named(doc: &Document, text: &str) -> Result<WireId, CmdError> {
    let t = text.trim();
    if let Some(w) = WireId::parse(t).filter(|w| doc.wires().contains_key(w)) {
        return Ok(w);
    }
    let conn = doc.connectivity();
    let numbered = |n: &str| -> BTreeSet<WireId> {
        let nets = || conn.nets_numbered(n).filter_map(|(k, _)| conn.net(k));
        // The number a net's group shows is every wire's in it; a cable's core with none shows its own.
        let shown: BTreeSet<WireId> = nets()
            .flat_map(|net| ecad_model::connectivity::wiring::units(doc, net))
            .filter(|u| ecad_model::connectivity::wiring::net_number(doc, u).as_deref() == Some(n))
            .flat_map(|u| u.wires.iter().copied().collect::<Vec<_>>())
            .collect();
        if !shown.is_empty() {
            return shown;
        }
        let own = |w: &WireId| doc.wires().get(w).and_then(|w| w.number_text()) == Some(n);
        nets().flat_map(|net| net.wires.iter().copied()).filter(own).collect()
    };
    let mut found = numbered(t);
    if found.is_empty() {
        found = numbered(&t.to_uppercase());
    }
    let shown = crate::cables::clip(t);
    if found.len() > 1 {
        return Err(crate::commands::names::choose(
            &format!("{} wires are numbered {shown}", found.len()),
            found.iter().map(|w| (wire_ends(doc, *w), w.hex())),
        ));
    }
    found.pop_first().ok_or_else(|| CmdError::not_found("wire", format!("No wire is numbered {shown}.")))
}

/// The number of the net of wire `w`, `?` with none.
pub fn number_or_none(doc: &Document, w: WireId) -> String {
    ecad_model::connectivity::wiring::wire_number(doc, w).unwrap_or_else(|| "?".into())
}

/// A wire named in a sentence a person reads: `wire 24V-05`, else `a wire with no number`; never its id.
pub fn wire_called(doc: &Document, w: WireId) -> String {
    number_known(doc, w).map_or_else(|| "a wire with no number".to_string(), |n| format!("wire {n}"))
}

/// The words for the wire route `r` stands for, `?` for none.
pub fn route_wire_words(doc: &Document, r: RouteId) -> String {
    super::routes::wire_of_route(doc, r).map_or_else(|| "?".to_string(), |w| wire_words(doc, w))
}

/// A connection point in words: `-K01:A1`; a continuation `→24V`.
pub(crate) fn point_words(doc: &Document, t: ConnectionPointId) -> String {
    let Some(term) = doc.connection_points().get(&t) else { return "?".into() };
    if let Some(a) = term.owner.aid() {
        return format!("\u{2192}{}", crate::continuations::display_name(doc, a));
    }
    let Some(c) = term.device() else { return "?".into() };
    let label = term.label.as_ref().map(ToString::to_string).or_else(|| term.key.as_ref().map(ToString::to_string)).unwrap_or_else(|| "?".into());
    format!("{}:{label}", crate::devices::tags::tag_words(doc, c))
}

/// The device connection points of a net (not continuations), in words, sorted.
pub fn net_points(doc: &Document, net: &ecad_model::NetData) -> Vec<String> {
    let mut v: Vec<String> = net
        .connection_points
        .iter()
        .filter(|t| doc.connection_points().get(t).is_none_or(|x| x.owner.aid().is_none()))
        .map(|t| point_words(doc, *t))
        .collect();
    v.sort();
    // A terminal's sides name one point once.
    v.dedup();
    v
}

/// The wires that end at `t`, in net order, each by its number and where it goes: `24V → -K01:A1, 24V → -X1:3`.
pub(crate) fn wires_at(doc: &Document, t: ConnectionPointId) -> String {
    let mut wires: Vec<_> = doc.ends_at(t).into_iter().filter_map(|(w, _)| Some((doc.wires().get(&w)?, w))).collect();
    wires.sort_by_key(|(x, w)| (x.net_order, *w));
    let n = wires.len();
    // Only the wires that are shown are put into words: a wire's number is looked for in its whole net.
    let words: Vec<String> = wires
        .into_iter()
        .take(MAX_POINTS_SHOWN)
        .map(|(x, w)| {
            let far = point_words(doc, if x.ends[0] == t { x.ends[1] } else { x.ends[0] });
            number_known(doc, w).map_or_else(|| format!("\u{2192} {far}"), |n| format!("{n} \u{2192} {far}"))
        })
        .collect();
    first_of(&words, n)
}

/// `a, b, c +n` of at most `max` words.
pub(crate) fn first_words(words: &[String], max: usize) -> String {
    first_of(words.get(..max).unwrap_or(words), words.len())
}

/// `a, b, c +n`: the `shown` words of `all`.
fn first_of(shown: &[String], all: usize) -> String {
    let mut s = shown.join(", ");
    if all > shown.len() {
        s.push_str(&format!(" +{}", all - shown.len()));
    }
    s
}

/// The net line of a wire's hover lens: `Net 24V-04 · 3 wires · -S02:14, …`.
pub(crate) fn net_line(doc: &Document, net: &ecad_model::NetData) -> String {
    // A net waiting for its number reads `?` while drawing numbers wires; with automatic numbers off it is simply
    // unnumbered until a numbering run.
    let number = match ecad_model::connectivity::wiring::net_number(doc, net) {
        Some(n) => n,
        None if ecad_model::connectivity::wiring::Numbering::of(doc).auto => "?".into(),
        None => "(unnumbered)".into(),
    };
    let n = net.wires.len();
    let wires = if n == 1 { "1 wire".to_string() } else { format!("{n} wires") };
    let points = net_points(doc, net);
    if points.is_empty() {
        format!("Net {number} \u{b7} {wires}")
    } else {
        format!("Net {number} \u{b7} {wires} \u{b7} {}", first_words(&points, MAX_POINTS_SHOWN))
    }
}

/// The lines added to a wire's hover lens: number (fixed or not), potential, label
/// values (stored, or the potential's default), and the net.
pub fn hover_lines(doc: &Document, w: WireId) -> Vec<crate::hover::HoverLine> {
    let mut lines = Vec::new();
    let conn = doc.connectivity();
    let Some(net) = conn.net_of_conductor(w).and_then(|id| conn.net(id)) else { return Vec::new() };
    if !doc.wires().contains_key(&w) {
        return Vec::new();
    }
    let fixed = if ecad_model::connectivity::wiring::net_fixed(net) { " (fixed)" } else { "" };
    match ecad_model::connectivity::wiring::net_number(doc, net) {
        Some(number) => lines.push(format!("Wire number {number}{fixed}")),
        None if ecad_model::connectivity::wiring::Numbering::of(doc).auto => lines.push("Wire number ? (no number yet)".into()),
        // Automatic numbers off: unnumbered until a numbering run or a typed number, not waiting for one.
        None => lines.push("Unnumbered".into()),
    }
    let pot = ecad_model::connectivity::wiring::net_potential(doc, net);
    if let Some(p) = &pot.name {
        let from = if pot.from_continuation { " (reference)" } else { "" };
        lines.push(format!("Potential {p}{from}"));
    }
    // The wire's own values, else its wire type's (named).
    let draw = crate::styles::wire::wire_draw(doc, w);
    let w = &doc.settings().wiring;
    let type_name = draw.wire_type.as_ref().map(|id| ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, id));
    let shown = |key: &str, v: &Option<(String, ecad_model::registry::Source)>| {
        let text = |v: &str| if key == ecad_model::connectivity::wiring::COLOUR { w.colour(v) } else { v.to_string() };
        match (v, &type_name) {
            (Some((v, ecad_model::registry::Source::Object)), _) => Some(text(v)),
            (Some((v, _)), Some(n)) => Some(format!("{} ({n})", text(v))),
            (Some((v, _)), None) => Some(text(v)),
            (None, _) => None,
        }
    };
    let mut values = Vec::new();
    if let Some(v) = shown(ecad_model::connectivity::wiring::CROSS_SECTION, &draw.cross_section) {
        values.push(format!("{} {v}", ecad_model::objects::fields::FieldId::WireSize.label()));
    }
    if let Some(v) = shown(ecad_model::connectivity::wiring::COLOUR, &draw.colour_text()) {
        values.push(format!("Colour {v}"));
    }
    if !values.is_empty() {
        lines.push(values.join(" \u{b7} "));
    }
    lines.push(net_line(doc, net));
    lines.into_iter().map(crate::hover::HoverLine::from).collect()
}
