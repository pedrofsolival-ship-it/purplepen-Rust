//! A hash map that enumerates in the order of a .NET `Dictionary<TKey, TValue>`.
//!
//! The .NET dictionary keeps its entries in an array. A new entry goes to the end, unless an entry was removed:
//! removed entries form a free list (last removed first), and the next added entry reuses the most recently
//! freed slot. Enumeration walks the array in slot order. `ObjectStore.Save` writes the objects in that order,
//! so a file saved after removals and additions only matches the C# program if the order is reproduced.
//!
//! Replacing the value of an existing key keeps its slot. [`Dictionary::clear`] empties the array and the free
//! list, like `Dictionary.Clear`.

use std::collections::HashMap;
use std::hash::Hash;

/// One slot of the entry array.
#[derive(Debug, Clone)]
enum Slot<K, V> {
    /// A live entry.
    Used(K, V),
    /// A removed entry; holds the index of the next free slot in the free list, if any.
    Free(Option<usize>),
}

/// A dictionary with the enumeration order of `System.Collections.Generic.Dictionary`.
#[derive(Debug)]
pub struct Dictionary<K, V> {
    /// The entry array; its length is the high-water mark of .NET's `count`.
    slots: Vec<Slot<K, V>>,
    /// Head of the free list (the most recently freed slot).
    free_head: Option<usize>,
    /// Number of live entries.
    len: usize,
    /// Slot index of each key.
    index: HashMap<K, usize>,
}

impl<K: Hash + Eq + Clone, V: Clone> Clone for Dictionary<K, V> {
    /// Copies the dictionary like `new Dictionary(d)` in .NET: the entries keep their enumeration order and the
    /// free slots are dropped (compacted), so the copy enumerates in the order a C# clone would.
    fn clone(&self) -> Self {
        let mut copy = Dictionary::new();
        for (key, value) in self.iter() {
            copy.insert(key.clone(), value.clone());
        }
        copy
    }
}

impl<K: Hash + Eq + Clone, V> Default for Dictionary<K, V> {
    /// An empty dictionary.
    fn default() -> Self {
        Dictionary::new()
    }
}

impl<K: Hash + Eq + Clone, V> Dictionary<K, V> {
    /// Creates an empty dictionary.
    pub fn new() -> Dictionary<K, V> {
        Dictionary { slots: Vec::new(), free_head: None, len: 0, index: HashMap::new() }
    }

    /// Number of entries (`Count`).
    pub fn len(&self) -> usize {
        self.len
    }

    /// True when there are no entries.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True when the key is present (`ContainsKey`).
    pub fn contains_key(&self, key: &K) -> bool {
        self.index.contains_key(key)
    }

    /// The value of a key (`TryGetValue`).
    pub fn get(&self, key: &K) -> Option<&V> {
        match self.index.get(key).map(|&i| &self.slots[i]) {
            Some(Slot::Used(_, value)) => Some(value),
            _ => None,
        }
    }

    /// Sets the value of a key (`dict[key] = value`): an existing key keeps its slot, a new key takes the
    /// most recently freed slot or the end of the array. Returns the previous value, if any.
    pub fn insert(&mut self, key: K, value: V) -> Option<V> {
        if let Some(&slot_index) = self.index.get(&key) {
            let old = std::mem::replace(&mut self.slots[slot_index], Slot::Used(key, value));
            return match old {
                Slot::Used(_, old_value) => Some(old_value),
                Slot::Free(_) => None,
            };
        }
        let slot_index = match self.free_head {
            Some(free_index) => {
                let next = match self.slots[free_index] {
                    Slot::Free(next) => next,
                    Slot::Used(..) => None,
                };
                self.free_head = next;
                self.slots[free_index] = Slot::Used(key.clone(), value);
                free_index
            }
            None => {
                self.slots.push(Slot::Used(key.clone(), value));
                self.slots.len() - 1
            }
        };
        self.index.insert(key, slot_index);
        self.len += 1;
        None
    }

    /// Removes a key (`Remove`); its slot becomes the head of the free list. Returns the removed value.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let slot_index = self.index.remove(key)?;
        let old = std::mem::replace(&mut self.slots[slot_index], Slot::Free(self.free_head));
        self.free_head = Some(slot_index);
        self.len -= 1;
        match old {
            Slot::Used(_, value) => Some(value),
            Slot::Free(_) => None,
        }
    }

    /// Removes all entries (`Clear`).
    pub fn clear(&mut self) {
        self.slots.clear();
        self.free_head = None;
        self.len = 0;
        self.index.clear();
    }

    /// The entries in .NET enumeration order.
    pub fn iter(&self) -> impl Iterator<Item = (&K, &V)> {
        self.slots.iter().filter_map(|slot| match slot {
            Slot::Used(key, value) => Some((key, value)),
            Slot::Free(_) => None,
        })
    }

    /// The keys in .NET enumeration order (`Keys`).
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.iter().map(|(key, _)| key)
    }

    /// The values in .NET enumeration order (`Values`).
    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.iter().map(|(_, value)| value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Keys in enumeration order.
    fn order(d: &Dictionary<i32, i32>) -> Vec<i32> {
        d.keys().copied().collect()
    }

    /// Without removals the order is the insertion order.
    #[test]
    fn insertion_order_without_removals() {
        let mut d = Dictionary::new();
        for k in [5, 3, 9, 1] {
            d.insert(k, k * 10);
        }
        assert_eq!(order(&d), vec![5, 3, 9, 1]);
        d.insert(3, 99);
        assert_eq!(order(&d), vec![5, 3, 9, 1]);
        assert_eq!(d.get(&3), Some(&99));
        assert_eq!(d.len(), 4);
    }

    /// A removed slot is reused by the next addition, most recently freed first (observed on .NET 10).
    #[test]
    fn freed_slots_are_reused_last_freed_first() {
        let mut d = Dictionary::new();
        for k in 1..=3 {
            d.insert(k, 0);
        }
        d.remove(&1);
        d.insert(4, 0);
        assert_eq!(order(&d), vec![4, 2, 3]);

        let mut d = Dictionary::new();
        for k in 1..=3 {
            d.insert(k, 0);
        }
        d.remove(&1);
        d.remove(&3);
        d.insert(4, 0);
        d.insert(5, 0);
        assert_eq!(order(&d), vec![5, 2, 4]);
        d.insert(6, 0);
        assert_eq!(order(&d), vec![5, 2, 4, 6]);
    }

    /// Clear forgets the free list.
    #[test]
    fn clear_resets_the_free_list() {
        let mut d = Dictionary::new();
        d.insert(1, 0);
        d.insert(2, 0);
        d.remove(&1);
        d.clear();
        d.insert(7, 0);
        d.insert(8, 0);
        assert_eq!(order(&d), vec![7, 8]);
        assert!(d.remove(&99).is_none());
    }

    /// Regression (G2 I6): cloning compacts like `new Dictionary(d)`: the free slots are dropped, so the next
    /// added key goes to the end instead of reusing a freed slot.
    #[test]
    fn clone_compacts_free_slots() {
        let mut d = Dictionary::new();
        for k in [1, 2, 3, 4] {
            d.insert(k, k);
        }
        d.remove(&2);
        let mut original = d;
        let mut copy = original.clone();
        assert_eq!(order(&copy), vec![1, 3, 4]);
        original.insert(9, 9);
        copy.insert(9, 9);
        assert_eq!(order(&original), vec![1, 9, 3, 4]);
        assert_eq!(order(&copy), vec![1, 3, 4, 9]);
    }
}
