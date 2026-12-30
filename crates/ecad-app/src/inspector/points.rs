//! The Symbol level's Connection points: one row for each point drawn on the selected symbol, with its label's tick and place,
//! its wire and the devices it goes to, each a click away. The row's chevron opens what is set on the point: how many wires it
//! takes, whether it is marked not used, the test pulse it gives or expects and, on a power supply or a transformer, the side it is on. Under the rows, the headings
//! over groups of points and a new one over the points from one to another, and whether the device has a polarity. Each change
//! is one `textplace`, `setprop`, `pointwires`, `pointnotused`, `pointrole`, `testpulse` or `pointheading`. The entry for the number of wires
//! and the list of a point's side are the symbol builder's too, and the list of its polarity is only the builder's.

use ecad_electrical::devices::commands::point_heading::{Pointheading, PointheadingParams};
use ecad_electrical::devices::commands::point_not_used::{Pointnotused, PointnotusedParams};
use ecad_electrical::devices::commands::point_role::{Pointrole, PointroleParams, RoleWord};
use ecad_electrical::devices::commands::point_wires::{Pointwires, PointwiresParams};
use ecad_model::{PointRole, Polarity};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, pos2, vec2};

use crate::AppError;
use crate::devices::test_pulse::{self, On};
use crate::inspector::details::{Neighbour, PointRow};
use crate::inspector::widgets as w;
use crate::inspector::{DeviceDetails, Inspector, InspectorAction};

/// The stable ids: a point's chevron is `<POINTS>.<its name>`, the n-th device it goes to `<POINTS>.<its name>.to.<n>`, its wires entry `<POINTS>.<its name>.wires`, its polarity
/// `<POINTS>.<its name>.polarity`, its Not used `<POINTS>.<its name>.not_used`, its side `<POINTS>.<its name>.side`, its test pulse `<POINTS>.<its name>.test_pulse`, the
/// refusal under them `<POINTS>.refusal`. Also the key of the refusal.
pub const POINTS: &str = "ecad.inspector.points";
/// The columns: the chevron, the label with its tick, the label's place and the wire; what the point goes to has the room left.
const OPEN_WIDTH: f32 = 24.0;
const LABEL_WIDTH: f32 = 64.0;
const PLACE_WIDTH: f32 = 76.0;
const WIRE_WIDTH: f32 = 48.0;
const GOES_WIDTH: f32 = 48.0;
/// The box of how many wires a point takes, and the list of its side.
const TAKES_WIDTH: f32 = 80.0;
const SIDE_WIDTH: f32 = 130.0;
/// The width of a polarity's list.
pub(crate) const POLARITY_WIDTH: f32 = 66.0;
const HEAD_H: f32 = 18.0;
/// The switch of whether the device has a polarity, and the link that gives it its symbol's again.
pub const HAS_POLARITY: &str = "ecad.inspector.points.has_polarity";
pub const AS_SYMBOL: &str = "ecad.inspector.points.as_symbol";

/// The sides a point may be on, in the order the list shows them.
const SIDES: [Option<PointRole>; 3] = [None, Some(PointRole::Supply), Some(PointRole::Output)];

/// The polarities a point may have, in the order the list shows them.
const POLARITIES: [Option<Polarity>; 3] = [None, Some(Polarity::Plus), Some(Polarity::Minus)];

fn side_words(r: Option<PointRole>) -> &'static str {
    match r {
        None => tr!("settings.strip_defaults.not_set"),
        Some(PointRole::Supply) => tr!("inspector.points.supply_side"),
        Some(PointRole::Output) => tr!("inspector.points.output"),
    }
}

/// The list of a point's polarity, showing `now`; `point` is the point's name and `id` its stable id. What was picked,
/// when it is another.
pub(crate) fn polarity_list(ui: &mut egui::Ui, (point, id): (&str, &str), now: Option<Polarity>, writable: bool) -> Option<Option<Polarity>> {
    let names = POLARITIES.map(|p| p.map_or_else(|| tr!("inspector.points.no_polarity"), Polarity::sign));
    let was = POLARITIES.iter().position(|p| *p == now).unwrap_or(0);
    let mut at = was;
    let label = tr!("inspector.points.polarity_of", point = point.to_string());
    let r = Select::new(&mut at, &names, &label).author_id(id).read_only(!writable).width(POLARITY_WIDTH).show(ui);
    (r.changed() && at != was).then(|| POLARITIES.get(at).copied().flatten())
}

/// The list of the side of its device a point is on, as [`polarity_list`].
pub(crate) fn side_list(
    ui: &mut egui::Ui, (point, id): (&str, &str), now: Option<PointRole>, writable: bool, width: f32,
) -> Option<Option<PointRole>> {
    let names = SIDES.map(side_words);
    let was = SIDES.iter().position(|s| *s == now).unwrap_or(0);
    let mut at = was;
    let label = tr!("inspector.points.side_of", point = point.to_string());
    let r = Select::new(&mut at, &names, &label).author_id(id).read_only(!writable).width(width).show(ui);
    (r.changed() && at != was).then(|| SIDES.get(at).copied().flatten())
}

/// The switch of `row`, whether the device has a polarity: what to write (`None`: its symbol's again), when it was changed.
pub(super) fn polarity_switch(ui: &mut egui::Ui, row: &ecad_electrical::properties::Row, writable: bool) -> Option<Option<&'static str>> {
    use ecad_model::naming::words::{flag, flag_word};
    let label = tr!("inspector.points.has_polarity");
    let was = flag(&row.value).unwrap_or(false);
    w::row(ui, label, |ui| {
        let mut on = was;
        Toggle::new(&mut on, label).author_id(HAS_POLARITY).read_only(!writable).show(ui);
        if on != was {
            return Some(Some(flag_word(on)));
        }
        if row.inherited {
            ui.label(w::rich(ui, tr!("inspector.points.from_symbol"), ui_type::SMALL, w::text_2()));
        } else if writable {
            let r = ecad_widgets::control::link(ui, tr!("inspector.points.use_the_symbols"));
            ecad_widgets::prim::author_id(&r, AS_SYMBOL);
            return r.clicked().then_some(None);
        }
        None
    })
}

/// The number of wires typed for the point called `point`.
///
/// # Errors
/// Text that is not a whole number.
pub(crate) fn typed_wires(point: &str, text: &str) -> Result<u64, AppError> {
    let text = text.trim();
    text.parse().map_err(|_| AppError::refused(tr!("inspector.points.not_a_number", point = point.to_string(), typed = text.to_string())))
}

/// An entry for how many wires a point takes, holding `stored`; `(name, id)` are its accessible name and stable id.
/// What was typed, once it is left with something else in it (Escape drops it).
pub(crate) fn wires_entry(ui: &mut egui::Ui, names: (&str, &str), stored: &str, width: f32, writable: bool) -> Option<String> {
    entry(ui, names, stored, width, writable, Some(tr!("panels.wires")))
}

/// [`wires_entry`] for any text; `unit` makes it a number's.
pub(super) fn entry(ui: &mut egui::Ui, (name, id): (&str, &str), stored: &str, width: f32, writable: bool, unit: Option<&str>) -> Option<String> {
    let edit = ui.make_persistent_id(id);
    let mut text = ui.data(|d| d.get_temp::<String>(edit)).unwrap_or_else(|| stored.to_string());
    let e = TextEntry::new(&mut text, name).author_id(id).id(edit).width(width).read_only(!writable);
    let r = match unit {
        Some(unit) => e.number(unit),
        None => e,
    }
    .show(ui);
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(edit, text));
        return None;
    }
    ui.data_mut(|d| d.remove::<String>(edit));
    (r.lost_focus() && !crate::shell::keys::take_escape(ui.ctx()) && text.trim() != stored).then_some(text)
}

/// The first id of the headings: a group's words `<HEADINGS>.<its first point>`, the new one's `<HEADINGS>.new`, its ends
/// `<HEADINGS>.from` and `<HEADINGS>.to`, its button `<HEADINGS>.add`.
pub const HEADINGS: &str = "ecad.inspector.points.heading";
/// The width of the list of a new heading's first or last point.
const END_WIDTH: f32 = 72.0;

/// The headings over `d`'s points, each with its words to change or empty, and a new one: its words, its first point and its
/// last, in the order the points are listed.
fn headings(ui: &mut egui::Ui, c: ecad_model::DeviceId, d: &DeviceDetails, writable: bool, out: &mut Vec<InspectorAction>) {
    let set = |points: Vec<String>, heading: String| {
        let params = PointheadingParams { device: c.hex(), points, heading: Some(heading) };
        InspectorAction::Run(POINTS, ecad_engine::commands::line::<Pointheading>(&params).map_err(AppError::from))
    };
    let mut groups: Vec<(&str, Vec<&str>)> = Vec::new();
    for p in &d.points {
        let Some(h) = p.heading.as_deref() else { continue };
        match groups.iter_mut().find(|(words, _)| *words == h) {
            Some((_, points)) => points.push(&p.name),
            None => groups.push((h, vec![&p.name])),
        }
    }
    if groups.is_empty() && (!writable || d.points.len() < 2) {
        return;
    }
    ui.add_space(space::S);
    ui.label(w::rich(ui, tr!("inspector.points.headings"), ui_type::SMALL, w::text_3()));
    for (words, points) in &groups {
        let over = tr!("inspector.points.over_points", points = points.join(", "));
        let id = format!("{HEADINGS}.{}", points.first().copied().unwrap_or_default());
        w::row(ui, &over, |ui| {
            let width = ui.available_width();
            // Another device's heading over a point of the same name is another field.
            if let Some(typed) = ui.push_id(c, |ui| entry(ui, (&over, &id), words, width, writable, None)).inner {
                out.push(set(points.iter().map(ToString::to_string).collect(), typed));
            }
        });
    }
    if !writable || d.points.len() < 2 {
        return;
    }
    let kept = egui::Id::unique((HEADINGS, c));
    let last = d.points.len() - 1;
    let (mut words, mut from, mut to) = ui.data(|x| x.get_temp::<(String, usize, usize)>(kept)).unwrap_or((String::new(), 0, last));
    (from, to) = (from.min(last), to.min(last));
    let names: Vec<&str> = d.points.iter().map(|p| p.name.as_str()).collect();
    let label = tr!("inspector.points.new_heading");
    w::row(ui, label, |ui| {
        let width = ui.available_width();
        TextEntry::new(&mut words, label).author_id(&format!("{HEADINGS}.new")).width(width).show(ui);
    });
    let mut add = false;
    w::row(ui, tr!("inspector.points.over_from_to"), |ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        for (at, id, label) in [(&mut from, "from", tr!("inspector.points.first_point")), (&mut to, "to", tr!("inspector.points.last_point"))] {
            Select::new(at, &names, label).author_id(&format!("{HEADINGS}.{id}")).width(END_WIDTH).show(ui);
        }
        let b = ui.add_enabled(!words.trim().is_empty(), ecad_widgets::prim::Button::new(tr!("inspector.points.add_heading")).small());
        ecad_widgets::prim::author_id(&b, &format!("{HEADINGS}.add"));
        add = b.clicked();
    });
    if add {
        let points = d.points.get(from.min(to)..=from.max(to)).unwrap_or_default();
        out.push(set(points.iter().map(|p| p.name.clone()).collect(), std::mem::take(&mut words)));
    }
    ui.data_mut(|x| x.insert_temp(kept, (words, from, to)));
}

impl Inspector {
    /// The rows of `d`'s points, and why the last thing typed there was refused.
    pub(super) fn show_points(&mut self, ui: &mut egui::Ui, d: &DeviceDetails, writable: bool, out: &mut Vec<InspectorAction>) {
        let Some(c) = d.component else { return };
        let head = |ui: &mut egui::Ui, words: &str, width: f32| {
            let (r, _) = ui.allocate_exact_size(vec2(width, HEAD_H), Sense::hover());
            ui.painter().text(pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, words, w::font(ui, ui_type::SMALL), w::text_3());
        };
        // With no label to place, what the points go to has that column's room.
        let placed = self.texts.as_ref().is_some_and(|t| t.rows.iter().any(|r| r.connection_point.is_some()));
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            head(ui, "", OPEN_WIDTH);
            head(ui, tr!("terminal_strips.plan.label"), LABEL_WIDTH);
            if placed {
                head(ui, tr!("inspector.layout_tab.position"), PLACE_WIDTH);
            }
            head(ui, tr!("cables.list.wire"), WIRE_WIDTH);
            head(ui, tr!("inspector.points.goes_to"), GOES_WIDTH);
        });
        let kept = egui::Id::unique((POINTS, c));
        let mut open: Option<String> = ui.data(|x| x.get_temp(kept)).unwrap_or_default();
        for p in &d.points {
            let is_open = open.as_ref() == Some(&p.name);
            if self.point_row(ui, p, (is_open, placed), writable, out) {
                open = (!is_open).then(|| p.name.clone());
            }
            if is_open {
                self.point_settings(ui, c, d.has_sides, p, writable, out);
            }
        }
        ui.data_mut(|x| x.insert_temp(kept, open));
        headings(ui, c, d, writable, out);
        if let Some(e) = self.errors.get(POINTS) {
            let r = ui.add(egui::Label::new(w::rich(ui, e, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error))).wrap());
            ecad_widgets::prim::author_id(&r, &format!("{POINTS}.refusal"));
        }
    }

    /// The row of point `p`, `open` with its settings under it, with a column of places when `placed`: whether its chevron was clicked.
    fn point_row(&self, ui: &mut egui::Ui, p: &PointRow, (open, placed): (bool, bool), writable: bool, out: &mut Vec<InspectorAction>) -> bool {
        // A point labelled with its sign is just that.
        let name = match p.polarity.map(Polarity::sign).filter(|s| *s != p.name) {
            Some(sign) => format!("{} ({sign})", w::ellipsis(&p.name, 4)),
            None => w::ellipsis(&p.name, 8),
        };
        let labels = self.texts.as_ref();
        let label =
            labels.and_then(|t| t.rows.iter().enumerate().find(|(_, r)| r.connection_point.is_some() && r.name == p.name).map(|r| (t.rep, r)));
        let cell = |ui: &mut egui::Ui, width: f32, add: &mut dyn FnMut(&mut egui::Ui)| {
            ui.allocate_ui_with_layout(vec2(width, w::FIELD_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_size(vec2(width, w::FIELD_H));
                ui.set_max_width(width);
                add(ui);
            });
        };
        let mut clicked = false;
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            cell(ui, OPEN_WIDTH, &mut |ui| {
                let icon = if open { ecad_widgets::tokens::Icon::ChevronDown } else { ecad_widgets::tokens::Icon::ChevronRight };
                let words = tr!("inspector.points.settings_of", point = p.name.clone());
                let r = ui.add(ecad_widgets::prim::IconButton::new(icon, &words));
                ecad_widgets::prim::author_id(&r, &format!("{POINTS}.{}", p.name));
                clicked |= r.on_hover_text(&words).clicked();
            });
            cell(ui, LABEL_WIDTH, &mut |ui| match label {
                Some((rep, (i, row))) => {
                    let mut on = row.shown;
                    let tick = ecad_widgets::prim::Checkbox::new(&mut on, &name);
                    let r = ui.add_enabled_ui(writable, |ui| tick.show(ui)).inner;
                    ecad_widgets::prim::author_id(&r, &format!("{}.{i}.show", crate::inspector::POSITION));
                    if on != row.shown {
                        out.push(crate::inspector::symbol::place_line(rep, row, None, None, Some(on)));
                    }
                }
                // A point with no label has none to show or place.
                None => {
                    ui.label(w::rich(ui, &name, ui_type::BODY, w::text()));
                }
            });
            if placed {
                cell(ui, PLACE_WIDTH, &mut |ui| {
                    if let Some((rep, (i, row))) = label {
                        crate::inspector::symbol::position_box(ui, rep, i, row, PLACE_WIDTH, writable, out);
                    }
                });
            }
            // A point with no wire says so across both columns.
            if !p.wire.is_empty() || !p.goes_to.is_empty() {
                cell(ui, WIRE_WIDTH, &mut |ui| {
                    ui.add(egui::Label::new(w::rich(ui, &p.wire, ui_type::BODY, w::text())).truncate()).on_hover_text(&p.wire);
                });
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                if p.goes_to.is_empty() {
                    let words = if p.not_used {
                        tr!("cables.list.not_used_2")
                    } else if p.wired {
                        ""
                    } else {
                        tr!("inspector.details.not_connected")
                    };
                    ui.horizontal(|ui| {
                        ui.set_min_height(w::FIELD_H);
                        ui.add(egui::Label::new(w::rich(ui, words, ui_type::BODY, w::text_3())).truncate());
                    });
                }
                for (n, to) in p.goes_to.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.set_min_height(w::FIELD_H);
                        out.extend(goes_to(ui, to, &format!("{POINTS}.{}.to.{n}", p.name)));
                    });
                }
            });
        });
        clicked
    }

    /// What is set on point `p` of device `c`: how many wires it takes, whether it is marked not used, its side (`sides`) and its test pulse.
    fn point_settings(
        &mut self, ui: &mut egui::Ui, c: ecad_model::DeviceId, sides: bool, p: &PointRow, writable: bool, out: &mut Vec<InspectorAction>,
    ) {
        w::row(ui, tr!("inspector.points.takes"), |ui| {
            let label = tr!("inspector.points.wires_of", point = p.name.clone());
            let id = format!("{POINTS}.{}.wires", p.name);
            // Another device's point of the same name is another field.
            let typed = ui.push_id(c, |ui| wires_entry(ui, (&label, &id), &p.takes.to_string(), TAKES_WIDTH, writable)).inner;
            if let Some(typed) = typed {
                let line = typed_wires(&p.name, &typed).and_then(|wires| {
                    let params = PointwiresParams { device: c.hex(), point: p.name.clone(), wires };
                    ecad_engine::commands::line::<Pointwires>(&params).map_err(AppError::from)
                });
                out.push(InspectorAction::Run(POINTS, line));
            }
        });
        // A point with a wire on it is used.
        if !p.wired || p.not_used {
            w::row(ui, tr!("cables.list.not_used"), |ui| {
                let mut on = p.not_used;
                let label = tr!("inspector.points.not_used_of", point = p.name.clone());
                let id = format!("{POINTS}.{}.not_used", p.name);
                Toggle::new(&mut on, &label).author_id(&id).read_only(!writable).show(ui);
                if on != p.not_used {
                    let params = PointnotusedParams { device: c.hex(), point: p.name.clone(), not_used: on };
                    out.push(InspectorAction::Run(POINTS, ecad_engine::commands::line::<Pointnotused>(&params).map_err(AppError::from)));
                }
            });
        }
        if sides {
            w::row(ui, tr!("inspector.points.side"), |ui| {
                let id = format!("{POINTS}.{}.side", p.name);
                if let Some(side) = side_list(ui, (&p.name, &id), p.role, writable, SIDE_WIDTH) {
                    let role = side.map(|s| match s {
                        PointRole::Supply => RoleWord::Supply,
                        PointRole::Output => RoleWord::Output,
                    });
                    let params = PointroleParams { device: c.hex(), point: p.name.clone(), role };
                    out.push(InspectorAction::Run(POINTS, ecad_engine::commands::line::<Pointrole>(&params).map_err(AppError::from)));
                }
            });
        }
        if let Some(pulse) = &p.pulse {
            self.pulses_wanted = true;
            let id = format!("{POINTS}.{}.test_pulse", p.name);
            let label = tr!("devices.test_pulse.of_point", point = p.name.clone());
            let now = pulse.now.as_ref();
            let picked =
                w::row(ui, tr!("settings.potential_wire.test_pulse"), |ui| test_pulse::show(ui, &self.pulses.1, c, now, (&label, &id), writable));
            if let Some(v) = picked {
                let channel = pulse.channel.map(|n| [n]);
                let on = channel.as_ref().map_or(On::Point(&p.name), |n| On::Channels(n));
                out.push(InspectorAction::Run(POINTS, test_pulse::set_line(c, &on, now, &v).map_err(AppError::from)));
            }
        }
        ui.add_space(space::S);
    }
}

/// A device a point goes to: a click goes to it.
fn goes_to(ui: &mut egui::Ui, to: &Neighbour, id: &str) -> Option<InspectorAction> {
    let (ink, sense) = if to.rep.is_some() { (w::accent_text(), Sense::click()) } else { (w::text_2(), Sense::hover()) };
    let r = ui.add(egui::Label::new(w::rich(ui, &to.words, ui_type::BODY, ink)).wrap().sense(sense));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, to.rep.is_some(), &to.words));
    ecad_widgets::prim::author_id(&r, id);
    let rep = to.rep?;
    r.on_hover_text(format!("{} \u{b7} {}", to.words, tr!("inspector.checks_tab.go_to_it"))).clicked().then(|| InspectorAction::Placements(vec![rep]))
}
