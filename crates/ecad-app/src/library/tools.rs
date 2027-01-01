//! The symbol builder on the ribbon: its tools, Save, Save as new and Close stand in Library's Symbols tab while a symbol is
//! open, by the side that is shown. Each button does what the builder's keys and panel do, and says why it can't.

use ecad_text_macros::tr;

use super::builder::Builder;
use super::draft::Source;
use super::sides::Side;
use super::smart::{self, Repeat};
use super::works::{self, Is};
use crate::commands::ribbon::{self, BuilderRun, Group};
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;

impl Builder {
    /// The groups on the ribbon for the side shown.
    pub(crate) fn ribbon(&self) -> &'static [Group] {
        match self.side {
            Side::Symbol => ribbon::SYMBOL_SIDE,
            Side::Panel => ribbon::PANEL_SIDE,
            Side::Works => ribbon::WORKS_SIDE,
        }
    }

    /// Whether `run` can be done now, and why not.
    pub(crate) fn run_enabled(&self, run: BuilderRun) -> Result<(), Greyed> {
        let shape = &self.draft.shape;
        let positions = shape.works.positions.len();
        let why: Option<String> = match run {
            BuilderRun::Save => self.info.not_to_save(&self.draft),
            BuilderRun::SaveAsNew if !matches!(self.draft.source, Source::Edit { .. }) => Some(tr!("library.ribbon.only_an_edit").into()),
            BuilderRun::SaveAsNew => self.info.not_to_save(&self.draft),
            BuilderRun::Close | BuilderRun::Pick => None,
            BuilderRun::Contacts | BuilderRun::Repeat if self.draft.fixed_drawing() => {
                Some(tr!("library.builder.a_promoted_drawing_keeps_its_shapes").into())
            }
            BuilderRun::Contacts => shape.contacts.is_some().then(|| tr!("library.ribbon.has_contacts").into()),
            BuilderRun::Repeat if shape.repeat.is_some() => Some(tr!("library.ribbon.has_repeat").into()),
            BuilderRun::Repeat => (shape.graphics.is_empty() && shape.points.is_empty()).then(|| tr!("library.smart.draw_first").into()),
            BuilderRun::AddPosition | BuilderRun::TakePosition if shape.works.is != Some(Is::Switch) => {
                Some(tr!("library.ribbon.not_a_switch").into())
            }
            BuilderRun::AddPosition => (positions >= works::MOST_POSITIONS).then(|| tr!("library.works.no_more_positions").into()),
            BuilderRun::TakePosition if positions <= 2 => Some(tr!("library.works.two_at_least").into()),
            BuilderRun::TakePosition => (shape.works.rest + 1 == positions).then(|| tr!("library.works.it_is_at_rest_there").into()),
        };
        why.map_or(Ok(()), |why| Err(Greyed::from(why)))
    }

    /// What `run` does beyond its name.
    pub(crate) fn run_does(&self, run: BuilderRun) -> Option<&'static str> {
        match run {
            BuilderRun::Save if !self.draft.shape.offers.is_empty() => Some(tr!("library.ribbon.offers_come_with_it")),
            BuilderRun::Save if matches!(self.draft.source, Source::Edit { .. }) => Some(tr!("library.ribbon.asks_first")),
            BuilderRun::Close if self.draft.changed() => Some(tr!("library.ribbon.close_keeps_the_draft")),
            _ => None,
        }
    }
}

impl App {
    /// Bring the Library level with the window at the start of a frame: its tab, whether the builder is what it shows, and what the
    /// builder reads of the project.
    pub(crate) fn library_sync(&mut self) {
        if self.shell.state.workspace == crate::shell::Workspace::Library {
            self.library_tab_sync();
        }
        self.shell.state.builder = self.symbol_shown().is_some();
        if self.shell.state.builder {
            let info = self.details_info();
            if let Some(b) = self.library.builder.as_mut() {
                b.info = info;
            }
        }
    }

    /// Press one of the builder's buttons.
    pub(crate) fn builder_run(&mut self, run: BuilderRun) {
        let Some(b) = self.library.builder.as_mut() else { return };
        match run {
            BuilderRun::Save => {
                b.refusal = None;
                if let Err(e) = b.draft.accept_all() {
                    b.refusal = Some(e.to_string());
                    return;
                }
                self.builder_save(false);
            }
            BuilderRun::SaveAsNew => self.builder_save(true),
            BuilderRun::Close => {
                let is_changed = b.draft.changed();
                self.keep_draft();
                self.library.back_to_page = false;
                self.close_builder(!is_changed);
            }
            BuilderRun::Pick => {}
            BuilderRun::Contacts => {
                b.draft.step();
                works::add_contacts(&mut b.draft.shape);
            }
            BuilderRun::Repeat => {
                let repeat = Repeat::default();
                b.draft.step();
                b.draft.shape.roles = smart::first_roles(&b.draft.shape, &b.draft.selected, &repeat);
                b.draft.shape.repeat = Some(repeat);
            }
            BuilderRun::AddPosition => {
                b.draft.step();
                works::add_position(&mut b.draft.shape);
            }
            BuilderRun::TakePosition => {
                b.draft.step();
                works::remove_position(&mut b.draft.shape);
            }
        }
    }
}
