use alloc::vec::Vec;
use core::hash::{Hash, Hasher};

pub use alloc::collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList, VecDeque};

/// A simple FNV-1a hasher for the kernel's `HashMap`.
pub struct DefaultHasher(u64);

impl Default for DefaultHasher {
    fn default() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }
}

impl Hasher for DefaultHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 ^= *b as u64;
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

fn hash_key<K: Hash>(key: &K) -> usize {
    let mut hasher = DefaultHasher::default();
    key.hash(&mut hasher);
    hasher.finish() as usize
}

/// An open-addressing hash map.
pub struct HashMap<K, V> {
    buckets: Vec<Option<(K, V)>>,
    len: usize,
}

pub struct Iter<'a, K, V> {
    inner: core::slice::Iter<'a, Option<(K, V)>>,
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);

    fn next(&mut self) -> Option<Self::Item> {
        for entry in self.inner.by_ref() {
            if let Some((k, v)) = entry {
                return Some((k, v));
            }
        }
        None
    }
}

impl<K, V> HashMap<K, V> {
    pub const fn new() -> Self {
        Self {
            buckets: Vec::new(),
            len: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.next_power_of_two().max(16);
        let mut buckets = Vec::with_capacity(cap);
        buckets.resize_with(cap, || None);
        Self { buckets, len: 0 }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.buckets.clear();
        self.len = 0;
    }

    pub fn iter(&self) -> Iter<'_, K, V> {
        Iter {
            inner: self.buckets.iter(),
        }
    }
}

impl<K: Hash + Eq, V> HashMap<K, V> {
    fn insert_into(buckets: &mut [Option<(K, V)>], key: K, value: V) -> Option<V> {
        let mask = buckets.len() - 1;
        let mut idx = hash_key(&key) & mask;
        loop {
            if buckets[idx].is_none() {
                buckets[idx] = Some((key, value));
                return None;
            }
            if let Some((k, v)) = &mut buckets[idx] {
                if *k == key {
                    return Some(core::mem::replace(v, value));
                }
            }
            idx = (idx + 1) & mask;
        }
    }

    fn resize(&mut self, new_cap: usize) {
        let old = core::mem::take(&mut self.buckets);
        let cap = new_cap.next_power_of_two().max(16);
        let mut buckets = Vec::with_capacity(cap);
        buckets.resize_with(cap, || None);
        for entry in old {
            if let Some((k, v)) = entry {
                Self::insert_into(&mut buckets, k, v);
            }
        }
        self.buckets = buckets;
    }

    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if self.buckets.is_empty() || (self.len + 1) * 10 >= self.buckets.len() * 7 {
            let cap = if self.buckets.is_empty() {
                16
            } else {
                self.buckets.len() * 2
            };
            self.resize(cap);
        }
        let old = Self::insert_into(&mut self.buckets, key, value);
        if old.is_none() {
            self.len += 1;
        }
        old
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        if self.buckets.is_empty() {
            return None;
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(key) & mask;
        loop {
            match &self.buckets[idx] {
                Some((k, v)) => {
                    if k == key {
                        return Some(v);
                    }
                }
                None => return None,
            }
            idx = (idx + 1) & mask;
        }
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        if self.buckets.is_empty() {
            return None;
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(key) & mask;
        loop {
            match &self.buckets[idx] {
                Some((k, _)) => {
                    if k == key {
                        break;
                    }
                }
                None => return None,
            }
            idx = (idx + 1) & mask;
        }
        self.buckets[idx].as_mut().map(|(_, v)| v)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.get(key).is_some()
    }

    pub fn remove(&mut self, key: &K) -> Option<V> {
        if self.buckets.is_empty() {
            return None;
        }
        let mask = self.buckets.len() - 1;
        let mut idx = hash_key(key) & mask;
        loop {
            match &self.buckets[idx] {
                Some((k, _)) if k == key => break,
                Some(_) => idx = (idx + 1) & mask,
                None => return None,
            }
        }
        let (_, value) = self.buckets[idx].take()?;
        self.len -= 1;
        // Re-insert the following cluster so lookups do not stop at the hole.
        let mut next = (idx + 1) & mask;
        while let Some((k, v)) = self.buckets[next].take() {
            Self::insert_into(&mut self.buckets, k, v);
            next = (next + 1) & mask;
        }
        Some(value)
    }
}

impl<K, V> Default for HashMap<K, V> {
    fn default() -> Self {
        Self::new()
    }
}
