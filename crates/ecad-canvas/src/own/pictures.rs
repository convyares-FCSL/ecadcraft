//! The pixels of the pictures on a page, read when they are drawn.
//!
//! # Semantics
//! - A picture is read at the size it is shown at: the next power of two above that, or all of it. Zooming in reads it
//!   again only once it is twice as large.
//! - What was read is kept, up to [`MOST_KEPT`] bytes for the whole program; past that the one not used longest goes.
//!   Drawing the same page again reads nothing.
//! - [`read_at`] waits for the picture; [`fetch`] reads it on another thread, for a window that must not wait.
//! - A picture that cannot be read is kept as that, so it is tried once.
//!
//! Excluded: where a picture lies and what is drawn for a lost one ([`crate::own::render`]).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, LazyLock, Mutex};

use craft_image_codecs::{DecodeOptions, Format, Limits, decode_as_with, detect};

use super::doc::Source;

/// The most memory the pictures that were read may take, in bytes.
const MOST_KEPT: usize = 96 * 1024 * 1024;
/// The smallest size a picture is read at, in pixels along its longest side.
const SMALLEST: u32 = 64;
/// The most pictures read at once on other threads.
const MOST_AT_ONCE: usize = 2;

/// The longest side of a file that is read, in pixels.
pub const MAX_SIDE: u32 = 60_000;
/// The most pixels a file that is read may have.
pub const MAX_PIXELS: u64 = 100_000_000;
/// The most memory reading a file may take.
pub const MAX_MEMORY: u64 = 1 << 30;

/// Rows of 8-bit red, green, blue and alpha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub px: [u32; 2],
    pub rgba: Vec<u8>,
}

impl Pixels {
    /// These pixels with the longest side at most `longest`: each new pixel is the average of the ones it covers. Never
    /// larger.
    #[must_use]
    pub fn at_most(&self, longest: u32) -> Pixels {
        let [w, h] = self.px;
        let side = w.max(h);
        if side <= longest || side == 0 {
            return self.clone();
        }
        let to = |v: u32| ((f64::from(v) * f64::from(longest) / f64::from(side)).round() as u32).max(1);
        let (nw, nh) = (to(w), to(h));
        let columns: Vec<Vec<(usize, f32)>> = (0..nw).map(|x| covered(x, nw, w)).collect();
        let row_len = w as usize * 4;
        let mut rgba = Vec::with_capacity(nw as usize * nh as usize * 4);
        let mut sum = vec![[0.0f32; 4]; nw as usize];
        for y in 0..nh {
            sum.fill([0.0; 4]);
            for (from, share) in covered(y, nh, h) {
                let Some(row) = self.rgba.get(from * row_len..(from + 1) * row_len) else { continue };
                let row = row.as_chunks::<4>().0;
                for (cell, column) in sum.iter_mut().zip(&columns) {
                    for (x, part) in column {
                        let Some([r, g, b, a]) = row.get(*x) else { continue };
                        // Colours count by how solid they are, so what is seen through adds none of its own.
                        let solid = f32::from(*a) * part * share;
                        cell[0] += f32::from(*r) * solid;
                        cell[1] += f32::from(*g) * solid;
                        cell[2] += f32::from(*b) * solid;
                        cell[3] += solid;
                    }
                }
            }
            for [r, g, b, a] in &sum {
                let colour = |v: &f32| if *a > 0.0 { (v / a).round() as u8 } else { 0 };
                rgba.extend([colour(r), colour(g), colour(b), a.round() as u8]);
            }
        }
        Pixels { px: [nw, nh], rgba }
    }

    /// Each colour times how solid its pixel is, as both the image writer and the window draw them.
    fn premultiplied(mut self) -> Pixels {
        for [r, g, b, a] in self.rgba.as_chunks_mut::<4>().0 {
            let solid = |v: u8| ((u16::from(v) * u16::from(*a) + 127) / 255) as u8;
            (*r, *g, *b) = (solid(*r), solid(*g), solid(*b));
        }
        self
    }
}

/// The pixels of a side of `from` that pixel `at` of a side of `to` covers, and the share of it each has.
fn covered(at: u32, to: u32, from: u32) -> Vec<(usize, f32)> {
    let step = f64::from(from) / f64::from(to);
    let (start, end) = (f64::from(at) * step, (f64::from(at) + 1.0) * step);
    let (first, last) = (start.floor() as u32, (end.ceil() as u32).min(from));
    (first..last)
        .map(|i| {
            let part = (f64::from(i) + 1.0).min(end) - f64::from(i).max(start);
            (i as usize, (part.max(0.0) / step) as f32)
        })
        .collect()
}

/// What reading a file is held to.
pub fn limits() -> Limits {
    Limits::new(MAX_SIDE, MAX_SIDE, MAX_PIXELS, MAX_MEMORY)
}

/// The PNG or JPEG file `bytes` as pixels, upright, its longest side at most `longest`. `None`: it cannot be read.
pub fn read(bytes: &[u8], longest: u32) -> Option<Pixels> {
    let format = detect(bytes).filter(|f| matches!(f, Format::Png | Format::Jpeg))?;
    let image = decode_as_with(format, bytes, &DecodeOptions { limits: limits(), keep_orientation: false }).ok()?;
    let (w, h) = image.dimensions();
    let whole = Pixels { px: [w, h], rgba: image.into_rgba8(&limits()).ok()? };
    Some(if w.max(h) <= longest { whole } else { whole.at_most(longest) })
}

/// What was read: each colour times its alpha. `None`: the picture cannot be read.
pub type Read = Option<Arc<Pixels>>;

type Key = ([u8; 32], u32);

#[derive(Default)]
struct Kept {
    /// By picture and size, with when it was last asked for.
    all: BTreeMap<Key, (Read, u64)>,
    asked: u64,
    /// Being read on another thread.
    reading: BTreeSet<Key>,
    /// How many times each picture was read, at any size.
    reads: BTreeMap<[u8; 32], usize>,
}

impl Kept {
    fn get(&mut self, key: &Key) -> Option<Read> {
        self.asked += 1;
        let (read, last) = self.all.get_mut(key)?;
        *last = self.asked;
        Some(read.clone())
    }

    fn put(&mut self, key: Key, read: Read) {
        self.asked += 1;
        self.all.insert(key, (read, self.asked));
        let bytes = |r: &Read| r.as_ref().map_or(0, |p| p.rgba.len());
        let mut all: usize = self.all.values().map(|(r, _)| bytes(r)).sum();
        while all > MOST_KEPT && self.all.len() > 1 {
            let Some(oldest) = self.all.iter().filter(|(_, (r, _))| r.is_some()).min_by_key(|(_, (_, last))| *last).map(|(k, _)| *k) else { return };
            all -= self.all.remove(&oldest).map_or(0, |(r, _)| bytes(&r));
        }
    }
}

static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Mutex::default);

fn kept<T>(f: impl FnOnce(&mut Kept) -> T) -> T {
    f(&mut KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

impl Source {
    /// The size it is read at to be shown `pixels` along its longest side.
    pub fn level(&self, pixels: f64) -> u32 {
        let whole = self.px[0].max(self.px[1]).max(1);
        let wanted = if pixels.is_finite() { pixels.clamp(f64::from(SMALLEST), f64::from(MAX_SIDE)).ceil() as u32 } else { SMALLEST };
        wanted.next_power_of_two().min(whole)
    }
}

/// `source` read at `level`, when it is kept.
pub fn kept_at(source: &Source, level: u32) -> Option<Read> {
    kept(|k| k.get(&(source.key, level)))
}

/// `source` at `level`, read now unless it is kept.
pub fn read_at(source: &Source, level: u32) -> Read {
    if let Some(read) = kept_at(source, level) {
        return read;
    }
    let made = made(source, level);
    kept(|k| k.put((source.key, level), made.clone()));
    made
}

/// How many times the picture `key` was read since the program began, at any size.
pub fn reads(key: &[u8; 32]) -> usize {
    kept(|k| k.reads.get(key).copied().unwrap_or(0))
}

fn made(source: &Source, level: u32) -> Read {
    kept(|k| *k.reads.entry(source.key).or_default() += 1);
    source.bytes.as_deref().and_then(|b| read(b, level)).map(|p| Arc::new(p.premultiplied()))
}

/// Reads `source` at `level` on another thread, unless it is being read or as many as may be are; `done` is called
/// once it is kept. False: it was not begun, so ask again.
pub fn fetch(source: &Source, level: u32, done: impl FnOnce() + Send + 'static) -> bool {
    let key = (source.key, level);
    let begin = kept(|k| k.reading.len() < MOST_AT_ONCE && k.reading.insert(key));
    if !begin {
        return false;
    }
    let of = source.clone();
    let work = move || {
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| made(&of, level))).unwrap_or(None);
        kept(|k| {
            k.reading.remove(&key);
            k.put(key, read);
        });
        done();
    };
    let begun = std::thread::Builder::new().name("picture".into()).spawn(work).is_ok();
    if !begun {
        kept(|k| k.reading.remove(&key));
        read_at(source, level);
    }
    begun
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_not_used_longest_goes_when_the_room_is_full() {
        let mut k = Kept::default();
        let big = || Some(Arc::new(Pixels { px: [1, 1], rgba: vec![0; MOST_KEPT * 2 / 5] }));
        let key = |n: u8| ([n; 32], 64);
        k.put(key(1), big());
        k.put(key(2), big());
        assert!(k.get(&key(1)).is_some());
        k.put(key(3), big());
        let there = [1, 2, 3].map(|n| k.get(&key(n)).is_some());
        assert_eq!(there, [true, false, true]);
    }

    #[test]
    fn a_picture_is_read_at_the_size_it_is_shown() {
        let s = Source { px: [1500, 900], ..Source::default() };
        assert!(s.level(90.0) >= 90 && s.level(90.0) < 200);
        assert_eq!(s.level(1100.0), 1500, "never more than it has");
        assert_eq!(s.level(f64::NAN), SMALLEST);
    }
}
