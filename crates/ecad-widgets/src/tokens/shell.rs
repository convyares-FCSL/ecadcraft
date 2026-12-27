//! The window's colours: one set of names, one set of values for each theme ([`THEMES`]).
//! A further theme is one more [`Shell`] in that list. The person picks among them in Settings ▸ Appearance.

use ecad_model::palette::sheet;

use crate::tokens::{BLACK, Color, WHITE};

/// One theme: what it is, and its colours. Field names are the token names (`line-strong` → `line_strong`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
    /// Its word in a command and in what is kept (`full-dark`).
    pub word: &'static str,
    /// Its name on screen, in English ("Full dark").
    pub name: &'static str,
    /// Whether it is a dark theme. Read this, never a comparison of colours: it says which of the two defaults in
    /// Settings the theme can be, and which value of a hue, a wire or a core shows on it.
    pub dark: bool,
    /// The sheet a page is drawn on: its paper, with the inks and markers that go on it. On screen only; a print and a
    /// PDF are always [`sheet::PAPER`].
    pub page: &'static sheet::Sheet,
    /// Window ground.
    pub bg: Color,
    /// Panels, top bar, status bar.
    pub panel: Color,
    /// Fields, buttons, group rows, chips.
    pub raised: Color,
    /// Hovered row or button.
    pub hover: Color,
    /// Pressed button, active mode, active side panel.
    pub active: Color,
    /// 1 px hairlines between regions and rows.
    pub line: Color,
    /// The edge of a field, a tick box, a dialog and a popover; key caps, badges.
    pub line_strong: Color,
    /// Primary text.
    pub text: Color,
    /// Secondary text.
    pub text_2: Color,
    /// Field labels, placeholders.
    pub text_3: Color,
    /// Primary button, active tool.
    pub accent: Color,
    /// Selected outline, focus ring, links.
    pub accent_text: Color,
    /// The ground of a selected row: the accent, faint.
    pub accent_soft: Color,
    /// Saved, check passed.
    pub ok: Color,
    /// Warning.
    pub warning: Color,
    /// Error, delete.
    pub error: Color,
    /// Provisional and pending values.
    pub provisional: Color,
    /// Agent presence and agent-made changes.
    pub agent: Color,
    /// Cable names in lists.
    pub cable: Color,
    /// Links and connection points in lists.
    pub connect: Color,
    /// Ink on the accent and on a filled status ground: the primary button's label, a tick in a
    /// selected box, a count on a coloured badge.
    pub on_accent: Color,
    /// Ink on the agent's colour: the `AI` chip's letters.
    pub ai_ink: Color,
    /// The canvas behind the sheet, under every floating panel. No text sits on it.
    pub backdrop: Color,
    /// The backdrop's dot grid.
    pub backdrop_dot: Color,
    /// The shadow under a dialog, a popover and the sheet.
    pub shadow: Color,
    /// Opacity of a pill's ground in a status tone, %.
    pub pill_percent: u8,
}

/// The light theme. Its status and list colours are darker than the dark themes', so that words in them keep 4.5:1 on
/// every light ground ([`Shell::text_pairs`]).
pub const LIGHT: Shell = Shell {
    word: "light",
    name: "Light",
    dark: false,
    page: &sheet::PAPER,
    bg: Color::hex(0xF1F3F5),
    panel: WHITE,
    raised: WHITE,
    hover: Color::hex(0xECEEF1),
    active: Color::hex(0xE1E5EA),
    line: Color::hex(0xD5D9E0),
    line_strong: Color::hex(0x828A96),
    text: Color::hex(0x15181C),
    text_2: Color::hex(0x454C57),
    text_3: Color::hex(0x5C6470),
    accent: Color::hex(0x1E5CCB),
    accent_text: Color::hex(0x1A51B3),
    accent_soft: Color::hex(0x1E5CCB).at_percent(12),
    ok: Color::hex(0x136B41),
    warning: Color::hex(0x8A5300),
    error: Color::hex(0xB8261B),
    provisional: Color::hex(0xB21A68),
    agent: Color::hex(0x4A7200),
    cable: Color::hex(0x6A35C8),
    connect: Color::hex(0x066A6E),
    on_accent: WHITE,
    ai_ink: WHITE,
    backdrop: Color::hex(0xDDE3EC),
    backdrop_dot: Color::hex(0xAEB9C9),
    shadow: BLACK.at_percent(18),
    pill_percent: 12,
};

/// The dark theme: blue slate round a white page.
pub const DARK: Shell = Shell {
    word: "dark",
    name: "Dark",
    dark: true,
    page: &sheet::PAPER,
    bg: Color::hex(0x141820),
    panel: Color::hex(0x1B202A),
    raised: Color::hex(0x242A36),
    hover: Color::hex(0x2A3140),
    active: Color::hex(0x333B4C),
    line: Color::hex(0x2E3543),
    line_strong: Color::hex(0x6F788B),
    text: Color::hex(0xE8E9EB),
    text_2: Color::hex(0xB1B5BC),
    text_3: Color::hex(0x989DA7),
    accent: Color::hex(0x3570E4),
    accent_text: Color::hex(0x86B4FF),
    accent_soft: Color::hex(0x3570E4).at_percent(22),
    ok: Color::hex(0x55D68B),
    warning: Color::hex(0xF2B84B),
    error: Color::hex(0xFF7B6E),
    provisional: Color::hex(0xFF7AB8),
    agent: Color::hex(0xB9E34A),
    cable: Color::hex(0xB48CFF),
    connect: Color::hex(0x45CFD3),
    on_accent: WHITE,
    ai_ink: Color::hex(0x14180A),
    backdrop: Color::hex(0x232B3B),
    backdrop_dot: Color::hex(0x3F4A60),
    shadow: BLACK.at_percent(45),
    pill_percent: 18,
};

/// The full dark theme: near-black greys and a dark page, with the colours of [`DARK`].
pub const FULL_DARK: Shell = Shell {
    word: "full-dark",
    name: "Full dark",
    dark: true,
    page: &sheet::DARK,
    bg: Color::hex(0x08090A),
    panel: Color::hex(0x0E0F11),
    raised: Color::hex(0x181A1D),
    hover: Color::hex(0x1F2125),
    active: Color::hex(0x2A2D32),
    line: Color::hex(0x26292E),
    line_strong: Color::hex(0x686D76),
    text: Color::hex(0xE4E5E7),
    text_2: Color::hex(0xB0B3B8),
    text_3: Color::hex(0x8F949C),
    accent: Color::hex(0x3570E4),
    accent_text: Color::hex(0x86B4FF),
    accent_soft: Color::hex(0x3570E4).at_percent(24),
    ok: Color::hex(0x55D68B),
    warning: Color::hex(0xF2B84B),
    error: Color::hex(0xFF7B6E),
    provisional: Color::hex(0xFF7AB8),
    agent: Color::hex(0xB9E34A),
    cable: Color::hex(0xB48CFF),
    connect: Color::hex(0x45CFD3),
    on_accent: WHITE,
    ai_ink: Color::hex(0x14180A),
    backdrop: Color::hex(0x020303),
    backdrop_dot: Color::hex(0x1E2125),
    shadow: BLACK.at_percent(60),
    pill_percent: 18,
};

/// Every theme, in the order they are offered.
pub const THEMES: [&Shell; 3] = [&LIGHT, &DARK, &FULL_DARK];

impl Shell {
    /// Every token as `(name, colour)`, in declaration order; names as in the token tables (`shell.text_2`).
    pub fn rows(&self) -> [(&'static str, Color); 25] {
        [
            ("shell.bg", self.bg),
            ("shell.panel", self.panel),
            ("shell.raised", self.raised),
            ("shell.hover", self.hover),
            ("shell.active", self.active),
            ("shell.line", self.line),
            ("shell.line_strong", self.line_strong),
            ("shell.text", self.text),
            ("shell.text_2", self.text_2),
            ("shell.text_3", self.text_3),
            ("shell.accent", self.accent),
            ("shell.accent_text", self.accent_text),
            ("shell.accent_soft", self.accent_soft),
            ("shell.ok", self.ok),
            ("shell.warning", self.warning),
            ("shell.error", self.error),
            ("shell.provisional", self.provisional),
            ("shell.agent", self.agent),
            ("shell.cable", self.cable),
            ("shell.connect", self.connect),
            ("shell.on_accent", self.on_accent),
            ("shell.ai_ink", self.ai_ink),
            ("shell.backdrop", self.backdrop),
            ("shell.backdrop_dot", self.backdrop_dot),
            ("shell.shadow", self.shadow),
        ]
    }

    /// The selected row's ground as it is seen: [`Shell::accent_soft`] over the panel.
    pub fn picked(&self) -> Color {
        self.accent_soft.over(self.panel)
    }

    /// The words and the grounds each is used on, as `(text, ground)` names and colours. Every pair must reach 4.5:1
    /// (WCAG AA for body text); a token not listed for a ground is not used as text on it (for example `text_3` is never
    /// text on `active`, where it would fall below 4.5:1).
    pub fn text_pairs(&self) -> Vec<(&'static str, Color, &'static str, Color)> {
        let picked = self.picked();
        let grounds =
            [("bg", self.bg), ("panel", self.panel), ("raised", self.raised), ("hover", self.hover), ("picked", picked), ("active", self.active)];
        let mut out = Vec::new();
        // Words on every ground.
        for (t, tc) in [("text", self.text), ("text_2", self.text_2), ("accent_text", self.accent_text)] {
            out.extend(grounds.iter().map(|(g, gc)| (t, tc, *g, *gc)));
        }
        // Labels, placeholders and the status and list colours: never on a pressed control.
        let status = [
            ("ok", self.ok),
            ("warning", self.warning),
            ("error", self.error),
            ("provisional", self.provisional),
            ("agent", self.agent),
            ("cable", self.cable),
            ("connect", self.connect),
        ];
        for (t, tc) in [("text_3", self.text_3)].into_iter().chain(status) {
            out.extend(grounds.iter().take(5).map(|(g, gc)| (t, tc, *g, *gc)));
        }
        // A status word on its own pill.
        out.extend(status.map(|(t, tc)| (t, tc, "pill", tc.at_percent(self.pill_percent).over(self.panel))));
        // The primary button's label, and the AI chip's letters.
        out.push(("on_accent", self.on_accent, "accent", self.accent));
        out.push(("ai_ink", self.ai_ink, "agent", self.agent));
        out
    }

    /// The lines and marks that say something, and the grounds each is seen on. Every pair must reach 3:1 (WCAG AA for
    /// what is not words). `line` is not here: it only parts one region from the next, and is faint on purpose.
    pub fn line_pairs(&self) -> Vec<(&'static str, Color, &'static str, Color)> {
        let grounds = [("bg", self.bg), ("panel", self.panel), ("raised", self.raised)];
        let mut out = Vec::new();
        // The edge of a field, a tick box and a switch; the ticked box and the switched-on switch.
        for (l, lc) in [("line_strong", self.line_strong), ("accent", self.accent)] {
            out.extend(grounds.iter().map(|(g, gc)| (l, lc, *g, *gc)));
        }
        // The bar on a picked row.
        out.push(("accent_text", self.accent_text, "picked", self.picked()));
        out
    }
}
