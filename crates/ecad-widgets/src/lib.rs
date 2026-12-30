//! ecad-widgets: ECAD's interface kit: generic controls and screen tokens, with no ECAD knowledge.
//!
//! - [`tokens`]: the one table of interface tokens: each theme's colours, spacing, type, sizes.
//! - [`style`]: egui's visuals, spacing and text styles from the tokens (the shell in use: [`set_theme`]).
//! - [`control`]: the component set for values (text entry, number with unit, selector, toggle, value box, read
//!   value, link), one per kind of control, every state from tokens.
//! - [`prim`]: the primitives (button, icon button, pill, chip, badge, field, segmented control, key cap, row),
//!   [`prim::read_value`] and [`prim::provisional`].
//! - [`panel`]: a right-hand panel's section headers, value rows, status pill and rules.
//! - [`table`]: the one table every manager uses: sort, filter, group, multi-select, inline edit, go-to, change
//!   tint, CSV; virtualised.
//! - [`pick`]: one value from a long list: searched, in titled groups, ending in one of the person's own.
//! - [`paging`]: how a list longer than its room is shown (the "Long lists" setting): pages with a page bar, or
//!   scrolling.
//! - [`ribbon`]: the ribbon's tool button (icon, label and key cap) and tab.
//! - [`dialog`], [`popover`], [`splitter`], [`wheel`]: a dialog over the dimmed page, a small panel anchored to
//!   the control that opened it, the handle between two panes, and the radial wheel.
//! - [`fonts`]: IBM Plex Sans (interface) and Barlow Semi Condensed (sheet), embedded, registered on top of the
//!   font set the host app gives.
//! - [`icons`]: the shell's icons, painted in code.
//! - [`live`]: a polite live region, so a change of state is said once without moving focus.
//! - [`i18n`]: the widgets' own on-screen text through the translator the app installs in the egui context.
//! - [`keys`]: Escape through the reader the app installs in the egui context.
//! - [`showcase`]: one page drawing every component in every state (for screenshots).
//!
//! ECAD UI code takes colours, sizes and fonts from here, never locally (`cargo xtask layers` checks it).
//!
//! This crate **excludes** anything about projects, documents or commands, and the canvas: it
//! draws widgets from tokens and nothing else.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod colour;
pub mod control;
pub mod dialog;
pub mod fonts;
pub mod i18n;
pub mod icons;
pub mod keys;
pub mod live;
pub mod paging;
pub mod panel;
pub mod pick;
pub mod popover;
pub mod prim;
pub mod ribbon;
pub mod showcase;
pub mod splitter;
pub mod style;
pub mod table;
pub mod tokens;
pub mod wheel;

pub use crate::tokens::Icon;

/// A [`tokens`] colour as egui's.
///
/// # Example
/// ```
/// let c = ecad_widgets::color(ecad_widgets::tokens::DARK.accent_soft);
/// assert_eq!(c.a(), ecad_widgets::tokens::DARK.accent_soft.a);
/// ```
pub fn color(c: ecad_model::palette::Color) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
}

/// An image from premultiplied RGBA bytes, `size` = `[width, height]` (a rasterised page preview).
pub fn rgba_image(size: [usize; 2], rgba: &[u8]) -> egui::ColorImage {
    egui::ColorImage::from_rgba_premultiplied(size, rgba)
}

/// One of the themes ([`tokens::THEMES`]): the window's colours, with the page they surround. What a theme is, light or
/// dark and its page among it, is read from its table ([`Theme::shell`]), never asked by name.
#[derive(Clone, Copy)]
pub struct Theme(&'static crate::tokens::Shell);

impl Theme {
    /// What the default light theme is until the person picks another.
    pub const LIGHT: Theme = Theme(&crate::tokens::LIGHT);
    /// What the default dark theme is until the person picks another, and the theme of a thread that set none.
    pub const DARK: Theme = Theme(&crate::tokens::DARK);

    /// Every theme, in the order they are offered.
    pub fn all() -> impl Iterator<Item = Theme> {
        crate::tokens::THEMES.into_iter().map(Theme)
    }

    /// The theme kept under `word` (`full-dark`; capitals do not matter), if there is one.
    pub fn named(word: &str) -> Option<Theme> {
        Self::all().find(|t| t.word().eq_ignore_ascii_case(word))
    }

    /// Its colours, its name and what it is.
    pub const fn shell(self) -> &'static crate::tokens::Shell {
        self.0
    }

    /// Its word in a command and in what is kept.
    pub const fn word(self) -> &'static str {
        self.0.word
    }
}

impl PartialEq for Theme {
    fn eq(&self, other: &Theme) -> bool {
        self.word() == other.word()
    }
}

impl Eq for Theme {}

impl std::fmt::Debug for Theme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Theme({})", self.word())
    }
}

thread_local! {
    /// The theme of the interface drawn on this thread. Per thread, so tests that draw in parallel
    /// never see each other's theme; the app draws on one thread.
    static THEME: std::cell::Cell<Theme> = const { std::cell::Cell::new(Theme::DARK) };
}

/// Choose the theme [`SHELL`] reads on this thread. Re-apply [`style::apply`] after a change so
/// egui's own widgets follow.
pub fn set_theme(theme: Theme) {
    THEME.with(|t| t.set(theme));
}

/// The theme in use on this thread.
pub fn theme() -> Theme {
    THEME.with(std::cell::Cell::get)
}

/// The shell's colours in use: a handle that reads the current theme's set ([`set_theme`]), so
/// `SHELL.text` is always the colour of the theme on screen.
///
/// # Example
/// ```
/// ecad_widgets::set_theme(ecad_widgets::Theme::LIGHT);
/// assert_eq!(ecad_widgets::SHELL.panel, ecad_widgets::tokens::LIGHT.panel);
/// ecad_widgets::set_theme(ecad_widgets::Theme::DARK);
/// assert_eq!(ecad_widgets::SHELL.panel, ecad_widgets::tokens::DARK.panel);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CurrentShell;

impl std::ops::Deref for CurrentShell {
    type Target = crate::tokens::Shell;

    fn deref(&self) -> &crate::tokens::Shell {
        theme().shell()
    }
}

impl crate::tokens::hue::Hue {
    /// Its value in the theme on screen.
    pub fn shown(self) -> ecad_model::palette::Color {
        if theme().shell().dark { self.dark } else { self.light }
    }
}

/// The shell's colour set in use ([`set_theme`]).
pub const SHELL: CurrentShell = CurrentShell;
