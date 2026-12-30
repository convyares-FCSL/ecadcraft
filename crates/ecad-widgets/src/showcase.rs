//! The primitives showcase: one page drawing every primitive in every state,
//! the shell colours and the type ramp, for screenshots. The desktop app
//! hosts it as a hidden developer page, `ui.primitives`.

use egui::{Rect, RichText, ScrollArea, Sense, Ui, vec2};
use {crate::tokens::Icon, crate::tokens::space, crate::tokens::ui_type};

use crate::prim::{
    Button, Chip, Field, FieldKind, IconButton, Kind, Look, RowKind, RowSpec, Segmented, Tone, badge, keycap, pill, provisional, read_value, row,
};
use {crate::color, crate::fonts};

/// The colours a protective wire is shown in.
const PE: ecad_model::palette::wire::WireColors = ecad_model::palette::wire::PE.paper;

/// The page's accessible name and id.
pub const PAGE: &str = "ui.primitives";

/// What the showcase's live widgets edit.
#[derive(Debug, Clone)]
pub struct Showcase {
    pub text: String,
    pub search: String,
    /// The in-place field's text.
    pub in_place: String,
    pub number: String,
    pub invalid: String,
    pub read_only: String,
    pub workspace: usize,
    pub chip: bool,
    /// The gallery's selector and segmented choice.
    pub wire_type: usize,
    pub basis: usize,
    /// The checkbox, radio choice and folding section.
    pub checked: bool,
    pub radio: usize,
    pub open: bool,
}

/// The in-place field's first value: sample data, not interface text.
const SAMPLE_PAGE: &str = "Cover sheet";
/// The number field's first value, invalid on purpose (a comma for the decimal point).
const SAMPLE_INVALID: &str = "2,5 mm";

impl Default for Showcase {
    fn default() -> Self {
        Self {
            text: "-K01".into(),
            search: String::new(),
            in_place: SAMPLE_PAGE.into(),
            number: "2.5".into(),
            invalid: SAMPLE_INVALID.into(),
            read_only: "+CAB1".into(),
            workspace: 0,
            chip: true,
            wire_type: 0,
            basis: 0,
            checked: true,
            radio: 0,
            open: true,
        }
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(space::L);
    ui.label(RichText::new(text).font(fonts::font(ui.ctx(), ui_type::TITLE)).color(color(crate::SHELL.text)));
    ui.add_space(space::XS);
}

fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(fonts::font(ui.ctx(), ui_type::CAPTION)).color(color(crate::SHELL.text_3)));
}

/// Draw the showcase into `ui`.
pub fn show(ui: &mut Ui, state: &mut Showcase) {
    let s = crate::SHELL;
    let frame = egui::Frame::NONE.fill(color(s.panel)).inner_margin(space::PANEL_PADDING);
    frame.show(ui, |ui| {
        ScrollArea::vertical().id_salt(PAGE).auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(space::M, space::M);
            heading(ui, crate::i18n::t(ui.ctx(), "Shell colours"));
            ui.horizontal_wrapped(|ui| {
                for (name, c) in s.rows() {
                    let (rect, r) = ui.allocate_exact_size(vec2(36.0, 24.0), Sense::hover());
                    ui.painter().rect_filled(rect, crate::style::corner(crate::tokens::radius::CHIP), color(c));
                    r.on_hover_text(name);
                }
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Type"));
            for (name, style) in ui_type::ALL {
                ui.label(
                    RichText::new(format!("{name}  {} / {} px, {}", style.size, style.line, style.weight))
                        .font(fonts::font(ui.ctx(), style))
                        .color(color(s.text)),
                );
            }
            heading(ui, crate::i18n::t(ui.ctx(), "Buttons"));
            for kind in [Kind::Primary, Kind::Secondary, Kind::Danger, Kind::Quiet] {
                ui.horizontal(|ui| {
                    let name = format!("{kind:?}");
                    for (look, state) in [(Look::Auto, "normal"), (Look::Hover, "hover"), (Look::Pressed, "pressed"), (Look::Focus, "focus")] {
                        ui.add(Button::new(&format!("{name} {state}")).kind(kind).look(look));
                    }
                    ui.add(
                        Button::new(&format!("{name} disabled"))
                            .kind(kind)
                            .disabled(crate::i18n::t(ui.ctx(), "Shown when hovered: why it is disabled")),
                    );
                });
            }
            ui.horizontal(|ui| {
                ui.add(Button::new(crate::i18n::t(ui.ctx(), "Small")).small());
                caption(ui, crate::i18n::t(ui.ctx(), "small: 24 px"));
                for (on, icon) in [(true, Icon::Sun), (false, Icon::Moon)] {
                    ui.add(Button::new(icon.name()).icon(icon).selected(on).width(120.0));
                }
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Icon buttons"));
            ui.horizontal_wrapped(|ui| {
                for icon in Icon::ALL {
                    ui.add(IconButton::new(icon, icon.name()));
                }
            });
            ui.horizontal(|ui| {
                ui.add(IconButton::new(Icon::Wire, crate::i18n::t(ui.ctx(), "Wire tool")).tool().selected(true));
                ui.add(IconButton::new(Icon::Place, crate::i18n::t(ui.ctx(), "Place tool")).tool().look(Look::Hover));
                ui.add(IconButton::new(Icon::Cable, crate::i18n::t(ui.ctx(), "Cable tool")).tool().look(Look::Pressed));
                ui.add(IconButton::new(Icon::Text, crate::i18n::t(ui.ctx(), "Text tool")).tool());
                ui.add(
                    IconButton::new(Icon::Box, crate::i18n::t(ui.ctx(), "Box tool"))
                        .tool()
                        .disabled(crate::i18n::t(ui.ctx(), "Not on this page kind")),
                );
                ui.add(IconButton::new(Icon::Search, crate::i18n::t(ui.ctx(), "Search focused")).look(Look::Focus));
                ui.add(IconButton::new(Icon::Book, Icon::Book.name()).soft().selected(true));
                ui.add(IconButton::new(Icon::DeviceGrid, Icon::DeviceGrid.name()).framed().soft().selected(true));
                ui.add(IconButton::new(Icon::LocationBox, Icon::LocationBox.name()).framed());
                caption(ui, crate::i18n::t(ui.ctx(), "tool 36 px: selected, hover, pressed, normal, disabled; 28 px focused"));
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Pills and badges"));
            ui.horizontal_wrapped(|ui| {
                for tone in Tone::ALL {
                    pill(ui, &crate::i18n::format(ui.ctx(), "Pill {tone}", &[("tone", tone.name().to_string())]), tone);
                }
            });
            ui.horizontal_wrapped(|ui| {
                for (i, tone) in Tone::ALL.into_iter().enumerate() {
                    badge(ui, i + 1, tone);
                }
                badge(ui, "IEC", Tone::Neutral);
                badge(ui, "project", Tone::Agent);
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Chips"));
            ui.horizontal_wrapped(|ui| {
                ui.add(Chip::new(crate::i18n::t(ui.ctx(), "Chip")));
                ui.add(Chip::new(crate::i18n::t(ui.ctx(), "Chip hover")).look(Look::Hover));
                let r = Chip::new(crate::i18n::t(ui.ctx(), "Chip selected")).selected(state.chip).show(ui);
                if r.response.clicked() {
                    state.chip = !state.chip;
                }
                let _ = Chip::new(crate::i18n::t(ui.ctx(), "Closable")).closable().show(ui);
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Fields"));
            ui.horizontal_wrapped(|ui| {
                Field::new(&mut state.text, FieldKind::Text, crate::i18n::t(ui.ctx(), "Field text")).width(160.0).show(ui);
                Field::new(&mut state.text.clone(), FieldKind::Text, crate::i18n::t(ui.ctx(), "Field focused"))
                    .width(160.0)
                    .look(Look::Focus)
                    .show(ui);
                Field::new(&mut state.invalid, FieldKind::Number, crate::i18n::t(ui.ctx(), "Field invalid")).width(160.0).show(ui);
                Field::new(&mut state.read_only, FieldKind::Text, crate::i18n::t(ui.ctx(), "Field read-only")).width(160.0).read_only(true).show(ui);
            });
            ui.horizontal_wrapped(|ui| {
                Field::new(&mut state.search, FieldKind::Search, crate::i18n::t(ui.ctx(), "Field search"))
                    .placeholder(crate::i18n::t(ui.ctx(), "Search  Ctrl+Space"))
                    .width(240.0)
                    .show(ui);
                Field::new(&mut state.number, FieldKind::Number, crate::i18n::t(ui.ctx(), "Field number")).width(100.0).show(ui);
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Segmented control"));
            ui.horizontal(|ui| {
                let items = [
                    crate::i18n::t(ui.ctx(), "Draw"),
                    crate::i18n::t(ui.ctx(), "Lists"),
                    crate::i18n::t(ui.ctx(), "Library"),
                    crate::i18n::t(ui.ctx(), "Publish"),
                ];
                ui.add(Segmented::new(&mut state.workspace, &items).look(2, Look::Hover));
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Key caps"));
            ui.horizontal(|ui| {
                for k in [
                    crate::i18n::t(ui.ctx(), "Ctrl+K"),
                    crate::i18n::t(ui.ctx(), "Ctrl+1"),
                    crate::i18n::t(ui.ctx(), crate::i18n::t(ui.ctx(), "Esc")),
                    "W",
                    crate::i18n::t(ui.ctx(), "Alt+Left"),
                ] {
                    keycap(ui, k);
                }
            });
            heading(ui, crate::i18n::t(ui.ctx(), "Ribbon"));
            ribbon(ui);
            heading(ui, crate::i18n::t(ui.ctx(), "Rows"));
            let rows = [
                (crate::i18n::t(ui.ctx(), "Group row"), RowSpec { kind: RowKind::Group, ..Default::default() }),
                (crate::i18n::t(ui.ctx(), "List row"), RowSpec::default()),
                (crate::i18n::t(ui.ctx(), "List row hover"), RowSpec { look: Look::Hover, ..Default::default() }),
                (crate::i18n::t(ui.ctx(), "List row selected"), RowSpec { selected: true, ..Default::default() }),
                (crate::i18n::t(ui.ctx(), "Table row changed"), RowSpec { kind: RowKind::Table, tint: 1.0, ..Default::default() }),
                (crate::i18n::t(ui.ctx(), "Table row"), RowSpec { kind: RowKind::Table, ..Default::default() }),
            ];
            for (label, spec) in rows {
                row(ui, spec, label, |ui| {
                    ui.label(RichText::new(label).font(fonts::font(ui.ctx(), ui_type::BODY)).color(color(s.text)));
                });
            }
            heading(ui, crate::i18n::t(ui.ctx(), "Set and read"));
            ui.horizontal(|ui| {
                caption(ui, "read:");
                read_value(ui, crate::i18n::t(ui.ctx(), "/3.4 (page 3, column 4)"));
                caption(ui, "provisional:");
                provisional(ui, "-K?1");
            });
            components(ui, state);
            // The bottom edge, so the last row is not under the scroll area's edge.
            let _ = ui.allocate_rect(Rect::from_min_size(ui.cursor().min, vec2(1.0, space::XL)), Sense::hover());
        });
    });
}

/// The states every value component is shown in, left to right.
pub const STATES: [&str; 6] = ["Editable", "Hover", "Focus", "Read-only", "Disabled", "Empty"];

/// One cell of the component table: the state's caption over the component, a column wide.
/// The ribbon's pieces in each state: a tab open, plain and hovered; a button plain, hovered, focused,
/// lit, greyed, and in one row.
fn ribbon(ui: &mut Ui) {
    use crate::ribbon::{RibbonButton, RibbonTab};
    ui.horizontal(|ui| {
        for (i, (label, on, look)) in [
            (crate::i18n::t(ui.ctx(), "Schematic"), true, Look::Auto),
            (crate::i18n::t(ui.ctx(), "Pages"), false, Look::Auto),
            (crate::i18n::t(ui.ctx(), "Check"), false, Look::Hover),
        ]
        .into_iter()
        .enumerate()
        {
            let tab = RibbonTab::new(label, on).look(look);
            let (r, _) = ui.allocate_exact_size(vec2(tab.width(ui), crate::tokens::size::CONTROL_SMALL), Sense::hover());
            tab.show_at(ui, r, ui.scope_id().with(("showcase.tab", i)));
        }
    });
    ui.horizontal(|ui| {
        let w = crate::i18n::t(ui.ctx(), "Wire");
        let buttons = [
            RibbonButton::new(Icon::WireBend, w).key(Some("W")),
            RibbonButton::new(Icon::WireBend, w).key(Some("W")).look(Look::Hover),
            RibbonButton::new(Icon::WireBend, w).key(Some("W")).look(Look::Focus),
            RibbonButton::new(Icon::WireBend, w).key(Some("W")).on(true),
            RibbonButton::new(Icon::Mirror, crate::i18n::t(ui.ctx(), "Mirror Y")).enabled(false),
            RibbonButton::new(Icon::Rotate, crate::i18n::t(ui.ctx(), "Rotate")).key(Some("R")).one_row(true),
        ];
        for (i, b) in buttons.into_iter().enumerate() {
            let h = if i == 5 { 32.0 } else { 56.0 };
            let (r, _) = ui.allocate_exact_size(vec2(b.width(ui), h), Sense::hover());
            b.show_at(ui, r, ui.scope_id().with(("showcase.button", i)));
        }
    });
}

fn cell(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.allocate_ui(vec2(COLUMN, crate::tokens::size::CONTROL), |ui| {
        ui.set_width(COLUMN);
        add(ui);
    });
}

/// A component table column's width: an inspector value column.
const COLUMN: f32 = crate::tokens::size::LABEL_COLUMN * 2.0;

/// The value components (`crate::control`, `crate::panel`), each in every state:
/// the gallery the style guide's screenshots come from.
pub fn components(ui: &mut Ui, state: &mut Showcase) {
    use crate::control::{Decor, Select, TextEntry, Toggle, ValueBox, link, read_text};
    heading(ui, crate::i18n::t(ui.ctx(), "Value components"));
    caption(
        ui,
        crate::i18n::t(
            ui.ctx(),
            "Anything the person can change looks editable at a glance; a value read from the drawing never looks like an input.",
        ),
    );
    ui.horizontal(|ui| {
        ui.add_space(crate::tokens::size::LABEL_COLUMN);
        for s in STATES {
            cell(ui, |ui| caption(ui, s));
        }
    });
    let looks = [Look::Auto, Look::Hover, Look::Focus];
    let line = |ui: &mut Ui, name: &str, each: &mut dyn FnMut(&mut Ui, usize)| {
        ui.horizontal(|ui| {
            crate::panel::label(ui, name);
            for i in 0..STATES.len() {
                cell(ui, |ui| each(ui, i));
            }
        });
    };
    let swatch = Some(ecad_model::palette::wire::WireColors::one(ecad_model::palette::sheet::PAPER.ink));
    line(ui, crate::i18n::t(ui.ctx(), "Text entry"), &mut |ui, i| {
        let mut t = if i == 5 { String::new() } else { state.text.clone() };
        let e = TextEntry::new(&mut t, crate::i18n::t(ui.ctx(), "Text entry")).hint("auto").bold(true);
        match i {
            0..=2 => {
                let e = e.look(looks.get(i).copied().unwrap_or_default());
                if i == 0 {
                    TextEntry::new(&mut state.text, crate::i18n::t(ui.ctx(), "Text entry")).hint("auto").bold(true).show(ui);
                } else {
                    e.show(ui);
                }
            }
            3 => {
                e.read_only(true).show(ui);
            }
            4 => {
                ui.add_enabled_ui(false, |ui| e.show(ui));
            }
            _ => {
                e.placeholder(crate::i18n::t(ui.ctx(), "Not set")).show(ui);
            }
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Number + unit"), &mut |ui, i| {
        let mut t = if i == 5 { String::new() } else { state.number.clone() };
        let e =
            TextEntry::new(&mut t, crate::i18n::t(ui.ctx(), "Number with unit")).number("mm\u{b2}").hint(crate::i18n::t(ui.ctx(), "from wire type"));
        match i {
            0 => {
                TextEntry::new(&mut state.number, crate::i18n::t(ui.ctx(), "Number with unit"))
                    .number("mm\u{b2}")
                    .hint(crate::i18n::t(ui.ctx(), "from wire type"))
                    .show(ui);
            }
            1 | 2 => {
                e.look(looks.get(i).copied().unwrap_or_default()).show(ui);
            }
            3 => {
                e.read_only(true).show(ui);
            }
            4 => {
                ui.add_enabled_ui(false, |ui| e.show(ui));
            }
            _ => {
                e.show(ui);
            }
        }
    });
    let options = [crate::i18n::t(ui.ctx(), "Power L / N"), crate::i18n::t(ui.ctx(), "Control 24 V"), "PE"];
    let selector = crate::i18n::t(ui.ctx(), "Selector");
    let choose = crate::i18n::t(ui.ctx(), "Choose…");
    line(ui, selector, &mut |ui, i| {
        let mut k = if i == 5 { usize::MAX } else { state.wire_type };
        fn sel<'a>(k: &'a mut usize, options: &'a [&'a str], label: &'a str, placeholder: &'a str) -> Select<'a> {
            Select::new(k, options, label).placeholder(placeholder)
        }
        match i {
            0 => {
                Select::new(&mut state.wire_type, &options, crate::i18n::t(ui.ctx(), "Selector")).show(ui);
            }
            1 | 2 => {
                sel(&mut k, &options, selector, choose).look(looks.get(i).copied().unwrap_or_default()).show(ui);
            }
            3 => {
                sel(&mut k, &options, selector, choose).read_only(true).show(ui);
            }
            4 => {
                ui.add_enabled_ui(false, |ui| sel(&mut k, &options, selector, choose).show(ui));
            }
            _ => {
                sel(&mut k, &options, selector, choose).show(ui);
            }
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Colour"), &mut |ui, i| {
        let text = if i == 5 { "" } else { "BK" };
        let d = Decor { hint: crate::i18n::t(ui.ctx(), "from wire type"), swatch: if i == 5 { None } else { swatch }, ..Decor::default() };
        match i {
            3 => {
                read_text(ui, text, d, crate::i18n::t(ui.ctx(), "Colour"));
            }
            4 => {
                ui.add_enabled_ui(false, |ui| ValueBox::new(text, crate::i18n::t(ui.ctx(), "Colour")).decor(d).show(ui));
            }
            _ => {
                ValueBox::new(text, crate::i18n::t(ui.ctx(), "Colour")).decor(d).look(looks.get(i).copied().unwrap_or_default()).show(ui);
            }
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Value + hint"), &mut |ui, i| {
        let text = if i == 5 { "" } else { "L2" };
        let d = Decor { hint: crate::i18n::t(ui.ctx(), "from the drawing"), ..Decor::default() };
        match i {
            3 => {
                read_text(ui, text, d, crate::i18n::t(ui.ctx(), "Value with hint"));
            }
            4 => {
                ui.add_enabled_ui(false, |ui| ValueBox::new(text, crate::i18n::t(ui.ctx(), "Value with hint")).decor(d).show(ui));
            }
            _ => {
                ValueBox::new(text, crate::i18n::t(ui.ctx(), "Value with hint")).decor(d).look(looks.get(i).copied().unwrap_or_default()).show(ui);
            }
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Read value"), &mut |ui, i| {
        let text = if i == 5 { "" } else { "-K01:4 \u{b7} 2/C1" };
        read_text(ui, text, Decor::default(), crate::i18n::t(ui.ctx(), "Read value"));
    });
    line(ui, crate::i18n::t(ui.ctx(), "Toggle"), &mut |ui, i| {
        let mut on = i != 5 && state.chip;
        let t = Toggle::new(&mut on, crate::i18n::t(ui.ctx(), "Toggle"));
        match i {
            0 => {
                Toggle::new(&mut state.chip, crate::i18n::t(ui.ctx(), "Toggle")).show(ui);
            }
            1 | 2 => {
                t.look(looks.get(i).copied().unwrap_or_default()).show(ui);
            }
            3 => {
                t.read_only(true).show(ui);
            }
            4 => {
                ui.add_enabled_ui(false, |ui| t.show(ui));
            }
            _ => {
                t.show(ui);
            }
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Slider"), &mut |ui, i| {
        let name = crate::i18n::t(ui.ctx(), "Slider");
        let mut at = [5.0, 2.5, 25.0, 12.0].get(i).copied().unwrap_or(10.0);
        ui.add_enabled_ui(i != 4, |ui| crate::control::slider(ui, &mut at, (2.5, 25.0), name, crate::tokens::size::LABEL_COLUMN));
    });
    line(ui, crate::i18n::t(ui.ctx(), "Segmented"), &mut |ui, i| {
        let items = [crate::i18n::t(ui.ctx(), "Datasheet"), crate::i18n::t(ui.ctx(), "Table"), crate::i18n::t(ui.ctx(), "Manual")];
        let mut k = if i == 5 { usize::MAX } else { state.basis };
        match i {
            0 => {
                ui.add(Segmented::new(&mut state.basis, &items));
            }
            1 => {
                ui.add(Segmented::new(&mut k, &items).look(1, Look::Hover));
            }
            2 => {
                ui.add(Segmented::new(&mut k, &items).look(1, Look::Focus));
            }
            3 => {
                ui.add(Segmented::new(&mut k, &items).read_only(true));
            }
            4 => {
                ui.add_enabled_ui(false, |ui| ui.add(Segmented::new(&mut k, &items)));
            }
            _ => {
                ui.add(Segmented::new(&mut k, &items).icons(&[Some(Icon::Sun), Some(Icon::Moon)]));
            }
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Link"), &mut |ui, i| {
        if i == 0 || i == 1 {
            link(ui, "\u{2192} 2/C1");
        }
    });
    line(ui, crate::i18n::t(ui.ctx(), "Status pill"), &mut |ui, i| {
        let (tone, words) = match i {
            0 => (Tone::Ok, crate::i18n::t(ui.ctx(), "No checks on L2-03")),
            1 => (Tone::Warning, crate::i18n::t(ui.ctx(), "1 warning")),
            2 => (Tone::Error, crate::i18n::t(ui.ctx(), "1 error")),
            _ => return,
        };
        crate::panel::status_pill(ui, tone, words, words);
    });
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Status marks"));
        for m in crate::prim::Mark::ALL {
            let ink = match m {
                crate::prim::Mark::Slash => crate::SHELL.text_3,
                crate::prim::Mark::Ring => crate::SHELL.accent_text,
                crate::prim::Mark::Dot | crate::prim::Mark::DotInRing | crate::prim::Mark::Dots | crate::prim::Mark::Bars => crate::SHELL.ok,
                crate::prim::Mark::Alert => crate::SHELL.warning,
            };
            crate::panel::state_pill(ui, m, ink, m.name(), m.name());
        }
    });
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Choice cards"));
        ui.vertical(|ui| {
            ui.set_width(3.0 * crate::prim::CARD_MIN + 2.0 * crate::tokens::space::M);
            let cards = [
                crate::prim::ChoiceCard {
                    title: crate::i18n::t(ui.ctx(), "Off"),
                    line: crate::i18n::t(ui.ctx(), "Nothing happens."),
                    name: "showcase.card.off",
                },
                crate::prim::ChoiceCard {
                    title: crate::i18n::t(ui.ctx(), "Some"),
                    line: crate::i18n::t(ui.ctx(), "A little happens."),
                    name: "showcase.card.some",
                },
                crate::prim::ChoiceCard {
                    title: crate::i18n::t(ui.ctx(), "All"),
                    line: crate::i18n::t(ui.ctx(), "Everything happens."),
                    name: "showcase.card.all",
                },
            ];
            if let Some(i) = crate::prim::choice_cards(ui, state.radio, &cards, None) {
                state.radio = i;
            }
            let _ = crate::prim::choice_cards(ui, 1, &cards, Some(crate::i18n::t(ui.ctx(), "not now")));
        });
    });
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Switch row"));
        ui.vertical(|ui| {
            ui.set_width(2.0 * crate::prim::CARD_MIN);
            let id = egui::Id::unique("showcase.switch_row");
            let mut on = ui.ctx().data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
            crate::control::switch_row(ui, &mut on, crate::i18n::t(ui.ctx(), "A switch with its words after it, which wrap"), true);
            ui.ctx().data_mut(|d| d.insert_temp(id, on));
        });
    });
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Popover"));
        let b = ui.add(Button::new(crate::i18n::t(ui.ctx(), "Open the popover")).small());
        let id = egui::Id::unique("showcase.popover");
        if b.clicked() {
            crate::popover::toggle(ui.ctx(), id);
        }
        crate::popover::Popover::new(id, &b).show(ui.ctx(), |ui, focus| {
            caption(ui, crate::i18n::t(ui.ctx(), "A small panel under its control; Esc closes it."));
            let r = ui.add(Button::new(crate::i18n::t(ui.ctx(), "First")).small());
            focus.add(&r);
            let r = ui.add(Button::new(crate::i18n::t(ui.ctx(), "Second")).small());
            focus.add(&r);
        });
    });
    line(ui, crate::i18n::t(ui.ctx(), "Buttons"), &mut |ui, i| {
        let (label, kind) = match i {
            0 => (crate::i18n::t(ui.ctx(), "Primary"), Kind::Primary),
            1 => (crate::i18n::t(ui.ctx(), "Secondary"), Kind::Secondary),
            2 => (crate::i18n::t(ui.ctx(), "Quiet"), Kind::Quiet),
            3 => (crate::i18n::t(ui.ctx(), "Danger"), Kind::Danger),
            4 => {
                ui.add(Button::new(crate::i18n::t(ui.ctx(), "Disabled")).disabled(crate::i18n::t(ui.ctx(), "not yet")));
                return;
            }
            _ => return,
        };
        ui.add(Button::new(label).kind(kind).small());
    });
    // Shared pieces: several lines of text, a table's colour and toggle cells, and the
    // splitter between two stacked regions.
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Text area"));
        let mut rows = crate::i18n::t(ui.ctx(), "Several lines\ntyped here").to_string();
        ui.allocate_ui(vec2(space::XXL * 12.0, 0.0), |ui| {
            crate::control::TextArea::new(&mut rows, crate::i18n::t(ui.ctx(), "Text area")).rows(3).show(ui)
        });
    });
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Table cells"));
        for cell in [
            crate::table::Cell::Colour(vec![ecad_model::palette::sheet::PAPER.ink], "BK".into()),
            crate::table::Cell::Colour([Some(PE.solid), PE.dashes].into_iter().flatten().collect(), "GNYE".into()),
            crate::table::Cell::Toggle(false),
            crate::table::Cell::Toggle(true),
            // A tick in a table (a channel's Not used).
            crate::table::Cell::Check(false),
            crate::table::Cell::Check(true),
            crate::table::Cell::Tree { depth: 1, open: Some(true), text: "-G01".into(), set: false },
            crate::table::Cell::Tree { depth: 1, open: Some(false), text: "+CP1".into(), set: true },
            crate::table::Cell::Meter { value: 0.31, mark: 0.8 },
            crate::table::Cell::Meter { value: 0.86, mark: 0.8 },
            crate::table::Cell::Meter { value: 1.06, mark: 0.8 },
            // A strip's terminals: the first (rail above), a PE one, a level of a multi-level position.
            crate::table::Cell::Terminal(crate::table::TerminalCell { label: "1".into(), first: true, editable: true, ..Default::default() }),
            crate::table::Cell::Terminal(crate::table::TerminalCell {
                label: "PE".into(),
                pe: PE.dashes.map(|dashes| (PE.solid, dashes)),
                ..Default::default()
            }),
            crate::table::Cell::Terminal(crate::table::TerminalCell {
                label: "1.L".into(),
                level: Some("1.1".into()),
                joins_next: true,
                ..Default::default()
            }),
        ] {
            let (r, _) = ui.allocate_exact_size(vec2(space::XXL * 3.0, crate::tokens::size::CONTROL), Sense::hover());
            let _ = crate::table::cells::draw(ui, r, &cell, crate::table::Align::Left, false);
        }
    });
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Splitter"));
        ui.allocate_ui(vec2(space::XXL * 12.0, crate::tokens::size::CONTROL), |ui| {
            crate::splitter::horizontal(ui, crate::i18n::t(ui.ctx(), "Splitter"))
        });
    });
    // A table's group strip: the picker over it, then the tiles (a drawn one selected, one with more marks
    // than it shows, one not drawn yet, a free place), between the paging arrows.
    {
        use crate::table::strip::{self, Arrows, GoKind, Mark, Pick, Tile};
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Group strip"));
        let arrows = Arrows { earlier: crate::i18n::t(ui.ctx(), "Earlier"), later: crate::i18n::t(ui.ctx(), "Later") };
        let picks = [
            Pick { name: "pick.1".into(), title: "-N01".into(), kind: "CPU".into(), line: "+CAB1 \u{b7} 192.168.1.10".into() },
            Pick { name: "pick.2".into(), title: "-A20".into(), kind: "IM".into(), line: "+FIELD".into() },
        ];
        let add = Pick { name: "pick.add".into(), title: crate::i18n::t(ui.ctx(), "Add").to_string(), ..Pick::default() };
        let _ = strip::picker(ui, egui::Id::unique("ecad.showcase.picker"), &picks, Some(0), &add, true, arrows, &mut |_, _| {});
        ui.add_space(space::S);
        let (go_to, make) = (crate::i18n::t(ui.ctx(), "Go to its page").to_string(), crate::i18n::t(ui.ctx(), "Add to project").to_string());
        let tile = |name: &str, head: &str, title: &str, line: &str, kind: &str, marks: Vec<Mark>, go: Option<GoKind>| Tile {
            go_tip: match go {
                Some(GoKind::GoTo) => go_to.clone(),
                Some(GoKind::Make) => make.clone(),
                None => String::new(),
            },
            name: name.into(),
            head: head.into(),
            title: title.into(),
            lines: if line.is_empty() { Vec::new() } else { vec![line.into()] },
            kind: kind.into(),
            marks,
            mark_name: format!("{name}.mark."),
            go: go.map(|k| (name.to_string(), k)),
            go_enabled: true,
            dashed: title.is_empty(),
            ..Tile::default()
        };
        let mut used = vec![Mark::On; 9];
        used.extend([Mark::Soft, Mark::Alert]);
        used.extend(vec![Mark::Off; 5]);
        let tiles = [
            tile(
                "tile.1",
                crate::i18n::t(ui.ctx(), "Slot 1"),
                "-N01S01",
                crate::i18n::t(ui.ctx(), "Outputs"),
                crate::i18n::t(ui.ctx(), "16 outputs, relay"),
                used,
                Some(GoKind::GoTo),
            ),
            tile(
                "tile.2",
                crate::i18n::t(ui.ctx(), "Slot 2"),
                "-N01S02",
                crate::i18n::t(ui.ctx(), "Inputs"),
                crate::i18n::t(ui.ctx(), "32 inputs, 24 V"),
                vec![Mark::Off; 32],
                Some(GoKind::Make),
            ),
            tile("tile.3", crate::i18n::t(ui.ctx(), "Slot 3"), "", "", "", Vec::new(), None),
        ];
        let _ = strip::show(ui, egui::Id::unique("ecad.showcase.strip"), &tiles, Some(0), 1, arrows, &mut |_, _| {});
    }
    ui.add_space(space::M);
    // The pager of a list too long for its room, and the work-in-progress watermark over what has no data yet.
    ui.horizontal(|ui| {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Pager"));
        let id = egui::Id::unique("ecad.showcase.pager");
        let mut page: usize = ui.data(|d| d.get_temp(id)).unwrap_or(0);
        let range = format!("{}\u{2013}{} of 48", page * 10 + 1, (page * 10 + 10).min(48));
        let (prev, next) = (crate::i18n::t(ui.ctx(), "\u{2039} Prev"), crate::i18n::t(ui.ctx(), "Next \u{203a}"));
        if crate::panel::pager(ui, &mut page, 5, prev, next, &range) {
            ui.data_mut(|d| d.insert_temp(id, page));
        }
    });
    {
        crate::panel::label(ui, crate::i18n::t(ui.ctx(), "Work in progress"));
        let (r, _) = ui.allocate_exact_size(vec2(space::XXL * 12.0, space::XXL * 3.0), Sense::hover());
        ui.painter().rect_stroke(
            r,
            crate::style::corner(crate::tokens::radius::CHIP),
            egui::Stroke::new(crate::tokens::line::HAIRLINE_PX, crate::color(crate::SHELL.line)),
            egui::StrokeKind::Inside,
        );
        crate::panel::wip_watermark(ui, r, "WIP", crate::i18n::t(ui.ctx(), "Work in progress"));
    }
    ui.add_space(space::M);
    let mut open = true;
    let _ = crate::panel::section_header(ui, open, crate::i18n::t(ui.ctx(), "Section header"), "18.8 A \u{2265} 4 A");
    open = !open;
    let _ = crate::panel::section_header(ui, open, crate::i18n::t(ui.ctx(), "Folded section"), "2/D1");
    round_two(ui, state);
}

/// The kit's pieces: section header, property grid, list rows, text styles,
/// checkbox, radio, search field, in-place field, code view and a dialog's footer, each in its states.
fn round_two(ui: &mut Ui, state: &mut Showcase) {
    use crate::prim::{Checkbox, ListRow, PropertyGrid, Radio, SearchField, SectionHeader};
    heading(ui, crate::i18n::t(ui.ctx(), "Shared pieces (round 2)"));
    let mut folded = false;
    SectionHeader::new(&mut state.open, crate::i18n::t(ui.ctx(), "Folding section")).summary(crate::i18n::t(ui.ctx(), "3 rows")).show(ui);
    SectionHeader::new(&mut folded, crate::i18n::t(ui.ctx(), "Folding section, folded")).summary("2/D1").show(ui);
    ui.add_space(space::S);
    let mut name = crate::i18n::t(ui.ctx(), "Spare cores").to_string();
    let property_row = crate::i18n::t(ui.ctx(), "Property row");
    let read_row = crate::i18n::t(ui.ctx(), "Read row");
    PropertyGrid::new().show(ui, |g| {
        g.row(property_row, |ui| crate::control::TextEntry::new(&mut name, property_row).width(COLUMN).show(ui));
        g.row(read_row, |ui| crate::control::read_text(ui, "-W12 \u{b7} 2/C1", crate::control::Decor::default(), read_row));
    });
    ui.add_space(space::S);
    ui.allocate_ui(vec2(COLUMN * 2.0, 0.0), |ui| {
        ListRow::new(crate::i18n::t(ui.ctx(), "List row, plain")).show(ui);
        ListRow::new(crate::i18n::t(ui.ctx(), "List row, hovered")).look(Look::Hover).show(ui);
        ListRow::new(crate::i18n::t(ui.ctx(), "List row, selected")).selected(true).show_with(ui, |ui| {
            crate::prim::caption(ui, crate::i18n::t(ui.ctx(), "page 4"));
        });
        ListRow::new(crate::i18n::t(ui.ctx(), "List row, dim (archived)")).dim(true).show(ui);
    });
    ui.add_space(space::S);
    let line = |ui: &mut Ui, name: &str, add: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            crate::panel::label(ui, name);
            add(ui);
        });
    };
    line(ui, crate::i18n::t(ui.ctx(), "Text"), &mut |ui| {
        crate::prim::heading(ui, crate::i18n::t(ui.ctx(), "Heading"));
        crate::prim::body(ui, crate::i18n::t(ui.ctx(), "Body"), false);
        crate::prim::body(ui, crate::i18n::t(ui.ctx(), "Secondary"), true);
        crate::prim::caption(ui, "CAPTION");
    });
    line(ui, crate::i18n::t(ui.ctx(), "Notes"), &mut |ui| {
        crate::prim::note(ui, crate::i18n::t(ui.ctx(), "A note"), Tone::Neutral);
        crate::prim::note(ui, crate::i18n::t(ui.ctx(), "A warning"), Tone::Warning);
        crate::prim::note(ui, crate::i18n::t(ui.ctx(), "An error"), Tone::Error);
    });
    line(ui, crate::i18n::t(ui.ctx(), "Checkbox"), &mut |ui| {
        Checkbox::new(&mut state.checked, crate::i18n::t(ui.ctx(), "Live")).show(ui);
        let (mut on, mut off) = (true, false);
        Checkbox::new(&mut off, crate::i18n::t(ui.ctx(), "Hover")).look(Look::Hover).show(ui);
        Checkbox::new(&mut on, crate::i18n::t(ui.ctx(), "Focus")).look(Look::Focus).show(ui);
        ui.add_enabled_ui(false, |ui| Checkbox::new(&mut on, crate::i18n::t(ui.ctx(), "Disabled")).show(ui));
    });
    line(ui, crate::i18n::t(ui.ctx(), "Radio"), &mut |ui| {
        for (i, label) in [crate::i18n::t(ui.ctx(), "Keep main"), crate::i18n::t(ui.ctx(), "Keep branch")].into_iter().enumerate() {
            if Radio::new(state.radio == i, label).show(ui).clicked() {
                state.radio = i;
            }
        }
        Radio::new(false, crate::i18n::t(ui.ctx(), "Hover")).look(Look::Hover).show(ui);
        ui.add_enabled_ui(false, |ui| Radio::new(true, crate::i18n::t(ui.ctx(), "Disabled")).show(ui));
    });
    line(ui, crate::i18n::t(ui.ctx(), "Search field"), &mut |ui| {
        SearchField::new(&mut state.search, crate::i18n::t(ui.ctx(), "Search field"))
            .placeholder(crate::i18n::t(ui.ctx(), "Search pages"))
            .width(COLUMN)
            .show(ui);
        let mut t = "K01".to_string();
        SearchField::new(&mut t, crate::i18n::t(ui.ctx(), "Search field, focused")).width(COLUMN).look(Look::Focus).show(ui);
    });
    line(ui, crate::i18n::t(ui.ctx(), "In-place field"), &mut |ui| {
        let size = vec2(COLUMN, crate::tokens::size::ROW_LIST);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        crate::control::InPlace::new(&mut state.in_place, egui::Id::unique("ecad.showcase.in_place"), crate::i18n::t(ui.ctx(), "In-place field"))
            .take_focus(false)
            .show(ui, rect);
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let mut taken = crate::i18n::t(ui.ctx(), "Cover sheet").to_string();
        crate::control::InPlace::new(
            &mut taken,
            egui::Id::unique("ecad.showcase.in_place.refused"),
            crate::i18n::t(ui.ctx(), "In-place field, refused"),
        )
        .take_focus(false)
        .refused(true)
        .show(ui, rect);
    });
    line(ui, crate::i18n::t(ui.ctx(), "Tree pick"), &mut |ui| {
        let item = |depth: u16, above: &str, tag: &str, note: &str| crate::control::TreeItem {
            depth,
            above: above.into(),
            tag: tag.into(),
            note: note.into(),
        };
        let items = [
            item(0, "", "+CP1", crate::i18n::t(ui.ctx(), "Control panel")),
            item(1, "+CP1", "+R1", crate::i18n::t(ui.ctx(), "Rail 1")),
            item(0, "", "+FIELD", crate::i18n::t(ui.ctx(), "Field")),
        ];
        ui.vertical(|ui| {
            crate::control::TreePick::new(&items, "+CP1", crate::i18n::t(ui.ctx(), "Tree pick"))
                .placeholder(crate::i18n::t(ui.ctx(), "Find a location"))
                .show(ui);
        });
    });
    line(ui, crate::i18n::t(ui.ctx(), "Code view"), &mut |ui| {
        ui.allocate_ui(vec2(COLUMN * 2.0, 0.0), |ui| {
            crate::control::code_view(ui, "wire {\"points\": [[0, 0], [40, 0]]}", crate::i18n::t(ui.ctx(), "Code view"), Some(1))
        });
    });
    line(ui, crate::i18n::t(ui.ctx(), "Dialog footer"), &mut |ui| {
        let size = vec2(COLUMN, crate::tokens::size::CONTROL);
        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::dialog::action(ui, "Merge", Kind::Primary, "Dialog primary", None);
            crate::dialog::action(ui, "Cancel", Kind::Secondary, "Dialog secondary", None);
        });
        ui.allocate_ui_with_layout(size, egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::dialog::action(ui, "Delete", Kind::Danger, "Dialog danger", None);
            crate::dialog::action(ui, "Cancel", Kind::Secondary, "Dialog cancel", None);
        });
    });
}
