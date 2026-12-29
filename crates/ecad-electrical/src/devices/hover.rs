//! Hover lines.

use super::*;
use crate::hover::HoverLine;
use ecad_model::objects::fields::FieldId;

/// A symbol's short name in the lens: `coil`, `NO contact`…
fn short_name(s: &Starter) -> &'static str {
    match s.key {
        K::Coil => "coil",
        _ => s.name,
    }
}

/// `NO contact 13/14` for a representation.
fn rep_words(doc: &Document, c: DeviceId, r: &Representation) -> String {
    let labels: Vec<String> = shown_connection_points(doc, c, r).iter().map(|(t, _)| label_of(doc, *t)).collect();
    let name = rep_starter(doc, r).map_or("symbol", short_name);
    if labels.is_empty() { name.to_string() } else { format!("{name} {}", labels.join("/")) }
}

/// Most other symbols the lens's `Also` line lists before `+N more`.
pub(crate) const MAX_ALSO: usize = 4;

/// The lens of device `c` hovered through its representation `here`.
///
/// `m` measures the page's texts (the C wrapper `hover_lines` passes the canvas's fonts).
pub fn hover_lines_measured(doc: &Document, c: DeviceId, here: RepresentationId, m: &dyn Look) -> Vec<HoverLine> {
    let device = doc.devices().get(&c).cloned().unwrap_or_default();
    let get = |k: &str| device.value(k).unwrap_or_else(|| "?".into());
    let head = match crate::devices::tags::tag_shown_of(doc, c) {
        // `(fixed)` or `(provisional)` after the tag.
        Some(t) if device.is_provisional() => format!("Device {t} (provisional)   {}", description(doc, c)),
        Some(t) if device.is_fixed() => format!("Device {t} (fixed)   {}", description(doc, c)),
        Some(t) => format!("Device {t}   {}", description(doc, c)),
        None => format!("Device (no tag)   {}", description(doc, c)),
    };
    let name = |f| crate::required_fields::heading(doc, f, f.label());
    let mut lines = vec![
        head,
        format!("{}: {}   {}: {}", name(FieldId::PartMaker), get("manufacturer"), name(FieldId::ManufacturerPartNo), get("manufacturer_part_no")),
    ];
    // A connector half says where its mate is.
    if let Some(side) = doc.representations().get(&here).and_then(|r| crate::connectors::rep_side(doc, r)) {
        let sides: &[crate::symbols::Side] = match side {
            crate::symbols::Side::Both => &[crate::symbols::Side::Socket, crate::symbols::Side::Plug],
            crate::symbols::Side::Socket => &[crate::symbols::Side::Socket],
            crate::symbols::Side::Plug => &[crate::symbols::Side::Plug],
        };
        lines.extend(sides.iter().filter_map(|s| crate::connectors::hover_words(doc, c, *s)));
        lines.extend(crate::connectors::pin_lines(doc, c, here));
    }
    // A terminal's sides and its strip's positions.
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        lines.extend(crate::terminal_strips::hover::connection_point_hover(doc, c, here));
    }
    // The location shown, where it comes from, and this symbol's own
    // context when it differs.
    let mut boxes = crate::locations::BoxCache::default();
    let loc = crate::locations::resolve_with(doc, c, &mut boxes);
    let mut words = loc.shown(doc);
    if let Some(r) = doc.representations().get(&here) {
        let ctx = crate::locations::rep_context(doc, r, &mut boxes);
        if ctx.value.is_some() && ctx.value != loc.value {
            words.push_str(&format!("; this symbol is inside {}", ctx.text()));
        }
    }
    if loc.key.is_some() || !device.function.is_unset() {
        let function = crate::locations::resolve_function(doc, c);
        let function = if function.key.is_some() { function.text() } else { String::new() };
        lines.push(format!("Location: {words}   Function: {function}"));
    }
    if let Some(r) = doc.representations().get(&here) {
        let drawable = rep_definition(doc, r).is_some_and(|(_, pl)| pl.is_valid());
        let cannot = if drawable { "" } else { " (cannot be drawn)" };
        lines.push(format!("This symbol: {}, {}{cannot}", rep_words(doc, c, r), crate::references::cables::page_words(doc, r.page)));
        // A tag hidden here is still data; the lens names it. (Descriptions
        // and part numbers are hidden by default, so naming them would add a line to every lens.)
        let hidden: Vec<String> = all_texts_measured(doc, r.page, None, m)
            .into_iter()
            .filter(|t| t.text.rep == here && !t.shown && t.text.of == TextOf::Tag)
            .map(|t| format!("Tag {} (hidden here)", t.text.value))
            .collect();
        if !hidden.is_empty() {
            lines.push(hidden.join("; "));
        }
    }
    let order: BTreeMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let mut others: Vec<(usize, RepresentationId, String)> = doc
        .representations_of(Subject::Device(c))
        .filter(|(id, _)| *id != here)
        .map(|(id, r)| {
            let n = order.get(&r.page).copied().unwrap_or(usize::MAX);
            (n, id, format!("{} {}", rep_words(doc, c, r), crate::references::cables::page_words(doc, r.page)))
        })
        .collect();
    others.sort_by_key(|(n, id, _)| (*n, *id));
    if !others.is_empty() {
        let mut words: Vec<String> = others.iter().take(MAX_ALSO).map(|(_, _, w)| w.clone()).collect();
        if others.len() > MAX_ALSO {
            words.push(format!("+{} more", others.len() - MAX_ALSO));
        }
        lines.push(format!("Also: {}", words.join("; ")));
    }
    let mut lines: Vec<HoverLine> = lines.into_iter().map(HoverLine::from).collect();
    if let Some(r) = doc.representations().get(&here) {
        let mut open = false;
        let ends: Vec<String> = shown_connection_points(doc, c, r)
            .iter()
            .map(|(t, _)| {
                let label = label_of(doc, *t);
                match doc.ends_at(*t).first() {
                    Some((w, _)) => format!("{label} -> {}", crate::wires::words::wire_from(doc, *w, *t)),
                    None => {
                        open = true;
                        format!("{label} (not connected)")
                    }
                }
            })
            .collect();
        if !ends.is_empty() {
            lines.push(HoverLine { text: format!("  {}", ends.join("        ")), quiet: open });
        }
    }
    lines
}

/// The texts on the line `of` names, which are shown and hidden together: a line beside a symbol may hold two. A box's label (not
/// a symbol's text) is a location label.
pub fn texts_of(of: TextOf, symbol: bool) -> &'static [ecad_model::look::ShownText] {
    use ecad_model::look::ShownText as S;
    match of {
        _ if !symbol => &[S::LocationLabel],
        TextOf::Tag => &[S::Tag],
        TextOf::ConnectionPoint(_) => &[S::PointLabel],
        TextOf::Name => &[S::ContinuationName],
        TextOf::Places | TextOf::Reference => &[S::Reference],
        TextOf::ManufacturerPartNo => &[S::Manufacturer, S::ManufacturerPartNo],
        TextOf::LocationAndFunction => &[S::DeviceLocation, S::Function],
        TextOf::User(n) => match n {
            ecad_model::UserFieldNo::One => &[S::User1],
            ecad_model::UserFieldNo::Two => &[S::User2],
            ecad_model::UserFieldNo::Three => &[S::User3],
            ecad_model::UserFieldNo::Four => &[S::User4],
            ecad_model::UserFieldNo::Five => &[S::User5],
        },
        TextOf::ChannelNo => &[S::ChannelNumber],
        TextOf::Caption => &[S::ManufacturerPartNo],
        TextOf::Description | TextOf::Slot(_) | TextOf::Rating | TextOf::Address | TextOf::ChannelText => &[S::Description],
    }
}

/// A device without a tag, or one on a panel layout page: its tag line, and each connection point with its wire end count.
pub fn device_lines(doc: &Document, c: DeviceId) -> Vec<HoverLine> {
    let component = doc.devices().get(&c);
    let mut lines = vec![HoverLine::from(format!(
        "Device {}",
        component.and_then(|_| crate::devices::tags::tag_shown_of(doc, c)).unwrap_or_else(|| "(no tag)".into())
    ))];
    let connection_points: Vec<(ConnectionPointId, String)> =
        doc.connection_points_of(c).map(|(t, x)| (t, x.label.as_ref().map(ToString::to_string).unwrap_or_else(|| "(no label)".into()))).collect();
    lines.push(format!("Connection points: {}", connection_points.len()).into());
    for (t, label) in connection_points {
        let k = doc.ends_at(t).len();
        lines.push(format!("  {label} \u{2014} {k} wire end{}", if k == 1 { "" } else { "s" }).into());
    }
    lines
}

/// A connection point's lens: its name, its component and the wire ends on it.
pub fn connection_point_lines(doc: &Document, t: ConnectionPointId) -> Vec<HoverLine> {
    let term = doc.connection_points().get(&t);
    let of = term.and_then(|x| x.device()).map_or_else(|| "(no tag)".to_string(), |c| crate::devices::tags::tag_words(doc, c));
    let mut lines: Vec<HoverLine> = vec![
        // A connector pin by its half (`-X10.S:3`).
        format!(
            "Connection point {}",
            crate::connectors::pin_name(doc, t)
                .or_else(|| term.and_then(|x| x.label.as_ref().map(ToString::to_string)))
                .unwrap_or_else(|| "(no label)".into())
        )
        .into(),
        format!("of component {of}").into(),
    ];
    if let Some(text) = crate::connectors::pin_description(doc, t) {
        lines.push(format!("Description: {text}").into());
    }
    let ends = doc.ends_at(t);
    if ends.is_empty() {
        lines.push("Wires: none".into());
    } else {
        lines.push("Wires:".into());
        lines.extend(ends.into_iter().map(|(w, _)| format!("  {}", crate::wires::words::wire_from(doc, w, t)).into()));
    }
    lines
}

/// A device's lens with its cross-reference lines: the coil's place on a contact, the table's
/// contacts on a coil, a main symbol's other places, after the lens's own lines.
pub fn with_device_references(doc: &Document, c: DeviceId, rep: RepresentationId, mut lines: Vec<HoverLine>) -> Vec<HoverLine> {
    lines.extend(crate::references::devices::read::contact_lines(doc, c, rep));
    lines.extend(crate::references::devices::read::head_lines(doc, c, rep));
    lines.extend(crate::references::devices::read::main_symbol_lines(doc, c, rep));
    lines
}
