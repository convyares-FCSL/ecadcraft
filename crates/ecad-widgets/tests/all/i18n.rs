//! The context-held translator: English as written with none installed, the installed one otherwise,
//! and one context's translator never seen by another.

use ecad_widgets::i18n;

fn upper(s: &str) -> &str {
    match s {
        "Search" => "SEARCH",
        "Page {n} of {all}" => "{all} / {n}",
        _ => s,
    }
}

fn count_both(n: u64, one: &str, other: &str) -> String {
    format!("{n}:{one}|{other}")
}

#[test]
fn with_no_translator_the_english_is_shown_as_written() {
    let ctx = egui::Context::default();
    assert_eq!(i18n::t(&ctx, "Search"), "Search");
    assert_eq!(i18n::format(&ctx, "Page {n} of {all}", &[("n", "2".into()), ("all", "5".into())]), "Page 2 of 5");
    assert_eq!(i18n::format(&ctx, "Kept {x} and {", &[("n", "2".into())]), "Kept {x} and {");
    assert_eq!(i18n::count(&ctx, 1, "{n} row", "{n} rows"), "1 row");
    assert_eq!(i18n::count(&ctx, 3, "{n} row", "{n} rows"), "3 rows");
}

#[test]
fn the_installed_translator_is_used_in_its_own_context_only() {
    let ctx = egui::Context::default();
    let other = egui::Context::default();
    i18n::install(&ctx, upper, count_both);
    assert_eq!(i18n::t(&ctx, "Search"), "SEARCH");
    assert_eq!(i18n::format(&ctx, "Page {n} of {all}", &[("n", "2".into()), ("all", "{n}".into())]), "{n} / 2");
    assert_eq!(i18n::count(&ctx, 2, "{n} row", "{n} rows"), "2:{n} row|{n} rows");
    assert_eq!(i18n::t(&other, "Search"), "Search");
}
