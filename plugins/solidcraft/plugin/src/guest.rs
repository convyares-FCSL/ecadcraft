//! The plugin's side of the WebAssembly glue, hand-written and free of `unsafe`: a [`Host`] over SolidCraft's
//! imports and the `entry` export that runs [`crate::execute`]. The generated bindings are in `bindings`.

use serde_json::Value;

use crate::bindings::craft::plugin::types::{CommandFailure, Datum, FieldFailure, PluginError, Value as Cell};
use crate::bindings::craft::plugin::ui::{
    self, ButtonSpec, Column, Declarations, DesignKind, DockZone, Layout, ListSpec, Node, PanelSpec, RibbonGroup, RibbonTab, SelectionMode,
    TableSpec, UiEvent, Widget, WorkspaceSpec,
};
use crate::bindings::craft::plugin::{commands, control, files, forms, log};
use crate::bindings::exports::craft::plugin::{entry, ui_provider};
use crate::waiting::{Waiting, project_word};
use crate::{Error, Host};

/// The component's export: `bindings` exports it.
pub(crate) struct Plugin;

struct Guest;

/// The manifest's panel, and where the list in it that shows the last result and its table of panels waiting read their rows.
const PANEL: &str = "guide";
const LAST_RUN: &str = "/last_run";
const WAITING: &str = "/waiting";

fn from_host(e: PluginError) -> Error {
    match e {
        PluginError::PermissionDenied(s) => Error::Permission(s),
        PluginError::CommandFailed(c) => Error::Command { command: c.command, reason: c.reason },
        PluginError::LimitExceeded(s) => Error::Limit(s),
        PluginError::InvalidManifest(f) => Error::Other(format!("{}: {}", f.field, f.reason)),
        PluginError::InvalidInput(f) => Error::Invalid { field: f.field, reason: f.reason },
        PluginError::Trap(s) => Error::Other(s),
        PluginError::Cancelled => Error::Cancelled,
        PluginError::Unsupported(s) => Error::Unsupported(s),
    }
}

fn to_host(e: Error) -> PluginError {
    match e {
        Error::Invalid { field, reason } => PluginError::InvalidInput(FieldFailure { field, reason }),
        Error::Unsupported(s) => PluginError::Unsupported(s),
        Error::Command { command, reason } => PluginError::CommandFailed(CommandFailure { command, reason }),
        Error::Permission(s) => PluginError::PermissionDenied(s),
        Error::Limit(s) => PluginError::LimitExceeded(s),
        Error::Cancelled => PluginError::Cancelled,
        Error::Other(s) => PluginError::Trap(s),
    }
}

impl Host for Guest {
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error> {
        let reply = commands::run(command, &args.to_string()).map_err(from_host)?;
        serde_json::from_str(&reply).map_err(|e| Error::command(command, format!("its reply is not JSON ({e})")))
    }

    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, Error> {
        files::read_file(grant, path).map_err(from_host)
    }

    fn write_file(&mut self, grant: &str, path: &str, data: &[u8]) -> Result<(), Error> {
        files::write_file(grant, path, data).map_err(from_host)
    }

    fn progress(&mut self, fraction: f32, message: &str) {
        control::progress(fraction, message);
    }

    fn say(&mut self, message: &str) {
        // The finish message shows the last line logged as a warning, and none of a lower level.
        log::log(log::Level::Warn, message);
    }

    fn show(&mut self, lines: &[String], waiting: &[Waiting]) {
        let last_run = lines.iter().enumerate().flat_map(|(i, line)| {
            let cell = |key: &str, text: String| Datum { path: format!("{LAST_RUN}/{i}/{key}"), value: Cell::Text(text) };
            [cell("id", i.to_string()), cell("label", line.clone())]
        });
        let table = waiting.iter().enumerate().flat_map(|(i, w)| {
            let cell = |key: &str, value: Cell| Datum { path: format!("{WAITING}/{i}/{key}"), value };
            [
                cell("file", Cell::Text(w.file.clone())),
                cell("project", Cell::Text(project_word(w.project.title.as_deref()).to_string())),
                cell("panel", Cell::Text(w.designation.clone())),
                cell("devices", Cell::Integer(i64::try_from(w.devices).unwrap_or(i64::MAX))),
                cell("exported", Cell::Text(w.exported_at())),
            ]
        });
        // The run is done: a panel that cannot show it does not undo it.
        let _ = ui::clear_data(PANEL).and_then(|()| ui::set_data(PANEL, &last_run.chain(table).collect::<Vec<_>>()));
    }

    fn note(&mut self, cause: &str) {
        log::log(log::Level::Info, cause);
    }

    fn open_form(&mut self, entry: &str) -> Result<(), Error> {
        forms::open(entry, "{}").map_err(from_host)
    }

    fn cancelled(&mut self) -> bool {
        control::cancelled()
    }
}

impl entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        crate::execute(&mut Guest, &entry, &params).map_err(to_host)
    }
}

/// The panel's buttons and rows run entries, which get the event as their parameters, so there is nothing to do here.
impl ui_provider::Guest for Plugin {
    fn describe() -> Declarations {
        declared(&crate::manifest_ui())
    }

    fn on_event(_event: UiEvent) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }

    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}

fn list<T>(v: &Value, of: impl Fn(&Value) -> T) -> Vec<T> {
    v.as_array().into_iter().flatten().map(of).collect()
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn zone(v: &Value) -> DockZone {
    match v.as_str() {
        Some("left") => DockZone::Left,
        Some("bottom") => DockZone::Bottom,
        _ => DockZone::Right,
    }
}

/// The manifest's `runtime.ui` as SolidCraft's records. It reads what this manifest uses: groups, toolbars, tables, lists and
/// text.
fn declared(ui: &Value) -> Declarations {
    let index = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or_default();
    let maybe = |v: &Value| v.as_str().map(str::to_string);
    let button = |b: &Value| ButtonSpec { label: text(&b["label"]), icon: maybe(&b["icon"]), entry: text(&b["entry"]) };
    let column = |c: &Value| Column { key: text(&c["key"]), label: text(&c["label"]), unit: maybe(&c["unit"]) };
    let table = |t: &Value| TableSpec {
        bind: text(&t["bind"]),
        row_id: text(&t["row_id"]),
        columns: list(&t["columns"], column),
        select: match t["select"].as_str() {
            Some("single") => SelectionMode::Single,
            Some("multi") => SelectionMode::Multi,
            _ => SelectionMode::None,
        },
        on_select: maybe(&t["on_select"]),
        on_edit: maybe(&t["on_edit"]),
    };
    let widget = |v: &Value| match v["widget"].as_object().and_then(|w| w.iter().next()) {
        Some((kind, of)) if kind == "group" => Widget::Group(list(of, index)),
        Some((kind, of)) if kind == "toolbar" => Widget::Toolbar(list(of, button)),
        Some((kind, of)) if kind == "table" => Widget::Table(table(of)),
        Some((kind, of)) if kind == "item-list" => Widget::ItemList(ListSpec { bind: text(&of["bind"]), on_select: maybe(&of["on_select"]) }),
        _ => Widget::Text(text(&v["widget"]["text"])),
    };
    let panel = |p: &Value| PanelSpec {
        id: text(&p["id"]),
        title: text(&p["title"]),
        zones: list(&p["zones"], zone),
        layout: Layout { root: index(&p["layout"]["root"]), nodes: list(&p["layout"]["nodes"], |n| Node { widget: widget(n) }) },
    };
    let group = |g: &Value| RibbonGroup { name: text(&g["name"]), entries: list(&g["entries"], text) };
    let kind = |k: &Value| match k.as_str() {
        Some("assembly") => DesignKind::Assembly,
        Some("sketch") => DesignKind::Sketch,
        Some("drawing") => DesignKind::Drawing,
        _ => DesignKind::Part,
    };
    let workspace = |w: &Value| WorkspaceSpec {
        id: text(&w["id"]),
        name: text(&w["name"]),
        icon: text(&w["icon"]),
        applies_to: list(&w["applies_to"], kind),
        ribbon: list(&w["ribbon"], |t| RibbonTab { name: text(&t["name"]), groups: list(&t["groups"], group) }),
        panels: list(&w["panels"], |p| (zone(&p[0]), list(&p[1], text))),
        builtin_panels: list(&w["builtin_panels"], text),
        on_enter: w["on_enter"].as_str().map(str::to_string),
        on_exit: w["on_exit"].as_str().map(str::to_string),
    };
    Declarations { ui_version: index(&ui["ui_version"]), panels: list(&ui["panels"], panel), workspaces: list(&ui["workspaces"], workspace) }
}
