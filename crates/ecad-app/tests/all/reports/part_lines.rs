//! A device's part lines through the typed commands, on the demo (docs/user/reports.md, "The BOM" and "Part lines"):
//! `partset` edits the one main part, so a second call changes that line and adds none; its answer names `partline`,
//! which adds the device's further lines (accessories).

use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

pub(crate) fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// Type `text` into the field with the stable id `id`, replacing what is there, and press Enter.
pub(crate) fn type_into(h: &mut H, id: &str, text: &str) {
    use eframe::egui::{Key, Modifiers};
    crate::common::get_by_key(h, id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    crate::common::get_by_key(h, id).type_text(text);
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

/// Pick part line `n` of the device in Properties by its card, and open **More** under its first fields.
pub(crate) fn part(h: &mut H, n: u8) {
    use crate::common::{get_by_key, has_key};
    let card = format!("{}.row.{n}", ecad_app::inspector::PARTS);
    if has_key(h, &card) {
        get_by_key(h, &card).click();
        h.run_steps(4);
    }
    more(h, n);
}

/// Open **More** under the fields of the part line shown, line `n`.
pub(crate) fn more(h: &mut H, n: u8) {
    use crate::common::{get_by_key, has_key};
    if !has_key(h, &format!("ecad.inspector.part.{n}.supplier_part_no")) {
        get_by_key(h, "ecad.inspector.part.more").click();
        h.run_steps(4);
    }
}

/// Reports with the Parts list's row of part number `pn` picked: how many of it each device takes is in Properties.
pub(crate) fn in_parts_list(h: &mut H, pn: &str) {
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Reports);
    h.run_steps(8);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = r.shown_table().rows.iter().position(|r| r.iter().any(|c| c.text == pn)).unwrap_or_else(|| panic!("a row of {pn}"));
    r.list.parts.table.selection.set([at]);
    h.run_steps(6);
}

/// Field `key` of part line `n` beside the Parts list.
pub(crate) fn in_list(n: u8, key: &str) -> String {
    format!("ecad.project.detail.bought.{n}.{key}")
}

/// The BOM rows that buy part number `pn`: each row's tag cell and quantity cell.
fn bought(h: &mut H, pn: &str) -> Vec<(String, String)> {
    let bom = run(h, "bom", json!({"limit": 500}));
    let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
    let rows = bom["rows"].as_array().unwrap().iter().filter(|r| r["manufacturer_part_no"] == pn);
    rows.map(|r| (text(&r["tags"]), text(&r["qty"]))).collect()
}

/// A main part's own quantity and unit are what the BOM buys and the Properties panel shows, as an accessory's are.
#[test]
fn a_main_part_counts_its_own_quantity_on_the_bom() {
    let (_tmp, mut h, _) = demo("main-quantity");
    let k = doc(&mut h).components_tagged("-K01")[0];
    let set = |h: &mut H, more: Value| {
        let mut p = json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9Q"});
        p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        run(h, "partset", p);
    };
    set(&mut h, json!({}));
    assert_eq!(bought(&mut h, "CT-9Q")[0].1, "1", "no quantity given is one");
    set(&mut h, json!({"qty": "2"}));
    assert_eq!(bought(&mut h, "CT-9Q")[0].1, "2");
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "AB-1NO"}}));
    assert_eq!(ecad_electrical::reports::bom::part_set(&doc(&mut h), k)[0].qty, "2", "the panel's main line says the same");
    // Pack sizes and a length, as on any other line; the Qty stays what is needed.
    set(&mut h, json!({"pack_size": 10}));
    let row = |h: &mut H| {
        run(h, "bom", json!({"limit": 500}))["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == "CT-9Q").unwrap().to_string()
    };
    assert!(row(&mut h).contains("\"pack_size\":\"10\"") && row(&mut h).contains("\"qty\":2"), "{}", row(&mut h));
    set(&mut h, json!({"pack_size": null, "unit": "m", "qty": "1.5"}));
    assert!(bought(&mut h, "CT-9Q")[0].1.starts_with("1.5"), "{}", row(&mut h));
}

/// A connector bought as one part (both halves under one number) is on the BOM once, whoever sets it: the Properties
/// panel's Part number writes the same field. Its halves' own parts keep their rows.
#[test]
fn a_connectors_own_part_is_on_the_bom() {
    let (_tmp, mut h, _) = demo("connector-part");
    let x = doc(&mut h).devices().iter().find(|(_, d)| d.device_type.as_connector().is_some_and(|c| c.mating)).map(|(c, _)| *c).unwrap();
    let unbought = |h: &mut H| {
        let v = run(h, "checks", json!({}));
        v["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == "no-part" && c.to_string().contains("X01")).count()
    };
    assert_eq!(unbought(&mut h), 1, "nothing chosen yet");
    // As the panel does, and as an agent does.
    run(&mut h, "setprop", json!({"device": x.hex(), "key": "manufacturer_part_no", "value": "M12-SET"}));
    assert_eq!(bought(&mut h, "M12-SET").len(), 1);
    run(&mut h, "partset", json!({"device": x.hex(), "manufacturer": "Generic", "manufacturer_part_no": "M12-SET", "qty": "2"}));
    let rows = bought(&mut h, "M12-SET");
    assert_eq!((rows.len(), rows[0].1.as_str()), (1, "2"), "{rows:?}");
    assert_eq!(unbought(&mut h), 0, "the connector's part buys both halves");
    run(&mut h, "setprop", json!({"device": x.hex(), "key": "half.p.manufacturer_part_no", "value": "M12-P"}));
    assert_eq!((bought(&mut h, "M12-P").len(), bought(&mut h, "M12-SET").len()), (1, 1), "a half's own part is a row of its own");
    // Under devices, a half's accessory is listed once: under its half, not again under the connector.
    run(&mut h, "partline", json!({"device": x.hex(), "add": {"manufacturer_part_no": "HOOD-1", "half": "p"}}));
    run(&mut h, "setdefault", json!({"key": "bom.lines", "value": "nested"}));
    assert_eq!(bought(&mut h, "HOOD-1").len(), 1);
}

#[test]
fn partset_edits_the_main_part_and_points_to_partline_for_more_lines() {
    let (_tmp, mut h, _) = demo("part-lines");
    let first = run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"}));
    let second = run(&mut h, "partset", json!({"device": "-K01", "supplier": "Example Supplies", "supplier_part_no": "ES-1"}));
    let k = doc(&mut h).components_tagged("-K01")[0];
    let d = doc(&mut h).devices().get(&k).cloned().unwrap();
    // The second call edited the same line: both halves are on the main part, no accessory was added.
    let main = d.main.as_deref().expect("a main part");
    assert!(main.manufacturer.is_some() && main.supplier.is_some(), "{main:?}");
    assert!(d.accessories.is_empty());
    // Each answer says how to add another line.
    for r in [&first, &second] {
        assert!(r["message"].as_str().is_some_and(|m| m.contains("partline")), "{r}");
    }
    // The command it names adds the line.
    run(
        &mut h,
        "partline",
        json!({"device": k.hex(), "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic", "description": "Aux block 1NO"}}),
    );
    let d = doc(&mut h).devices().get(&k).cloned().unwrap();
    assert_eq!(d.accessories.len(), 1);
    assert!(d.main.is_some(), "the main part is kept");
}

/// A line counted per fuse shows and takes its own quantity beside the Parts list, with what is bought in all under it.
#[test]
fn a_line_counted_per_fuse_is_typed_per_fuse() {
    use crate::common::{get_by_key, has_key};
    use eframe::egui::{Key, Modifiers};
    use egui_kittest::kittest::NodeT as _;
    let (_tmp, mut h, _) = demo("quantity-per-fuse");
    run(&mut h, "newpage", json!({"title": "Fuse bank"}));
    run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"}));
    let bank = doc(&mut h).components_tagged("-F20")[0];
    run(&mut h, "partline", json!({"device": bank.hex(), "add": {"manufacturer_part_no": "INS-5", "for": "1-3"}}));
    run(&mut h, "partline", json!({"device": bank.hex(), "add": {"manufacturer_part_no": "LABEL-1", "qty": 2}}));
    assert_eq!(bought(&mut h, "INS-5")[0].1, "3", "one insert for each of three fuses");

    let read = |h: &H, id: &str| get_by_key(h, id).accesskit_node().value().unwrap_or_default();
    let (field, total) = (&in_list(1, "qty"), &in_list(1, "total"));
    in_parts_list(&mut h, "INS-5");
    assert_eq!(read(&h, field), "1", "the line's own quantity");
    assert!(read(&h, total).contains('3'), "and what is bought: {}", read(&h, total));

    get_by_key(&h, field).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    get_by_key(&h, field).type_text("2");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(bought(&mut h, "INS-5")[0].1, "6", "two for each of three fuses");
    assert_eq!(read(&h, field), "2", "the field keeps what was typed");
    assert!(read(&h, total).contains('6'), "{}", read(&h, total));

    // A line for the whole device buys what its field says: no total beside it.
    in_parts_list(&mut h, "LABEL-1");
    assert_eq!(read(&h, &in_list(2, "qty")), "2");
    assert!(!has_key(&h, &in_list(2, "total")));
}

/// A part line repeating the main part (or another line) is a mistake as often as a wish: Checks says to give one
/// line quantity 2, above a note.
#[test]
fn the_same_part_twice_on_one_device_is_a_check_until_it_is_one_line() {
    let (_tmp, mut h, _) = demo("part-twice");
    let rows = |h: &mut H| -> Vec<Value> {
        let v = run(h, "checks", json!({}));
        v["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == "part-twice").cloned().collect()
    };
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A"}));
    let before = rows(&mut h).len();
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "ct-9a", "manufacturer": "generic"}}));
    let now = rows(&mut h);
    assert_eq!(now.len(), before + 1);
    let row = now.iter().find(|c| c["which"].as_str().unwrap().starts_with("-K01")).expect("a row on -K01");
    assert_eq!(row["severity"], "warning", "above a note");
    let said = row["which"].as_str().unwrap();
    assert!(said.contains("CT-9A") && said.contains("Qty 2"), "{said}");
    run(&mut h, "u", json!({}));
    assert_eq!(rows(&mut h).len(), before, "one line, no row");
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "CT-9B", "manufacturer": "Generic", "qty": 2}}));
    assert_eq!(rows(&mut h).len(), before, "quantity 2 on one line, no row");
}

/// Checks' rows for a part listed twice on `tag`, with the buttons each offers and the command behind each button.
fn twice(h: &mut H, tag: &str) -> Vec<(String, Vec<String>, Vec<(&'static str, Value)>)> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let rows = p.configure(&mut t.cad.session, |p| {
        let doc = p.ledger.document().clone();
        let own = p.checks().sorted(&doc).into_iter().filter(|c| c.kind == ecad_electrical::checks::Kind::PartTwice);
        own.map(|c| {
            let fix = c.fix.map(|f| (f, ecad_electrical::reports::accessory_fix_commands(&doc, p.derived().plc(&doc), f)));
            (c.which(), fix)
        })
        .collect::<Vec<_>>()
    });
    let rows = rows.unwrap().into_iter().filter(|(w, _)| w.starts_with(tag));
    rows.map(|(which, fix)| match fix {
        Some((f, commands)) => (which, ecad_app::checks::list::fix_names(f), commands.into_iter().map(|(_, id, params)| (id, params)).collect()),
        None => (which, Vec::new(), Vec::new()),
    })
    .collect()
}

/// The row's two buttons: one line with the quantities added up, or one line with its own quantity. Either leaves one
/// line that says everything the lines said between them, in one undoable step.
#[test]
fn a_part_listed_twice_becomes_one_line_either_way() {
    let (_tmp, mut h, _) = demo("part-merge");
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "qty": "2"}));
    run(
        &mut h,
        "partline",
        json!({"device": k.hex(), "add": [
            {"manufacturer_part_no": "ct-9a", "manufacturer": "generic", "supplier": "Example Supplies", "supplier_part_no": "ES-1"},
            {"manufacturer_part_no": "AB-1NO"},
            {"manufacturer_part_no": "CT-9A", "manufacturer": "Generic", "description": "Contactor 9 A", "qty": 3}
        ]}),
    );
    let total = |h: &mut H| -> u64 {
        let rows = bought(h, "CT-9A").into_iter().chain(bought(h, "ct-9a"));
        rows.map(|(_, q)| q.parse::<u64>().unwrap()).sum()
    };
    let others = total(&mut h) - 6;
    let start = doc(&mut h).devices()[&k].clone();
    for (button, quantity) in [(0, 6), (1, 2)] {
        let rows = twice(&mut h, "-K01");
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].1[0].contains('6'), "the button says what it makes: {:?}", rows[0].1);
        let (id, params) = rows[0].2[button].clone();
        run(&mut h, id, params);
        let d = doc(&mut h).devices()[&k].clone();
        assert_eq!(d.accessories.len(), 1, "every repeat goes, another part stays");
        assert_eq!(d.accessories[0].line.manufacturer_part_no(), Some("AB-1NO"));
        let main = d.main.as_deref().unwrap();
        assert_eq!((main.supplier(), main.supplier_part_no()), (Some("Example Supplies"), Some("ES-1")), "blanks are filled from the others");
        assert_eq!(main.description.as_ref().map(|t| t.as_str()), Some("Contactor 9 A"));
        assert_eq!(total(&mut h) - others, quantity, "what the BOM buys");
        assert!(twice(&mut h, "-K01").is_empty());
        run(&mut h, "u", json!({}));
        assert_eq!(doc(&mut h).devices()[&k], start, "one undo brings the lines back");
    }
}

/// Lines that disagree are never merged for the person: the row says what differs, and the command says the same.
#[test]
fn repeats_that_disagree_offer_no_button_and_say_what_differs() {
    let (_tmp, mut h, _) = demo("part-differ");
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9A", "supplier": "Shop A"}));
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "CT-9A", "manufacturer": "Generic", "supplier": "Shop B"}}));
    let rows = twice(&mut h, "-K01");
    assert!(rows[0].1.is_empty(), "no button: {rows:?}");
    assert!(rows[0].0.contains("Shop A") && rows[0].0.contains("Shop B"), "{}", rows[0].0);
    let e = h.state_mut().cad.run("partline", json!({"device": k.hex(), "line": 0, "repeats": "merge"})).unwrap_err().to_string();
    assert!(e.contains("Shop A") && e.contains("Shop B"), "{e}");
    // How it is sold is no difference: two of one thing, whatever pack sizes are known.
    run(&mut h, "partline", json!({"device": k.hex(), "line": 1, "set": {"supplier": "shop a", "pack_size": 10}}));
    assert_eq!(twice(&mut h, "-K01")[0].1.len(), 2);
    // Too many for one line: only the merge goes.
    run(&mut h, "partline", json!({"device": k.hex(), "line": 1, "set": {"pack_size": null, "qty": 9999}}));
    assert_eq!(twice(&mut h, "-K01")[0].1.len(), 1);
}

/// How many of its main part a device takes is typed beside the Parts list and nowhere in the device's own panel: what is
/// typed is what the BOM buys, one undo step each, and a value that does not read is refused.
#[test]
fn a_parts_quantity_is_typed_in_the_parts_list_and_not_on_the_device() {
    use crate::common::has_key;
    use crate::pages::project_panel::head;
    let (_tmp, mut h, _) = demo("main-quantity-typed");
    let k = k01_in_draw(&mut h);
    let none = |h: &H, at: &str| {
        for key in ["qty", "unit", "pack_size"] {
            assert!(!has_key(h, &format!("ecad.inspector.part.0.{key}")), "{key} in {at}");
        }
    };
    more(&mut h, 0);
    none(&h, "Draw");
    in_devices(&mut h, k);
    more(&mut h, 0);
    none(&h, "Devices");

    in_parts_list(&mut h, "CT-9Q");
    let before = head(&mut h);
    let field = &in_list(0, "qty");
    type_into(&mut h, field, "3");
    assert_eq!(bought(&mut h, "CT-9Q")[0].1, "3");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    type_into(&mut h, field, "1.5");
    assert_eq!(head(&mut h), before + 1, "part of a piece writes nothing");
    assert!(h.state().panel.devices.store.refusal().is_some(), "and says why");
    type_into(&mut h, field, "2.5 m");
    let main = doc(&mut h).devices()[&k].main.clone().unwrap();
    assert_eq!(main.counted_in(), ecad_model::objects::loose_part::ItemUnit::Metres);
    type_into(&mut h, field, "3.5");
    let main = doc(&mut h).devices()[&k].main.clone().unwrap();
    assert_eq!((main.count().to_string().as_str(), main.counted_in()), ("3.5", ecad_model::objects::loose_part::ItemUnit::Metres), "still a length");
}

/// The one BOM row that buys part number `pn`.
fn bom_row(h: &mut H, pn: &str) -> Value {
    let bom = run(h, "bom", json!({"limit": 500}));
    let rows: Vec<Value> = bom["rows"].as_array().unwrap().iter().filter(|r| r["manufacturer_part_no"] == pn).cloned().collect();
    assert_eq!(rows.len(), 1, "{pn}: {rows:?}");
    rows[0].clone()
}

/// A click on the button named `name`.
fn press(h: &mut H, name: &str) {
    use egui_kittest::kittest::Queryable as _;
    h.get_by_role_and_label(eframe::egui::accesskit::Role::Button, name).click();
    h.run_steps(5);
}

/// Draw with a symbol of `-K01` selected, its main part chosen.
pub(crate) fn k01_in_draw(h: &mut H) -> ecad_model::DeviceId {
    let k = doc(h).components_tagged("-K01")[0];
    run(h, "partset", json!({"device": "-K01", "manufacturer": "Generic", "manufacturer_part_no": "CT-9Q"}));
    let rep = ecad_electrical::symbols::reps::goto(&doc(h), k, None).unwrap();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    // The Device card alone, open at Parts, so what is clicked is in sight.
    use ecad_app::shell::cards::Card;
    for c in [Card::Page, Card::Symbol, Card::Checks] {
        h.state_mut().shell.state.card_open.close(c);
    }
    h.set_size(eframe::egui::vec2(1920.0, 1600.0));
    h.run_steps(6);
    k
}

/// Project ▸ Devices with device `c` picked.
pub(crate) fn in_devices(h: &mut H, c: ecad_model::DeviceId) {
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(c);
    h.set_size(eframe::egui::vec2(1920.0, 1600.0));
    h.run_steps(6);
}

/// Draw's Device card adds an accessory, types it and takes it off; the BOM buys what was typed.
#[test]
fn an_accessory_is_added_typed_and_removed_in_draws_device_card() {
    use crate::common::{get_by_key, has_key};
    use crate::pages::project_panel::head;
    let (_tmp, mut h, _) = demo("accessory-in-draw");
    let k = k01_in_draw(&mut h);
    let before = head(&mut h);
    press(&mut h, "+ Accessory");
    assert_eq!(doc(&mut h).devices()[&k].accessories.len(), 1);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    // The new line is the one picked: its fields are there to type in.
    type_into(&mut h, "ecad.inspector.part.1.manufacturer_part_no", "AB-1NO");
    let row = bom_row(&mut h, "AB-1NO");
    assert_eq!((row["qty"].as_u64(), row["tags"].to_string().contains("K01")), (Some(1), true), "{row}");
    // A card picks its line; the main part's own rows come back.
    get_by_key(&h, "ecad.inspector.parts.row.0").click();
    h.run_steps(4);
    assert!(!has_key(&h, "ecad.inspector.part.1.description") && has_key(&h, "ecad.props.device.manufacturer_part_no"));
    get_by_key(&h, "ecad.inspector.parts.row.1").click();
    h.run_steps(4);
    press(&mut h, "Remove");
    assert!(doc(&mut h).devices()[&k].accessories.is_empty());
    assert!(bought(&mut h, "AB-1NO").is_empty());
    assert_eq!(bought(&mut h, "CT-9Q").len(), 1, "the main part stays");
}

/// Supplier and article number are fields of every line, main or accessory, in Draw and in Devices alike; Esc writes
/// nothing.
#[test]
fn supplier_and_article_number_are_typed_on_a_line_in_draw_and_in_devices() {
    use crate::common::get_by_key;
    use crate::pages::project_panel::head;
    use eframe::egui::Key;
    use egui_kittest::kittest::NodeT as _;
    let (_tmp, mut h, _) = demo("bought-from");
    let k = k01_in_draw(&mut h);
    run(&mut h, "report", crate::common::parts_list_with(&["supplier", "supplier_part_no"]));
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "MS-10"}}));
    h.run_steps(4);
    let fill = |h: &mut H, n: u8, supplier: &str, article: &str| {
        part(h, n);
        type_into(h, &format!("ecad.inspector.part.{n}.supplier"), supplier);
        type_into(h, &format!("ecad.inspector.part.{n}.supplier_part_no"), article);
    };
    let bought_from = |h: &mut H, pn: &str, supplier: &str, article: &str| {
        let row = bom_row(h, pn).to_string();
        assert!(row.contains(supplier) && row.contains(article), "{supplier} {article} in {row}");
    };
    for (n, pn, supplier, article) in [(0, "CT-9Q", "Shop A", "1001"), (1, "MS-10", "Shop B", "2002")] {
        fill(&mut h, n, supplier, article);
        bought_from(&mut h, pn, supplier, article);
    }
    in_devices(&mut h, k);
    for (n, pn, supplier, article) in [(0, "CT-9Q", "Shop C", "3003"), (1, "MS-10", "Shop D", "4004")] {
        fill(&mut h, n, supplier, article);
        bought_from(&mut h, pn, supplier, article);
    }
    let before = head(&mut h);
    let field = "ecad.inspector.part.1.supplier";
    get_by_key(&h, field).focus();
    h.run_steps(1);
    get_by_key(&h, field).type_text("Nobody");
    h.run_steps(1);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert_eq!(head(&mut h), before, "Esc writes nothing");
    assert_eq!(get_by_key(&h, field).accesskit_node().value().as_deref(), Some("Shop D"));
    // Emptied, each is cleared.
    fill(&mut h, 1, "", "");
    let line = doc(&mut h).devices()[&k].accessories[0].line.clone();
    assert_eq!((line.supplier(), line.supplier_part_no()), (None, None));
}

/// The pack a device's part comes in is typed beside the Parts list; one that is no whole number is refused in words.
#[test]
fn a_pack_size_is_typed_beside_the_parts_list() {
    use crate::pages::project_panel::head;
    let (_tmp, mut h, _) = demo("pack-typed");
    k01_in_draw(&mut h);
    in_parts_list(&mut h, "CT-9Q");
    type_into(&mut h, &in_list(0, "pack_size"), "10");
    assert!(bom_row(&mut h, "CT-9Q").to_string().contains("\"pack_size\":\"10\""));
    let before = head(&mut h);
    type_into(&mut h, &in_list(0, "pack_size"), "ten");
    assert_eq!(head(&mut h), before, "nothing written");
    assert!(h.state().panel.devices.store.refusal().is_some_and(|e| e.contains("whole number")));
}

/// A line counted in metres shows `2.5 m`, and takes the same form typed back.
#[test]
fn a_length_is_typed_as_it_is_shown() {
    use crate::common::get_by_key;
    use ecad_model::objects::loose_part::ItemUnit;
    use egui_kittest::kittest::NodeT as _;
    let (_tmp, mut h, _) = demo("length-typed");
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "SLEEVE-1", "qty": "2.5", "unit": "m"}}));
    in_parts_list(&mut h, "SLEEVE-1");
    let field = &in_list(1, "qty");
    let read = |h: &H| get_by_key(h, field).accesskit_node().value().unwrap_or_default();
    assert_eq!(read(&h), "2.5 m");
    for (typed, bom, shown) in [("3 m", "3", "3 m"), ("4", "4", "4 m"), ("1.5m", "1.5", "1.5 m")] {
        type_into(&mut h, field, typed);
        assert_eq!(bought(&mut h, "SLEEVE-1")[0].1, bom, "typed {typed}");
        assert_eq!(doc(&mut h).devices()[&k].accessories[0].line.counted_in(), ItemUnit::Metres);
        assert_eq!(read(&h), shown, "typed {typed}");
    }
}

/// +CP1's panel layout page open in the demo with nothing selected, so Properties shows its enclosure; and the
/// enclosure's id.
fn enclosure_in_panels(h: &mut H) -> ecad_model::EnclosureId {
    let made = run(h, "enclosure", json!({"location": "+CP1"}));
    run(h, "newpage", json!({"location": "+CP1"}));
    crate::common::to_panels(h);
    h.run_steps(6);
    ecad_model::EnclosureId::parse(made["enclosure"].as_str().unwrap()).unwrap()
}

/// Field `key` of an enclosure's one part line.
fn enclosure_field(key: &str) -> String {
    format!("ecad.project.detail.part.0.{key}")
}

/// An enclosure's part number may be all digits: it is a text, not a number.
#[test]
fn an_enclosures_part_number_may_be_all_digits() {
    let (_tmp, mut h, _) = demo("enclosure-digits");
    enclosure_in_panels(&mut h);
    type_into(&mut h, &enclosure_field("manufacturer_part_no"), "1054000");
    assert_eq!(h.state().panel.devices.store.refusal(), None);
    assert_eq!(bom_row(&mut h, "1054000")["qty"].as_u64(), Some(1));
}

/// An emptied maker or part number of an enclosure is cleared, and leaves the BOM.
#[test]
fn an_enclosures_part_is_cleared_by_emptying_its_fields() {
    let (_tmp, mut h, _) = demo("enclosure-cleared");
    let id = enclosure_in_panels(&mut h);
    run(&mut h, "enclosure", json!({"location": "+CP1", "manufacturer_part_no": "ES-9", "manufacturer": "Boxes"}));
    h.run_steps(4);
    assert_eq!(bom_row(&mut h, "ES-9")["manufacturer"], "Boxes");
    type_into(&mut h, &enclosure_field("manufacturer"), "");
    assert_eq!(doc(&mut h).enclosures()[&id].part.manufacturer(), None);
    assert!(!bom_row(&mut h, "ES-9").to_string().contains("Boxes"));
    type_into(&mut h, &enclosure_field("manufacturer_part_no"), "");
    assert_eq!(doc(&mut h).enclosures()[&id].part.manufacturer_part_no(), None);
    assert!(bought(&mut h, "ES-9").is_empty(), "nothing bought: no row");
}

/// Every field of an enclosure's part is typed in its Parts (BOM) and reaches its BOM row; emptied, it leaves it. With
/// no description of its own the row says its size. A pack that is no whole number is refused in words.
#[test]
fn an_enclosures_supplier_description_and_pack_reach_the_bom() {
    let (_tmp, mut h, _) = demo("enclosure-bought");
    let id = enclosure_in_panels(&mut h);
    run(&mut h, "report", crate::common::parts_list_with(&["supplier", "supplier_part_no"]));
    run(&mut h, "enclosure", json!({"location": "+CP1", "manufacturer_part_no": "ES-9"}));
    h.run_steps(4);
    let own = bom_row(&mut h, "ES-9")["description"].clone();
    let typed = [("supplier", "Shop A"), ("supplier_part_no", "1001"), ("description", "Steel box, grey"), ("pack_size", "10")];
    for (key, value) in typed {
        type_into(&mut h, &enclosure_field(key), value);
        assert_eq!(h.state().panel.devices.store.refusal(), None, "{key}");
    }
    let row = bom_row(&mut h, "ES-9");
    let words = row.to_string();
    assert_eq!(row["description"], "Steel box, grey");
    assert!(["Shop A", "1001", "\"pack_size\":\"10\""].iter().all(|v| words.contains(v)), "{words}");
    type_into(&mut h, &enclosure_field("pack_size"), "ten");
    assert!(h.state().panel.devices.store.refusal().is_some_and(|e| e.contains("whole number")));
    assert!(bom_row(&mut h, "ES-9").to_string().contains("\"pack_size\":\"10\""), "nothing written");
    for (key, _) in typed {
        type_into(&mut h, &enclosure_field(key), "");
    }
    let row = bom_row(&mut h, "ES-9");
    let words = row.to_string();
    assert_eq!(row["description"], own, "its size again");
    assert!(!["Shop A", "1001", "\"pack_size\":\"10\""].iter().any(|v| words.contains(v)), "{words}");
    let part = doc(&mut h).enclosures()[&id].part.clone();
    assert_eq!((part.supplier(), part.supplier_part_no(), &part.description, part.pack_size.is_empty()), (None, None, &None, true));
}

/// A rail's and a trunking run's supplier and description are typed beside their part number, reach the BOM row, which
/// counts metres, and leave it when emptied. A pack is not offered: a length comes in none.
#[test]
fn a_rails_and_a_trunking_runs_supplier_and_description_reach_the_bom() {
    use crate::common::has_key;
    let (_tmp, mut h, _) = demo("runs-bought");
    enclosure_in_panels(&mut h);
    run(&mut h, "report", crate::common::parts_list_with(&["supplier", "supplier_part_no"]));
    for (cmd, pn, y) in [("rail", "2005", 31.0), ("trunking", "TR-60", 11.0)] {
        let made = run(&mut h, cmd, json!({"location": "+CP1", "from": [20.0, y], "length": 300}));
        crate::panel::right_panel::select_item(&mut h, made["item"].as_str().unwrap());
        let field = |key: &str| format!("ecad.panel.{cmd}.part.{key}");
        type_into(&mut h, &field("manufacturer_part_no"), pn);
        let own = bom_row(&mut h, pn)["description"].clone();
        type_into(&mut h, &field("supplier"), "Shop B");
        type_into(&mut h, &field("description"), "Cut on site");
        let row = bom_row(&mut h, pn);
        assert_eq!((&row["description"], &row["unit"]), (&json!("Cut on site"), &json!("m")), "{row}");
        assert!(row.to_string().contains("Shop B"), "{row}");
        assert!(!has_key(&h, &field("pack_size")));
        type_into(&mut h, &field("supplier"), "");
        type_into(&mut h, &field("description"), "");
        let row = bom_row(&mut h, pn);
        assert_eq!(row["description"], own, "its own words again");
        assert!(!row.to_string().contains("Shop B"), "{row}");
    }
}

/// Pack sizes known on one device and not on another are one row still: how a part is sold is no difference between two of
/// it. Its Qty is what is needed, and the row knows every size.
#[test]
fn pack_sizes_known_on_one_line_are_the_rows() {
    let (_tmp, mut h, _) = demo("part-packs");
    let mut add = |tag: &str, pack_size: Value| {
        let d = doc(&mut h).components_tagged(tag)[0];
        run(
            &mut h,
            "partline",
            json!({"device": d.hex(), "add": {"manufacturer_part_no": "MS-10", "manufacturer": "Generic", "pack_size": pack_size}}),
        );
    };
    add("-K01", json!("10"));
    add("-Q01", Value::Null);
    add("-Q11", json!("1, 5"));
    let bom = run(&mut h, "bom", json!({"limit": 500, "group": "part"}));
    let rows: Vec<&Value> = bom["rows"].as_array().unwrap().iter().filter(|r| r["manufacturer_part_no"] == "MS-10").collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((&rows[0]["qty"], &rows[0]["pack_size"]), (&json!(3), &json!("1, 5, 10")));
}

/// A strip's terminals and accessories are bought from the supplier typed for them, as any part is: its number on the
/// BOM without its name could not be ordered.
#[test]
fn a_strips_terminals_and_accessories_show_their_supplier_on_the_bom() {
    let (_tmp, mut h, _) = demo("strip-supplier");
    let x = doc(&mut h).components_tagged("-X01")[0].hex();
    for (item, pn, shop) in [("feed-through", "FT-1", "Shop A"), ("end_stop", "ES-1", "Shop B")] {
        let p = json!({"strip": x, "item": item, "manufacturer_part_no": pn, "manufacturer": "Generic", "supplier": shop, "supplier_part_no": "77"});
        run(&mut h, "strippart", p);
    }
    run(&mut h, "accessory", json!({"strip": x, "at": "start", "items": ["end_stop"]}));
    let bom = run(&mut h, "bom", json!({"limit": 500, "columns": ["supplier_part_no"]}));
    for (pn, shop) in [("FT-1", "Shop A"), ("ES-1", "Shop B")] {
        let row = bom["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == pn).unwrap_or_else(|| panic!("{pn}: {bom}"));
        assert!(row.to_string().contains(shop), "{row}");
    }
}

/// An accessory just added is one piece of nothing yet: its description is empty in the panel, on the BOM, on its page
/// and in the CSV until one is typed.
#[test]
fn an_accessory_just_added_has_no_description() {
    use ecad_electrical::pages::generated::Laid;
    use ecad_electrical::reports::{BomView, Group};
    let (_tmp, mut h, _) = demo("accessory-blank");
    let k = k01_in_draw(&mut h);
    press(&mut h, "+ Accessory");
    let line = doc(&mut h).devices()[&k].accessories.first().cloned().expect("the new line");
    assert!(line.line.description.is_none(), "{line:?}");
    let descriptions = |h: &mut H| -> Vec<String> {
        run(h, "bom", json!({}));
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let (d, o) = (p.ledger.document(), p.reports());
            let at = o.bom(Group::Location).iter().position(|r| r.entries == [(ecad_electrical::reports::Owner::Device(k), 1)]).expect("its row");
            let mut out = Vec::new();
            for csv in [false, true] {
                let t = o.bom_table_with(Group::Location, BomView::default(), csv);
                out.push(t.rows[at][t.headers.iter().position(|x| *x == "Description").unwrap()].text.clone());
            }
            let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
            let l = Laid::of(d, page, ecad_model::GenKind::Report, Some(o));
            let col = l.cols.iter().position(|(n, _)| n == "Description").unwrap();
            // The page's rows but its headings are the BOM's, in order.
            out.push(l.rows.iter().filter(|r| !r.heading).nth(at).and_then(|r| r.cells.get(col)).cloned().unwrap_or_default());
            out
        })
        .unwrap()
    };
    assert_eq!(descriptions(&mut h), ["", "", ""]);
    type_into(&mut h, "ecad.inspector.part.1.description", "End cap");
    assert_eq!(descriptions(&mut h), ["End cap"; 3]);
}
