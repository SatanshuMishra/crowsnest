use std::cmp::Reverse;
use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
struct Entry<V> {
    value: V,
    stored_at: Instant,
}

#[derive(Debug)]
pub struct Memory<K, V, const MINUTES: u64, const CAPACITY: usize> {
    entries: HashMap<K, Entry<V>>,
}

impl<K, V, const MINUTES: u64, const CAPACITY: usize> Default for Memory<K, V, MINUTES, CAPACITY> {
    fn default() -> Self {
        Memory {
            entries: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash, V, const MINUTES: u64, const CAPACITY: usize> Memory<K, V, MINUTES, CAPACITY> {
    pub fn get(&self, key: &K, now: Instant) -> Option<&V> {
        self.entries
            .get(key)
            .filter(|entry| Self::is_fresh(entry, now))
            .map(|entry| &entry.value)
    }

    pub fn storing(self, key: K, value: V, now: Instant) -> Self {
        let entry = Entry {
            value,
            stored_at: now,
        };
        let fresh: HashMap<K, Entry<V>> = self
            .entries
            .into_iter()
            .filter(|(_, entry)| Self::is_fresh(entry, now))
            .chain([(key, entry)])
            .collect();
        Memory {
            entries: newest(fresh, CAPACITY),
        }
    }

    fn is_fresh(entry: &Entry<V>, now: Instant) -> bool {
        now.saturating_duration_since(entry.stored_at) < Duration::from_secs(MINUTES * 60)
    }
}

fn newest<K: Eq + Hash, V>(entries: HashMap<K, Entry<V>>, capacity: usize) -> HashMap<K, Entry<V>> {
    if entries.len() <= capacity {
        return entries;
    }
    let mut by_age: Vec<(K, Entry<V>)> = entries.into_iter().collect();
    by_age.sort_by_key(|(_, entry)| Reverse(entry.stored_at));
    by_age.into_iter().take(capacity).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Shelf = Memory<u64, &'static str, 30, 3>;

    #[test]
    fn a_value_is_served_until_its_minutes_are_up() {
        let start = Instant::now();
        let shelf = Shelf::default().storing(1, "first", start);
        let after = |minutes: u64| start + Duration::from_secs(minutes * 60);
        assert_eq!(shelf.get(&1, after(29)), Some(&"first"));
        assert_eq!(shelf.get(&1, after(30)), None);
        assert_eq!(shelf.get(&2, start), None);
    }

    #[test]
    fn the_oldest_values_make_way_beyond_the_capacity() {
        let start = Instant::now();
        let shelf = (0..5).fold(Shelf::default(), |shelf, key| {
            shelf.storing(key, "kept", start + Duration::from_secs(key))
        });
        let later = start + Duration::from_secs(10);
        let kept: Vec<u64> = (0..5)
            .filter(|key| shelf.get(key, later).is_some())
            .collect();
        assert_eq!(kept, vec![2, 3, 4]);
    }
}
