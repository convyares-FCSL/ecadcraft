//! The results of the tests as pages to print: a summary, then each test on pages of its own.
//!
//! # Semantics
//! - The pages are drawn by the means of the report pages ([`crate::pages`]): the frame and the title block of the project's report pages, their text
//!   styles and their language. The sheet is always A4 upright, or Letter ([`generated::upright_sheet`]). The file is written by
//!   [`crate::export::pdf`].
//! - **They are no pages of the project.** Nothing here is stored, released or in an output set; their numbers are their own.
//! - **Everything is black.** A mark has words beside it, and one that failed a heavy frame.
//! - **Only a result of what is there now counts** ([`Standing`]). A test that did not run, or ran before something was changed, is marked so and
//!   counted by itself, never as passed.
//! - What goes in is chosen by whoever shows it ([`Report`]). The summary names the tests that are not in it.
//! - They are filled when they are made ([`Project::report_pages`]); each is drawn when it is asked for.

mod graph;
mod places;
mod sheets;
mod summary;
mod test;

use std::rc::Rc;
use std::sync::Arc;

use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Drawing, EntityKind, EntityStore, PictureFiles};
use ecad_electrical::checks::Sentence;
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::pages::generated;
use ecad_model::document::book::Book;
use ecad_model::document::sheet::{paper_for, unit_scale};
use ecad_model::{Document, PageId, Pt};
use ecad_simulation::printed::{named, not_kept};
use ecad_simulation::script::{Outcome, Script};
use ecad_simulation::setup::Setup;

use super::beside::Beside;
use super::drawn::Drawn;
use super::results::{Ran, Since};
use crate::ProjectError;
use crate::export::pdf::{self, Look};
use crate::export::printbook::{OnPaper, Scale, Sheet};
use crate::pages::frame::{self, FrameInput, Part};
use crate::project::{Project, base_drawing};
use places::Places;
use sheets::Sheets;
use test::TestPages;

/// How a test stands on the pages.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    Passed,
    Failed,
    /// It ran before this was changed.
    Outdated {
        since: Since,
        passed: bool,
    },
    /// With all that is in its way. None: nobody ran it yet.
    NotRun {
        why: Vec<Sentence>,
    },
    /// It is run before the file is written: its page is shown without a result.
    RunsFirst,
}

/// A test that goes in.
#[derive(Debug, Clone, PartialEq)]
pub struct Entered {
    /// As it ran, or as it is where it did not.
    script: Script,
    stands: Standing,
    /// The run it was in, and its place there.
    ran: Option<(Arc<Ran>, usize)>,
}

impl Entered {
    /// `script` as it is now, that `stands` so and was in the run `ran` at that place. One that is said to have run and of which nothing is kept
    /// any more has no result.
    pub fn new(script: &Script, stands: Standing, ran: Option<(Arc<Ran>, usize)>) -> Entered {
        let has_run = matches!(stands, Standing::Passed | Standing::Failed | Standing::Outdated { .. });
        let ran = ran.filter(|(ran, place)| has_run && ran.came.tests().get(*place).is_some());
        let stands = if has_run && ran.is_none() { Standing::NotRun { why: vec![not_kept()] } } else { stands };
        let as_ran = ran.as_ref().and_then(|(ran, place)| ran.beside.get(*place)?.script());
        // A name is no part of what a test does: it is called as it is called now.
        let script = as_ran.map_or_else(|| script.clone(), |as_ran| Script { test: script.test.clone(), notes: script.notes.clone(), ..as_ran });
        Entered { script, stands, ran }
    }

    pub fn stands(&self) -> &Standing {
        &self.stands
    }

    fn ran(&self) -> Option<&(Arc<Ran>, usize)> {
        self.ran.as_ref()
    }

    fn outcome(&self) -> Option<&Outcome> {
        let (ran, place) = self.ran()?;
        ran.came.tests().get(*place)
    }

    fn beside(&self) -> Option<&Beside> {
        let (ran, place) = self.ran()?;
        ran.beside.get(*place)
    }

    fn setup(&self) -> Setup {
        self.script.setup.clone()
    }

    /// The step that failed, counted from 1.
    fn failed_at(&self) -> Option<usize> {
        let failed = self.outcome()?.steps.iter().position(|step| step.ok == Some(false))?;
        Some(failed.checked_rem(self.script.steps.len())? + 1)
    }
}

/// What goes onto the pages.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    pub tests: Vec<Entered>,
    /// When the run was that all of it is of, in milliseconds since 1970. `None`: each test is as its own last run left it.
    pub ran_ms: Option<u64>,
    /// The names of the tests of the project, or of that run, that are not in it.
    pub left_out: Vec<String>,
    /// How every test begins.
    pub settings: Setup,
    /// When it is made, in milliseconds since 1970.
    pub made_ms: u64,
    /// With the graph of each test that has one.
    pub graphs: bool,
    /// With a place to sign.
    pub sign: bool,
}

/// How many tests stand how.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counted {
    pub passed: usize,
    pub failed: usize,
    /// Not run, or before a change.
    pub not_proven: usize,
}

impl Report {
    pub fn counted(&self) -> Counted {
        let mut out = Counted::default();
        for test in &self.tests {
            match test.stands {
                Standing::Passed => out.passed += 1,
                Standing::Failed => out.failed += 1,
                Standing::Outdated { .. } | Standing::NotRun { .. } | Standing::RunsFirst => out.not_proven += 1,
            }
        }
        out
    }
}

/// The mark of a result that does not count any more.
fn old(since: Since) -> &'static str {
    match since {
        Since::Drawing => "OLD DRAWING",
        Since::Test => "OLD TEST",
        Since::Settings => "OLD SETTINGS",
    }
}

/// How it went then, and what was changed.
fn old_result(lang: Language, since: Since, passed: bool, day: &str) -> String {
    let sentence = match (since, passed) {
        (Since::Drawing, true) => Sentence::new("passed on {day}, before the drawing was changed"),
        (Since::Drawing, false) => Sentence::new("failed on {day}, before the drawing was changed"),
        (Since::Test, true) => Sentence::new("passed on {day}, before the test was changed"),
        (Since::Test, false) => Sentence::new("failed on {day}, before the test was changed"),
        (Since::Settings, true) => Sentence::new("passed on {day}, before the settings were changed"),
        (Since::Settings, false) => Sentence::new("failed on {day}, before the settings were changed"),
    };
    lang.said(&sentence.with("day", day))
}

/// A time, here, as [`ecad_simulation::printed::day`] takes it.
fn moment(when_ms: u64) -> String {
    crate::history::full_time(Some(when_ms))
}

/// The pages, filled.
pub struct Pages {
    doc: Arc<Document>,
    input: FrameInput,
    pictures: PictureFiles,
    pages: Vec<Page>,
    /// The place of the first page of each test.
    begins: Vec<usize>,
}

struct Page {
    /// Of its bookmark.
    title: String,
    parts: Vec<Part>,
}

impl Project {
    /// `report` as pages. `drawn`: the drawing as it is now, read with the settings.
    pub fn report_pages(&self, report: &Report, drawn: &Drawn) -> Pages {
        // The width of a text is that of the font it is drawn in.
        crate::styles::draw::register_sheet_font();
        let doc = self.ledger.shared();
        let lang = Language::of(&doc);
        let own = generated::first_report_page(&doc);
        // No page has this id.
        let page = own.unwrap_or(PageId(0));
        let mut input = FrameInput::of(&doc, page, Book::of(&doc)).on_sheet(&doc, page, generated::upright_sheet(&doc, page));
        // Nobody refers to a zone of these.
        input.draw.zones = false;
        input = input.as_of(&doc, page, self.as_of());
        // Of the report page it is like: none of these pages.
        (input.watermark, input.next_page) = (None, None);
        input.clouds.clear();
        input.function.clear();
        input.location.clear();
        input.user.values_mut().for_each(String::clear);
        input.page_title = lang.say("Simulation test report").to_string();
        let pictures = self.images_for(&doc, own.as_slice());

        let mut places = Places::new(self, drawn);
        let all = report.tests.len();
        let mut tests: Vec<Vec<Page>> = Vec::new();
        for (i, of) in report.tests.iter().enumerate() {
            let mut fill = |known| TestPages::new(Sheets::new(&doc, &input), (&doc, drawn), (of, report), [i + 1, all], known).fill(&mut places);
            let (mut own, ends) = fill((1, Vec::new()));
            if own.count() > 1 {
                // Again, with what is known now of its pages.
                (own, _) = fill((own.count(), ends));
            }
            let own = own.into_pages();
            let title = format!("{}. {}", i + 1, named(lang, &of.script.test));
            tests.push(own.into_iter().map(|page| Page { title: title.clone(), parts: page.out }).collect());
        }
        let first = summary::fill(Sheets::new(&doc, &input), (&doc, &input), report, &vec![0; all], drawn).count();
        let begins = tests.iter().scan(first + 1, |next, own| {
            let begin = *next;
            *next += own.len();
            Some(begin)
        });
        let begins: Vec<usize> = begins.collect();
        let summary = summary::fill(Sheets::new(&doc, &input), (&doc, &input), report, &begins, drawn).into_pages();
        let title = lang.say("Summary").to_string();
        let summary = summary.into_iter().map(|page| Page { title: title.clone(), parts: page.out });
        let pages: Vec<Page> = summary.chain(tests.into_iter().flatten()).collect();
        let begins = begins.into_iter().map(|page| page - 1).collect();
        Pages { doc, input, pictures, pages, begins }
    }
}

impl Pages {
    /// How many there are.
    pub fn count(&self) -> usize {
        self.pages.len()
    }

    /// The place of the first page of each test, in their order, counted from 0.
    pub fn begins(&self) -> &[usize] {
        &self.begins
    }

    /// How many units of the drawings a millimetre is.
    pub fn unit(&self) -> f64 {
        unit_scale(self.input.unit)
    }

    /// How wide and how high one is, in millimetres.
    pub fn size(&self) -> [f64; 2] {
        [f64::from(self.input.sheet.width), f64::from(self.input.sheet.height)]
    }

    /// What the page at `place` says but for its frame and its title block, a text on a line: for whoever cannot see it.
    pub fn words(&self, place: usize) -> String {
        let text = |part: &Part| if let EntityKind::Text(text) = &part.kind { Some(text.value.clone()) } else { None };
        let parts = self.pages.get(place).map(|page| page.parts.as_slice()).unwrap_or_default();
        parts.iter().filter_map(text).collect::<Vec<_>>().join("\n")
    }

    /// The one at `place`, counted from 0, with its frame, in black.
    pub fn drawing(&self, place: usize) -> Drawing {
        let mut d = Drawing { picture_files: self.pictures.clone(), ..base_drawing() };
        sheets::install(&mut d, &self.doc);
        for layer in [frame::layer(), ecad_canvas::doc::Layer::new(generated::LAYER)] {
            if d.layer(&layer.name).is_none() {
                d.layers.push(layer);
            }
        }
        let mut input = self.input.clone();
        input.page = (place + 1).to_string();
        input.next = if place + 1 < self.pages.len() { (place + 2).to_string() } else { "-".to_string() };
        input.total = self.pages.len().to_string();
        let own = self.pages.get(place).map(|page| page.parts.as_slice()).unwrap_or_default();
        let mut store = EntityStore::new();
        for part in frame::parts(&input).iter().chain(own) {
            let mut e = frame::entity(part, d.new_handle());
            e.common.color = Color::Index(7);
            crate::styles::draw::printable(&d, &mut e);
            store.push(e);
        }
        d.model = store;
        d
    }

    /// All of them as a PDF.
    ///
    /// # Errors
    /// The PDF writer's.
    pub fn pdf(&self) -> Result<Vec<u8>, ProjectError> {
        self.write(true)
    }

    /// [`Pages::pdf`], and whether what is on a page is made smaller: a reader of the file as text wants it plain.
    ///
    /// # Errors
    /// The PDF writer's.
    pub fn write(&self, compress: bool) -> Result<Vec<u8>, ProjectError> {
        let k = self.unit();
        let [wide, high] = self.size();
        let (paper, exact, landscape) = paper_for(wide, high);
        let sheet = |(i, page): (usize, &Page)| {
            let sheet = Sheet {
                // A page of this file and of no project.
                page: PageId(i as u128),
                index: 0,
                lo: Pt::new(0.0, 0.0),
                hi: Pt::new(wide * k, high * k),
                paper,
                landscape,
                exact,
                mm: 1.0 / k,
                scale: 1.0 / k,
                number: (i + 1).to_string(),
                title: page.title.clone(),
                folders: Vec::new(),
                links: Vec::new(),
                watermark: None,
            };
            sheet.on(OnPaper { paper: None, scale: if exact { Scale::True } else { Scale::Fit } })
        };
        let sheets: Vec<Sheet> = self.pages.iter().enumerate().map(sheet).collect();
        let look = Look { mono: true, lineweights: true, grey_pictures: true, compress };
        pdf::write(&sheets, look, &mut |page, _| {
            let own = sheets.iter().filter(|sheet| sheet.page == page).cloned().collect();
            Ok(Rc::new(pdf::Drawn::new(self.drawing(usize::try_from(page.0).unwrap_or_default()), own)))
        })
    }
}
