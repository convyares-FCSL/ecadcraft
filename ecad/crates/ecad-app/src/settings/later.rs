//! Settings ▸ Shortcuts: the keys, read only. Changing a key comes later.

use ecad_text_macros::tr;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::settings::card;

/// The keys, read only (the shell's keys and the action table's; [`crate::shell::keys`]).
pub(crate) const KEYS: &[(&str, &str)] = &[
    ("F1", "Help"),
    ("F10", "Agent panel"),
    ("F12", "Home"),
    ("F8", "Checks"),
    ("Ctrl 1\u{2013}9", "Workspaces: Draw, Devices, Terminals, PLC, Wiring, Panels, Calculations, Library, Publish"),
    ("Ctrl K", "Search commands"),
    ("Ctrl /", "Commands panel"),
    ("]", "Collapse or expand Properties"),
    ("PgUp, PgDn", "Previous and next page"),
    ("Alt \u{2190}, Alt \u{2192}", "Back and forward"),
    ("F", "Fit the sheet"),
    ("Ctrl =, Ctrl -", "Interface larger or smaller"),
    ("Esc", "Cancel, or leave Settings"),
    ("V", "Select"),
    ("A", "Device"),
    ("N", "Terminal"),
    ("W", "Wire"),
    ("B", "Bridge"),
    ("C", "Cable"),
    ("H", "Continue on another page"),
    ("T", "Text"),
    ("L", "Location box"),
    ("M", "Move"),
    ("R", "Rotate"),
    ("X", "Mirror"),
    ("E", "Edit"),
    ("F2", "Edit the selected device's tag (in the Book and History: rename)"),
    ("Del", "Delete"),
    ("Ctrl C, Ctrl V", "Copy and paste"),
    ("Ctrl D", "Duplicate"),
    ("Ctrl Z, Ctrl Y", "Undo and redo"),
];
/// The key column's width in Shortcuts: the widest key cap, so no cap sits on its words.
const KEY_W: f32 = 132.0;

/// Settings ▸ Shortcuts: the keys, read only, in two columns: each key in a column of its own, then what it
/// does.
pub(crate) fn shortcuts(ui: &mut egui::Ui) {
    ui.set_max_width(ui.available_width().min(1100.0));
    card(
        ui,
        tr!("settings.later.keys"),
        |ui| {
            ui.label(
                egui::RichText::new(tr!("settings.later.changing_a_key_comes_later")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
            );
        },
        |ui| {
            let half = KEYS.len().div_ceil(2);
            let col_w = (ui.available_width() - space::XL) / 2.0;
            ui.horizontal_top(|ui| {
                for part in [&KEYS[..half], &KEYS[half..]] {
                    ui.vertical(|ui| {
                        ui.set_width(col_w);
                        for (k, what) in part {
                            ui.horizontal(|ui| {
                                ui.allocate_ui_with_layout(
                                    egui::vec2(KEY_W, ecad_widgets::tokens::size::ROW_TABLE),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(KEY_W);
                                        ecad_widgets::prim::keycap(ui, k);
                                    },
                                );
                                ui.add(
                                    egui::Label::new(
                                        egui::RichText::new(crate::text::label(what)).color(ecad_widgets::color(ecad_widgets::SHELL.text)),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                    });
                    ui.add_space(space::XL);
                }
            });
        },
    );
}
