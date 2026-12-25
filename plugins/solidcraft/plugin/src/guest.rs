//! The plugin's side of the WebAssembly glue, hand-written and free of `unsafe`: a [`Host`] over SolidCraft's
//! imports and the `entry` export that runs [`crate::execute`]. The generated bindings are in `bindings`.

use serde_json::Value;

use crate::bindings::craft::plugin::types::{CommandFailure, FieldFailure, PluginError};
use crate::bindings::craft::plugin::ui::{
    Declarations, DesignKind, DockZone, Layout, Node, PanelSpec, RibbonGroup, RibbonTab, UiEvent, Widget, WorkspaceSpec,
};
use crate::bindings::craft::plugin::{commands, control, files};
use crate::bindings::exports::craft::plugin::{entry, ui_provider};
use crate::{Error, Host};

/// The component's export: `bindings` exports it.
pub(crate) struct Plugin;

struct Guest;

/// The manifest, which declares the panel and the workspace; SolidCraft wants the same from [`ui_provider::Guest::describe`].
const MANIFEST: &str = include_str!("../../package/plugin.json");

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

    fn cancelled(&mut self) -> bool {
        control::cancelled()
    }
}

impl entry::Guest for Plugin {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        crate::execute(&mut Guest, &entry, &params).map_err(to_host)
    }
}

/// The panel holds only text and the ribbon runs the entries, so there is no event to act on.
impl ui_provider::Guest for Plugin {
    fn describe() -> Declarations {
        let manifest: Value = serde_json::from_str(MANIFEST).unwrap_or_default();
        declared(&manifest["runtime"]["ui"])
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

/// The manifest's `runtime.ui` as SolidCraft's records. It reads what this manifest uses: groups and text.
fn declared(ui: &Value) -> Declarations {
    let index = |v: &Value| v.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or_default();
    let widget = |v: &Value| match &v["widget"]["group"] {
        Value::Array(_) => Widget::Group(list(&v["widget"]["group"], index)),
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
