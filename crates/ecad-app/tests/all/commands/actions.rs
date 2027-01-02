//! The action table over the existing commands.

use ecad_app::commands::actions::{self, ACTIONS, Key, PROGRAMMATIC_ONLY, Params, Slot, ToolGroup};
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_widgets::tokens::Icon;
use std::collections::{BTreeSet, HashSet};

/// ECAD's command ids (the registry MCP's `list_commands` reads); the action table adds none and
/// removes none.
const ECAD_COMMANDS: &[&str] = &[
    // Devices, connection points, wires, cables and settings.
    "connector",
    "pinlabel",
    "convertcomponent",
    "addconnectionpoint",
    "wire",
    "multiwire",
    "connect",
    "connectpoints",
    "disconnect",
    "cableslash",
    "cableview",
    "cablemark",
    "cablecore",
    "cablefan",
    "addreference",
    "cablegoto",
    "cablereferences",
    "drawtable",
    "ecaddelete",
    "ecadduplicate",
    "setprop",
    "cableadd",
    "cabletakeoff",
    "coreedit",
    "place",
    "symbols",
    "deviceoutline",
    "devices",
    "tagsettings",
    "deviceprops",
    "devicedelete",
    "nets",
    "net",
    "wirenumber",
    "potential",
    "wiresettings",
    "renumberwires",
    "fixwirenumbers",
    "wirelabelform",
    "aligntags",
    "checks",
    "newpage",
    "openpage",
    "duplicatepage",
    "renamepage",
    "movepage",
    "ecadinspect",
    "libraryfiles",
    "libraryopen",
    "libraryoffer",
    "libraryremove",
    "librarystandard",
    "librarygroup",
    "partfind",
    "partshow",
    "partpick",
    "joinwires",
    "history",
    "steps",
    "pointinfo",
    "checkpoint",
    "showpoint",
    "closepoint",
    "restore",
    "branches",
    "branch",
    "renamebranch",
    "switchbranch",
    "archivebranch",
    "reopenbranch",
    "merge",
    "undomerge",
    "renumber",
    "finalise",
    "numbering",
    "contacts",
    "refgoto",
    "showonpage",
    "potentialline",
    "mirrormove",
    "references",
    "bom",
    "wirelist",
    "wiretypes",
    "cablelist",
    "labels",
    "print",
    "printbook",
    "exportdxf",
    "reports",
    "locationbox",
    "images",
    "addimage",
    "cleanupimages",
    "deleteplacedimage",
    "deviceimages",
    "modifyplacedimage",
    "modifytext",
    "modifyshapes",
    "findtext",
    "replacetext",
    "placeimage",
    "projectlogo",
    "removeimage",
    "renameimage",
    "replaceimage",
    "mainsymbol",
    "busbar",
    "terminalblocks",
    "bridge",
    "stripplan",
    "cablecores",
    "accessory",
    "jumperbar",
    "strippart",
    "strip",
    "prerelease",
    "release",
    "pageprops",
    "project",
    "projectprops",
    "newfolder",
    "renamefolder",
    "movefolder",
    "deletefolder",
    "revision",
    "issuerevision",
    "openrevision",
    "closerevision",
    "comparerevisions",
    "closecompare",
    "cloudchanges",
    "undoissue",
    "textstyle",
    "showtext",
    "textplace",
    "hiddentext",
    "showwireorder",
    "scoot",
    "tidywires",
    "wireorder",
    "pagetexts",
    "defaults",
    "agentaccess",
    "agentsession",
    "terminalblocklabel",
    "terminaltype",
    "toposition",
    "todevice",
    "placebyrule",
    "stripends",
    "strippaste",
    "stripnew",
    "stripposition",
    "setdefault",
    "restoredefaults",
    // What the project has of each library.
    "libraries",
    // Required fields (Settings ▸ Checks).
    "fieldrules",
    "fieldrule",
    "applyfielddefaults",
    "requirenofields",
    // Checks turned off (Settings ▸ Checks) and rows ignored (the Checks screen).
    "checkrules",
    "checkrule",
    "ignorecheck",
    "canvassheet",
    // PLC nodes, channels and the I/O list.
    "plcslot",
    "pointheading",
    "pointnotused",
    "testpulse",
    "wiresize",
    "plcnodes",
    "plcchannels",
    "plcchannel",
    "plcadd",
    "plcaddress",
    "iolist",
    // Parts and the bill of materials.
    "partline",
    "partset",
    "bomitem",
    "bomorder",
    "bought",
    "bomplace",
    "bomgroup",
    "bomsetup",
    "report",
    "reportremove",
    "outputset",
    "outputsetremove",
    "partfield",
    // PLC pages.
    "plcpage",
    "plcplace",
    "plcoverview",
    "plcflip",
    // Standards and styles.
    "standard",
    "setstyle",
    "connectortype",
    "customtype",
    "deletestyle",
    "promote",
    "styles",
    // Wire types.
    "wiretype",
    // Symbols.
    "symbolnew",
    "symboledit",
    "symbolimpact",
    "symbolupdate",
    "symboldraws",
    "symboldelete",
    "starterupdate",
    "makesymbol",
    // Continuation captions.
    "contcaption",
    // Folders and pages.
    "folderprops",
    "renumberpages",
    "deletepage",
    // Ratings.
    "rating",
    "ratingtable",
    "ratings",
    // Cable records.
    "cablenew",
    "cableedit",
    "cableremove",
    // Locations, functions and designations.
    "setlocation",
    "setfunction",
    "designations",
    "designationadd",
    "designationedit",
    "designationmerge",
    "designationmove",
    "designationremove",
    "conflicts",
    // PLC tags, export and import, card types.
    "plcmakevariables",
    "plcexport",
    "plcimport",
    "importlist",
    "plcterminals",
    "plctype",
    // Title blocks.
    "titleblocks",
    "titleblock",
    "titleblockimport",
    // Linked devices.
    "linkdevices",
    "unlinkdevices",
    "linksymbols",
    "locksymbols",
    "matchproperties",
    "unlinksymbols",
    // Power and the potentials table.
    "power",
    "heat",
    "powergroup",
    "renamepotential",
    "networkconnection",
    "networkcable",
    "pointrole",
    "poles",
    "pointwires",
    // Sub-parts.
    "subpart",
    // Panel layout.
    "enclosure",
    "rail",
    "trunking",
    "cutout",
    "fittedplate",
    "panelnote",
    "panelbusbar",
    "dimension",
    "deletepanelitem",
    "placefootprint",
    "panelmove",
    "panelrotate",
    "panelcopy",
    "panelarray",
    "removefootprint",
    "deleteenclosure",
    "closeup",
    "panellabel",
    "panelautoplace",
    // The link to a 3D program.
    "panelexport",
    "underlay",
    "modifyunderlay",
    "deleteunderlay",
    "underlayinfo",
    "panelfrom3dinfo",
    "panelfrom3d",
    "paneldetach",
    "panelfollow",
    "singlelinebusbar",
    "singlelinefeed",
    "singlelinesupply",
    "singlelinesymbol",
    "singlelineway",
    "simulate",
    "tests",
    "addtest",
    "removetest",
    "givekind",
    "terminaltype",
];

fn ecad_ids() -> BTreeSet<String> {
    ecad_engine::commands::specs().iter().map(|s| s.id.to_string()).collect()
}

#[test]
fn the_ecad_command_registry_is_the_set_mcp_lists() {
    let want: BTreeSet<String> = ECAD_COMMANDS.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(ecad_ids(), want, "ECAD's registry (what MCP's list_commands lists) changed");
}

#[test]
fn every_action_runs_a_registered_command() {
    ecad_engine::install();
    for a in ACTIONS {
        if a.command.is_empty() {
            assert!(matches!(a.params, Params::App(_)), "{}: only a window action may name no command", a.id);
            continue;
        }
        assert!(ecad_canvas::find_command(a.command).is_some(), "{}: `{}` is not a registered command", a.id, a.command);
    }
}

#[test]
fn every_ecad_command_is_in_an_action_or_programmatic_only() {
    let ids = ecad_ids();
    for id in &ids {
        let listed = PROGRAMMATIC_ONLY.iter().any(|(c, why)| c == id && !why.is_empty());
        assert!(actions::covers(id) || listed, "`{id}` is in no action and not in PROGRAMMATIC_ONLY");
        assert!(!(actions::covers(id) && listed), "`{id}` is in an action and also in PROGRAMMATIC_ONLY");
    }
    for (c, _) in PROGRAMMATIC_ONLY {
        assert!(ids.contains(*c), "PROGRAMMATIC_ONLY names `{c}`, which is no ECAD command");
    }
}

#[test]
fn action_ids_are_unique_and_no_two_share_a_key() {
    let mut ids = HashSet::new();
    let mut keys: HashSet<Key> = HashSet::new();
    for a in ACTIONS {
        assert!(ids.insert(a.id), "{} twice", a.id);
        if let Some(k) = a.key {
            assert!(keys.insert(k), "{} shares {:?}", a.id, k);
            // The action's chords belong to it alone: no other binding of the shell has one of them.
            let km = ecad_app::shell::keymap::Keymap::default();
            for c in km.chords(k.bind_id()) {
                assert!(km.holder(k.bind_id(), c).is_none(), "{} takes {}, which the shell uses", a.id, c.words());
            }
        }
    }
}

#[test]
fn slots_mean_the_same_on_every_wheel() {
    for k in ObjectKind::ALL {
        for (s, a) in Slot::ALL.iter().zip(actions::wheel(k)) {
            let Some(a) = a else { continue };
            match s {
                Slot::Bottom => assert_eq!(a.icon, Icon::Properties, "{k:?} bottom is {}", a.id),
                // A text the project makes is hidden, and a link between symbols taken off: nothing else is deleted there.
                Slot::BottomLeft => {
                    assert!(a.icon == Icon::Delete || ["text.hide", "device.unlinksymbols"].contains(&a.id), "{k:?} bottom left is {}", a.id)
                }
                // An empty place has nothing to move: Print… is there.
                Slot::Left if k == ObjectKind::EmptyPage => assert_eq!(a.id, "page.print"),
                Slot::Left => assert!(a.icon == Icon::Move || ["Scoot", "Inline"].contains(&a.label), "{k:?} left is {}", a.id),
                Slot::Right => assert!(a.icon == Icon::GoTo && !a.writes(), "{k:?} right is {}, not a go-to", a.id),
                Slot::BottomRight => assert!(a.icon == Icon::ShowRow && a.label.starts_with("Show"), "{k:?} bottom right is {}", a.id),
                _ => assert_ne!(a.icon, Icon::Delete, "{k:?}: a delete off the bottom left slot ({})", a.id),
            }
        }
    }
}

#[test]
fn no_two_actions_of_a_wheel_share_a_place() {
    for k in ObjectKind::ALL {
        for s in Slot::ALL {
            let here: Vec<&str> = ACTIONS.iter().filter(|a| a.wheel.contains(&(k, s))).map(|a| a.id).collect();
            assert!(here.len() < 2, "{k:?} {s:?}: only the first of {here:?} is shown");
        }
    }
}

#[test]
fn a_kind_with_fewer_actions_leaves_its_slots_empty() {
    let ids = |k: ObjectKind| actions::wheel(k).map(|a| a.map_or("-", |a| a.id));
    assert_eq!(
        ids(ObjectKind::PageRow),
        ["page.rename", "page.new", "page.open", "-", "page.properties", "-", "-", "page.duplicate"],
        "nothing moves into an empty slot"
    );
    assert_eq!(
        ids(ObjectKind::Device),
        ["device.edittag", "edit.rotate", "device.goto", "device.row", "object.properties", "device.delete", "edit.scoot", "symbol.edit"]
    );
    for k in ObjectKind::ALL {
        assert!(actions::wheel(k).iter().flatten().count() <= 8);
    }
}

#[test]
fn tool_groups_list_tools_and_window_actions_and_none_is_greyed() {
    // The tool strip's order and its flyouts.
    let names: Vec<Vec<&str>> = ToolGroup::ALL.iter().map(|g| g.tools().iter().map(|a| a.label).collect()).collect();
    assert_eq!(
        names,
        [
            vec!["Select"],
            vec!["Line", "Polyline", "Rectangle", "Circle", "Arc", "Image", "Background"],
            vec!["Text", "Find and replace", "Revision cloud"],
            vec!["Symbol", "Connector"],
            vec!["Terminal", "Terminals across wires", "Draw a jumper bar", "Swap top and bottom", "Reorder the strip…", "Renumber…"],
            vec!["PLC", "PLC nodes and slots", "Detail page…", "Slot…", "Channel…"],
            vec!["Wire", "Multi-wire", "Bridge", "Add reference", "Potential", "Turn"],
            vec!["Cable", "Cable mark (twist or screen)"],
            vec!["Location box", "Function box", "Device or PLC outline"],
            vec!["Place from list", "Place by tag…"],
            vec!["TS35 × 7.5", "TS35 × 15", "TS15"],
            vec!["Slotted", "Closed", "Tray"],
            vec!["Rectangle", "Round"],
            vec!["Horizontal", "Vertical"],
            vec!["Mirror Y", "Mirror in a line", "Trim", "Extend", "Align in a row", "Align in a column", "Array", "Match properties", "Tidy wires"],
        ]
    );
    // A panel layout page has Select, Draw and Text, then its own groups.
    let panel: Vec<&str> = ToolGroup::ALL.iter().filter(|g| g.on_strip(true)).map(|g| g.name()).collect();
    assert_eq!(panel, ["Select", "Draw", "Text", "Device", "Rail", "Trunking", "Cut-out", "Dimension"]);
    // Draw a jumper bar makes the part on the strip (`jumperbar`); Bridge draws a wire (`bridge`).
    let command = |id: &str| actions::find(id).map(|a| a.command);
    assert_eq!(command("terminal_block.jumper_bar"), Some("jumperbar"));
    assert_eq!(command("wire.bridge"), Some("bridge"));
    // An item is a tool or a window action, and each can run.
    let cx = actions::Context { target: None, writable: true };
    for g in ToolGroup::ALL {
        for a in g.tools() {
            // The edit tools of Modify begin on what is selected.
            let on_selection = g == ToolGroup::Modify && matches!(a.params, Params::Selected | Params::SelectedWith(_));
            assert!(a.is_tool() || on_selection || matches!(a.params, Params::App(_)), "{} in {g:?} is neither a tool nor a window action", a.id);
            assert!(!matches!((a.enabled)(&cx), actions::Enabled::Greyed { .. }), "{} is greyed", a.id);
        }
    }
    // Only these groups have a key.
    let letters: String = ToolGroup::ALL.iter().filter_map(|g| g.letter()).collect();
    assert_eq!(letters, "VDTWC");
}

#[test]
fn search_finds_actions_by_label_and_words_but_not_undo() {
    let ids = |q: &str| actions::search(q, 20).iter().map(|a| a.id).collect::<Vec<_>>();
    assert!(ids("edit number").contains(&"wire.editnumber"));
    assert!(ids("convert").contains(&"component.convert"));
    assert!(ids("undo").is_empty(), "undo is a key only");
    assert!(ids("").is_empty());
}

// ------------------------------------------------------------------------------- Device group

/// Place ▸ Connector is one action in the Device group, slot 2, starting `connector`, found by its
/// search words; Rename pin (`pinlabel`) is an action, on the terminal wheel.
#[test]
fn place_connector_action_row() {
    use ecad_app::commands::actions::{self, ACTIONS, ToolGroup};
    let a = ACTIONS.iter().find(|a| a.id == "place.connector").expect("place.connector");
    assert_eq!(a.command, "connector");
    assert_eq!(a.label, "Connector");
    // The Device group holds Symbol and Connector; Terminal is its own group.
    assert!(matches!(a.group, Some((ToolGroup::Device, 1))), "{:?}", a.group);
    let place: Vec<&str> = ToolGroup::Device.tools().iter().map(|a| a.label).collect();
    assert_eq!(place, ["Symbol", "Connector"]);
    for w in ["connector", "plug", "socket", "d-sub", "m12", "mated"] {
        assert!(actions::search(w, 20).iter().any(|x| x.id == "place.connector"), "search {w:?}");
    }
    assert!(ACTIONS.iter().any(|a| a.command == "pinlabel"), "Rename pin on the terminal wheel");
}

#[test]
fn ctrl_k_finds_the_3d_link_by_its_words() {
    for (words, command) in [("export 3d", "panelexport"), ("update from 3d", "panelfrom3d"), ("background", "underlay")] {
        let found: Vec<&str> = actions::search(words, 8).iter().map(|a| a.command).collect();
        assert!(found.contains(&command), "{words}: {found:?}");
    }
}

/// The two moves in a tree of locations are found by the names people know them by.
#[test]
fn ctrl_k_finds_the_moves_of_a_location() {
    for (words, id) in
        [("promote", "structure.moveup"), ("outdent", "structure.moveup"), ("demote", "structure.moveunder"), ("indent", "structure.moveunder")]
    {
        let found: Vec<&str> = actions::search(words, 8).iter().map(|a| a.id).collect();
        assert!(found.contains(&id), "{words}: {found:?}");
    }
}

/// A note is a text of several lines: looking for one finds Text, which can run.
#[test]
fn a_note_is_made_with_text() {
    let found = actions::search("note", 8);
    let text = found.iter().find(|a| a.id == "text.text").expect("Text is found by note");
    let cx = actions::Context { target: None, writable: true };
    assert_eq!((text.enabled)(&cx), actions::Enabled::Ok);
}
