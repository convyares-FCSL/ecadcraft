//! The Library workspace in the shell's slots: the main view (browser or builder), the right
//! panel (the selected symbol's details, or the builder's Details) and the drawer's review.

use crate::AppError;
use crate::commands::ribbon::BuilderRun;
use crate::shell::ribbon::Greyed;
use ecad_electrical::defaults::symbols::{Field, project_value};
use ecad_electrical::symbols;
use ecad_model::DefinitionId;
use ecad_text_macros::tr;
use eframe::egui::{self, Rect};

use crate::library::browser::{self, Listing, Tile};
use crate::library::builder::{self, Act as BuilderAct};
use crate::library::details::{self, Info};
use crate::library::draft::Source;
use crate::library::review;
use crate::library::sides::Side;
use crate::shell::Workspace;
use crate::shell::app::App;
use crate::shell::symbol_library::Offers;
use crate::sketch::Tool;

impl App {
    /// The Library's main view this frame.
    pub(crate) fn library_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        self.library_tab_sync();
        let sheet = ecad_widgets::SHELL.page;
        let writable = self.project_open() && self.writable();
        if self.symbol_shown().is_some()
            && let Some(mut b) = self.library.builder.take()
        {
            let labels = self.read_doc(|doc| b.draft.point_labels(doc)).unwrap_or_else(|| b.draft.point_labels(&ecad_model::Document::default()));
            b.front_tag = (b.side == super::sides::Side::Panel).then(|| {
                self.read_doc(|doc| super::sides::tag_on_front(&b, doc)).unwrap_or_else(|| super::sides::tag_on_front(&b, &Default::default()))
            });
            let acts = crate::shell::in_rect(ui, main, builder::BUILDER, |ui| builder::show(ui, main, &mut b, &labels, sheet, writable));
            self.library.builder = Some(b);
            for a in acts {
                match a {
                    BuilderAct::Back => self.set_workspace(Workspace::Draw),
                    BuilderAct::EditVersion(id) => {
                        let rep = match self.library.builder.as_ref().map(|b| &b.draft.source) {
                            Some(Source::Edit { rep: Some(r), .. }) => Some(*r),
                            _ => None,
                        };
                        let back = self.library.back_to_page;
                        self.close_builder(true);
                        self.library.back_to_page = back;
                        if let Err(e) = self.edit_symbol(id, rep) {
                            self.cad.session.echo(e.to_string());
                        }
                    }
                }
            }
            // What is missing is read at the start of a frame.
            if self.keep_draft() {
                ui.ctx().request_repaint();
            }
            return;
        }
        // The Title blocks tab is the title block editor.
        if self.library.browser.tab == browser::LibraryTab::TitleBlocks {
            self.title_blocks_view(ui, main);
            return;
        }
        // The Parts tab: the parts this project uses.
        if self.library.browser.tab == browser::LibraryTab::Parts {
            self.library_parts_view(ui, main);
            return;
        }
        if self.library.browser.tab == browser::LibraryTab::Libraries {
            self.libraries_view(ui, main);
            return;
        }
        // The Images tab: the pictures the project keeps.
        if self.library.browser.tab == browser::LibraryTab::Images {
            self.library_images_view(ui, main);
            return;
        }
        let key = self.drafts_key();
        let drafts = key.as_deref().map(|k| self.library.drafts.of(k).to_vec()).unwrap_or_default();
        let (shelf, query) = (self.library.libraries.shelf.clone(), self.library.browser.query.clone());
        let listing = match self.project.clone().filter(|p| p.is_attached(&self.cad.session)) {
            Some(p) => p.read(&mut self.cad.session, |p, _| Listing::read(Some(p.ledger.document()), &drafts, &shelf, &query)).unwrap_or_default(),
            None => Listing::read(None, &drafts, &shelf, &query),
        };
        let was = self.library.browser.selected;
        self.library.browser.waits = self.reference_away().then(|| tr!("commands.actions.add_reference").to_string());
        let state = &mut self.shell.state;
        let offers = Offers { favourites: &state.favourites, writable, in_library: true };
        let folded = &mut state.library_folded;
        let acts = crate::shell::in_rect(ui, main, browser::BROWSER, |ui| {
            browser::show(ui, main, &mut self.library.browser, &listing, sheet, &offers, folded)
        });
        self.library.listing = listing;
        // A symbol picked opens Properties on it.
        if self.library.browser.selected.is_some() && self.library.browser.selected != was && self.device_card_on() {
            self.open_inspector();
        }
        self.browser_acts(acts);
    }

    /// The ribbon's tab is the Library's: Libraries, Symbols, Parts, Title blocks or Images (View keeps the last).
    pub(crate) fn library_tab_sync(&mut self) {
        self.library.browser.tab = self.library_tab();
    }

    /// What the Library shows, by the ribbon's tab.
    pub(crate) fn library_tab(&self) -> browser::LibraryTab {
        use crate::shell::Tab;
        match self.shell.state.tab() {
            Tab::Symbols => browser::LibraryTab::Symbols,
            Tab::Parts => browser::LibraryTab::Parts,
            Tab::Images => browser::LibraryTab::Images,
            Tab::Libraries => browser::LibraryTab::Libraries,
            Tab::TitleBlocks => browser::LibraryTab::TitleBlocks,
            _ => self.library.browser.tab,
        }
    }

    /// Why the symbol of `tile` can't go on a page, if it can't.
    fn not_on_a_page(&self, tile: Tile) -> Option<&'static str> {
        let def = self.library.listing.get(tile)?.def.as_ref()?;
        symbols::panel_side::not_on_a_page(def).map(crate::text::label)
    }

    pub(crate) fn browser_acts(&mut self, acts: Vec<browser::Act>) {
        for a in acts {
            let r = match a {
                browser::Act::New(group) => {
                    self.new_symbol_in(group);
                    Ok(())
                }
                browser::Act::Asked(ask, tile) => {
                    self.symbol_menu_act(ask, tile);
                    Ok(())
                }
                browser::Act::Place(t) if let Some(why) = self.not_on_a_page(t) => Err(AppError::refused(why)),
                browser::Act::Place(Tile::Project(l)) => {
                    match self.library.listing.get(Tile::Project(l)).map(|e| e.key.clone()).filter(|k| !k.is_empty()) {
                        Some(k) => self.place_project_symbol(&k),
                        None => self.cad.session.echo(tr!("library.view.that_symbol_has_no_key_to").to_string()),
                    }
                    Ok(())
                }
                browser::Act::Place(Tile::Library(id)) => match self.library_symbol(id) {
                    Some(s) => {
                        self.place_project_symbol(&s.place_key());
                        Ok(())
                    }
                    None => Ok(()),
                },
                // It is changed in the project, once it is there.
                browser::Act::Edit(Tile::Library(_)) => Err(AppError::refused(tr!("libraries.place_it_to_edit"))),
                browser::Act::Place(Tile::Builtin(k)) => {
                    self.go_to_a_drawing_page();
                    self.start_pick(crate::library::search::Pick::Symbol(k))
                }
                browser::Act::Edit(Tile::Project(l)) => {
                    let newest = self.project.clone().and_then(|p| {
                        p.read(&mut self.cad.session, |p, _| symbols::project::newest(p.ledger.document(), l).map(|v| v.id)).ok().flatten()
                    });
                    self.library.back_to_page = false;
                    newest
                        .ok_or_else(|| AppError::from(ecad_electrical::CmdError::NotFound(ecad_model::Noun::Symbol)))
                        .and_then(|id: DefinitionId| self.edit_symbol(id, None))
                }
                browser::Act::Edit(Tile::Builtin(k)) => self.edit_starter(k),
                browser::Act::Resume(n) | browser::Act::Place(Tile::Draft(n)) | browser::Act::Edit(Tile::Draft(n)) => {
                    self.library.back_to_page = false;
                    self.resume_draft(n);
                    Ok(())
                }
                browser::Act::Return => {
                    self.set_workspace(crate::shell::Workspace::Draw);
                    Ok(())
                }
                browser::Act::Forget(n) => {
                    if let Some(k) = self.drafts_key() {
                        self.library.drafts.forget(&k, n);
                    }
                    self.library.browser.selected = None;
                    Ok(())
                }
            };
            if let Err(e) = r {
                self.cad.session.echo(e.to_string());
            }
        }
    }

    /// The Library's right panel in `rect` (no inspector rail; the
    /// selected symbol, or the builder's Details).
    pub(crate) fn library_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let s = ecad_widgets::SHELL;
        ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(s.panel));
        ui.painter().vline(
            rect.left() + 0.5,
            rect.y_range(),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
        let body = rect.shrink2(egui::vec2(ecad_widgets::tokens::space::L, ecad_widgets::tokens::space::L));
        crate::shell::in_rect(ui, body, details::DETAILS, |ui| {
            egui::ScrollArea::vertical().id_salt("library.details.scroll").auto_shrink([false, false]).show(ui, |ui| self.library_right(ui));
        });
    }

    /// The right panel in the Library: the builder's Details, or the selected symbol's.
    pub(crate) fn library_right(&mut self, ui: &mut egui::Ui) {
        self.library_tab_sync();
        match self.library.browser.tab {
            browser::LibraryTab::TitleBlocks => return self.title_blocks_right(ui),
            browser::LibraryTab::Parts => return self.library_parts_right(ui),
            browser::LibraryTab::Libraries => return self.libraries_right(ui),
            browser::LibraryTab::Images => return self.library_images_right(ui),
            browser::LibraryTab::Symbols => {}
        }
        if self.library.builder.is_none() {
            let picked = self.library.browser.selected;
            let pages = picked.and_then(|t| self.read_doc(|doc| browser::pages_without_devices(doc, t))).flatten();
            let acts = browser::details(ui, &self.library.browser, &self.library.listing, pages.as_deref());
            self.browser_acts(acts);
            return;
        }
        let Some(b) = self.library.builder.as_mut() else { return };
        let info = std::mem::take(&mut b.info);
        let standards = details::show(ui, b, &info);
        b.info = info;
        for key in standards {
            let k = self.library.builder.as_ref().map(|b| b.draft.key.trim().to_string()).unwrap_or_default();
            self.open_standard(Some(&format!("symbol.{k}.{key}")));
        }
    }

    /// What the builder reads from the project.
    pub(super) fn details_info(&mut self) -> Info {
        let writable = self.project_open() && self.writable();
        let Some(b) = self.library.builder.as_ref() else { return Info::default() };
        let draft = b.draft.clone();
        let edited: Option<DefinitionId> = match &draft.source {
            Source::Edit { definition, .. } => Some(*definition),
            _ => None,
        };
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            return Info { source: tr!("library.view.no_project_is_open").into(), writable: false, ..Info::default() };
        };
        p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let version = edited.and_then(|id| doc.definitions().get(&id).map(|d| (id, d)));
            let lineage = version.and_then(|(id, d)| symbols::project::Version::of(id, d)).map(|v| v.lineage);
            let missing = draft.missing(doc, lineage);
            let from = draft.from.as_deref().and_then(|f| u128::from_str_radix(f, 16).ok()).map(DefinitionId::from);
            let device_type = version
                .map(|(_, d)| d.device_type.clone())
                .or_else(|| doc.definitions().get(&from?).map(|d| d.device_type.clone()))
                .or_else(|| symbols::catalogue::STARTERS.iter().find(|s| Some(s.id) == from)?.iso_definition().ok().map(|d| d.device_type.clone()));
            let poles = device_type.and_then(|ty| symbols::poles::asked(&ty, &draft.shape.points));
            let mut accepted = draft.clone();
            let missing_after_offers = match accepted.accept_all() {
                Ok(()) => accepted.missing(doc, lineage),
                Err(e) => vec![crate::library::draft::Missing { item: ecad_electrical::symbols::commands::ProblemItem::Other, text: e.to_string() }],
            };
            let key = draft.key.trim().to_string();
            let mut overrides = Vec::new();
            if !key.is_empty() {
                for (name, f) in [("prefix", Field::Prefix), ("description", Field::Description), ("rating", Field::Rating)] {
                    if let Some(v) = project_value(doc, &key, f) {
                        overrides.push((name, v));
                    }
                }
            }
            let versions = lineage.map(|l| {
                symbols::project::versions_of(doc, l)
                    .iter()
                    .rev()
                    .map(|v| tr!("library.view.v_seq_count_placed", seq = v.seq.to_string(), count = (doc.items_using(v.id).len()).to_string()))
                    .collect::<Vec<_>>()
                    .join(" · ")
            });
            let source = match (&draft.source, version) {
                (Source::Edit { builtin: true, .. }, Some((_, d))) => {
                    tr!("library.view.project_from_name_built_in_v1", name = d.name.to_string())
                }
                (Source::Edit { version, .. }, Some((_, d))) => match d.derived_from.as_ref().and_then(symbols::project::starter_of_origin) {
                    Some(s) => tr!("library.view.project_v_version_from_name_built", version = version.to_string(), name = s.name.to_string()),
                    None => tr!("library.view.project_v_version", version = version.to_string()),
                },
                (Source::Make { page_number, .. }, _) => {
                    tr!("library.view.project_new_from_the_drawing_on", page_number = page_number.to_string())
                }
                (Source::Promote { tag, .. }, _) => {
                    tr!("library.view.project_new_from_the_drawing_of", tag = tag.to_string())
                }
                _ => tr!("library.view.project_new").to_string(),
            };
            let letter_words = ecad_electrical::devices::type_letters::words(doc, &draft.prefix).map(str::to_string);
            Info { missing, missing_after_offers, poles, overrides, letter_words, versions, source, writable }
        })
        .unwrap_or_default()
    }

    /// The drawer's body in the Library builder (the review) or for Compare: whether it showed.
    pub(crate) fn library_drawer(&mut self, ui: &mut egui::Ui) -> bool {
        let writable = self.project_open() && self.writable();
        let in_builder = self.symbol_shown().is_some();
        let review = if in_builder { self.library.builder.as_mut().and_then(|b| b.review.as_mut()) } else { None };
        let (acts, compare) = match review {
            Some(r) => (review::show(ui, r, writable), false),
            None => match self.library.compare.as_mut() {
                Some(r) => (review::show(ui, r, writable), true),
                None => return false,
            },
        };
        for a in acts {
            match a {
                review::Act::Save => self.review_save(),
                review::Act::Back => {
                    if let Some(b) = self.library.builder.as_mut() {
                        b.review = None;
                    }
                }
                review::Act::Close => self.library.compare = None,
                review::Act::GoTo(r) => {
                    self.set_workspace(Workspace::Draw);
                    if let Err(e) = self.goto_symbols(&[r]) {
                        self.cad.session.echo(e.to_string());
                    }
                }
                review::Act::Update(r) => match self.update_symbol(r) {
                    Ok(()) => self.library.compare = None,
                    Err(e) => self.cad.session.echo(e.to_string()),
                },
            }
        }
        let _ = compare;
        true
    }

    /// The drawer's tab title while the review or Compare shows.
    pub fn drawer_review_tab(&self) -> Option<&'static str> {
        if self.symbol_shown().is_some_and(|b| b.review.is_some()) {
            Some(crate::text::label(review::TAB))
        } else if self.library.compare.is_some() {
            Some(crate::text::label(review::COMPARE_TAB))
        } else {
            None
        }
    }
}

impl App {
    /// Whether a Library ribbon button can run now, and why not.
    pub(crate) fn library_run_enabled(&mut self, run: crate::commands::ribbon::LibraryRun) -> Result<(), Greyed> {
        use crate::commands::ribbon::LibraryRun;
        if let Some(b) = self.symbol_shown() {
            match run {
                LibraryRun::Tool(tool) => return b.takes(tool).map_err(Greyed::from),
                LibraryRun::Builder(run) => return b.run_enabled(run),
                _ => {}
            }
        }
        let read_only = || Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()));
        let writable = self.project_open() && self.writable();
        let ed = &self.library.tb;
        let builtin = ed.draft.as_ref().is_some_and(|d| d.builtin);
        match run {
            LibraryRun::SaveToLibrary => Err(Greyed::from(tr!("libraries.save_to_library_later").to_string())),
            LibraryRun::Builder(_) => Err(Greyed::from(tr!("library.view.pick_a_symbol_first"))),
            LibraryRun::Edit | LibraryRun::Place if self.library.browser.selected.is_none() => {
                Err(Greyed::from(tr!("library.view.pick_a_symbol_first").to_string()))
            }
            LibraryRun::Edit if matches!(self.library.browser.selected, Some(Tile::Library(_))) => {
                Err(Greyed::from(tr!("libraries.place_it_to_edit").to_string()))
            }
            LibraryRun::Edit | LibraryRun::FromDrawing if !writable => read_only(),
            LibraryRun::Place | LibraryRun::FromDrawing if self.panel.active.is_none() => {
                Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string()))
            }
            LibraryRun::Edit | LibraryRun::Place | LibraryRun::FromDrawing => Ok(()),
            LibraryRun::Tool(Tool::Select) | LibraryRun::Sample | LibraryRun::Snap => Ok(()),
            LibraryRun::Tool(_) | LibraryRun::Frame if ed.draft.is_none() => {
                Err(Greyed::from(tr!("library.view.pick_a_title_block_first").to_string()))
            }
            LibraryRun::Tool(_) if builtin => Err(Greyed::from(crate::text::label(crate::title_blocks::BUILTIN_NOTE).to_string())),
            LibraryRun::Tool(_) | LibraryRun::Frame => Ok(()),
            LibraryRun::NewBlock | LibraryRun::CopyToEdit | LibraryRun::ImportDxf if !writable => read_only(),
            LibraryRun::CopyToEdit if !builtin => Err(Greyed::from(tr!("title_blocks.not_a_built_in_one").to_string())),
            LibraryRun::NewBlock | LibraryRun::CopyToEdit | LibraryRun::ImportDxf => Ok(()),
            LibraryRun::Images(r) => self.images_run_enabled(r),
            LibraryRun::Libraries(r) => self.libraries_run_enabled(r),
        }
    }

    /// Whether a Library ribbon button shows as on.
    pub(crate) fn library_run_lit(&self, run: crate::commands::ribbon::LibraryRun) -> bool {
        use crate::commands::ribbon::LibraryRun;
        if let (Some(b), LibraryRun::Tool(tool)) = (self.symbol_shown(), run) {
            return b.side == Side::Symbol && b.tool == tool;
        }
        let ed = &self.library.tb;
        match run {
            LibraryRun::Builder(run) => run == BuilderRun::Pick,
            LibraryRun::Tool(t) => ed.tool == t,
            LibraryRun::Sample => ed.sample,
            LibraryRun::Snap => ed.snap,
            LibraryRun::Frame => ed.frame.is_some(),
            LibraryRun::NewBlock => ed.new_block.is_some(),
            LibraryRun::ImportDxf => ed.dxf.as_ref().is_some_and(|a| a.logo_at.is_none()),
            LibraryRun::SaveToLibrary => false,
            LibraryRun::Edit
            | LibraryRun::Place
            | LibraryRun::FromDrawing
            | LibraryRun::CopyToEdit
            | LibraryRun::Images(_)
            | LibraryRun::Libraries(_) => false,
        }
    }

    /// Run a Library ribbon button.
    pub(crate) fn library_run(&mut self, run: crate::commands::ribbon::LibraryRun) {
        use crate::commands::ribbon::LibraryRun;
        if let LibraryRun::Builder(run) = run {
            self.builder_run(run);
            return;
        }
        if let LibraryRun::Tool(tool) = run
            && self.symbol_shown().is_some()
            && let Some(b) = self.library.builder.as_mut()
        {
            b.set_tool(tool);
            return;
        }
        let tile = self.library.browser.selected;
        let ed = &mut self.library.tb;
        match run {
            LibraryRun::Builder(_) => {}
            LibraryRun::Edit => {
                if let Some(t) = tile {
                    self.browser_acts(vec![browser::Act::Edit(t)]);
                }
            }
            LibraryRun::Place => {
                if let Some(t) = tile {
                    self.browser_acts(vec![browser::Act::Place(t)]);
                }
            }
            LibraryRun::FromDrawing => {
                self.go_to_a_drawing_page();
                if let Some(a) = crate::commands::actions::find("component.convert") {
                    self.start_tool(a);
                }
            }
            LibraryRun::Tool(t) => ed.tool = t,
            LibraryRun::Sample => ed.sample = !ed.sample,
            LibraryRun::Snap => ed.snap = !ed.snap,
            LibraryRun::Frame => {
                ed.frame = match ed.frame {
                    Some(_) => None,
                    None => ed.draft.as_ref().map(|d| crate::title_blocks::frame_popover::FrameEdit::of(&d.now.fields, ed.unit)),
                };
            }
            LibraryRun::NewBlock => ed.new_block = Some(crate::title_blocks::new::NewBlock::from_open(ed)),
            LibraryRun::CopyToEdit => {
                if let Some(id) = ed.open.clone() {
                    self.tb_copy(&id);
                }
            }
            LibraryRun::SaveToLibrary => {}
            LibraryRun::Images(r) => self.images_run(r),
            LibraryRun::Libraries(r) => self.libraries_run(r),
            LibraryRun::ImportDxf => {
                ed.dxf = match ed.dxf {
                    Some(_) => None,
                    None => Some(crate::title_blocks::DxfAsk { sheet: "A3".into(), ..Default::default() }),
                };
            }
        }
    }
}
