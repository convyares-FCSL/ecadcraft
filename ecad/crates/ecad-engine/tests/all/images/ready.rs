//! What is kept of a picture's file: made smaller and upright, without camera data, or the file as it is; and files
//! that are refused.

use ecad_canvas::pictures::read;
use ecad_engine::images::shrink::{Keep, LONGEST_SIDE, Ready, ready};
use ecad_model::objects::image::ImageMedia;

use super::pictures::*;

fn kept(bytes: &[u8]) -> Ready {
    ready(bytes, Keep::Smaller).unwrap()
}

#[test]
fn a_photo_is_a_smaller_jpeg_and_line_art_and_a_see_through_logo_stay_png() {
    for (what, file, media) in [
        ("photo", photo_jpeg(2600, 1300), ImageMedia::Jpeg),
        ("photo saved as PNG", photo_png(900, 600), ImageMedia::Jpeg),
        ("line art", line_art(2600, 1300), ImageMedia::Png),
        ("logo", logo(2600, 1300), ImageMedia::Png),
        ("small logo", logo(300, 120), ImageMedia::Png),
    ] {
        let r = kept(&file);
        assert_eq!(r.media, media, "{what}");
        assert!(r.bytes.len() <= file.len(), "{what}: {} of {}", r.bytes.len(), file.len());
        assert!(r.px.iter().all(|p| *p <= LONGEST_SIDE), "{what}: {:?}", r.px);
        let shown = read(&r.bytes, LONGEST_SIDE).unwrap();
        assert_eq!(shown.px, r.px, "{what}");
        let see_through = shown.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0);
        assert_eq!(see_through, what.contains("logo"), "{what}");
        if let Some(b) = r.before {
            assert_eq!(b.bytes, file.len() as u64, "{what}");
        }
    }
    let r = kept(&photo_jpeg(2600, 1300));
    assert_eq!((r.px, r.before.unwrap().px), ([LONGEST_SIDE, LONGEST_SIDE / 2], [2600, 1300]));
}

/// The camera was held on its side (6: turn a quarter clockwise). The scene's left half is red, so upright its top is.
#[test]
fn a_picture_is_turned_upright_and_loses_its_camera_data() {
    let taken = with_camera_data(&photo_jpeg(400, 200), 6);
    assert!(tells_the_camera(&taken));
    let r = kept(&taken);
    assert_eq!(r.px, [200, 400]);
    assert!(!tells_the_camera(&r.bytes));
    let shown = read(&r.bytes, LONGEST_SIDE).unwrap();
    assert_eq!(shown.px, [200, 400], "it is not turned a second time");
    let at = |y: usize| &shown.rgba[(y * 200 + 100) * 4..][..3];
    assert!(at(40)[0] > at(40)[2] && at(360)[2] > at(360)[0], "red at the top, blue below: {:?} {:?}", at(40), at(360));

    // Upright and small enough: only the camera data goes, and the pixels are as they were.
    let given = photo_jpeg(400, 200);
    let r = kept(&with_camera_data(&given, 1));
    assert!(!tells_the_camera(&r.bytes));
    assert_eq!(read(&r.bytes, 400).unwrap(), read(&given, 400).unwrap());
    let png = png_with_camera_data(200, 100);
    assert!(tells_the_camera(&png) && !tells_the_camera(&kept(&png).bytes));
}

#[test]
fn keep_original_keeps_the_file_with_its_camera_data_and_says_its_size_upright() {
    let taken = with_camera_data(&photo_jpeg(2600, 1300), 6);
    let r = ready(&taken, Keep::Original).unwrap();
    assert_eq!(r.bytes, taken);
    assert_eq!((r.px, r.before), ([1300, 2600], None));
}

#[test]
fn a_file_that_is_no_picture_is_damaged_or_too_large_is_refused_in_a_sentence() {
    let refused = |bytes: &[u8]| {
        let said = [Keep::Smaller, Keep::Original].map(|k| ready(bytes, k).expect_err("refused").to_string());
        assert_eq!(said[0], said[1]);
        said[0].clone()
    };
    assert!(refused(b"GIF89a picture").contains("PNG or JPEG"));
    assert!(refused(b"").contains("PNG or JPEG"));
    let whole = logo(300, 120);
    assert!(refused(&whole[..whole.len() / 2]).contains("damaged"));
    // The header asks for 60 000 x 60 000 pixels: refused before any of it is read.
    let mut huge = logo(20, 10);
    huge[16..24].copy_from_slice(&[0, 0, 0xea, 0x60, 0, 0, 0xea, 0x60]);
    let crc = huge[12..29].iter().fold(!0u32, |c, b| (0..8).fold(c ^ u32::from(*b), |c, _| if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 }));
    huge[29..33].copy_from_slice(&(!crc).to_be_bytes());
    assert!(refused(&huge).contains("million pixels"));
}

/// Hostile files: every one is kept or refused, and none stops the program.
#[test]
fn damaged_bytes_never_panic() {
    for file in [with_camera_data(&photo_jpeg(120, 80), 6), logo(120, 80), png_with_camera_data(120, 80)] {
        for i in 0..150usize {
            let mut bad = file.clone();
            // Half of the damage goes to the start, where the sizes and tables are.
            let at = if i % 2 == 0 { i * 7_919 % bad.len() } else { i * 7_919 % 400.min(bad.len()) };
            bad[at] ^= 0x5a;
            let _ = ready(&bad, Keep::Smaller);
            let _ = ready(&bad[..at], Keep::Original);
            let _ = read(&bad, 64);
        }
    }
}
