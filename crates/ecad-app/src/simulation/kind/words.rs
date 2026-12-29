//! What a kind and its fields are called, in the language shown.

use ecad_electrical::circuits::simulation::model::TimerFunction;
use ecad_electrical::circuits::simulation::setup::kinds::{GivenKind, KindName, Resets, Role, WayMoves};
use ecad_engine::simulation::given::Stands;
use ecad_model::objects::devices::PoleKind;
use ecad_text_macros::tr;

use super::draft::{Field, SpeedBy};

/// `Safety relay`.
pub(crate) fn kind(is: KindName) -> &'static str {
    match is {
        KindName::Passthrough => tr!("simulation.kinds.passthrough"),
        KindName::Disconnect => tr!("simulation.kinds.disconnect"),
        KindName::Breaker => tr!("simulation.kinds.breaker"),
        KindName::Fuse => tr!("terminal_strips.plan.fuse"),
        KindName::OverloadRelay => tr!("simulation.kinds.overload_relay"),
        KindName::ResidualCurrentDevice => tr!("simulation.kinds.rcd"),
        KindName::Button => tr!("simulation.kinds.button"),
        KindName::Switch => tr!("simulation.kinds.switch"),
        KindName::Selector => tr!("simulation.kinds.selector"),
        KindName::Sensor => tr!("simulation.kinds.sensor"),
        KindName::SwitchedSensor => tr!("simulation.kinds.switched_sensor"),
        KindName::Transmitter => tr!("simulation.kinds.transmitter"),
        KindName::Relay => tr!("simulation.kinds.relay"),
        KindName::LatchingRelay => tr!("simulation.kinds.latching_relay"),
        KindName::PulseRelay => tr!("simulation.kinds.pulse_relay"),
        KindName::Timer => tr!("simulation.kinds.timer"),
        KindName::SafetyRelay => tr!("simulation.kinds.safety_relay"),
        KindName::PowerSupply => tr!("symbols.name.psu"),
        KindName::Lamp => tr!("simulation.kinds.lamp"),
        KindName::Motor => tr!("simulation.kinds.motor"),
        KindName::Load => tr!("simulation.kinds.load"),
        KindName::Drive => tr!("simulation.kinds.drive"),
        KindName::ShuntRelease => tr!("simulation.kinds.shunt_release"),
        KindName::UndervoltageRelease => tr!("simulation.kinds.undervoltage_release"),
    }
}

/// What a device of this kind does, in one line.
pub(super) fn does(is: KindName) -> &'static str {
    match is {
        KindName::Passthrough => tr!("simulation.does.passthrough"),
        KindName::Disconnect => tr!("simulation.does.disconnect"),
        KindName::Breaker => tr!("simulation.does.breaker"),
        KindName::Fuse => tr!("simulation.does.fuse"),
        KindName::OverloadRelay => tr!("simulation.does.overload_relay"),
        KindName::ResidualCurrentDevice => tr!("simulation.does.rcd"),
        KindName::Button => tr!("simulation.does.button"),
        KindName::Switch => tr!("simulation.does.switch"),
        KindName::Selector => tr!("simulation.does.selector"),
        KindName::Sensor => tr!("simulation.does.sensor"),
        KindName::SwitchedSensor => tr!("simulation.does.switched_sensor"),
        KindName::Transmitter => tr!("simulation.does.transmitter"),
        KindName::Relay => tr!("simulation.does.relay"),
        KindName::LatchingRelay => tr!("simulation.does.latching_relay"),
        KindName::PulseRelay => tr!("simulation.does.pulse_relay"),
        KindName::Timer => tr!("simulation.does.timer"),
        KindName::SafetyRelay => tr!("simulation.does.safety_relay"),
        KindName::PowerSupply => tr!("simulation.does.power_supply"),
        KindName::Lamp => tr!("simulation.does.lamp"),
        KindName::Motor => tr!("simulation.does.motor"),
        KindName::Load => tr!("simulation.does.load"),
        KindName::Drive => tr!("simulation.does.drive"),
        KindName::ShuntRelease => tr!("simulation.does.shunt_release"),
        KindName::UndervoltageRelease => tr!("simulation.does.undervoltage_release"),
    }
}

/// The label of a field of a kind.
pub(super) fn field(is: KindName, field: Field) -> &'static str {
    match field {
        Field::Points(Role::Coil) => tr!("properties.coil"),
        Field::Points(Role::Set) => tr!("simulation.field.set"),
        Field::Points(Role::Reset) => tr!("simulation.field.reset"),
        Field::Points(Role::Supply | Role::Input) => tr!("simulation.field.supply"),
        Field::Points(Role::Output) if is == KindName::Drive => tr!("simulation.field.motor_at"),
        Field::Points(Role::Output) => tr!("simulation.field.output"),
        Field::Points(Role::Feedback) => tr!("simulation.field.feedback"),
        Field::Points(Role::Points) => tr!("simulation.field.points"),
        Field::Points(Role::Enable) => tr!("simulation.field.enable"),
        Field::Points(Role::SpeedSignal) => tr!("simulation.field.speed_signal"),
        Field::Points(Role::Direction) => tr!("simulation.field.direction"),
        Field::Points(Role::SafeStop) => tr!("simulation.field.safe_stop"),
        Field::Channels => tr!("plc.list.channels"),
        Field::Joins => tr!("simulation.field.joins"),
        Field::Ways => tr!("simulation.kind.ways"),
        Field::Voltage => tr!("simulation.field.voltage"),
        Field::Gives => tr!("simulation.field.gives"),
        Field::Draws => tr!("simulation.field.draws"),
        Field::RatedAmps if is == KindName::PowerSupply => tr!("simulation.field.most_amps"),
        Field::RatedAmps => tr!("simulation.field.rated_amps"),
        Field::Curve => tr!("inspector.rating.trip_curve"),
        Field::Positions => tr!("simulation.field.positions"),
        Field::Timing => tr!("simulation.field.timing"),
        Field::Time => tr!("simulation.steps.time"),
        Field::Resets => tr!("simulation.field.resets"),
        Field::Signal => tr!("plc.detail.signal"),
        Field::Range => tr!("simulation.field.range"),
        Field::Speed => tr!("simulation.field.speed"),
        Field::SpeedPercent => tr!("simulation.field.speed_percent"),
        Field::Up => tr!("simulation.field.up"),
        Field::Down => tr!("simulation.field.down"),
    }
}

pub(super) fn pole(pole: PoleKind) -> &'static str {
    match pole {
        PoleKind::No => tr!("simulation.kind.open"),
        PoleKind::Nc => tr!("simulation.kind.closed"),
        PoleKind::Co => tr!("simulation.kind.change_over"),
    }
}

pub(super) fn moves(moves: WayMoves) -> &'static str {
    match moves {
        WayMoves::WithDevice => tr!("simulation.kind.at_once"),
        WayMoves::OnTrip => tr!("simulation.kind.on_trip"),
        WayMoves::Never => tr!("simulation.kind.never"),
        WayMoves::AfterItsTime => tr!("simulation.kind.after_time"),
    }
}

pub(super) fn timing(timing: TimerFunction) -> &'static str {
    match timing {
        TimerFunction::OnDelay => tr!("simulation.timing.on_delay"),
        TimerFunction::OffDelay => tr!("simulation.timing.off_delay"),
        TimerFunction::Pulse => tr!("simulation.timing.pulse"),
        TimerFunction::Flashing => tr!("simulation.timing.flashing"),
    }
}

pub(super) fn resets(resets: Resets) -> &'static str {
    match resets {
        Resets::ByItself => tr!("simulation.resets.by_itself"),
        Resets::ByHand => tr!("simulation.resets.by_hand"),
        Resets::ByHandLetGo => tr!("simulation.resets.let_go"),
    }
}

pub(super) fn speed_by(by: SpeedBy) -> &'static str {
    match by {
        SpeedBy::Full => tr!("simulation.speed_by.full"),
        SpeedBy::Signal => tr!("simulation.speed_by.signal"),
        SpeedBy::Fixed => tr!("simulation.speed_by.fixed"),
    }
}

/// How a device that `is` this stands. A drive is not switched: it is ready or not.
pub(super) fn stands(is: KindName, stands: Stands) -> String {
    match stands {
        Stands::Off if is == KindName::Drive => tr!("simulation.stands.not_ready").to_string(),
        Stands::On if is == KindName::Drive => tr!("simulation.stands.ready").to_string(),
        Stands::Always => tr!("simulation.stands.always").to_string(),
        Stands::Rest => tr!("devices.structure.default").to_string(),
        Stands::Pressed | Stands::In => tr!("simulation.stands.alternative").to_string(),
        Stands::InLater => tr!("simulation.stands.later").to_string(),
        Stands::LetGo => tr!("simulation.stands.let_go").to_string(),
        Stands::Off => tr!("simulation.stands.off").to_string(),
        Stands::On => tr!("simulation.stands.on").to_string(),
        Stands::Tripped => tr!("simulation.stands.tripped").to_string(),
        Stands::Position(position) => position.to_string(),
    }
}

/// `Push button, Lamp`: what a device is, with its further functions.
pub(crate) fn functions(form: &GivenKind) -> String {
    std::iter::once(form).chain(&form.also).map(|f| kind(f.is)).collect::<Vec<_>>().join(", ")
}

/// `-K3: Safety relay`.
pub(crate) fn given(form: &GivenKind) -> String {
    format!("{}: {}", form.of.name(), functions(form))
}
