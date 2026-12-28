// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Closing drawings and the program: a drawing with work that is not saved stays open until the person says what to do
//! with it (Save, Don't Save, Cancel). Closing the program asks about each in turn, and Cancel keeps it open.
//!
//! The `close` command with an `index` never asks.

use std::collections::VecDeque;

use serde_json::{Value, json};

use super::CadApp;
use crate::own::session::Result;

/// What to do with work that is not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Save,
    Discard,
    Cancel,
}

/// Drawings on their way out.
#[derive(Clone, Debug, Default)]
pub struct Closing {
    /// By their `uid`, the next one first.
    queue: VecDeque<u64>,
    /// The one the person is asked about, the first of `queue`.
    asking: Option<u64>,
    /// The program closes after them.
    quit: bool,
}

impl CadApp {
    /// Closes a drawing (`None`: the one in front), after asking when it has work that is not saved.
    pub fn request_close(&mut self, index: Option<usize>) {
        match self.session.docs.get(index.unwrap_or(self.session.active)).map(|d| d.uid) {
            // An open question comes first.
            Some(_) if self.closing.is_some() => {}
            Some(uid) => {
                self.closing = Some(Closing { queue: [uid].into(), ..Closing::default() });
                self.advance_close();
            }
            None => self.session.echo("Close: no drawing to close"),
        }
    }

    /// The program is asked to close. Returns whether it has to wait for an answer; once all are given,
    /// [`CadApp::quit_requested`] is set.
    pub fn request_quit(&mut self) -> bool {
        if self.quit_confirmed || !self.session.has_unsaved_work() {
            return false;
        }
        if self.closing.is_none() {
            let queue = self.session.docs.iter().map(|d| d.uid).collect();
            self.closing = Some(Closing { queue, asking: None, quit: true });
            self.advance_close();
        }
        true
    }

    /// The title of the drawing the person is asked about.
    pub fn close_prompt(&self) -> Option<&str> {
        let uid = self.closing.as_ref()?.asking?;
        self.session.docs.iter().find(|d| d.uid == uid).map(|d| d.title.as_str())
    }

    /// Answers the question; nothing happens when none is open.
    pub fn answer_close(&mut self, choice: Choice) {
        let Some(uid) = self.closing.as_ref().and_then(|c| c.asking) else { return };
        if choice == Choice::Cancel {
            self.closing = None;
            return;
        }
        // Closed meanwhile by something else: go on with the next.
        let Some(i) = self.doc_index(uid) else { return self.advance_close() };
        if choice == Choice::Discard {
            self.close_front(i);
            return self.advance_close();
        }
        self.show(i);
        let saved = self.run("qsave", Value::Null);
        self.close_after_save(uid, saved);
    }

    fn close_after_save(&mut self, uid: u64, saved: Result<Value>) {
        let i = self.doc_index(uid);
        if let Some(i) = i.filter(|i| saved.is_ok() && !self.session.doc_unsaved(*i)) {
            self.close_front(i);
            return self.advance_close();
        }
        self.closing = None;
        let title = i.and_then(|i| self.session.docs.get(i)).map(|d| d.title.clone()).unwrap_or_default();
        self.session.echo(match saved {
            Err(e) => format!("{title} was not saved ({e}); it stays open."),
            Ok(_) => format!("{title} was not saved; it stays open."),
        });
    }

    fn doc_index(&self, uid: u64) -> Option<usize> {
        self.session.docs.iter().position(|d| d.uid == uid)
    }

    /// Brings drawing `i` to the front.
    fn show(&mut self, i: usize) {
        if self.session.active != i && !self.session.activate(i) {
            log::warn!("the drawing asked about could not be shown");
        }
    }

    /// Closes the first of the queue, drawing `i`, without asking.
    fn close_front(&mut self, i: usize) {
        if let Some(c) = &mut self.closing {
            c.queue.pop_front();
            c.asking = None;
        }
        if let Err(e) = self.run("close", json!({ "index": i })) {
            log::warn!("a drawing did not close: {e}");
        }
    }

    /// Closes drawings until one needs an answer or none is left.
    fn advance_close(&mut self) {
        loop {
            let Some(uid) = self.closing.as_ref().and_then(|c| c.queue.front().copied()) else {
                if self.closing.take().is_some_and(|c| c.quit) {
                    self.quit_confirmed = true;
                    self.quit_requested = true;
                }
                return;
            };
            match self.doc_index(uid) {
                Some(i) if self.session.close_needs_prompt(i) => {
                    self.show(i);
                    if let Some(c) = &mut self.closing {
                        c.asking = Some(uid);
                    }
                    return;
                }
                Some(i) => self.close_front(i),
                None => {
                    if let Some(c) = &mut self.closing {
                        c.queue.pop_front();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own::doc::Drawing;
    use crate::own::session::Session;

    /// Three drawings, the first and last with a line that is not saved.
    fn three() -> CadApp {
        let mut app = CadApp::new(Session::empty(), super::super::Services::default());
        for (name, changed) in [("a", true), ("b", false), ("c", true)] {
            app.session.open_drawing(Drawing::new_metric(), name, None);
            if changed {
                app.cmdline("line 0,0 10,0 ");
            }
        }
        app
    }

    #[test]
    fn quitting_asks_about_each_changed_drawing_and_cancel_keeps_the_program_open() {
        let mut app = three();
        assert!(app.request_quit());
        assert_eq!(app.close_prompt(), Some("a"));
        app.answer_close(Choice::Discard);
        assert_eq!(app.close_prompt(), Some("c"), "the one without changes closed by itself");
        app.answer_close(Choice::Cancel);
        assert!(app.closing.is_none() && !app.quit_requested);
        assert_eq!(app.session.docs.len(), 1);
        assert!(app.request_quit());
        app.answer_close(Choice::Discard);
        assert!(app.quit_requested && !app.request_quit());
    }

    #[test]
    fn a_drawing_that_could_not_be_saved_stays_open() {
        let mut app = three();
        app.request_close(Some(0));
        app.answer_close(Choice::Save);
        assert!(app.closing.is_none());
        assert_eq!(app.session.docs.len(), 3);
        assert!(app.session.log.iter().any(|l| l.contains("it stays open")), "{:?}", app.session.log);
    }
}
