//! The names of the shell's icons. `ecad-widgets` paints each one in code from lines,
//! arcs and circles on a 16 px grid; nothing here draws. A new icon adds a name here and a
//! painter in `ecad-widgets` together.

/// An icon of the shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    // The seven tool groups of the Draw workspace.
    /// Select (V): an arrow pointer.
    Select,
    /// Wire (W): a line between two end rings.
    Wire,
    /// Place (P): a symbol box with a connection point ring on a line.
    Place,
    /// Cable (C): a slash across three lines.
    Cable,
    /// Draw (D): an arc over a line.
    Draw,
    /// Box (B): a dashed box.
    Box,
    /// Text (T): a letter T.
    Text,
    // The four workspaces.
    /// Draw workspace: a page.
    WorkspaceDraw,
    /// Lists workspace: rows.
    WorkspaceLists,
    /// Library workspace: shelves of symbols.
    WorkspaceLibrary,
    /// Release workspace: a printer with a sheet coming out.
    WorkspaceRelease,
    // Shell.
    /// Search: a lens.
    Search,
    /// Checks: a ticked ring.
    Checks,
    /// Agent presence: a ring with two eyes.
    Agent,
    /// History: a clock arc with an arrow.
    History,
    /// Pages: stacked sheets.
    Pages,
    /// Devices: a component box with two leads.
    Devices,
    /// Collapse a panel: a bar and an arrow into it.
    Collapse,
    /// Close: a cross.
    Close,
    /// Chevron pointing left.
    ChevronLeft,
    /// Chevron pointing right.
    ChevronRight,
    /// Chevron pointing up.
    ChevronUp,
    /// Chevron pointing down.
    ChevronDown,

    // The actions' icons (wheel slots, flyouts, search).
    /// Delete: a bin.
    Delete,
    /// Go to: an arrow out of a box.
    GoTo,
    /// Show its row: table rows with one marked.
    ShowRow,
    /// Edit: a pencil.
    Edit,
    /// Properties: a list with a pointer.
    Properties,
    /// Rotate: a turning arrow.
    Rotate,
    /// Mirror: two halves about an axis.
    Mirror,
    /// Duplicate: two overlapping boxes.
    Duplicate,
    /// Connect: a lead into a ring.
    Connect,
    /// Disconnect: a lead apart from a ring.
    Disconnect,
    /// Number: a hash.
    Number,
    /// Move: four arrows.
    Move,
    /// Paste: a sheet on a board.
    Paste,
    /// New page: a sheet with a plus.
    NewPage,
    /// Line: a diagonal line with end points.
    Line,
    /// Polyline: a bent line.
    Polyline,
    /// Rectangle.
    Rectangle,
    /// Circle.
    Circle,
    /// Arc.
    Arc,
    /// Terminal: a terminal block with a screw ring.
    TerminalBlock,
    /// Junction: a dot where lines meet.
    Junction,
    /// Revision cloud: a scalloped outline.
    Cloud,
    /// Show or hide: an eye.
    Eye,
    /// Connector: a socket's cup over a plug's pin.
    Connector,
    /// New symbol: a symbol box with a plus at its corner.
    NewSymbol,
    /// Connection point (the builder's C tool): a ring on a lead.
    ConnectionPoint,
    /// Text slot (the builder's S tool): a dashed box with an anchor dot.
    TextSlot,
    /// Origin (the builder's O tool): a cross in a ring.
    Origin,
    /// Book: an open book (the Book panel).
    Book,
    /// PLC: a node with three cards (the PLC group).
    Plc,
    /// Snap: a cross hair on a dot (the Snap toggle).
    Snap,
    /// Grid: a hash of four lines (the Grid toggle).
    Grid,
    /// Ortho: a right angle with a square corner mark (the Ortho toggle).
    Ortho,
    /// Dark theme: a crescent (the light/dark switch).
    Moon,
    /// People talking: a speech bubble.
    Chat,
    /// Light theme: a ring with eight rays (the light/dark switch).
    Sun,
    /// Help: a question mark in a ring (the top bar).
    Help,
    /// Page group: a folder with a tab (a page group in the well).
    Folder,
    /// Favourites: a five-pointed star.
    Star,
    /// Previous group: two chevrons (the page well).
    ChevronsLeft,
    /// Next group: two chevrons (the page well).
    ChevronsRight,
    /// Fit: four corner marks (the view group).
    Fit,
    /// Zoom out: a dash (the view group).
    Minus,
    /// Zoom in: a plus (the view group).
    Plus,
    /// Draw tools: a pencil (the Draw group).
    Pencil,
    /// Device tools: a body on a lead (the Device group).
    Pin,
    /// Terminal tools: a lead through a ring with a slash (the Terminal group).
    TerminalBlockPin,
    /// Wire tools: a wire bending up from one end ring to another (the Wire group).
    WireBend,
    /// Several parallel wires.
    WireSet,
    /// Cable tools: three leads tied by two strokes (the Cable group).
    CableBundle,
    /// Location tools: a dashed box with a marked corner (the Location group).
    LocationBox,
    /// Device browser: three squares and a plus.
    DeviceGrid,
    /// Share: an arrow rising out of a tray (the top bar).
    Share,
    /// Home: a house (the title bar's home page).
    Home,
    /// Save: a disk with its label (the title bar).
    Save,
    /// Undo: an arrow curving back to the left (the title bar).
    Undo,
    /// Redo: an arrow curving on to the right (the title bar).
    Redo,
    /// Settings: a gear (the title bar's Preferences).
    Gear,
    /// Report a problem: a beetle with six legs (Home).
    Bug,
    /// Calculations: the power symbol (the Calculations workspace).
    Power,
    /// Minimize: a bar (the window buttons).
    Minimize,
    /// Maximize: a square (the window buttons).
    Maximize,
    /// Restore: two overlapping squares (the window buttons).
    Restore,
    /// Filter: a funnel (the ribbon).
    Filter,
    /// Table: a grid with a header row (the ribbon).
    Table,
    /// 3D: a cube in three faces (the ribbon).
    Cube,
    /// Image: a framed landscape (a picture on a page).
    Image,
    /// Can't be changed: a closed padlock.
    Lock,
    /// What something is and how it is used: an i in a circle.
    Info,
    /// Simulation workspace: a triangle in a ring.
    WorkspaceSimulation,
    /// Play: a triangle (the ribbon).
    Play,
    /// Pause: two bars (the ribbon).
    Pause,
    /// Step: a bar and a triangle (the ribbon).
    Step,
    /// Stop: a square (the ribbon).
    Stop,
    /// Flow: an arrow head on a line (the ribbon).
    Flow,
}

impl Icon {
    /// Every icon, in declaration order.
    pub const ALL: [Icon; 98] = [
        Icon::Select,
        Icon::Wire,
        Icon::Place,
        Icon::Cable,
        Icon::Draw,
        Icon::Box,
        Icon::Text,
        Icon::WorkspaceDraw,
        Icon::WorkspaceLists,
        Icon::WorkspaceLibrary,
        Icon::WorkspaceRelease,
        Icon::Search,
        Icon::Checks,
        Icon::Agent,
        Icon::History,
        Icon::Pages,
        Icon::Devices,
        Icon::Collapse,
        Icon::Close,
        Icon::ChevronLeft,
        Icon::ChevronRight,
        Icon::ChevronUp,
        Icon::ChevronDown,
        Icon::Delete,
        Icon::GoTo,
        Icon::ShowRow,
        Icon::Edit,
        Icon::Properties,
        Icon::Rotate,
        Icon::Mirror,
        Icon::Duplicate,
        Icon::Connect,
        Icon::Disconnect,
        Icon::Number,
        Icon::Move,
        Icon::Paste,
        Icon::NewPage,
        Icon::Line,
        Icon::Polyline,
        Icon::Rectangle,
        Icon::Circle,
        Icon::Arc,
        Icon::TerminalBlock,
        Icon::Junction,
        Icon::Cloud,
        Icon::Eye,
        Icon::Connector,
        Icon::NewSymbol,
        Icon::ConnectionPoint,
        Icon::TextSlot,
        Icon::Origin,
        Icon::Book,
        Icon::Plc,
        Icon::Snap,
        Icon::Grid,
        Icon::Ortho,
        Icon::Moon,
        Icon::Chat,
        Icon::Sun,
        Icon::Help,
        Icon::Folder,
        Icon::Star,
        Icon::ChevronsLeft,
        Icon::ChevronsRight,
        Icon::Fit,
        Icon::Minus,
        Icon::Plus,
        Icon::Pencil,
        Icon::Pin,
        Icon::TerminalBlockPin,
        Icon::WireBend,
        Icon::WireSet,
        Icon::CableBundle,
        Icon::LocationBox,
        Icon::DeviceGrid,
        Icon::Share,
        Icon::Home,
        Icon::Save,
        Icon::Undo,
        Icon::Redo,
        Icon::Gear,
        Icon::Bug,
        Icon::Power,
        Icon::Minimize,
        Icon::Maximize,
        Icon::Restore,
        Icon::Filter,
        Icon::Table,
        Icon::Cube,
        Icon::Image,
        Icon::Lock,
        Icon::Info,
        Icon::WorkspaceSimulation,
        Icon::Play,
        Icon::Pause,
        Icon::Step,
        Icon::Stop,
        Icon::Flow,
    ];

    /// A readable name, used as the accessible label of an icon with no label of its own.
    pub const fn name(self) -> &'static str {
        match self {
            Icon::Select => "Select",
            Icon::Wire => "Wire",
            Icon::Place => "Place",
            Icon::Cable => "Cable",
            Icon::Draw => "Draw",
            Icon::Box => "Box",
            Icon::Text => "Text",
            Icon::WorkspaceDraw => "Draw workspace",
            Icon::WorkspaceLists => "Lists workspace",
            Icon::WorkspaceLibrary => "Library workspace",
            Icon::WorkspaceRelease => "Release workspace",
            Icon::Search => "Search",
            Icon::Checks => "Checks",
            Icon::Agent => "Agent",
            Icon::History => "History",
            Icon::Pages => "Pages",
            Icon::Devices => "Devices",
            Icon::Collapse => "Collapse",
            Icon::Close => "Close",
            Icon::ChevronLeft => "Chevron left",
            Icon::ChevronRight => "Chevron right",
            Icon::ChevronUp => "Chevron up",
            Icon::ChevronDown => "Chevron down",
            Icon::Delete => "Delete",
            Icon::GoTo => "Go to",
            Icon::ShowRow => "Show row",
            Icon::Edit => "Edit",
            Icon::Properties => "Properties",
            Icon::Rotate => "Rotate",
            Icon::Mirror => "Mirror",
            Icon::Duplicate => "Duplicate",
            Icon::Connect => "Connect",
            Icon::Disconnect => "Disconnect",
            Icon::Number => "Number",
            Icon::Move => "Move",
            Icon::Paste => "Paste",
            Icon::NewPage => "New page",
            Icon::Line => "Line",
            Icon::Polyline => "Polyline",
            Icon::Rectangle => "Rectangle",
            Icon::Circle => "Circle",
            Icon::Arc => "Arc",
            Icon::TerminalBlock => "Terminal",
            Icon::Junction => "Junction",
            Icon::Cloud => "Revision cloud",
            Icon::Eye => "Show or hide",
            Icon::Connector => "Connector",
            Icon::NewSymbol => "New symbol",
            Icon::ConnectionPoint => "Connection point",
            Icon::TextSlot => "Text slot",
            Icon::Origin => "Origin",
            Icon::Book => "Book",
            Icon::Plc => "PLC",
            Icon::Snap => "Snap",
            Icon::Grid => "Grid",
            Icon::Ortho => "Ortho",
            Icon::Moon => "Dark theme",
            Icon::Chat => "Chat",
            Icon::Sun => "Light theme",
            Icon::Help => "Help",
            Icon::Folder => "Page group",
            Icon::Star => "Favourites",
            Icon::ChevronsLeft => "Previous group",
            Icon::ChevronsRight => "Next group",
            Icon::Fit => "Fit",
            Icon::Minus => "Zoom out",
            Icon::Plus => "Zoom in",
            Icon::Pencil => "Draw tools",
            Icon::Pin => "Device tools",
            Icon::TerminalBlockPin => "Terminal tools",
            Icon::WireBend => "Wire tools",
            Icon::WireSet => "Several wires",
            Icon::CableBundle => "Cable tools",
            Icon::LocationBox => "Location tools",
            Icon::DeviceGrid => "Device browser",
            Icon::Share => "Share",
            Icon::Home => "Home",
            Icon::Save => "Save",
            Icon::Undo => "Undo",
            Icon::Redo => "Redo",
            Icon::Gear => "Settings",
            Icon::Bug => "Report a problem",
            Icon::Power => "Calculations",
            Icon::Minimize => "Minimize",
            Icon::Maximize => "Maximize",
            Icon::Restore => "Restore",
            Icon::Filter => "Filter",
            Icon::Table => "Table",
            Icon::Cube => "3D",
            Icon::Image => "Image",
            Icon::Lock => "Locked",
            Icon::Info => "About",
            Icon::WorkspaceSimulation => "Simulation workspace",
            Icon::Play => "Play",
            Icon::Pause => "Pause",
            Icon::Step => "Step",
            Icon::Stop => "Stop",
            Icon::Flow => "Flow",
        }
    }
}
