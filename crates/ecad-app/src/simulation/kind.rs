//! **Give it a kind…**: what a device does in a circuit, said by a person where the drawing does not say it.
//!
//! # Semantics
//! - The form has the symbol with its points, the kinds the device can be, the likeliest first, and what the one that is picked needs
//!   ([`draft`], [`form`]). It is filled in from the marks of the points; what is a guess has its mark until a person changes it.
//! - It is held against the drawing after every change. What is wrong is said at its field, and **Use** waits until nothing is.
//! - It holds for every device drawn with the symbol, or for one, which comes before the symbol's.
//! - Its contacts are tried beside it ([`shown`]), without the circuit.
//! - **Use** puts it with the settings of the project ([`super::lists::View`]), the window's own state, and begins the trial again where
//!   there is one. One that a test brings is shown as the test's until it is taken over into the settings.

mod draft;
mod form;
mod shown;
pub(crate) mod words;

use std::collections::BTreeMap;

use ecad_electrical::circuits::simulation::setup::Setup;
use ecad_electrical::circuits::simulation::setup::kinds::{GivenKind, KindName, Of};
use ecad_engine::simulation::drawn::Drawn;
use ecad_engine::simulation::given::Asked;
use ecad_model::DeviceId;
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::paging;
use ecad_widgets::prim::{self, Kind, Radio, Segmented, Tone};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use super::kinds_over;
use crate::shell::app::App;
use draft::Draft;

/// The dialog's stable id, and its buttons'.
const DIALOG: &str = "ecad.simulation.kind";
const USE: &str = "ecad.simulation.kind.use";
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

/// The form while it is open.
pub(crate) struct Giving {
    asked: Asked,
    is: KindName,
    /// What was filled in for each kind that was looked at.
    drafts: BTreeMap<KindName, Draft>,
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
        let mut giving = Giving { asked, is, drafts: BTreeMap::new(), for_all, stands: 0, of_test };
        if let Some(given) = given {
            giving.drafts.insert(is, Draft::new(given, false));
        }
        giving.pick(drawn, is);
        Some(giving)
    }

    /// Shows the fields of kind `is`, as they were left or filled in from the marks.
    fn pick(&mut self, drawn: &Drawn, is: KindName) {
        (self.is, self.stands) = (is, 0);
        let asked = &self.asked;
        self.drafts.entry(is).or_insert_with(|| Draft::new(drawn.first_form(asked, is), true));
        self.check(drawn);
    }

    /// What it is given for.
    fn of(&self) -> Of {
        match &self.asked.symbol {
            Some((name, _)) if self.for_all => Of::Symbol(name.clone()),
            Some(_) | None => Of::Device(self.asked.name.clone()),
        }
    }

    fn check(&mut self, drawn: &Drawn) {
        let of = self.of();
        if let Some(draft) = self.drafts.get_mut(&self.is) {
            draft.check(drawn, of);
        }
    }

    fn draft(&self) -> Option<&Draft> {
        self.drafts.get(&self.is)
    }

    /// The form as it is used. `None` while something is wrong with it.
    fn made(&self) -> Option<GivenKind> {
        self.draft().filter(|d| d.wrong.is_empty()).map(|d| d.clean(self.of()))
    }
}

/// What a person did in the form.
#[derive(Default)]
struct Did {
    pick: Option<KindName>,
    changed: bool,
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
        if (did.pick.is_some() || did.changed)
            && let Some(reading) = self.drawn()
        {
            match did.pick {
                Some(is) => giving.pick(&reading.drawn, is),
                None => giving.check(&reading.drawn),
            }
        }
        self.simulation.giving = Some(giving);
    }

    /// Keeps `made` with the settings, in place of what was said there for the same, and begins the trial again.
    fn use_kind(&mut self, made: GivenKind, asked: &Asked) {
        let mut setup = self.simulation_view().setup;
        let own = Of::Device(asked.name.clone());
        // What this one device was given would be heard before what its symbol is given now.
        setup.kinds.retain(|k| !is_same(&k.of, &made.of) && !(matches!(made.of, Of::Symbol(_)) && is_same(&k.of, &own)));
        setup.kinds.push(made);
        self.use_settings(setup);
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

/// Whether two are the same symbol or the same device: capitals and the spaces around a name do not count.
pub(super) fn is_same(a: &Of, b: &Of) -> bool {
    let same = |a: &str, b: &str| a.trim().to_lowercase() == b.trim().to_lowercase();
    match (a, b) {
        (Of::Symbol(a), Of::Symbol(b)) | (Of::Device(a), Of::Device(b)) => same(a, b),
        (Of::Symbol(_), Of::Device(_)) | (Of::Device(_), Of::Symbol(_)) => false,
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
        did.changed = self.fields(&mut inside(ui, fields, "ecad.simulation.kind.fields"), !is_three);
        if let Some(draft) = self.drafts.get(&self.is).filter(|_| is_three) {
            shown::show(&mut inside(ui, symbol, "ecad.simulation.kind.symbol"), &self.asked, &draft.form, &mut self.stands);
        }
        did
    }

    fn kinds(&self, ui: &mut egui::Ui) -> Option<KindName> {
        let mut picked = None;
        prim::heading(ui, tr!("simulation.kind.what"));
        ui.add_space(space::XS);
        ui.spacing_mut().item_spacing.y = 0.0;
        paging::list(ui, egui::Id::unique(DIALOG).with("kinds"), self.asked.can_be.len(), KIND_H, None, |ui, i| {
            let Some(is) = self.asked.can_be.get(i).copied() else { return };
            let row = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), KIND_H));
            // The line under the name is its as well.
            let line = ui.interact(row, ui.scope_id().with(("kind", i)), egui::Sense::click());
            let name = Radio::new(is == self.is, words::kind(is)).show(ui);
            // Close under its name, so that the two are read as one.
            let under = Rect::from_min_max(row.min + vec2(size::ICON + space::S, DOES_Y), row.max);
            let ink = ecad_widgets::color(ecad_widgets::SHELL.text_3);
            let does = ecad_widgets::table::cells::fitted(ui, words::does(is), ui_type::SMALL, ink, under.width());
            ui.painter().galley(under.min, does, ink);
            if (line.clicked() || name.clicked()) && is != self.is {
                picked = Some(is);
            }
        });
        picked
    }

    /// The fields, with the symbol under them where it has no column. Whether something changed.
    fn fields(&mut self, ui: &mut egui::Ui, with_symbol: bool) -> bool {
        let mut changed = false;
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
            changed |= self.for_all != (at == 0);
            self.for_all = at == 0;
        });
        let Some(draft) = self.drafts.get_mut(&self.is) else { return changed };
        if let Some(test) = &self.of_test {
            prim::note(ui, &tr!("simulation.kind.of_test", test = super::manage::named(test).to_string()), Tone::Warning);
        }
        if draft.is_guess() {
            ui.horizontal(|ui| {
                form::guess(ui);
                prim::body(ui, tr!("simulation.kind.filled_in"), false);
            });
        }
        if self.asked.unnamed > 0 {
            prim::note(ui, &tr!("simulation.kind.unnamed", n = self.asked.unnamed), Tone::Warning);
        }
        if let Some(why) = draft.wrong_at(None) {
            prim::note(ui, why, Tone::Error);
        }
        ui.add_space(space::S);
        let room = ui.available_rect_before_wrap();
        let labels = &self.asked.labels;
        crate::inspector::in_scroll(ui, room, "ecad.simulation.kind.form", |ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            changed |= draft.show(ui, labels);
            if with_symbol {
                ui.add_space(space::M);
                shown::show(ui, &self.asked, &draft.form, &mut self.stands);
            }
        });
        changed
    }
}
