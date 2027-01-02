//! The primitives: each primitive in each state is found by
//! its label; a disabled button reports its reason; a field shows the 2 px `accent_text` focus
//! ring; `read_value` has no frame and is clickable.

use ecad_widgets::color;
use ecad_widgets::prim::{
    Button, Chip, Field, FieldKind, IconButton, Kind, Look, RowKind, RowSpec, Segmented, Tone, badge, keycap, pill, provisional, read_value, row,
};
use ecad_widgets::showcase::{self, Showcase};
use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT, Queryable};
use {ecad_widgets::tokens::DARK, ecad_widgets::tokens::Icon, ecad_widgets::tokens::line};

use crate::common::{harness, strokes_in};

/// Every primitive of the showcase, in every state it draws, is found by its accessible label
/// (and role where it has one that matters).
#[test]
fn every_primitive_in_every_state_is_found_by_its_label() {
    let h = harness(|ui, s: &mut Showcase| showcase::show(ui, s), Showcase::default());
    for kind in ["Primary", "Secondary", "Danger", "Quiet"] {
        for state in ["normal", "hover", "pressed", "focus", "disabled"] {
            let label = format!("{kind} {state}");
            let node = h.get_by_role_and_label(Role::Button, &label);
            assert_eq!(node.accesskit_node().is_disabled(), state == "disabled", "{label}");
        }
    }
    for icon in Icon::ALL {
        // Some names are words other buttons use too (Delete).
        assert!(h.query_all_by_role_and_label(Role::Button, icon.name()).next().is_some(), "{}", icon.name());
    }
    assert_eq!(h.get_by_label("Wire tool").accesskit_node().toggled().map(|t| t == Toggled::True), Some(true));
    assert!(h.get_by_label("Box tool").accesskit_node().is_disabled());
    for tone in Tone::ALL {
        let label = format!("Pill {}", tone.name());
        let node = h.get_by_label(&label);
        assert_eq!(node.accesskit_node().description().as_deref(), Some(tone.name()));
    }
    // (The table's terminal cells in the gallery read "1" and "2" too: the badges are the labels.)
    for label in ["1", "2"] {
        h.get_by_role_and_label(Role::Label, label);
    }
    for label in ["6", "IEC", "project", "Ctrl+K", "Alt+Left", "Esc"] {
        h.get_by_label(label);
    }
    for label in ["Chip", "Chip hover", "Chip selected", "Closable", "Remove Closable"] {
        h.get_by_role_and_label(Role::Button, label);
    }
    for label in ["Field text", "Field focused", "Field invalid", "Field read-only", "Field search", "Field number"] {
        h.get_by_role_and_label(Role::TextInput, label);
    }
    for (i, label) in ["Draw", "Lists", "Library", "Publish"].into_iter().enumerate() {
        let node = h.get_by_role_and_label(Role::RadioButton, label);
        assert_eq!(node.accesskit_node().toggled().map(|t| t == Toggled::True), Some(i == 0), "{label}");
    }
    for label in ["Group row", "List row", "List row hover", "List row selected", "Table row changed", "Table row"] {
        let node = h.get_by_role_and_label(Role::Row, label);
        assert_eq!(node.accesskit_node().toggled().map(|t| t == Toggled::True), Some(label == "List row selected"), "{label}");
    }
    h.get_by_role_and_label(Role::Link, "/3.4 (page 3, column 4)");
    assert_eq!(h.get_by_label("-K?1").accesskit_node().description().as_deref(), Some("provisional"));
    assert!(h.get_by_label("Field read-only").accesskit_node().is_disabled(), "read-only is not editable");
    // The status marks (each in a state pill, named and described by its shape), the choice
    // cards (a radio group, one checked) and the popover's opening button.
    for m in ecad_widgets::prim::Mark::ALL {
        assert_eq!(h.get_by_label(m.name()).accesskit_node().description().as_deref(), Some(m.name()));
    }
    let off = h.query_all_by_role_and_label(Role::RadioButton, "Off: Nothing happens.").count();
    assert_eq!(off, 2, "the cards, enabled and disabled");
    h.get_by_role_and_label(Role::Button, "Open the popover");
}

#[derive(Default)]
struct Clicks {
    enabled: u32,
    disabled: u32,
}

/// A disabled button reports its reason (accessible description, and a tooltip on hover) and
/// takes no click; an enabled one does.
#[test]
fn a_disabled_button_reports_its_reason() {
    const WHY: &str = "Nothing changed since revision B";
    let mut h = harness(
        |ui, c: &mut Clicks| {
            if ui.add(Button::new("Save").kind(Kind::Primary)).clicked() {
                c.enabled += 1;
            }
            if ui.add(Button::new("Release").disabled(WHY)).clicked() {
                c.disabled += 1;
            }
        },
        Clicks::default(),
    );
    let release = h.get_by_role_and_label(Role::Button, "Release");
    assert!(release.accesskit_node().is_disabled());
    assert_eq!(release.accesskit_node().description().as_deref(), Some(WHY));
    release.click();
    h.get_by_label("Save").click();
    h.run();
    assert_eq!((h.state().enabled, h.state().disabled), (1, 0));
    h.get_by_label("Release").hover();
    h.run();
    assert!(h.query_by_label(WHY).is_some(), "the reason is shown on hover");
}

/// A focused field draws the 2 px `accent_text` ring; unfocused, it does not.
#[test]
fn a_focused_field_shows_the_focus_ring() {
    let ring = color(DARK.accent_text);
    let mut h = harness(|ui, text: &mut String| drop(Field::new(text, FieldKind::Text, "Tag").show(ui)), String::from("-K01"));
    assert!(!strokes_in(&h, ring).contains(&line::FOCUS_RING_PX), "no ring before focus");
    h.get_by_label("Tag").focus();
    h.run();
    assert!(strokes_in(&h, ring).contains(&line::FOCUS_RING_PX), "a 2 px accent_text ring while focused");
    h.get_by_label("Tag").type_text("A");
    h.run();
    assert_eq!(h.state(), "-K01A");
}

/// A number field that does not hold a number is invalid: an error line, and the message as its
/// description; a given message marks any field invalid.
#[test]
fn an_invalid_field_says_why() {
    let mut h = harness(
        |ui, s: &mut (String, String)| {
            Field::new(&mut s.0, FieldKind::Number, "Height").show(ui);
            Field::new(&mut s.1, FieldKind::Text, "Tag").invalid("Tag already used").show(ui);
        },
        ("2,5".to_string(), "-K01".to_string()),
    );
    let error = color(DARK.error);
    assert_eq!(strokes_in(&h, error).iter().filter(|w| **w == line::FOCUS_RING_PX).count(), 2);
    assert_eq!(h.get_by_label("Height").accesskit_node().description().as_deref(), Some("Not a number"));
    assert_eq!(h.get_by_label("Tag").accesskit_node().description().as_deref(), Some("Tag already used"));
    h.state_mut().0 = "2.5".into();
    h.run();
    assert_eq!(h.get_by_label("Height").accesskit_node().description(), None);
}

/// `read_value` draws text only (no frame: no rectangle, no stroke) and is a clickable go-to.
#[test]
fn read_value_has_no_frame_and_is_clickable() {
    let mut h = harness(
        |ui, s: &mut (u32, egui::Rect)| {
            // Room around it, so the harness's own panel ground is not taken for its box.
            ui.allocate_space(egui::vec2(400.0, 100.0));
            let r = read_value(ui, "-K01 (page 3)");
            s.1 = r.rect;
            if r.clicked() {
                s.0 += 1;
            }
        },
        (0u32, egui::Rect::NOTHING),
    );
    let at = h.state().1;
    let boxes = h
        .output()
        .shapes
        .iter()
        .filter(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.rect.intersects(at) && r.rect.area() < 10.0 * at.area()))
        .count();
    assert_eq!(boxes, 0, "a read value has no box");
    h.get_by_role_and_label(Role::Link, "-K01 (page 3)").click();
    h.run();
    assert_eq!(h.state().0, 1);
}

/// The segmented control changes its selection on a click; the chip's close button reports.
#[test]
fn segmented_and_chip_report_what_happened() {
    #[derive(Default)]
    struct S {
        selected: usize,
        changed: u32,
        closed: u32,
    }
    let mut h = harness(
        |ui, s: &mut S| {
            let items = ["Draw", "Lists"];
            if ui.add(Segmented::new(&mut s.selected, &items)).changed() {
                s.changed += 1;
            }
            if Chip::new("+CAB1").closable().show(ui).closed {
                s.closed += 1;
            }
        },
        S::default(),
    );
    h.get_by_role_and_label(Role::RadioButton, "Lists").click();
    h.run();
    h.get_by_label("Remove +CAB1").click();
    h.run();
    assert_eq!((h.state().selected, h.state().changed, h.state().closed), (1, 1, 1));
    assert_eq!(h.get_by_label("Lists").accesskit_node().toggled().map(|t| t == Toggled::True), Some(true));
}

/// The primitives outside the showcase's fixed set: rows by kind, icon buttons, labels.
#[test]
fn primitives_take_their_sizes_from_the_tokens() {
    let h = harness(
        |ui, _: &mut ()| {
            let r = row(ui, RowSpec { kind: RowKind::Group, ..Default::default() }, "Group", |_| ());
            assert_eq!(r.response.rect.height(), ecad_widgets::tokens::size::ROW_GROUP);
            let b = ui.add(Button::new("Ok"));
            assert_eq!(b.rect.height(), ecad_widgets::tokens::size::CONTROL);
            let i = ui.add(IconButton::new(Icon::Wire, "Wire").tool());
            assert_eq!(i.rect.size(), egui::vec2(ecad_widgets::tokens::size::TOOL_BUTTON, ecad_widgets::tokens::size::TOOL_BUTTON));
            let i = ui.add(IconButton::new(Icon::Close, "Close").look(Look::Hover));
            assert_eq!(i.rect.width(), ecad_widgets::tokens::size::ICON_BUTTON);
            pill(ui, "Saved", Tone::Ok);
            badge(ui, 3, Tone::Error);
            keycap(ui, "Ctrl++");
            provisional(ui, "24V-?");
        },
        (),
    );
    h.get_by_label("Ctrl++");
    h.get_by_label("Saved");
}

/// Each text drawn in the last frame: (its text, whether it was cut short with `…`).
fn texts(h: &egui_kittest::Harness<'_, impl Sized>) -> Vec<(String, bool)> {
    fn walk(s: &egui::Shape, out: &mut Vec<(String, bool)>) {
        match s {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            egui::Shape::Text(t) => out.push((t.galley.job.text.clone(), t.galley.elided)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// A section's title is whole in a narrow panel: the summary beside it gives way.
#[test]
fn a_sections_title_comes_before_its_summary() {
    const TITLE: &str = "Articles (nomenclature)";
    const SUMMARY: &str = "Generic · PT-10BAR-4-20MA, and an accessory";
    let mut h = harness(
        |ui, (): &mut ()| {
            ui.set_width(300.0);
            ecad_widgets::panel::section_header(ui, true, TITLE, SUMMARY);
        },
        (),
    );
    h.run();
    let drawn = texts(&h);
    assert!(drawn.contains(&(TITLE.to_string(), false)), "{drawn:?}");
    assert!(drawn.contains(&(SUMMARY.to_string(), true)), "{drawn:?}");
}

/// In a narrow row the value is drawn whole and the hint gives way (cut short), in a read value,
/// a value box and a text entry alike.
#[test]
fn a_long_hint_never_cuts_off_the_value() {
    use ecad_widgets::control::{Decor, TextEntry, ValueBox, read_text};
    const VALUE: &str = "Contactor auxiliary block";
    const HINT: &str = "from the project's standard, set on the device type";
    let mut h = harness(
        |ui, text: &mut String| {
            ui.set_width(300.0);
            let d = Decor { hint: HINT, ..Decor::default() };
            read_text(ui, VALUE, d, "Read");
            ValueBox::new(VALUE, "Box").decor(d).show(ui);
            TextEntry::new(text, "Entry").hint(HINT).width(300.0).show(ui);
        },
        VALUE.to_string(),
    );
    h.run();
    let drawn = texts(&h);
    let values: Vec<_> = drawn.iter().filter(|(t, _)| t == VALUE).collect();
    assert!(values.len() >= 2, "{drawn:?}");
    assert!(values.iter().all(|(_, cut)| !cut), "the value is whole: {drawn:?}");
    let hints: Vec<_> = drawn.iter().filter(|(t, _)| t == HINT).collect();
    assert!(hints.iter().all(|(_, cut)| *cut), "the hint gives way: {drawn:?}");
}

/// A label-column word longer than the column (a German compound) is set smaller and stays on one
/// line instead of breaking inside the word; a label of several words still wraps between them.
#[test]
fn a_long_word_in_the_label_column_does_not_break_inside_itself() {
    fn lines(text: &'static str) -> Vec<String> {
        let mut h = harness(move |ui, _: &mut ()| _ = ecad_widgets::panel::label(ui, text), ());
        h.run();
        let mut out = Vec::new();
        for c in h.output().shapes.iter() {
            if let egui::Shape::Text(t) = &c.shape {
                out.extend(t.galley.rows.iter().map(|r| r.text()));
            }
        }
        out
    }
    assert_eq!(lines("Klemmenleistenplan"), vec!["Klemmenleistenplan".to_string()]);
    let words = lines("Gruppiert und sortiert nach Einbauort");
    assert!(words.len() > 1, "{words:?}");
    assert!(words.iter().all(|l| l.split_whitespace().all(|w| "Gruppiert und sortiert nach Einbauort".split(' ').any(|x| x == w))), "{words:?}");
}

/// A required dialog (a question its footer must answer) draws no close cross and Esc does not close it; a plain
/// dialog has the cross.
#[test]
fn a_required_dialog_has_no_cross_and_esc_does_not_close_it() {
    use ecad_widgets::dialog::{CLOSE, Dialog};
    let mut h = crate::common::harness(
        |ui, closed: &mut (bool, bool)| {
            let required = *closed == (false, true);
            let d = Dialog::new(egui::Id::unique("q"), "Question", "ecad.q").small();
            let d = if required { d.required() } else { d };
            let shown = d.show(ui.ctx(), |ui| ui.label("Answer below"), |ui| ui.button("Yes").clicked());
            closed.0 |= shown.closed;
        },
        (false, false),
    );
    assert!(h.query(egui_kittest::kittest::By::new().predicate(|n| n.author_id() == Some(CLOSE))).is_some(), "a plain dialog has its cross");
    h.state_mut().1 = true;
    h.run();
    h.run();
    assert!(h.query(egui_kittest::kittest::By::new().predicate(|n| n.author_id() == Some(CLOSE))).is_none(), "a required one has none");
    h.key_press(egui::Key::Escape);
    h.run();
    assert!(!h.state().0, "Esc does not close it");
}

/// A tree pick searches its rows: a match keeps the rows it sits under, and a click on a code
/// picks it.
#[test]
fn a_tree_pick_searches_and_picks() {
    use ecad_widgets::control::{TreeItem, TreePick, kept_rows};
    let item = |depth: u16, above: &str, tag: &str, note: &str| TreeItem { depth, above: above.into(), tag: tag.into(), note: note.into() };
    let items = vec![item(0, "", "+CP1", "Control panel"), item(1, "+CP1", "+R1", "Rail 1"), item(0, "", "+FIELD", "Field")];
    assert_eq!(kept_rows(&items, "rail"), [true, true, false], "a match keeps the row it sits under");
    assert_eq!(kept_rows(&items, ""), [true, true, true]);
    let mut h = harness(
        |ui, s: &mut (Vec<TreeItem>, Option<String>)| {
            if let Some(v) = TreePick::new(&s.0, "+CP1", "Location").placeholder("Find a location").show(ui) {
                s.1 = Some(v);
            }
        },
        (items, None),
    );
    h.get_by_label("+FIELD").click();
    h.run();
    assert_eq!(h.state().1.as_deref(), Some("+FIELD"));
}

/// A list whose field takes a value keeps its items while one is typed, and Enter takes the value though an item holds it.
#[test]
fn a_pick_list_that_takes_a_value_never_picks_an_item_for_it() {
    use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
    let item = |n: u32| PickItem { text: format!("2 packs of {n}"), value: format!("packs of {n}"), ..PickItem::default() };
    let list = PickList {
        items: vec![item(5), item(10)],
        own: Some(Own { label: "Your own".into(), ask: "Quantity".into() }),
        find: "Quantity".into(),
        typed: Some("packs of 10".into()),
        ..PickList::default()
    };
    let mut h = harness(
        |ui, s: &mut (PickList, Option<Picked>)| {
            let picked = PickSelect::new(&s.0, "packs of 10", "2 packs of 10", "Order").show(ui).picked;
            s.1 = picked.or(s.1.take());
        },
        (list, None),
    );
    h.get_by_role_and_label(Role::Button, "Order").click();
    h.run_steps(4);
    h.get_by_role_and_label(Role::TextInput, "Quantity").type_text("10");
    h.run_steps(3);
    assert!(h.query_by_label("2 packs of 5").is_some(), "nothing is narrowed");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().1, Some(Picked::Own("10".into())));
}

/// A pick list narrows as it is typed in, is moved along and picked from by the keys, and ends in one of the person's
/// own, asked for by name when nothing is typed; Esc picks nothing.
#[test]
fn a_pick_list_narrows_and_is_picked_from_by_the_keys() {
    use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
    let item = |group: &str, text: &str| PickItem { group: group.into(), text: text.into(), value: text.to_lowercase(), swatch: None, off: None };
    let list = PickList {
        items: vec![item("Current", "4..20 mA"), item("Thermocouples", "Type J"), item("Thermocouples", "Type K")],
        own: Some(Own { label: "Custom".into(), ask: "Its name".into() }),
        find: "Find a signal".into(),
        ..PickList::default()
    };
    assert_eq!(list.kept("thermo k"), [2], "every word typed, of its text or its group");
    let mut h = harness(
        |ui, s: &mut (PickList, Option<Picked>, bool)| {
            let r = PickSelect::new(&s.0, "type j", "Type J", "Signal").author_id("signal").show(ui);
            s.1 = r.picked.or(s.1.take());
            s.2 = r.open;
        },
        (list, None, false),
    );
    let mut picked = |typed: &str, keys: &[egui::Key]| {
        h.state_mut().1 = None;
        h.get_by_role_and_label(Role::Button, "Signal").click();
        h.run_steps(4);
        assert!(h.state().2);
        if !typed.is_empty() {
            h.get_by_role_and_label(Role::TextInput, "Find a signal").type_text(typed);
            h.run_steps(3);
        }
        for k in keys {
            h.key_press(*k);
            h.run_steps(3);
        }
        let still = h.state().2;
        (h.state().1.clone(), still)
    };
    use egui::Key::{ArrowDown, Enter, Escape};
    assert_eq!(picked("", &[ArrowDown, Enter]), (Some(Picked::Item("type k".into())), false), "from the current one down");
    assert_eq!(picked("mA", &[Enter]), (Some(Picked::Item("4..20 ma".into())), false));
    assert_eq!(picked("0..50 mV", &[Enter]), (Some(Picked::Own("0..50 mV".into())), false), "nothing else matches");
    assert_eq!(picked("", &[Escape]), (None, false));
    let (none, open) = picked("", &[ArrowDown, ArrowDown, Enter]);
    assert!(none.is_none() && open, "one of the person's own asks for its name");
    h.get_by_role_and_label(Role::TextInput, "Its name").type_text("Load cell");
    h.run_steps(3);
    h.key_press(Enter);
    h.run_steps(3);
    assert_eq!(h.state().1, Some(Picked::Own("Load cell".into())));
}

/// A list longer than its box opens at the value held and follows the keys; between two keys it stays where the wheel leaves it.
#[test]
fn a_long_pick_list_scrolls_with_the_wheel() {
    use ecad_model::palette::wire::WireColors;
    use ecad_widgets::colour::Mix;
    use ecad_widgets::pick::{PickItem, PickList, PickSelect};
    let items = |swatch: Option<WireColors>| -> Vec<PickItem> {
        (0..200).map(|i| PickItem { text: format!("Row {i}"), value: format!("{i}"), swatch, ..PickItem::default() }).collect()
    };
    let words = PickList { items: items(None), find: "Find".into(), ..PickList::default() };
    let tiles = items(WireColors::of([ecad_widgets::SHELL.text]));
    let mix =
        Mix { bases: tiles.clone(), title: "Other".into(), places: ["First", "Second", "Third"].map(str::to_string).to_vec(), ..Mix::default() };
    let colours = PickList { items: tiles, find: "Find".into(), mix: Some(mix), ..PickList::default() };
    for (kind, list, held) in [("rows", words, "150"), ("colours", colours, "3")] {
        let mut h = harness(
            |ui, list: &mut PickList| {
                PickSelect::new(list, held, "", "Size").author_id("size").show(ui);
            },
            list,
        );
        h.get_by_role_and_label(Role::Button, "Size").click();
        h.run_steps(30);
        let top = |h: &egui_kittest::Harness<'_, PickList>| h.get_by_role_and_label(Role::ListBoxOption, &format!("Row {held}")).rect();
        let opened = top(&h);
        assert!(h.ctx.content_rect().contains_rect(opened), "{kind}: it opens at the value held, {opened:?}");
        let wheel = |h: &mut egui_kittest::Harness<'_, PickList>, by: f32| {
            h.event(egui::Event::PointerMoved(opened.center()));
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, by),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(30);
        };
        wheel(&mut h, -600.0);
        assert!(top(&h).top() < opened.top() - 500.0, "{kind}: as it opened, {opened:?} and then {:?}", top(&h));
        h.key_press(egui::Key::ArrowDown);
        h.run_steps(30);
        assert!((top(&h).top() - opened.top()).abs() < 400.0, "{kind}: a key brings its row back into the box");
        let back = top(&h).top();
        wheel(&mut h, -600.0);
        assert!(top(&h).top() < back - 500.0, "{kind}: after a key");
    }
}

/// The colour picker takes a tile, a code or a name typed, and a mix of up to three made by its squares; text that is no
/// colour is handed on as typed, and Esc picks nothing.
#[test]
fn a_colour_is_picked_typed_or_mixed() {
    use ecad_model::objects::wire::Colours;
    use ecad_widgets::colour::Mix;
    use ecad_widgets::pick::{PickItem, PickList, PickSelect, Picked};
    let item = |text: &str, code: &str| PickItem {
        text: text.into(),
        value: code.into(),
        swatch: ecad_model::palette::wire::WireColors::of(Colours::parse(code).unwrap().list().iter().map(|_| ecad_widgets::SHELL.text)),
        ..PickItem::default()
    };
    let bases = vec![item("White", "WH"), item("Blue", "BU"), item("Red", "RD"), item("Green", "GN"), item("Yellow", "YE")];
    let list = PickList {
        items: vec![item("Blue", "BU"), item("Red", "RD"), item("Green/yellow", "GN/YE")],
        find: "Code".into(),
        typed: Some("BU".into()),
        mix: Some(Mix {
            bases,
            title: "Other".into(),
            places: ["First", "Second", "Third"].map(str::to_string).to_vec(),
            none: "none".into(),
            take: "Use".into(),
            ..Mix::default()
        }),
        ..PickList::default()
    };
    let mut h = harness(
        |ui, s: &mut (PickList, Option<Picked>)| {
            s.1 = PickSelect::new(&s.0, "BU", "BU (by hand)", "Colour").author_id("colour").show(ui).picked.or(s.1.take());
        },
        (list, None),
    );
    let mut picked = |clicks: &[&str], typed: &str, keys: &[egui::Key]| {
        h.state_mut().1 = None;
        h.get_by_role_and_label(Role::Button, "Colour").click();
        h.run_steps(4);
        let held: Vec<_> = h.query_all_by_role(Role::ListBoxOption).filter(|n| n.accesskit_node().toggled() == Some(Toggled::True)).collect();
        assert_eq!(held.iter().filter_map(|n| n.accesskit_node().label()).collect::<Vec<_>>(), ["Blue"], "the one held");
        for label in clicks {
            h.query_all_by_label(label).next().unwrap_or_else(|| panic!("{label}")).click();
            h.run_steps(3);
        }
        if !typed.is_empty() {
            h.get_by_role_and_label(Role::TextInput, "Code").type_text(typed);
            h.run_steps(3);
        }
        for k in keys {
            h.key_press(*k);
            h.run_steps(3);
        }
        assert!(h.query_by_role_and_label(Role::TextInput, "Code").is_none(), "it closes");
        h.state().1.clone()
    };
    use egui::Key::{ArrowDown, Enter, Escape};
    let (one, mixed) = (|v: &str| Some(Picked::Item(v.into())), |v: &str| Some(Picked::Own(v.into())));
    assert_eq!(picked(&["Green/yellow"], "", &[]), one("GN/YE"));
    assert_eq!(picked(&[], "", &[ArrowDown, Enter]), one("RD"), "from the one held down");
    assert_eq!(picked(&[], "wh/bu/rd", &[Enter]), mixed("WH/BU/RD"));
    assert_eq!(picked(&[], "Green/Yellow", &[Enter]), one("GN/YE"), "a mix that is a tile is that tile");
    assert_eq!(picked(&[], "tartan", &[Enter]), mixed("tartan"));
    assert_eq!(picked(&["First: White", "Second: Blue", "Third: Red", "Use"], "", &[]), mixed("WH/BU/RD"));
    assert_eq!(picked(&["Second: Red", "Third: White", "none"], "", &[Enter]), one("BU"), "one taken out takes those after it");
    assert_eq!(picked(&["First: White"], "", &[Escape]), None);
}
