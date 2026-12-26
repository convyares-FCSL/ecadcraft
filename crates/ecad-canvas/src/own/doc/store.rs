// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! A copy-on-write entity store with draw order.
//!
//! Entities live in chunks (`Arc<Vec<Arc<Entity>>>`) in draw order, and a sharded handle index
//! maps each handle to the stable id of its chunk. Cloning a store (an undo snapshot) copies
//! only the chunk and shard pointers; an edit copies one chunk and one shard.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Entity, Handle};

const CHUNK_MAX: usize = 1024;
const SHARDS: usize = 64;

/// A content token no store has had: one count for the process (a `u64` does not run out).
fn next_token() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Clone, Debug, Default)]
struct Chunk {
    id: u32,
    items: Vec<Arc<Entity>>,
}

#[derive(Clone, Debug)]
pub struct EntityStore {
    chunks: Vec<Arc<Chunk>>,
    shards: Vec<Arc<Shard>>,
    len: usize,
    next_chunk: u32,
    /// This state of the entities ([`EntityStore::content_token`]). Not part of [`PartialEq`].
    token: u64,
}

impl Default for EntityStore {
    fn default() -> Self {
        EntityStore {
            chunks: Vec::new(),
            shards: (0..SHARDS).map(|_| Arc::new(Shard::default())).collect(),
            len: 0,
            next_chunk: 0,
            token: next_token(),
        }
    }
}

impl PartialEq for EntityStore {
    fn eq(&self, other: &Self) -> bool {
        self.len == other.len && self.iter().zip(other.iter()).all(|(a, b)| Arc::ptr_eq(a, b) || a == b)
    }
}

/// Which chunk holds each handle.
type Shard = HashMap<Handle, u32, BuildHasherDefault<HandleHasher>>;

/// Spreads handles, which mostly count up, over a shard: a large page is filed again on every edit.
#[derive(Clone, Default)]
struct HandleHasher(u64);

impl Hasher for HandleHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|b| self.write_u64(u64::from(*b)));
    }
    fn write_u64(&mut self, n: u64) {
        // Another multiplier than `shard_of`'s, whose upper bits are the same for all of one shard.
        let n = (self.0 ^ n).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        self.0 = n ^ (n >> 32);
    }
}

fn shard_of(h: Handle) -> usize {
    // Fibonacci hashing spreads sequential handles across shards.
    ((h.0.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58) as usize) % SHARDS
}

impl EntityStore {
    pub fn new() -> Self {
        Self::default()
    }
    /// A number for this state of the entities: a clone has it too, and every edit gives the
    /// store a number no store has had, so two stores with one token hold the same entities in
    /// the same order. What is derived from the entities can be kept
    /// under it. Not part of [`PartialEq`]: equal stores can have different tokens.
    pub fn content_token(&self) -> u64 {
        self.token
    }
    /// The entities are about to change: a new token.
    fn edited(&mut self) {
        self.token = next_token();
    }
    pub fn len(&self) -> usize {
        self.len
    }
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }
    /// Iterate in draw order.
    pub fn iter(&self) -> impl Iterator<Item = &Arc<Entity>> + '_ {
        self.chunks.iter().flat_map(|c| c.items.iter())
    }
    /// Iterate from the top of the draw order down.
    pub fn iter_rev(&self) -> impl Iterator<Item = &Arc<Entity>> + '_ {
        self.chunks.iter().rev().flat_map(|c| c.items.iter().rev())
    }
    /// Iterate in draw order from the entity `h` on; nothing when it is absent.
    pub fn iter_from(&self, h: Handle) -> impl Iterator<Item = &Arc<Entity>> + '_ {
        let pos = self.chunk_id(h).and_then(|id| self.chunk_pos(id)).unwrap_or(self.chunks.len());
        self.chunks.iter().skip(pos).flat_map(|c| c.items.iter()).skip_while(move |e| e.handle != h)
    }
    pub fn handles(&self) -> Vec<Handle> {
        self.iter().map(|e| e.handle).collect()
    }
    pub fn contains(&self, h: Handle) -> bool {
        self.chunk_id(h).is_some()
    }
    fn chunk_id(&self, h: Handle) -> Option<u32> {
        self.shards.get(shard_of(h)).and_then(|s| s.get(&h).copied())
    }
    fn chunk_pos(&self, id: u32) -> Option<usize> {
        self.chunks.iter().position(|c| c.id == id)
    }
    pub fn get(&self, h: Handle) -> Option<&Arc<Entity>> {
        let pos = self.chunk_pos(self.chunk_id(h)?)?;
        self.chunks.get(pos)?.items.iter().find(|e| e.handle == h)
    }
    fn set_index(&mut self, h: Handle, chunk: Option<u32>) {
        if let Some(shard) = self.shards.get_mut(shard_of(h)) {
            let m = Arc::make_mut(shard);
            match chunk {
                Some(c) => {
                    m.insert(h, c);
                }
                None => {
                    m.remove(&h);
                }
            }
        }
    }
    fn new_chunk(&mut self) -> Arc<Chunk> {
        let id = self.next_chunk;
        self.next_chunk = self.next_chunk.wrapping_add(1);
        Arc::new(Chunk { id, items: Vec::with_capacity(64) })
    }
    /// Append on top of the draw order. Replaces an entity with the same handle in place. One that another store holds is
    /// shared with it.
    pub fn push(&mut self, e: impl Into<Arc<Entity>>) {
        let e = e.into();
        let needs_new = self.chunks.last().is_none_or(|c| c.items.len() >= CHUNK_MAX);
        let next = if needs_new { self.next_chunk } else { self.chunks.last().map_or(0, |c| c.id) };
        let Some(shard) = self.shards.get_mut(shard_of(e.handle)) else { return };
        match Arc::make_mut(shard).entry(e.handle) {
            Entry::Occupied(_) => {
                self.replace(Arc::unwrap_or_clone(e));
                return;
            }
            Entry::Vacant(v) => {
                v.insert(next);
            }
        }
        self.edited();
        if needs_new {
            let c = self.new_chunk();
            self.chunks.push(c);
        }
        let Some(last) = self.chunks.last_mut() else { return };
        Arc::make_mut(last).items.push(e);
        self.len += 1;
    }
    /// Replace the entity with the same handle, keeping its draw position. Returns false if absent.
    pub fn replace(&mut self, e: Entity) -> bool {
        let Some(id) = self.chunk_id(e.handle) else { return false };
        let Some(pos) = self.chunk_pos(id) else { return false };
        self.edited();
        let Some(c) = self.chunks.get_mut(pos) else { return false };
        let chunk = Arc::make_mut(c);
        if let Some(slot) = chunk.items.iter_mut().find(|x| x.handle == e.handle) {
            *slot = Arc::new(e);
            true
        } else {
            false
        }
    }
    pub fn remove(&mut self, h: Handle) -> Option<Arc<Entity>> {
        let id = self.chunk_id(h)?;
        let pos = self.chunk_pos(id)?;
        self.edited();
        let c = self.chunks.get_mut(pos)?;
        let chunk = Arc::make_mut(c);
        let i = chunk.items.iter().position(|x| x.handle == h)?;
        let e = chunk.items.remove(i);
        let empty = chunk.items.is_empty();
        if empty {
            self.chunks.remove(pos);
        }
        self.set_index(h, None);
        self.len = self.len.saturating_sub(1);
        Some(e)
    }
    /// Modify an entity in place through a closure (copy-on-write).
    pub fn modify<F: FnOnce(&mut Entity)>(&mut self, h: Handle, f: F) -> bool {
        let Some(id) = self.chunk_id(h) else { return false };
        let Some(pos) = self.chunk_pos(id) else { return false };
        self.edited();
        let Some(c) = self.chunks.get_mut(pos) else { return false };
        let chunk = Arc::make_mut(c);
        match chunk.items.iter_mut().find(|x| x.handle == h) {
            Some(slot) => {
                f(Arc::make_mut(slot));
                true
            }
            None => false,
        }
    }
    /// The shapes directly under and over `h` in the draw order.
    pub fn neighbours(&self, h: Handle) -> Option<(Option<Handle>, Option<Handle>)> {
        let pos = self.chunk_pos(self.chunk_id(h)?)?;
        let items = &self.chunks.get(pos)?.items;
        let i = items.iter().position(|e| e.handle == h)?;
        let below = match i.checked_sub(1) {
            Some(j) => items.get(j),
            None => pos.checked_sub(1).and_then(|p| self.chunks.get(p)).and_then(|c| c.items.last()),
        };
        let above = items.get(i + 1).or_else(|| self.chunks.get(pos + 1).and_then(|c| c.items.first()));
        Some((below.map(|e| e.handle), above.map(|e| e.handle)))
    }
    /// Move `h` directly above (`above`) or under `anchor` in the draw order. False (and nothing
    /// moves) when either is absent or they are the same object.
    pub fn move_next_to(&mut self, h: Handle, anchor: Handle, above: bool) -> bool {
        if h == anchor || !self.contains(anchor) {
            return false;
        }
        let Some(e) = self.remove(h) else { return false };
        let at = self.chunk_id(anchor).and_then(|id| Some((id, self.chunk_pos(id)?)));
        let Some((id, pos)) = at else {
            // Unreachable in practice (the anchor was present); keep the object on top.
            self.push(e);
            return false;
        };
        self.edited();
        let Some(c) = self.chunks.get_mut(pos) else {
            // Unreachable in practice too; never lose the object.
            self.push(e);
            return false;
        };
        let chunk = Arc::make_mut(c);
        let i = chunk.items.iter().position(|x| x.handle == anchor).unwrap_or(chunk.items.len());
        let i = if above { (i + 1).min(chunk.items.len()) } else { i };
        chunk.items.insert(i, e);
        let split = chunk.items.len() > 2 * CHUNK_MAX;
        self.set_index(h, Some(id));
        self.len += 1;
        if split {
            self.split_chunk(pos);
        }
        true
    }
    /// Split an oversized chunk in two, keeping the order.
    fn split_chunk(&mut self, pos: usize) {
        let mut fresh = self.new_chunk();
        let Some(c) = self.chunks.get_mut(pos) else { return };
        let chunk = Arc::make_mut(c);
        let tail = chunk.items.split_off(chunk.items.len() / 2);
        let new = Arc::make_mut(&mut fresh);
        new.items = tail;
        let (id, moved): (u32, Vec<Handle>) = (new.id, new.items.iter().map(|e| e.handle).collect());
        self.chunks.insert(pos + 1, fresh);
        for h in moved {
            self.set_index(h, Some(id));
        }
    }
    /// True when `other` shares every chunk with `self` (same draw order, same entities). Holding
    /// a clone of a store makes this exact: any edit to the original copies the touched chunk.
    pub fn same_as(&self, other: &EntityStore) -> bool {
        self.len == other.len && self.chunks.len() == other.chunks.len() && self.chunks.iter().zip(&other.chunks).all(|(a, b)| Arc::ptr_eq(a, b))
    }
    /// The chunks in draw order as (identity key, entities). A key is stable for as long as any
    /// clone of this store is alive and changes whenever the chunk is edited (copy-on-write), so
    /// caches holding a clone can reuse per-chunk work.
    pub fn chunk_slices(&self) -> impl Iterator<Item = (usize, &[Arc<Entity>])> + '_ {
        self.chunks.iter().map(|c| (Arc::as_ptr(c) as usize, c.items.as_slice()))
    }
    /// The last entity in draw order.
    pub fn last(&self) -> Option<&Arc<Entity>> {
        self.chunks.last().and_then(|c| c.items.last())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own::doc::{EntityKind, Point};
    use crate::own::geom::Vec2;

    fn ent(h: u64) -> Entity {
        Entity::new(Handle(h), EntityKind::Point(Point { p: Vec2::new(h as f64, 0.0).to3(0.0), angle: 0.0 }))
    }

    /// One token per state of the entities: shared by clones, new after every kind of edit, and
    /// different for copies edited apart.
    #[test]
    fn a_content_token_names_one_state_of_the_entities() {
        let mut a = EntityStore::new();
        for h in 1..=3 {
            a.push(ent(h));
        }
        assert_eq!(a.clone().content_token(), a.content_token(), "a clone holds the same entities");
        let (mut b, mut c) = (a.clone(), a.clone());
        assert!(b.modify(Handle(1), |e| e.common.layer = "B".into()));
        assert!(c.modify(Handle(1), |e| e.common.layer = "C".into()));
        assert_ne!(b.content_token(), c.content_token(), "copies edited apart");
        assert_ne!(b.content_token(), a.content_token());
        let edits: [fn(&mut EntityStore); 4] = [
            |s| s.push(ent(9)),
            |s| {
                s.replace(ent(2));
            },
            |s| {
                s.remove(Handle(3));
            },
            |s| {
                s.move_next_to(Handle(1), Handle(2), true);
            },
        ];
        for (i, edit) in edits.iter().enumerate() {
            let mut s = a.clone();
            edit(&mut s);
            assert_ne!(s.content_token(), a.content_token(), "edit {i}");
        }
    }

    #[test]
    fn push_get_remove() {
        let mut s = EntityStore::new();
        for h in 1..=3000 {
            s.push(ent(h));
        }
        assert_eq!(s.len(), 3000);
        assert!(s.get(Handle(1500)).is_some());
        assert!(s.remove(Handle(1500)).is_some());
        assert!(s.get(Handle(1500)).is_none());
        assert_eq!(s.len(), 2999);
        assert_eq!(s.iter().count(), 2999);
    }

    #[test]
    fn snapshots_are_independent() {
        let mut s = EntityStore::new();
        for h in 1..=10 {
            s.push(ent(h));
        }
        let snap = s.clone();
        s.remove(Handle(3));
        s.modify(Handle(4), |e| e.common.layer = "X".into());
        assert!(snap.get(Handle(3)).is_some());
        assert_eq!(snap.get(Handle(4)).map(|e| e.common.layer.as_str()), Some("0"));
        assert_eq!(s.get(Handle(4)).map(|e| e.common.layer.as_str()), Some("X"));
    }

    fn order(s: &EntityStore) -> Vec<u64> {
        s.iter().map(|e| e.handle.0).collect()
    }

    #[test]
    fn an_object_moves_next_to_another() {
        let mut s = EntityStore::new();
        for h in 1..=5 {
            s.push(ent(h));
        }
        assert!(s.move_next_to(Handle(1), Handle(3), true));
        assert_eq!(order(&s), [2, 3, 1, 4, 5]);
        assert_eq!(s.iter_rev().map(|e| e.handle.0).collect::<Vec<_>>(), [5, 4, 1, 3, 2], "top down");
        assert!(s.move_next_to(Handle(5), Handle(2), false));
        assert_eq!(order(&s), [5, 2, 3, 1, 4]);
        assert!(!s.move_next_to(Handle(5), Handle(5), true));
        assert!(!s.move_next_to(Handle(5), Handle(99), true));
        assert!(!s.move_next_to(Handle(99), Handle(5), true));
        assert_eq!(order(&s), [5, 2, 3, 1, 4]);
        assert_eq!(s.len(), 5);
        assert!(s.get(Handle(3)).is_some());
    }

    #[test]
    fn a_store_shares_what_another_holds_and_reads_on_from_any_entity() {
        let mut a = EntityStore::new();
        (1..=3000).for_each(|h| a.push(ent(h)));
        let mut b = EntityStore::new();
        a.iter().for_each(|e| b.push(e.clone()));
        assert!(a == b && a.iter().zip(b.iter()).all(|(x, y)| Arc::ptr_eq(x, y)));
        assert_eq!(a.iter_from(Handle(2999)).map(|e| e.handle.0).collect::<Vec<_>>(), [2999, 3000]);
        assert_eq!(a.iter_from(Handle(9000)).count(), 0);
    }

    #[test]
    fn move_next_to_splits_big_chunks() {
        let mut s = EntityStore::new();
        for h in 1..=3000 {
            s.push(ent(h));
        }
        // Pile everything into the first chunk, under handle 1.
        for h in 1500..=3000 {
            assert!(s.move_next_to(Handle(h), Handle(1), true));
        }
        assert_eq!(s.len(), 3000);
        assert!(s.chunks.iter().all(|c| c.items.len() <= 2 * CHUNK_MAX));
        let o = order(&s);
        assert_eq!(o.first(), Some(&1));
        assert_eq!(o.get(1), Some(&3000));
        for h in 1..=3000 {
            assert_eq!(s.get(Handle(h)).map(|e| e.handle.0), Some(h));
        }
    }
}
