//! A symbol that draws itself, as the symbol commands take it: what was drawn once, how it goes on, and its ready contacts.
//!
//! # Semantics
//! - A command is given what was drawn once. Its picture is worked out here, once, and every rule of a symbol is held against that picture.
//! - The ready contacts are ways of the symbol's behaviour, so a version that says nothing of its behaviour keeps those of the one before.
//!
//! Excludes: what a symbol draws for a number ([`ecad_model::objects::smart`]).

use ecad_model::Definition;
use ecad_model::objects::behaviour::Behaviour;
use ecad_model::objects::smart::{Once, Role, Smart, contact_way, stands};
use serde_json::{Map, Value};

use super::commands::Content;
use crate::error::CmdError;

/// What a command says of how the symbol draws itself, beside its shapes and its points.
#[derive(Default)]
pub(crate) struct Given {
    /// The file's record of it.
    pub smart: Option<Map<String, Value>>,
    /// What each shape and each point does when there are more, in their order.
    pub graphics: Vec<Option<Role>>,
    pub points: Vec<Option<Role>>,
}

/// What a symbol does in a circuit, as the file's record of it.
///
/// # Errors
/// It is no such record.
pub(crate) fn behaviour(given: Option<Map<String, Value>>) -> Result<Option<Behaviour>, CmdError> {
    given
        .map(|m| serde_json::from_value(Value::Object(m)))
        .transpose()
        .map_err(|e| CmdError::input(format!("What the symbol does could not be read: {e}")))
}

/// `content`, whose shapes and points were drawn once, as the symbol that draws itself as `given` says. One of which nothing is said stays as it is.
///
/// # Errors
/// What is said of it could not be read.
pub(crate) fn drawn(mut content: Content, given: Given) -> Result<Content, CmdError> {
    let says_more = given.graphics.iter().chain(&given.points).any(Option::is_some);
    let Some(record) = given.smart.or_else(|| says_more.then(Map::new)) else { return Ok(content) };
    let read: ecad_file::records::Smart =
        serde_json::from_value(Value::Object(record)).map_err(|e| CmdError::input(format!("How the symbol draws itself could not be read: {e}")))?;
    let (graphics, points) = (std::mem::take(&mut content.graphics), std::mem::take(&mut content.points));
    let more = |list: &[Option<Role>], i: usize| list.get(i).copied().flatten();
    content.smart = Some(Smart {
        graphics: graphics.into_iter().enumerate().map(|(i, piece)| Once { piece, more: more(&given.graphics, i) }).collect(),
        points: points.into_iter().enumerate().map(|(i, piece)| Once { piece, more: more(&given.points, i) }).collect(),
        contacts: read.contacts(),
        repeat: read.repeat,
    });
    draw(&mut content);
    Ok(content)
}

/// Works out the shapes and the points of `content` from what it is made of.
fn draw(content: &mut Content) {
    if let Some(smart) = &content.smart {
        let picture = match &content.behaviour {
            Some(b) => smart.first_picture(&b.main),
            None => smart.first_picture(&Default::default()),
        };
        (content.graphics, content.points) = (picture.graphics, picture.points);
    }
}

/// `d` with what the version before it says it does, where it says nothing itself: with that come the contacts it draws.
pub(super) fn goes_on(d: &mut Definition, before: &Behaviour) {
    if d.smart.is_some() {
        *d.behaviour = before.clone();
        d.draw_itself();
    }
}

/// `content` drawn with the contacts of the version `before` it, where it says nothing of what it does: every rule is held against the symbol as it will be.
pub(super) fn drawn_after(content: &Content, before: &Behaviour) -> Content {
    let mut out = content.clone();
    if let Some(smart) = content.smart.as_ref().filter(|_| content.behaviour.is_none()) {
        let picture = smart.first_picture(&before.main);
        (out.graphics, out.points) = (picture.graphics, picture.points);
    }
    out
}

/// Why `content` can't be a symbol that draws itself, if it can't. `grid`: how far apart the places of connection points are.
pub(super) fn problem(content: &Content, grid: Option<f64>) -> Option<String> {
    let smart = content.smart.as_ref()?;
    if let Some(why) = smart.problem() {
        return Some(format!("The symbol can't draw itself: {why}."));
    }
    // With one of it every place fits; with more the points have to land on the grid too.
    let lands = |mm: f64| grid.is_none_or(|grid| ((mm / grid).round() * grid - mm).abs() < 1e-6);
    let has_points = smart.points.iter().any(|p| p.more.is_some());
    let spacing = smart.repeat.as_ref().filter(|_| has_points).map(|r| r.spacing).into_iter().chain(smart.contacts.map(|c| c.spacing));
    let off = spacing.into_iter().find(|mm| !lands(*mm));
    off.and_then(|mm| Some(format!("Connection points go on the {} mm grid: {mm} mm apart they don't.", grid?)))
}

/// Refuses `new` where the symbol it is of draws other contacts than `old`: what it does is said for those that are drawn.
///
/// # Errors
/// A contact is missing, or there is one more.
pub(super) fn keeps_contacts(old: &Definition, new: &Definition) -> Result<(), CmdError> {
    if !old.smart.as_ref().is_some_and(|s| s.contacts.is_some()) {
        return Ok(());
    }
    let count = |d: &Definition| stands(&d.behaviour.main, false).len();
    let (was, is) = (count(old), count(new));
    if was == is && (0..was).all(|i| contact_way(&new.behaviour.main, i).is_some()) {
        return Ok(());
    }
    Err(CmdError::refused(format!(
        "This symbol draws {was} contacts itself. Say what each of them does, or change how many there are in the symbol builder."
    )))
}
