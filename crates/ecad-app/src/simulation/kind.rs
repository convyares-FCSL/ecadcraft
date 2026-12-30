//! **Give it a kind…**: what a device does in a circuit, said by a person where the drawing does not say it.
//!
//! # Semantics
//! - The form has the symbol with its points, the kinds the device can be, the likeliest first, and what the one that is picked needs
//!   ([`draft`], [`form`]). It is filled in from the marks of the points; what is a guess has its mark until a person changes it.
//! - **More than one function:** the lamp in a push button, the release in a breaker. Each has a tab of its own beside the device's, with its kind,
//!   its points and its contacts; those that the marks say are there from the first. All of them go out as one ([`GivenKind::also`]).
//! - It is held against the drawing after every change. What is wrong is said at its field, and **Use** waits until nothing is.
//! - It holds for every device drawn with the symbol, or for one, which comes before the symbol's.
//! - Its contacts are tried beside it ([`shown`]), without the circuit.
//! - **Use** stores it with the symbol in the project, in one step, when it is for every device with it. For one device alone it goes with the
//!   settings of the trials ([`super::lists::View`]), the window's own state, and the form says which. The trial begins again where there is one.
//! - One that a test brings is shown as the test's until it is taken over.

mod draft;
mod form;
mod shown;
pub(crate) mod words;

use std::collections::BTreeMap;

use ecad_electrical::commands::run::Generic;
use ecad_engine::simulation::drawn::Drawn;
use ecad_engine::simulation::given::Asked;
use ecad_model::{DeviceId, Word};
use ecad_simulation::give::{Givekind, GivekindParams, GivenForm};
use ecad_simulation::script::Wrong;
use ecad_simulation::setup::Setup;
use ecad_simulation::setup::kinds::{FunctionKind, GivenKind, Of};
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::paging;
use ecad_widgets::prim::{self, Button, IconButton, Kind, Radio, Segmented, Tone};
use ecad_widgets::tokens::{Icon, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use super::kinds_over;
use crate::shell::app::App;
use draft::Draft;

/// The dialog's stable id, and its buttons'.
const DIALOG: &str = "ecad.simulation.kind";
const USE: &str = "ecad.simulation.kind.use";
/// The functions of the device, beside one another.
const TABS: &str = "ecad.simulation.kind.functions";
/// How wide the form is at most, and its columns at the sides.
const WIDE: f32 = 1290.0;
const KINDS_W: f32 = 300.0;
const SYMBOL_W: f32 = 320.0;
/// In less than this the symbol stands under the fields, and the kinds are narrower.
const THREE_FROM: f32 = 1180.0;
const KINDS_LEAST_W: f32 = 236.0;
/// How high its body is, at most and at least, and what stands round it.
const HIGH: f32 = 640.0;
const LEAST_HIGH: f32 = 240.0;
const AROUND: f32 = 150.0;
/// A kind with the line that says what it does.
const KIND_H: f32 = 46.0;
const DOES_Y: f32 = 23.0;

/// One function of the device: what it is, and what was filled in for each kind that was looked at.
struct Function {
    is: FunctionKind,
    drafts: BTreeMap<FunctionKind, Draft>,
    /// It is there because the marks of the points say it, and no person changed it yet.
    is_proposed: bool,
}

impl Function {
    fn new(form: GivenKind, is_proposed: bool) -> Function {
        let is = form.is;
        Function { is, drafts: BTreeMap::from([(is, Draft::new(GivenKind { also: Vec::new(), ..form }, is_proposed))]), is_proposed }
    }

    fn draft(&self) -> Option<&Draft> {
        self.drafts.get(&self.is)
    }
}

/// The form while it is open.
pub(crate) struct Giving {
    asked: Asked,
    /// The device itself, and what else it is.
    functions: Vec<Function>,
    /// The one that is shown.
    open: usize,
    /// For every device with its symbol.
    for_all: bool,
    /// How it stands while its contacts are tried.
    stands: usize,
    /// The test that says this, where the settings do not.
    of_test: Option<String>,
}

impl Giving {
    fn new(drawn: &Drawn, mut asked: Asked, given: Option<GivenKind>, of_test: Option<String>) -> Option<Giving> {
        let is = given.as_ref().map(|g| g.is).or_else(|| asked.can_be.first().copied())?;
        if !asked.can_be.contains(&is) {
            asked.can_be.insert(0, is);
        }
        let for_all = given.as_ref().map_or(asked.symbol.is_some(), |g| matches!(g.of, Of::Symbol(_)));
        let mut giving = Giving { asked, functions: Vec::new(), open: 0, for_all, stands: 0, of_test };
        match given {
            Some(mut given) => {
                let also = std::mem::take(&mut given.also);
                giving.functions = std::iter::once(given).chain(also).map(|form| Function::new(form, false)).collect();
                giving.check(drawn);
            }
            None => giving.pick(drawn, is),
        }
        Some(giving)
    }

    /// Has the function that is shown be of kind `is`, with its fields as they were left or filled in from the marks. What else the device is
    /// goes with what it is itself, as long as a person has not changed it.
    fn pick(&mut self, drawn: &Drawn, is: FunctionKind) {
        self.stands = 0;
        let mut form = drawn.first_form(&self.asked, is);
        let also = std::mem::take(&mut form.also);
        if self.open > 0 {
            self.leave_to_the_others(&mut form);
        }
        match self.functions.get_mut(self.open) {
            Some(function) => {
                function.is = is;
                function.is_proposed &= self.open == 0;
                function.drafts.entry(is).or_insert_with(|| Draft::new(form, true));
            }
            None => self.functions.push(Function::new(form, true)),
        }
        if self.open == 0 && self.functions.iter().skip(1).all(|f| f.is_proposed) {
            self.functions.truncate(1);
            self.functions.extend(also.into_iter().map(|form| Function::new(form, true)));
        }
        self.check(drawn);
    }

    /// Takes the contacts out of `form` that another function than the one shown has: a contact moves with one.
    fn leave_to_the_others(&self, form: &mut GivenKind) {
        let others = self.functions.iter().enumerate().filter(|(i, _)| *i != self.open).filter_map(|(_, f)| f.draft());
        let taken: Vec<&Draft> = others.collect();
        form.ways.retain(|way| !way.points.iter().any(|p| taken.iter().any(|draft| draft.has_point(p))));
    }

    /// Adds a function, the likeliest that the device is not yet, and shows it.
    fn add(&mut self, drawn: &Drawn) {
        let kinds = self.kinds_beside();
        let is_new = |is: &&FunctionKind| !self.functions.iter().any(|f| f.is == **is);
        let Some(is) = kinds.iter().find(is_new).or(kinds.first()).copied() else { return };
        self.open = self.functions.len();
        self.functions.push(Function { is, drafts: BTreeMap::new(), is_proposed: false });
        self.pick(drawn, is);
    }

    fn take_off(&mut self, drawn: &Drawn, function: usize) {
        if function > 0 && function < self.functions.len() {
            self.functions.remove(function);
            // What is left is as a person has it.
            self.functions.iter_mut().for_each(|f| f.is_proposed = false);
            (self.open, self.stands) = (self.open.min(self.functions.len() - 1), 0);
            self.check(drawn);
        }
    }

    /// What the device can be beside what it is.
    fn kinds_beside(&self) -> Vec<FunctionKind> {
        self.functions.first().map(|f| further(f.is)).unwrap_or_default()
    }

    /// What it is given for.
    fn of(&self) -> Of {
        match &self.asked.symbol {
            Some((name, _)) if self.for_all => Of::Symbol(name.clone()),
            Some(_) | None => Of::Device(self.asked.held()),
        }
    }

    /// All of it as one form, whatever is wrong with it.
    fn whole(&self) -> Option<GivenKind> {
        let mut all = self.functions.iter().filter_map(Function::draft).map(|draft| draft.clean(self.of()));
        let first = all.next()?;
        Some(GivenKind { also: all.collect(), ..first })
    }

    fn check(&mut self, drawn: &Drawn) {
        for function in &mut self.functions {
            if let Some(draft) = function.drafts.get_mut(&function.is) {
                draft.lay_out();
            }
        }
        let of = self.of();
        let wrong = |form: GivenKind| {
            let mut wrong = drawn.wrong_in(&form);
            // The device can have a label of its own for a point.
            let labels = self.asked.drawn.as_ref().filter(|_| self.for_all).and_then(|d| form.to_stored(d).err()).unwrap_or_default();
            wrong.extend(labels.into_iter().filter(|why| wrong.is_empty() && matches!(why, Wrong::NotOnSymbol { .. })).collect::<Vec<_>>());
            wrong
        };
        let wrong = self.whole().map(wrong).unwrap_or_default();
        let whose: Vec<usize> = wrong.iter().map(|why| self.whose(why)).collect();
        for (i, function) in self.functions.iter_mut().enumerate() {
            let own = wrong.iter().zip(&whose).filter(|(_, of)| **of == i).map(|(why, _)| why.clone());
            let own = own.map(|why| if let Wrong::InAlso { why, .. } = why { *why } else { why }).collect();
            if let Some(draft) = function.drafts.get_mut(&function.is) {
                draft.check(of.clone(), own);
            }
        }
    }

    /// The function that `why` is about, by its place.
    fn whose(&self, why: &Wrong) -> usize {
        let first = |is_it: &dyn Fn(&Function) -> bool| self.functions.iter().position(is_it).unwrap_or_default();
        match why {
            Wrong::InAlso { place, .. } => place + 1,
            Wrong::OfDevice { why, .. } => self.whose(why),
            Wrong::NoPoint { point, .. } | Wrong::NotOnSymbol { point, .. } => first(&|f| f.draft().is_some_and(|d| d.has_point(point))),
            Wrong::NotMade(is) => first(&|f| f.is.word() == *is),
            _ => 0,
        }
    }

    /// The form as it is used. `None` while something is wrong with it.
    fn made(&self) -> Option<GivenKind> {
        let is_right = self.functions.iter().all(|f| f.draft().is_some_and(|d| d.wrong.is_empty()));
        self.whole().filter(|_| is_right)
    }
}

/// What is in another device most often: that comes first.
const OFTEN: [FunctionKind; 6] =
    [FunctionKind::ShuntRelease, FunctionKind::UndervoltageRelease, FunctionKind::Lamp, FunctionKind::Timer, FunctionKind::Relay, FunctionKind::Load];

/// What a device that is `main` can be beside that, the likeliest first, with the points and the contacts of that alone. A release only where there is a breaker to trip.
fn further(main: FunctionKind) -> Vec<FunctionKind> {
    let is_refused = |also: &FunctionKind| {
        let of = || Of::Device("".into());
        let form = GivenKind { also: vec![GivenKind::new(of(), *also)], ..GivenKind::new(of(), main) };
        form.wrong().iter().any(|w| matches!(w, Wrong::InAlso { why, .. } if matches!(**why, Wrong::NoBreaker(_))))
    };
    let rest = FunctionKind::ALL.iter().filter(|is| !OFTEN.contains(is));
    OFTEN.iter().chain(rest).copied().filter(|also| !is_refused(also)).collect()
}

/// What a person did in the form.
#[derive(Default)]
struct Did {
    pick: Option<FunctionKind>,
    changed: bool,
    /// Another function is wanted.
    add: bool,
    /// The function at this place is not.
    off: Option<usize>,
}

impl App {
    /// Whether a kind can be given to `device`: to none that is known from its slot.
    pub(super) fn can_give(&mut self, device: DeviceId) -> bool {
        self.drawn().is_some_and(|reading| reading.drawn.asked(device).is_some())
    }

    /// Opens the form for `device`, with what is given for it already.
    pub(crate) fn open_kind(&mut self, device: DeviceId) {
        let Some(reading) = self.drawn() else { return };
        let Some(asked) = reading.drawn.asked(device) else { return };
        let own = self.simulation_view().setup.kinds;
        let script = self.simulation.script.script();
        let all = kinds_over(&own, &script.setup.kinds);
        let given = reading.drawn.given_to(device, &all).cloned();
        let of_test = given.as_ref().filter(|g| !own.contains(g)).map(|_| script.test.clone());
        let given = given.or_else(|| asked.stored());
        self.simulation.giving = Giving::new(&reading.drawn, asked, given, of_test).map(Box::new);
    }

    /// The form, while it is open.
    pub(super) fn give_a_kind(&mut self, ctx: &egui::Context) {
        let Some(mut giving) = self.simulation.giving.take() else { return };
        let room = ctx.content_rect().size();
        let width = WIDE.min(room.x - 2.0 * space::XXL);
        let high = (room.y - AROUND).clamp(LEAST_HIGH, HIGH);
        let is_testing = self.simulation.now.is_testing || self.simulation.manage.batch.is_some();
        let waits =
            if is_testing { Some(tr!("simulation.script.is_running")) } else { giving.made().is_none().then(|| tr!("simulation.kind.not_right")) };
        let name = if giving.of_test.is_some() { tr!("simulation.kind.take_over") } else { tr!("simulation.line.use") };
        let shown = Dialog::new(egui::Id::unique(DIALOG), &tr!("simulation.kind.title", name = giving.asked.name.clone()), DIALOG).width(width).show(
            ctx,
            |ui| giving.body(ui, vec2(width, high)),
            |ui| {
                let used = action(ui, name, Kind::Primary, USE, waits).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.simulation.kind.cancel", None).clicked();
                (used, cancel)
            },
        );
        match shown.footer {
            (true, _) => {
                if let Some(made) = giving.made() {
                    self.use_kind(made, &giving.asked);
                    return;
                }
            }
            (false, true) => return,
            (false, false) if shown.closed => return,
            (false, false) => {}
        }
        let did = shown.body;
        let is_other = did.pick.is_some() || did.changed || did.add || did.off.is_some();
        if let Some(reading) = is_other.then(|| self.drawn()).flatten() {
            let drawn = &reading.drawn;
            match (did.pick, did.off) {
                (_, Some(function)) => giving.take_off(drawn, function),
                (Some(is), None) => giving.pick(drawn, is),
                (None, None) if did.add => giving.add(drawn),
                (None, None) => giving.check(drawn),
            }
        }
        self.simulation.giving = Some(giving);
    }

    /// Stores `made` with its symbol, or keeps it with the settings when it is for one device, in place of what was said there for the same.
    /// The trial begins again.
    fn use_kind(&mut self, made: GivenKind, asked: &Asked) {
        let mut setup = self.simulation_view().setup;
        let own = Of::Device(asked.held());
        // What this one device was given would be heard before what its symbol is given now.
        setup.kinds.retain(|k| !k.of.is(&made.of) && !(matches!(made.of, Of::Symbol(_)) && k.of.is(&own)));
        let Of::Symbol(name) = &made.of else {
            setup.kinds.push(made);
            self.use_settings(setup);
            return;
        };
        let is_new = asked.stored().as_ref() != Some(&made);
        let params = GivekindParams { symbol: Some(name.clone()), kind: Some(GivenForm::of(&made)), ..GivekindParams::default() };
        let (is_on, is_running) = (self.simulation.is_on, self.simulation.now.is_running);
        if is_on {
            // The project does not change while it is tried.
            self.stop_simulation();
        }
        let refused = if is_new { self.run_typed::<Givekind>(&params) } else { None };
        match refused {
            Some(why) => self.refuse(crate::text::label(Givekind::TITLE), why, None),
            None => self.set_settings(setup),
        }
        if is_on {
            self.start_simulation(is_running);
        }
    }

    /// Changes the settings, and begins the trial again where there is one.
    pub(super) fn use_settings(&mut self, setup: Setup) {
        self.set_settings(setup);
        if self.simulation.is_on {
            let is_running = self.simulation.now.is_running;
            self.start_simulation(is_running);
        }
    }
}

impl Giving {
    /// The three columns: what it can be, what that needs, and the symbol, which a narrow window has under the fields.
    fn body(&mut self, ui: &mut egui::Ui, room: egui::Vec2) -> Did {
        let (rect, _) = ui.allocate_exact_size(room, egui::Sense::hover());
        let column = |left: f32, width: f32| Rect::from_min_size(pos2(left, rect.top()), vec2(width, rect.height()));
        let is_three = room.x >= THREE_FROM;
        let kinds = column(rect.left(), if is_three { KINDS_W } else { KINDS_LEAST_W });
        let symbol = column(rect.right() - SYMBOL_W, SYMBOL_W);
        let fields_end = if is_three { symbol.left() - space::XL } else { rect.right() };
        let fields = Rect::from_x_y_ranges(kinds.right() + space::XL..=fields_end, rect.y_range());
        let mut did = Did::default();
        // Beside each other, and the buttons stay under all three.
        let inside = |ui: &mut egui::Ui, rect: Rect, id: &str| {
            let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
            ui.set_clip_rect(rect.expand(space::XXS));
            ui
        };
        did.pick = self.kinds(&mut inside(ui, kinds, "ecad.simulation.kind.kinds"));
        self.fields(&mut inside(ui, fields, "ecad.simulation.kind.fields"), !is_three, &mut did);
        let shown = self.functions.get(self.open).and_then(Function::draft);
        if let Some(draft) = shown.filter(|_| is_three) {
            shown::show(&mut inside(ui, symbol, "ecad.simulation.kind.symbol"), &self.asked, &draft.form, &mut self.stands);
        }
        did
    }

    fn kinds(&self, ui: &mut egui::Ui) -> Option<FunctionKind> {
        let mut picked = None;
        let is_now = self.functions.get(self.open)?.is;
        let kinds = if self.open == 0 { self.asked.can_be.clone() } else { self.kinds_beside() };
        prim::heading(ui, if self.open == 0 { tr!("simulation.kind.what") } else { tr!("simulation.kind.what_too") });
        ui.add_space(space::XS);
        ui.spacing_mut().item_spacing.y = 0.0;
        paging::list(ui, egui::Id::unique(DIALOG).with(("kinds", self.open > 0)), kinds.len(), KIND_H, None, |ui, i| {
            let Some(is) = kinds.get(i).copied() else { return };
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), KIND_H));
            // The line under the name is its as well.
            let line = ui.interact(row, ui.scope_id().with(("kind", i)), egui::Sense::click());
            let name = Radio::new(is == is_now, words::kind(is)).show(ui);
            // Close under its name, so that the two are read as one.
            let under = Rect::from_min_max(row.min + vec2(size::ICON + space::S, DOES_Y), row.max);
            let ink = ecad_widgets::color(ecad_widgets::SHELL.text_3);
            let does = ecad_widgets::table::cells::fitted(ui, words::does(is), ui_type::SMALL, ink, under.width());
            ui.painter().galley(under.min, does, ink);
            if (line.clicked() || name.clicked()) && is != is_now {
                picked = Some(is);
            }
        });
        picked
    }

    /// The functions as tabs, with the ways to add one and to take off the one that is shown.
    fn tabs(&mut self, ui: &mut egui::Ui, did: &mut Did) {
        ui.add_space(space::XS);
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.spacing_mut().item_spacing.x = space::S;
            if self.functions.len() > 1 {
                let names: Vec<&str> = self.functions.iter().map(|f| words::kind(f.is)).collect();
                let mut at = self.open;
                Segmented::new(&mut at, &names).name(TABS).show(ui);
                if at != self.open {
                    (self.open, self.stands) = (at, 0);
                }
            }
            if ui.add(Button::new(tr!("simulation.kind.add_function")).small()).on_hover_text(tr!("simulation.kind.add_function_how")).clicked() {
                did.add = true;
            }
            if self.open > 0 && ui.add(IconButton::new(Icon::Close, tr!("simulation.kind.take_function"))).clicked() {
                did.off = Some(self.open);
            }
        });
        // One that is not shown keeps Use waiting too.
        for function in self.functions.iter().enumerate().filter(|(i, _)| *i != self.open).map(|(_, f)| f) {
            if function.draft().is_some_and(|d| !d.wrong.is_empty()) {
                prim::note(ui, &tr!("simulation.kind.wrong_there", kind = words::kind(function.is)), Tone::Error);
            }
        }
    }

    /// The fields, with the symbol under them where it has no column.
    fn fields(&mut self, ui: &mut egui::Ui, with_symbol: bool, did: &mut Did) {
        ui.spacing_mut().item_spacing.y = space::XXS;
        prim::heading(ui, &format!("{}  {}", self.asked.name, self.asked.words));
        let for_all = self.asked.symbol.as_ref().map(|(_, count)| tr!("simulation.kind.for_all", count = count.to_string()));
        prim::property_row(ui, tr!("workspace.detail.for"), |ui| {
            let only = tr!("simulation.kind.for_one", name = self.asked.name.clone());
            let Some(for_all) = &for_all else {
                prim::body(ui, &only, false);
                return;
            };
            let mut at = usize::from(!self.for_all);
            Segmented::new(&mut at, &[for_all, &only]).name("ecad.simulation.kind.for").show(ui);
            did.changed |= self.for_all != (at == 0);
            self.for_all = at == 0;
        });
        prim::body(
            ui,
            if self.for_all && for_all.is_some() { tr!("simulation.kind.kept_in_symbol") } else { tr!("simulation.kind.kept_here") },
            true,
        );
        self.tabs(ui, did);
        let is_further = self.open > 0;
        let Some(function) = self.functions.get_mut(self.open) else { return };
        let Some(draft) = function.drafts.get_mut(&function.is) else { return };
        if let Some(test) = &self.of_test {
            prim::note(ui, &tr!("simulation.kind.of_test", test = super::manage::named(test).to_string()), Tone::Warning);
        }
        if draft.is_guess() {
            ui.horizontal(|ui| {
                form::guess(ui);
                prim::body(ui, tr!("simulation.kind.filled_in"), false);
            });
        }
        if self.asked.unnamed > 0 && !is_further {
            prim::note(ui, &tr!("simulation.kind.unnamed", n = self.asked.unnamed), Tone::Warning);
        }
        if let Some(why) = draft.wrong_at(None) {
            prim::note(ui, why, Tone::Error);
        }
        ui.add_space(space::S);
        let room = ui.available_rect_before_wrap();
        let labels = &self.asked.labels;
        let mut changed = false;
        crate::inspector::in_scroll(ui, room, "ecad.simulation.kind.form", |ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            // Each function has fields of its own.
            changed = ui.push_id(self.open, |ui| draft.show(ui, labels)).inner;
            if with_symbol {
                ui.add_space(space::M);
                shown::show(ui, &self.asked, &draft.form, &mut self.stands);
            }
        });
        function.is_proposed &= !changed;
        did.changed |= changed;
    }
}
