//! Control, row, bar and tool sizes ("Spacing, sizes, radii"), px at 100 % UI scale.

/// Small control height.
pub const CONTROL_SMALL: f32 = 24.0;
/// Default control height (buttons, fields).
pub const CONTROL: f32 = 28.0;
/// Search field height.
pub const SEARCH_FIELD: f32 = 32.0;
/// List row.
pub const ROW_LIST: f32 = 28.0;
/// Table row.
pub const ROW_TABLE: f32 = 30.0;
/// Group row.
pub const ROW_GROUP: f32 = 32.0;
/// The title bar (34 px): ECAD, Home, File, save, undo, redo, the project and page, the right-hand
/// buttons and the window's own.
pub const TITLE_BAR: f32 = 34.0;
/// The ribbon in two rows: tabs (28), tools (56) and the groups' captions (16).
pub const RIBBON: f32 = 100.0;
/// The ribbon in one row: tabs over a row of tools with their labels beside the icons, no captions.
pub const RIBBON_ONE_ROW: f32 = 64.0;
/// The ribbon's tab row.
pub const RIBBON_TABS: f32 = 28.0;
/// The ribbon's group captions.
pub const RIBBON_CAPTION: f32 = 16.0;
/// The workspace tile at the ribbon's left.
pub const WORKSPACE_TILE: f32 = 88.0;
/// Panel header.
pub const PANEL_HEADER: f32 = 36.0;
/// A status mark beside a state's words (the agent icon, its popup, the Agent panel's pill).
pub const STATUS_MARK: f32 = 6.0;
/// The bottom bar (status, the page well and the view): one floating line.
pub const STATUS_BAR: f32 = 36.0;
/// How far a floating bar or panel sits in from the window's edges.
pub const FLOAT_INSET: f32 = 10.0;
/// Tool button height (54 × 44, an icon over a label).
pub const TOOL_BUTTON: f32 = 44.0;
/// Tool button width in the strip.
pub const TOOL_BUTTON_W: f32 = 54.0;
/// Tool strip width; the inspector's collapsed rail is the same.
pub const TOOL_STRIP: f32 = 56.0;
/// Icon inside a tool button.
pub const TOOL_ICON: f32 = 18.0;
/// The label under a tool button's icon.
pub const TOOL_LABEL: f32 = 10.0;
/// The bottom bar's page well.
pub const PAGE_WELL: f32 = 880.0;
/// Icon button outside the tool strip: the default control height.
pub const ICON_BUTTON: f32 = 28.0;
/// Icon grid: icons are drawn on a 16 px grid ([`crate::tokens::line::ICON_STROKE_PX`]).
pub const ICON: f32 = 16.0;
/// The label column of a panel's value rows (inspector and Project panel).
pub const LABEL_COLUMN: f32 = 96.0;
/// A section header's fold chevron.
pub const CHEVRON: f32 = 16.0;
/// A small dialog's content width: a question, a name to type.
pub const DIALOG_S: f32 = 400.0;
/// A dialog's usual content width: a short form, a list to choose from.
pub const DIALOG_M: f32 = 560.0;

/// Every token as `(name, px)`, names as in `tokens.md`.
pub const ALL: [(&str, f32); 28] = [
    ("size.control_small", CONTROL_SMALL),
    ("size.control", CONTROL),
    ("size.search_field", SEARCH_FIELD),
    ("size.row_list", ROW_LIST),
    ("size.row_table", ROW_TABLE),
    ("size.row_group", ROW_GROUP),
    ("size.title_bar", TITLE_BAR),
    ("size.ribbon", RIBBON),
    ("size.ribbon_one_row", RIBBON_ONE_ROW),
    ("size.ribbon_tabs", RIBBON_TABS),
    ("size.ribbon_caption", RIBBON_CAPTION),
    ("size.workspace_tile", WORKSPACE_TILE),
    ("size.panel_header", PANEL_HEADER),
    ("size.status_mark", STATUS_MARK),
    ("size.status_bar", STATUS_BAR),
    ("size.float_inset", FLOAT_INSET),
    ("size.tool_button", TOOL_BUTTON),
    ("size.tool_button_w", TOOL_BUTTON_W),
    ("size.tool_strip", TOOL_STRIP),
    ("size.tool_icon", TOOL_ICON),
    ("size.tool_label", TOOL_LABEL),
    ("size.page_well", PAGE_WELL),
    ("size.icon_button", ICON_BUTTON),
    ("size.icon", ICON),
    ("size.label_column", LABEL_COLUMN),
    ("size.chevron", CHEVRON),
    ("size.dialog_s", DIALOG_S),
    ("size.dialog_m", DIALOG_M),
];
