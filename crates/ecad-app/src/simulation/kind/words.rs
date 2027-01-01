//! What a kind and its fields are called, in the language shown.

use ecad_engine::simulation::given::Stands;
use ecad_model::objects::behaviour::TimerFunction;
use ecad_model::objects::devices::PoleKind;
use ecad_simulation::setup::kinds::{FunctionKind, GivenKind, PointUse, Resets, WayMoves};
use ecad_text_macros::tr;

use super::draft::{Field, SpeedBy};

/// `Safety relay`.
pub(crate) fn kind(is: FunctionKind) -> &'static str {
    match is {
        FunctionKind::Passthrough => tr!("simulation.kinds.passthrough"),
        FunctionKind::Disconnect => tr!("simulation.kinds.disconnect"),
        FunctionKind::Breaker => tr!("simulation.kinds.breaker"),
        FunctionKind::Fuse => tr!("terminal_strips.plan.fuse"),
        FunctionKind::OverloadRelay => tr!("simulation.kinds.overload_relay"),
        FunctionKind::ResidualCurrentDevice => tr!("simulation.kinds.rcd"),
        FunctionKind::Button => tr!("simulation.kinds.button"),
        FunctionKind::Switch => tr!("simulation.kinds.switch"),
        FunctionKind::Selector => tr!("simulation.kinds.selector"),
        FunctionKind::Sensor => tr!("simulation.kinds.sensor"),
        FunctionKind::SwitchedSensor => tr!("simulation.kinds.switched_sensor"),
        FunctionKind::Transmitter => tr!("simulation.kinds.transmitter"),
        FunctionKind::Relay => tr!("simulation.kinds.relay"),
        FunctionKind::LatchingRelay => tr!("simulation.kinds.latching_relay"),
        FunctionKind::PulseRelay => tr!("simulation.kinds.pulse_relay"),
        FunctionKind::Timer => tr!("simulation.kinds.timer"),
        FunctionKind::SafetyRelay => tr!("simulation.kinds.safety_relay"),
        FunctionKind::PowerSupply => tr!("symbols.name.psu"),
        FunctionKind::Lamp => tr!("simulation.kinds.lamp"),
        FunctionKind::Motor => tr!("simulation.kinds.motor"),
        FunctionKind::Load => tr!("simulation.kinds.load"),
        FunctionKind::Drive => tr!("simulation.kinds.drive"),
        FunctionKind::ShuntRelease => tr!("simulation.kinds.shunt_release"),
        FunctionKind::UndervoltageRelease => tr!("simulation.kinds.undervoltage_release"),
    }
}

/// What a device of this kind does, in one line.
pub(super) fn does(is: FunctionKind) -> &'static str {
    match is {
        FunctionKind::Passthrough => tr!("simulation.does.passthrough"),
        FunctionKind::Disconnect => tr!("simulation.does.disconnect"),
        FunctionKind::Breaker => tr!("simulation.does.breaker"),
        FunctionKind::Fuse => tr!("simulation.does.fuse"),
        FunctionKind::OverloadRelay => tr!("simulation.does.overload_relay"),
        FunctionKind::ResidualCurrentDevice => tr!("simulation.does.rcd"),
        FunctionKind::Button => tr!("simulation.does.button"),
        FunctionKind::Switch => tr!("simulation.does.switch"),
        FunctionKind::Selector => tr!("simulation.does.selector"),
        FunctionKind::Sensor => tr!("simulation.does.sensor"),
        FunctionKind::SwitchedSensor => tr!("simulation.does.switched_sensor"),
        FunctionKind::Transmitter => tr!("simulation.does.transmitter"),
        FunctionKind::Relay => tr!("simulation.does.relay"),
        FunctionKind::LatchingRelay => tr!("simulation.does.latching_relay"),
        FunctionKind::PulseRelay => tr!("simulation.does.pulse_relay"),
        FunctionKind::Timer => tr!("simulation.does.timer"),
        FunctionKind::SafetyRelay => tr!("simulation.does.safety_relay"),
        FunctionKind::PowerSupply => tr!("simulation.does.power_supply"),
        FunctionKind::Lamp => tr!("simulation.does.lamp"),
        FunctionKind::Motor => tr!("simulation.does.motor"),
        FunctionKind::Load => tr!("simulation.does.load"),
        FunctionKind::Drive => tr!("simulation.does.drive"),
        FunctionKind::ShuntRelease => tr!("simulation.does.shunt_release"),
        FunctionKind::UndervoltageRelease => tr!("simulation.does.undervoltage_release"),
    }
}

/// The label of a field of a kind.
pub(super) fn field(is: FunctionKind, field: Field) -> &'static str {
    match field {
        Field::Points(PointUse::Coil) => tr!("properties.coil"),
        Field::Points(PointUse::Set) => tr!("simulation.field.set"),
        Field::Points(PointUse::Reset) => tr!("simulation.field.reset"),
        Field::Points(PointUse::Supply | PointUse::Input) => tr!("simulation.field.supply"),
        Field::Points(PointUse::Output) if is == FunctionKind::Drive => tr!("simulation.field.motor_at"),
        Field::Points(PointUse::Output) => tr!("simulation.field.output"),
        Field::Points(PointUse::Feedback) => tr!("simulation.field.feedback"),
        Field::Points(PointUse::Points) => tr!("simulation.field.points"),
        Field::Points(PointUse::Enable) => tr!("simulation.field.enable"),
        Field::Points(PointUse::SpeedSignal) => tr!("simulation.field.speed_signal"),
        Field::Points(PointUse::Direction) => tr!("simulation.field.direction"),
        Field::Points(PointUse::SafeStop) => tr!("simulation.field.safe_stop"),
        Field::Channels => tr!("plc.list.channels"),
        Field::Joins => tr!("simulation.field.joins"),
        Field::Ways => tr!("simulation.kind.ways"),
        Field::Voltage => tr!("simulation.field.voltage"),
        Field::Gives => tr!("simulation.field.gives"),
        Field::Draws => tr!("simulation.field.draws"),
        Field::RatedAmps if is == FunctionKind::PowerSupply => tr!("simulation.field.most_amps"),
        Field::RatedAmps => tr!("simulation.field.rated_amps"),
        Field::Curve => tr!("inspector.rating.trip_curve"),
        Field::Positions => tr!("simulation.field.positions"),
        Field::PositionNames => tr!("simulation.field.position_names"),
        Field::Rest => tr!("simulation.field.rest"),
        Field::Springs => tr!("simulation.field.springs"),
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
pub(super) fn stands(is: FunctionKind, stands: Stands) -> String {
    match stands {
        Stands::Off if is == FunctionKind::Drive => tr!("simulation.stands.not_ready").to_string(),
        Stands::On if is == FunctionKind::Drive => tr!("simulation.stands.ready").to_string(),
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
