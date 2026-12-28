//! Project ▸ Power: the workspace's right panel for the selected source (Capacity, Load, Feeds,
//! Diversity) or enclosure (Enclosure, Heat, Cooling, Heater, Result). Values set elsewhere (a
//! rating in the Device tab, the warn level in Settings) show where they come from.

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

/// The tag of device `c`, as Power read it from the project; a dash for a device with no tag.
fn tag(t: &App, c: ecad_model::DeviceId) -> String {
    t.dialogs.reports.as_ref().and_then(|r| r.power.tags.get(&c).cloned()).unwrap_or_else(|| DASH.into())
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
    let go = t.panel.devices.source.row(l.key.device).filter(|d| !d.entry.symbols.is_empty()).map(|d| {
        let place = d.entry.symbols.first().map_or_else(|| tr!("cables.detail.page").to_string(), |s| s.place.clone());
        (place, Go::Symbols(d.entry.symbols.iter().map(|s| s.rep).collect()))
    });
    let checks = v.rows_on(ecad_electrical::checks::Object::Device(l.key.device));
    let mut capacity =
        vec![read(tr!("wires.rating.rated"), b.rated.map_or_else(|| DASH.into(), a)).hint_text(tr!("power.detail.from_the_device_s_rating"))];
    if let Some((f, temp)) = b.derate {
        let temp = ecad_model::geometry::units::number_text((temp * 10.0).round() / 10.0, "");
        capacity.push(read(tr!("power.detail.derated"), format!("\u{d7} {f}")).hint_text(if b.at_most {
            tr!("power.detail.at_least_t_c_inside", t = temp.clone())
        } else {
            tr!("power.detail.at_t_c_inside", t = temp.clone())
        }));
    }
    // Derated by a temperature that rests on the known loads only: it may give less.
    let gives = b.capacity.map_or_else(|| DASH.into(), |c| if b.at_most { tr!("power.detail.at_most", value = a(c)) } else { a(c) });
    let mut row = read(tr!("power.detail.capacity"), gives.clone()).bold();
    if b.at_most {
        row = row.hint_text(tr!("power.detail.heat_of_known_loads"));
    }
    capacity.push(row);
    // Typed here: the boost a supply gives for a short time, and how its output falls with heat.
    let number = |v: f64| ecad_model::geometry::units::number_text((v * 100.0).round() / 100.0, "");
    let datasheet = t.panel.devices.source.row(l.key.device).map(|_| l.key.device);
    let typed: Vec<FieldEdit> = match datasheet.filter(|_| l.key.output.is_none()) {
        Some(device) => vec![
            FieldEdit {
                label: tr!("power.detail.boost_a").into(),
                on: FieldOn::Device(device),
                key: "boost",
                value: b.boost.map(number).unwrap_or_default(),
                choices: &[],
                placeholder: String::new(),
            },
            FieldEdit {
                label: tr!("power.detail.derating").into(),
                on: FieldOn::Device(device),
                key: "derating",
                value: v.derating.get(&device).cloned().unwrap_or_default(),
                choices: &[],
                placeholder: String::new(),
            },
        ],
        None => Vec::new(),
    };
    let load = b.load().map_or_else(String::new, |u| format!("{} %", (u * 100.0).round()));
    let largest = b
        .loads
        .iter()
        .map(|l| (l.inrush - l.amps, tag(t, l.device)))
        .chain(b.branches.iter().map(|d| (d.inrush - d.amps, words(t, &d.key))))
        .filter(|(s, _)| *s > 0.0)
        .max_by(|x, y| x.0.total_cmp(&y.0));
    // Of the loads whose current is known only: said with the figure.
    let least = |s: String| if b.partial { tr!("power.list.at_least", value = s) } else { s };
    let mut drawn = vec![read(tr!("devices.list.current_drawn"), least(a(b.current_drawn))).hint_text(if b.partial {
        tr!("wires.rating.only_known_loads").to_string()
    } else if let Some(line) = &b.line {
        tr!("power.detail.most_loaded_line", line = line.clone()).to_string()
    } else if v.diversity {
        tr!("power.detail.after_diversity").to_string()
    } else {
        tr!("power.detail.all_on").to_string()
    })];
    if v.inrush {
        let hint = largest.map_or_else(String::new, |(s, who)| tr!("power.detail.largest_start_who_a", who = who, a = a(s)));
        drawn.push(read(tr!("power.inrush"), least(a(b.inrush))).hint_text(hint));
    }
    if let Some(c) = b.capacity {
        let spare = c - b.current_drawn;
        let share = if c > 0.0 { format!("{} %", ((spare / c) * 100.0).round()) } else { String::new() };
        drawn.push(
            read(tr!("reports.headers.spare"), if b.partial || b.at_most { tr!("power.detail.at_most", value = a(spare)) } else { a(spare) })
                .hint_text(share),
        );
    }
    drawn.push(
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
                format!("\u{2212}{}", a(g.all_on - g.current_drawn)),
            )
        })
        .collect();
    let diversity_hint = b.groups.first().map_or_else(String::new, |g| g.name.clone());
    let warn = drawn.pop();
    let mut sections = vec![
        Section { title: tr!("power.detail.capacity"), hint: gives, props: capacity, fields: typed, ..Section::default() },
        // Each load and branch by name with what it draws, then the sums.
        Section {
            title: tr!("devices.list.current_drawn"),
            // The current drawn, the load (when there is a capacity), and what it feeds.
            hint: [least(a(b.current_drawn)), load.clone(), feeds_hint.to_string()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" \u{b7} "),
            lines: feeds,
            props: drawn,
            ..Section::default()
        },
        Section {
            title: tr!("power.detail.warn_level"),
            hint: format!("{} % \u{b7} {}", (v.current.warn * 100.0).round(), tr!("power.detail.from_the_project")),
            props: warn.into_iter().collect(),
            asks: vec![(tr!("heat.open_groups"), crate::pages::project_panel::Action::OpenPowerSettings)],
            ..Section::default()
        },
    ];
    if !groups.is_empty() {
        sections.push(Section {
            title: tr!("power.detail.diversity"),
            hint: diversity_hint,
            lines: groups,
            asks: vec![(tr!("heat.open_groups"), crate::pages::project_panel::Action::OpenPowerSettings)],
            ..Section::default()
        });
    }
    Some(Detail {
        group: false,
        title: r.source.clone(),
        subtitle: match r.potential.as_deref() {
            Some(p) => tr!("power.detail.source_type_feeds", kind = crate::text::label(&r.r#type).to_string(), potential = p.to_string()).to_string(),
            None => tr!("power.detail.source_type", kind = crate::text::label(&r.r#type).to_string()).to_string(),
        },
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
    let on = FieldOn::Enclosure(*id, row.enclosure.clone());
    let typed = |label: &'static str, key: &'static str, value: String| FieldEdit {
        label: label.into(),
        on: on.clone(),
        key,
        value,
        choices: &[],
        placeholder: String::new(),
    };
    let card = v.sizes.get(id);
    let enclosure = vec![read(tr!("power.detail.surface"), format!("{:.2} m\u{b2}", row.area))];
    // Typed here and written with the enclosure command.
    let mut enclosure_fields = vec![
        typed(tr!("power.detail.w_h_d_mm"), "size", card.map(|c| c.typed.clone()).unwrap_or_default()),
        typed(tr!("power.detail.plate_w_h_mm"), "plate", card.map(|c| c.plate.clone()).unwrap_or_default()),
    ];
    // Whether it has a door, then the door's size: the same two rows as in Panels.
    if let Some(c) = card {
        enclosure_fields.extend(crate::panels::door_fields(*id, &row.enclosure, &c.typed, &c.door));
    }
    // What of each cooler or heater is counted, and why the rest is not.
    let climate = |cools: bool| -> Vec<(String, String)> {
        use crate::power::heat_form::{counted, not_counted};
        let of = b.climate.iter().filter(|c| c.cools() == cools);
        of.map(|c| (tag(t, c.device), counted(c).into_iter().chain(not_counted(c, b.ambient)).collect::<Vec<_>>().join("; "))).collect()
    };
    let cooling = climate(true);
    let mut sections = vec![Section {
        title: tr!("inspector.panel_page.enclosure"),
        hint: size,
        fields: enclosure_fields,
        props: enclosure,
        lines: faces,
        note: Some(tr!("power.detail.the_faces_listed_lose_heat")),
        ..Section::default()
    }];
    // What is typed of its heat, by the form every place that shows it uses.
    sections.extend(crate::power::heat_form::section(t, *id));
    sections.push(Section {
        title: tr!("power.detail.cooling"),
        hint: v.cooling_words(*id),
        note: Some(if cooling.is_empty() { tr!("heat.no_cooling_how") } else { tr!("heat.running_all_the_time") }),
        lines: cooling,
        ..Section::default()
    });
    if let Some(need) = row.heater_needed {
        sections.push(Section {
            title: tr!("power.detail.heater"),
            hint: tr!("power.detail.needs_need", need = w(need)),
            props: vec![read(tr!("power.detail.needed"), w(need)), read(tr!("power.detail.heaters"), w(row.heating))],
            lines: climate(false),
            ..Section::default()
        });
    }
    let least = |s: String| if row.at_least { tr!("power.list.at_least", value = s) } else { s };
    let known_only = if row.at_least { tr!("wires.rating.only_known_loads") } else { "" };
    sections.push(Section {
        title: tr!("power.detail.result"),
        hint: row.load.map_or_else(String::new, |u| least(format!("{} %", u.round()))),
        props: vec![
            read(tr!("power.heat_loss"), least(w(row.heat_loss))).hint_text(known_only),
            read(tr!("power.detail.capacity"), row.capacity.map_or_else(|| DASH.into(), w)),
            read(
                tr!("terminal_strips.detail.inside"),
                row.inside.map_or_else(|| DASH.into(), |t| crate::power::heat_form::as_read(format!("{t:.1} \u{b0}C"), b.inside_reads())),
            ),
        ],
        ..Section::default()
    });
    // An enclosure is a thing that is bought: its one part line is its own.
    sections.push(parts_section(Parts {
        owner: PartsOwner::Enclosure(*id, row.enclosure.clone()),
        lines: card.map(|c| c.part.clone()).into_iter().collect(),
    }));
    Some(Detail {
        group: false,
        title: row.enclosure.clone(),
        subtitle: kind_line(tr!("inspector.panel_page.enclosure"), &[&v.size_words(*id), &tr!("workspace.frame.n_device", n = row.devices as u64)]),
        // To its panel layout page.
        go: v.pages.get(id).map(|pg| (tr!("cables.detail.page").to_string(), Go::Place(*pg, ecad_model::Pt::default()))),
        checks,
        sections,
        ..Detail::default()
    })
}
