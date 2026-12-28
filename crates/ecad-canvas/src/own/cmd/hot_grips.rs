// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What is asked once grips were clicked: where they go. Enter goes on from stretching to moving, turning, scaling and
//! mirroring, each with a base point, copies and Undo.

use std::sync::Arc;

use super::grip::{self, MOST, stretch, stretched};
use super::history::take_back;
use super::params::say;
use super::select::free;
use super::then::{MOST_SHOWN, line, moved, transform};
use super::turn::By;
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{Mat3, Vec2};
use crate::own::grips::{GripAction, GripMode, grip_action, grip_actions, mode_matrix};
use crate::own::session::{Accept, Input, Interactive, Prompt, Result, Session, Step, parse_distance};

/// What is asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// Where the grips go, or how far the shapes turn or grow.
    Mode,
    Base,
    /// Reference: the known angle or length, or the first of two points that give it.
    Known,
    KnownTo(Vec2),
    /// Reference: the new one.
    New(f64),
    /// One of the grip's own options.
    Action(GripAction),
}

pub(super) struct HotGrips {
    /// The clicked grips; the first is dragged.
    hot: Vec<(Handle, usize)>,
    /// What the ways other than stretching change: the shapes of the grips, and those selected.
    shapes: Vec<Handle>,
    base: Vec2,
    mode: GripMode,
    copy: bool,
    ask: Ask,
    /// The drawing before each copy, for Undo.
    before: Vec<Arc<Drawing>>,
}

/// Turning and scaling: what is measured from the base point.
fn by(mode: GripMode) -> Option<By> {
    match mode {
        GripMode::Rotate => Some(By::Angle),
        GripMode::Scale => Some(By::Length),
        _ => None,
    }
}

impl HotGrips {
    pub(super) fn new(s: &Session, hot: &[(Handle, usize)]) -> Result<Self> {
        let hot: Vec<_> = hot.iter().copied().take(MOST).collect();
        let base = hot.iter().map(|(h, grip)| s.grips_of(*h)?.get(*grip).copied().ok_or_else(|| say("no such grip")));
        let base = *base.collect::<Result<Vec<_>>>()?.first().ok_or_else(|| say("no grip"))?;
        let mut shapes: Vec<Handle> = Vec::new();
        for h in hot.iter().map(|(h, _)| *h).chain(s.selection()) {
            if !shapes.contains(&h) {
                shapes.push(h);
            }
        }
        Ok(HotGrips { hot, shapes, base, mode: GripMode::Stretch, copy: false, ask: Ask::Mode, before: Vec::new() })
    }

    fn label(&self) -> &'static str {
        match self.mode {
            GripMode::Stretch => "** STRETCH **",
            GripMode::Move => "** MOVE **",
            GripMode::Rotate => "** ROTATE **",
            GripMode::Scale => "** SCALE **",
            GripMode::Mirror => "** MIRROR **",
        }
    }

    /// What the grip offers besides, when one is stretched.
    fn actions(&self, s: &Session) -> Vec<GripAction> {
        match self.hot.as_slice() {
            [(h, grip)] if self.mode == GripMode::Stretch => {
                s.doc().ok().and_then(|d| d.entity(*h)).map(|e| grip_actions(&e.kind, *grip)).unwrap_or_default()
            }
            _ => Vec::new(),
        }
    }

    /// The transform that `to` means; not for stretching.
    fn matrix(&self, to: Vec2) -> Option<Mat3> {
        match (self.ask, by(self.mode)) {
            (Ask::New(known), Some(by)) => {
                let new = if by == By::Angle { self.base.angle_to(to) } else { self.base.dist(to) };
                self.change(by, by.change(known, new)).ok()
            }
            _ => mode_matrix(self.mode, self.base, to),
        }
    }

    /// The transform of a turn or a factor.
    fn change(&self, by: By, value: f64) -> Result<Mat3> {
        let value = if by == By::Length { super::turn::positive(Some(value))? } else { value };
        Ok(by.matrix(self.base, value))
    }

    fn done(&mut self, before: Arc<Drawing>, changed: &[Handle]) -> Result<Step> {
        if changed.is_empty() {
            return Err(say("The objects can't be edited that way (locked, or nothing would be left of them)."));
        }
        self.ask = Ask::Mode;
        if !self.copy {
            return Ok(Step::Done);
        }
        self.before.push(before);
        Ok(Step::Continue)
    }

    fn turn(&mut self, s: &mut Session, m: Mat3) -> Result<Step> {
        let before = s.state()?.doc.clone();
        let changed = transform(s, &self.shapes, &m, self.copy)?;
        self.done(before, &changed)
    }

    fn go(&mut self, s: &mut Session, to: Vec2) -> Result<Step> {
        if self.mode != GripMode::Stretch {
            let m = self.matrix(to).ok_or_else(|| say("Invalid point."))?;
            return self.turn(s, m);
        }
        let before = s.state()?.doc.clone();
        let by = grip::By { by: to - self.base, free: s.shift_down };
        let changed = stretch(s, &self.hot, &self.shapes, &by, self.copy)?;
        self.done(before, &changed)
    }

    /// The shape after the grip's own option.
    fn acted(&self, s: &Session, action: GripAction, to: Option<Vec2>, value: Option<f64>) -> Option<(Handle, EntityKind)> {
        let &(h, grip) = self.hot.first()?;
        grip_action(&s.doc().ok()?.entity(h)?.kind, grip, action, to, value).map(|kind| (h, kind))
    }

    fn act(&self, s: &mut Session, action: GripAction, to: Option<Vec2>, value: Option<f64>) -> Result<Step> {
        if let Some((h, _)) = self.hot.first() {
            free(s.doc()?, *h)?;
        }
        let (h, kind) = self.acted(s, action, to, value).ok_or_else(|| say("Nothing would be left of the object."))?;
        s.doc_mut()?.modify_entity(h, |e| e.kind = kind)?;
        Ok(Step::Done)
    }

    fn option(&mut self, s: &mut Session, option: &str) -> Result<Step> {
        match option {
            "Base point" => self.ask = Ask::Base,
            "Copy" => self.copy = true,
            "Undo" => take_back(s, &mut self.before)?,
            "Reference" if by(self.mode).is_some() => self.ask = Ask::Known,
            "eXit" => return Ok(Step::Done),
            _ => match self.actions(s).into_iter().find(|a| a.keyword() == option) {
                Some(a) if a.needs_point() => self.ask = Ask::Action(a),
                Some(a) => return self.act(s, a, None, None),
                None => {}
            },
        }
        Ok(Step::Continue)
    }

    fn mode_input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (i, by(self.mode)) {
            (Input::Keyword(k), _) => self.option(s, &k),
            (Input::Enter, _) if !self.before.is_empty() => Ok(Step::Done),
            (Input::Enter, _) => {
                self.mode = match self.mode {
                    GripMode::Stretch => GripMode::Move,
                    GripMode::Move => GripMode::Rotate,
                    GripMode::Rotate => GripMode::Scale,
                    GripMode::Scale => GripMode::Mirror,
                    GripMode::Mirror => GripMode::Stretch,
                };
                s.echo(self.label());
                Ok(Step::Continue)
            }
            (Input::Point(p), _) => self.go(s, p),
            (Input::Text(t), Some(by)) => {
                let m = self.change(by, by.read(&t)?)?;
                self.turn(s, m)
            }
            _ => Err(say("Requires a point or an option keyword.")),
        }
    }

    /// Reference: a known angle or length, then the new one.
    fn reference(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let Some(by) = by(self.mode) else { return Ok(Step::Continue) };
        self.ask = match (self.ask, i) {
            (Ask::Known, Input::Point(p)) => Ask::KnownTo(p),
            (Ask::Known, Input::Text(t)) => Ask::New(by.read(&t)?),
            (Ask::Known, Input::Enter) => Ask::New(if by == By::Angle { 0.0 } else { 1.0 }),
            (Ask::KnownTo(a), Input::Point(p)) => Ask::New(by.between(a, p)?),
            (Ask::New(_), Input::Point(p)) => return self.go(s, p),
            (Ask::New(known), Input::Text(t)) => {
                let m = self.change(by, by.change(known, by.read(&t)?))?;
                return self.turn(s, m);
            }
            (_, Input::Enter) => Ask::Mode,
            (ask, _) => ask,
        };
        Ok(Step::Continue)
    }

    fn action_prompt(&self, action: GripAction) -> Prompt {
        let (what, accept) = match action {
            GripAction::AddVertex => ("Specify new vertex point", Accept::POINT),
            GripAction::ToArc => ("Specify a point on the arc", Accept::POINT),
            GripAction::Lengthen => ("Specify end point or length change", Accept::POINT_OR_NUMBER),
            GripAction::Radius => ("Specify radius", Accept::POINT_OR_NUMBER),
            GripAction::RemoveVertex | GripAction::ToLine => ("", Accept::POINT),
        };
        // Only the actions that give a length take a number.
        Prompt::new(format!("{} {what}", action.title()), accept).length().kw(&["eXit"]).base(self.base)
    }

    fn mode_prompt(&self, s: &Session) -> Prompt {
        let (what, accept) = match self.mode {
            GripMode::Stretch => ("Specify stretch point", Accept::POINT),
            GripMode::Move => ("Specify move point", Accept::POINT),
            GripMode::Rotate => ("Specify rotation angle", Accept::POINT_OR_NUMBER),
            GripMode::Scale => ("Specify scale factor", Accept::POINT_OR_NUMBER),
            GripMode::Mirror => ("Specify second point", Accept::POINT),
        };
        let mut options = vec!["Base point", "Copy", "Undo"];
        options.extend(by(self.mode).map(|_| "Reference"));
        options.extend(self.actions(s).into_iter().map(GripAction::keyword));
        options.push("eXit");
        let grip = self.hot.first().copied().filter(|_| self.mode == GripMode::Stretch);
        // Shift lets a picture's corner go where the cursor is, so it must not turn ortho on.
        let of_picture = |(h, grip): (Handle, usize)| s.doc().ok()?.entity(h).map(|e| grip > 0 && matches!(e.kind, EntityKind::Picture(_)));
        let corner = grip.and_then(of_picture).unwrap_or(false);
        Prompt { grip, corner, ..Prompt::new(format!("{} {what}", self.label()), accept).kw(&options).base(self.base) }
    }
}

impl Interactive for HotGrips {
    fn name(&self) -> &'static str {
        "GRIP"
    }

    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        s.echo(self.label());
        Ok(Step::Continue)
    }

    fn prompt(&self, s: &Session) -> Prompt {
        let ask = |m| Prompt::new(m, Accept::POINT_OR_NUMBER);
        let angle = self.mode == GripMode::Rotate;
        match self.ask {
            Ask::Mode => self.mode_prompt(s),
            Ask::Base => Prompt::new("Specify base point", Accept::POINT),
            Ask::Known if angle => ask("Specify reference angle").default("0"),
            Ask::Known => ask("Specify reference length").length().default("1"),
            Ask::KnownTo(a) => Prompt::new("Specify second point", Accept::POINT).base(a),
            Ask::New(_) if angle => ask("Specify new angle").base(self.base),
            Ask::New(_) => ask("Specify new length").base(self.base).distance(),
            Ask::Action(a) => self.action_prompt(a),
        }
    }

    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (self.ask, i) {
            (Ask::Mode, i) => self.mode_input(s, i),
            (Ask::Known | Ask::KnownTo(_) | Ask::New(_), i) => self.reference(s, i),
            (Ask::Base | Ask::Action(_), Input::Enter) => {
                self.ask = Ask::Mode;
                Ok(Step::Continue)
            }
            (Ask::Base, Input::Point(p)) => {
                (self.base, self.ask) = (p, Ask::Mode);
                Ok(Step::Continue)
            }
            (Ask::Action(a), Input::Point(p)) => self.act(s, a, Some(p), None),
            (Ask::Action(a @ (GripAction::Lengthen | GripAction::Radius)), Input::Text(t)) => {
                let value = parse_distance(&t).ok_or_else(|| say("Requires a number or point."))?;
                self.act(s, a, None, Some(value))
            }
            (Ask::Action(_), Input::Keyword(k)) if k == "eXit" => Ok(Step::Done),
            _ => Err(say("Requires a point.")),
        }
    }

    fn preview(&self, s: &Session, c: Vec2) -> Vec<EntityKind> {
        let mut out: Vec<EntityKind> = match self.ask {
            Ask::KnownTo(a) => return vec![line(a, c)],
            Ask::Base | Ask::Known => return Vec::new(),
            Ask::Action(a) => self.acted(s, a, Some(c), None).map(|(_, kind)| kind).into_iter().collect(),
            Ask::Mode | Ask::New(_) if self.mode == GripMode::Stretch => {
                let by = grip::By { by: c - self.base, free: s.shift_down };
                stretched(s, &self.hot, &self.shapes, &by).into_iter().take(MOST_SHOWN).map(|(_, kind)| kind).collect()
            }
            Ask::Mode | Ask::New(_) => {
                let (Some(m), Ok(d)) = (self.matrix(c), s.doc()) else { return Vec::new() };
                self.shapes.iter().take(MOST_SHOWN).filter_map(|h| d.entity(*h)).map(|e| moved(&e.kind, &m)).collect()
            }
        };
        out.push(line(self.base, c));
        out
    }
}
