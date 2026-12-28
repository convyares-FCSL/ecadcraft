//! The drawing tools: what an agent reads of the active page's drawing, and running a command. Their definitions,
//! the check of their arguments, and [`read`], which answers the reads. `ecad-mcp` headless and the ECAD window use
//! the same [`read`], so both give the same reply.
//!
//! The definitions and the render follow CADCraft's MCP server (MIT OR Apache-2.0).
//!
//! Excluded: running a command ([`super::gate`]), and the ECAD tools ([`super::tools`]).

use std::sync::LazyLock;

use ecad_canvas::Session;
use ecad_canvas::doc::color::Rgb;
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_canvas::render::{self as pipeline, raster};
use ecad_electrical::ErrorKind;
use serde_json::{Value, json};

use super::tools;
use crate::ProjectError;

/// The tools defined here; every other name but an ECAD tool's is refused as unknown.
pub const TOOLS: &[&str] = &["execute", "list_commands", "inspect_drawing", "query_entities", "find_text", "render"];

/// Smallest and largest side of a rendered picture, in pixels.
const SIDE: (f64, f64) = (16.0, 8192.0);
/// The size of a picture nobody gave a size for.
const SIZE: (f64, f64) = (1600.0, 1000.0);

/// The tool definitions, as `tools/list` serves them.
pub fn definitions(writes: bool) -> Vec<Value> {
    let corners = || json!({"type": "array", "items": {"type": "array", "items": {"type": "number"}, "minItems": 2, "maxItems": 2}, "minItems": 2, "maxItems": 2});
    let count = || json!({"type": "integer", "minimum": 0});
    vec![
        json!({"name": "execute", "description": tools::execute_description(writes),
            "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}, "params": {"type": "object"}, "dry_run": {"type": "boolean"}}, "required": ["command"]}}),
        json!({"name": "list_commands", "description": tools::LIST_COMMANDS,
            "inputSchema": {"type": "object", "properties": {"filter": {"type": "string"}, "all": {"type": "boolean"}}}}),
        json!({"name": "inspect_drawing", "description": "Summary of the active page's drawing: entity counts, extents, layers, styles, blocks, selection, undo history and (optionally) entities with handles and geometry.",
            "inputSchema": {"type": "object", "properties": {"entities": {"type": "boolean"}, "limit": {"type": "integer"}}}}),
        json!({"name": "query_entities", "description": "The drawing's entities filtered by type (Line, Circle, Polyline…), layer, current selection (selected:true) and/or a window [[x0,y0],[x1,y1]] (objects whose geometry is inside or crosses it; crossing:false = entirely inside). xdata:true adds each entity's extended data {APP: [[code, value], …]}; an application name (or a list of names) keeps only the entities carrying that application's data and shows it. Returns count (all matches), returned (this page) and entities; page with offset and limit (default 500).",
            "inputSchema": {"type": "object", "properties": {"type": {"type": "string"}, "layer": {"type": "string"}, "selected": {"type": "boolean"},
                "window": corners(), "crossing": {"type": "boolean"}, "xdata": {"type": ["boolean", "string", "array"], "items": {"type": "string"}},
                "limit": count(), "offset": count()}}}),
        json!({"name": "render", "description": "The active page as a PNG, returned as an image content block (content[0].type is \"image\", not text): fitted to the extents by default, or just the area `window` [[x0,y0],[x1,y1]] (drawing units). With a window and no size the image is 1600 px wide with the window's shape. `background`: \"dark\" (the canvas; the default without a plot style), \"white\" (the default with one, as a plot prints on paper), \"paper\" or \"#rrggbb\"; colour 7 is drawn white on a dark background and black on a light one. `plot_style`: \"monochrome.ctb\" (every colour black); \"none\" (or \"\") draws every object with its own properties. An unknown background or plot style is refused.",
            "inputSchema": {"type": "object", "properties": {"width": {"type": "integer", "minimum": 16}, "height": {"type": "integer", "minimum": 16}, "fit": {"type": "boolean"},
                "window": corners(),
                "background": {"type": "string", "description": "\"dark\" (default without plot_style), \"white\" (default with one), \"paper\" or \"#rrggbb\""},
                "plot_style": {"type": "string", "description": "monochrome.ctb for everything in black; \"none\" or \"\" for the objects' own properties"}}}}),
        json!({"name": "find_text", "description": "The drawing's texts, also those of block attributes and multileaders, each with its text, insertion point `at`, height, rotation, style, layer and handle. Filter by `contains` (any case; `query` is the same filter), `layer` and/or `window` [[x0,y0],[x1,y1]] around the insertion points; page with offset and limit (default 200).",
            "inputSchema": {"type": "object", "properties": {"contains": {"type": "string"}, "query": {"type": "string"}, "layer": {"type": "string"},
                "window": corners(), "limit": count(), "offset": count()}}}),
    ]
}

/// Whether `v` fits the part of JSON Schema the definitions use.
fn fits(v: &Value, schema: &Value) -> bool {
    let is = |t: &str| match t {
        "string" => v.is_string(),
        // JSON Schema's integers include numbers such as 2.0.
        "integer" => v.as_f64().is_some_and(|f| f.fract() == 0.0),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "array" => v.is_array(),
        _ => v.is_object(),
    };
    let typed = match &schema["type"] {
        Value::String(t) => is(t),
        Value::Array(ts) => ts.iter().filter_map(Value::as_str).any(is),
        _ => true,
    };
    let len = v.as_array().map(|a| a.len() as u64);
    typed
        && schema["minimum"].as_f64().is_none_or(|m| v.as_f64().is_none_or(|f| f >= m))
        && schema["minItems"].as_u64().is_none_or(|m| len.is_none_or(|n| n >= m))
        && schema["maxItems"].as_u64().is_none_or(|m| len.is_none_or(|n| n <= m))
        && (schema["items"].is_null() || v.as_array().is_none_or(|a| a.iter().all(|i| fits(i, &schema["items"]))))
}

/// The arguments of tool `name` as an object, checked against its definition (`null` is not given).
///
/// # Errors
/// The invalid-params message.
pub fn arguments(name: &str, args: &Value) -> Result<Value, ProjectError> {
    let refused = |e: String| Err(ProjectError::of(ErrorKind::NeedsValue, e));
    // Made once: the tools do not change while ECAD runs.
    static TOOLS: LazyLock<Vec<Value>> = LazyLock::new(|| definitions(false));
    let Some(def) = TOOLS.iter().find(|d| d["name"] == name) else { return Err(ProjectError::not_found("tool", super::not_offered(name))) };
    let a = match args {
        Value::Null => json!({}),
        Value::Object(_) => args.clone(),
        _ => return refused(format!("`arguments` of `{name}` must be an object")),
    };
    let schema = &def["inputSchema"];
    for key in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
        if a[key].is_null() {
            return refused(format!("`{name}` needs `{key}`"));
        }
    }
    for (key, property) in schema["properties"].as_object().into_iter().flatten() {
        // The gate checks the rest of `execute`, and answers as the tool.
        let gated = name == "execute" && key != "command";
        if !gated && !a[key].is_null() && !fits(&a[key], property) {
            return refused(format!("`{key}` of `{name}` must match {property}"));
        }
    }
    Ok(a)
}

/// The entries of the command list `list` whose id, label or an alias contains `filter`, any case.
#[must_use]
pub fn matching(list: Value, filter: &str) -> Value {
    let filter = filter.to_ascii_lowercase();
    let has = |v: &Value| v.as_str().is_some_and(|s| s.to_ascii_lowercase().contains(&filter));
    match list {
        Value::Array(items) => {
            items.into_iter().filter(|c| has(&c["id"]) || has(&c["label"]) || c["aliases"].as_array().is_some_and(|a| a.iter().any(has))).collect()
        }
        other => other,
    }
}

/// Whether [`read`] answers `method`.
pub fn is_read(method: &str) -> bool {
    matches!(method, "drawing.inspect" | "engine.commands" | "ui.render" | "ping")
}

/// Answer a control method that only reads the drawing in `session`.
///
/// # Errors
/// The method is not a read ([`is_read`]), no page is open, or a parameter is refused.
pub fn read(session: &mut Session, method: &str, params: &Value) -> Result<Value, ProjectError> {
    if matches!(method, "drawing.inspect" | "ui.render") {
        crate::commands::follow_reports(session);
    }
    match method {
        "drawing.inspect" => crate::agent::run(session, "drawing.inspect", params),
        "engine.commands" => Ok(ecad_canvas::command_specs().iter().map(|c| serde_json::to_value(c.info(session)).unwrap_or_default()).collect()),
        "ui.render" => render(session, params),
        "ping" => Ok(json!("pong")),
        other => Err(ProjectError::refused(super::bridge::not_offered(other))),
    }
}

/// The area `[[x0, y0], [x1, y1]]` names, when it is one.
fn area(v: &Value) -> Option<Bounds2> {
    let corner = |i: usize| {
        let (x, y) = (v[i][0].as_f64()?, v[i][1].as_f64()?);
        (x.is_finite() && y.is_finite()).then(|| Vec2::new(x, y))
    };
    let b = Bounds2::new(corner(0)?, corner(1)?);
    (b.width() > 0.0 && b.height() > 0.0).then_some(b)
}

/// What a picture is drawn on, and whether all of it is black.
struct RenderLook {
    background: Rgb,
    mono: bool,
}

const WHITE: Rgb = Rgb(255, 255, 255);

impl RenderLook {
    /// The `background` and `plot_style` asked for; neither: colours on the dark canvas.
    fn from_params(p: &Value) -> Result<RenderLook, ProjectError> {
        let text = |key: &str| match p.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.trim().to_ascii_lowercase())),
            Some(_) => Err(ProjectError::of(ErrorKind::NeedsValue, format!("`{key}` must be a string"))),
        };
        let shown = |v: &str| v.chars().take(40).collect::<String>();
        let mono = match text("plot_style")?.as_deref() {
            None | Some("" | "none") => false,
            Some("monochrome.ctb" | "monochrome") => true,
            Some(other) => {
                return Err(ProjectError::of(ErrorKind::NeedsValue, format!("unknown plot style `{}`: use none or monochrome.ctb", shown(other))));
            }
        };
        let paper = if mono { WHITE } else { raster::RasterOptions::DARK_BACKGROUND };
        let background = match text("background")?.as_deref() {
            None => paper,
            Some("dark") => raster::RasterOptions::DARK_BACKGROUND,
            Some("white" | "paper") => WHITE,
            Some(v) => v.starts_with('#').then(|| Rgb::parse_hex(v)).flatten().ok_or_else(|| {
                ProjectError::of(
                    ErrorKind::NeedsValue,
                    format!(
                        "unknown background `{}`: use \"dark\" (the default), \"white\" (the default in black), \"paper\" or \"#rrggbb\"",
                        shown(v)
                    ),
                )
            })?,
        };
        Ok(RenderLook { background, mono })
    }
}

/// `ui.render`: the active page as a PNG, `{pngBase64, width, height, truncated}`.
fn render(session: &Session, p: &Value) -> Result<Value, ProjectError> {
    let st = session.state().map_err(|e| ProjectError::not_found("page", e.to_string()))?;
    let window = area(&p["window"]);
    let look = RenderLook::from_params(p)?;
    let options = pipeline::Options { view: window, transparency: session.settings.transparency_display, mono: look.mono, ..Default::default() };
    let list = pipeline::build(&st.doc, &options);
    let given = |key: &str| p[key].as_f64();
    let side = |key: &str, default: f64| given(key).unwrap_or(default).clamp(SIDE.0, SIDE.1) as u32;
    let (width, height) = (side("width", SIZE.0), side("height", SIZE.1));
    let view = match &window {
        Some(w) => raster::View::of_window(w, given("width").map(|x| x as u32), given("height").map(|x| x as u32)),
        None if p["fit"].as_bool().unwrap_or(true) => raster::View::fit(&list.bounds, width, height, 0.05),
        None => {
            let v = st.view();
            raster::View { center: v.center, scale: f64::from(height) / v.height.max(1e-12), width, height }
        }
    };
    let png = raster::render_png(&list, &view, &raster::RasterOptions { background: look.background, ..raster::RasterOptions::default() })
        .ok_or_else(|| ProjectError::of(ErrorKind::Failed, "render failed"))?;
    Ok(json!({"pngBase64": crate::export::printbook::base64(&png), "width": view.width, "height": view.height, "truncated": list.truncated}))
}
