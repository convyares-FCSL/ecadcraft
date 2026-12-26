//! The plugin's side of the WebAssembly glue, hand-written and free of `unsafe`: a [`Host`] over SolidCraft's
//! imports and the `entry` export that runs [`crate::execute`]. The generated bindings are in `bindings`.

use serde_json::Value;

use crate::bindings::craft::plugin::types::{CommandFailure, Datum, FieldFailure, PluginError, Value as Cell};
use crate::bindings::craft::plugin::ui::{
    self, ButtonSpec, Column, Declarations, DesignKind, DockZone, Layout, ListSpec, Node, PanelSpec, RibbonGroup, RibbonTab, SelectionMode,
    TableSpec, UiEvent, Widget, WorkspaceSpec,
};
use crate::bindings::craft::plugin::{commands, control, files, folders, forms, log, storage};
use crate::bindings::exports::craft::plugin::{entry, ui_provider};
use crate::links::Row;
use crate::panels::{self, DEVICES_PANEL, Kind, UI, WAITING_PANEL, Zone};
use crate::waiting::{Waiting, project_word};
use crate::{Error, Host};

/// The component's export: `bindings` exports it.
pub(crate) struct Plugin;

struct Guest;

/// Where the lists and tables of the plugin's panels read their rows.
const LAST_RUN: &str = "/last_run";
const WAITING: &str = "/waiting";
const STATE: &str = "/state";
const DEVICES: &str = "/devices";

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

    fn run_text(&mut self, command: &str, args: &Value) -> Result<String, Error> {
        commands::run(command, &args.to_string()).map_err(from_host)
    }

    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, Error> {
        files::read_file(grant, path).map_err(from_host)
    }

    fn write_file(&mut self, grant: &str, path: &str, data: &[u8]) -> Result<(), Error> {
        files::write_file(grant, path, data).map_err(from_host)
    }

    fn read_piece(&mut self, field: &str, path: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        folders::read(field, path, offset, len).map_err(from_host)
    }

    fn put_blob(&mut self, name: &str, data: &[u8], append: bool) -> Result<(), Error> {
        storage::put_blob(name, data, false, append).map(|_| ()).map_err(from_host)
    }

    fn get_blob(&mut self, name: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error> {
        storage::get_blob(None, name, offset, len).map_err(from_host)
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
        let _ = ui::clear_data(WAITING_PANEL).and_then(|()| ui::set_data(WAITING_PANEL, &last_run.chain(table).collect::<Vec<_>>()));
    }

    fn show_devices(&mut self, lines: &[String], rows: Option<&[Row]>) {
        let cell = |path: String, text: &str| Datum { path, value: Cell::Text(text.to_string()) };
        let mut cells = Vec::with_capacity(2 * lines.len() + 7 * rows.map_or(0, <[Row]>::len));
        for (i, line) in lines.iter().enumerate() {
            cells.push(cell(format!("{STATE}/{i}/id"), &i.to_string()));
            cells.push(cell(format!("{STATE}/{i}/label"), line));
        }
        for (i, r) in rows.into_iter().flatten().enumerate() {
            let of = [
                ("id", &r.id),
                ("tag", &r.tag),
                ("description", &r.description),
                ("part_number", &r.part_number),
                ("location", &r.location),
                ("part", &r.part),
                ("drawn", &r.drawn),
            ];
            cells.extend(of.map(|(key, text)| cell(format!("{DEVICES}/{i}/{key}"), text)));
        }
        let cleared = if rows.is_some() { ui::clear_data(DEVICES_PANEL) } else { Ok(()) };
        // As with the other panel, one that cannot show it does not undo the run.
        let _ = cleared.and_then(|()| ui::set_data(DEVICES_PANEL, &cells));
    }

    fn note(&mut self, cause: &str) {
        log::log(log::Level::Info, cause);
    }

    fn open_form(&mut self, entry: &str, values: &Value) -> Result<(), Error> {
        forms::open(entry, &values.to_string()).map_err(from_host)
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
        declared()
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

fn texts(of: &[&str]) -> Vec<String> {
    of.iter().map(|s| (*s).to_string()).collect()
}

fn zone(z: Zone) -> DockZone {
    match z {
        Zone::Left => DockZone::Left,
        Zone::Right => DockZone::Right,
        Zone::Bottom => DockZone::Bottom,
    }
}

/// [`UI`] as SolidCraft's records.
fn declared() -> Declarations {
    let maybe = |v: Option<&str>| v.map(str::to_string);
    let button = |b: &panels::Button| ButtonSpec { label: b.label.into(), icon: maybe(b.icon), entry: b.entry.into() };
    let column = |c: &panels::Column| Column { key: c.key.into(), label: c.label.into(), unit: maybe(c.unit) };
    let widget = |w: &panels::Widget| match w {
        panels::Widget::Group(of) => Widget::Group(of.to_vec()),
        panels::Widget::Text(text) => Widget::Text((*text).into()),
        panels::Widget::Toolbar(of) => Widget::Toolbar(of.iter().map(button).collect()),
        panels::Widget::Table(t) => Widget::Table(TableSpec {
            bind: t.bind.into(),
            row_id: t.row_id.into(),
            columns: t.columns.iter().map(column).collect(),
            select: match t.select {
                panels::Pick::Single => SelectionMode::Single,
                panels::Pick::Multi => SelectionMode::Multi,
            },
            on_select: maybe(t.on_select),
            on_edit: maybe(t.on_edit),
        }),
        panels::Widget::ItemList(l) => Widget::ItemList(ListSpec { bind: l.bind.into(), on_select: maybe(l.on_select) }),
    };
    let panel = |p: &panels::Panel| PanelSpec {
        id: p.id.into(),
        title: p.title.into(),
        zones: p.zones.iter().copied().map(zone).collect(),
        layout: Layout { root: p.layout.root, nodes: p.layout.nodes.iter().map(|n| Node { widget: widget(&n.widget) }).collect() },
    };
    let group = |g: &panels::Group| RibbonGroup { name: g.name.into(), entries: texts(g.entries) };
    let kind = |k: &Kind| match k {
        Kind::Part => DesignKind::Part,
        Kind::Assembly => DesignKind::Assembly,
        Kind::Drawing => DesignKind::Drawing,
    };
    let workspace = |w: &panels::Workspace| WorkspaceSpec {
        id: w.id.into(),
        name: w.name.into(),
        icon: w.icon.into(),
        applies_to: w.applies_to.iter().map(kind).collect(),
        ribbon: w.ribbon.iter().map(|t| RibbonTab { name: t.name.into(), groups: t.groups.iter().map(group).collect() }).collect(),
        panels: w.panels.iter().map(|(z, of)| (zone(*z), texts(of))).collect(),
        builtin_panels: texts(w.builtin_panels),
        on_enter: maybe(w.on_enter),
        on_exit: maybe(w.on_exit),
    };
    Declarations {
        ui_version: UI.ui_version,
        panels: UI.panels.iter().map(panel).collect(),
        workspaces: UI.workspaces.iter().map(workspace).collect(),
    }
}
