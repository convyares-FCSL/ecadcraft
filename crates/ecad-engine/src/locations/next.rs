//! What the Location Box tool asks of a box once it is drawn: a location or a function, which one, and where its name goes.
//!
//! The choice is a session default of the project. The running tool shows it on the page and takes it at Enter, and the
//! window's card changes it. Where the name goes stays for the next box; what the box says is asked each time. An agent's
//! `locationbox` names everything itself and never reads it.

use ecad_electrical::locations::designations::Aspect;
use ecad_electrical::locations::name_place::Said;
use ecad_model::BoxLabel;

/// What the box being drawn will say, and where.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// Whether it is for a location or a function.
    pub aspect: Aspect,
    /// The location or function chosen, one of the project's or a new one, in full; `None`: none yet.
    pub designation: Option<String>,
    /// The description typed for a new one.
    pub description: String,
    /// Where its name goes.
    pub label: BoxLabel,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { aspect: Aspect::Location, designation: None, description: String::new(), label: BoxLabel::default() }
    }
}

impl Choice {
    /// For `aspect`, with nothing chosen yet.
    pub fn ask(&mut self, aspect: Aspect) {
        *self = Choice { aspect, label: self.label, ..Choice::default() };
    }

    /// Say `designation`; a description typed for another goes.
    pub fn choose(&mut self, designation: String) {
        if self.designation.as_ref() != Some(&designation) {
            self.designation = Some(designation);
            self.description.clear();
        }
    }

    pub(crate) fn said(&self) -> Said<'_> {
        Said { aspect: self.aspect, designation: self.designation.as_deref(), description: Some(&self.description) }
    }
}
