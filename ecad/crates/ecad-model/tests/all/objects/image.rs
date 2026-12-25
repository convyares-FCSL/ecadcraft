//! Images and where they are placed: what a commit refuses, and the stored forms. That each op is undone by its
//! inverse is tested with the other ops (`document::incremental`).

use ecad_model::objects::image::{AssetHash, ImageMedia, MAX_DEVICE_IMAGES};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::{Author, Device, DeviceId, IdAllocator, Image, ImageId, Layer, LayerId, Ledger, Op, Page, PageId, PlacedImage, PlacedImageId, Pt};

struct Fx {
    l: Ledger,
    ids: IdAllocator,
    page: PageId,
    layer: LayerId,
    device: DeviceId,
    image: ImageId,
}

fn logo() -> Image {
    Image { name: "Logo".parse().unwrap(), hash: AssetHash([7; 32]), media: ImageMedia::Png, px: [600, 200], bytes: 4_100, before: None }
}

fn fx() -> Fx {
    let mut ids = IdAllocator::seeded(32);
    let mut l = Ledger::new(32);
    let (page, layer, device, image) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    l.commit(
        Author::User,
        "setup",
        vec![
            Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
            Op::AddLayer { id: layer, layer: Layer { name: "0".parse().unwrap() } },
            Op::CreateDevice { id: device, device: Device::default() },
            Op::CreateImage { id: image, image: Box::new(logo()) },
        ],
    )
    .unwrap();
    Fx { l, ids, page, layer, device, image }
}

fn placed(f: &Fx) -> PlacedImage {
    PlacedImage { image: f.image, page: f.page, at: Pt::new(100.0, 50.0), size: [60.0, 20.0], turn: QuarterTurn::R0, layer: f.layer }
}

#[test]
fn an_image_on_a_page_needs_its_image_its_page_and_its_layer() {
    let mut f = fx();
    let id: PlacedImageId = f.ids.fresh();
    let good = placed(&f);
    for (bad, said) in [
        (PlacedImage { image: ImageId(9), ..good.clone() }, "image"),
        (PlacedImage { page: PageId(9), ..good.clone() }, "page"),
        (PlacedImage { layer: LayerId(9), ..good.clone() }, "layer"),
        (PlacedImage { size: [0.0, 20.0], ..good.clone() }, "size"),
        (PlacedImage { at: Pt::new(f64::NAN, 0.0), ..good.clone() }, "position"),
    ] {
        let e = f.l.commit(Author::User, "place", vec![Op::CreatePlacedImage { id, placed: Box::new(bad) }]).unwrap_err().to_string();
        assert!(e.contains(said), "{said}: {e}");
    }
    f.l.commit(Author::User, "place", vec![Op::CreatePlacedImage { id, placed: Box::new(good) }]).unwrap();
    // Neither its image nor its page goes on its own.
    let before = f.l.document().clone();
    assert!(f.l.commit(Author::User, "del", vec![Op::DeleteImage { id: f.image, image: Box::new(logo()) }]).is_err());
    let page = before.pages()[&f.page].clone();
    assert!(f.l.commit(Author::User, "rm", vec![Op::RemovePage { id: f.page, page, index: 0 }]).is_err());
    assert_eq!(f.l.document(), &before);
}

#[test]
fn a_device_links_to_images_that_are_there_each_once_and_not_too_many() {
    let mut f = fx();
    let link = |images: Vec<ImageId>, f: &mut Fx| {
        let op = Op::ModifyDevice { id: f.device, before: Device::default(), after: Device { images, ..Device::default() } };
        f.l.commit(Author::User, "link", vec![op])
    };
    let image = f.image;
    assert!(link(vec![ImageId(9)], &mut f).is_err());
    assert!(link(vec![image, image], &mut f).is_err());
    assert!(link(vec![image; MAX_DEVICE_IMAGES + 1], &mut f).is_err());
    link(vec![image], &mut f).unwrap();
    assert!(f.l.commit(Author::User, "del", vec![Op::DeleteImage { id: image, image: Box::new(logo()) }]).is_err(), "a device has it");
}

#[test]
fn the_stored_forms_are_read_strictly_and_leave_out_what_is_as_usual() {
    let f = fx();
    let v = serde_json::to_value(placed(&f)).unwrap();
    assert!(v.get("turn").is_none(), "{v}");
    assert!(serde_json::to_value(Device::default()).unwrap().get("images").is_none());
    let mut more = v.clone();
    more["extra"] = serde_json::json!(1);
    assert!(serde_json::from_value::<PlacedImage>(more).is_err());
    assert_eq!(serde_json::from_value::<PlacedImage>(v).unwrap(), placed(&f));
    let mut v = serde_json::to_value(logo()).unwrap();
    assert!(v.get("before").is_none(), "{v}");
    v["media"] = serde_json::json!("image/gif");
    assert!(serde_json::from_value::<Image>(v).is_err());
}
