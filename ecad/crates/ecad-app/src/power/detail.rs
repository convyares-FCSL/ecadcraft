//! Project ▸ Power: the workspace's right panel for the selected source (Capacity, Load, Feeds,
//! Diversity) or enclosure (Enclosure, Conditions, Cooling, Heater, Result). Values set elsewhere (a
//! rating in the Device tab, the warn level in Standards ▸ Power) show where they come from.

use crate::shell::app::App;
use crate::workspace::detail::*;
use cadcraft_ui_egui::i18n;

const DASH: &str = "\u{2014}";

fn a(v: f64) -> String {
    format!("{} A", ecad_model::geometry::units::number_text((v * 100.0).round() / 100.0, ""))
}

fn w(v: f64) -> String {
    format!("{} W", ecad_model::geometry::units::number_text((v * 10.0).round() / 10.0, ""))
}

/// The tag of device `c`, from the Devices list.
fn tag(t: &App, c: ecad_model::DeviceId) -> String {
    t.panel.devices.source.row(c).and_then(|r| r.entry.shown()).unwrap_or_else(|| DASH.into())
}

/// A source's words: the tag, with `:3` for a fuse position.
fn words(t: &App, k: &ecad_electrical::circuits::load_tree::SourceKey) -> String {
    match &k.output {
        Some(o) => format!("{}:{o}", tag(t, k.device)),
        None => tag(t, k.device),
    }
}

/// The selected source's panel (`k`: its place in the Current rows).
pub(crate) fn source(t: &App, k: usize) -> Option<Detail> {
    let v = &t.dialogs.reports.as_ref()?.power;
    let l = v.current.lines.get(k)?;
    let b = v.budget.sources.get(&l.key)?;
    let r = &l.row;
    let go = t
        .panel
        .devices
        .source
        .row(l.key.device)
        .filter(|d| !d.entry.symbols.is_empty())
        .map(|d| (i18n::t("Page").to_string(), Go::Symbols(d.entry.symbols.iter().map(|s| s.rep).collect())));
    let checks = v.rows_on(ecad_electrical::checks::Object::Device(l.key.device));
    let mut capacity = vec![read(i18n::t("Rated"), b.rated.map_or_else(|| DASH.into(), a)).hint_text(i18n::t("from the device's rating"))];
    if let Some((f, temp)) = b.derate {
        capacity.push(read(i18n::t("Derated"), format!("\u{d7} {f}")).hint_text(i18n::format("at {t} \u{b0}C inside", &[("t", temp.to_string())])));
    }
    capacity.push(read(i18n::t("Peak limit"), b.peak_limit.map_or_else(|| DASH.into(), a)).hint_text(if b.peak_limit.is_some() {
        i18n::t("boost, from the datasheet")
    } else {
        i18n::t("not typed")
    }));
    capacity.push(read(i18n::t("Capacity"), b.capacity.map_or_else(|| DASH.into(), a)).bold());
    let used = b.used().map_or_else(String::new, |u| format!("{} %", (u * 100.0).round()));
    let largest = b
        .loads
        .iter()
        .map(|l| (l.peak - l.amps, tag(t, l.device)))
        .chain(b.branches.iter().map(|d| (d.peak - d.amps, words(t, &d.key))))
        .filter(|(s, _)| *s > 0.0)
        .max_by(|x, y| x.0.total_cmp(&y.0));
    let mut load = vec![read(i18n::t("Running"), a(b.running)).hint_text(if v.diversity { i18n::t("after diversity") } else { i18n::t("all on") })];
    if v.peak {
        let hint = largest.map_or_else(String::new, |(s, who)| i18n::format("largest start: {who} {a}", &[("who", who), ("a", a(s))]));
        load.push(read(i18n::t("Peak"), a(b.peak)).hint_text(hint));
    }
    if let Some(c) = b.capacity {
        let spare = c - b.running;
        let share = if c > 0.0 { format!("{} %", ((spare / c) * 100.0).round()) } else { String::new() };
        load.push(read(i18n::t("Spare"), a(spare)).hint_text(share));
    }
    load.push(read(i18n::t("Warn level"), format!("{} %", (v.current.warn * 100.0).round())).hint_text(i18n::t("from the project")));
    let mut feeds: Vec<(String, String)> = b
        .loads
        .iter()
        .map(|l| {
            let mut right = format!("{} {}", a(l.amps), i18n::t(&l.from.words()));
            if let Some(g) = &l.group {
                right.push_str(&format!(" \u{b7} {g}"));
            }
            (tag(t, l.device), right)
        })
        .collect();
    feeds.extend(b.branches.iter().map(|d| (words(t, &d.key), format!("{} {}", a(d.amps), i18n::t("branch")))));
    let feeds_hint = i18n::format(
        "{loads}, {branches}",
        &[
            ("loads", i18n::count(b.loads.len() as u64, "{n} load", "{n} loads")),
            ("branches", i18n::count(b.branches.len() as u64, "{n} branch", "{n} branches")),
        ],
    );
    let groups: Vec<(String, String)> = b
        .groups
        .iter()
        .map(|g| {
            let on = g.on.map_or_else(|| i18n::t("all on").to_string(), |o| o.shown());
            (
                i18n::format("{name} \u{b7} {on} of {n}", &[("name", g.name.clone()), ("on", on), ("n", g.members.to_string())]),
                format!("\u{2212}{}", a(g.all_on - g.running)),
            )
        })
        .collect();
    let diversity_hint = b.groups.first().map_or_else(String::new, |g| g.name.clone());
    let mut sections = vec![
        Section { title: i18n::t("Capacity"), hint: b.capacity.map_or_else(|| DASH.into(), a), props: capacity, ..Section::default() },
        Section { title: i18n::t("Load"), hint: format!("{} \u{b7} {used}", a(b.running)), props: load, ..Section::default() },
        Section { title: i18n::t("Feeds"), hint: feeds_hint, lines: feeds, ..Section::default() },
    ];
    if !groups.is_empty() {
        sections.push(Section {
            title: i18n::t("Diversity"),
            hint: diversity_hint,
            lines: groups,
            note: Some(i18n::t("A group's count is the project's: the powergroup command sets it everywhere.")),
            ..Section::default()
        });
    }
    Some(Detail {
        title: r.source.clone(),
        subtitle: format!("{} \u{b7} {}", i18n::t(&r.r#type), r.potential.as_deref().unwrap_or(DASH)),
        go,
        checks,
        sections,
        ..Detail::default()
    })
}

/// The selected enclosure's panel (`c`: its card).
pub(crate) fn enclosure(t: &App, c: usize) -> Option<Detail> {
    let v = &t.dialogs.reports.as_ref()?.power;
    let (id, row) = v.cards.get(c)?;
    let b = v.heat_budgets.iter().find(|b| b.enclosure == *id)?;
    let checks = v.rows_on(ecad_electrical::checks::Object::Enclosure(*id));
    // Each value keeps its room: no long hint beside it. The faces are lines of their own.
    let faces: Vec<(String, String)> = b.faces.iter().map(|(f, m)| (i18n::t(f).to_string(), format!("{m:.2} m\u{b2}"))).collect();
    let size = v.size_words(*id);
    let enclosure = vec![read(i18n::t("Size"), size.clone()), read(i18n::t("Surface"), format!("{:.2} m\u{b2}", row.area))];
    let mut conditions = vec![
        read(i18n::t("Ambient"), format!("{} \u{b0}C", row.ambient)).hint_text(if b.has_heat_data { "" } else { i18n::t("default") }),
        read(i18n::t("Inside limit"), format!("{} \u{b0}C", row.limit)).hint_text(if b.has_heat_data { "" } else { i18n::t("default") }),
        read(i18n::t("Heat transfer"), row.transfer.clone().unwrap_or_else(|| i18n::t("none chosen").into())),
    ];
    if let Some(u) = row.ua {
        conditions.push(read(i18n::t("Loss per kelvin"), format!("{u:.2} W/K")));
    }
    let cooling: Vec<(String, String)> = b
        .fans
        .iter()
        .map(|(d, flow, wk)| (tag(t, *d), format!("{} m\u{b3}/h \u{b7} {wk:.1} W/K", ecad_model::geometry::units::number_text(*flow, ""))))
        .collect();
    let mut sections = vec![
        Section {
            title: i18n::t("Enclosure"),
            hint: size,
            props: enclosure,
            lines: faces,
            note: Some(i18n::t("The size is set on the panel layout page. The faces listed are those that lose heat.")),
            ..Section::default()
        },
        Section {
            title: i18n::t("Conditions"),
            hint: i18n::format("{ambient} \u{b0}C, limit {limit} \u{b0}C", &[("ambient", row.ambient.to_string()), ("limit", row.limit.to_string())]),
            props: conditions,
            note: Some(i18n::t("Set with the enclosure command: ambient, inside_limit, transfer, installation and heater.")),
            ..Section::default()
        },
    ];
    let fan_hint = b.fans.first().map_or_else(|| i18n::t("no fan").to_string(), |(d, flow, _)| format!("{} {} m\u{b3}/h", tag(t, *d), flow));
    sections.push(Section {
        title: i18n::t("Cooling"),
        hint: fan_hint,
        note: cooling.is_empty().then_some(i18n::t("No fan. A device with a fan's airflow typed in its datasheet values counts here.")),
        lines: cooling,
        ..Section::default()
    });
    if let Some(need) = row.heater_needed {
        let heaters = b.heaters.iter().map(|(d, p)| (tag(t, *d), w(*p))).collect();
        sections.push(Section {
            title: i18n::t("Heater"),
            hint: i18n::format("needs {need}", &[("need", w(need))]),
            props: vec![read(i18n::t("Needed"), w(need)), read(i18n::t("Heaters"), w(row.heating))],
            lines: heaters,
            ..Section::default()
        });
    }
    sections.push(Section {
        title: i18n::t("Result"),
        hint: row.used.map_or_else(String::new, |u| format!("{} %", u.round())),
        props: vec![
            read(i18n::t("Heat in"), w(row.heat_in)),
            read(i18n::t("Can lose"), row.can_lose.map_or_else(|| DASH.into(), w)),
            read(i18n::t("Inside"), row.inside.map_or_else(|| DASH.into(), |t| format!("{t:.1} \u{b0}C"))),
        ],
        ..Section::default()
    });
    Some(Detail {
        title: row.enclosure.clone(),
        subtitle: i18n::count(row.devices as u64, "{n} device", "{n} devices"),
        checks,
        sections,
        ..Detail::default()
    })
}
