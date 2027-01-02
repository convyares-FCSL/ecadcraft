//! The ribbon under the title bar, as the suite's: the workspace tile at the left, then the tabs with
//! Search commands (Ctrl+Space) at the right, the tools in captioned groups and, in two rows, the groups'
//! captions under them. Its contents are data ([`crate::commands::ribbon`]).
//!
//! - **The tile** shows the workspace and opens the switcher: the ten workspaces under four
//!   headings, each with what it is for and its key (Ctrl+1 to Ctrl+9, then Ctrl+0).
//! - **Tabs:** the workspace's tabs; on a report page Draw has one tab, Report, in place of those that draw.
//! - **Buttons** show their icon, their label and their key cap. A button that cannot run now stays in
//!   place, greyed, and its hover says why. What is not built is not shown.
//! - **Captions** open the group's panel: what is not in its row, and the tools of the tool groups it
//!   lists, with their keys. A group with nothing more than its row has no panel.
//! - **Folding:** when the groups do not fit, buttons go into the panels and then groups fold into their caption
//!   button in their data's order (in Draw from the right, and Wire and Move stay), never cut; what fits in the room the
//!   others leave stays open.
//! - **One row** (a window under [`crate::shell::layout::TWO_ROW_MIN_H`] tall, or Preferences ▸
//!   Layout): the label beside the icon and no captions; a group's list opens from its divider.

use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::commands::actions::{self, Enabled};
use crate::commands::ribbon::{self, Button, Group, LibraryRun, Menu, PageType, RowRun, Run, STAYS, ShellRun, Stand, TerminalsPart, TerminalsRun};
use crate::shell::app::App;
use crate::shell::view_shown::ZOOMS;
use crate::shell::{ListsView, Tab, Workspace, bar};
use crate::simulation::manage::Part;

/// Accessible labels.
pub const TILE: &str = "Workspace";
pub const SEARCH: &str = "Search commands";

/// The ribbon's inset from the window's edges and between its cards.
const INSET: f32 = 4.0;
/// Room round the ribbon for its shadow.
const SHADOW_ROOM: f32 = 24.0;
/// The tools row's height in two rows and in one.
const TOOLS_H: f32 = 56.0;
const TOOLS_ONE_ROW_H: f32 = 32.0;
/// The search field's width and its key cap's.
const SEARCH_W: f32 = 300.0;
/// The switcher's width and a row's height.
const SWITCHER_W: f32 = 500.0;
const SWITCHER_ROW: f32 = 60.0;
/// The small tile a workspace's icon sits in.
const SWITCHER_ICON: f32 = 34.0;
/// A folded group's button: its caption beside a chevron.
const FOLDED_PAD: f32 = 10.0;
/// In one row, the button at a group's right end that opens its list.
const LIST_W: f32 = 14.0;

/// Terminals' button that opens a menu.
const ACCESSORY: Run = Run::Shell(ShellRun::Terminals(TerminalsRun::Accessory));
const TO_POSITION: Run = Run::Shell(ShellRun::Terminals(TerminalsRun::ToPosition));
const SIDE_PANELS: Run = Run::Shell(ShellRun::SidePanels);

/// What a click in the ribbon asks for, done after the frame's drawing.
#[derive(Clone, Copy)]
enum Ask {
    Run(Run),
    Tool(&'static actions::Action),
    Tab(Tab),
    Workspace(Workspace),
}

/// The ribbon's state between frames: the open group list.
#[derive(Debug, Default)]
pub struct RibbonState {
    /// The caption whose list is open, by group caption.
    pub open: Option<&'static str>,
    /// The switcher is open.
    pub switcher: bool,
    /// The Snap, Grid or Ortho popout open while hovered.
    pub popout: Option<&'static str>,
    /// Terminals' Accessory menu is open.
    pub accessories: bool,
    /// Where it opens when a row's menu asked for it; else under its button.
    pub accessories_at: Option<egui::Pos2>,
    /// Terminals' list of fuse terminals to make strip positions of is open.
    pub fuses: bool,
    /// View ▸ Panels' list is open.
    pub panels: bool,
    /// The name typed in Accessory's menu for one of one's own.
    pub accessory_name: String,
    /// Terminals' Paste was pressed: the window asks the system for the clipboard's text.
    pub paste: bool,
    /// Rows a button made, as CSV with how many there are: they go on the clipboard at the next frame.
    pub copy: Option<(String, usize)>,
    /// The terminals last copied from a strip.
    pub copied: Option<crate::terminal_strips::edit::Copied>,
    /// What a button did or why it could not, for the bottom bar to say at the next frame.
    pub said: Option<String>,
}

/// Draw the ribbon in `rect`.
pub fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect, one_row: bool) {
    if let Some(words) = t.ribbon.said.take() {
        crate::shell::status_bar::say(ui.ctx(), &words);
    }
    if let Some((csv, rows)) = t.ribbon.copy.take() {
        crate::workspace::copy_csv(ui.ctx(), csv, rows);
    }
    if std::mem::take(&mut t.ribbon.paste) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
    }
    // The ribbon floats over the backdrop (on a page, over the canvas, which runs up to the title bar):
    // only its tile and its card take clicks; the backdrop between them stays the canvas's.
    let area = egui::Area::new(area_id()).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).movable(false).interactable(true);
    area.show(&ui.ctx().clone(), |ui| {
        ui.set_clip_rect(rect.expand(SHADOW_ROOM));
        floating(t, ui, rect, one_row);
    });
}

/// The area the ribbon floats in.
pub(crate) fn area_id() -> egui::Id {
    egui::Id::unique("ecad.ribbon")
}

/// The workspace tile's place in the ribbon's `rect`.
fn tile_in(rect: Rect) -> Rect {
    Rect::from_min_size(rect.min + vec2(INSET * 2.0, INSET), vec2(size::WORKSPACE_TILE, rect.height() - 2.0 * INSET))
}

/// The workspace tile's second line, in the largest type up to [`ui_type::SMALL`] that keeps it inside the tile: the word
/// is longer in some languages, and a wider tile would take the room of the tools.
fn tile_words(ui: &egui::Ui) -> (String, ui_type::TypeStyle) {
    let words = format!("{} ⌄", crate::text::label(TILE));
    let room = size::WORKSPACE_TILE - 2.0 * space::S;
    let scale = (room / bar::text_width(ui, &words, ui_type::SMALL)).min(1.0);
    // In half points, so the letters stay sharp.
    let size = (ui_type::SMALL.size * scale * 2.0).floor() / 2.0;
    (words, ui_type::TypeStyle { size, ..ui_type::SMALL })
}

/// The place in `rect` of the card holding the tabs and the tools.
pub(crate) fn card_in(rect: Rect) -> Rect {
    let tile = tile_in(rect);
    Rect::from_min_max(pos2(tile.right() + INSET * 2.0, tile.top()), pos2(rect.right() - INSET * 2.0, tile.bottom()))
}

/// The ribbon's tile and card, in its floating layer.
fn floating(t: &mut App, ui: &mut egui::Ui, rect: Rect, one_row: bool) {
    let page = t.ribbon_page_type();
    let workspace = t.shell.state.workspace;
    let tab = t.shell.state.tab();
    let mut asks = Vec::new();

    // One common background: the backdrop (and on a page the canvas) runs under the ribbon up to the
    // title bar; the ribbon's tile and card float on it.
    // The tile.
    let tile = tile_in(rect);
    shadow(ui, tile);
    if tile_button(ui, tile, workspace, t.ribbon.switcher, one_row) {
        t.ribbon.switcher = !t.ribbon.switcher;
    }
    if t.ribbon.switcher {
        switcher(ui, tile, workspace, &mut t.ribbon.switcher, &mut asks);
    }

    // The card holding the tabs and the tools.
    let card = card_in(rect);
    shadow(ui, card);
    ui.allocate_rect(card, egui::Sense::hover());
    card_frame(ui, card);
    let tabs_row = Rect::from_min_size(card.min, vec2(card.width(), size::RIBBON_TABS));
    tabs(ui, tabs_row, workspace, tab, page, &mut asks);
    // A hairline across the card between the tabs and the tools.
    ui.painter().hline(
        card.x_range().shrink(line::HAIRLINE_PX),
        tabs_row.bottom() - 0.5,
        egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line)),
    );
    let tools_h = if one_row { TOOLS_ONE_ROW_H } else { TOOLS_H };
    let tools = Rect::from_min_size(pos2(card.left(), tabs_row.bottom()), vec2(card.width(), tools_h));
    let captions = (!one_row).then(|| Rect::from_min_max(pos2(card.left(), tools.bottom()), pos2(card.right(), card.bottom())));
    let groups = groups_now(t);
    groups_row(t, ui, tools, captions, groups, one_row, &mut asks);

    for ask in asks {
        match ask {
            Ask::Run(run) => t.ribbon_run(run),
            Ask::Tool(a) => t.start_from_ribbon(a),
            Ask::Tab(tab) => {
                t.walks();
                t.shell.state.set_tab(tab);
            }
            Ask::Workspace(w) => t.choose_workspace(w),
        }
    }
}

/// The one shadow under a floating part of the ribbon.
fn shadow(ui: &egui::Ui, r: Rect) {
    ui.painter().add(ecad_widgets::style::shadow().as_shape(r, ecad_widgets::style::corner(radius::TILE)));
}

/// The card's ground and hairline.
fn card_frame(ui: &egui::Ui, card: Rect) {
    let s = ecad_widgets::SHELL;
    ui.painter().rect(
        card,
        ecad_widgets::style::corner(radius::TILE),
        ecad_widgets::color(s.panel),
        egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        egui::StrokeKind::Inside,
    );
}

/// The workspace tile: its icon, its name and "Workspace ▾"; returns whether it was clicked.
fn tile_button(ui: &mut egui::Ui, tile: Rect, w: Workspace, open: bool, one_row: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let label = format!("{} {}", crate::text::label(TILE), w.label());
    let r = ui.interact(tile, egui::Id::unique("ecad.ribbon.tile"), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &label));
    ui.ctx().accesskit_node_builder(r.id, |n| n.set_expanded(open));
    let fill = if open {
        s.active
    } else if r.hovered() {
        s.hover
    } else {
        s.panel
    };
    ui.painter().rect(
        tile,
        ecad_widgets::style::corner(radius::TILE),
        ecad_widgets::color(fill),
        egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        egui::StrokeKind::Inside,
    );
    // The accent along the top edge and round its two top corners marks it as the workspace's own.
    let top_r = radius::TILE;
    let band = Rect::from_min_max(tile.min, pos2(tile.right(), tile.top() + top_r));
    ui.painter().with_clip_rect(band.intersect(ui.clip_rect())).rect_stroke(
        tile,
        ecad_widgets::style::corner(radius::TILE),
        egui::Stroke::new(line::EMPHASIS_PX, ecad_widgets::color(s.accent)),
        egui::StrokeKind::Inside,
    );
    let c = tile.center();
    let (icon_y, name_y, sub_y) = if one_row { (c.y - 14.0, c.y + 2.0, c.y + 16.0) } else { (c.y - 20.0, c.y + 2.0, c.y + 20.0) };
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(c.x, icon_y), vec2(size::TOOL_ICON, size::TOOL_ICON)),
        w.icon(),
        ecad_widgets::color(s.text),
    );
    ui.painter().text(pos2(c.x, name_y), egui::Align2::CENTER_CENTER, w.label(), bar::font(ui, ui_type::BODY_EMPHASIS), ecad_widgets::color(s.text));
    let (sub, style) = tile_words(ui);
    ui.painter().text(pos2(c.x, sub_y), egui::Align2::CENTER_CENTER, sub, bar::font(ui, style), ecad_widgets::color(s.text_3));
    if r.clicked() {
        ecad_widgets::live::announce(ui.ctx(), &label);
    }
    r.clicked()
}

/// The switcher under the tile: the workspaces in the order of the work, each with what it is for, its
/// tabs and its key; the one shown is tinted and says so.
fn switcher(ui: &mut egui::Ui, tile: Rect, current: Workspace, open: &mut bool, asks: &mut Vec<Ask>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let rows = Workspace::ALL.len() as f32 * SWITCHER_ROW + size::ROW_LIST;
    let area = egui::Area::new(egui::Id::unique("ecad.ribbon.switcher"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(tile.left(), tile.bottom() + space::XS));
    let resp = area.show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).fill(col(s.panel)).show(ui, |ui| {
            ui.set_width(SWITCHER_W);
            ui.set_min_height(rows);
            ui.spacing_mut().item_spacing.y = space::XXS;
            ui.label(egui::RichText::new(crate::text::label(TILE).to_uppercase()).font(bar::font(ui, ui_type::CAPTION)).color(col(s.text_3)));
            for (i, w) in Workspace::ALL.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(vec2(SWITCHER_W, SWITCHER_ROW), egui::Sense::click());
                let on = *w == current;
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::MenuItem, true, on, w.label()));
                let fill = if on {
                    Some(s.accent_soft)
                } else if resp.hovered() || resp.has_focus() {
                    Some(s.hover)
                } else {
                    None
                };
                if let Some(f) = fill {
                    ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::ROW), col(f));
                }
                if on {
                    ui.painter().vline(
                        r.left() + line::CURRENT_BAR_PX / 2.0,
                        r.y_range(),
                        egui::Stroke::new(line::CURRENT_BAR_PX, col(s.accent_text)),
                    );
                }
                // The icon in its own small tile.
                let boxed = Rect::from_center_size(pos2(r.left() + space::L + SWITCHER_ICON / 2.0, r.center().y), vec2(SWITCHER_ICON, SWITCHER_ICON));
                ui.painter().rect(
                    boxed,
                    ecad_widgets::style::corner(radius::BUTTON),
                    col(s.raised),
                    egui::Stroke::new(line::HAIRLINE_PX, col(s.line)),
                    egui::StrokeKind::Inside,
                );
                let icon = Rect::from_center_size(boxed.center(), vec2(size::TOOL_ICON, size::TOOL_ICON));
                ecad_widgets::icons::paint(ui.painter(), icon, w.icon(), col(if on { s.accent_text } else { s.text }));
                let x = boxed.right() + space::L;
                let end = bar::text_at(ui, x, r.top() + 14.0, w.label(), ui_type::BODY_EMPHASIS, col(s.text));
                if on {
                    bar::text_at(ui, end + space::M, r.top() + 14.0, tr!("electrical.current"), ui_type::SMALL, col(s.text_3));
                }
                bar::text_at(ui, x, r.top() + 31.0, w.purpose(), ui_type::SMALL, col(s.text_2));
                // Its tabs, as the ribbon names them (View is every workspace's, so it is left out).
                let tabs: Vec<&str> = w.tabs().iter().filter(|t| **t != Tab::View).map(|t| tab_label(*t, *w, PageType::Schematic)).collect();
                bar::text_at(ui, x, r.top() + 47.0, &tabs.join(" \u{b7} "), ui_type::SMALL, col(s.text_3));
                if let Some(key) = crate::shell::keymap::first_words(&format!("workspace.{}", i + 1)) {
                    keycap(ui, pos2(r.right() - space::M, r.center().y), &key, true);
                }
                if resp.clicked() {
                    asks.push(Ask::Workspace(*w));
                    *open = false;
                }
            }
        });
    });
    let clicked_out = ui.ctx().input(|i| i.pointer.any_click())
        && !resp.response.contains_pointer()
        && !tile.contains(ui.ctx().pointer_interact_pos().unwrap_or_default());
    if clicked_out || crate::shell::keys::escape_pressed(ui.ctx()) {
        *open = false;
    }
}

/// The tabs, from the card's left; returns where the search field may start.
fn tabs(ui: &mut egui::Ui, row: Rect, w: Workspace, current: Tab, page: PageType, asks: &mut Vec<Ask>) -> f32 {
    let mut x = row.left() + space::S;
    let y = row.center().y + space::XXS;
    // A report page shows its own tab while the one chosen is for drawing, which comes back with the next page drawn.
    let report = w == Workspace::Draw && page == PageType::Report;
    let current = if report && current.draws() { Tab::Page } else { current };
    let mut after_drawing = false;
    for tab in w.tabs().iter().filter(|t| !report || **t == Tab::Page || !t.draws()) {
        // A rule stands between the tabs that draw and the rest.
        if std::mem::replace(&mut after_drawing, tab.draws()) && !tab.draws() {
            x += space::S;
            let rule = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line));
            ui.painter().vline(x, egui::Rangef::new(y - space::S, y + space::S), rule);
            x += space::S;
        }
        let text = tab_label(*tab, w, page);
        let widget = ecad_widgets::ribbon::RibbonTab::new(text, *tab == current);
        let width = widget.width(ui);
        let r = Rect::from_center_size(pos2(x + width / 2.0, y), vec2(width, size::CONTROL_SMALL));
        if widget.show_at(ui, r, egui::Id::unique(("ecad.ribbon.tab", text))).clicked() {
            asks.push(Ask::Tab(*tab));
        }
        x = r.right() + space::XXS;
    }
    x + space::M
}

/// A tab's name: Draw's first tab is Report on a report page.
pub(crate) fn tab_label(tab: Tab, w: Workspace, page: PageType) -> &'static str {
    match (w, tab) {
        (Workspace::Draw, Tab::Page) if page == PageType::Report => tr!("reports.list.report"),
        _ => tab.label(),
    }
}

/// Search commands at the right of the tab row (Ctrl+Space), when there is room.
pub(crate) fn search(t: &mut App, ui: &mut egui::Ui, row: Rect, left: f32) {
    let w = SEARCH_W.min(row.right() - space::S - left);
    if w < SEARCH_W / 2.0 {
        return;
    }
    let field = Rect::from_min_size(pos2(row.right() - space::S - w, row.center().y - size::CONTROL_SMALL / 2.0), vec2(w, size::CONTROL_SMALL));
    let was = t.search.query.clone();
    let mut escaped = false;
    crate::shell::in_rect(ui, field, "ecad.ribbon.search", |ui| {
        escaped = ecad_widgets::prim::Field::new(&mut t.search.query, ecad_widgets::prim::FieldKind::Search, crate::text::label(SEARCH))
            .placeholder(crate::text::label(SEARCH))
            .width(w)
            .height(size::CONTROL_SMALL)
            .show(ui)
            .lost_focus()
            && crate::shell::keys::escape_pressed(ui.ctx());
    });
    if let Some(k) = crate::shell::keymap::first_words("search") {
        keycap(ui, pos2(field.right() - space::S, field.center().y), &k, true);
    }
    if escaped {
        t.search.close();
    } else if t.search.query != was {
        t.search.open = true;
    }
}

/// A key cap whose right edge (`right` true) or left edge is at `at`, centred on `at.y`.
fn keycap(ui: &egui::Ui, at: egui::Pos2, text: &str, right: bool) -> Rect {
    use ecad_widgets::prim::KeycapSize;
    let w = ecad_widgets::prim::keycap_width(ui, text, KeycapSize::Regular);
    let x = if right { at.x - w } else { at.x };
    ecad_widgets::prim::paint_keycap(ui, pos2(x, at.y - KeycapSize::Regular.height() / 2.0), text, KeycapSize::Regular)
}

/// A button's widget, with its translated label.
/// A button's key cap: the first chord of the key it names, as bound now.
fn key_text(b: &Button) -> Option<String> {
    b.key.and_then(crate::shell::keymap::first_words)
}

fn widget<'a>(b: &'a Button, key: Option<&'a str>, one_row: bool) -> ecad_widgets::ribbon::RibbonButton<'a> {
    ecad_widgets::ribbon::RibbonButton::new(b.icon, crate::text::label(b.label)).key(key).one_row(one_row)
}

/// A button's width: its label (or, in one row, its icon and label) with padding.
fn button_width(ui: &egui::Ui, b: &Button, one_row: bool) -> f32 {
    widget(b, key_text(b).as_deref(), one_row).width(ui)
}

/// How much of a group the ribbon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// All of its row.
    Whole,
    /// Its row without the buttons up to this number ([`Stand::Until`]), which are in its panel.
    Short(u8),
    /// Its caption alone.
    Folded,
}

/// Whether `b` is on the ribbon with `shown` of its group.
fn is_on_ribbon(b: &Button, shown: Shown) -> bool {
    match (shown, b.stand) {
        (Shown::Folded, _) | (_, Stand::Panel) => false,
        (Shown::Short(gone), Stand::Until(n)) => n > gone,
        (Shown::Short(_), Stand::Row) | (Shown::Whole, _) => true,
    }
}

/// When `b` leaves the row on a narrow window; 0 when it goes with its group.
fn turn(b: &Button) -> u8 {
    if let Stand::Until(n) = b.stand { n } else { 0 }
}

/// The buttons of `g` on the ribbon.
fn on_ribbon(g: &Group, shown: Shown) -> impl Iterator<Item = &'static Button> {
    g.buttons.iter().filter(move |b| is_on_ribbon(b, shown))
}

/// `g` without the buttons up to `n`, folded when that leaves none.
fn without(g: &Group, n: u8) -> Shown {
    let short = Shown::Short(n);
    if on_ribbon(g, short).next().is_some() { short } else { Shown::Folded }
}

/// The least of `g`'s row that is not folded.
fn shortest(g: &Group) -> Shown {
    let mut turns: Vec<u8> = g.buttons.iter().map(turn).filter(|n| *n > 0).collect();
    turns.sort_unstable();
    turns.into_iter().rev().map(|n| without(g, n)).find(|s| *s != Shown::Folded).unwrap_or(Shown::Whole)
}

/// A group's width with `shown` of it.
fn group_width(ui: &egui::Ui, g: &Group, shown: Shown, one_row: bool) -> f32 {
    if shown == Shown::Folded {
        return folded_width(ui, g);
    }
    let buttons: f32 = on_ribbon(g, shown).map(|b| button_width(ui, b, one_row)).sum();
    let caption = bar::text_width(ui, crate::text::label(g.caption), ui_type::CAPTION) + 2.0 * space::M;
    // In one row the list opens from a narrow button at the group's right end.
    let list = if one_row { LIST_W } else { 0.0 };
    buttons.max(caption) + list + 2.0 * space::S
}

/// A folded group's width: its caption beside a chevron.
fn folded_width(ui: &egui::Ui, g: &Group) -> f32 {
    bar::text_width(ui, crate::text::label(g.caption), ui_type::BODY) + size::TOOL_ICON + size::CHEVRON + 2.0 * FOLDED_PAD
}

/// How much of each group is shown so that they fit in `room`: first the buttons with a turn go into their groups' panels,
/// then whole groups fold, each in the groups' `fold` order, lowest first. In the room left, the folded groups that fit in it
/// open again, highest first, then the buttons that fit come back.
fn fitted(ui: &egui::Ui, groups: &[Group], room: f32, one_row: bool) -> Vec<Shown> {
    let mut shown = vec![Shown::Whole; groups.len()];
    let width = |f: &[Shown]| -> f32 { groups.iter().zip(f).map(|(g, f)| group_width(ui, g, *f, one_row)).sum() };
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by_key(|i| (groups.get(*i).map_or(0, |g| g.fold), std::cmp::Reverse(*i)));
    let last = groups.iter().flat_map(|g| g.buttons).map(turn).max().unwrap_or(0);
    let goes = |i: usize, n: u8| groups.get(i).filter(|g| g.buttons.iter().any(|b| turn(b) == n)).map(|g| (i, without(g, n)));
    let short = (1..=last).flat_map(|n| order.iter().filter_map(move |i| goes(*i, n)));
    let folds = order.iter().filter(|i| groups.get(**i).is_some_and(|g| g.fold != STAYS)).map(|i| (*i, Shown::Folded));
    let steps = short.chain(folds);
    for (i, to) in steps {
        if width(&shown) <= room {
            break;
        }
        if let Some(s) = shown.get_mut(i) {
            *s = to;
        }
    }
    // A wide group that folded can leave room for narrower ones that folded before it. A group of one button can be narrower
    // open than folded, so each that opens may make room for another: until none does.
    let mut opened = true;
    while std::mem::take(&mut opened) {
        for i in order.iter().rev() {
            let (Some(s), Some(g)) = (shown.get_mut(*i).filter(|s| **s == Shown::Folded), groups.get(*i)) else { continue };
            *s = shortest(g);
            if width(&shown) <= room {
                opened = true;
            } else if let Some(s) = shown.get_mut(*i) {
                *s = Shown::Folded;
            }
        }
    }
    // The room still left takes the buttons that fit in it again, the last to go first, but the first to go never
    // beside a group that folded just before theirs: a whole group is worth more than one of those.
    for (n, i) in order.iter().enumerate().rev() {
        let before = n.checked_sub(1).and_then(|n| shown.get(*order.get(n)?));
        let least = if before == Some(&Shown::Folded) { 1 } else { 0 };
        while let Some(Shown::Short(gone)) = shown.get(*i).copied().filter(|s| *s != Shown::Short(least)) {
            let more = if gone > 1 { Shown::Short(gone - 1) } else { Shown::Whole };
            if let Some(s) = shown.get_mut(*i) {
                *s = more;
            }
            if width(&shown) > room {
                if let Some(s) = shown.get_mut(*i) {
                    *s = Shown::Short(gone);
                }
                break;
            }
        }
    }
    shown
}

/// The groups in the tools row, and their captions under it in two rows.
fn groups_row(t: &mut App, ui: &mut egui::Ui, tools: Rect, captions: Option<Rect>, groups: &[Group], one_row: bool, asks: &mut Vec<Ask>) {
    let fitted = fitted(ui, groups, tools.width() - 2.0 * space::S, one_row);
    let mut x = tools.left() + space::S;
    for (g, shown) in groups.iter().zip(fitted) {
        let w = group_width(ui, g, shown, one_row);
        let area = Rect::from_min_size(pos2(x, tools.top()), vec2(w, tools.height()));
        let caption = captions.map(|c| Rect::from_min_size(pos2(x, c.top()), vec2(w, c.height())));
        // The list of a button that is not on the ribbon opens under its group.
        if g.buttons.iter().any(|b| b.run == TO_POSITION && !is_on_ribbon(b, shown)) {
            t.show_fuse_terminals(ui, area.union(caption.unwrap_or(area)));
        }
        if shown == Shown::Folded {
            let r = area.union(caption.unwrap_or(area));
            folded_group(t, ui, r, g, asks);
            if g.buttons.iter().any(|b| b.run == ACCESSORY) {
                t.accessory_popup(ui, r);
            }
            if g.buttons.iter().any(|b| b.run == SIDE_PANELS) {
                t.panels_popup(ui, r);
            }
            for b in g.buttons {
                t.simulation_popup(ui, b.run, r);
            }
        } else {
            let mut bx = area.left() + space::S;
            for b in on_ribbon(g, shown) {
                let bw = button_width(ui, b, one_row);
                let r = Rect::from_min_size(pos2(bx, area.top() + space::XXS), vec2(bw, area.height() - 2.0 * space::XXS));
                let was_open = (b.run == ACCESSORY && t.ribbon.accessories)
                    || (b.run == TO_POSITION && t.ribbon.fuses)
                    || (b.run == SIDE_PANELS && t.ribbon.panels)
                    || t.simulation_list_open(b.run);
                if b.run == TO_POSITION {
                    t.show_fuse_terminals(ui, r);
                }
                if b.run == ACCESSORY {
                    t.accessory_popup(ui, r);
                }
                if b.run == SIDE_PANELS {
                    t.panels_popup(ui, r);
                }
                t.simulation_popup(ui, b.run, r);
                // A click on Accessory or Panels while its menu is open only closes the menu.
                if let Some(run) = tool_button(t, ui, r, b, one_row).filter(|_| !was_open) {
                    asks.push(Ask::Run(run));
                }
                if let Run::Shell(ShellRun::Mode(m)) = b.run
                    && crate::shell::toggles::has_popout(m)
                {
                    mode_popout(t, ui, r, m);
                }
                bx += bw;
            }
            let list_at = caption.unwrap_or(Rect::from_min_size(pos2(area.right() - space::S - LIST_W, area.top()), vec2(LIST_W, area.height())));
            if let Some(c) = caption {
                caption_button(t, ui, c, g, shown, asks);
            } else {
                list_button(t, ui, list_at, g, shown, asks);
            }
        }
        x += w;
        // Each group's rule runs from the tabs' hairline to the card's foot.
        bar::vline(ui, x, tools.top(), captions.map_or(tools.bottom(), |c| c.bottom()) - line::HAIRLINE_PX);
    }
}

/// Why a ribbon button is greyed now, in words (its hover says it).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct Greyed(pub(crate) String);

impl From<String> for Greyed {
    fn from(why: String) -> Self {
        Greyed(why)
    }
}

impl From<&str> for Greyed {
    fn from(why: &str) -> Self {
        Greyed(why.to_string())
    }
}

/// Whether button `b` can run now, and why not.
pub(crate) fn enabled(t: &mut App, b: &Button) -> Result<(), Greyed> {
    match b.run {
        Run::Action(id) => match actions::find(id) {
            Some(a) => action_enabled(t, a),
            None => Err(Greyed::from(id)),
        },
        Run::Group(g) => match g.tools().into_iter().find(|a| a.is_tool()) {
            Some(a) => action_enabled(t, a),
            None => Err(Greyed::from(crate::text::label(g.name()))),
        },
        // Its two kinds of file are of the same rows, and a project that is read only gives them too.
        Run::Menu(m @ (Menu::Export | Menu::ExportParts | Menu::ExportReport)) => {
            m.group(t.shell.state.last_export).buttons.first().map_or(Ok(()), |b| enabled(t, b))
        }
        Run::Menu(_) if !t.writable() => Err(Greyed::from(crate::text::label(actions::READ_ONLY))),
        Run::Menu(Menu::Tag | Menu::BomRef | Menu::AutoPlace) => t.page_takes(false, true),
        Run::Menu(_) => Ok(()),
        Run::Shell(s) => t.shell_run_enabled(s),
    }
}

/// Whether action `a` can run now (no object picked).
fn action_enabled(t: &mut App, a: &actions::Action) -> Result<(), Greyed> {
    if !t.project_open() {
        return Err(Greyed::from(tr!("shell.ribbon.open_a_project")));
    }
    let writable = t.writable();
    match (a.enabled)(&actions::Context { target: None, writable }) {
        Enabled::Ok => t.page_takes(a.is_for_page(false), a.is_for_page(true)).and_then(|()| t.panels_page_takes(a.writes())),
        Enabled::Greyed { why, .. } => Err(Greyed::from(why)),
    }
}

/// What a button does, where its name alone does not say it: its tip has it, wherever the button stands.
fn does(t: &App, run: Run) -> Option<&'static str> {
    use crate::commands::ribbon::PlcRun;
    use ecad_engine::pointer::shown::What;
    let plc = t.table_shown() == Some(crate::shell::ListsView::Plc);
    match run {
        Run::Shell(ShellRun::Library(LibraryRun::Builder(run))) => t.symbol_shown().and_then(|b| b.run_does(run)),
        Run::Shell(ShellRun::Show(What::Potential)) => Some(tr!("shell.ribbon.show_potential_does")),
        Run::Shell(ShellRun::Plc(PlcRun::ImportVariables)) => Some(tr!("shell.ribbon.import_variables_does")),
        Run::Shell(ShellRun::Plc(PlcRun::ExportVariables)) => Some(tr!("shell.ribbon.export_variables_does")),
        Run::Shell(ShellRun::ImportList(ecad_electrical::lists::columns::ListKind::Io)) => Some(tr!("shell.ribbon.import_io_does")),
        Run::Menu(Menu::Export) if plc => Some(tr!("shell.ribbon.export_io_does")),
        _ => None,
    }
}

/// Whether button `b`'s tool is the one running, or its mode is on.
fn lit(t: &mut App, b: &Button) -> bool {
    let running = t.cad.session.running.as_ref().map(|r| r.id.to_ascii_lowercase());
    let runs = |c: &str| !c.is_empty() && running.as_deref() == Some(c.to_ascii_lowercase().as_str());
    match b.run {
        Run::Action(id) => {
            // Location and Function start one tool: the one the box is for is lit.
            actions::find(id).is_some_and(|a| a.is_tool() && runs(a.command)) && t.box_action().is_none_or(|of| of == id)
        }
        Run::Group(g) => g.tools().iter().any(|a| a.is_tool() && runs(a.command)),
        Run::Shell(ShellRun::Filters) => t.shell.filter.is_on(),
        Run::Shell(ShellRun::Mode(m)) => t.toggle_on(m),
        Run::Shell(ShellRun::SidePanels) => t.ribbon.panels,
        Run::Shell(ShellRun::Panel(tab)) => t.card_is_open(crate::shell::cards::Card::of_left(tab)),
        Run::Shell(ShellRun::Properties) => t.card_is_open(crate::shell::cards::Card::Device),
        Run::Shell(ShellRun::Checks) => t.checks_shown() && t.panel.checks.page().is_none(),
        Run::Shell(ShellRun::PageChecks) => t.checks_shown() && t.panel.checks.page().is_some(),
        Run::Shell(ShellRun::Show(w)) => t.shown_now().is_some_and(|x| x.what() == w),
        Run::Shell(ShellRun::Parts(r)) => t.parts_run_lit(r),
        Run::Shell(ShellRun::TableGroup) => t.list_is_grouped(),
        Run::Shell(ShellRun::Simulation(r)) => t.simulation_run_lit(r),
        Run::Shell(ShellRun::Library(r)) => t.library_run_lit(r),
        Run::Shell(ShellRun::Manage(ribbon::ManageRun::Show(part))) => t.shell.panels.shown.has(part),
        Run::Shell(ShellRun::AboutLink) => t.shell.panels.three_d.about,
        Run::Shell(ShellRun::Calc(c)) => t.dialogs.reports.as_ref().is_some_and(|r| match c {
            crate::commands::ribbon::CalcRun::Inrush => r.power.inrush,
            crate::commands::ribbon::CalcRun::Diversity => r.power.diversity,
            crate::commands::ribbon::CalcRun::AboveWarn => r.power.current.above_only,
            crate::commands::ribbon::CalcRun::GoPage
            | crate::commands::ribbon::CalcRun::GoPanel
            | crate::commands::ribbon::CalcRun::SourceOnPanel => false,
        }),
        Run::Shell(ShellRun::Plc(crate::commands::ribbon::PlcRun::NotUsed)) => {
            t.dialogs.reports.as_ref().and_then(|r| r.io.picked_channel()).is_some_and(|r| r.not_used)
        }
        _ => false,
    }
}

/// One tool button at `r`; returns what it runs when clicked.
fn tool_button(t: &mut App, ui: &mut egui::Ui, r: Rect, b: &Button, one_row: bool) -> Option<Run> {
    let can = enabled(t, b);
    let on = lit(t, b);
    let key = key_text(b);
    let w = widget(b, key.as_deref(), one_row).enabled(can.is_ok()).on(on);
    let mut name = w.name();
    let label = t.simulation_label(b.run);
    let w = label.as_deref().map_or(w, |label| ecad_widgets::ribbon::RibbonButton::new(b.icon, label).one_row(one_row).on(on));
    let resp = w.show_at(ui, r, egui::Id::unique(("ecad.ribbon.button", b.label, b.run_key())));
    if let Run::Shell(ShellRun::Library(LibraryRun::Builder(run))) = b.run
        && let Some(id) = run.id()
    {
        ecad_widgets::prim::author_id(&resp, id);
    }
    if let Some(does) = does(t, b.run) {
        name = format!("{name}\n{does}");
    }
    let resp = match &can {
        // Its menu opens under the pointer and says what it is: a tip would stand over the menu.
        Ok(()) if matches!(b.run, Run::Shell(ShellRun::Mode(m)) if crate::shell::toggles::has_popout(m)) => resp,
        Ok(()) => {
            // What a delete takes with it is worked out only while it is asked about.
            let more = if resp.hovered() || resp.has_focus() { t.row_goes_with(b.run) } else { None };
            match more {
                Some(more) => resp.on_hover_text(format!("{name}\n{more}")),
                None if b.run.more().is_some() => resp.on_hover_text(format!("{name}\n{}", tr!("shell.ribbon.right_click_for_more"))),
                None => resp.on_hover_text(&name),
            }
        }
        Err(why) => resp.on_hover_text(format!(
            "{name}
{why}"
        )),
    };
    if let Run::Menu(m) = b.run {
        let g = m.group(t.shell.state.last_export);
        if resp.clicked() && can.is_ok() {
            t.ribbon.open = if t.ribbon.open == Some(g.caption) { None } else { Some(g.caption) };
        }
        let mut asks = Vec::new();
        if t.ribbon.open == Some(g.caption) {
            group_list(t, ui, r, &g, Shown::Folded, &mut asks);
        }
        return asks.into_iter().find_map(|a| if let Ask::Run(r) = a { Some(r) } else { None });
    }
    if let Some(g) = b.run.more().map(|m| m.group(t.shell.state.last_export)) {
        if resp.secondary_clicked() {
            t.ribbon.open = if t.ribbon.open == Some(g.caption) { None } else { Some(g.caption) };
        }
        if t.ribbon.open == Some(g.caption) {
            let mut asks = Vec::new();
            group_list(t, ui, r, &g, Shown::Folded, &mut asks);
            if let Some(run) = asks.into_iter().find_map(|a| if let Ask::Run(r) = a { Some(r) } else { None }) {
                return Some(run);
            }
        }
    }
    (resp.clicked() && can.is_ok()).then_some(b.run)
}

/// Hovering Snap, Grid or Ortho opens its popout, as on the old strip: Ortho's 90°, 45° steps or
/// free, and the others' settings. It stays while the pointer is over it.
fn mode_popout(t: &mut App, ui: &mut egui::Ui, r: Rect, mode: &'static str) {
    let hovered = ui.rect_contains_pointer(r);
    if hovered {
        t.ribbon.popout = Some(mode);
    }
    if t.ribbon.popout != Some(mode) {
        return;
    }
    let Some(settings) = t.canvas_shown().filter(|_| t.drawing_takes(mode).is_ok()).map(|c| c.session.drafting_settings()) else { return };
    let unit = t.length_unit();
    let (changes, over) = crate::shell::toggles::popout(ui, mode, &settings, t.toggle_view(), unit, r);
    t.apply_toggles(changes);
    if !over && !hovered {
        t.ribbon.popout = None;
    }
}

/// A group's caption under its buttons: it opens the group's list.
fn caption_button(t: &mut App, ui: &mut egui::Ui, r: Rect, g: &Group, shown: Shown, asks: &mut Vec<Ask>) {
    let s = ecad_widgets::SHELL;
    let caption = crate::text::label(g.caption);
    let has_list = has_panel(g, shown);
    let text = if has_list { format!("{caption} ⌄") } else { caption.to_string() };
    let resp =
        ui.interact(r, egui::Id::unique(("ecad.ribbon.caption", g.caption)), if has_list { egui::Sense::click() } else { egui::Sense::hover() });
    let name = group_name(g);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, has_list, &name));
    let ink = if resp.hovered() && has_list { s.text } else { s.text_3 };
    ui.painter().text(
        r.center() - vec2(0.0, space::XXS),
        egui::Align2::CENTER_CENTER,
        text,
        bar::font(ui, ui_type::CAPTION),
        ecad_widgets::color(ink),
    );
    if resp.clicked() {
        t.ribbon.open = if t.ribbon.open == Some(g.caption) { None } else { Some(g.caption) };
    }
    if has_list && t.ribbon.open == Some(g.caption) {
        group_list(t, ui, r, g, shown, asks);
    }
}

/// In one row: the group's list opens from a narrow button at its right end.
fn list_button(t: &mut App, ui: &mut egui::Ui, r: Rect, g: &Group, shown: Shown, asks: &mut Vec<Ask>) {
    if !has_panel(g, shown) {
        return;
    }
    let s = ecad_widgets::SHELL;
    let caption = crate::text::label(g.caption);
    let resp = ui.interact(r, egui::Id::unique(("ecad.ribbon.caption", g.caption)), egui::Sense::click());
    let name = group_name(g);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let ink = if resp.hovered() { s.text } else { s.text_3 };
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(r.center(), vec2(space::M, space::M)),
        Icon::ChevronDown,
        ecad_widgets::color(ink),
    );
    if resp.on_hover_text(caption).clicked() {
        t.ribbon.open = if t.ribbon.open == Some(g.caption) { None } else { Some(g.caption) };
    }
    if t.ribbon.open == Some(g.caption) {
        group_list(t, ui, r, g, shown, asks);
    }
}

/// A folded group: one button with its first icon and its caption, opening its list.
fn folded_group(t: &mut App, ui: &mut egui::Ui, r: Rect, g: &Group, asks: &mut Vec<Ask>) {
    let s = ecad_widgets::SHELL;
    let caption = crate::text::label(g.caption);
    let r = r.shrink2(vec2(space::XS, space::S));
    let resp = ui.interact(r, egui::Id::unique(("ecad.ribbon.caption", g.caption)), egui::Sense::click());
    let open = t.ribbon.open == Some(g.caption);
    let name = group_name(g);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, &name));
    if resp.hovered() || open {
        ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::BUTTON), ecad_widgets::color(if open { s.active } else { s.hover }));
    }
    let icon = on_ribbon(g, shortest(g)).next().map_or(Icon::ChevronDown, |b| b.icon);
    let icon_rect = Rect::from_center_size(pos2(r.left() + FOLDED_PAD + size::TOOL_ICON / 2.0, r.center().y), vec2(size::TOOL_ICON, size::TOOL_ICON));
    ecad_widgets::icons::paint(ui.painter(), icon_rect, icon, ecad_widgets::color(s.text_2));
    let end = bar::text_at(ui, icon_rect.right() + space::S, r.center().y, caption, ui_type::BODY, ecad_widgets::color(s.text));
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(end + space::S, r.center().y), vec2(space::M, space::M)),
        Icon::ChevronDown,
        ecad_widgets::color(s.text_3),
    );
    if resp.clicked() {
        t.ribbon.open = if open { None } else { Some(g.caption) };
    }
    if t.ribbon.open == Some(g.caption) {
        group_list(t, ui, r, g, Shown::Folded, asks);
    }
}

/// A group caption's accessible name: "Place group".
pub fn group_name(g: &Group) -> String {
    tr!("shell.ribbon.caption_group", caption = crate::text::label(g.caption).to_string())
}

/// Whether `g` has more than the row shows of it.
fn has_panel(g: &Group, shown: Shown) -> bool {
    g.buttons.iter().any(|b| !is_on_ribbon(b, shown) || (g.adds_more && b.run.more().is_some())) || !other_tools(g).is_empty()
}

/// The tools of the tool groups `g` lists that are not among its buttons.
fn other_tools(g: &Group) -> Vec<&'static actions::Action> {
    let tools = g.tools.iter().flat_map(|tg| tg.tools()).chain(g.tools.iter().filter_map(|tg| tg.link()));
    tools.filter(|a| !g.buttons.iter().any(|b| b.run == Run::Action(a.id))).collect()
}

/// The height of a row of a group's panel, and what stands either side of its icon and its key.
const PANEL_ROW: f32 = 28.0;

/// One row of a group's panel: its icon, its label and its key, greyed when it can't run. Its tip says what it `does`, where
/// that is given, and why it is greyed. True when clicked.
fn panel_row(ui: &mut egui::Ui, icon: Icon, label: &str, key: Option<&str>, does: Option<&str>, can: &Result<(), Greyed>, on: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let sense = if can.is_ok() { egui::Sense::click() } else { egui::Sense::hover() };
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), PANEL_ROW), sense);
    let name = key.map_or_else(|| label.to_string(), |k| format!("{label} ({k})"));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, can.is_ok(), on, &name));
    if on || (can.is_ok() && (resp.hovered() || resp.has_focus())) {
        let fill = if on { s.accent_soft } else { s.hover };
        ui.painter().rect_filled(r, ecad_widgets::style::corner(radius::BUTTON), ecad_widgets::color(fill));
    }
    let (ink, text) = if can.is_ok() { (s.text_2, s.text) } else { (s.text_3, s.text_3) };
    let icon_rect = Rect::from_center_size(pos2(r.left() + space::S + size::TOOL_ICON / 2.0, r.center().y), vec2(size::TOOL_ICON, size::TOOL_ICON));
    ecad_widgets::icons::paint(ui.painter(), icon_rect, icon, ecad_widgets::color(ink));
    bar::text_at(ui, icon_rect.right() + space::M, r.center().y, label, ui_type::BODY, ecad_widgets::color(text));
    if let Some(k) = key {
        let at = pos2(r.right() - space::S, r.center().y);
        ui.painter().text(at, egui::Align2::RIGHT_CENTER, k, bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_3));
    }
    let why = can.as_ref().err().map(|why| why.0.as_str());
    let tip: Vec<&str> = does.into_iter().chain(why).collect();
    let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip.join("\n")) };
    can.is_ok() && resp.clicked()
}

/// The panel a caption opens under `at`: the group's buttons that `shown` leaves off the row, each button's own list, then
/// its tool groups' tools.
fn group_list(t: &mut App, ui: &mut egui::Ui, at: Rect, g: &Group, shown: Shown, asks: &mut Vec<Ask>) {
    let s = ecad_widgets::SHELL;
    let last = t.shell.state.last_export;
    let listed = |b: &Button| {
        let tool = |a: &actions::Action| b.run == Run::Action(a.id);
        g.buttons.iter().any(|x| x.run == b.run) || g.tools.iter().any(|tg| tg.tools().into_iter().chain(tg.link()).any(tool))
    };
    let more =
        |b: &Button| b.run.more().filter(|_| g.adds_more).map(|m| m.group(last).buttons).unwrap_or_default().iter().copied().filter(|x| !listed(x));
    let buttons = g.buttons.iter().flat_map(|b| (!is_on_ribbon(b, shown)).then_some(*b).into_iter().chain(more(b)));
    let rows: Vec<(Button, Result<(), Greyed>, bool)> = buttons.map(|b| (b, enabled(t, &b), lit(t, &b))).collect();
    let tools: Vec<(&'static actions::Action, Result<(), Greyed>)> = other_tools(g).into_iter().map(|a| (a, action_enabled(t, a))).collect();
    let mut close = false;
    let area = egui::Area::new(egui::Id::unique(("ecad.ribbon.list", g.caption)))
        .order(egui::Order::Foreground)
        .fixed_pos(pos2(at.left(), at.bottom() + space::XS));
    let resp = area.show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style()).fill(ecad_widgets::color(s.panel)).show(ui, |ui| {
            let row = |ui: &egui::Ui, label: &str, key: Option<&str>| {
                let key = key.map_or(0.0, |k| bar::text_width(ui, k, ui_type::SMALL) + space::XL);
                bar::text_width(ui, label, ui_type::BODY) + key + size::TOOL_ICON + 2.0 * space::S + space::M
            };
            let of_action = |a: &actions::Action| a.key.and_then(|k| crate::shell::keymap::first_words(k.bind_id()));
            let rows: Vec<(Ask, Icon, &str, Option<String>, &Result<(), Greyed>, bool)> = rows
                .iter()
                .map(|(b, can, on)| (Ask::Run(b.run), b.icon, crate::text::label(b.label), key_text(b), can, *on))
                .chain(tools.iter().map(|(a, can)| (Ask::Tool(a), a.icon, crate::text::label(a.label), of_action(a), can, false)))
                .collect();
            let own = rows.iter().filter(|r| matches!(r.0, Ask::Run(_))).count();
            let wide = rows.iter().map(|r| row(ui, r.2, r.3.as_deref())).fold(size::DIALOG_S / 2.0, f32::max);
            ui.set_width(wide);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.label(egui::RichText::new(crate::text::label(g.caption)).font(bar::font(ui, ui_type::CAPTION)).color(ecad_widgets::color(s.text_3)));
            ui.add_space(space::XS);
            for (i, (ask, icon, label, key, can, on)) in rows.into_iter().enumerate() {
                if i == own && i > 0 {
                    ui.add_space(space::XS);
                    ui.separator();
                    ui.add_space(space::XS);
                }
                let does = if let Ask::Run(run) = ask { does(t, run) } else { None };
                if panel_row(ui, icon, label, key.as_deref(), does, can, on) {
                    asks.push(ask);
                    close = true;
                }
            }
        });
    });
    let out = ui.ctx().input(|i| i.pointer.any_click())
        && !resp.response.contains_pointer()
        && !at.contains(ui.ctx().pointer_interact_pos().unwrap_or_default());
    if close || out || crate::shell::keys::escape_pressed(ui.ctx()) {
        t.ribbon.open = None;
    }
}

impl Button {
    /// A key that tells buttons with the same label apart (Draw ▸ Check's two Checks buttons).
    fn run_key(&self) -> String {
        format!("{:?}", self.run)
    }
}

impl App {
    /// The type of page whose tools the ribbon shows: the page shown's. Draw keeps a schematic page's on its empty screen,
    /// and on a panel layout page, whose own tools are in Panels.
    fn ribbon_page_type(&mut self) -> PageType {
        if self.shell.state.workspace != Workspace::Draw {
            return self.page_type();
        }
        match self.page_type() {
            _ if self.shell.no_page => PageType::Schematic,
            PageType::Panel => PageType::Schematic,
            other => other,
        }
    }

    /// Whether the page shown takes a tool that is for `drawn` pages, for `panel` layout pages or for both, and why not:
    /// Draw and Panels each show a page of the other's kind when it is opened there.
    fn page_takes(&mut self, drawn: bool, panel: bool) -> Result<(), Greyed> {
        if (drawn && panel) || !self.page_in_main() {
            return Ok(());
        }
        let on_panel = self.on_panel_page();
        if if on_panel { panel } else { drawn } {
            return Ok(());
        }
        let w = if on_panel { Workspace::Panels } else { Workspace::Draw };
        let workspace = match crate::shell::keymap::first_words(&format!("workspace.{}", w.index() + 1)) {
            Some(key) => format!("{} ({key})", w.label()),
            None => w.label().to_string(),
        };
        Err(Greyed::from(if on_panel {
            tr!("shell.ribbon.on_a_panel_page", workspace = workspace)
        } else {
            tr!("shell.ribbon.not_a_panel_page", workspace = workspace)
        }))
    }

    /// Whether a tool that `writes` can work on the page shown in Panels, where a report page may be open too.
    fn panels_page_takes(&mut self, writes: bool) -> Result<(), Greyed> {
        let report = writes && self.shell.state.workspace == Workspace::Panels && self.page_in_main() && self.page_type() == PageType::Report;
        if report { Err(Greyed::from(tr!("shell.ribbon.on_a_report_page"))) } else { Ok(()) }
    }

    /// The type of the page shown.
    pub fn page_type(&mut self) -> PageType {
        let (Some(p), Some(page)) = (self.project.clone(), self.panel.active) else { return PageType::Schematic };
        p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            match doc.pages().get(&page).map(|x| &x.kind) {
                Some(ecad_model::PageKind::PanelLayout { .. }) => PageType::Panel,
                Some(ecad_model::PageKind::Generated(_) | ecad_model::PageKind::TerminalStrip { .. } | ecad_model::PageKind::Report { .. }) => {
                    PageType::Report
                }
                _ if ecad_electrical::single_line::is_page(doc, page) => PageType::SingleLine,
                _ => match ecad_electrical::styles::page::type_of(doc, page) {
                    ecad_model::StyleRef::Builtin(w) if w == ecad_electrical::styles::page::REPORT => PageType::Report,
                    _ => PageType::Schematic,
                },
            }
        })
        .unwrap_or_default()
    }

    /// Whether shell button `s` can run now, and why not.
    fn shell_run_enabled(&mut self, s: ShellRun) -> Result<(), Greyed> {
        use ecad_engine::pointer::shown::What;
        let open = self.project_open();
        let need = |ok: bool| if ok { Ok(()) } else { Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string())) };
        match s {
            ShellRun::Mode(m) => self.drawing_takes(m),
            ShellRun::Fit | ShellRun::ZoomSelection if open && self.drawing_takes(ZOOMS).is_err() => self.drawing_takes(ZOOMS),
            ShellRun::SidePanels | ShellRun::Panel(_) | ShellRun::Properties | ShellRun::Checks => Ok(()),
            ShellRun::PageChecks => need(open && self.panel.active.is_some()),
            ShellRun::Views => need(open).and_then(|()| self.can_choose_views()),
            ShellRun::StepCheck(_) => need(open).and_then(|()| {
                if self.panel.checks.can_step() { Ok(()) } else { Err(Greyed::from(tr!("shell.ribbon.no_check_to_go_to").to_string())) }
            }),
            ShellRun::ZoomSelection => need(open).and_then(|()| {
                if self.canvas_shown().is_none_or(|c| c.session.selection().is_empty()) {
                    Err(Greyed::from(tr!("shell.ribbon.select_something_first").to_string()))
                } else {
                    Ok(())
                }
            }),
            ShellRun::ReportPage(r) => need(open).and_then(|()| self.report_page_enabled(r)),
            ShellRun::Fit
            | ShellRun::Filters
            | ShellRun::Show(What::OpenEnds | What::Symbols | What::Nothing)
            | ShellRun::SheetSettings
            | ShellRun::ProjectInfo
            | ShellRun::TitleBlocks
            | ShellRun::Calculations(_)
            | ShellRun::TableExport(_) => need(open),
            ShellRun::Show(What::Potential) => need(open).and_then(|()| self.can_show_potential()),
            ShellRun::ImportList(_) | ShellRun::Labels => need(open),
            ShellRun::TableAddPage => need(open),
            ShellRun::TableUpdatePage => {
                need(open)?;
                if self.project_writable() { Ok(()) } else { Err(Greyed::from(crate::text::label(actions::READ_ONLY))) }
            }
            ShellRun::TableColumns | ShellRun::TableGroup => need(open),
            ShellRun::Calc(crate::commands::ribbon::CalcRun::GoPage) => need(open).and_then(|()| {
                if self.dialogs.reports.as_ref().is_some_and(|r| r.power.selected().is_some()) {
                    Ok(())
                } else {
                    Err(Greyed::from(tr!("shell.ribbon.pick_a_source_first").to_string()))
                }
            }),
            ShellRun::Calc(crate::commands::ribbon::CalcRun::SourceOnPanel) => need(open).and_then(|()| {
                let source = self.dialogs.reports.as_ref().and_then(|r| r.power.selected()).map(|l| l.key.device);
                let source = source.ok_or_else(|| Greyed::from(tr!("shell.ribbon.pick_a_source_first")))?;
                if self.is_on_panel(source) { Ok(()) } else { Err(Greyed::from(tr!("workspace.rows.not_on_a_panel"))) }
            }),
            ShellRun::Calc(crate::commands::ribbon::CalcRun::GoPanel) => need(open).and_then(|()| {
                match self.dialogs.reports.as_ref().map(|r| (r.power.selected_card().is_some(), r.power.picked_page().is_some())) {
                    Some((true, true)) => Ok(()),
                    Some((true, false)) => Err(Greyed::from(tr!("shell.ribbon.no_panel_page").to_string())),
                    _ => Err(Greyed::from(tr!("shell.ribbon.pick_an_enclosure_first").to_string())),
                }
            }),
            ShellRun::Calc(_) => need(open),
            ShellRun::Panels(r) => self.panels_run_enabled(r),
            ShellRun::Manage(r) => self.manage_enabled(r),
            ShellRun::AboutLink => need(open),
            ShellRun::DeleteEnclosure => need(open).and_then(|()| self.can_delete_enclosure()),
            ShellRun::PanelLabel(r) => self.panel_label_enabled(r),
            ShellRun::Library(r) => self.library_run_enabled(r),
            ShellRun::Revision(r) => self.revision_run_enabled(r),
            ShellRun::Parts(r) => self.parts_run_enabled(r),
            ShellRun::Terminals(r) => self.terminals_run_enabled(r),
            ShellRun::Structure(r) => self.structure_run_enabled(r),
            ShellRun::Simulation(r) => need(open).and_then(|()| self.simulation_run_enabled(r)),
            ShellRun::WireType(r) => self.wire_type_enabled(r),
            ShellRun::Potential(add) => need(open).and_then(|()| {
                let table = &self.settings.potentials.table;
                let picked = table.selection.cursor().is_some() || !table.selection.keys().is_empty();
                if !self.writable() {
                    Err(Greyed::from(crate::text::label(actions::READ_ONLY).to_string()))
                } else if !add && !picked {
                    Err(Greyed::from(tr!("settings.potentials.select_a_potential_to_remove").to_string()))
                } else {
                    Ok(())
                }
            }),
            ShellRun::Cable(c) => need(open).and_then(|()| {
                use crate::commands::ribbon::CableRun;
                let cables = self.dialogs.reports.as_ref().map(|r| &r.cables);
                let picked = cables.and_then(|v| v.selected().map(|k| v.source.drawn(k)));
                let read_only = || Err(Greyed::from(crate::text::label(actions::READ_ONLY).to_string()));
                // A core picked of a cable with a type: it is marked spare, never removed (the type keeps its cores).
                let typed_core = cables.is_some_and(|v| v.selected_typed && v.picked_core().is_some());
                let not_together = if let CableRun::Together(how) = c { cables.and_then(|v| v.greyed_together(how)) } else { None };
                match (c, picked) {
                    (_, None) => Err(Greyed::from(tr!("shell.ribbon.pick_a_cable_first").to_string())),
                    (CableRun::Assign, Some(true)) => Err(Greyed::from(tr!("shell.ribbon.cable_is_drawn").to_string())),
                    (CableRun::Assign | CableRun::AddCore | CableRun::Swap | CableRun::Spare | CableRun::Together(_), _) if !self.writable() => {
                        read_only()
                    }
                    (CableRun::Spare, _) if !typed_core => Err(Greyed::from(tr!("shell.ribbon.pick_a_core_of_a_typed_cable").to_string())),
                    (CableRun::Together(_), _) => not_together.map_or(Ok(()), |why| Err(Greyed::from(why))),
                    _ => Ok(()),
                }
            }),
            ShellRun::Row(r) => self.row_run_enabled(r, None),
            ShellRun::Publish(crate::commands::ribbon::PublishRun::NewSet | crate::commands::ribbon::PublishRun::DuplicateSet) => {
                need(open).and_then(|()| self.publish_can_edit_set(false))
            }
            ShellRun::Publish(crate::commands::ribbon::PublishRun::RenameSet | crate::commands::ribbon::PublishRun::DeleteSet) => {
                need(open).and_then(|()| self.publish_can_edit_set(true))
            }
            ShellRun::Publish(crate::commands::ribbon::PublishRun::TickAll) => need(open).and_then(|()| {
                if self.publish.excluded.is_empty() { Err(Greyed::from(tr!("shell.ribbon.every_page_is_ticked").to_string())) } else { Ok(()) }
            }),
            ShellRun::Publish(crate::commands::ribbon::PublishRun::ChangedOnly) => need(open)
                .and_then(|()| if self.issued_revisions().is_empty() { Err(Greyed::from(tr!("shell.compare.nothing_issued"))) } else { Ok(()) }),
            ShellRun::Publish(crate::commands::ribbon::PublishRun::Release | crate::commands::ribbon::PublishRun::Print) => need(open),
            ShellRun::Publish(crate::commands::ribbon::PublishRun::ExportLabels) => need(open).and_then(|()| self.labels_can_export()),
            ShellRun::Publish(crate::commands::ribbon::PublishRun::ExportPdf) => need(open).and_then(|()| self.publish_can_export(false)),
            ShellRun::Publish(crate::commands::ribbon::PublishRun::ExportDxf) => need(open).and_then(|()| self.publish_can_export(true)),
            ShellRun::Plc(p) => need(open).and_then(|()| match p {
                crate::commands::ribbon::PlcRun::ExportVariables => Ok(()),
                crate::commands::ribbon::PlcRun::Node(what) => self.plc_ribbon_can(true, what).map_err(Greyed::from),
                crate::commands::ribbon::PlcRun::Slot(what) => self.plc_ribbon_can(false, what).map_err(Greyed::from),
                crate::commands::ribbon::PlcRun::NetworkCable | crate::commands::ribbon::PlcRun::NetworkAddress => {
                    match self.dialogs.reports.as_ref().and_then(|r| r.io.net_picked()).map(|r| r.on) {
                        None => Err(Greyed::from(tr!("plc.addresses.pick_a_node_first"))),
                        Some(Some((_, Some(_)))) => Ok(()),
                        Some(_) => Err(Greyed::from(tr!("plc.list.add_its_network_first"))),
                    }
                }
                _ if !self.writable() => Err(Greyed::from(crate::text::label(actions::READ_ONLY))),
                crate::commands::ribbon::PlcRun::NotUsed if self.dialogs.reports.as_ref().is_none_or(|r| r.io.picked_channel().is_none()) => {
                    Err(Greyed::from(tr!("plc.list.pick_a_channel_first")))
                }
                crate::commands::ribbon::PlcRun::AddNetwork => match self.dialogs.reports.as_ref().and_then(|r| r.io.net_picked()).map(|r| r.on) {
                    None => Err(Greyed::from(tr!("plc.addresses.pick_a_node_first"))),
                    Some(Some(_)) => Ok(()),
                    Some(None) => Err(Greyed::from(tr!("plc.list.no_cpu_or_coupler"))),
                },
                crate::commands::ribbon::PlcRun::Addresses if self.dialogs.reports.as_ref().is_none_or(|r| r.io.node().is_none()) => {
                    Err(Greyed::from(tr!("plc.addresses.pick_a_node_first").to_string()))
                }
                crate::commands::ribbon::PlcRun::MakeVariables if self.dialogs.reports.as_ref().is_none_or(|r| r.io.selected_slot().is_none()) => {
                    Err(Greyed::from(tr!("shell.ribbon.pick_a_slot_first").to_string()))
                }
                _ => Ok(()),
            }),
            ShellRun::NewPage
            | ShellRun::NewFolder
            | ShellRun::RenumberPages
            | ShellRun::Renumber
            | ShellRun::RenumberWires
            | ShellRun::NumberWires => {
                need(open).and_then(|()| if self.writable() { Ok(()) } else { Err(Greyed::from(crate::text::label(actions::READ_ONLY))) })
            }
            ShellRun::RenamePage | ShellRun::DuplicatePage | ShellRun::DeletePage | ShellRun::MovePage(_) => {
                need(open && self.panel.active.is_some())
                    .and_then(|()| if self.writable() { Ok(()) } else { Err(Greyed::from(crate::text::label(actions::READ_ONLY))) })
            }
        }
    }

    /// Start action `a` from the ribbon: a tool becomes its group's last-used one, as a flyout choice did.
    fn start_from_ribbon(&mut self, a: &'static actions::Action) {
        if a.is_tool()
            && let Some((g, _)) = a.group
            && let Some(gi) = crate::shell::tool_strip::GROUPS.iter().position(|x| x.group == g)
            && let Some(i) = g.tools().iter().position(|x| x.id == a.id)
            && let Some(slot) = self.shell.tools.last.get_mut(gi)
        {
            *slot = i;
        }
        self.start_tool(a);
    }

    /// Run a ribbon button.
    pub fn ribbon_run(&mut self, run: Run) {
        use crate::pages::project_panel::Action as P;
        if let Run::Shell(ShellRun::TableExport(to)) = run {
            self.shell.state.last_export = to;
        }
        match run {
            Run::Menu(m) => self.ribbon.open = Some(m.group(self.shell.state.last_export).caption),
            Run::Action(id) => {
                if let Some(a) = actions::find(id) {
                    self.start_from_ribbon(a);
                }
            }
            Run::Group(g) => {
                if let Some(gi) = crate::shell::tool_strip::GROUPS.iter().position(|x| x.group == g) {
                    let tools = g.tools();
                    let last = self.shell.tools.last.get(gi).copied().unwrap_or(0).min(tools.len().saturating_sub(1));
                    if let Some(a) = tools.get(last).copied() {
                        self.start_tool(a);
                    }
                }
            }
            Run::Shell(s) => match s {
                ShellRun::SidePanels => self.ribbon.panels = true,
                ShellRun::Panel(tab) => self.toggle_panel(tab),
                ShellRun::Mode(m) => self.click_toggle(m),
                ShellRun::Properties => self.toggle_inspector(),
                ShellRun::Views => self.show_views(),
                ShellRun::Checks => self.show_checks(),
                ShellRun::PageChecks => self.show_page_checks(),
                ShellRun::StepCheck(forward) => self.step_check(forward),
                ShellRun::Show(what) => self.show_on_page(what),
                ShellRun::Fit => {
                    self.fit_sheet();
                }
                ShellRun::ZoomSelection => {
                    self.zoom_to_selection();
                }
                ShellRun::Filters => self.shell.open_filter = true,
                ShellRun::ReportPage(r) => self.report_page_run(r),
                ShellRun::NewPage => self.panel_action(P::NewPage(self.panel.target_folder())),
                ShellRun::NewFolder => self.panel_action(P::NewFolder(None)),
                ShellRun::RenamePage => {
                    if let Some(p) = self.panel.active {
                        self.panel_action(P::RenameInBox(p));
                    }
                }
                ShellRun::DuplicatePage => {
                    if let Some(p) = self.panel.active {
                        self.panel_action(P::DuplicatePage(p));
                    }
                }
                ShellRun::DeletePage => {
                    if let Some(p) = self.panel.active {
                        self.panel_action(P::DeletePages(vec![p]));
                    }
                }
                ShellRun::MovePage(down) => {
                    let (at, n) = {
                        let rows = self.panel.rows();
                        (self.panel.active.and_then(|a| rows.iter().position(|r| r.id == a)), rows.len())
                    };
                    if let (Some(p), Some(i)) = (self.panel.active, at) {
                        let to = if down { i + 2 } else { i.max(1) };
                        self.panel_action(P::Move(p, to.min(n)));
                    }
                }
                ShellRun::RenumberPages => self.panel_action(P::RenumberPages(None)),
                ShellRun::Renumber => self.panel_action(P::Renumber),
                ShellRun::NumberWires => {
                    if let Err(e) = self.number_wires(actions::WireRun::Unnumbered) {
                        self.ribbon.said = Some(e.to_string());
                    }
                }
                ShellRun::RenumberWires => {
                    let picked = self.dialogs.reports.as_ref().map(|r| r.wires.picked()).unwrap_or_default();
                    self.open_renumber_wires(&picked);
                }
                ShellRun::TableExport(to) => self.shell.state.table_export = Some(to),
                ShellRun::ImportList(kind) => self.open_import_list(kind),
                ShellRun::Labels => self.open_labels(),
                ShellRun::TableAddPage if crate::reports::to_page::Whose::of(self.shell.lists).is_some() => self.open_to_page(false),
                ShellRun::TableUpdatePage => self.open_to_page(true),
                ShellRun::TableAddPage => self.open_add_page(self.shell.lists),
                ShellRun::TableColumns => self.open_columns(),
                ShellRun::TableGroup => self.group_next(),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::NewSet) => self.publish_new_set(false),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::DuplicateSet) => self.publish_new_set(true),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::RenameSet) => self.publish.sets.start_rename(),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::DeleteSet) => self.publish_delete_set(),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::TickAll) => self.publish.select_all(),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::ChangedOnly) => self.publish_tick_changed(),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::Release) => self.open_release(None),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::ExportLabels) => self.export_labels(),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::ExportPdf) => self.publish_export(false),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::ExportDxf) => self.publish_export(true),
                ShellRun::Publish(crate::commands::ribbon::PublishRun::Print) => self.open_print(crate::publish::to_printer::What::Ticked),
                ShellRun::Row(r) => self.row_run(r, None),
                ShellRun::Cable(c) => {
                    use crate::commands::ribbon::CableRun;
                    let picked = self.dialogs.reports.as_ref().and_then(|r| {
                        let v = &r.cables;
                        v.selected().and_then(|k| v.ids.get(k).copied())
                    });
                    match (c, picked) {
                        (CableRun::Assign, Some(cable)) => self.assign_in_drawing(cable),
                        (CableRun::AddCore, Some(cable)) => {
                            let ask = self.dialogs.reports.as_ref().map(|r| r.cables.edit.add_core());
                            if let Some(ask) = ask {
                                self.cable_ask(cable, ask);
                            }
                        }
                        (CableRun::Spare, Some(cable)) => self.cable_mark_spare(cable),
                        (CableRun::Swap, Some(cable)) => self.cable_swap_ends(cable),
                        (CableRun::Together(how), Some(cable)) => self.cable_cores_together(cable, how),
                        _ => {}
                    }
                }
                ShellRun::Panels(r) => self.panels_run(r),
                ShellRun::Manage(r) => self.manage_run(r),
                ShellRun::AboutLink => self.shell.panels.three_d.about ^= true,
                ShellRun::DeleteEnclosure => {
                    if let Some(e) = self.enclosure_meant() {
                        self.ask_delete_enclosure(e);
                    }
                }
                ShellRun::PanelLabel(r) => self.panel_label(r),
                ShellRun::Library(r) => self.library_run(r),
                ShellRun::Revision(r) => self.revision_run(r),
                ShellRun::Parts(r) => self.parts_run(r),
                ShellRun::Terminals(r) => self.terminals_run(r),
                ShellRun::Structure(r) => self.structure_run(r),
                ShellRun::Simulation(r) => self.simulation_run(r),
                ShellRun::WireType(r) => self.settings.wire_types.ask = Some(r),
                ShellRun::Potential(add) => {
                    let p = &mut self.settings.potentials;
                    (p.ask_add, p.ask_remove) = (add, !add);
                }
                ShellRun::Calc(c) => {
                    use crate::commands::ribbon::CalcRun;
                    let device = self.dialogs.reports.as_ref().and_then(|r| r.power.selected()).map(|l| l.key.device);
                    if let Some(r) = self.dialogs.reports.as_mut() {
                        match c {
                            CalcRun::Inrush => r.power.inrush = !r.power.inrush,
                            CalcRun::Diversity => r.power.diversity = !r.power.diversity,
                            CalcRun::AboveWarn => r.power.current.above_only = !r.power.current.above_only,
                            CalcRun::GoPage | CalcRun::GoPanel | CalcRun::SourceOnPanel => {}
                        }
                        r.power.invalidate();
                    }
                    if c == CalcRun::GoPanel
                        && let Some(page) = self.dialogs.reports.as_ref().and_then(|r| r.power.picked_page())
                    {
                        let _ = self.show_page(page);
                    }
                    if c == CalcRun::SourceOnPanel
                        && let Some(d) = device
                    {
                        self.show_on_panel(d);
                    }
                    if c == CalcRun::GoPage {
                        let reps: Vec<_> = device
                            .and_then(|d| self.panel.devices.source.row(d))
                            .map(|d| d.entry.symbols.iter().map(|s| s.rep).collect())
                            .unwrap_or_default();
                        if !reps.is_empty() {
                            let _ = self.goto_symbols(&reps);
                        }
                    }
                }
                ShellRun::Plc(p) => {
                    use crate::commands::ribbon::PlcRun;
                    use crate::workspace::ListAction;
                    let a = match p {
                        PlcRun::AddNode => ListAction::AddNode,
                        PlcRun::Addresses => {
                            self.panel.devices.store.addresses.focus = true;
                            ListAction::NodeAddresses
                        }
                        PlcRun::Node(what) => return self.plc_ribbon_do(true, what),
                        PlcRun::Slot(what) => return self.plc_ribbon_do(false, what),
                        PlcRun::AddSlot => ListAction::AddSlot,
                        PlcRun::ImportVariables => ListAction::ImportVariables,
                        PlcRun::ExportVariables => ListAction::ExportVariables,
                        PlcRun::MakeVariables => ListAction::MakeVariables,
                        PlcRun::NotUsed => {
                            let a = self.dialogs.reports.as_mut().and_then(|r| r.io.toggle_not_used());
                            self.list_actions(a.into_iter().collect());
                            return;
                        }
                        PlcRun::AddNetwork | PlcRun::NetworkCable | PlcRun::NetworkAddress => return self.network_run(p),
                    };
                    self.plc_ribbon(a);
                }
                ShellRun::SheetSettings => self.open_settings(crate::settings::Section::Sheets),
                ShellRun::ProjectInfo => self.open_settings(crate::settings::Section::Project),
                ShellRun::TitleBlocks => {
                    self.set_workspace(Workspace::Library);
                    self.shell.state.set_tab(Tab::TitleBlocks);
                }
                ShellRun::Calculations(tab) => {
                    self.set_workspace(Workspace::Calculations);
                    self.shell.state.set_tab(tab);
                }
            },
        }
    }
}

/// The groups of the tab shown: a list that a page shows offers Update page, and each part of Simulation ▸ Manage has its own.
fn groups_now(t: &mut App) -> &'static [Group] {
    let (workspace, tab) = (t.shell.state.workspace, t.shell.state.tab());
    let reports = t.dialogs.reports.as_ref();
    match (workspace, tab) {
        (Workspace::Plc, Tab::Cards) if t.is_plc_connected() => ribbon::PLC_JOINED,
        (Workspace::Simulation, Tab::Live) if t.is_plc_connected() => ribbon::LIVE_JOINED,
        (Workspace::Simulation, Tab::Manage) => match t.simulation.manage.part {
            Part::Tests => ribbon::groups(workspace, tab, PageType::default()),
            Part::Results => ribbon::MANAGE_RESULTS,
            Part::Plc if t.is_plc_connected() => ribbon::MANAGE_PLC_JOINED,
            Part::Plc => ribbon::MANAGE_PLC,
            Part::Settings => ribbon::MANAGE_SETTINGS,
        },
        (Workspace::Wiring, Tab::Wires) if reports.is_some_and(|r| r.wires.pages.any()) => ribbon::WIRES_ON_PAGE,
        (Workspace::Wiring, Tab::Cables) if reports.is_some_and(|r| r.cables.pages.any()) => ribbon::CABLES_ON_PAGE,
        (Workspace::Devices, Tab::Devices) if t.panel.devices.pages.any() => ribbon::DEVICES_ON_PAGE,
        (Workspace::Devices, Tab::PartsList) if reports.is_some_and(|r| r.list.parts.pages_of(false).any()) => ribbon::PARTS_LIST_ON_PAGE,
        (Workspace::Devices, Tab::PurchaseList) if reports.is_some_and(|r| r.list.parts.pages_of(true).any()) => ribbon::PURCHASE_LIST_ON_PAGE,
        (Workspace::Library, Tab::Symbols) if t.library.builder.is_some() => t.library.builder.as_ref().map_or(&[], |b| b.ribbon()),
        (Workspace::Library, Tab::TitleBlocks) if t.library.tb.draft.as_ref().is_some_and(|d| d.builtin) => ribbon::TITLE_BLOCK_BUILT_IN,
        _ if ListsView::of(workspace, tab).is_some_and(|v| reports.and_then(|r| r.plain(v)).is_some_and(|l| l.has_page())) => {
            if tab == Tab::IoList {
                ribbon::IO_LIST_ON_PAGE
            } else {
                ribbon::PLAIN_ON_PAGE
            }
        }
        _ => ribbon::groups(workspace, tab, t.ribbon_page_type()),
    }
}

/// Delete and Duplicate by their keys on the row picked in the list shown, as a click on the tab's button. A key that
/// can do nothing says why in the bottom bar.
pub(crate) fn run_row_keys(t: &mut App, ctx: &egui::Context) {
    let groups = groups_now(t);
    // Terminals has a Delete and a Duplicate for each of its lists: the key is for the list clicked last.
    let part = t.terminals_part();
    // In PLC a key goes to what was picked last: the node, or a slot.
    let node = t.dialogs.reports.as_ref().is_some_and(|r| r.io.focus == crate::plc::list::Focus::Node);
    let on_a_row = |t: &App, b: &Button| match b.run {
        Run::Shell(ShellRun::DeleteEnclosure | ShellRun::Manage(_)) => t.manage_key(b.run).is_some(),
        Run::Shell(ShellRun::Row(_) | ShellRun::Structure(_)) => true,
        // An accessory has no Duplicate: the terminals' one says why.
        Run::Shell(ShellRun::Terminals(TerminalsRun::Row(TerminalsPart::Terminal, RowRun::Duplicate))) => part != TerminalsPart::Strip,
        Run::Shell(ShellRun::Terminals(TerminalsRun::Row(of, _))) => of == part,
        Run::Shell(ShellRun::Plc(crate::commands::ribbon::PlcRun::Node(_))) => node,
        Run::Shell(ShellRun::Plc(crate::commands::ribbon::PlcRun::Slot(_))) => !node,
        _ => false,
    };
    for b in groups.iter().flat_map(|g| g.buttons.iter()) {
        if on_a_row(t, b) && b.key.is_some_and(|id| crate::shell::keymap::take(ctx, id)) {
            match t.manage_key(b.run).unwrap_or(Ok(())).and_then(|()| enabled(t, b)) {
                Ok(()) => t.ribbon_run(b.run),
                Err(why) => t.ribbon.said = Some(format!("{}: {why}", crate::text::label(b.label))),
            }
        }
    }
}

/// Run the ribbon button of the tab shown whose key was pressed this frame: the keys that belong to a button
/// ([`crate::shell::keymap::Entry::ribbon`]), as a click on it would, when it can run now. Called
/// while the page has the keys. The keys of all of Draw's drawing
/// tabs work on each of them.
pub(crate) fn run_keyed(t: &mut App, ctx: &egui::Context) {
    let own = [groups_now(t)];
    let page = t.ribbon_page_type();
    let tabs = ribbon::keyed(t.shell.state.workspace, t.shell.state.tab(), page).unwrap_or(&own);
    for b in tabs.iter().copied().flatten().flat_map(|g| g.buttons.iter()) {
        let Some(id) = b.key.filter(|id| crate::shell::keymap::entry(id).is_some_and(|e| e.ribbon)) else { continue };
        if let Some(c) = crate::shell::keymap::take_chord(ctx, id) {
            if let Some(l) = c.typed_letter() {
                crate::shell::keys::drop_typed(ctx, l);
            }
            if enabled(t, b).is_ok() {
                t.ribbon_run(b.run);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::ShellState;

    /// On a full screen every tab shows its whole row, in each language, and Strips and Layout do on one 1600 wide in English.
    #[test]
    fn every_tab_shows_its_row_on_a_full_screen() {
        use crate::languages::Language;
        let ctx = egui::Context::default();
        crate::shell::runtime::install_headless(&ctx);
        let mut short = Vec::new();
        let mut look = |ui: &mut egui::Ui| {
            let mut tabs: Vec<(String, &'static [Group])> = Vec::new();
            for (w, tab) in Workspace::ALL.iter().flat_map(|w| w.tabs().iter().map(move |t| (*w, *t))) {
                for page in [PageType::Schematic, PageType::Report, PageType::Panel] {
                    tabs.push((format!("{w:?} {tab:?} {page:?}"), ribbon::groups(w, tab, page)));
                }
            }
            for (name, groups) in [
                ("Devices", ribbon::DEVICES_ON_PAGE),
                ("Parts list", ribbon::PARTS_LIST_ON_PAGE),
                ("Wires", ribbon::WIRES_ON_PAGE),
                ("Cables", ribbon::CABLES_ON_PAGE),
                ("Terminal list", ribbon::PLAIN_ON_PAGE),
                ("I/O list", ribbon::IO_LIST_ON_PAGE),
            ] {
                tabs.push((format!("{name} on a page"), groups));
            }
            tabs.push(("A built-in title block".to_string(), ribbon::TITLE_BLOCK_BUILT_IN));
            for (name, groups) in [("Symbol", ribbon::SYMBOL_SIDE), ("How it works", ribbon::WORKS_SIDE), ("Panel", ribbon::PANEL_SIDE)] {
                tabs.push((format!("An open symbol, {name}"), groups));
            }
            tabs.push(("PLC, connected".to_string(), ribbon::PLC_JOINED));
            for (name, groups) in [
                ("Live, joined", ribbon::LIVE_JOINED),
                ("Results", ribbon::MANAGE_RESULTS),
                ("PLC", ribbon::MANAGE_PLC),
                ("PLC, joined", ribbon::MANAGE_PLC_JOINED),
                ("Settings", ribbon::MANAGE_SETTINGS),
            ] {
                tabs.push((format!("Simulation {name}"), groups));
            }
            let sizes = [(Language::English, 1600.0), (Language::English, 1920.0), (Language::French, 1920.0), (Language::German, 1920.0)];
            for (language, w) in sizes {
                let window = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, 1080.0));
                let slots = crate::shell::layout::layout(window, &ShellState::default());
                let room = card_in(slots.ribbon).width() - 2.0 * space::S;
                for (name, groups) in tabs.iter().filter(|(n, _)| w > 1600.0 || n.contains("Strips") || n.contains("Layout")) {
                    let shown = crate::text::scope(language.code(), || fitted(ui, groups, room, slots.one_row));
                    for (g, _) in groups.iter().zip(shown).filter(|(_, s)| *s != Shown::Whole) {
                        short.push(format!("{language:?} {w}: {name}: {}", g.caption));
                    }
                }
            }
        };
        for _ in 0..2 {
            // Drawn nowhere: the fonts' textures go with it.
            ctx.run_ui(egui::RawInput::default(), &mut look).textures_delta.clear();
        }
        short.sort();
        short.dedup();
        assert!(short.is_empty(), "{short:#?}");
    }

    #[test]
    fn the_workspace_tile_holds_its_words_in_every_language() {
        let ctx = egui::Context::default();
        crate::shell::runtime::install_headless(&ctx);
        let mut look = |ui: &mut egui::Ui| {
            for language in [crate::languages::Language::English, crate::languages::Language::French, crate::languages::Language::German] {
                let (words, style) = crate::text::scope(language.code(), || tile_words(ui));
                let wide = bar::text_width(ui, &words, style);
                assert!(wide <= size::WORKSPACE_TILE - 2.0 * space::XS && style.size >= 9.0, "{words}: {wide} at {}", style.size);
            }
        };
        for _ in 0..2 {
            ctx.run_ui(egui::RawInput::default(), &mut look).textures_delta.clear();
        }
    }

    /// Every tab at the widths people use: a group is folded only where the room left cannot hold it.
    #[test]
    fn no_folded_group_fits_in_the_room_left_empty() {
        let ctx = egui::Context::default();
        crate::shell::runtime::install_headless(&ctx);
        let mut wrong = Vec::new();
        let mut folded = 0;
        let mut look = |ui: &mut egui::Ui| {
            for (w, h) in [(1920.0, 1080.0), (1920.0, 1032.0), (1904.0, 1032.0), (1366.0, 768.0)] {
                let window = Rect::from_min_size(egui::Pos2::ZERO, vec2(w, h));
                let slots = crate::shell::layout::layout(window, &ShellState::default());
                let room = card_in(slots.ribbon).width() - 2.0 * space::S;
                for (workspace, tab) in Workspace::ALL.iter().flat_map(|w| w.tabs().iter().map(move |t| (*w, *t))) {
                    for page in [PageType::Schematic, PageType::Report, PageType::Panel] {
                        let groups = ribbon::groups(workspace, tab, page);
                        let shown = fitted(ui, groups, room, slots.one_row);
                        let width = |i: usize, s: Shown| group_width(ui, &groups[i], s, slots.one_row);
                        let used: f32 = shown.iter().enumerate().map(|(i, s)| width(i, *s)).sum();
                        for (i, _) in shown.iter().enumerate().filter(|(_, s)| **s == Shown::Folded) {
                            folded += 1;
                            if used - width(i, Shown::Folded) + width(i, shortest(&groups[i])) <= room {
                                wrong.push(format!("{workspace:?} {tab:?} {page:?} at {w} x {h}: {}", groups[i].caption));
                            }
                        }
                    }
                }
            }
        };
        for _ in 0..2 {
            // Drawn nowhere: the fonts' textures go with it.
            ctx.run_ui(egui::RawInput::default(), &mut look).textures_delta.clear();
        }
        assert!(folded > 0, "some group folds at 1366");
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}
