//! Reading what is typed of a part: its web addresses, its pack sizes and where the BOM lists it.

use ecad_model::naming::web::WebAddress;
use ecad_model::objects::bom::PackSizes;
use ecad_model::objects::parts::OnBom;

use crate::error::CmdError;

/// The web address typed in `field` (blank: none).
///
/// # Errors
/// Anything but an `http://` or `https://` address, in words.
pub(crate) fn web_address(field: &str, v: Option<&str>) -> Result<Option<WebAddress>, CmdError> {
    v.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| WebAddress::new(v).map_err(|e| CmdError::refused(format!("{field} is refused: {e}."))))
        .transpose()
}

/// Pack sizes as typed: `10`, or several with commas between them (`1, 5, 10`), each a whole number of pieces or metres,
/// 1 to [`ecad_model::objects::loose_part::MAX_PACK`]. Blank: none.
///
/// # Errors
/// Anything else, in words.
pub fn parse_packs(text: &str) -> Result<PackSizes, CmdError> {
    PackSizes::parse(text).ok_or_else(|| CmdError::refused(pack_words()))
}

/// What a pack size may be, in words.
pub(crate) fn pack_words() -> String {
    use ecad_model::objects::bom::MAX_PACK_SIZES;
    use ecad_model::objects::loose_part::MAX_PACK;
    format!("Pack sizes are whole numbers, 1 to {MAX_PACK}, with commas between them (1, 5, 10), at most {MAX_PACK_SIZES}.")
}

/// Where the BOM lists a part, as typed: `listed`, `consumables` or `left_out`.
///
/// # Errors
/// Any other word.
pub(crate) fn parse_on_bom(text: &str) -> Result<OnBom, CmdError> {
    <OnBom as ecad_model::Word>::parse(text.trim())
        .ok_or_else(|| CmdError::refused(format!("`on_bom` is {}.", <OnBom as ecad_model::Word>::WORDS.join(", "))))
}

/// Where the BOM lists device `d`'s main part with nothing chosen: a busbar with the Consumables.
pub(crate) fn main_unset(d: &ecad_model::Device) -> OnBom {
    if matches!(d.device_type, ecad_model::objects::devices::DeviceType::Busbar(_)) { OnBom::Consumables } else { OnBom::Listed }
}

/// Where the BOM lists device `d`'s main part: as chosen, else as what it is.
pub(crate) fn main_on_bom(d: &ecad_model::Device) -> OnBom {
    d.main.as_deref().and_then(|m| m.on_bom).unwrap_or_else(|| main_unset(d))
}
