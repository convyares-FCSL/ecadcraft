//! The design tokens document and the constants agree: every row of the
//! "Tokens" tables names a constant and shows its value, and every constant has a row. The "Drawing style" tables after them are checked by `ecad-drawing-style`'s
//! own test; the `ecad.*` rows after those are retired and not checked.

use std::collections::BTreeMap;

use {
    ecad_widgets::tokens::Icon, ecad_widgets::tokens::line, ecad_widgets::tokens::radius, ecad_widgets::tokens::shadow, ecad_widgets::tokens::size,
    ecad_widgets::tokens::space, ecad_widgets::tokens::ui_type, ecad_widgets::tokens::wheel,
};

const DOC: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/reference/tokens.md"));

/// The checked part of the doc: from `# Tokens` to the next top-level heading.
fn checked_part(doc: &str) -> &str {
    let start = doc.find("\n# Tokens\n").map_or(0, |i| i + 1);
    let rest = doc.get(start + 1..).unwrap_or_default();
    let end = rest.find("\n# ").map_or(rest.len(), |i| i + 1);
    rest.get(..end).unwrap_or(rest)
}

/// Each table row whose first cell is a quoted token name: the name and the other cells, with
/// backticks removed.
fn doc_rows(text: &str) -> Vec<(String, Vec<String>)> {
    text.lines()
        .filter(|l| l.starts_with("| `"))
        .map(|l| {
            let cells: Vec<String> = l.trim().trim_matches('|').split('|').map(|c| c.trim().trim_matches('`').to_string()).collect();
            let name = cells.first().cloned().unwrap_or_default();
            (name, cells.into_iter().skip(1).collect())
        })
        .collect()
}

fn px(v: f32) -> String {
    format!("{v} px")
}
/// `WorkspaceDraw` → `workspace_draw`.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Every constant as `name → the cells its row must start with`.
fn constants() -> BTreeMap<String, Vec<String>> {
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut put = |name: String, cells: Vec<String>| {
        assert!(m.insert(name.clone(), cells).is_none(), "constant {name} listed twice");
    };
    // Each colour's value in every theme, in the themes' order.
    let themes = ecad_widgets::tokens::THEMES;
    for (i, (name, _)) in ecad_widgets::tokens::LIGHT.rows().into_iter().enumerate() {
        put(name.into(), themes.iter().filter_map(|t| t.rows().get(i).map(|(_, c)| c.to_token())).collect());
    }
    put("shell.word".into(), themes.iter().map(|t| t.word.into()).collect());
    put("shell.dark".into(), themes.iter().map(|t| if t.dark { "dark" } else { "light" }.into()).collect());
    put("shell.page".into(), themes.iter().map(|t| t.page.word.into()).collect());
    put("shell.pill".into(), themes.iter().map(|t| format!("{} %", t.pill_percent)).collect());
    for (name, v) in ecad_widgets::tokens::fade::ALL {
        put(name.into(), vec![format!("{} %", (v * 100.0).round())]);
    }
    for h in ecad_widgets::tokens::hue::ALL.into_iter().chain([ecad_widgets::tokens::hue::MOVED]) {
        put(h.name.into(), vec![h.dark.to_token(), h.light.to_token()]);
    }
    for (name, s) in ui_type::ALL {
        put(name.into(), vec![format!("{} / {} px", s.size, s.line), s.weight.to_string()]);
    }
    for (name, v) in space::ALL.iter().chain(size::ALL.iter()).chain(radius::ALL.iter()).chain(line::PX.iter()) {
        put((*name).into(), vec![px(*v)]);
    }
    put("radius.pill".into(), vec!["full".into()]);
    put("wheel.outer_radius".into(), vec![px(wheel::OUTER_RADIUS)]);
    put("wheel.inner_radius".into(), vec![px(wheel::INNER_RADIUS)]);
    put("wheel.slots".into(), vec![wheel::SLOTS.to_string()]);
    put("wheel.slot".into(), vec![format!("{} deg", wheel::SLOT_DEGREES)]);
    put("wheel.gap".into(), vec![format!("{} deg", wheel::GAP_DEGREES)]);
    put("shadow.offset".into(), vec![format!("{} {}", shadow::OFFSET_X, px(shadow::OFFSET_Y))]);
    put("shadow.blur".into(), vec![px(shadow::BLUR)]);
    put("shadow.scrim".into(), vec![shadow::SCRIM.to_token()]);
    for icon in Icon::ALL {
        put(format!("icon.{}", snake(&format!("{icon:?}"))), vec![icon.name().into()]);
    }
    m
}

#[test]
fn every_token_row_equals_its_constant() {
    let rows = doc_rows(checked_part(DOC));
    assert!(rows.len() > 100, "the Tokens tables were found ({} rows)", rows.len());
    let expected = constants();
    let mut seen = BTreeMap::new();
    let mut problems = Vec::new();
    for (name, cells) in &rows {
        if seen.insert(name.clone(), ()).is_some() {
            problems.push(format!("{name}: two rows"));
            continue;
        }
        match expected.get(name) {
            None => problems.push(format!("{name}: a row with no constant")),
            Some(want) => {
                let got: Vec<String> = cells.iter().take(want.len()).cloned().collect();
                if &got != want {
                    problems.push(format!("{name}: doc {got:?}, code {want:?}"));
                }
            }
        }
    }
    for name in expected.keys() {
        if !seen.contains_key(name) {
            problems.push(format!("{name}: a constant with no row"));
        }
    }
    assert!(problems.is_empty(), "tokens.md and ecad_widgets::tokens differ:\n  {}", problems.join("\n  "));
}

/// The legacy `ecad.*` rows are outside the checked part, and stay in the file.
#[test]
fn the_legacy_rows_are_kept_outside_the_checked_tables() {
    assert!(!checked_part(DOC).contains("`ecad."), "no ecad.* token row in the checked tables");
    for kept in ["`ecad.terminal`", "`ecad.provisional`", "`ecad.text-tag`", "`ecad.history-lane`", "`ecad.flagged`"] {
        assert!(DOC.contains(kept), "{kept} kept until U4a");
    }
}
