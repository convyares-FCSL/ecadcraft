//! The canvas's own commands an agent may run on an ECAD project, each marked read or write ([`CANVAS_COMMANDS`]). The rest
//! are refused for agents ([`crate::agent::policy::check`]).
//!
//! # Semantics
//! - A command on this list runs exactly as for a person: the project records it as an edit of the page or refuses it in its
//!   own words.
//! - A command added to the canvas fails the test below until it is reviewed: offered here, refused in
//!   [`crate::agent::policy::NEVER_COMMANDS`], or listed as not offered.

use ecad_electrical::commands::input::schema;
use serde_json::Value;

use crate::agent::canvas_replies as replies;
use crate::agent::policy::Offered;

/// The commands offered to agents, with what each does to the project and the schema of its reply.
pub(crate) const CANVAS_COMMANDS: &[(&str, Offered, fn() -> Value)] = &[
    // Reading the active page; `query_entities` and `find_text` run `entities` and `texts`.
    ("entities", Offered::Read, schema::<replies::ShapeRows>),
    ("texts", Offered::Read, schema::<replies::TextRows>),
    ("shapes", Offered::Read, schema::<replies::Outlines>),
    ("usage", Offered::Read, schema::<replies::Usage>),
    ("loops", Offered::Read, schema::<replies::Loops>),
    ("drawing.inspect", Offered::Read, schema::<replies::Drawing>),
    ("getvar", Offered::Read, schema::<replies::Setting>),
    // Measuring, in the plate's own millimetres on a panel layout.
    ("dist", Offered::Read, schema::<replies::Distance>),
    ("area", Offered::Read, schema::<replies::Area>),
    // Showing another open page of the project; records nothing.
    ("document.switch", Offered::Read, schema::<replies::Shown>),
    // Plain drawing, for a device drawn and then converted (`convertcomponent`).
    ("line", Offered::Write, schema::<replies::Shapes>),
    ("pline", Offered::Write, schema::<replies::OneShape>),
    ("circle", Offered::Write, schema::<replies::OneShape>),
    ("arc", Offered::Write, schema::<replies::OneShape>),
    ("rectang", Offered::Write, schema::<replies::OneShape>),
    ("text", Offered::Write, schema::<replies::OneShape>),
    ("textedit", Offered::Write, schema::<replies::OneShape>),
    // Revision clouds, ordinary content of a revised drawing; the page keeps one as a bulged polyline.
    ("revcloud", Offered::Write, schema::<replies::OneShape>),
    // Editing what is on the page; ECAD moves what is attached or refuses what would break a meaning.
    ("move", Offered::Write, schema::<replies::Moved>),
    ("grab", Offered::Write, schema::<replies::Moved>),
    ("copy", Offered::Write, schema::<replies::Shapes>),
    ("rotate", Offered::Write, schema::<replies::Shapes>),
    ("mirror", Offered::Write, schema::<replies::Shapes>),
    ("scale", Offered::Write, schema::<replies::Shapes>),
    ("stretch", Offered::Write, schema::<replies::Stretched>),
    ("erase", Offered::Write, schema::<replies::Erased>),
    ("oops", Offered::Write, schema::<replies::Restored>),
    ("explode", Offered::Write, schema::<replies::Shapes>),
    ("join", Offered::Write, schema::<replies::OneShape>),
    ("trim", Offered::Write, schema::<replies::Trimmed>),
    ("extend", Offered::Write, schema::<replies::Extended>),
    ("array", Offered::Write, schema::<replies::Created>),
    ("lineup", Offered::Write, schema::<replies::Moved>),
    // Undo and redo, one step per call.
    ("u", Offered::Write, schema::<replies::Undone>),
    ("undo", Offered::Write, schema::<replies::Undone>),
    ("redo", Offered::Write, schema::<replies::Redone>),
    ("mredo", Offered::Write, schema::<replies::Redone>),
];

/// What canvas command `id` does for an agent, if it is offered.
pub(crate) fn offered(id: &str) -> Option<Offered> {
    CANVAS_COMMANDS.iter().find(|(c, ..)| *c == id).map(|(_, o, _)| *o)
}

/// The JSON Schema of canvas command `id`'s reply, if it is offered.
pub(crate) fn reply_schema_of(id: &str) -> Option<Value> {
    CANVAS_COMMANDS.iter().find(|(c, ..)| *c == id).map(|(.., reply)| reply())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent::policy::NEVER_COMMANDS;

    /// Reviewed and not offered to agents.
    const NOT_OFFERED: &[&str] = &[
        // The person's own selection, clipboard, view and drawing aids.
        "select",
        "selectall",
        "selectsimilar",
        "cutclip",
        "copyclip",
        "copybase",
        "pasteclip",
        "zoom",
        "pan",
        "dsettings",
        "ortho",
        "grid",
        "snap",
        "polar",
        "otrack",
        // An agent moves a point by naming the grip only through the commands that ECAD offers for it.
        "grip",
        "grip.stretch",
        "grip.option",
        // More ways to draw and change plain shapes than an agent needs.
        "align",
        "break",
        "breakatpoint",
        "chamfer",
        "divide",
        "fillet",
        "find",
        "lengthen",
        // `matchproperties` does this for wires, shapes and texts.
        "matchprop",
        "offset",
        "pedit",
        "polygon",
        // An agent fills shapes with `modifyshapes`.
        "fill",
    ];

    /// Every command of the canvas is on one list, and every listed one is there.
    #[test]
    fn every_canvas_command_is_classified() {
        // Installed first: reading the table builds it, and a table built without ECAD's commands would stay so
        // for every other test in this binary.
        crate::install();
        let ours: Vec<&str> = crate::commands::specs().iter().map(|c| c.id).collect();
        let specs = ecad_canvas::command_specs();
        let offered: Vec<&str> = CANVAS_COMMANDS.iter().map(|(c, ..)| *c).collect();
        let lists = [offered.as_slice(), NEVER_COMMANDS, NOT_OFFERED];
        for spec in specs.iter().filter(|s| !ours.contains(&s.id)) {
            let on = lists.iter().filter(|l| l.contains(&spec.id)).count();
            assert_eq!(
                on, 1,
                "`{}` is on {on} agent lists: offer it in agent/canvas_commands.rs, refuse it in NEVER_COMMANDS, or list it as not offered",
                spec.id
            );
        }
        for id in lists.into_iter().flatten() {
            assert!(specs.iter().any(|s| s.id == *id), "`{id}` is listed but is no command");
        }
    }
}
