//! Pictures made here for the tests.

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, Metadata, encode};

/// What stands for a camera's private data in the pictures of [`with_camera_data`].
pub(super) const SECRET: &[u8] = b"SECRETCAMERA!";

fn image(w: u32, h: u32, layout: ChannelLayout, pixel: impl Fn(u32, u32) -> Vec<u8>) -> Image {
    let bytes = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).flat_map(|(x, y)| pixel(x, y)).collect();
    Image::from_u8(w, h, layout, bytes).unwrap()
}

/// As a camera sees: a slow change of tone with grain, its left half red and its right half blue.
fn scene(w: u32, h: u32) -> Image {
    let grain = |x: u32, y: u32| (x.wrapping_mul(7_919) ^ y.wrapping_mul(104_729)).wrapping_mul(2_654_435_761) >> 28;
    image(w, h, ChannelLayout::Rgb, move |x, y| {
        let tone = (40 + y * 40 / h + grain(x, y)) as u8;
        if x < w / 2 { vec![200, tone, tone] } else { vec![tone, tone, 200] }
    })
}

/// Black lines on white, or on nothing when `see_through`.
fn drawing(w: u32, h: u32, see_through: bool) -> Image {
    image(w, h, ChannelLayout::Rgba, move |x, y| {
        let line = x % 97 < 4 || y % 83 < 4 || (x + y) % 301 < 5;
        if line { vec![0, 0, 0, 255] } else { vec![255, 255, 255, if see_through { 0 } else { 255 }] }
    })
}

fn file(image: Image, format: Format) -> Vec<u8> {
    encode(&image, format, &EncodeOptions { jpeg_quality: 92, ..EncodeOptions::default() }).unwrap()
}

pub(super) fn photo_jpeg(w: u32, h: u32) -> Vec<u8> {
    file(scene(w, h), Format::Jpeg)
}

pub(super) fn photo_png(w: u32, h: u32) -> Vec<u8> {
    file(scene(w, h), Format::Png)
}

pub(super) fn line_art(w: u32, h: u32) -> Vec<u8> {
    file(drawing(w, h, false), Format::Png)
}

pub(super) fn logo(w: u32, h: u32) -> Vec<u8> {
    file(drawing(w, h, true), Format::Png)
}

/// Camera data that says which way up the picture is (`turn`, 1 to 8) and who made it.
fn exif(turn: u8) -> Vec<u8> {
    let mut v = b"II*\0\x08\0\0\0\x02\0".to_vec();
    v.extend([0x12, 1, 3, 0, 1, 0, 0, 0, turn, 0, 0, 0]);
    v.extend([0x0f, 1, 2, 0, 14, 0, 0, 0, 38, 0, 0, 0]);
    v.extend([0, 0, 0, 0]);
    v.extend(SECRET);
    v.push(0);
    v
}

/// `jpeg` as a camera held in position `turn` would write it.
pub(super) fn with_camera_data(jpeg: &[u8], turn: u8) -> Vec<u8> {
    let body = [b"Exif\0\0".as_slice(), &exif(turn)].concat();
    let len = u16::try_from(body.len() + 2).unwrap().to_be_bytes();
    [&jpeg[..2], &[0xff, 0xe1], &len, &body, &jpeg[2..]].concat()
}

/// A drawing whose PNG carries the same camera data.
pub(super) fn png_with_camera_data(w: u32, h: u32) -> Vec<u8> {
    file(drawing(w, h, false).with_meta(Metadata { exif: Some(exif(1)), ..Metadata::default() }), Format::Png)
}

pub(super) fn tells_the_camera(bytes: &[u8]) -> bool {
    bytes.windows(SECRET.len()).any(|w| w == SECRET)
}
