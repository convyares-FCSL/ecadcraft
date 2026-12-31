//! Settings' list of pages and the pages made of lines, on the demo project: the list walks by keyboard, every default has one
//! place, a page works out what is in view, and a line writes its default when it is left, one transaction each.

use crate::canvas::mouse::{doc, harness_with, head};
use crate::checks::ui::demo_file;
use crate::common::{ById, focused, key};
use ecad_app::settings::{Half, Section, lines, page};
use eframe::egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, ecad_app::shell::app::App>;

fn demo(name: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-topics-{name}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

#[test]
fn the_list_has_two_halves_and_walks_by_keyboard() {
    let (_tmp, mut h) = demo("keys");
    h.state_mut().open_settings(Section::Checks);
    h.run_steps(3);
    for s in Section::ALL {
        assert!(h.query_by_id(s.name()).is_some(), "{}", s.name());
    }
    assert_eq!(Half::ALL.iter().flat_map(|half| half.sections()).copied().collect::<Vec<_>>(), Section::ALL);
    // Down goes from the last page of the project to the first of this computer, and Enter opens it.
    h.get_by_id(Section::Checks.name()).focus();
    h.run_steps(2);
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::ArrowDown);
    assert_eq!(focused(&h).as_deref(), Some(Section::Look.name()));
    assert_eq!(h.state().settings.section, Section::Checks, "the arrows open nothing");
    key(&mut h, Key::Enter);
    assert_eq!(h.state().settings.section, Section::Look);
    key(&mut h, Key::ArrowUp);
    assert_eq!(focused(&h).as_deref(), Some(Section::Fields.name()));
}

/// Every default stands in one line, or is set where the thing itself is edited.
#[test]
fn every_default_has_one_place() {
    // Publish, Wiring ▸ Potentials, a wire and a page.
    const ELSEWHERE: &[&str] = &[
        "print.date",
        "print.draft",
        "print.draft_text",
        "print.current_clouds",
        "wiring.incoming_supply",
        "wiring.incoming_protected_at",
        "wire.type",
        "page.type",
    ];
    for e in ecad_drawing_style::REGISTRY.entries() {
        let places = lines::LINES.iter().filter(|l| l.holds(e.key)).count();
        assert_eq!(places, usize::from(!ELSEWHERE.contains(&e.key)), "{}", e.key);
    }
    for l in lines::LINES {
        for k in l.keys {
            assert!(ecad_drawing_style::REGISTRY.find(k).is_some(), "{k} is no default");
        }
        for language in ["en", "fr", "de"] {
            ecad_app::text::scope(language, || assert!(!l.name().contains("settings.") && !l.what().contains("settings."), "{l:?} in {language}"));
        }
    }
}

/// What is out of view is not worked out: opening a page reads the values of the lines in view, however many it holds, and a
/// page left open reads nothing more.
#[test]
fn a_page_reads_only_what_is_in_view() {
    let (_tmp, mut h) = demo("reads");
    let reads = |h: &H| h.state().settings.page.reads;
    let mut at = reads(&h);
    for sec in Section::ALL.into_iter().filter(|s| page::is_page(*s)) {
        h.state_mut().open_settings(sec);
        h.run_steps(4);
        assert!(reads(&h) - at <= 40, "{sec:?} read {}", reads(&h) - at);
        at = reads(&h);
        h.run_steps(4);
        assert_eq!(reads(&h), at, "{sec:?} left open");
    }
    // A line far down is drawn where it is asked for.
    crate::common::open_setting(&mut h, "wiring.junction_dot");
    assert!(h.query_by_id(&format!("{}.wiring.junction_dot", page::VALUE)).is_some());
    let more = reads(&h) - at;
    assert!(more > 0 && more <= 40, "{more}");
}

/// A field left by opening another page, or by closing Settings, is written like one left with Enter.
#[test]
fn what_is_typed_is_written_when_the_page_goes_away() {
    let (_tmp, mut h) = demo("leave");
    let spare = |h: &mut H| doc(h).display().get("plc.spare.text").cloned();
    for (text, close) in [("One", false), ("Two", true)] {
        crate::common::open_setting(&mut h, "plc.spare.text");
        let id = format!("{}.plc.spare.text", page::VALUE);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
        h.get_by_id(&id).type_text(text);
        h.run_steps(1);
        let before = head(&mut h);
        if close {
            crate::common::get_by_key(&h, ecad_app::settings::CLOSE).click();
        } else {
            h.get_by_id(Section::Checks.name()).click();
        }
        h.run_steps(4);
        assert_eq!((spare(&mut h).as_deref(), head(&mut h)), (Some(text), before + 1));
    }
}

#[test]
fn a_line_sets_its_default_when_it_is_left_and_puts_it_back() {
    let (_tmp, mut h) = demo("default");
    let key = "plc.spare.text";
    crate::common::open_setting(&mut h, key);
    let value = format!("{}.{key}", page::VALUE);
    assert!(h.query_by_id(&value).is_some(), "PLC shows its spare text");
    assert!(h.query_by_id(&format!("{}.wiring.label_rule", page::VALUE)).is_none(), "and not Wires' defaults");
    let entry = ecad_drawing_style::REGISTRY.entries().find(|e| e.key == key).expect("the entry");
    // The project's own value, if it sets one.
    let stored = |h: &mut H| {
        let d = doc(h);
        let r = ecad_model::registry::resolve(&d, entry, ecad_model::registry::Scope::project());
        (r.from == ecad_model::registry::Source::Project).then(|| r.text())
    };
    assert_eq!(stored(&mut h), None, "the built-in at first");
    h.get_by_id(&value).focus();
    h.run_steps(1);
    h.get_by_id(&value).type_text("Reserve");
    h.run_steps(2);
    let before = head(&mut h);
    crate::common::key(&mut h, Key::Tab);
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(stored(&mut h).is_some_and(|v| v.contains("Reserve")), "the project's own value: {:?}", stored(&mut h));
    h.get_by_id(&format!("{}.{key}", page::RESET)).click();
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 2, "Put back is one transaction too");
    assert_eq!(stored(&mut h), None, "back to the built-in");
    // Where it comes from: Standard, at that default.
    h.get_by_id(&format!("{}.{key}", page::CHAIN)).click();
    h.run_steps(3);
    assert_eq!(h.state().settings.section, Section::Standard);
    let focus = h.state().settings.standards.focus.and_then(|k| h.state().settings.standards.defaults.entry(k)).map(|e| e.key);
    assert_eq!(focus, Some(key));
}

/// Terminals and connectors' strip defaults: an entry left changed writes the project's default through `strippart` or
/// `strip` (one transaction), Esc writes nothing and keeps Settings open, a refused value leaves the project as it was.
#[test]
fn terminals_sets_the_projects_strip_defaults() {
    use ecad_app::settings::strip_defaults::{PART, ROW, SIZE};
    use ecad_model::objects::devices::StripPart;
    let (_dir, mut h) = demo("strips");
    crate::common::open_own(&mut h, lines::Own::StripParts);
    let sizes = lines::of(Section::Terminals).find(|l| l.own == Some(lines::Own::StripSizes)).unwrap();
    let manufacturer = format!("{PART}.end_stop.manufacturer");
    let pe_order = format!("{PART}.terminal_block_pe.supplier_part_no");
    let bar = format!("{SIZE}.bar_length");
    // A row with no part has its entries once it is picked, by a click or by the keyboard, which goes to the first of them.
    let link = format!("{PART}.end_stop.link");
    assert!(h.query_by_id(&manufacturer).is_none());
    crate::common::click_key(&mut h, &format!("{ROW}.terminal_block_pe"));
    h.run_steps(4);
    assert!(h.query_by_id(&pe_order).is_some(), "a terminal type's row");
    h.get_by_id(&format!("{ROW}.end_stop")).focus();
    h.run_steps(4);
    assert_eq!(focused(&h).as_deref(), Some(manufacturer.as_str()));
    assert!(h.query_by_id(&link).is_some() && h.query_by_id(&pe_order).is_none(), "one row is picked at a time");
    let type_in = |h: &mut H, id: &str, text: &str| {
        h.get_by_id(id).focus();
        h.run_steps(1);
        h.get_by_id(id).type_text(text);
        h.run_steps(1);
        key(h, Key::Enter);
        h.run_steps(2);
    };
    let before = head(&mut h);
    type_in(&mut h, &manufacturer, "Acme");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let strips = |h: &mut H| doc(h).settings().strips.clone();
    assert_eq!(strips(&mut h).parts.get(&StripPart::EndStop).and_then(|l| l.manufacturer().map(str::to_string)).as_deref(), Some("Acme"));
    // Escape puts the text back and writes nothing.
    h.get_by_id(&manufacturer).focus();
    h.run_steps(1);
    h.get_by_id(&manufacturer).type_text("x");
    h.run_steps(1);
    key(&mut h, Key::Escape);
    assert!(h.state().shell.settings_open, "Esc in a box leaves the box, not Settings");
    h.run_steps(2);
    assert_eq!(head(&mut h), before + 1, "Escape writes nothing");
    h.state_mut().open_line(sizes, None);
    h.run_steps(4);
    // The bar length: a value out of range is refused; a good one is set.
    type_in(&mut h, &bar, "99");
    assert_eq!(head(&mut h), before + 1, "refused");
    assert_eq!(strips(&mut h).bar_length, None);
    assert!(h.state().settings.strip_defaults.error().is_some(), "the refusal is shown");
    h.get_by_id(&bar).focus();
    h.run_steps(1);
    key(&mut h, Key::End);
    for _ in 0..2 {
        key(&mut h, Key::Backspace);
    }
    h.get_by_id(&bar).type_text("12");
    h.run_steps(1);
    key(&mut h, Key::Enter);
    h.run_steps(2);
    assert_eq!(strips(&mut h).bar_length, Some(12));
    assert_eq!(head(&mut h), before + 2);
}

/// Terminals and connectors: the saved connector types are renamed and deleted there, and the default type is picked from the
/// list, a name of one's own being typed.
#[test]
fn terminals_keeps_the_saved_connector_types_and_picks_the_default_from_the_list() {
    use ecad_app::settings::style_catalogues::{DELETE, RENAME};
    use ecad_electrical::connectors::saved;
    let (_dir, mut h) = demo("connector-types");
    let save = serde_json::json!({"name": "Level sensor", "family": "m12_a", "pins": 4, "parts": {"plug": ["hood"]}});
    h.state_mut().cad.run("connectortype", save).unwrap();
    let stored = |h: &mut H| doc(h).display().get("connector.builder.family").cloned();
    let pick = format!("{}.connector.builder.family", page::VALUE);
    let choose = |h: &mut H, words: &str| {
        crate::common::open_setting(h, "connector.builder.family");
        h.get_by_id(&pick).click();
        h.run_steps(3);
        // A long list scrolls.
        h.get_all_by_label(words).last().unwrap().scroll_to_me();
        h.run_steps(3);
        h.get_all_by_label(words).last().unwrap().click();
        h.run_steps(4);
    };
    choose(&mut h, "Level sensor");
    let own = saved::list(&doc(&mut h))[0].0.clone();
    assert_eq!(stored(&mut h), Some(own.text()), "stored by its id, so a new name keeps it");

    // Rename, then a refused name: the reason shows and nothing changes.
    let to_the_type = |h: &mut H| {
        h.state_mut().open_catalogue(ecad_model::StyleCatalogue::Connector);
        h.run_steps(4);
        let v = &mut h.state_mut().settings.standards;
        v.style_focus = v.cats[v.catalogue].0.key_of(&own);
        assert!(v.style_focus.is_some(), "listed on Terminals and connectors");
        h.run_steps(4);
    };
    to_the_type(&mut h);
    for (name, after) in [("Tank sensor", "Tank sensor"), ("Plain", "Tank sensor")] {
        h.get_by_id(RENAME).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(RENAME).click();
        h.run_steps(3);
        let id = "ecad.standards.style.name";
        h.get_by_id(id).focus();
        h.run_steps(2);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
        h.get_by_id(id).type_text(name);
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(saved::list(&doc(&mut h))[0].1, after);
    }
    assert!(h.query_by_label_contains("is a connector type already").is_some());

    // A listed type, then one of one's own by its name.
    choose(&mut h, "M12 A-coded");
    assert_eq!(stored(&mut h).as_deref(), Some("m12a"));
    choose(&mut h, "Custom\u{2026}");
    h.get_by_id(&format!("{pick}.name")).type_text("Hopper plug");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(stored(&mut h).as_deref(), Some("custom:Hopper plug"));

    // Deleted while it is the default: the default goes with it.
    choose(&mut h, "Tank sensor");
    to_the_type(&mut h);
    h.get_by_id(DELETE).scroll_to_me();
    h.run_steps(3);
    h.get_by_id(DELETE).click();
    h.run_steps(3);
    h.get_by_label("Delete").click();
    h.run_steps(4);
    assert!(saved::list(&doc(&mut h)).is_empty());
    assert_eq!(stored(&mut h), None);
}

/// The value the drop-down of `key` on Text styles shows, in `language`.
fn text_choice(h: &mut H, language: &str, key: &str) -> String {
    use egui_kittest::kittest::NodeT;
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.run_steps(4);
    h.state_mut().open_setting(key);
    h.run_steps(4);
    h.get_by_id(&format!("{}.{key}", page::VALUE)).accesskit_node().value().unwrap_or_default()
}

/// Settings ▸ Text and tags (docs/user/styles.md, "Show and hide text"): a drop-down says its choice in words, not in the
/// word it is stored as.
#[test]
fn a_text_setting_reads_as_words_in_every_language() {
    use ecad_model::registry::Kind;
    let (_tmp, mut h) = demo("words");
    h.state_mut().open_settings(Section::Text);
    h.run_steps(4);
    // The table of texts shows what of its defaults says when a text is shown.
    let shown = |l: &lines::Line, k: &str| l.own.is_none() || (l.own == Some(lines::Own::TextTable) && k.contains(".show"));
    let keys = lines::of(Section::Text).flat_map(|l| l.keys.iter().filter(move |k| shown(l, k)));
    for e in keys.filter_map(|k| ecad_drawing_style::REGISTRY.find(k)) {
        let Kind::Choice(raw) = e.kind else { continue };
        let shown = text_choice(&mut h, "en", e.key);
        assert!(!shown.is_empty() && !raw.contains(&shown.as_str()), "{} shows {shown:?}", e.key);
    }
    for (key, words) in [
        ("text.tag.show", ["Shown", "Affiché", "Angezeigt"]),
        ("text.tag.form", ["Tag", "Repère", "Kennzeichen"]),
        ("text.function.show", ["Only where it differs from the page", "Seulement s'il diffère du folio", "Nur wo abweichend von der Seite"]),
        ("text.place.side", ["Under the description", "Sous la description", "Unter der Beschreibung"]),
    ] {
        for (language, want) in ["en", "fr", "de"].into_iter().zip(words) {
            assert_eq!(text_choice(&mut h, language, key), want, "{key} in {language}");
        }
    }
}

/// The words painted on the window.
fn painted(h: &H) -> Vec<String> {
    let text = |c: &eframe::egui::epaint::ClippedShape| match &c.shape {
        eframe::egui::Shape::Text(t) => Some(t.galley.text().to_string()),
        _ => None,
    };
    h.output().shapes.iter().filter_map(text).collect()
}

/// Settings ▸ PLC names the channels of each type of slot with its article, in each language.
#[test]
fn the_channels_of_a_slot_are_named_in_every_language() {
    let (_tmp, mut h) = demo("channels");
    for (language, want) in [
        ("en", ["Channels of a DI slot", "Channels of a DQ slot", "Channels of an AI slot", "Channels of an AO slot", "Channels of an IO-Link slot"]),
        (
            "fr",
            [
                "Voies d'un emplacement DI",
                "Voies d'un emplacement DQ",
                "Voies d'un emplacement AI",
                "Voies d'un emplacement AO",
                "Voies d'un emplacement IO-Link",
            ],
        ),
        (
            "de",
            [
                "Kanäle eines DI-Steckplatzes",
                "Kanäle eines DQ-Steckplatzes",
                "Kanäle eines AI-Steckplatzes",
                "Kanäle eines AO-Steckplatzes",
                "Kanäle eines IO-Link-Steckplatzes",
            ],
        ),
    ] {
        h.state_mut().language_command(&format!("ui.language {language}"));
        crate::common::open_setting(&mut h, "plc.ai.channels");
        let words = painted(&h);
        for name in want {
            assert!(words.iter().any(|w| w == name), "{name} in {language}");
        }
    }
    h.state_mut().language_command("ui.language en");
}

/// A number whose line does not name its unit has it after the value (docs/user/checks/power.md, "Supply above its warn level"), once.
#[test]
fn a_number_shows_the_unit_its_line_does_not_name() {
    let (_tmp, mut h) = demo("units");
    crate::common::open_setting(&mut h, "power.warn_level");
    let value = h.get_by_id(&format!("{}.power.warn_level", page::VALUE)).rect();
    let units = |h: &H, unit: &str, row: eframe::egui::Rect| {
        let at = |c: &eframe::egui::epaint::ClippedShape| matches!(&c.shape, eframe::egui::Shape::Text(t) if t.galley.text() == unit && row.contains(t.visual_bounding_rect().center()));
        h.output().shapes.iter().filter(|c| at(c)).count()
    };
    assert_eq!(units(&h, "%", value.expand(4.0)), 1, "after the value");
    // The ambient's own name says °C, so its value does not.
    let ambient = h.get_by_id(&format!("{}.power.ambient", page::VALUE)).rect();
    assert_eq!(units(&h, "°C", ambient.expand(4.0)), 0, "said by its name");
    crate::common::set_by_hand(&mut h, "power.warn_level", "75");
    assert_eq!(doc(&mut h).display().get("power.warn_level").map(String::as_str), Some("75"));
}

/// The pages, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_pages() {
    if crate::common::shots().is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    for theme in ["light", "dark"] {
        h.state_mut().theme_command(&format!("ui.theme {theme}"));
        for section in Section::ALL {
            h.state_mut().open_settings(section);
            h.run_steps(5);
            crate::common::save_shot(&h, &deltas, &format!("{theme}-{section:?}.png"));
        }
        for (key, name) in [("wiring.junction_dot", "wires-more"), ("page.title_block.rev_box", "sheets-sizes")] {
            h.state_mut().open_setting(key);
            h.run_steps(5);
            crate::common::save_shot(&h, &deltas, &format!("{theme}-{name}.png"));
        }
        h.state_mut().open_catalogue(ecad_model::StyleCatalogue::Frame);
        h.run_steps(5);
        crate::common::save_shot(&h, &deltas, &format!("{theme}-frame-styles.png"));
        // The foot of Project, a check found by the search, and what Restore asks.
        h.state_mut().open_settings(Section::Project);
        h.run_steps(3);
        h.get_by_id("ecad.project.logo").scroll_to_me();
        h.run_steps(4);
        crate::common::save_shot(&h, &deltas, &format!("{theme}-project-foot.png"));
        h.state_mut().settings.search = "supplier".into();
        let found = ecad_app::settings::search::find("supplier").into_iter().find(|f| f.row.is_some()).unwrap();
        h.state_mut().open_found(found);
        h.run_steps(5);
        crate::common::save_shot(&h, &deltas, &format!("{theme}-search.png"));
        h.state_mut().settings.search.clear();
        for (key, value) in [("tags.padding", "3"), ("print.reference_style", "page-column"), ("symbol.coil.prefix", "Q")] {
            crate::common::run(&mut h, "setdefault", serde_json::json!({"key": key, "value": value}));
        }
        h.state_mut().open_settings(Section::Text);
        h.run_steps(4);
        crate::common::click_key(&mut h, ecad_app::settings::restore::RESTORE);
        h.run_steps(4);
        crate::common::save_shot(&h, &deltas, &format!("{theme}-restore.png"));
        crate::common::click_key(&mut h, ecad_app::shell::sure::NO);
    }
    h.state_mut().theme_command("ui.theme dark");
}

/// Every tab of the pages that have them, in a large window and a small one, for a person to look at (written only when
/// `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_tabs() {
    if crate::common::shots().is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    for item in [
        serde_json::json!({"item": "terminal_block", "manufacturer": "Generic", "manufacturer_part_no": "TB-2.5", "link": "https://company.example/tb"}),
        serde_json::json!({"item": "end_stop", "manufacturer": "Generic", "manufacturer_part_no": "ES-35", "qty": "2"}),
    ] {
        let mut call = item;
        call["project"] = true.into();
        crate::common::run(&mut h, "strippart", call);
    }
    for (wide, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(eframe::egui::vec2(wide, high));
        for theme in ["dark", "light"] {
            h.state_mut().theme_command(&format!("ui.theme {theme}"));
            crate::common::open_own(&mut h, lines::Own::StripParts);
            crate::common::save_shot(&h, &deltas, &format!("strip-parts-{wide}-{theme}.png"));
            crate::common::click_key(&mut h, "ecad.strip_defaults.row.terminal_block");
            h.run_steps(4);
            crate::common::save_shot(&h, &deltas, &format!("strip-parts-picked-{wide}-{theme}.png"));
            crate::common::click_key(&mut h, "ecad.strip_defaults.row.terminal_block_pe");
            h.run_steps(4);
            for section in Section::ALL {
                for (i, tab) in lines::tabs(section).into_iter().enumerate() {
                    let first = lines::of(section).find(|l| l.tab == Some(tab)).unwrap();
                    h.state_mut().open_line(first, None);
                    h.run_steps(5);
                    crate::common::save_shot(&h, &deltas, &format!("{section:?}-{}-{wide}-{theme}.png", i + 1));
                }
            }
        }
    }
    h.state_mut().theme_command("ui.theme dark");
}

/// A page with several subjects has them on tabs (docs/user/pages.md, "Settings of the sheets"): each line names its tab, the tab is
/// remembered, and what is asked for opens the tab it is on.
#[test]
fn a_page_with_several_subjects_has_a_tab_for_each() {
    for sec in Section::ALL {
        let (with, all) = (lines::of(sec).filter(|l| l.tab.is_some()).count(), lines::of(sec).count());
        assert!(with == 0 || with == all, "{sec:?}: every line has a tab, or none has");
    }
    let (_tmp, mut h) = demo("tabs");
    let tabs = lines::tabs(Section::Sheets);
    assert_eq!(tabs.len(), 5);
    h.state_mut().open_settings(Section::Sheets);
    h.run_steps(4);
    let id = |tab: &str| format!("{}.{tab}", page::TAB);
    let shown = |h: &H| tabs.iter().position(|tab| h.get_by_id(&id(tab)).accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True));
    assert_eq!(shown(&h), Some(0));
    // By the keyboard, and kept while another page is looked at.
    h.get_by_id(&id(tabs[2])).focus();
    h.run_steps(1);
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(shown(&h), Some(2));
    h.state_mut().open_settings(Section::Look);
    h.run_steps(2);
    h.state_mut().open_settings(Section::Sheets);
    h.run_steps(3);
    assert_eq!(shown(&h), Some(2));
    // What the search finds is on its own tab.
    let heading = "front.cover.heading";
    let value = format!("{}.{heading}", page::VALUE);
    assert!(h.query_by_id(&value).is_none());
    crate::common::open_setting(&mut h, heading);
    assert_eq!(shown(&h), Some(4));
    h.get_by_id(&value).type_text("Drawings");
    h.run_steps(1);
    // Another tab leaves the box, which writes it.
    let before = head(&mut h);
    h.get_by_id(&id(tabs[0])).click();
    h.run_steps(4);
    assert_eq!((head(&mut h), shown(&h)), (before + 1, Some(0)));
    assert!(doc(&mut h).display().contains_key(heading));
}
