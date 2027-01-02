//! The Library workspace: the **browser** (project symbols and
//! the built-ins as tiles, with their details on the right) or the **builder** (a symbol drawn on
//! an empty grid, its tools on the ribbon, its Details and Missing list on the right, and the "Before saving" review in the
//! drawer). No new panel and no dialog: the main view, the right panel and the drawer change what
//! they hold.
//!
//! Save is the only write, one transaction through the JSON forms (`symbolnew`, `symboledit`,
//! `makesymbol`); the review reads `symbolimpact`. Programmatic calls never open the builder.

pub mod browser;
pub mod builder;
pub mod details;
pub mod draft;
pub mod images;
pub mod in_project;
pub mod libraries;
pub mod panel_side;
pub mod parts;
pub mod review;
pub mod search;
pub mod shelf_parts;
pub mod sides;
pub mod smart;
pub mod standard_change;
mod tools;
pub(crate) mod types;
pub(crate) mod view;
pub mod works;

use crate::AppError;
use ecad_electrical::commands::input::Bounded;
use ecad_electrical::commands::run::Request;
use ecad_electrical::symbols;
use ecad_electrical::symbols::builder::{ImpactReply, Symbolimpact, Symbolupdate, UpdateParams};
use ecad_electrical::symbols::commands::{Content, SymbolVersion};
use ecad_model::{DefinitionId, Form, ItemKind, Subject};
use ecad_text_macros::tr;
use serde_json::{Value, json};

pub use builder::{Builder, Tool};
pub use draft::{Draft, Drafts, Source};
pub use review::Review;

use crate::shell::app::App;

/// The Library workspace's state.
#[derive(Debug, Default)]
pub struct Library {
    /// The builder, while a symbol is drawn: it shows in the Symbols tab in place of the browser, and waits behind the other tabs.
    pub builder: Option<Builder>,
    pub browser: browser::Browser,
    /// The drafts of every project (eframe storage).
    pub drafts: Drafts,
    /// The drafts as last stored, so `to_save` writes only when they changed.
    stored: String,
    /// Compare: the drawer row of one placed copy, no save.
    pub compare: Option<Review>,
    /// The workspace to go back to when the builder closes (a Make or Edit from the page).
    pub back_to_page: bool,
    /// The browser's listing last frame (the right panel draws the selected tile's details).
    pub listing: browser::Listing,
    /// Library ▸ Title blocks, the title block and frame editor.
    pub tb: crate::title_blocks::Editor,
    /// Library ▸ Libraries, with the libraries of this computer.
    pub libraries: libraries::Libraries,
}

impl Library {
    /// Take the stored drafts.
    pub fn load(&mut self, stored: Option<&str>) {
        self.drafts = Drafts::from_stored(stored);
        self.stored = self.drafts.to_stored();
    }

    /// The drafts to store when they changed since the last call.
    pub fn to_save(&mut self) -> Option<String> {
        let s = self.drafts.to_stored();
        (s != self.stored).then(|| {
            self.stored = s.clone();
            s
        })
    }
}

impl App {
    /// Whether the builder is open.
    pub fn builder_open(&self) -> bool {
        self.library.builder.is_some()
    }

    /// The open project's key for drafts, if a project is open.
    pub(crate) fn drafts_key(&mut self) -> Option<String> {
        let p = self.project.clone().filter(|p| p.is_attached(&self.cad.session))?;
        p.read(&mut self.cad.session, |p, _| p.id.hex()).ok()
    }

    /// Open the builder on `draft` in the Library workspace (the drawer closes while drawing).
    pub fn open_builder(&mut self, mut draft: Draft) {
        // One that waits behind another tab stays among the drafts.
        self.keep_draft();
        let key = self.drafts_key();
        if draft.id == 0 {
            draft.id = key.as_deref().map_or(1, |k| self.library.drafts.next_id(k));
        }
        if let Some(k) = &key {
            self.library.drafts.keep(k, &draft);
        }
        self.library.builder = Some(Builder::new(draft));
        self.library.compare = None;
        self.set_workspace(crate::shell::Workspace::Library);
        self.shell.state.set_tab(crate::shell::Tab::Symbols);
        self.library_sync();
        self.open_card(crate::shell::cards::Card::Device);
    }

    /// Library ▸ New symbol.
    pub fn new_symbol(&mut self) {
        self.library.back_to_page = false;
        self.open_builder(Draft::new());
    }

    /// Resume a kept draft of this project.
    pub fn resume_draft(&mut self, id: u64) {
        let Some(k) = self.drafts_key() else { return };
        if let Some(d) = self.library.drafts.of(&k).iter().find(|d| d.id == id).cloned() {
            self.open_builder(d);
        }
    }

    /// Edit symbol on definition `def`: the builder on that version; `rep` is
    /// the placed copy it was opened from. Editing an older version than the newest asks first.
    ///
    /// # Errors
    /// No project, or no such symbol.
    pub fn edit_symbol(&mut self, def: DefinitionId, rep: Option<ecad_model::RepresentationId>) -> Result<(), AppError> {
        let p = self.project.clone().ok_or(AppError::refused("No project is open."))?;
        let found = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let d = doc.definitions().get(&def)?;
            let newer = symbols::project::Version::of(def, d)
                .and_then(|v| symbols::project::newest(doc, v.lineage).filter(|n| n.seq > v.seq).map(|n| (n.id, v.seq, n.seq)));
            Some((Content::of(d).saying_earth(d), d.origin.as_ref().map_or(0, |o| o.library_seq), symbols::project::is_project_symbol(d), newer))
        })?;
        let (content, seq, project, newer) = found.ok_or(AppError::refused("No such symbol."))?;
        let source = Source::Edit { definition: def, version: seq, builtin: !project, rep };
        let mut draft = Draft::of_content(&content, source);
        if !project {
            // A built-in edited: a project copy, which needs a key of its own.
            draft.key.clear();
            draft.mark_start();
        }
        self.open_builder(draft);
        if let (Some(b), Some((newest, shown, n))) = (self.library.builder.as_mut(), newer) {
            b.ask_version = Some(builder::AskVersion { newest, shown, newest_seq: n });
        }
        Ok(())
    }

    /// Edit symbol on a built-in starter from the browser: its embedded definition when the
    /// project uses it, else a new symbol drawn from it.
    pub fn edit_starter(&mut self, key: symbols::StarterKey) -> Result<(), AppError> {
        let s = symbols::catalogue::starter(key);
        let p = self.project.clone().ok_or(AppError::refused("No project is open."))?;
        let embedded = p.read(&mut self.cad.session, |p, _| symbols::catalogue::embedded(p.ledger.document(), s))?;
        if let Some(id) = embedded {
            return self.edit_symbol(id, None);
        }
        let draft = self.draft_from(browser::Tile::Builtin(key))?;
        self.library.back_to_page = false;
        self.open_builder(draft);
        Ok(())
    }

    /// Edit symbol on the wheel of a placed copy.
    pub fn edit_placed(&mut self, rep: ecad_model::RepresentationId) -> Result<(), AppError> {
        let p = self.project.clone().ok_or(AppError::refused("No project is open."))?;
        let def = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let r = doc.representations().get(&rep)?;
            r.items.iter().find_map(|i| match doc.items().get(i).map(|x| &x.kind) {
                Some(ItemKind::Symbol(s)) => Some(s.definition),
                _ => None,
            })
        })?;
        let def = def.ok_or(AppError::refused("That symbol has no definition to edit."))?;
        self.library.back_to_page = true;
        self.edit_symbol(def, Some(rep))
    }

    /// Make symbol: from a drawn device (promotion), else from the selected plain
    /// geometry. Opens the builder; nothing is written until Save.
    ///
    /// # Errors
    /// Nothing to make a symbol of, or part of the selection has a meaning.
    pub fn make_symbol(&mut self, target: Option<&ecad_engine::pointer::kind::Target>) -> Result<(), AppError> {
        let p = self.project.clone().ok_or(AppError::refused("No project is open."))?;
        if let Some(t) = target.filter(|t| t.drawn)
            && let Some(c) = t.component
        {
            let found = p.read(&mut self.cad.session, |p, _| {
                let doc = p.ledger.document();
                let (_, rep) = doc.representations_of(Subject::Device(c)).find(|(_, r)| r.form == Form::Drawn)?;
                let mut prims = Vec::new();
                for i in &rep.items {
                    if let Some(ItemKind::Primitive(pr)) = doc.items().get(i).map(|x| &x.kind) {
                        prims.push(pr.clone());
                    }
                }
                let o = ecad_electrical::symbols::commands::grid_origin(&prims, ecad_electrical::symbols::symbol_step(doc));
                let frame = ecad_model::Placement { origin: o, scale: ecad_electrical::symbols::drawn_scale(doc), ..Default::default() };
                let points: Vec<ecad_model::ConnectionPointDef> = rep
                    .connection_points
                    .iter()
                    .enumerate()
                    .filter_map(|(n, (term, at))| {
                        let tm = doc.connection_points().get(term)?;
                        let key = tm
                            .key
                            .clone()
                            .or_else(|| tm.label.as_ref().map(|l| ecad_model::PointKey::Def(l.to_string())))
                            .unwrap_or_else(|| ecad_model::PointKey::Def((n + 1).to_string()));
                        Some(ecad_model::ConnectionPointDef {
                            earth: ecad_electrical::symbols::said_earth(&key, tm.protective_earth),
                            key,
                            label: tm.label.clone(),
                            at: frame.local(*at),
                            accepts: tm.accepts,
                            polarity: tm.polarity,
                            role: tm.role,
                        })
                    })
                    .collect();
                let graphics = prims.iter().map(|g| ecad_electrical::symbols::graphics::in_frame(g, &frame)).collect::<Vec<_>>();
                let tag = ecad_electrical::devices::tags::tag_words(doc, c);
                Some((graphics, points, tag, [o.x, o.y]))
            })?;
            let (graphics, points, tag, at) = found.ok_or(AppError::refused("That device has no drawing to make a symbol of."))?;
            let offers = ecad_electrical::symbols::offers::offers_for(&graphics);
            let content = Content { graphics: graphics.into_iter().map(Into::into).collect(), points, ..Content::default() };
            let mut draft = Draft::of_content(&content, Source::Promote { component: c.hex(), tag: tag.clone(), at });
            draft.shape.offers = offers.into_iter().filter(|o| matches!(o, ecad_electrical::symbols::offers::Offer::Slot { .. })).collect();
            draft.mark_start();
            self.library.back_to_page = true;
            self.open_builder(draft);
            return Ok(());
        }
        let handles = match target.filter(|t| !t.handles.is_empty()) {
            Some(t) if t.kind == ecad_electrical::devices::kinds::ObjectKind::Mixed => self.cad.session.selection(),
            Some(t) => t.handles.clone(),
            None => self.cad.session.selection(),
        };
        if handles.is_empty() {
            return Err(AppError::refused("Select the lines, arcs and texts to make a symbol of."));
        }
        let page = self.panel.active.ok_or(AppError::refused("No page is shown."))?;
        let found = p.read(&mut self.cad.session, |p, _| -> Result<(Vec<ecad_model::Primitive>, f64, String), AppError> {
            let view = p.pages.get(&page).ok_or(AppError::refused("The page is not shown."))?;
            let doc = p.ledger.document();
            let mut prims = Vec::new();
            for h in &handles {
                match view.map.get(*h) {
                    Some(ecad_engine::project::Mapped::Item(i)) if doc.representation_of_item(i).is_none() => {
                        match doc.items().get(&i).map(|x| &x.kind) {
                            Some(ItemKind::Primitive(pr)) => prims.push(pr.clone()),
                            _ => return Err(AppError::refused("Make symbol takes lines, arcs and text.")),
                        }
                    }
                    // The same words as `makesymbol`'s refusal, naming the object.
                    Some(ecad_engine::project::Mapped::Item(i)) => {
                        return Err(AppError::refused(ecad_electrical::symbols::commands::not_plain(doc, i)));
                    }
                    Some(_) => return Err(AppError::refused("Make symbol takes lines, arcs and text; part of the selection already has a meaning.")),
                    None => return Err(AppError::refused("The selection holds an object this page does not know.")),
                }
            }
            Ok((prims, ecad_electrical::symbols::drawn_scale(doc), ecad_electrical::references::cables::page_number(doc, page)))
        })??;
        let (prims, scale, number) = found;
        if prims.is_empty() {
            return Err(AppError::refused("Select the lines, arcs and texts to make a symbol of."));
        }
        let draft = Draft::of_geometry(&prims, scale, page.hex(), number, handles.iter().map(|h| h.0).collect());
        self.library.back_to_page = true;
        self.open_builder(draft);
        Ok(())
    }

    /// Close the builder (after Save, or by Close), back to the browser, or to the page
    /// it was opened from.
    pub fn close_builder(&mut self, forget: bool) {
        if let Some(b) = self.library.builder.take()
            && forget
            && let Some(k) = self.drafts_key()
        {
            self.library.drafts.forget(&k, b.draft.id);
        }
        if std::mem::take(&mut self.library.back_to_page) {
            self.set_workspace(crate::shell::Workspace::Draw);
        }
    }

    /// Keep the builder's draft in the drafts (each frame it changed). Whether it had changed.
    pub(crate) fn keep_draft(&mut self) -> bool {
        let Some(d) = self.library.builder.as_ref().map(|b| b.draft.clone()) else { return false };
        let Some(k) = self.drafts_key() else { return false };
        if self.library.drafts.of(&k).contains(&d) {
            return false;
        }
        self.library.drafts.keep(&k, &d);
        true
    }

    /// The builder's Save: a new symbol and a
    /// made one are written now; an edit opens the review in the drawer first. `as_new`: Save as
    /// new (an edit becomes version 1 of a new symbol).
    pub fn builder_save(&mut self, as_new: bool) {
        let Some(b) = self.library.builder.as_ref() else { return };
        let d = b.draft.clone();
        let mut params = d.with_letter_words(d.params());
        let r = match &d.source {
            Source::New => {
                if let Some(f) = &d.from {
                    params["from"] = json!(f);
                }
                self.cad.run("symbolnew", params).map_err(AppError::from)
            }
            Source::Edit { definition, builtin, .. } => {
                params["definition"] = json!(definition.hex());
                if as_new {
                    params["update"] = json!("new");
                    self.cad.run("symboledit", params).map_err(AppError::from)
                } else {
                    let mut asked = d.params();
                    asked["definition"] = params["definition"].clone();
                    match impact((self.cad.run(Symbolimpact::ID, asked)).map_err(AppError::from)) {
                        Ok(v) => {
                            let mut review = Review::of(&v, params, *builtin, d.shown_name());
                            if let Some(p) = self.project.clone() {
                                let _ = p.read(&mut self.cad.session, |p, _| review.describe(p.ledger.document()));
                            }
                            if let Some(b) = self.library.builder.as_mut() {
                                b.review = Some(review);
                            }
                            return;
                        }
                        Err(e) => Err(e),
                    }
                }
            }
            Source::Make { handles, at, replace, .. } => {
                params["handles"] = json!(handles.iter().map(|h| format!("{h:x}")).collect::<Vec<_>>());
                params["at"] = json!(at);
                params["replace"] = json!(replace);
                self.cad.run("makesymbol", params).map_err(AppError::from)
            }
            Source::Promote { component, at, .. } => {
                params["device"] = json!(component);
                params.as_object_mut().map(|o| o.remove("graphics"));
                // Promotion reads slots as page points (its drawing stays where it is).
                if let Some(slots) = params.get_mut("slots").and_then(Value::as_array_mut) {
                    for s in slots {
                        if let (Some(x), Some(y)) = (s["at"][0].as_f64(), s["at"][1].as_f64()) {
                            s["at"] = json!([x + at[0], y + at[1]]);
                        }
                    }
                }
                self.cad.run("makesymbol", params).map_err(AppError::from)
            }
        };
        self.after_logic();
        self.saved(r);
    }

    /// After a write from the builder or the review: done (back to the browser with the new tile
    /// selected), or the refusal shown at Save.
    fn saved(&mut self, r: Result<Value, AppError>) {
        match r {
            Ok(v) => {
                // Every save answers with the version written (and more, as each command has it).
                let lineage = serde_json::from_value::<SymbolVersion>(v).ok().and_then(|v| v.lineage);
                let name = self.library.builder.as_ref().map(|b| b.draft.shown_name().to_string()).unwrap_or_default();
                self.close_builder(true);
                self.library.browser.selected = lineage.map(browser::Tile::Project);
                self.library.browser.placed_next = Some(name);
            }
            Err(e) => {
                if let Some(b) = self.library.builder.as_mut() {
                    b.refusal = Some(e.clone().to_string());
                    if let Some(r) = b.review.as_mut() {
                        r.refusal = Some(e.clone().to_string());
                    }
                }
                self.cad.session.echo(e.to_string());
            }
        }
    }

    /// The review's Save: the new version and the chosen updates, one transaction.
    pub fn review_save(&mut self) {
        let Some(r) = self.library.builder.as_ref().and_then(|b| b.review.clone()) else { return };
        let mut params = r.edit_params();
        // Save as a new symbol takes the Details as they are now (a new key).
        if r.choice == review::Choice::New
            && let Some(b) = self.library.builder.as_ref()
        {
            let mut fresh = b.draft.with_letter_words(b.draft.params());
            fresh["definition"] = params["definition"].clone();
            fresh["update"] = json!("new");
            params = fresh;
        }
        let res = self.cad.run("symboledit", params);
        self.after_logic();
        self.saved(res.map_err(AppError::from));
    }

    /// Compare: the review row of copy `rep` against its newest version, in
    /// the drawer, with no save.
    pub fn compare_symbol(&mut self, rep: ecad_model::RepresentationId) {
        let Some(p) = self.project.clone() else { return };
        let found = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let (shown, _, _) = ecad_electrical::symbols::graphics::update_available(doc, rep)?;
            let lineage = symbols::project::Version::of(shown, doc.definitions().get(&shown)?)?.lineage;
            let newest = symbols::project::newest(doc, lineage)?;
            Some((shown, Content::of(newest.def), newest.def.name.clone()))
        });
        let Ok(Some((shown, content, name))) = found else {
            self.cad.session.echo(tr!("library.that_copy_shows_the_newest_version").to_string());
            return;
        };
        let mut params = Draft::of_content(&content, Source::New).params();
        params["definition"] = json!(shown.hex());
        match impact((self.cad.run(Symbolimpact::ID, params.clone())).map_err(AppError::from)) {
            Ok(v) => {
                let mut review = Review::of(&v, params, false, &name);
                review.only(rep);
                if let Some(p) = self.project.clone() {
                    let _ = p.read(&mut self.cad.session, |p, _| review.describe(p.ledger.document()));
                }
                review.compare = true;
                self.library.compare = Some(review);
            }
            Err(e) => self.cad.session.echo(e.to_string()),
        }
    }

    /// Update symbol on copy `rep`: `symbolupdate`; when it would clash, the
    /// Compare row says why in the drawer.
    pub fn update_symbol(&mut self, rep: ecad_model::RepresentationId) -> Result<(), AppError> {
        let r = self.call::<Symbolupdate>(UpdateParams { copies: Some(Bounded(vec![rep])), lineage: None, to: None }).map_err(|e| e.to_string());
        self.after_logic();
        match r {
            Ok(_) => Ok(()),
            Err(e) => {
                self.compare_symbol(rep);
                if let Some(c) = self.library.compare.as_mut() {
                    c.refusal = Some(e.clone());
                }
                Err(AppError::refused(e))
            }
        }
    }

    /// Place a project symbol: Draw, and Place Symbol with its key typed.
    /// Draw on a page a symbol is placed on: the last page Draw showed, else the book's first; a panel layout
    /// or a report page gives way to the book's first schematic or single-line page.
    pub(crate) fn go_to_a_drawing_page(&mut self) {
        use crate::commands::ribbon::PageType;
        self.lead_to(crate::shell::Workspace::Draw);
        if matches!(self.page_type(), PageType::Panel | PageType::Report) {
            let first = self.project.clone().and_then(|p| {
                p.read(&mut self.cad.session, |p, _| {
                    let doc = p.ledger.document();
                    doc.page_order().iter().copied().find(|pg| crate::devices::place::takes_symbols(doc, *pg))
                })
                .ok()
                .flatten()
            });
            if let Some(page) = first {
                let _ = self.show_page(page);
            }
        }
        self.set_workspace(crate::shell::Workspace::Draw);
    }

    pub fn place_project_symbol(&mut self, key: &str) {
        self.go_to_a_drawing_page();
        // What the tool refuses it says itself.
        let _ = self.start_pick(search::Pick::Project(key.to_string()));
    }
}

/// What a drawing a symbol is made for is called.
pub(crate) fn drawing_words(of: ecad_model::DrawnFor) -> &'static str {
    match of {
        ecad_model::DrawnFor::Schematic => tr!("terminal_strips.detail.schematic"),
        ecad_model::DrawnFor::SingleLine => tr!("page_types.single_line"),
        ecad_model::DrawnFor::Panel => tr!("wires.rating.panel"),
    }
}

/// A `symbolimpact` reply read as its type; a refusal, or a reply that does not read, in words.
fn impact(r: Result<Value, AppError>) -> Result<ImpactReply, AppError> {
    ecad_engine::commands::reply_of::<Symbolimpact>(r?).map_err(AppError::from)
}
