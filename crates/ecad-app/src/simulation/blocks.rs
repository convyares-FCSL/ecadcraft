//! The ready-made steps of a test as blocks to pick from, in their groups: under **Add step**, and beside the list of a right-click with those
//! that fit one device.
//!
//! # Semantics
//! - Which blocks there are, and which fit a thing, is the engine's ([`Block`]). Here is what they are called and how they look.
//! - The groups are told apart by their names and by the shape of their blocks; the colour only helps.
//! - What is typed is looked for in the name of a block and in other words for the same ([`finds`]): "open" finds off.

use ecad_electrical::circuits::simulation::script::{Block, Group, Step, Wrong};
use ecad_model::Word;
use ecad_model::palette::Color;
use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::tokens::{fade, hue, line, radius, size, space, ui_type};
use eframe::egui::{self, Response, Sense, Stroke, StrokeKind, vec2};

/// Between the words of a block and its edge.
const PAD: f32 = space::M;
/// The edge of a block that waits.
const BAR: f32 = 3.0;

/// A block that is offered: the step it makes, or why it does not fit.
#[derive(Debug, Clone)]
pub(crate) struct Offered {
    pub(crate) block: Block,
    pub(crate) step: Result<Step, Wrong>,
}

impl Offered {
    /// Every block with nothing it is about yet.
    pub(crate) fn all() -> Vec<Offered> {
        Block::ALL.iter().map(|block| Offered { block: *block, step: Ok(block.step()) }).collect()
    }
}

/// What a block is called.
pub(crate) fn label(block: Block) -> &'static str {
    match block {
        Block::Press => tr!("simulation.block.press"),
        Block::LetGo => tr!("simulation.block.let_go"),
        Block::On => tr!("simulation.state.on"),
        Block::Off => tr!("simulation.state.off"),
        Block::Trip => tr!("simulation.block.trip"),
        Block::Reset => tr!("simulation.block.reset"),
        Block::TurnTo => tr!("simulation.block.turn_to"),
        Block::SetTo => tr!("simulation.block.set_to"),
        Block::RampTo => tr!("simulation.block.ramp_to"),
        Block::ForceTo => tr!("simulation.block.force_to"),
        Block::StopForcing => tr!("simulation.block.stop_forcing"),
        Block::IsOn => tr!("simulation.block.is_on"),
        Block::IsOff => tr!("simulation.block.is_off"),
        Block::IsTripped => tr!("simulation.block.is_tripped"),
        Block::IsBroken => tr!("simulation.block.is_broken"),
        Block::IsJammed => tr!("simulation.block.is_jammed"),
        Block::TurnsForward => tr!("simulation.said.turns_forward"),
        Block::TurnsBackward => tr!("simulation.said.turns_backward"),
        Block::SpeedAbove => tr!("simulation.block.speed_above"),
        Block::SpeedBelow => tr!("simulation.block.speed_below"),
        Block::AmpsAbove => tr!("simulation.block.amps_above"),
        Block::AmpsBelow => tr!("simulation.block.amps_below"),
        Block::VoltsAbove => tr!("simulation.block.volts_above"),
        Block::VoltsBelow => tr!("simulation.block.volts_below"),
        Block::ValueAbove => tr!("simulation.block.value_above"),
        Block::ValueBelow => tr!("simulation.block.value_below"),
        Block::IsUnderRange => tr!("simulation.block.is_under_range"),
        Block::IsOverRange => tr!("simulation.block.is_over_range"),
        Block::NoNotice => tr!("simulation.said.no_notice"),
        Block::Wait => tr!("simulation.block.wait"),
        Block::Cut => tr!("simulation.block.cut"),
        Block::LoseSupply => tr!("simulation.block.lose_supply"),
        Block::Welded => tr!("simulation.block.welded"),
        Block::Stuck => tr!("simulation.block.stuck"),
        Block::Jammed => tr!("simulation.state.jammed"),
        Block::BurntOut => tr!("simulation.trouble.burnt_out"),
        Block::Under => tr!("simulation.block.under"),
        Block::Over => tr!("simulation.block.over"),
        Block::Mend => tr!("simulation.block.mend"),
        Block::GiveBack => tr!("simulation.block.give_back"),
    }
}

/// Other words a person may type for it.
fn finds(block: Block) -> &'static str {
    match block {
        Block::On | Block::IsOn => tr!("simulation.block_finds.on"),
        Block::Off | Block::IsOff => tr!("simulation.block_finds.off"),
        Block::Cut => tr!("simulation.block_finds.cut"),
        Block::Mend => tr!("simulation.block_finds.mend"),
        Block::LoseSupply => tr!("simulation.block_finds.lose_supply"),
        Block::Press
        | Block::LetGo
        | Block::Trip
        | Block::Reset
        | Block::TurnTo
        | Block::SetTo
        | Block::RampTo
        | Block::ForceTo
        | Block::StopForcing
        | Block::IsTripped
        | Block::IsBroken
        | Block::IsJammed
        | Block::TurnsForward
        | Block::TurnsBackward
        | Block::SpeedAbove
        | Block::SpeedBelow
        | Block::AmpsAbove
        | Block::AmpsBelow
        | Block::VoltsAbove
        | Block::VoltsBelow
        | Block::ValueAbove
        | Block::ValueBelow
        | Block::IsUnderRange
        | Block::IsOverRange
        | Block::NoNotice
        | Block::Wait
        | Block::Welded
        | Block::Stuck
        | Block::Jammed
        | Block::BurntOut
        | Block::Under
        | Block::Over
        | Block::GiveBack => "",
    }
}

fn group_name(group: Group) -> &'static str {
    match group {
        Group::Do => tr!("simulation.steps.do"),
        Group::Expect => tr!("simulation.block_group.expect"),
        Group::Wait => tr!("simulation.block_group.wait"),
        Group::Fault => tr!("simulation.block_group.fault"),
    }
}

/// The colour a group is marked with.
pub(super) fn colour(group: Group) -> Color {
    match group {
        Group::Do => hue::TEAL.shown(),
        Group::Expect | Group::Wait => ecad_widgets::SHELL.line_strong,
        Group::Fault => hue::ORANGE.shown(),
    }
}

/// The ground of what is in `group`, over that of a panel.
pub(super) fn ground(group: Group) -> egui::Color32 {
    let s = ecad_widgets::SHELL;
    match group {
        Group::Do | Group::Fault => ecad_widgets::color(colour(group)).gamma_multiply(fade::SOFT),
        Group::Expect => ecad_widgets::color(s.panel),
        Group::Wait => ecad_widgets::color(s.raised),
    }
}

/// One block. One that does not fit is grey and says why under the pointer.
fn chip(ui: &mut egui::Ui, block: Block, off: Option<&str>) -> Response {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let group = block.group();
    let ink = if off.is_some() { s.text_3 } else { s.text };
    let galley = ui.painter().layout_no_wrap(label(block).to_string(), ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY), c32(ink));
    let (rect, r) = ui.allocate_exact_size(vec2(galley.size().x + 2.0 * PAD, size::CONTROL_SMALL), Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, off.is_none(), label(block)));
    prim::author_id(&r, &format!("ecad.simulation.block.{}", block.word()));
    if ui.is_rect_visible(rect) {
        let round = if group == Group::Expect { size::CONTROL_SMALL / 2.0 } else { radius::CHIP };
        let (edge, fill) = if off.is_some() { (s.line, c32(s.panel)) } else { (colour(group), ground(group)) };
        let edge = if r.hovered() && off.is_none() || r.has_focus() { s.accent } else { edge };
        let width = if r.has_focus() { line::FOCUS_RING_PX } else { line::HAIRLINE_PX };
        ui.painter().rect(rect, ecad_widgets::style::corner(round), fill, Stroke::new(width, c32(edge)), StrokeKind::Inside);
        if group == Group::Wait {
            let bar = egui::Rect::from_min_size(rect.min, vec2(BAR, rect.height()));
            ui.painter().rect_filled(bar, 0.0, c32(s.text_3));
        }
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, c32(ink));
    }
    match off {
        Some(why) => r.on_hover_text(why).on_hover_cursor(egui::CursorIcon::NotAllowed),
        None => r.on_hover_cursor(egui::CursorIcon::PointingHand),
    }
}

/// Whether `block` is meant by what was typed.
pub(super) fn is_meant(block: Block, query: &str) -> bool {
    let of = format!("{} {} {}", group_name(block.group()), label(block), finds(block)).to_lowercase();
    query.to_lowercase().split_whitespace().all(|word| of.contains(word))
}

/// The blocks `offered` that `query` finds, group by group. The one that was picked, by its place.
pub(super) fn groups(ui: &mut egui::Ui, offered: &[Offered], query: &str) -> Option<usize> {
    let mut picked = None;
    let mut is_empty = true;
    for group in Group::ALL {
        let own: Vec<(usize, &Offered)> = offered.iter().enumerate().filter(|(_, o)| o.block.group() == *group && is_meant(o.block, query)).collect();
        if own.is_empty() {
            continue;
        }
        is_empty = false;
        ui.add_space(space::XS);
        prim::caption(ui, group_name(*group));
        ui.add_space(space::XXS);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(space::S, space::S);
            for (i, offer) in own {
                let off = offer.step.as_ref().err().map(|why| crate::text::said(&why.sentence()));
                if chip(ui, offer.block, off.as_deref()).clicked() && off.is_none() {
                    picked = Some(i);
                }
            }
        });
    }
    if is_empty {
        prim::body(ui, tr!("simulation.block.none_found"), true);
    }
    picked
}
