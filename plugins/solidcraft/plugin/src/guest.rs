//! The plugin's side of the WebAssembly glue, hand-written and free of `unsafe`: a [`Host`] over SolidCraft's
//! imports and the `entry` export that runs [`crate::execute`]. The generated bindings are in `bindings`.

use serde_json::{Value, json};

use crate::bindings::craft::plugin::types::{CommandFailure, Datum, FieldFailure, PluginError, Value as Cell};
use crate::bindings::craft::plugin::ui::{
    self, Column, Declarations, DesignKind, DockZone, Field, FieldKind, FormSpec, Layout, Node, PanelSpec, RibbonGroup, RibbonTab, SelectionMode,
    TableSpec, UiEvent, Widget, WorkspaceSpec,
};
use crate::bindings::craft::plugin::{commands, control, design_state, files, folders, forms, log, storage, user_storage};
use crate::bindings::exports::craft::plugin::{entry, ui_provider};
use crate::list::Row;
use crate::panels::{self, Kind, MESSAGES, PANEL, UI, Zone};
use crate::{Error, Host};

/// The component's export: `bindings` exports it.
pub(crate) struct Plugin;

struct Guest;

/// Where the table of each panel reads its rows.
const ROWS: &str = "/rows";
/// Where the panel reads its status line.
const STATUS: &str = "/status/text";
/// The key of the one thing kept in the plugin's settings.
const KEPT: &str = "pick";

/// SolidCraft's own id of the design that is open.
fn open_design() -> Result<Value, Error> {
    let token = design_state::get_token().map_err(from_host)?;
    let token: Value = serde_json::from_str(&token).map_err(|e| Error::Other(format!("the design's id is not JSON ({e})")))?;
    Ok(token["document_id"].clone())
}

/// Put `cells` in the panel `id` in place of what it shows.
fn fill(id: &str, cells: &[Datum]) {
    // The run is done: a panel that cannot show it does not undo it.
    let _ = ui::clear_data(id).and_then(|()| ui::set_data(id, cells));
}

fn cell(path: String, text: &str) -> Datum {
    Datum { path, value: Cell::Text(text.to_string()) }
}

fn cells_of(rows: &[Row]) -> Vec<Datum> {
    let cells = rows.iter().enumerate();
    cells
        .flat_map(|(i, r)| {
            let indent = Datum { path: format!("{ROWS}/{i}/indent"), value: Cell::Integer(r.indent()) };
            [cell(format!("{ROWS}/{i}/id"), &r.id()), cell(format!("{ROWS}/{i}/text"), &r.text()), indent]
        })
        .collect()
}

fn fill_messages(message: &str) {
    let lines = crate::message_lines(message);
    let cells = lines.iter().enumerate();
    fill(
        MESSAGES,
        &cells.flat_map(|(i, l)| [cell(format!("{ROWS}/{i}/id"), &i.to_string()), cell(format!("{ROWS}/{i}/text"), l)]).collect::<Vec<_>>(),
    );
}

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
        fill_messages(message);
    }

    fn show(&mut self, status: &str, rows: &[Row]) {
        let mut cells = cells_of(rows);
        cells.push(cell(STATUS.into(), status));
        fill(PANEL, &cells);
    }

    fn show_status(&mut self, status: &str) {
        // As in `fill`; the rows are not cleared.
        let _ = ui::set_data(PANEL, &[cell(STATUS.into(), status)]);
    }

    fn open_list(&mut self) -> Result<(), Error> {
        ui::show_panel(PANEL, true).map_err(from_host)
    }

    fn close_panels(&mut self) -> Result<(), Error> {
        [PANEL, MESSAGES].into_iter().try_for_each(|p| ui::show_panel(p, false)).map_err(from_host)
    }

    fn open_messages(&mut self, message: &str) -> Result<(), Error> {
        fill_messages(message);
        ui::show_panel(MESSAGES, true).map_err(from_host)
    }

    fn remember(&mut self, value: &Value) -> Result<(), Error> {
        let kept = json!({"design": open_design()?, "value": value});
        user_storage::set(KEPT, &kept.to_string()).map_err(from_host)
    }

    fn remembered(&mut self) -> Result<Option<Value>, Error> {
        let kept = user_storage::get(KEPT).map_err(from_host)?.and_then(|text| serde_json::from_str::<Value>(&text).ok());
        let design = open_design()?;
        Ok(kept.filter(|k| k["design"] == design).map(|mut k| k["value"].take()))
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

/// The panel's rows run entries, which get the event as their parameters, so there is nothing to do here.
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
    let column = |c: &panels::Column| Column { key: c.key.into(), label: c.label.into(), unit: maybe(c.unit) };
    let widget = |w: &panels::Widget| match w {
        panels::Widget::Group(of) => Widget::Group(of.to_vec()),
        panels::Widget::Text(text) => Widget::Text((*text).into()),
        panels::Widget::Form(f) => Widget::Form(FormSpec {
            bind: f.bind.into(),
            fields: f
                .fields
                .iter()
                .map(|f| Field { key: f.key.into(), label: f.label.into(), kind: FieldKind::Text, choices: Vec::new(), on_change: None })
                .collect(),
        }),
        panels::Widget::Table(t) => Widget::Table(TableSpec {
            bind: t.bind.into(),
            row_id: t.row_id.into(),
            columns: t.columns.iter().map(column).collect(),
            select: match t.select {
                panels::Pick::None => SelectionMode::None,
                panels::Pick::Single => SelectionMode::Single,
            },
            on_select: maybe(t.on_select),
            on_edit: maybe(t.on_edit),
        }),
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
