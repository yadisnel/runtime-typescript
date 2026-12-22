//! A hashmap with "external hashing": nodes are hashed or compared for
//! equality only with some external context provided on lookup/insert.
//! This allows very memory-efficient data structures where
//! node-internal data references some other storage (e.g., offsets into
//! an array or pool of shared data).

use core::hash::{Hash, Hasher};

/// Trait that allows for equality comparison given some external
/// context.
///
/// Note that this trait is implemented by the *context*, rather than
/// the item type, for somewhat complex lifetime reasons (lack of GATs
/// to allow `for<'ctx> Ctx<'ctx>`-like associated types in traits on
/// the value type).
pub trait CtxEq<V1: ?Sized, V2: ?Sized> {
    /// Determine whether `a` and `b` are equal, given the context in
    /// `self` and the union-find data structure `uf`.
    fn ctx_eq(&self, a: &V1, b: &V2) -> bool;
}

/// Trait that allows for hashing given some external context.
pub trait CtxHash<Value: ?Sized>: CtxEq<Value, Value> {
    /// Compute the hash of `value`, given the context in `self` and
    /// the union-find data structure `uf`.
    fn ctx_hash<H: Hasher>(&self, state: &mut H, value: &Value);
}

/// A null-comparator context type for underlying value types that
/// already have `Eq` and `Hash`.
#[derive(Default)]
pub struct NullCtx;

impl<V: Eq + Hash> CtxEq<V, V> for NullCtx {
    fn ctx_eq(&self, a: &V, b: &V) -> bool {
        a.eq(b)
    }
}
impl<V: Eq + Hash> CtxHash<V> for NullCtx {
    fn ctx_hash<H: Hasher>(&self, state: &mut H, value: &V) {
        value.hash(state);
    }
}

/// A bucket in the hash table.
///
/// Some performance-related design notes: we cache the hashcode for
/// speed, as this often buys a few percent speed in
/// interning-table-heavy workloads. We only keep the low 32 bits of
/// the hashcode, for memory efficiency: in common use, `K` and `V`
/// are often 32 bits also, and a 12-byte bucket is measurably better
/// than a 16-byte bucket.
struct BucketData<K, V> {
    hash: u32,
    k: K,
    v: V,
}

/// A HashMap that takes external context for all operations.
///
/// The pairs are kept in the order of their insertion, and `slots` is an
/// open-addressing table with linear probing over them: 0 is an empty slot and
/// any other number is one more than the index of a pair. Pairs are never
/// removed, so a probe ends at the first empty slot.
pub struct CtxHashMap<K, V> {
    entries: Vec<BucketData<K, V>>,
    slots: Vec<u32>,
}

/// The fewest slots of a table with pairs.
const MIN_SLOTS: usize = 8;

/// The slots for `entries` pairs: a power of two of which at most three quarters are full.
fn slots_for(entries: usize) -> usize {
    (entries + entries / 3 + 1)
        .next_power_of_two()
        .max(MIN_SLOTS)
}

impl<K, V> CtxHashMap<K, V> {
    /// Create an empty hashmap with pre-allocated space for the given
    /// capacity.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
            slots: vec![0; slots_for(capacity)],
        }
    }

    /// The index of the pair with this hash for which `eq` holds, or the empty
    /// slot where the probe ended.
    fn find(&self, hash: u32, mut eq: impl FnMut(&K) -> bool) -> Result<usize, usize> {
        let mask = self.slots.len() - 1;
        let mut slot = hash as usize & mask;
        loop {
            let Some(index) = self.slots[slot].checked_sub(1) else {
                return Err(slot);
            };
            let entry = &self.entries[index as usize];
            if entry.hash == hash && eq(&entry.k) {
                return Ok(index as usize);
            }
            slot = (slot + 1) & mask;
        }
    }

    /// Adds a pair whose key is not in the map at the empty slot of its probe.
    fn push(&mut self, slot: usize, data: BucketData<K, V>) {
        self.entries.push(data);
        if slots_for(self.entries.len()) > self.slots.len() {
            self.grow();
        } else {
            self.slots[slot] = u32::try_from(self.entries.len()).expect("fewer than 2^32 pairs");
        }
    }

    /// Doubles the slots and places every pair again.
    fn grow(&mut self) {
        let mask = self.slots.len() * 2 - 1;
        self.slots.clear();
        self.slots.resize(mask + 1, 0);
        for (number, entry) in (1..).zip(&self.entries) {
            let mut slot = entry.hash as usize & mask;
            while self.slots[slot] != 0 {
                slot = (slot + 1) & mask;
            }
            self.slots[slot] = number;
        }
    }
}

fn compute_hash<Ctx, K>(ctx: &Ctx, k: &K) -> u32
where
    Ctx: CtxHash<K>,
{
    let mut hasher = crate::rustc_hash::FxHasher::default();
    ctx.ctx_hash(&mut hasher, k);
    hasher.finish() as u32
}

impl<K, V> CtxHashMap<K, V> {
    /// Insert a new key-value pair, returning the old value associated
    /// with this key (if any).
    pub fn insert<Ctx>(&mut self, k: K, v: V, ctx: &Ctx) -> Option<V>
    where
        Ctx: CtxEq<K, K> + CtxHash<K>,
    {
        let hash = compute_hash(ctx, &k);
        match self.find(hash, |key| ctx.ctx_eq(key, &k)) {
            Ok(index) => Some(core::mem::replace(&mut self.entries[index].v, v)),
            Err(slot) => {
                self.push(slot, BucketData { hash, k, v });
                None
            }
        }
    }

    /// Look up a key, returning a borrow of the value if present.
    pub fn get<'a, Q, Ctx>(&'a self, k: &Q, ctx: &Ctx) -> Option<&'a V>
    where
        Ctx: CtxEq<K, Q> + CtxHash<Q> + CtxHash<K>,
    {
        let hash = compute_hash(ctx, k);
        let index = self.find(hash, |key| ctx.ctx_eq(key, k)).ok()?;
        Some(&self.entries[index].v)
    }

    /// Look up a key, returning an `Entry` that refers to an existing
    /// value or allows inserting a new one.
    pub fn entry<'a, Ctx>(&'a mut self, k: K, ctx: &Ctx) -> Entry<'a, K, V>
    where
        Ctx: CtxEq<K, K> + CtxHash<K>,
    {
        let hash = compute_hash(ctx, &k);
        match self.find(hash, |key| ctx.ctx_eq(key, &k)) {
            Ok(index) => Entry::Occupied(OccupiedEntry {
                entry: &mut self.entries[index],
            }),
            Err(slot) => Entry::Vacant(VacantEntry {
                hash,
                key: k,
                slot,
                map: self,
            }),
        }
    }
}

/// A reference to an existing or vacant entry in the hash table.
pub enum Entry<'a, K, V> {
    Occupied(OccupiedEntry<'a, K, V>),
    Vacant(VacantEntry<'a, K, V>),
}

/// A reference to an occupied entry in the hash table.
pub struct OccupiedEntry<'a, K, V> {
    entry: &'a mut BucketData<K, V>,
}

/// A reference to a vacant entry in the hash table.
pub struct VacantEntry<'a, K, V> {
    hash: u32,
    key: K,
    slot: usize,
    map: &'a mut CtxHashMap<K, V>,
}

impl<'a, K, V> OccupiedEntry<'a, K, V> {
    /// Get the existing value.
    pub fn get(&self) -> &V {
        &self.entry.v
    }

    /// Get the existing value, mutably.
    pub fn get_mut(&mut self) -> &mut V {
        &mut self.entry.v
    }
}

impl<'a, K, V> VacantEntry<'a, K, V> {
    /// Insert a new value.
    pub fn insert(self, v: V) {
        let data = BucketData {
            hash: self.hash,
            k: self.key,
            v,
        };
        self.map.push(self.slot, data);
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[derive(Clone, Copy, Debug)]
    struct Key {
        index: u32,
    }
    struct Ctx {
        vals: &'static [&'static str],
    }
    impl CtxEq<Key, Key> for Ctx {
        fn ctx_eq(&self, a: &Key, b: &Key) -> bool {
            self.vals[a.index as usize].eq(self.vals[b.index as usize])
        }
    }
    impl CtxHash<Key> for Ctx {
        fn ctx_hash<H: Hasher>(&self, state: &mut H, value: &Key) {
            self.vals[value.index as usize].hash(state);
        }
    }

    #[test]
    fn test_basic() {
        let ctx = Ctx {
            vals: &["a", "b", "a"],
        };

        let k0 = Key { index: 0 };
        let k1 = Key { index: 1 };
        let k2 = Key { index: 2 };

        assert!(ctx.ctx_eq(&k0, &k2));
        assert!(!ctx.ctx_eq(&k0, &k1));
        assert!(!ctx.ctx_eq(&k2, &k1));

        let mut map: CtxHashMap<Key, u64> = CtxHashMap::with_capacity(4);
        assert_eq!(map.insert(k0, 42, &ctx), None);
        assert_eq!(map.insert(k2, 84, &ctx), Some(42));
        assert_eq!(map.get(&k1, &ctx), None);
        assert_eq!(*map.get(&k0, &ctx).unwrap(), 84);
    }

    /// Every key hashes to the same slot, so each probe walks over the others.
    struct Colliding;
    impl CtxEq<u32, u32> for Colliding {
        fn ctx_eq(&self, a: &u32, b: &u32) -> bool {
            a == b
        }
    }
    impl CtxHash<u32> for Colliding {
        fn ctx_hash<H: Hasher>(&self, _: &mut H, _: &u32) {}
    }

    fn fill_and_read(ctx: &(impl CtxHash<u32> + CtxEq<u32, u32>)) {
        let mut map = CtxHashMap::with_capacity(0);
        for key in 0..500_u32 {
            match map.entry(key, ctx) {
                Entry::Vacant(entry) => entry.insert(key * 2),
                Entry::Occupied(_) => panic!("{key} is new"),
            }
            match map.entry(key, ctx) {
                Entry::Occupied(mut entry) => *entry.get_mut() += 1,
                Entry::Vacant(_) => panic!("{key} is there"),
            }
        }
        for key in 0..500 {
            assert_eq!(map.get(&key, ctx), Some(&(key * 2 + 1)));
        }
        assert_eq!(map.get(&500, ctx), None);
    }

    #[test]
    fn grows_and_keeps_every_pair() {
        fill_and_read(&NullCtx);
        fill_and_read(&Colliding);
    }
}
