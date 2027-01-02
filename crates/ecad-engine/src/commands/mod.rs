//! The ECAD command registry ([`specs`]), [`call`] (run a command and read its reply as its type) and
//! the shared helpers of the commands that need the session.
//!
//! Every command has one definition ([`ecad_electrical::commands::request::Request`]: its id, params and
//! reply), whichever kind it is. Its reply becomes JSON only at the edge: the generic runner
//! ([`crate::generic`]), a session command's run ([`input::typed`]), and [`call`] reading it back.
//!
//! A command's JSON form builds a transaction from resolved inputs (IDs, coordinates) and commits it through
//! [`Project::apply_edit`]. Generic commands are declared in `ecad-electrical` (`simulate` in `ecad-simulation`) and run by the one generic
//! runner; the commands that need the session live in their feature area's `commands` module of this crate
//! (for example [`crate::pages::commands`], [`crate::references::commands`]) and register in [`specs`].
//! Commands reach the command line, scripts, the control channel and MCP through the engine's extension
//! command registry. Some also have click-based forms (each feature's `interact` module), started by a bare command name, a
//! menu or a tool button; those commit through the JSON forms. Programmatic calls (`Session::execute`,
//! `name {json}`) always run the JSON form and never prompt. `cableview` records nothing: a cable's view is
//! presentation only ([`crate::cables::views`]).

pub(crate) mod input;
pub mod reply;

use ecad_canvas::{CommandSpec, EngineError, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::Request;
use ecad_electrical::images::commands as images;
use ecad_model::{Color, PageId, Style};
use serde_json::Value;

use crate::access::{Pages, owner_of_active, try_lock};
use crate::generic::Entry;
use crate::project::Project;
use ecad_electrical::circuits::commands as rating;
use ecad_electrical::circuits::heat_command as heat;
use ecad_electrical::circuits::power_command as power;
use ecad_electrical::continuations::commands as continuation;
use ecad_electrical::numbering::commands as numbering;
use ecad_electrical::properties::commands as prop;
use ecad_electrical::{
    cables::commands::cables as cable, devices::commands::device_links as device_link, devices::commands::devices as device,
    locations::commands::designations as designation, locations::commands::locations as location, reports::commands::bom, reports::commands::boxes,
    reports::commands::lists, styles::commands::defaults as default, styles::commands::styles as style, styles::commands::text,
    terminal_strips::commands::accessories as accessory, terminal_strips::commands::edit as strip_edit, terminal_strips::commands::levels as level,
    wires::commands::connect, wires::commands::nets as net, wires::commands::potentials,
};

/// The commands this crate adds, each with its parameters text made from its schema ([`help_of`]).
pub fn specs() -> Vec<CommandSpec> {
    let mut v = base_specs();
    v.extend(GENERIC.iter().map(Entry::spec));
    v.extend(crate::pages::commands::sheets::specs());
    v.extend(crate::history::specs());
    v.extend(crate::history::merging::specs());
    v.extend(crate::history::compare::specs());
    v.extend(crate::history::clouds::specs());
    v.extend(crate::references::commands::devices::specs());
    v.extend(crate::pointer::shown::specs());
    v.extend(crate::reports::commands::specs());
    v.extend(crate::export::commands::specs());
    v.extend(crate::terminal_strips::commands::specs());
    v.extend(crate::releases::commands::specs());
    v.extend(crate::styles::commands::specs());
    v.extend(crate::agent::access::specs());
    v.extend(crate::agent::session::specs());
    v.extend(crate::cables::draw::specs());
    v.extend(crate::connectors::commands::specs());
    v.extend(crate::plc::commands::specs());
    v.extend(crate::single_line::commands::specs());
    v.extend(crate::symbols::commands::specs());
    v.extend(crate::plc::commands::page::specs());
    v.extend(crate::pages::commands::page_types::specs());
    v.extend(crate::title_blocks::commands::specs());
    v.extend(crate::underlay::specs());
    v.extend(crate::from_3d::specs());
    v.extend(crate::images::specs());
    v.extend(crate::simulation::in_project::specs());
    v.extend(crate::libraries::commands::specs());
    v.extend(crate::libraries::parts::specs());
    v.extend(crate::libraries::standard::specs());
    for s in &mut v {
        s.params = help_of(s.id);
    }
    v
}

/// The generic commands, each listed once: its registration, its schema and what the agent gate
/// reads come from its entry.
const GENERIC: &[Entry] = &[
    Entry::of::<connect::Connect>().interactive(crate::properties::forms::connect::connect),
    Entry::of::<connect::Disconnect>().interactive(crate::properties::forms::connect::disconnect),
    Entry::of::<ecad_electrical::wires::commands::connect_points::Connectpoints>(),
    Entry::of::<ecad_electrical::pages::commands::project::Project>(),
    Entry::of::<ecad_electrical::pages::commands::table::Drawtable>(),
    Entry::of::<default::Setdefault>(),
    Entry::of::<ecad_electrical::styles::commands::restore::Restoredefaults>(),
    Entry::of::<default::Defaults>(),
    Entry::of::<ecad_electrical::libraries::commands::Libraries>(),
    Entry::of::<ecad_electrical::checks::commands::Checkrules>(),
    Entry::of::<ecad_electrical::checks::commands::Checkrule>(),
    Entry::of::<ecad_electrical::checks::commands::Ignorecheck>(),
    Entry::of::<ecad_electrical::required_fields::commands::Fieldrules>(),
    Entry::of::<ecad_electrical::required_fields::commands::Fieldrule>(),
    Entry::of::<ecad_electrical::required_fields::commands::Applyfielddefaults>(),
    Entry::of::<ecad_electrical::required_fields::commands::Requirenofields>(),
    Entry::of::<ecad_drawing_style::text::commands::Textstyle>(),
    Entry::of::<text::Pagetexts>(),
    Entry::of::<ecad_electrical::styles::commands::text_places::Textplace>().interactive(crate::styles::interact::textplace),
    Entry::of::<designation::Designations>(),
    Entry::of::<designation::Designationadd>(),
    Entry::of::<designation::Designationedit>(),
    Entry::of::<designation::Designationmerge>(),
    Entry::of::<designation::Designationmove>(),
    Entry::of::<designation::Designationremove>(),
    Entry::of::<level::Terminalblocklabel>(),
    Entry::of::<level::Toposition>(),
    Entry::of::<ecad_electrical::terminal_strips::commands::levels_apart::Todevice>(),
    Entry::of::<ecad_electrical::terminal_strips::rule::Placebyrule>(),
    Entry::of::<ecad_electrical::terminal_strips::ends::Stripends>(),
    Entry::of::<ecad_electrical::terminal_strips::commands::paste::Strippaste>(),
    Entry::of::<strip_edit::Stripnew>(),
    Entry::of::<strip_edit::Stripposition>(),
    Entry::of::<ecad_electrical::terminal_strips::commands::types::Terminaltype>(),
    Entry::of::<continuation::Contcaption>().interactive(crate::continuations::interact::contcaption),
    Entry::of::<device_link::Link>().undoable(),
    Entry::of::<device_link::Unlink>().undoable(),
    Entry::of::<ecad_electrical::devices::commands::symbol_links::Linksymbols>().interactive(crate::devices::link_interact::linksymbols).undoable(),
    Entry::of::<ecad_electrical::devices::commands::symbol_links::Unlinksymbols>().undoable(),
    Entry::of::<location::Setlocation>(),
    Entry::of::<location::Setfunction>(),
    Entry::of::<location::Conflicts>(),
    Entry::of::<prop::Setprop>(),
    Entry::of::<cable::Cablenew>(),
    Entry::of::<cable::Cableedit>(),
    Entry::of::<cable::Cableremove>(),
    Entry::of::<ecad_electrical::cables::commands::take_off::Cabletakeoff>(),
    Entry::of::<ecad_electrical::cables::commands::core_edit::Coreedit>().undoable(),
    Entry::of::<style::Styles>(),
    Entry::of::<style::Standard>(),
    Entry::of::<style::Setstyle>(),
    Entry::of::<ecad_electrical::styles::commands::custom::Customtype>().undoable(),
    Entry::of::<ecad_electrical::styles::commands::wire_size::Wiresize>().undoable(),
    Entry::of::<style::Deletestyle>(),
    Entry::of::<style::Promote>(),
    Entry::of::<ecad_drawing_style::title_blocks::commands::Titleblocks>(),
    Entry::of::<ecad_drawing_style::title_blocks::commands::Titleblock>(),
    Entry::of::<bom::Partline>(),
    Entry::of::<ecad_electrical::reports::commands::parts::Partset>(),
    Entry::of::<bom::Bomitem>().interactive(crate::reports::interact::bomitem),
    Entry::of::<bom::Partfield>(),
    Entry::of::<bom::Bomorder>(),
    Entry::of::<bom::Bought>(),
    Entry::of::<ecad_electrical::reports::commands::item_order::Bomplace>(),
    Entry::of::<ecad_electrical::reports::commands::item_order::Bomgroup>(),
    Entry::of::<bom::Bomsetup>(),
    Entry::of::<ecad_electrical::releases::output_sets::Outputset>(),
    Entry::of::<ecad_electrical::releases::output_sets::Outputsetremove>(),
    Entry::of::<ecad_electrical::panel::commands::EnclosureCmd>(),
    Entry::of::<ecad_electrical::panel::commands::RailCmd>().interactive(crate::panel::interact::rail),
    Entry::of::<ecad_electrical::panel::commands::TrunkingCmd>().interactive(crate::panel::interact::trunking),
    Entry::of::<ecad_electrical::panel::commands::CutoutCmd>().interactive(crate::panel::interact::cutout),
    Entry::of::<ecad_electrical::panel::commands::FittedplateCmd>().interactive(crate::panel::interact::fittedplate),
    Entry::of::<ecad_electrical::panel::commands::PanelnoteCmd>().interactive(crate::panel::interact::panelnote),
    Entry::of::<ecad_electrical::panel::commands::PanelbusbarCmd>().interactive(crate::panel::interact::panelbusbar),
    Entry::of::<ecad_electrical::panel::commands::DimensionCmd>().interactive(crate::panel::interact::dimension),
    Entry::of::<ecad_electrical::panel::commands::DeletePanelItemCmd>().interactive(crate::panel::interact::deletepanelitem),
    Entry::of::<ecad_electrical::panel::commands::PlaceFootprintCmd>().interactive(crate::panel::interact::placefootprint),
    Entry::of::<ecad_electrical::panel::commands::PanelMoveCmd>().interactive(crate::panel::interact::panelmove),
    Entry::of::<ecad_electrical::panel::commands::PanelRotateCmd>().interactive(crate::panel::interact::panelrotate),
    Entry::of::<ecad_electrical::panel::commands::Panelcopy>().interactive(crate::panel::interact::panelcopy),
    Entry::of::<ecad_electrical::panel::commands::Panelarray>().interactive(crate::panel::interact::panelarray),
    Entry::of::<ecad_electrical::panel::commands::RemoveFootprintCmd>().interactive(crate::panel::interact::removefootprint),
    Entry::of::<ecad_electrical::panel::commands::CloseUpCmd>(),
    Entry::of::<ecad_electrical::panel::commands::Panellabel>(),
    Entry::of::<ecad_electrical::panel::commands::Panelautoplace>(),
    Entry::of::<ecad_electrical::panel::from_3d::link::Paneldetach>(),
    Entry::of::<ecad_electrical::panel::from_3d::link::Panelfollow>(),
    Entry::of::<boxes::Locationbox>().interactive(crate::locations::interact::locationbox),
    Entry::of::<ecad_electrical::locations::commands::outlines::Deviceoutline>().interactive(crate::locations::interact::deviceoutline),
    Entry::of::<ecad_electrical::reports::commands::report::ReportCmd>(),
    Entry::of::<ecad_electrical::reports::commands::report::Reportremove>(),
    Entry::of::<lists::Bom>(),
    Entry::of::<lists::Wirelist>(),
    Entry::of::<lists::Wiretypes>(),
    Entry::of::<lists::Cablelist>(),
    Entry::of::<ecad_electrical::reports::commands::labels::LabelsCmd>(),
    Entry::of::<ecad_electrical::terminal_strips::commands::place_blocks::TerminalBlocks>()
        .interactive(crate::terminal_strips::interact::terminal_blocks::terminal_blocks),
    Entry::of::<ecad_electrical::terminal_strips::commands::reads::Stripplan>(),
    Entry::of::<ecad_electrical::cables::commands::cores::Cablecores>(),
    Entry::of::<ecad_electrical::plc::commands::nodes::Plcslot>(),
    Entry::of::<ecad_electrical::plc::commands::nodes::Plcadd>(),
    Entry::of::<ecad_electrical::plc::commands::nodes::Plcnodes>(),
    Entry::of::<ecad_electrical::plc::commands::nodes::Plctype>(),
    Entry::of::<ecad_electrical::plc::commands::channel::Plcchannel>(),
    Entry::of::<ecad_electrical::plc::commands::iolist::Iolist>(),
    Entry::of::<ecad_electrical::plc::commands::address::Plcaddress>(),
    Entry::of::<ecad_electrical::plc::commands::terminals::Plcterminals>(),
    Entry::of::<ecad_electrical::plc::commands::flip::Plcflip>(),
    Entry::of::<ecad_electrical::plc::commands::overview::Plcoverview>(),
    Entry::of::<ecad_electrical::single_line::commands::Singlelinefeed>().interactive(crate::single_line::tool::line),
    Entry::of::<ecad_electrical::single_line::commands::Singlelinebusbar>().interactive(crate::single_line::tool::busbar),
    Entry::of::<ecad_electrical::plc::commands::variables::Plcmakevariables>(),
    Entry::of::<ecad_electrical::plc::commands::exchange::Plcexport>(),
    Entry::of::<ecad_electrical::plc::commands::exchange::Plcimport>(),
    Entry::of::<ecad_electrical::lists::commands::Importlist>(),
    Entry::of::<accessory::Accessory>().interactive(crate::terminal_strips::interact::accessories::accessory),
    Entry::of::<accessory::Jumperbar>().interactive(crate::terminal_strips::interact::accessories::jumper),
    Entry::of::<ecad_electrical::terminal_strips::commands::strip::Strippart>(),
    Entry::of::<ecad_electrical::terminal_strips::commands::strip::Strip>(),
    Entry::of::<rating::Rating>(),
    Entry::of::<rating::Ratingtable>(),
    Entry::of::<rating::Ratings>(),
    Entry::of::<numbering::Renumber>(),
    Entry::of::<numbering::Finalise>(),
    Entry::of::<numbering::Numbering>(),
    Entry::of::<ecad_electrical::pages::commands::page_types::Folderprops>(),
    Entry::of::<ecad_electrical::pages::commands::page_types::Renumberpages>(),
    Entry::of::<ecad_electrical::pages::commands::page_edits::Renamepage>(),
    Entry::of::<ecad_electrical::pages::commands::page_edits::Movepage>(),
    Entry::of::<ecad_electrical::pages::commands::folders::Newfolder>(),
    Entry::of::<ecad_electrical::pages::commands::folders::Renamefolder>(),
    Entry::of::<ecad_electrical::pages::commands::folders::Movefolder>(),
    Entry::of::<ecad_electrical::pages::commands::folders::Deletefolder>(),
    Entry::of::<ecad_electrical::pages::commands::props::Pageprops>(),
    Entry::of::<ecad_electrical::pages::commands::props::Projectprops>(),
    Entry::of::<ecad_electrical::pages::commands::props::Revision>(),
    Entry::of::<ecad_electrical::references::commands::devices::References>(),
    Entry::of::<ecad_electrical::references::commands::devices::Contacts>(),
    Entry::of::<ecad_electrical::references::commands::devices::Mirrormove>().interactive(crate::references::interact::devices::mirrormove),
    Entry::of::<ecad_electrical::references::commands::add::Addreference>().interactive(crate::references::interact::add::addreference),
    Entry::of::<ecad_electrical::references::commands::cables::Cablereferences>(),
    Entry::of::<device::Ecaddelete>(),
    Entry::of::<ecad_electrical::devices::commands::duplicate::Ecadduplicate>(),
    Entry::of::<device::Symbols>(),
    Entry::of::<device::Devices>(),
    Entry::of::<device::Tagsettings>(),
    Entry::of::<ecad_electrical::devices::commands::network_connection::Networkconnection>(),
    Entry::of::<ecad_electrical::devices::commands::network_cable::Networkcable>(),
    Entry::of::<ecad_electrical::devices::commands::point_role::Pointrole>(),
    Entry::of::<ecad_electrical::devices::commands::point_role::Poles>(),
    Entry::of::<ecad_electrical::devices::commands::point_wires::Pointwires>(),
    Entry::of::<ecad_electrical::devices::commands::point_not_used::Pointnotused>().interactive(crate::devices::point_interact::pointnotused),
    Entry::of::<ecad_electrical::devices::commands::point_heading::Pointheading>(),
    Entry::of::<ecad_electrical::devices::commands::test_pulse::Testpulse>(),
    Entry::of::<ecad_electrical::devices::commands::main_symbol::Mainsymbol>(),
    Entry::of::<ecad_electrical::devices::commands::busbar::Busbar>(),
    Entry::of::<ecad_electrical::devices::commands::sub_part::Subpart>(),
    Entry::of::<device::Deviceprops>().interactive(crate::devices::interact::deviceprops),
    Entry::of::<device::Devicedelete>().interactive(crate::devices::interact::devicedelete),
    Entry::of::<ecad_electrical::pages::commands::texts::Modifytext>(),
    Entry::of::<ecad_electrical::pages::commands::shapes::Modifyshapes>(),
    Entry::of::<ecad_electrical::styles::commands::align::Aligntags>().interactive(crate::styles::align_form::align).undoable(),
    Entry::of::<ecad_electrical::styles::commands::matching::Matchproperties>().interactive(crate::styles::match_form::matching).undoable(),
    Entry::of::<ecad_electrical::symbols::lock::Locksymbols>(),
    Entry::of::<ecad_electrical::pages::commands::texts::Findtext>(),
    Entry::of::<ecad_electrical::pages::commands::texts::Replacetext>(),
    Entry::of::<images::Images>(),
    Entry::of::<images::Renameimage>(),
    Entry::of::<images::Removeimage>(),
    Entry::of::<images::Placeimage>().interactive(crate::images::interact::placeimage),
    Entry::of::<images::Modifyplacedimage>(),
    Entry::of::<images::Deleteplacedimage>(),
    Entry::of::<images::Projectlogo>(),
    Entry::of::<images::Deviceimages>(),
    Entry::of::<net::Nets>(),
    Entry::of::<net::Net>(),
    Entry::of::<net::Wirenumber>().interactive(crate::wires::interact::wirenumber),
    Entry::of::<ecad_electrical::wires::commands::scoot::Scoot>().interactive(crate::wires::scoot::scoot),
    Entry::of::<ecad_electrical::wires::commands::tidy::Tidywires>().interactive(crate::wires::tidy::tidywires),
    Entry::of::<ecad_electrical::wires::commands::order::Wireorder>().interactive(crate::wires::interact::wireorder),
    Entry::of::<net::Potential>(),
    Entry::of::<net::Wiretype>(),
    Entry::of::<net::Wiresettings>(),
    Entry::of::<potentials::Renamepotential>(),
    Entry::of::<power::Power>(),
    Entry::of::<ecad_electrical::circuits::powergroup_command::Powergroup>(),
    Entry::of::<heat::Heat>(),
    Entry::of::<ecad_simulation::command::Simulate>(),
    Entry::of::<ecad_simulation::give::Givekind>(),
    Entry::of::<net::Fixwirenumbers>(),
    Entry::of::<ecad_electrical::wires::commands::label_form::Wirelabelform>(),
    Entry::of::<net::Renumberwires>().interactive(crate::wires::interact::renumberwires),
    Entry::of::<net::Checks>(),
    Entry::of::<ecad_electrical::symbols::builder::Symbolnew>(),
    Entry::of::<ecad_electrical::symbols::builder::Symboledit>(),
    Entry::of::<ecad_electrical::symbols::builder::Symbolimpact>(),
    Entry::of::<ecad_electrical::symbols::builder::Symbolupdate>(),
    Entry::of::<ecad_electrical::symbols::builder::Symboldelete>(),
    Entry::of::<ecad_electrical::symbols::draws::Symboldraws>(),
    Entry::of::<ecad_electrical::symbols::starter_update::Starterupdate>(),
    Entry::of::<ecad_electrical::cables::cable_marks::Cablemark>().interactive(crate::cables::interact::mark::cablemark),
];

fn base_specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("convertcomponent", "Convert to Device", crate::commands::input::typed::<crate::devices::commands::Convertcomponent>)
            .interactive(crate::properties::forms::convert::convert)
            .noundo(),
        CommandSpec::new("addconnectionpoint", "Add Connection Point", crate::commands::input::typed::<crate::devices::commands::AddConnectionPoint>)
            .interactive(crate::properties::forms::add_connection_point::addconnectionpoint)
            .noundo(),
        CommandSpec::new("wire", "Wire", crate::commands::input::typed::<crate::wires::commands::Wire>)
            .interactive(crate::properties::forms::wire::wire)
            .noundo(),
        CommandSpec::new("multiwire", "Multi-wire", crate::commands::input::typed::<crate::wires::multi::Multiwire>)
            .interactive(crate::wires::multi::multiwire)
            .noundo(),
        CommandSpec::new("potentialline", "Draw a Potential", crate::commands::input::typed::<crate::wires::commands::Potentialline>)
            .interactive(crate::wires::interact::potentialline)
            .noundo(),
        CommandSpec::new("cableslash", "Cable", crate::commands::input::typed::<crate::cables::commands::Cableslash>)
            .interactive(crate::cables::interact::slash::cableslash)
            .noundo(),
        CommandSpec::new("cableview", "Cable View", crate::commands::input::typed::<crate::cables::commands::Cableview>)
            .interactive(crate::cables::interact::view::cableview)
            .noundo(),
        CommandSpec::new("cablecore", "Core Label", crate::commands::input::typed::<crate::cables::commands::Cablecore>)
            .interactive(crate::cables::interact::core::cablecore)
            .noundo(),
        CommandSpec::new("cablefan", "Cable Join", crate::commands::input::typed::<crate::cables::commands::Cablefan>)
            .interactive(crate::cables::interact::fan::cablefan)
            .noundo(),
        CommandSpec::new("cablegoto", "Go to Reference", crate::commands::input::typed::<crate::references::commands::cables::Cablegoto>)
            .interactive(crate::references::interact::cables::cablegoto)
            .noundo(),
        CommandSpec::new("cableadd", "Add to Cable", crate::commands::input::typed::<crate::cables::commands::Cableadd>).noundo(),
        CommandSpec::new("place", "Place Symbol", crate::commands::input::typed::<crate::devices::commands::Place>)
            .interactive(crate::devices::interact::place)
            .noundo(),
        CommandSpec::new("newpage", "New Page", crate::commands::input::typed::<crate::pages::commands::pages::Newpage>).noundo(),
        CommandSpec::new("duplicatepage", "Duplicate Page", crate::commands::input::typed::<crate::pages::commands::duplicate::Duplicatepage>)
            .noundo(),
        CommandSpec::new("openpage", "Open Page", crate::commands::input::typed::<crate::pages::commands::pages::Openpage>).noundo(),
        CommandSpec::new("deleteenclosure", "Delete Enclosure", crate::commands::input::typed::<crate::pages::commands::pages::Deleteenclosure>)
            .noundo(),
        CommandSpec::new("ecadinspect", "Inspect Project", crate::commands::input::typed::<crate::pages::commands::pages::Ecadinspect>).noundo(),
        CommandSpec::new("joinwires", "Join Wires", crate::commands::input::typed::<crate::wires::commands::Joinwires>)
            .interactive(crate::wires::interact::joinwires)
            .noundo(),
    ]
}

/// Forget the active project's last refusal: every ECAD command does this when it starts, so a
/// refusal never outlives the next command.
pub(crate) fn clear_refusal(s: &mut Session) {
    let _ = take_refusal(s);
}

/// `e` as the session's error, kept on the active project as its type for [`take_refusal`].
pub(crate) fn refusal(s: &mut Session, e: CmdError) -> EngineError {
    let m = err(e.to_string());
    if let Ok(owner) = owner_of_active(s)
        && let Ok(mut guard) = try_lock(&owner)
        && let Some(p) = guard.as_any_mut().downcast_mut::<Project>()
    {
        p.last_refusal = Some(e);
    }
    m
}

/// The last refusal a command said as text on the active project, as its type, taken (so a second
/// call answers `None`). A caller clears it before running a command and reads it when the command
/// failed, to act on the kind instead of the words.
pub fn take_refusal(s: &mut Session) -> Option<CmdError> {
    let owner = owner_of_active(s).ok()?;
    let mut guard = try_lock(&owner).ok()?;
    guard.as_any_mut().downcast_mut::<Project>()?.last_refusal.take()
}

pub(crate) fn err(m: impl std::fmt::Display) -> EngineError {
    EngineError::Other(m.to_string())
}

/// Run `f` with the project owning the active document. The closure gets [`Pages`], not the
/// session, so it cannot call an owner-aware session method while the project is locked; the lock
/// is taken with `try_lock`, so a re-entrant command is refused instead of deadlocking. The
/// closure refuses with a [`CmdError`], which becomes text here, at the edge.
pub(crate) fn on_project<R>(s: &mut Session, f: impl FnOnce(&mut Project, &mut Pages<'_>, PageId) -> Result<R, CmdError>) -> ecad_canvas::Result<R> {
    in_project(s, f).map_err(|e| refusal(s, e))
}

/// [`on_project`] for a typed session command ([`input::Command`]): the refusal stays a
/// [`CmdError`]; the session's own (no project, a busy one) is said in words.
pub(crate) fn in_project<R>(s: &mut Session, f: impl FnOnce(&mut Project, &mut Pages<'_>, PageId) -> Result<R, CmdError>) -> Result<R, CmdError> {
    let owner = owner_of_active(s).map_err(CmdError::from)?;
    let uid = s.state().map_err(|e| CmdError::refused(e.to_string()))?.uid;
    let mut guard = try_lock(&owner).map_err(CmdError::from)?;
    let p = guard.as_any_mut().downcast_mut::<Project>().ok_or(CmdError::refused("this page is not owned by an ECAD project"))?;
    let page = p.page_of(uid).ok_or(CmdError::refused("page view not found"))?;
    if p.pages.get(&page).is_some_and(|v| v.unavailable) {
        return Err(CmdError::refused(UNAVAILABLE));
    }
    f(p, &mut Pages(s), page)
}

/// Run command `C` with `params` through the session, as the command line, scripts and MCP do (its
/// echo, undo and agent gate included), and read its reply as its type. JSON is only how the call
/// travels: this is its one edge on the caller's side.
///
/// # Errors
/// The command's refusal (in the words the session gives), or a reply that does not read as
/// `C::Reply` (a command whose edit was committed but whose reply could not be made says so).
///
/// # Example
/// ```no_run
/// # fn f(s: &mut ecad_canvas::Session) -> Result<(), ecad_electrical::CmdError> {
/// use ecad_electrical::wires::commands::nets::{Net, NetParams};
/// let net = ecad_engine::commands::call::<Net>(s, NetParams { number: Some("24V-01".into()), ..NetParams::default() })?;
/// println!("{} wires", net.wires.len());
/// # Ok(()) }
/// ```
pub fn call<C: Request>(s: &mut Session, params: C::Params) -> Result<C::Reply, CmdError> {
    let _ = take_refusal(s);
    let reply = s.execute(C::ID, &params_json::<C>(&params)?).map_err(|e| take_refusal(s).unwrap_or_else(|| CmdError::refused(e.to_string())))?;
    reply_of::<C>(reply)
}

pub use crate::generic::would_answer;

/// `params` as the JSON command `C` reads (for a caller that runs it through its own path, such as
/// the app's command line).
///
/// # Errors
/// Params that cannot be written as JSON (never expected).
pub fn params_json<C: Request>(params: &C::Params) -> Result<Value, CmdError> {
    serde_json::to_value(params).map_err(|e| CmdError::input(format!("{}: the parameters could not be written: {e}", C::ID)))
}

/// Command `C` with `params` as one command line (`name {json}`), for a caller that runs lines as a
/// script (the settings dialogs' OK).
///
/// # Errors
/// Params that cannot be written as JSON (never expected).
pub fn line<C: Request>(params: &C::Params) -> Result<String, CmdError> {
    ecad_electrical::commands::request::line::<C>(params)
}

/// Command `C`'s JSON reply read as its type.
///
/// # Errors
/// A reply that does not read as `C::Reply`; its `message` is said when it has one.
pub fn reply_of<C: Request>(reply: Value) -> Result<C::Reply, CmdError> {
    let message = reply.get("message").and_then(Value::as_str).map(str::to_string);
    serde_json::from_value(reply).map_err(|e| CmdError::refused(message.unwrap_or_else(|| format!("{}: the reply does not read: {e}", C::ID))))
}

/// Like [`on_project`] for commands that also work on an unavailable page (open, inspect).
pub(crate) fn on_any_page<R>(s: &mut Session, f: impl FnOnce(&mut Project, &mut Pages<'_>) -> Result<R, CmdError>) -> ecad_canvas::Result<R> {
    in_any_page(s, f).map_err(|e| refusal(s, e))
}

/// [`on_any_page`] for a typed session command ([`input::Command`]): the refusal stays a [`CmdError`].
pub(crate) fn in_any_page<R>(s: &mut Session, f: impl FnOnce(&mut Project, &mut Pages<'_>) -> Result<R, CmdError>) -> Result<R, CmdError> {
    let owner = owner_of_active(s).map_err(CmdError::from)?;
    let mut guard = try_lock(&owner).map_err(CmdError::from)?;
    let p = guard.as_any_mut().downcast_mut::<Project>().ok_or(CmdError::refused("this page is not owned by an ECAD project"))?;
    f(p, &mut Pages(s))
}

/// Before the drawing of the active page is read: a page drawn from the report models is as the project is now.
pub(crate) fn follow_reports(s: &mut Session) {
    let _ = in_any_page(s, |p, pg| {
        p.follow_reports(pg, true);
        Ok(())
    });
}

/// Put everything the project of the active page has in its file now, and answer once it is there: for whoever hands
/// the file on (an agent's `save` tool, a test, a bench). Nothing in the window does this; the file is written by itself.
///
/// # Errors
/// No ECAD page is active, the project has no file or is read-only, or the file could not be written.
pub fn write_project(s: &mut Session) -> Result<(), crate::ProjectError> {
    let owner = owner_of_active(s)?;
    let mut guard = try_lock(&owner)?;
    let p = guard.as_any_mut().downcast_mut::<Project>().ok_or(crate::ProjectError::refused("this page is not owned by an ECAD project"))?;
    p.save_now(&mut Pages(s))
}

/// Every command with a typed input: its id, run function and parameter schema.
pub fn typed_commands() -> Vec<input::Typed> {
    let mut v: Vec<input::Typed> = GENERIC.iter().map(|e| e.typed).collect();
    v.extend(
        [
            crate::wires::commands::TYPED,
            crate::pages::commands::sheets::TYPED,
            crate::pages::commands::duplicate::TYPED,
            crate::reports::commands::TYPED,
            crate::export::commands::TYPED,
            crate::styles::commands::TYPED,
            crate::symbols::commands::TYPED,
            crate::references::commands::devices::TYPED,
            crate::pointer::shown::TYPED,
            crate::terminal_strips::commands::TYPED,
            crate::plc::commands::TYPED,
            crate::single_line::commands::TYPED,
            crate::title_blocks::commands::TYPED,
            crate::pages::commands::page_types::TYPED,
            crate::connectors::commands::TYPED,
            crate::releases::commands::TYPED,
            crate::devices::commands::TYPED,
            crate::cables::commands::TYPED,
            crate::references::commands::cables::TYPED,
            crate::pages::commands::pages::TYPED,
            crate::history::TYPED,
            crate::history::merging::TYPED,
            crate::history::compare::TYPED,
            crate::history::clouds::TYPED,
            crate::agent::access::TYPED,
            crate::agent::session::TYPED,
            crate::cables::draw::TYPED,
            crate::underlay::TYPED,
            crate::from_3d::TYPED,
            crate::images::TYPED,
            crate::simulation::in_project::TYPED,
            crate::libraries::commands::TYPED,
            crate::libraries::parts::TYPED,
            crate::libraries::standard::TYPED,
        ]
        .concat(),
    );
    v
}

/// Whether generic command `id` declares that it only reads ([`ecad_electrical::commands::run::Access`]).
pub(crate) fn declared_read(id: &str) -> bool {
    GENERIC.iter().map(|e| &e.typed).any(|t| t.id == id && t.access == Some(ecad_electrical::commands::run::Access::Reads))
}

/// Whether `id` is a generic command: one that can be dry-run, as it needs no session to work out
/// its ops.
pub fn is_generic(id: &str) -> bool {
    GENERIC.iter().any(|e| e.typed.id == id)
}

/// The ids of the generic commands that declare that they only read.
pub(crate) fn declared_reads() -> impl Iterator<Item = &'static str> {
    GENERIC.iter().map(|e| &e.typed).filter(|t| t.access == Some(ecad_electrical::commands::run::Access::Reads)).map(|t| t.id)
}

/// The parameters of generic command `id` that name a file, as it declares them.
pub(crate) fn declared_file_keys(id: &str) -> impl Iterator<Item = &'static str> {
    GENERIC.iter().map(|e| &e.typed).filter(move |t| t.id == id).flat_map(|t| t.files.keys())
}

/// The JSON Schema of command `id`'s parameters, when its input is typed.
pub fn schema_of(id: &str) -> Option<Value> {
    typed_commands().into_iter().find(|t| t.id == id).map(|t| (t.schema)())
}

/// The JSON Schema of command `id`'s reply (none: no such command).
pub fn reply_schema_of(id: &str) -> Option<Value> {
    typed_commands().into_iter().find(|t| t.id == id).map(|t| (t.reply)())
}

/// The parameters text of typed command `id` (`help`, the command lists of MCP and the agent), made from
/// its schema by [`ecad_electrical::commands::input::help`]: its params struct's docs are the one source.
/// Empty for a command whose input is not typed.
pub fn help_of(id: &str) -> &'static str {
    static HELP: std::sync::OnceLock<std::collections::BTreeMap<&'static str, String>> = std::sync::OnceLock::new();
    let all = HELP.get_or_init(|| typed_commands().into_iter().map(|t| (t.id, ecad_electrical::commands::input::help(&(t.schema)()))).collect());
    all.get(id).map_or("", String::as_str)
}

/// Refusal for edits on a page whose drawing could not be rebuilt; the page takes edits again once it is closed
/// and reopened.
pub const UNAVAILABLE: &str = "this page is unavailable (its drawing could not be rebuilt); close and reopen it";

/// Most points one WIRE accepts: a route's own bound.
pub(crate) const MAX_WIRE_POINTS: usize = ecad_model::objects::route::MAX_POINTS;

pub(crate) use ecad_electrical::commands::input::MAX_HANDLES;

pub(crate) fn plain_style(p: &Project) -> Style {
    Style { layer: p.default_layer, color: Color::ByLayer, linetype: ecad_model::text!(ecad_model::LinetypeName, "ByLayer"), lineweight: -1 }
}
