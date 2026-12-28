// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Requests to the open window from outside it (an agent, a test): a picture of the window. Everything else goes through
//! the engine, without a window.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::time::Duration;

use base64::Engine as _;
use craft_automation::screenshot::{self, DocumentId, Finished, ScreenshotRequest};
use craft_ui::runtime::windows::WindowHost;
use serde_json::{Value, json};
use web_time::Instant;

use super::CadApp;

/// A request and where its answer goes.
pub struct ControlRequest {
    pub method: String,
    pub params: Value,
    pub reply: Sender<Value>,
    state: Arc<AtomicU8>,
}

/// The states of a [`ControlRequest`], which the window and whoever waits for the answer share.
const QUEUED: u8 = 0;
const STARTED: u8 = 1;
const CANCELLED: u8 = 2;

impl ControlRequest {
    pub fn new(method: impl Into<String>, params: Value) -> (Self, PendingReply) {
        let (reply, answer) = std::sync::mpsc::channel();
        let state = Arc::new(AtomicU8::new(QUEUED));
        (Self { method: method.into(), params, reply, state: Arc::clone(&state) }, PendingReply { answer, state })
    }

    /// Marks it as started. `false`: nobody waits for it any more and it must not run, because the client was told so and
    /// may send it again.
    pub fn begin(&self) -> bool {
        self.state.compare_exchange(QUEUED, STARTED, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }
}

/// The answer to a [`ControlRequest`], to wait for.
pub struct PendingReply {
    answer: Receiver<Value>,
    state: Arc<AtomicU8>,
}

impl PendingReply {
    fn cancel(&self) -> bool {
        self.state.compare_exchange(QUEUED, CANCELLED, Ordering::AcqRel, Ordering::Acquire).is_ok()
    }

    /// The answer, or after `timeout` an error whose `state` says whether the request can still have done something:
    /// `not-run` or `may-have-run`.
    pub fn wait(self, timeout: Duration) -> Value {
        if let Ok(answer) = self.answer.recv_timeout(timeout) {
            return answer;
        }
        if self.cancel() {
            return json!({"ok": false, "error": "timeout", "state": "not-run"});
        }
        // It may have come just now.
        self.answer.try_recv().unwrap_or_else(|_| json!({"ok": false, "error": "timeout", "state": "may-have-run"}))
    }

    /// The answer if there is one, without waiting.
    pub fn try_reply(&self) -> Option<Value> {
        match self.answer.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(json!({"ok": false, "error": "the app dropped the request"})),
        }
    }
}

impl Drop for PendingReply {
    /// A request nobody waits for any more does not start.
    fn drop(&mut self) {
        self.cancel();
    }
}

impl CadApp {
    /// Takes the requests that have come.
    pub(super) fn take_requests(&mut self, ctx: &egui::Context) {
        while let Some(request) = self.control_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            if !request.begin() {
                continue;
            }
            if request.method != "ui.screenshot" {
                answer(&request.reply, json!({"ok": false, "error": format!("unknown method {}", request.method)}));
                continue;
            }
            static NEXT: AtomicU64 = AtomicU64::new(1);
            let mut wanted = ScreenshotRequest::new(NEXT.fetch_add(1, Ordering::Relaxed), egui::ViewportId::ROOT, request.reply);
            wanted.document = self.shown_document();
            wanted.settle_ms = screenshot::settle_ms(ctx.global_style().animation_time);
            if let Err((reply, error)) = self.captures.admit(wanted, Instant::now()) {
                answer(&reply, json!({"ok": false, "error": error}));
            }
        }
        if self.captures.any_pending() {
            self.captures.note_windows(&WindowHost::of(ctx), self.shown_document());
            let done = self.captures.drain(Instant::now(), self.shown_document());
            finish(done);
            ctx.request_repaint();
        }
    }

    /// Asks for the pictures that are due. At the end of a pass that is shown.
    pub(super) fn ask_for_pictures(&mut self, ctx: &egui::Context) {
        if !self.captures.any_unissued() || craft_ui::runtime::frame::will_rerun(ctx) {
            return;
        }
        self.captures.note_pass();
        let done = self.captures.issue(&WindowHost::of(ctx), Instant::now(), self.shown_document());
        finish(done);
        ctx.request_repaint();
    }

    /// What the window shows, so a picture is not taken of something else than was asked.
    fn shown_document(&self) -> Option<DocumentId> {
        self.session.state().ok().map(|st| DocumentId::new(st.uid, st.revision))
    }
}

/// Whoever asked may have gone; then nobody misses the answer.
fn answer(to: &Sender<Value>, value: Value) {
    if to.send(value).is_err() {
        log::debug!("an answer nobody waited for");
    }
}

fn finish(done: Vec<Finished>) {
    for f in done {
        let value = match f.result.and_then(|image| png(&image).map(|png| (image, png)).map_err(|e| e.to_string())) {
            Ok((image, png)) => {
                let [width, height] = image.size;
                let picture = base64::engine::general_purpose::STANDARD.encode(&png);
                json!({"ok": true, "result": {"pngBase64": picture, "width": width, "height": height, "bytes": png.len()}})
            }
            Err(error) => json!({"ok": false, "error": error}),
        };
        if let Some(reply) = &f.reply {
            answer(reply, value);
        }
    }
}

fn png(image: &egui::ColorImage) -> std::io::Result<Vec<u8>> {
    let rgba: Vec<u8> = image.pixels.iter().flat_map(egui::Color32::to_srgba_unmultiplied).collect();
    let [width, height] = image.size;
    screenshot::encode_png(width, height, &rgba).map_err(std::io::Error::other)
}

/// Writes `image` to `path` as a PNG.
///
/// # Errors
/// It cannot be encoded, or the file cannot be written.
pub fn save_picture(image: &egui::ColorImage, path: &std::path::Path) -> std::io::Result<()> {
    std::fs::write(path, png(image)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_nobody_waits_for_does_not_run() {
        let (request, reply) = ControlRequest::new("ui.screenshot", Value::Null);
        assert_eq!(reply.wait(Duration::ZERO)["state"], "not-run");
        assert!(!request.begin());
        let (request, reply) = ControlRequest::new("ui.screenshot", Value::Null);
        assert!(request.begin());
        assert_eq!(reply.wait(Duration::ZERO)["state"], "may-have-run");
    }

    #[test]
    fn an_unknown_request_is_answered_with_an_error() {
        let mut page = super::super::testing::Page::new();
        let (tx, rx) = std::sync::mpsc::channel();
        page.app.control_rx = Some(rx);
        let (request, reply) = ControlRequest::new("ui.menu", Value::Null);
        assert!(tx.send(request).is_ok());
        page.wait(0.0);
        assert!(reply.try_reply().is_some_and(|r| r["ok"] == false && r["error"].as_str().is_some_and(|e| e.contains("ui.menu"))));
    }
}
