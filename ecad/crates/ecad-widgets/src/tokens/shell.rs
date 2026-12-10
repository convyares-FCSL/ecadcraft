//! Shell colours: the Slate Dark set and the Light set.
//! The person picks one in Preferences ▸ Appearance; neither follows the operating system's
//! setting.

use {crate::tokens::Color, crate::tokens::WHITE};

/// The shell's colours. Field names are the token names (`line-strong` → `line_strong`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shell {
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
    /// Popover borders, key caps, badges.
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
    /// Selected row: the accent at 18 %.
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
}

/// Opacity of a soft fill, %: the selected row (`accent_soft`) and the tinted ground of a pill in
/// a status tone.
pub const SOFT_PERCENT: u8 = 18;

/// The Slate Dark shell: blue slate chrome.
pub const SLATE: Shell = Shell {
    bg: Color::hex(0x141820),
    panel: Color::hex(0x1B202A),
    raised: Color::hex(0x242A36),
    hover: Color::hex(0x2A3140),
    active: Color::hex(0x333B4C),
    line: Color::hex(0x2E3543),
    line_strong: Color::hex(0x6B7486),
    text: Color::hex(0xE8E9EB),
    text_2: Color::hex(0xB1B5BC),
    text_3: Color::hex(0x959AA4),
    accent: DARK_ACCENT,
    accent_text: Color::hex(0x86B4FF),
    accent_soft: DARK_ACCENT.at_percent(SOFT_PERCENT),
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
};

const DARK_ACCENT: Color = Color::hex(0x2F6BE0);
const LIGHT_ACCENT: Color = Color::hex(0x1E5CCB);

/// The Light shell: the same meanings as [`SLATE`] on a light ground.
/// The status and list colours are darker than Slate's so that text in them keeps 4.5:1 on
/// every light ground ([`Shell::text_pairs`]).
pub const LIGHT: Shell = Shell {
    bg: Color::hex(0xF3F4F6),
    panel: WHITE,
    raised: WHITE,
    hover: Color::hex(0xECEEF1),
    active: Color::hex(0xE1E5EA),
    line: Color::hex(0xD9DDE3),
    line_strong: Color::hex(0x8A929E),
    text: Color::hex(0x15181C),
    text_2: Color::hex(0x454C57),
    text_3: Color::hex(0x5C6470),
    accent: LIGHT_ACCENT,
    accent_text: Color::hex(0x1A51B3),
    accent_soft: LIGHT_ACCENT.at_percent(LIGHT_SOFT_PERCENT),
    ok: Color::hex(0x16794A),
    warning: Color::hex(0x8A5300),
    error: Color::hex(0xC0281C),
    provisional: Color::hex(0xB21A68),
    // Darker than #4F7A00, which falls to 4.4:1 on `hover`.
    agent: Color::hex(0x4A7200),
    cable: Color::hex(0x6A35C8),
    connect: Color::hex(0x066A6E),
    on_accent: WHITE,
    ai_ink: WHITE,
    backdrop: Color::hex(0xDDE3EC),
    backdrop_dot: Color::hex(0xAEB9C9),
};

/// Opacity of the light shell's soft fill, %: 18 % reads too strong on a light ground (the
/// selected row is the accent at about 12 %).
pub const LIGHT_SOFT_PERCENT: u8 = 12;

impl Shell {
    /// Every token as `(name, colour)`, in declaration order; names as in the token tables (`shell.text_2`).
    pub fn rows(&self) -> [(&'static str, Color); 24] {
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
        ]
    }

    /// The text colours and the backgrounds each is used on, as `(text, background)` names and
    /// colours. Every pair must reach 4.5:1 (WCAG AA for body text); a token not listed for a
    /// background is not used as text on it (for example `text_3` is never text on `hover` or
    /// `active`, where it would fall below 4.5:1).
    pub fn text_pairs(&self) -> Vec<(&'static str, Color, &'static str, Color)> {
        let grounds = [("bg", self.bg), ("panel", self.panel), ("raised", self.raised), ("hover", self.hover), ("active", self.active)];
        let mut out = Vec::new();
        // Text on every ground.
        let everywhere = [("text", self.text), ("text_2", self.text_2), ("accent_text", self.accent_text)];
        // Labels and placeholders sit on panels and in fields, never on a hovered or pressed control.
        let resting = [("text_3", self.text_3)];
        // Status and list colours: never on a pressed control.
        let status = [
            ("ok", self.ok),
            ("warning", self.warning),
            ("error", self.error),
            ("provisional", self.provisional),
            ("agent", self.agent),
            ("cable", self.cable),
            ("connect", self.connect),
        ];
        for (t, tc) in everywhere {
            out.extend(grounds.iter().map(|(g, gc)| (t, tc, *g, *gc)));
        }
        for (t, tc) in resting {
            out.extend(grounds.iter().take(3).map(|(g, gc)| (t, tc, *g, *gc)));
        }
        for (t, tc) in status {
            out.extend(grounds.iter().take(4).map(|(g, gc)| (t, tc, *g, *gc)));
        }
        // The primary button's label, and the AI chip's letters.
        out.push(("on_accent", self.on_accent, "accent", self.accent));
        out.push(("ai_ink", self.ai_ink, "agent", self.agent));
        out
    }
}
