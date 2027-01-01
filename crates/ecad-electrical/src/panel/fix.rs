//! What the button of a panel row of the Checks list does: its words, and the command it names. It carries nothing out.

use ecad_model::objects::panel::{Face, Scale};
use ecad_model::{DeviceId, PageId, PanelItemId, Word};

/// A panel row's fix: each button runs one command, one transaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelFix {
    /// **Close up** the footprints on a rail (`closeup`).
    CloseUp(PanelItemId),
    /// **Use 1:5**: the page's scale that fits (`pageprops scale`).
    UseScale(PageId, Scale),
    /// **Move to this panel** (the enclosure's location: `panelmove` by nothing with `location: move`) or
    /// **Remove from panel** (`removefootprint`).
    FootprintLocation(DeviceId),
    /// **Delete** the dimension (`deletepanelitem`).
    Delete(PanelItemId),
    /// **Show it on page 5**: the face joins the views of the page (`pageprops show`).
    ShowFace(PageId, Face),
}

impl PanelFix {
    /// The buttons' words.
    pub fn labels(self) -> Vec<String> {
        match self {
            PanelFix::CloseUp(_) => vec!["Close up".into()],
            PanelFix::UseScale(_, s) => vec![format!("Use {}", s.word())],
            PanelFix::FootprintLocation(_) => vec!["Move to this panel".into(), "Remove from panel".into()],
            PanelFix::Delete(_) => vec!["Delete".into()],
            PanelFix::ShowFace(..) => vec!["Show it on the layout page".into()],
        }
    }

    /// The command and parameters of button `k` (one transaction); `None` past the last button.
    pub fn command(self, k: usize) -> Option<(&'static str, serde_json::Value)> {
        use serde_json::json;
        Some(match (self, k) {
            (PanelFix::CloseUp(r), 0) => ("closeup", json!({"item": r.hex()})),
            (PanelFix::UseScale(p, s), 0) => ("pageprops", json!({"page": p.hex(), "scale": s.word()})),
            (PanelFix::FootprintLocation(d), 0) => ("panelmove", json!({"device": d.hex(), "by": [0, 0], "location": "move"})),
            (PanelFix::FootprintLocation(d), 1) => ("removefootprint", json!({"device": d.hex()})),
            (PanelFix::Delete(r), 0) => ("deletepanelitem", json!({"item": r.hex()})),
            (PanelFix::ShowFace(p, f), 0) => ("pageprops", json!({"page": p.hex(), "show": [f.word()]})),
            _ => return None,
        })
    }

    /// Button `k` as one command line (the Checks panel runs it through the command path).
    pub fn line(self, k: usize) -> Option<String> {
        self.command(k).map(|(c, p)| format!("{c} {p}"))
    }
}
