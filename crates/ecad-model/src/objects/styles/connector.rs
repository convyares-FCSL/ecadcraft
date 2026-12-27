//! Connector types a project saved: the `connector` catalogue's typed record. A saved type is a pattern a new connector is
//! filled in from: its connector type, pin names, what each pin carries, what it is bought as and how it is drawn.
//!
//! A connector takes a copy and does not name the pattern, so a change to one reaches no connector already drawn. It stands by
//! itself: it names nothing else the project holds, so another project can take it as it is. What it means for a placement is
//! `ecad-electrical`'s `connectors::saved`.

use serde::{Deserialize, Serialize};

use crate::objects::devices::Connector;
use crate::objects::parts::{Accessory, PartLine};

crate::word_enum! {
    /// How a new connector's pins are drawn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ConnectorLayout {
        /// All in a row, at one point.
        Row,
        /// One on each wire a line crosses.
        Pins,
    }
}

/// A saved connector type.
///
/// # Semantics
/// - `connector` is what a connector made from it has. `pin_names` names every pin, in order, so its `pins` is left out.
/// - `part` is what the whole connector is bought as, both halves under one number; blank where the halves have parts of their own.
/// - `accessories` are the pieces bought with it, each with its half. A type of one's own is there by its name
///   ([`crate::objects::parts::PartType::Custom`]), never by the project's entry.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedConnector {
    pub connector: Connector,
    #[serde(default, skip_serializing_if = "PartLine::is_blank")]
    pub part: PartLine,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<Accessory>,
    /// How it is drawn; blank: as the project's default says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<ConnectorLayout>,
}

impl SavedConnector {
    /// Every pin's name, in order.
    pub fn pins(&self) -> Vec<String> {
        self.connector.pin_names.iter().map(ToString::to_string).collect()
    }

    /// The fields it sets, as `(key, stored text)`.
    pub fn entries(&self) -> Vec<(String, String)> {
        let x = &self.connector;
        let mut out = vec![("family".to_string(), x.family.word().to_string())];
        let mut put = |key: &str, value: Option<String>| out.extend(value.map(|v| (key.to_string(), v)));
        put("pin_names", x.value("pin_names"));
        for (pin, text) in &x.pin_descriptions {
            put(&format!("pin.{pin}.description"), Some(text.to_string()));
        }
        put("rated_current", x.rated_current.map(|v| v.0.to_string()));
        put("rated_voltage", x.rated_voltage.map(|v| v.0.to_string()));
        put("ip_rating", x.ip_rating.as_ref().map(ToString::to_string));
        put("cross_section_max", x.cross_section_max.map(|v| v.0.to_string()));
        let named = |line: &PartLine| Some(line.named()).filter(|n| !n.is_empty());
        put("part", named(&self.part));
        put("socket", named(&x.socket));
        put("plug", named(&x.plug));
        let pieces: Vec<String> = self.accessories.iter().map(|a| a.line.named()).collect();
        put("accessories", (!pieces.is_empty()).then(|| pieces.join(", ")));
        put("layout", self.layout.map(|l| crate::naming::words::Word::word(l).to_string()));
        out
    }
}
