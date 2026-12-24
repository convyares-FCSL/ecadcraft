//! A picture made ready to keep: read within limits, turned upright, made smaller, without its camera data.
//!
//! # Semantics
//! - PNG and JPEG only, told by the bytes and not by the file's name.
//! - The file's size, its pixels and the memory reading it takes are checked before a pixel is read. A file that
//!   cannot be read is refused in one sentence.
//! - The longest side is at most [`LONGEST_SIDE`]. Across the 420 mm of an A3 sheet that is about 120 dots per inch,
//!   and at half the sheet's width, more than any logo or device photo is given, about 240: what an office printer
//!   shows.
//! - A JPEG stays a JPEG. A picture with transparency is a PNG. A PNG without it stays one unless the JPEG is less
//!   than [`PNG_WORTH`] of its size, which is so for photos and never for line art.
//! - The kept bytes are never more than the ones given. Where making it smaller would give more, the given picture is
//!   kept, without its camera data.
//! - A camera says which way up a picture is in its camera data: the pixels are turned, then all of that data (place,
//!   time, device, a second small picture) is left out. Only what the colours need stays.
//! - [`Keep::Original`] keeps the bytes as given, the camera data with them.

use craft_image_codecs::{
    ChannelLayout, CodecError, DecodeOptions, EncodeOptions, Format, Image, JpegFormat, Limits, PngCompression, SampleType, decode_as_with, detect,
    encode, exif_orientation, jpeg_worst_case_coefficients, probe_stored_size,
};
use ecad_canvas::pictures::{MAX_MEMORY, MAX_PIXELS, MAX_SIDE, Pixels, limits};
use ecad_electrical::CmdError;
use ecad_model::objects::image::{Before, ImageMedia};

/// The longest side of a kept picture, in pixels.
pub const LONGEST_SIDE: u32 = 2000;
/// The largest file read.
pub const MAX_FILE: usize = 64 * 1024 * 1024;
/// The quality JPEGs are written at, best first; a lower one only where the better gives more bytes than the file had.
const QUALITIES: [u8; 4] = [85, 75, 60, 45];
/// A picture without transparency is a JPEG when that takes less than this share of the PNG's bytes.
const PNG_WORTH: f64 = 0.4;

/// What is kept of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keep {
    /// Made smaller, upright, without its camera data.
    #[default]
    Smaller,
    /// The file as it is, its camera data with it.
    Original,
}

/// A picture ready to keep.
#[derive(Debug, Clone, PartialEq)]
pub struct Ready {
    pub media: ImageMedia,
    /// Width and height as shown, upright.
    pub px: [u32; 2],
    pub bytes: Vec<u8>,
    /// What the file was, when it is not what is kept.
    pub before: Option<Before>,
}

fn unreadable(_: CodecError) -> CmdError {
    CmdError::refused("The picture is damaged or not complete; it cannot be read.")
}

/// The media type of `bytes`, and that reading them is within the limits.
fn admit(bytes: &[u8]) -> Result<(Format, ImageMedia), CmdError> {
    if bytes.len() > MAX_FILE {
        return Err(CmdError::refused(format!("The picture is larger than {} MB.", MAX_FILE / (1024 * 1024))));
    }
    let (format, media) = match detect(bytes) {
        Some(Format::Png) => (Format::Png, ImageMedia::Png),
        Some(Format::Jpeg) => (Format::Jpeg, ImageMedia::Jpeg),
        _ => return Err(CmdError::refused("That is not a PNG or JPEG picture.")),
    };
    let (w, h) = probe_stored_size(bytes, &Limits::none()).map_err(unreadable)?;
    let pixels = u64::from(w) * u64::from(h);
    if w > MAX_SIDE || h > MAX_SIDE || pixels > MAX_PIXELS {
        return Err(CmdError::refused(format!("The picture is {w} \u{d7} {h} pixels; the most is {} million pixels.", MAX_PIXELS / 1_000_000)));
    }
    let held = if format == Format::Jpeg { jpeg_worst_case_coefficients(bytes) } else { 0 };
    if held.saturating_add(pixels.saturating_mul(4)) > MAX_MEMORY {
        return Err(CmdError::refused("The picture takes too much memory to read."));
    }
    Ok((format, media))
}

/// `bytes` read, as stored (not turned), and the way up its camera data gives (1 is upright).
fn read(format: Format, bytes: &[u8]) -> Result<(Image, u16), CmdError> {
    let image = decode_as_with(format, bytes, &DecodeOptions { limits: limits(), keep_orientation: true }).map_err(unreadable)?;
    let turn = image.meta.exif.as_deref().map_or(1, exif_orientation);
    Ok((image, if (2..=8).contains(&turn) { turn } else { 1 }))
}

/// `bytes`, a PNG or JPEG file, made ready to keep.
///
/// # Errors
/// Not a PNG or JPEG, past a limit, or damaged: one sentence.
pub fn ready(bytes: &[u8], keep: Keep) -> Result<Ready, CmdError> {
    let (format, media) = admit(bytes)?;
    let (image, turn) = read(format, bytes)?;
    let (w, h) = image.dimensions();
    let px = if turn >= 5 { [h, w] } else { [w, h] };
    if keep == Keep::Original {
        return Ok(Ready { media, px, bytes: bytes.to_vec(), before: None });
    }
    let as_given = if turn == 1 { stripped(format, bytes) } else { None };
    let fits = w.max(h) <= LONGEST_SIDE;
    let see_through = image.has_translucency();
    // Small enough and no better as the other type: only its camera data goes.
    let done = fits && (format == Format::Jpeg || see_through);
    let kept = match as_given {
        Some(given) if done => (media, px, given),
        given => {
            let made = smaller(image.oriented(turn).map_err(unreadable)?, format, see_through, bytes.len())?;
            match given {
                // A PNG that fits is written again only as a JPEG; and nothing kept is more than was given.
                Some(given) if given.len() <= made.2.len() || (fits && made.0 == media) => (media, px, given),
                _ => made,
            }
        }
    };
    let (kept_media, kept_px, kept) = kept;
    let before = (kept.as_slice() != bytes).then_some(Before { media, px, bytes: bytes.len() as u64 });
    Ok(Ready { media: kept_media, px: kept_px, bytes: kept, before })
}

/// `image` (upright) made smaller and written, in at most `most` bytes where any size gives that.
fn smaller(image: Image, format: Format, see_through: bool, most: usize) -> Result<(ImageMedia, [u32; 2], Vec<u8>), CmdError> {
    let gray = matches!(image.layout(), ChannelLayout::Gray | ChannelLayout::GrayA);
    let keeps_profile = !matches!(image.layout(), ChannelLayout::Cmyk | ChannelLayout::CmykA);
    let profile = image.icc.clone().filter(|_| keeps_profile);
    let (w, h) = image.dimensions();
    let full = Pixels { px: [w, h], rgba: image.into_rgba8(&limits()).map_err(unreadable)? };
    let mut longest = LONGEST_SIDE;
    loop {
        let small = full.at_most(longest);
        let layout = match (gray, see_through) {
            (true, true) => ChannelLayout::GrayA,
            (true, false) => ChannelLayout::Gray,
            (false, true) => ChannelLayout::Rgba,
            (false, false) => ChannelLayout::Rgb,
        };
        let image = Image::from_u8(small.px[0], small.px[1], ChannelLayout::Rgba, small.rgba).map_err(unreadable)?;
        let image = image.convert(layout, SampleType::U8).with_icc(profile.clone());
        let (media, bytes) = written(&image, format, see_through, most)?;
        if bytes.len() <= most || longest <= 16 {
            return Ok((media, small.px, bytes));
        }
        longest = (image.width().max(image.height()) * 3 / 4).max(1);
    }
}

fn written(image: &Image, format: Format, see_through: bool, most: usize) -> Result<(ImageMedia, Vec<u8>), CmdError> {
    let failed = |_| CmdError::refused("The picture cannot be made smaller; add it with Keep original.");
    let options = EncodeOptions {
        jpeg_format: JpegFormat::Optimized,
        png_compression: PngCompression::Best,
        embed_icc: true,
        embed_metadata: false,
        ..EncodeOptions::default()
    };
    let png = if format == Format::Jpeg { None } else { Some(encode(image, Format::Png, &options).map_err(failed)?) };
    if see_through && let Some(png) = png {
        return Ok((ImageMedia::Png, png));
    }
    let mut jpeg = Vec::new();
    for quality in QUALITIES {
        jpeg = encode(image, Format::Jpeg, &EncodeOptions { jpeg_quality: quality, ..options.clone() }).map_err(failed)?;
        if jpeg.len() <= most {
            break;
        }
    }
    Ok(match png {
        Some(png) if jpeg.len() as f64 >= png.len() as f64 * PNG_WORTH => (ImageMedia::Png, png),
        _ => (ImageMedia::Jpeg, jpeg),
    })
}

/// The file without what its picture does not need, its pixels untouched; `None` when it is not laid out as expected.
fn stripped(format: Format, bytes: &[u8]) -> Option<Vec<u8>> {
    match format {
        Format::Png => stripped_png(bytes),
        Format::Jpeg => stripped_jpeg(bytes),
        _ => None,
    }
}

/// The PNG chunks kept: the picture, and what its colours and transparency need.
const PNG_CHUNKS: [&[u8; 4]; 11] = [b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"cICP", b"sBIT"];

fn stripped_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = bytes.get(..8)?.to_vec();
    let mut at = 8usize;
    loop {
        let len = u32::from_be_bytes(*bytes.get(at..)?.first_chunk::<4>()?) as usize;
        let name = bytes.get(at + 4..at + 8)?;
        let end = at.checked_add(len)?.checked_add(12)?;
        let chunk = bytes.get(at..end)?;
        if PNG_CHUNKS.iter().any(|k| k.as_slice() == name) {
            out.extend_from_slice(chunk);
        }
        if name == b"IEND" {
            return Some(out);
        }
        at = end;
    }
}

fn stripped_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut out = bytes.get(..2)?.to_vec();
    let mut at = 2usize;
    loop {
        if bytes.get(at)? != &0xff {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            // A fill byte before a marker.
            0xff => {
                at += 1;
                continue;
            }
            // The end: what a camera put after it goes too.
            0xd9 => {
                out.extend([0xff, 0xd9]);
                return Some(out);
            }
            0x00 | 0x01 | 0xd0..=0xd8 => return None,
            _ => {}
        }
        let len = usize::from(u16::from_be_bytes(*bytes.get(at + 2..)?.first_chunk::<2>()?));
        let mut end = at.checked_add(2)?.checked_add(len)?;
        let body = bytes.get(at + 4..end)?;
        let keep = match marker {
            // The pixel shape, without the small picture it may carry.
            0xe0 => body.starts_with(b"JFIF\0") && body.len() == 14,
            // A colour profile.
            0xe2 => body.starts_with(b"ICC_PROFILE\0"),
            // How the colours are stored.
            0xee => body.starts_with(b"Adobe"),
            // Any other program's data, and comments.
            0xe1..=0xef | 0xfe => false,
            _ => true,
        };
        if marker == 0xda {
            // The pixels run to the next marker that is not one of their own.
            while !matches!((bytes.get(end)?, bytes.get(end + 1)?), (0xff, m) if !matches!(m, 0x00 | 0xd0..=0xd7 | 0xff)) {
                end += 1;
            }
        }
        if keep {
            out.extend_from_slice(bytes.get(at..end)?);
        }
        at = end;
    }
}
