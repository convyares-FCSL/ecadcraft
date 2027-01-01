//! The command line that carries out an edit of a strip's row in the Device panel.

use ecad_model::DeviceId;
use ecad_model::objects::parts::PartField;

use crate::terminal_strips::parts::{BAR_LENGTH_ROW, JUMPER_ROW, MARKER_CARD_ROW, OFFER_ROW, PART_ROW, TERMINAL_ROW};

/// The command line a strip's panel row writes, for the rows this module keys (none for another key).
pub fn edit_line(c: DeviceId, key: &str, value: Option<&str>) -> Option<String> {
    use crate::commands::request::line;
    use crate::terminal_strips::commands::accessories::{JumperBarParam, JumperParams, Jumperbar, WordsParam};
    use crate::terminal_strips::commands::strip::{Strip, StripParams, Strippart, StrippartParams};
    use ecad_model::naming::words::Word;
    let v = value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string);
    let number = |v: &Option<String>| -> Option<Option<u32>> {
        match v {
            None => Some(None),
            Some(t) => t.parse().ok().map(Some),
        }
    };
    let strip = || StripParams { strip: Some(c), ..StripParams::default() };
    match key {
        OFFER_ROW => return line::<Strip>(&StripParams { offer: Some(v), ..strip() }).ok(),
        BAR_LENGTH_ROW => return line::<Strip>(&StripParams { bar_length: Some(number(&v)?), ..strip() }).ok(),
        MARKER_CARD_ROW => return line::<Strip>(&StripParams { marker_card: Some(number(&v)?), ..strip() }).ok(),
        _ => {}
    }
    if let Some(n) = key.strip_prefix(JUMPER_ROW).and_then(|n| n.parse::<u64>().ok()) {
        let p = JumperParams {
            jumper_bar: Some(JumperBarParam { strip: Some(c), n: Some(n) }),
            positions: v.map(WordsParam::Text),
            delete: value.is_none_or(|t| t.trim().is_empty()).then_some(true),
            ..JumperParams::default()
        };
        return line::<Jumperbar>(&p).ok();
    }
    let (item, field) = key.strip_prefix(PART_ROW)?.rsplit_once('.')?;
    let field = PartField::parse(field)?;
    let mut p = StrippartParams { strip: Some(c), ..StrippartParams::default() };
    if let Some(n) = item.strip_prefix("jumper_bar.") {
        p.jumper_bar = Some(n.parse().ok()?);
    } else if let Some(l) = item.strip_prefix(TERMINAL_ROW) {
        p.at = Some(l.to_string());
    } else {
        p.item = Some(item.to_string());
    }
    match field {
        PartField::Manufacturer => p.manufacturer = Some(v),
        PartField::ManufacturerPartNo => p.manufacturer_part_no = Some(v),
        PartField::Supplier => p.supplier = Some(v),
        PartField::SupplierPartNo => p.supplier_part_no = Some(v),
        PartField::Description => p.description = Some(v),
        PartField::Datasheet => p.datasheet = Some(v),
        PartField::Link => p.link = Some(v),
        PartField::PackSize => p.pack_size = Some(v),
        PartField::OnBom => p.on_bom = Some(v.as_deref().and_then(ecad_model::naming::words::Word::parse)),
        PartField::WireSizes => p.wire_sizes = Some(v),
        PartField::Qty => p.qty = Some(v.map(crate::commands::input::TextOrNumber::Text)),
        PartField::Unit | PartField::StockLength => return None,
    }
    line::<Strippart>(&p).ok()
}
