//! Hues: the colours a person can give a kind of thing (a PLC type), each with its value on a dark theme and on a light one.
//! A hue is only ever a mark beside the thing's words, never text and never the one sign of what it is.

use crate::tokens::Color;

/// One hue. It keeps both values, so what holds one follows the theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hue {
    /// Its token name (`hue.blue`).
    pub name: &'static str,
    pub dark: Color,
    pub light: Color,
}

pub const BLUE: Hue = Hue { name: "hue.blue", dark: Color::hex(0x5B9BFF), light: Color::hex(0x1D5FC4) };
pub const GREEN: Hue = Hue { name: "hue.green", dark: Color::hex(0x4CC38A), light: Color::hex(0x1E7F47) };
pub const TEAL: Hue = Hue { name: "hue.teal", dark: Color::hex(0x3FC1C9), light: Color::hex(0x0B747A) };
pub const YELLOW: Hue = Hue { name: "hue.yellow", dark: Color::hex(0xE6C84A), light: Color::hex(0x8A6A00) };
pub const ORANGE: Hue = Hue { name: "hue.orange", dark: Color::hex(0xF0954A), light: Color::hex(0xB45309) };
pub const BROWN: Hue = Hue { name: "hue.brown", dark: Color::hex(0xC49A78), light: Color::hex(0x7B4F2C) };
pub const PURPLE: Hue = Hue { name: "hue.purple", dark: Color::hex(0xB48CFF), light: Color::hex(0x7440C9) };
pub const GREY: Hue = Hue { name: "hue.grey", dark: Color::hex(0x9AA3B2), light: Color::hex(0x667085) };

/// What moved in a device while its circuit is tried: a contact that closed or opened. Nothing else has it, and it is not offered.
pub const MOVED: Hue = Hue { name: "hue.moved", dark: Color::hex(0xFF6FC0), light: Color::hex(0xC2187A) };

/// Every hue, in the order they are offered.
pub const ALL: [Hue; 8] = [BLUE, GREEN, TEAL, YELLOW, ORANGE, BROWN, PURPLE, GREY];
