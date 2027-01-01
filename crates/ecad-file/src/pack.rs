//! Compression of stored rows and chunks: Zstandard when it makes them smaller, with
//! a flag byte saying which. Hashes and chain values are always over the uncompressed bytes.
//!
//! Rows compress and decompress with the `zstd` crate (libzstd, level 1): standard Zstandard
//! frames, so the format does not depend on which encoder wrote them. Decoding is capped, so a
//! hostile file cannot make a reader allocate without bound.
//!
//! An asset is packed by the same rule, but for a PNG or a JPEG: those are compressed already and are not tried.

use std::borrow::Cow;
use std::io::Read;

use ecad_model::Word;
use ecad_model::objects::image::ImageMedia;

use crate::FileError;

/// Flag byte: the body is stored as it is.
pub const RAW: u8 = 0;
/// Flag byte: the body is a Zstandard frame.
pub const ZSTD: u8 = 1;

/// Largest uncompressed body read (64 MiB: the file format's cap on a payload).
pub const MAX_BODY: usize = 64 << 20;

/// The farthest back a streamed frame may refer, as a power of two: what the decoder keeps in memory for it.
const MAX_WINDOW_LOG: u32 = MAX_BODY.ilog2();

/// The fewest bytes that are tried.
const MIN_PACKED: usize = 64;

/// The Zstandard level of steps, chunks and assets.
pub const LEVEL: i32 = 1;
/// The Zstandard level of a block of steps, written once and read often.
pub const BLOCK_LEVEL: i32 = 3;

/// The Zstandard frame of `bytes`, when they are enough to try and it is smaller.
fn smaller(bytes: &[u8], level: i32) -> Option<Vec<u8>> {
    let frame = (bytes.len() >= MIN_PACKED).then(|| zstd::bulk::compress(bytes, level).ok()).flatten();
    frame.filter(|z| z.len() < bytes.len())
}

/// `bytes` as a stored body: the flag and the bytes, compressed when that is smaller.
pub fn pack(bytes: &[u8]) -> (u8, Vec<u8>) {
    pack_at(bytes, LEVEL)
}

/// The body of a block of steps as a stored body.
pub(crate) fn pack_block(bytes: &[u8]) -> (u8, Vec<u8>) {
    pack_at(bytes, BLOCK_LEVEL)
}

fn pack_at(bytes: &[u8], level: i32) -> (u8, Vec<u8>) {
    smaller(bytes, level).map_or_else(|| (RAW, bytes.to_vec()), |z| (ZSTD, z))
}

/// The `bytes` of a file of the media type `media` as a stored body. One larger than a reader unpacks stays raw.
pub(crate) fn pack_asset<'a>(media: &str, bytes: &'a [u8]) -> (u8, Cow<'a, [u8]>) {
    let is_packed = [ImageMedia::Png, ImageMedia::Jpeg].iter().any(|m| m.word() == media);
    let tried = (!is_packed && bytes.len() <= MAX_BODY).then(|| smaller(bytes, LEVEL)).flatten();
    tried.map_or((RAW, Cow::Borrowed(bytes)), |z| (ZSTD, Cow::Owned(z)))
}

/// Read all of `r`, refusing more than `most` bytes.
fn read_capped(r: impl Read, most: usize) -> Result<Vec<u8>, FileError> {
    let mut out = Vec::new();
    r.take(most as u64 + 1).read_to_end(&mut out).map_err(|e| FileError::Compressed(e.to_string()))?;
    if out.len() > most {
        return Err(FileError::Expands(most));
    }
    Ok(out)
}

/// The bytes of a Zstandard frame, counted as they come out: the size the frame claims is not relied on.
fn read_frame(body: &[u8], most: usize) -> Result<Vec<u8>, FileError> {
    let damaged = |e: std::io::Error| FileError::Compressed(e.to_string());
    let mut frame = zstd::stream::read::Decoder::new(body).map_err(damaged)?;
    frame.window_log_max(MAX_WINDOW_LOG).map_err(damaged)?;
    read_capped(frame, most)
}

thread_local! {
    /// One decompression context per thread, reused: making one per row costs more than the row
    /// (a history is read row by row).
    static DCTX: std::cell::RefCell<Option<zstd::bulk::Decompressor<'static>>> =
        const { std::cell::RefCell::new(None) };
}

fn decode(body: &[u8], most: usize) -> Result<Vec<u8>, FileError> {
    let damaged = |e: &dyn std::fmt::Display| FileError::Compressed(e.to_string());
    match zstd::zstd_safe::get_frame_content_size(body) {
        // The frame says its size (every frame this build writes does): decode in one call.
        Ok(Some(n)) => {
            let n = usize::try_from(n).ok().filter(|n| *n <= most).ok_or(FileError::Expands(most))?;
            let run = |d: &mut zstd::bulk::Decompressor<'static>| d.decompress(body, n).map_err(|e| damaged(&e));
            let out = DCTX.with(|cell| match cell.try_borrow_mut() {
                Ok(mut slot) => {
                    if slot.is_none() {
                        *slot = zstd::bulk::Decompressor::new().ok();
                    }
                    match slot.as_mut() {
                        Some(d) => run(d),
                        None => Err(FileError::NoContext),
                    }
                }
                Err(_) => zstd::bulk::Decompressor::new().map_err(|e| damaged(&e)).and_then(|mut d| run(&mut d)),
            })?;
            if out.len() != n {
                return Err(damaged(&"its size differs from its header"));
            }
            Ok(out)
        }
        // A frame without its size (another writer): stream it, capped.
        Ok(None) => read_frame(body, most),
        Err(_) => Err(damaged(&"not a Zstandard frame")),
    }
}

/// `bytes` as a whole row: the flag, and the body it is of.
pub fn row(bytes: &[u8]) -> Vec<u8> {
    let (flag, body) = pack(bytes);
    let mut row = Vec::with_capacity(1 + body.len());
    row.push(flag);
    row.extend_from_slice(&body);
    row
}

/// The uncompressed bytes of a [`row`].
///
/// # Errors
/// It is empty, or as [`unpack`].
pub fn unpack_row(row: &[u8]) -> Result<Vec<u8>, FileError> {
    let (flag, body) = row.split_first().ok_or(FileError::EmptyRow)?;
    unpack(*flag, body)
}

/// The uncompressed bytes of a stored body.
///
/// # Errors
/// An unknown flag, a damaged Zstandard frame, or a body larger than [`MAX_BODY`].
pub fn unpack(flag: u8, body: &[u8]) -> Result<Vec<u8>, FileError> {
    unpack_up_to(flag, body, MAX_BODY)
}

/// [`unpack`] for a body of at most `most` bytes.
///
/// # Errors
/// As [`unpack`], the cap being `most`.
pub(crate) fn unpack_up_to(flag: u8, body: &[u8], most: usize) -> Result<Vec<u8>, FileError> {
    match flag {
        RAW if body.len() <= most => Ok(body.to_vec()),
        RAW => Err(FileError::StoredTooLarge(most)),
        ZSTD => decode(body, most),
        other => Err(FileError::Flag(other)),
    }
}

/// The file's bytes of an asset's stored body.
///
/// # Errors
/// An unknown flag, a damaged Zstandard frame, or one that expands past [`MAX_BODY`].
pub(crate) fn unpack_asset(flag: u8, body: &[u8]) -> Result<Cow<'_, [u8]>, FileError> {
    match flag {
        RAW => Ok(Cow::Borrowed(body)),
        ZSTD => read_frame(body, MAX_BODY).map(Cow::Owned),
        other => Err(FileError::Flag(other)),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn small_or_incompressible_bodies_stay_raw_and_everything_round_trips() {
        let text = br#"{"type":"tx","ops":[{"op":"AddPage"},{"op":"AddPage"},{"op":"AddPage"},{"op":"AddPage"}]}"#;
        let mut x = 0x9E37_79B9_7F4A_7C15u64;
        let noise: Vec<u8> = (0..1000)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect();
        for (bytes, flag) in [(&b"tiny"[..], RAW), (&text[..], ZSTD), (&noise[..], RAW)] {
            let (f, body) = pack(bytes);
            assert_eq!(f, flag, "{}", bytes.len());
            assert_eq!(unpack(f, &body).unwrap(), bytes);
        }
    }

    #[test]
    fn damaged_or_unknown_bodies_are_refused_not_panicked() {
        let (f, mut body) = pack(&[b'a'; 4096]);
        assert_eq!(f, ZSTD);
        for i in 0..body.len() {
            body[i] ^= 0x5a;
            let _ = unpack(f, &body);
            body[i] ^= 0x5a;
        }
        assert!(unpack(f, &body[..body.len() / 2]).is_err());
        assert!(unpack(7, b"x").is_err());
    }

    #[test]
    fn an_asset_is_packed_from_64_bytes_when_smaller_and_a_png_or_jpeg_never() {
        let zeros = [0u8; 4096];
        for (media, bytes, flag) in [
            ("image/vnd.dxf", &zeros[..], ZSTD),
            ("image/vnd.dxf", &zeros[..64], ZSTD),
            ("image/vnd.dxf", &zeros[..63], RAW),
            ("image/svg+xml", &zeros[..], ZSTD),
            // 64 bytes that differ: a frame of them is larger.
            ("image/vnd.dxf", &core::array::from_fn::<u8, 64, _>(|i| (i as u8).wrapping_mul(37))[..], RAW),
            ("image/png", &zeros[..], RAW),
            ("image/jpeg", &zeros[..], RAW),
        ] {
            let (f, body) = pack_asset(media, bytes);
            assert_eq!(f, flag, "{media}, {} bytes", bytes.len());
            assert_eq!(body.len() < bytes.len(), flag == ZSTD, "{media}, {} bytes", bytes.len());
            assert_eq!(&*unpack_asset(f, &body).unwrap(), bytes);
        }
        let over = vec![0u8; MAX_BODY + 1];
        let (f, body) = pack_asset("image/vnd.dxf", &over);
        assert_eq!((f, body.len()), (RAW, over.len()), "it could not be read back");
    }

    /// A Zstandard frame made by hand: the size it claims, the power of two of its window, and how many blocks of 128 KiB
    /// of one byte it holds.
    fn frame(claims: Option<u64>, window_log: u8, blocks: usize) -> Vec<u8> {
        let mut f = vec![0x28, 0xB5, 0x2F, 0xFD, if claims.is_some() { 0xC0 } else { 0 }, (window_log - 10) << 3];
        f.extend(claims.into_iter().flat_map(u64::to_le_bytes));
        for i in 0..blocks {
            let head = (128u32 << 10) << 3 | 1 << 1 | u32::from(i + 1 == blocks);
            f.extend_from_slice(&head.to_le_bytes()[..3]);
            f.push(b'0');
        }
        f
    }

    #[test]
    fn an_assets_frame_is_capped_by_what_comes_out_and_not_by_what_it_claims() {
        let block = 128 << 10;
        let most = MAX_BODY / block;
        assert_eq!(unpack_asset(ZSTD, &frame(None, 17, most)).unwrap().len(), MAX_BODY);
        assert_eq!(unpack_asset(ZSTD, &frame(None, 17, most + 1)), Err(FileError::Expands(MAX_BODY)));
        let honest = u64::try_from((most + 1) * block).unwrap();
        assert_eq!(unpack_asset(ZSTD, &frame(Some(honest), 17, most + 1)), Err(FileError::Expands(MAX_BODY)));
        // It claims little and holds much, or claims much and holds little.
        for lie in [frame(Some(100), 17, most + 1), frame(Some(1 << 40), 17, 1)] {
            assert!(matches!(unpack_asset(ZSTD, &lie), Err(FileError::Compressed(_) | FileError::Expands(_))));
        }
        // What the decoder would have to keep in memory is capped too.
        assert!(matches!(unpack_asset(ZSTD, &frame(None, 27, 1)), Err(FileError::Compressed(_))));
        assert_eq!(unpack_asset(2, b"x"), Err(FileError::Flag(2)));
    }
}
