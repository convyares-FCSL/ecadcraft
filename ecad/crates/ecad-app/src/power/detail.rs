//! Project ▸ Power: the workspace's right panel for the selected source (Capacity, Load, Feeds,
//! Diversity) or enclosure (Enclosure, Conditions, Cooling, Heater, Result). Values set elsewhere (a
//! rating in the Device tab, the warn level in Standards ▸ Power) show where they come from.

use crate::shell::app::App;
use crate::workspace::detail::*;
use ecad_text_macros::tr;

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
        .map(|d| (tr!("cables.detail.page").to_string(), Go::Symbols(d.entry.symbols.iter().map(|s| s.rep).collect())));
    let checks = v.rows_on(ecad_electrical::checks::Object::Device(l.key.device));
    let mut capacity =
        vec![read(tr!("wires.rating.rated"), b.rated.map_or_else(|| DASH.into(), a)).hint_text(tr!("power.detail.from_the_device_s_rating"))];
    if let Some((f, temp)) = b.derate {
        capacity.push(read(tr!("power.detail.derated"), format!("\u{d7} {f}")).hint_text(tr!("power.detail.at_t_c_inside", t = temp.to_string())));
    }
    capacity.push(read(tr!("power.detail.peak_limit"), b.peak_limit.map_or_else(|| DASH.into(), a)).hint_text(if b.peak_limit.is_some() {
        tr!("power.detail.boost_from_the_datasheet")
    } else {
        tr!("power.detail.not_typed")
    }));
    capacity.push(read(tr!("power.detail.capacity"), b.capacity.map_or_else(|| DASH.into(), a)).bold());
    let used = b.used().map_or_else(String::new, |u| format!("{} %", (u * 100.0).round()));
    let largest = b
        .loads
        .iter()
        .map(|l| (l.peak - l.amps, tag(t, l.device)))
        .chain(b.branches.iter().map(|d| (d.peak - d.amps, words(t, &d.key))))
        .filter(|(s, _)| *s > 0.0)
        .max_by(|x, y| x.0.total_cmp(&y.0));
    let mut load = vec![read(tr!("power.detail.running"), a(b.running)).hint_text(if v.diversity {
        tr!("power.detail.after_diversity")
    } else {
        tr!("power.detail.all_on")
    })];
    if v.peak {
        let hint = largest.map_or_else(String::new, |(s, who)| tr!("power.detail.largest_start_who_a", who = who, a = a(s)));
        load.push(read(tr!("power.detail.peak"), a(b.peak)).hint_text(hint));
    }
    if let Some(c) = b.capacity {
        let spare = c - b.running;
        let share = if c > 0.0 { format!("{} %", ((spare / c) * 100.0).round()) } else { String::new() };
        load.push(read(tr!("reports.headers.spare"), a(spare)).hint_text(share));
    }
    load.push(
        read(tr!("power.detail.warn_level"), format!("{} %", (v.current.warn * 100.0).round())).hint_text(tr!("power.detail.from_the_project")),
    );
    let mut feeds: Vec<(String, String)> = b
        .loads
        .iter()
        .map(|l| {
            let mut right = format!("{} {}", a(l.amps), crate::text::label(&l.from.words()));
            if let Some(g) = &l.group {
                right.push_str(&format!(" \u{b7} {g}"));
            }
            (tag(t, l.device), right)
        })
        .collect();
    feeds.extend(b.branches.iter().map(|d| (words(t, &d.key), format!("{} {}", a(d.amps), tr!("power.detail.branch")))));
    let feeds_hint = tr!(
        "power.detail.loads_branches",
        loads = tr!("power.detail.n_load", n = b.loads.len() as u64),
        branches = tr!("power.detail.n_branch", n = b.branches.len() as u64)
    );
    let groups: Vec<(String, String)> = b
        .groups
        .iter()
        .map(|g| {
            let on = g.on.map_or_else(|| tr!("power.detail.all_on").to_string(), |o| o.shown());
            (
                tr!("power.detail.name_on_of_n", name = g.name.clone(), on = on, n = g.members.to_string()),
                format!("\u{2212}{}", a(g.all_on - g.running)),
            )
        })
        .collect();
    let diversity_hint = b.groups.first().map_or_else(String::new, |g| g.name.clone());
    let mut sections = vec![
        Section { title: tr!("power.detail.capacity"), hint: b.capacity.map_or_else(|| DASH.into(), a), props: capacity, ..Section::default() },
        Section { title: tr!("wires.rating.load"), hint: format!("{} \u{b7} {used}", a(b.running)), props: load, ..Section::default() },
        Section { title: tr!("power.detail.feeds"), hint: feeds_hint, lines: feeds, ..Section::default() },
    ];
    if !groups.is_empty() {
        sections.push(Section {
            title: tr!("power.detail.diversity"),
            hint: diversity_hint,
            lines: groups,
            note: Some(tr!("power.detail.a_group_s_count_is_the")),
            ..Section::default()
        });
    }
    Some(Detail {
        title: r.source.clone(),
        subtitle: format!("{} \u{b7} {}", crate::text::label(&r.r#type), r.potential.as_deref().unwrap_or(DASH)),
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
    let faces: Vec<(String, String)> = b.faces.iter().map(|(f, m)| (crate::text::label(f).to_string(), format!("{m:.2} m\u{b2}"))).collect();
    let size = v.size_words(*id);
    let enclosure = vec![read(tr!("cables.list.size"), size.clone()), read(tr!("power.detail.surface"), format!("{:.2} m\u{b2}", row.area))];
    let mut conditions = vec![
        read(tr!("wires.rating.ambient"), format!("{} \u{b0}C", row.ambient)).hint_text(if b.has_heat_data {
            ""
        } else {
            tr!("power.detail.default")
        }),
        read(tr!("power.detail.inside_limit"), format!("{} \u{b0}C", row.limit)).hint_text(if b.has_heat_data {
            ""
        } else {
            tr!("power.detail.default")
        }),
        read(tr!("power.detail.heat_transfer"), row.transfer.clone().unwrap_or_else(|| tr!("power.detail.none_chosen").into())),
    ];
    if let Some(u) = row.ua {
        conditions.push(read(tr!("power.detail.loss_per_kelvin"), format!("{u:.2} W/K")));
    }
    let cooling: Vec<(String, String)> = b
        .fans
        .iter()
        .map(|(d, flow, wk)| (tag(t, *d), format!("{} m\u{b3}/h \u{b7} {wk:.1} W/K", ecad_model::geometry::units::number_text(*flow, ""))))
        .collect();
    let mut sections = vec![
        Section {
            title: tr!("inspector.panel_page.enclosure"),
            hint: size,
            props: enclosure,
            lines: faces,
            note: Some(tr!("power.detail.the_size_is_set_on_the")),
            ..Section::default()
        },
        Section {
            title: tr!("power.detail.conditions"),
            hint: tr!("power.detail.ambient_c_limit_limit_c", ambient = row.ambient.to_string(), limit = row.limit.to_string()),
            props: conditions,
            note: Some(tr!("power.detail.set_with_the_enclosure_command_ambient")),
            ..Section::default()
        },
    ];
    let fan_hint = b.fans.first().map_or_else(|| tr!("power.detail.no_fan").to_string(), |(d, flow, _)| format!("{} {} m\u{b3}/h", tag(t, *d), flow));
    sections.push(Section {
        title: tr!("power.detail.cooling"),
        hint: fan_hint,
        note: cooling.is_empty().then_some(tr!("power.detail.no_fan_a_device_with_a")),
        lines: cooling,
        ..Section::default()
    });
    if let Some(need) = row.heater_needed {
        let heaters = b.heaters.iter().map(|(d, p)| (tag(t, *d), w(*p))).collect();
        sections.push(Section {
            title: tr!("power.detail.heater"),
            hint: tr!("power.detail.needs_need", need = w(need)),
            props: vec![read(tr!("power.detail.needed"), w(need)), read(tr!("power.detail.heaters"), w(row.heating))],
            lines: heaters,
            ..Section::default()
        });
    }
    sections.push(Section {
        title: tr!("power.detail.result"),
        hint: row.used.map_or_else(String::new, |u| format!("{} %", u.round())),
        props: vec![
            read(tr!("power.detail.heat_in"), w(row.heat_in)),
            read(tr!("power.detail.can_lose"), row.can_lose.map_or_else(|| DASH.into(), w)),
            read(tr!("terminal_strips.detail.inside"), row.inside.map_or_else(|| DASH.into(), |t| format!("{t:.1} \u{b0}C"))),
        ],
        ..Section::default()
    });
    Some(Detail {
        title: row.enclosure.clone(),
        subtitle: tr!("workspace.frame.n_device", n = row.devices as u64),
        checks,
        sections,
        ..Detail::default()
    })
}
