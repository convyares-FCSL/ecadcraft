//! The project's own fields on the pages of Settings, written when they are left: another field or page is gone to, Enter is
//! pressed, or a choice is picked. Each part of [`ProjectProps`] is one command line and one step to undo; Esc in a box puts
//! back what the project holds. What the project refuses stays as typed, with why beside it, and is not sent again until it
//! is changed.
//!
//! The copy follows the project: after each change, from here or from elsewhere, it is taken again and keeps what is typed.

use ecad_drawing_style::text::commands::Textstyle;
use ecad_electrical::devices::commands::devices::{Tagsettings, TagsettingsParams};
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_electrical::wires::commands::nets::{Wiresettings, WiresettingsParams};
use eframe::egui;

use crate::settings::Section;
use crate::settings::sheets::{Part, Popout, ProjectProps, Refused, WireLabels};
use crate::settings::text_styles::TextSection;
use crate::shell::app::App;

impl App {
    /// The copy of the project's own fields as the page shown needs it: taken when there is none, and again when the project
    /// has changed.
    pub(crate) fn follow_project_props(&mut self, popout: Popout) {
        let now = (self.seen.project_serial, self.change_count());
        match &self.dialogs.project_props {
            Some(d) if d.popout == popout && d.seen == now => {}
            Some(d) if d.popout == popout && d.seen.0 == now.0 => self.renew_project_props(&[]),
            _ => self.fill_project_props(popout),
        }
    }

    /// Take the copy from `projectprops {}` (reads only), with what the page shown needs besides.
    pub fn fill_project_props(&mut self, popout: Popout) {
        let read_only = self.header().read_only;
        let seen = (self.seen.project_serial, self.change_count());
        let unit = self.length_unit();
        let mut d = match self.call::<Projectprops>(ProjectpropsParams::default()) {
            Ok(v) => ProjectProps::from_reply(&v, unit, read_only, popout),
            Err(e) => return self.cad.session.echo(e.to_string()),
        };
        d.seen = seen;
        if popout == Popout::Settings && self.settings.section == Section::Text {
            d.text = self.call::<Textstyle>(Default::default()).ok().map(|t| TextSection::from_reply(&t));
            if let Ok(tags) = self.call::<Tagsettings>(TagsettingsParams::default()) {
                d.fill_letters(tags.letter_words);
            }
        }
        if popout == Popout::Settings && self.settings.section == Section::Wires {
            d.labels = self.call::<Wiresettings>(WiresettingsParams::default()).ok().map(|w| WireLabels::from_reply(&w));
        }
        self.dialogs.project_props = Some(d);
    }

    /// Take the copy again, keeping what is typed and not among `written`.
    fn renew_project_props(&mut self, written: &[Part]) {
        let Some(old) = self.dialogs.project_props.take() else { return };
        self.fill_project_props(old.popout);
        match &mut self.dialogs.project_props {
            Some(d) => d.keep(old, written),
            none => *none = Some(old),
        }
    }

    /// Write what was left since the last frame, once the page has drawn.
    pub(crate) fn settle_project_props(&mut self, ctx: &egui::Context) {
        let now = crate::shell::keys::text_box_has_keyboard(ctx).then(|| ctx.memory(|m| m.focused())).flatten();
        let was = std::mem::replace(&mut self.settings.typed_in, now);
        let left = was.is_some() && was != now;
        // Esc left the box: what the project holds comes back.
        if left && ecad_widgets::keys::take_escape(ctx) {
            if let Some(d) = self.dialogs.project_props.take() {
                self.fill_project_props(d.popout);
            }
            return;
        }
        if left || now.is_none() {
            self.save_project_props();
        }
    }

    /// Write each part of the copy that differs from the project. One that was refused is tried again once it is changed.
    pub(crate) fn save_project_props(&mut self) {
        let serial = self.seen.project_serial;
        let Some(d) = self.dialogs.project_props.as_mut().filter(|d| !d.read_only && d.seen.0 == serial) else { return };
        let (changes, before) = (d.changes(), std::mem::take(&mut d.refused));
        let (mut written, mut refused) = (Vec::new(), Vec::new());
        for change in changes {
            let part = change.part;
            let (line, why) = match change.line {
                Err(why) => (None, why.to_string()),
                Ok(line) => match before.iter().find(|r| r.is(&part, &line)) {
                    Some(r) => (Some(line), r.why.clone()),
                    None => match self.run_line(&line) {
                        Some(why) => (Some(line), why),
                        None => {
                            written.push(part);
                            continue;
                        }
                    },
                },
            };
            refused.push(Refused::new(part, line, why));
        }
        if let Some(d) = &mut self.dialogs.project_props {
            d.refused = refused;
        }
        if !written.is_empty() {
            self.renew_project_props(&written);
        }
    }

    /// Write what is typed in a page that goes away, and let go of the copy. What is refused is said at the command line.
    pub(crate) fn drop_project_props(&mut self) {
        if self.project_open() {
            self.save_project_props();
        }
        for r in self.dialogs.project_props.take().into_iter().flat_map(|d| d.refused) {
            self.cad.session.echo(r.why);
        }
        self.settings.typed_in = None;
    }
}
