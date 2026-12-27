// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Reading what is typed: distances, angles and points, and a typed line as the answers it holds.
//!
//! # Semantics
//! - A distance is a decimal number, a fraction or both (`12.5`, `3/4`, `6 1/2`), or feet and inches (`1'6"`).
//! - An angle is in degrees, counter-clockwise from the right; `r` and `g` after it make it radians or grads.
//! - A point is `x,y`; `@dx,dy` and `@distance<angle` go from the last point, `distance<angle` from the page's origin, and `@`
//!   alone is the last point. `#` and `*` before a point say "on the page", which it is anyway. A third number is read and
//!   dropped: a page is flat.
//! - At a prompt with a base, a distance alone is a point that far from it towards the cursor.
//! - On a drawing to scale every length typed is the real one, and so are X and Y: they become the drawing's own here, before
//!   the command gets them.
//! - A word may help to give a point (point_words).
//! - A distance alone goes along the tracking path the cursor is on, from where the path starts.
//! - A space ends an answer, except where the prompt takes free text. `command {…}` runs the command with parameters.

use serde_json::Value;

use super::command::{find_command, resolve_alias};
use super::prompt::Input;
use super::{EngineError, Result, Session};
use crate::own::geom::{Vec2, norm_angle};
use crate::own::snap::{self, tracking::Track};

/// Reads a typed distance.
pub fn parse_distance(s: &str) -> Option<f64> {
    let t = s.trim();
    if let Ok(v) = t.parse::<f64>() {
        return v.is_finite().then_some(v);
    }
    let (sign, t) = t.strip_prefix('-').map_or((1.0, t), |rest| (-1.0, rest.trim()));
    if t.is_empty() || t.starts_with(['-', '+']) {
        return None;
    }
    let (feet, inches) = match t.split_once('\'') {
        Some((feet, rest)) => (feet.trim().parse::<f64>().ok()? * 12.0, rest.trim_start_matches('-')),
        None => (0.0, t),
    };
    let inches = inches.trim().trim_end_matches('"').trim();
    let inches = if inches.is_empty() && t.contains('\'') { 0.0 } else { mixed(inches)? };
    Some(sign * (feet + inches)).filter(|v| v.is_finite())
}

/// `3/4`, `6 1/2` or a plain number.
fn mixed(s: &str) -> Option<f64> {
    let fraction = |s: &str| {
        let (n, d) = s.split_once('/')?;
        let d: f64 = d.trim().parse().ok()?;
        (d != 0.0).then_some(n.trim().parse::<f64>().ok()? / d)
    };
    let parts: Vec<&str> = s.split_whitespace().collect();
    match parts.as_slice() {
        [one] if one.contains('/') => fraction(one),
        [one] => one.parse().ok(),
        [whole, part] if !part.contains(['-', '+']) => Some(whole.parse::<f64>().ok()? + fraction(part)?),
        _ => None,
    }
}

const DEGREE: f64 = std::f64::consts::PI / 180.0;

pub fn from_degrees(degrees: f64) -> f64 {
    degrees * DEGREE
}

/// In degrees, from 0 up to 360.
pub fn to_degrees(angle: f64) -> f64 {
    norm_angle(angle) / DEGREE
}

/// Reads a typed angle, in radians.
pub fn parse_angle(s: &str) -> Option<f64> {
    let t = s.trim().to_ascii_lowercase();
    let (number, one) = if let Some(n) = t.strip_suffix('r') {
        (n, 1.0)
    } else if let Some(n) = t.strip_suffix('g') {
        (n, std::f64::consts::PI / 200.0)
    } else {
        (t.strip_suffix('d').unwrap_or(&t), DEGREE)
    };
    number.trim().parse::<f64>().ok().map(|v| v * one).filter(|v| v.is_finite())
}

/// Reads a typed point; `last` is where the relative forms go from.
pub fn parse_point(text: &str, last: Vec2) -> Option<Vec2> {
    let t = text.trim();
    let bare = t.trim_start_matches(['*', '#']).trim_start();
    let (from, body) = match bare.strip_prefix('@') {
        Some(rest) => (last, rest.trim().trim_start_matches('*').trim_start()),
        None => (Vec2::ZERO, bare),
    };
    let p = if body.is_empty() && bare.starts_with('@') {
        from
    } else if let Some((distance, angle)) = body.split_once('<') {
        from + Vec2::from_angle(parse_angle(angle.trim_start_matches('<'))?) * parse_distance(distance)?
    } else {
        let numbers = body.split(',').map(parse_distance).collect::<Option<Vec<f64>>>()?;
        match numbers.as_slice() {
            [x, y] | [x, y, _] => from + Vec2::new(*x, *y),
            _ => return None,
        }
    };
    p.is_finite().then_some(p)
}

/// The words that select shapes at a prompt for them, before any option that shares the letter.
fn selects(word: &str) -> bool {
    matches!(word.to_ascii_lowercase().trim_start_matches('_'), "all" | "l" | "last" | "p" | "previous")
}

impl Session {
    /// Takes a typed line: a command and its answers, or the answers to the running one.
    pub fn cmdline(&mut self, text: &str) -> Result<()> {
        let line = text.trim_end_matches(['\r', '\n']);
        if self.current_prompt().is_some_and(|p| p.accept.only_text()) {
            return self.typed(line);
        }
        let mut rest = if self.running.is_none() && !line.trim().is_empty() { line.trim_start() } else { line };
        if self.running.is_none()
            && let Some((name, json)) = rest.trim().split_once(' ')
            && json.trim_start().starts_with('{')
        {
            let params: Value = serde_json::from_str(json).map_err(|e| EngineError::BadParams { cmd: name.into(), msg: e.to_string() })?;
            let said = self.execute(&resolve_alias(name), &params)?;
            if !said.is_null() {
                self.echo(said.to_string());
            }
            return Ok(());
        }
        let mut first = true;
        // What follows the end of the command is not another command.
        while first || self.running.is_some() {
            first = false;
            let (word, more) = rest.split_once([' ', '\t']).map_or((rest, None), |(w, m)| (w, Some(m)));
            if self.running.is_some() {
                self.typed(word)?;
            } else if word.trim().is_empty() {
                self.input(Input::Enter)?;
            } else {
                self.start(word)?;
            }
            let Some(more) = more else { break };
            rest = more;
        }
        Ok(())
    }

    /// Whether a space typed now belongs to the answer instead of ending it.
    pub fn space_is_text(&self) -> bool {
        self.current_prompt().is_some_and(|p| p.accept.only_text())
    }

    /// Gives a typed point, `at` on the drawing. A command that wants points as typed gets it so.
    fn point_typed(&mut self, typed: Vec2, at: Vec2) -> Result<()> {
        if self.point_words.is_empty() && self.owner_typed_from().is_some() {
            let done = self.input(Input::Point(typed));
            self.last_point = at;
            return done;
        }
        self.input(Input::Point(at))
    }

    /// One typed answer to the running command.
    fn typed(&mut self, text: &str) -> Result<()> {
        let Some(prompt) = self.current_prompt() else { return Ok(()) };
        let t = text.trim();
        if t.is_empty() {
            return self.input(Input::Enter);
        }
        if t.starts_with('\'') && find_command(&resolve_alias(t.trim_start_matches(['\'', '_', '-']))).is_some() {
            return self.start(t);
        }
        if t.starts_with('_') && self.take_word(&prompt, t) {
            return Ok(());
        }
        let number = prompt.accept.number && t.parse::<f64>().is_ok();
        if !(prompt.accept.select && selects(t))
            && !number
            && let Some(k) = prompt.match_keyword(t).or_else(|| prompt.match_keyword(t.strip_prefix('_')?))
        {
            return self.input(Input::Keyword(k));
        }
        if self.take_word(&prompt, t) {
            return Ok(());
        }
        if prompt.accept.point {
            let from = self.typed_from();
            let own = prompt.unit.is_some();
            let n = if own { from.scale } else { self.read_typed_in()?.scale };
            let typed_length = |t: &str| parse_distance(t).map(|d| d / n);
            // In a unit of the prompt's own a point is how far to go from its base, with `@` or without.
            let last = if own { Vec2::ZERO } else { from.to_typed(self.last_point) };
            if let Some(typed) = parse_point(t, last) {
                return self.point_typed(typed, from.to_drawing(typed));
            }
            let track = self.tracker.last.as_ref().filter(|t| t.point.near(self.cursor, 1e-9) && !prompt.accept.number);
            if let (Some((from, way)), Some(distance)) = (track.and_then(Track::along), typed_length(t)) {
                return self.input(Input::Point(from + way * distance));
            }
            if let (Some(base), Some(distance), false) = (prompt.base, typed_length(t), prompt.accept.number) {
                let square = self.settings.orthomode && !prompt.corner;
                let to = if square { snap::ortho(base, self.cursor) } else { self.cursor };
                let way = (to - base).normalized();
                return self.input(Input::Point(base + if way == Vec2::ZERO { Vec2::X } else { way } * distance));
            }
        }
        if let (Some(sized), Some(v)) = (prompt.sized, parse_distance(t)) {
            let each = self.read_typed_in()?.each(sized);
            if each != 1.0 {
                return self.input(Input::Text((v / each).to_string()));
            }
        }
        self.input(Input::Text(t.to_string()))
    }
}
