//! The images' generic commands: `images`, `renameimage`, `removeimage`, `placeimage`, `modifyplacedimage`,
//! `deleteplacedimage`, `projectlogo` and `deviceimages`. Adding and replacing one read a file and are the engine's.

use ecad_model::objects::image::{Before, ImageMedia, MAX_DEVICE_IMAGES};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::{
    Device, DeviceId, Document, Image, ImageId, LayerId, Op, PageId, PlacedImage, PlacedImageId, ProjectSettings, Pt, StyleLayer, Word,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::checks::images::Lost;
use crate::commands::input::Point;
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;

fn image_of(doc: &Document, id: ImageId) -> Result<&Image, CmdError> {
    doc.images().get(&id).ok_or_else(|| CmdError::not_found("image", "That image is not in the project; `images` lists them."))
}

fn placed_of(doc: &Document, id: PlacedImageId) -> Result<&PlacedImage, CmdError> {
    doc.placed_images().get(&id).ok_or_else(|| CmdError::not_found("placed image", "That placed image is not in the project; `images` lists them."))
}

// ---------------------------------------------------------------------------------------------
// images

/// Lists the images kept in the project, by name, and where each is used.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct ImagesParams {}

/// A picture's kind and size.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PictureSize {
    /// `image/png` or `image/jpeg`.
    pub media: String,
    /// Width and height in pixels.
    pub px: [u32; 2],
    /// Size in bytes.
    pub bytes: u64,
}

impl PictureSize {
    pub fn new(media: ImageMedia, px: [u32; 2], bytes: u64) -> Self {
        PictureSize { media: media.word().to_string(), px, bytes }
    }
}

impl From<Before> for PictureSize {
    fn from(b: Before) -> Self {
        PictureSize::new(b.media, b.px, b.bytes)
    }
}

/// An image on a page.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PlacedRow {
    pub placed: PlacedImageId,
    pub page: PageId,
    /// The page's number.
    pub number: String,
    /// Its middle, in mm.
    pub at: Point,
    /// Its width and height before the turn, in mm.
    pub width: f64,
    pub height: f64,
    /// Its turn anticlockwise, in degrees.
    pub turn: String,
    /// Its layer's name.
    pub layer: String,
}

/// A device that links to an image.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub device: DeviceId,
    pub tag: String,
}

/// One image kept in the project.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ImageRow {
    pub image: ImageId,
    pub name: String,
    #[serde(flatten)]
    pub kept: PictureSize,
    /// What the file was, when it was made smaller to keep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<PictureSize>,
    /// The pages it is on.
    pub pages: Vec<PlacedRow>,
    /// The devices that link to it.
    pub devices: Vec<DeviceRow>,
    /// Whether it is a logo of the project or of the company.
    pub logo: bool,
    /// The title blocks it is a logo in, by name.
    pub title_blocks: Vec<String>,
    /// `missing` or `damaged` when its picture is lost.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<String>,
}

/// The project's images.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ImagesReply {
    pub images: Vec<ImageRow>,
}
impl Reply for ImagesReply {}

fn placed_row(doc: &Document, id: PlacedImageId, p: &PlacedImage) -> PlacedRow {
    PlacedRow {
        placed: id,
        page: p.page,
        number: ecad_model::document::book::page_number(doc, p.page),
        at: Point(p.at),
        width: p.size[0],
        height: p.size[1],
        turn: p.turn.word().to_string(),
        layer: doc.layers().get(&p.layer).map(|l| l.name.to_string()).unwrap_or_default(),
    }
}

/// `images`: what the project keeps.
pub enum Images {}
impl Request for Images {
    const ID: &'static str = "images";
    type Params = ImagesParams;
    type Reply = ImagesReply;
}

impl Generic for Images {
    const TITLE: &'static str = "Images";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(_: ImagesParams, cx: &mut Cx<'_>) -> Result<Outcome<ImagesReply>, CmdError> {
        let doc = cx.doc;
        let lost = &cx.derived.inputs().lost_images;
        let mut images: Vec<ImageRow> = doc
            .images()
            .iter()
            .map(|(id, i)| ImageRow {
                image: *id,
                name: i.name.to_string(),
                kept: PictureSize::new(i.media, i.px, i.bytes),
                before: i.before.map(PictureSize::from),
                pages: super::placed(doc, *id).into_iter().filter_map(|p| Some(placed_row(doc, p, doc.placed_images().get(&p)?))).collect(),
                devices: super::devices_with(doc, *id)
                    .into_iter()
                    .map(|d| DeviceRow { device: d, tag: crate::devices::tags::tag_words(doc, d) })
                    .collect(),
                logo: crate::images::is_logo(doc, *id),
                title_blocks: super::title_blocks_with(doc, *id).into_iter().map(|(_, n)| n).collect(),
                lost: lost.get(&i.hash).map(|l| if *l == Lost::Missing { "missing" } else { "damaged" }.to_string()),
            })
            .collect();
        images.sort_by_key(|i| i.name.to_lowercase());
        Ok(Outcome::answer(ImagesReply { images }))
    }
}

// ---------------------------------------------------------------------------------------------
// renameimage

/// Gives an image another name. No two images have one name.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenameimageParams {
    /// The image, by its id or name.
    pub image: ImageId,
    /// Its new name.
    pub name: String,
}

/// The image as renamed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RenameimageReply {
    pub image: ImageId,
    pub name: String,
    /// False when it had that name.
    pub changed: bool,
}
impl Reply for RenameimageReply {}

/// `renameimage`: another name for an image.
pub enum Renameimage {}
impl Request for Renameimage {
    const ID: &'static str = "renameimage";
    type Params = RenameimageParams;
    type Reply = RenameimageReply;
}

impl Generic for Renameimage {
    const TITLE: &'static str = "Rename Image";
    const PAGES: Pages = Pages::Any;

    fn run(p: RenameimageParams, cx: &mut Cx<'_>) -> Result<Outcome<RenameimageReply>, CmdError> {
        let before = image_of(cx.doc, p.image)?;
        let name = super::name_of(&p.name)?;
        if super::name_taken(cx.doc, &name, Some(p.image)) {
            return Err(CmdError::refused(format!("Another image is called {name}.")));
        }
        let changed = name != before.name;
        let label = format!("Rename image {} to {name}", before.name);
        let reply = RenameimageReply { image: p.image, name: name.to_string(), changed };
        let after = Image { name, ..before.clone() };
        let op = Op::ModifyImage { id: p.image, before: Box::new(before.clone()), after: Box::new(after) };
        Ok(Outcome::edit_if_any(label, if changed { vec![op] } else { Vec::new() }, reply))
    }
}

// ---------------------------------------------------------------------------------------------
// removeimage

/// Removes an image from the project, and from every page and device it is on, in one step that undo brings back
/// whole. The answer says where it was. Its picture stays in the file for undo and History (see `cleanupimages`).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RemoveimageParams {
    /// The image, by its id or name.
    pub image: ImageId,
}

/// What `removeimage` removed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RemoveimageReply {
    pub name: String,
    /// Where it was used: `page 3`, `-K01`.
    pub used: Vec<String>,
    pub message: String,
}
impl Reply for RemoveimageReply {}

/// `removeimage`: an image out of the project.
pub enum Removeimage {}
impl Request for Removeimage {
    const ID: &'static str = "removeimage";
    type Params = RemoveimageParams;
    type Reply = RemoveimageReply;
}

impl Generic for Removeimage {
    const TITLE: &'static str = "Remove Image";
    const PAGES: Pages = Pages::Any;

    fn run(p: RemoveimageParams, cx: &mut Cx<'_>) -> Result<Outcome<RemoveimageReply>, CmdError> {
        let name = image_of(cx.doc, p.image)?.name.to_string();
        let used = super::used_words(cx.doc, p.image);
        let message = if used.is_empty() {
            format!("Removed image {name}; it was not used. Undo brings it back.")
        } else {
            format!("Removed image {name}, also from {}. Undo brings it back.", used.join(", "))
        };
        let ops = super::removal(cx.doc, p.image);
        Ok(Outcome::edit(format!("Remove image {name}"), ops, RemoveimageReply { name, used, message }).echo_message())
    }
}

// ---------------------------------------------------------------------------------------------
// placeimage, modifyplacedimage, deleteplacedimage

/// Puts an image on a page. With one of width and height the picture keeps its shape; with neither it is placed at 150
/// dots per inch, or smaller to take at most half the sheet each way. It lies under the
/// lines, symbols and texts of the page.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceimageParams {
    /// The image, by its id or name.
    pub image: ImageId,
    /// The page (default: the one shown).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Its middle in mm (default: the middle of the sheet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Its width in mm, before the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Its height in mm, before the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Its turn anticlockwise, in degrees (default 0).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<QuarterTurn>,
    /// The name of its layer (default: the layer new drawing goes on).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
}

/// The image as placed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PlacedReply {
    #[serde(flatten)]
    pub row: PlacedRow,
    /// Whether anything changed.
    pub changed: bool,
    pub message: String,
}
impl Reply for PlacedReply {}

/// Width and height from what was given: a side not given follows the picture's shape.
fn size_of(px: [u32; 2], width: Option<f64>, height: Option<f64>) -> Option<[f64; 2]> {
    let shape = f64::from(px[1]) / f64::from(px[0]);
    match (width, height) {
        (Some(w), Some(h)) => Some([w, h]),
        (Some(w), None) => Some([w, w * shape]),
        (None, Some(h)) => Some([h / shape, h]),
        (None, None) => None,
    }
}

fn layer_named(doc: &Document, name: &str) -> Result<LayerId, CmdError> {
    let name = name.trim();
    let found = doc.layers().iter().find(|(_, l)| l.name.eq_ignore_ascii_case(name)).map(|(k, _)| *k);
    found.ok_or_else(|| CmdError::not_found("layer", format!("No layer is called {name}.")))
}

/// Refuse a place or size that is no length on a sheet, before it is an op.
fn sound(p: PlacedImage) -> Result<PlacedImage, CmdError> {
    match p.problem() {
        Some(why) => Err(CmdError::refused(format!("The image cannot be placed: {why}."))),
        None => Ok(p),
    }
}

/// `placeimage`: an image on a page.
pub enum Placeimage {}
impl Request for Placeimage {
    const ID: &'static str = "placeimage";
    type Params = PlaceimageParams;
    type Reply = PlacedReply;
}

impl Generic for Placeimage {
    const TITLE: &'static str = "Place Image";

    fn run(p: PlaceimageParams, cx: &mut Cx<'_>) -> Result<Outcome<PlacedReply>, CmdError> {
        let doc = cx.doc;
        let image = image_of(doc, p.image)?;
        let page = p.page.or(cx.page).filter(|x| doc.pages().contains_key(x)).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
        let sheet = ecad_model::document::sheet::sheet_of(doc, page);
        let (across_sheet, up_sheet) = (f64::from(sheet.width), f64::from(sheet.height));
        let turn = p.turn.unwrap_or_default();
        let size = size_of(image.px, p.width, p.height).unwrap_or_else(|| super::placed_size(doc, page, image, turn));
        let layer = p.layer.as_deref().map_or(Ok(cx.plain.layer), |l| layer_named(doc, l))?;
        let at = p.at.map_or_else(|| Pt::new(across_sheet / 2.0, up_sheet / 2.0), |a| a.0);
        let placed = sound(PlacedImage { image: p.image, page, at, size, turn, layer })?;
        let id: PlacedImageId = cx.ids.fresh();
        let reply = PlacedReply {
            row: placed_row(doc, id, &placed),
            changed: true,
            message: format!("Placed image {} on page {}.", image.name, ecad_model::document::book::page_number(doc, page)),
        };
        Ok(Outcome::edit(format!("Place image {}", image.name), vec![Op::CreatePlacedImage { id, placed: Box::new(placed) }], reply).echo_message())
    }
}

/// Changes an image on a page: what is not given stays. With one of width and height the other keeps the shape it has.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ModifyplacedimageParams {
    /// The placed image (`placeimage` and `images` give its id).
    pub placed: PlacedImageId,
    /// Another page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
    /// Its middle in mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<Point>,
    /// Its width in mm, before the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// Its height in mm, before the turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    /// Its turn anticlockwise, in degrees.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<QuarterTurn>,
    /// The name of its layer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
}

/// `modifyplacedimage`: move, resize or turn an image on a page.
pub enum Modifyplacedimage {}
impl Request for Modifyplacedimage {
    const ID: &'static str = "modifyplacedimage";
    type Params = ModifyplacedimageParams;
    type Reply = PlacedReply;
}

impl Generic for Modifyplacedimage {
    const TITLE: &'static str = "Change Placed Image";
    const PAGES: Pages = Pages::Any;

    fn run(p: ModifyplacedimageParams, cx: &mut Cx<'_>) -> Result<Outcome<PlacedReply>, CmdError> {
        let doc = cx.doc;
        let before = placed_of(doc, p.placed)?;
        if p.page.is_some_and(|x| !doc.pages().contains_key(&x)) {
            return Err(CmdError::NotFound(ecad_model::Noun::Page));
        }
        let [w, h] = before.size;
        let size = match (p.width, p.height) {
            (Some(width), None) => [width, h * width / w],
            (None, Some(height)) => [w * height / h, height],
            (width, height) => [width.unwrap_or(w), height.unwrap_or(h)],
        };
        let after = sound(PlacedImage {
            image: before.image,
            page: p.page.unwrap_or(before.page),
            at: p.at.map_or(before.at, |a| a.0),
            size,
            turn: p.turn.unwrap_or(before.turn),
            layer: p.layer.as_deref().map_or(Ok(before.layer), |l| layer_named(doc, l))?,
        })?;
        let changed = after != *before;
        let reply = PlacedReply {
            row: placed_row(doc, p.placed, &after),
            changed,
            message: if changed { "Changed.".to_string() } else { "Nothing changed.".into() },
        };
        let op = Op::ModifyPlacedImage { id: p.placed, before: Box::new(before.clone()), after: Box::new(after) };
        let label = format!("Change image {}", image_of(doc, before.image)?.name);
        Ok(Outcome::edit_if_any(label, if changed { vec![op] } else { Vec::new() }, reply))
    }
}

/// Takes an image off a page. The image stays in the project.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeleteplacedimageParams {
    /// The placed image (`placeimage` and `images` give its id).
    pub placed: PlacedImageId,
}

/// What was taken off its page.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeleteplacedimageReply {
    pub image: ImageId,
    pub page: PageId,
}
impl Reply for DeleteplacedimageReply {}

/// `deleteplacedimage`: an image off a page.
pub enum Deleteplacedimage {}
impl Request for Deleteplacedimage {
    const ID: &'static str = "deleteplacedimage";
    type Params = DeleteplacedimageParams;
    type Reply = DeleteplacedimageReply;
}

impl Generic for Deleteplacedimage {
    const TITLE: &'static str = "Delete Placed Image";
    const PAGES: Pages = Pages::Any;

    fn run(p: DeleteplacedimageParams, cx: &mut Cx<'_>) -> Result<Outcome<DeleteplacedimageReply>, CmdError> {
        let placed = placed_of(cx.doc, p.placed)?;
        let label = format!("Take image {} off its page", image_of(cx.doc, placed.image)?.name);
        let reply = DeleteplacedimageReply { image: placed.image, page: placed.page };
        Ok(Outcome::edit(label, vec![Op::DeletePlacedImage { id: p.placed, placed: Box::new(placed.clone()) }], reply))
    }
}

// ---------------------------------------------------------------------------------------------
// projectlogo

/// Sets the project's logo, or the company's: an image shown on the cover and in the logo box of every title block that has no logo of its
/// own, as large as fits with its shape kept. Without `image` there is none. A project with no logo shows the company's.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct ProjectlogoParams {
    /// The image, by its id or name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageId>,
    /// The image in its place on a print in Black, by its id or name. Without it the logo prints in grey.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub black: Option<ImageId>,
    /// Whose: `project` (without it), or `standard` for the company's, kept with its standard in this project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>")]
    pub layer: Option<StyleLayer>,
}

/// The logo as it is now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ProjectlogoReply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<ImageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub black: Option<ImageId>,
    /// False when it was so already.
    pub changed: bool,
}
impl Reply for ProjectlogoReply {}

/// `projectlogo`: the image that is the project's logo, or the company's.
pub enum Projectlogo {}
impl Request for Projectlogo {
    const ID: &'static str = "projectlogo";
    type Params = ProjectlogoParams;
    type Reply = ProjectlogoReply;
}

impl Generic for Projectlogo {
    const TITLE: &'static str = "Project Logo";
    const PAGES: Pages = Pages::Any;

    fn run(p: ProjectlogoParams, cx: &mut Cx<'_>) -> Result<Outcome<ProjectlogoReply>, CmdError> {
        if p.image.is_none() && p.black.is_some() {
            return Err(CmdError::input("A logo for Black printing needs a logo: give `image` too."));
        }
        if let Some(id) = p.black {
            image_of(cx.doc, id)?;
        }
        let company = p.layer == Some(StyleLayer::Standard);
        let whose = if company { "Company" } else { "Project" };
        let label = match p.image {
            Some(id) => format!("{whose} logo {}", image_of(cx.doc, id)?.name),
            None => format!("Take the {} logo away", whose.to_lowercase()),
        };
        let op = if company {
            crate::styles::commands::styles::needs_standard(cx.doc)?;
            let (id, before) = cx.doc.company_library().ok_or(CmdError::refused("The project has no company's standard."))?;
            let mut after = before.clone();
            if let Some(c) = &mut after.copy {
                (c.logo, c.logo_black) = (p.image, p.black);
            }
            (after != *before).then(|| Op::SetLibrary { id, before: Some(Box::new(before.clone())), after: Some(Box::new(after)) })
        } else {
            let before = cx.doc.settings().clone();
            let after = ProjectSettings { logo: p.image, logo_black: p.black, ..before.clone() };
            (after != before).then_some(Op::SetProjectSettings { before, after })
        };
        let changed = op.is_some();
        Ok(Outcome::edit_if_any(label, op.into_iter().collect(), ProjectlogoReply { image: p.image, black: p.black, changed }))
    }
}

// ---------------------------------------------------------------------------------------------
// deviceimages

/// The images of a device (a photo, a nameplate, a switch setting): sets the whole list, in order. Without `images` it
/// reads it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeviceimagesParams {
    /// The device.
    pub device: DeviceId,
    /// Its images, by id or name; an empty list takes them all off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub images: Option<Vec<ImageId>>,
}

/// An image a device links to.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeviceImage {
    pub image: ImageId,
    pub name: String,
}

/// A device's images now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeviceimagesReply {
    pub tag: String,
    pub images: Vec<DeviceImage>,
    /// Whether the list changed.
    pub changed: bool,
}
impl Reply for DeviceimagesReply {}

/// `deviceimages`: the pictures of a device.
pub enum Deviceimages {}
impl Request for Deviceimages {
    const ID: &'static str = "deviceimages";
    type Params = DeviceimagesParams;
    type Reply = DeviceimagesReply;
}

impl Generic for Deviceimages {
    const TITLE: &'static str = "Device Images";
    const PAGES: Pages = Pages::Any;

    fn run(p: DeviceimagesParams, cx: &mut Cx<'_>) -> Result<Outcome<DeviceimagesReply>, CmdError> {
        let doc = cx.doc;
        let before = doc.devices().get(&p.device).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
        let mut images: Vec<ImageId> = Vec::new();
        for i in p.images.unwrap_or_else(|| before.images.clone()) {
            image_of(doc, i)?;
            if !images.contains(&i) {
                images.push(i);
            }
        }
        if images.len() > MAX_DEVICE_IMAGES {
            return Err(CmdError::refused(format!("A device has at most {MAX_DEVICE_IMAGES} images.")));
        }
        let changed = images != before.images;
        let tag = crate::devices::tags::tag_words(doc, p.device);
        let rows = images.iter().filter_map(|i| Some(DeviceImage { image: *i, name: doc.images().get(i)?.name.to_string() })).collect();
        let reply = DeviceimagesReply { tag: tag.clone(), images: rows, changed };
        let after = Device { images, ..before.clone() };
        let op = Op::ModifyDevice { id: p.device, before: before.clone(), after };
        Ok(Outcome::edit_if_any(format!("Images of {tag}"), if changed { vec![op] } else { Vec::new() }, reply))
    }
}
