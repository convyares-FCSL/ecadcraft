//! Terminals ▸ Terminal list: every terminal of every strip, with what lands on each of its clamps. It is the terminal list on
//! screen ([`ecad_electrical::reports::terminal_list`]); a strip's terminals are changed on Strips.
//!
//! **Update map.** That of [`crate::reports::plain_list`].

use ecad_electrical::reports::kept::RowsOf;
use ecad_model::objects::report::TerminalColumn;
use ecad_text_macros::tr;

use crate::reports::plain_list::{PlainRows, RowAt, Words};

impl PlainRows for TerminalColumn {
    const TABLE: (&'static str, &'static str) = ("ecad.lists.terminals", "terminals");
    const NAMES: &'static [Self] = &[TerminalColumn::Strip, TerminalColumn::Terminal];

    fn words() -> Words {
        Words {
            empty: tr!("reports.panel.no_terminal_strips_yet"),
            pick_first: tr!("terminal_strips.list.pick_a_terminal_first"),
            not_drawn: tr!("workspace.rows.terminal_not_drawn"),
            read_only: tr!("terminal_strips.list.changed_on_strips"),
            count: |n| tr!("workspace.frame.n_terminal", n = n),
        }
    }

    /// A level of a terminal of a strip.
    fn at(of: &RowsOf) -> Vec<RowAt> {
        let RowsOf::Terminals(_, rows) = of else { return Vec::new() };
        rows.iter()
            .map(|r| RowAt { device: r.strip, part: r.block.shown.clone(), points: r.block.connection_point.into_iter().collect(), go: r.block.go })
            .collect()
    }

    fn wide(self) -> f32 {
        use TerminalColumn as T;
        match self {
            T::Clamp1Target | T::Clamp2Target => 170.0,
            T::Terminal => 80.0,
            T::TerminalType | T::Manufacturer | T::ManufacturerPartNo | T::Supplier | T::SupplierPartNo => 140.0,
            _ => 100.0,
        }
    }
}
