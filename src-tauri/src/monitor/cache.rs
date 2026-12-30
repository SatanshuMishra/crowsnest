use std::cmp::Reverse;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::model::{PlayerStats, Region, StatMode};

const LIFETIME: Duration = Duration::from_secs(30 * 60);
const CAPACITY: usize = 300;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CacheKey {
    name: String,
    ship_id: u64,
    mode: StatMode,
    region: Region,
}

impl CacheKey {
    pub fn new(name: &str, ship_id: u64, mode: StatMode, region: Region) -> CacheKey {
        CacheKey {
            name: name.to_lowercase(),
            ship_id,
            mode,
            region,
        }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    stats: PlayerStats,
    stored_at: Instant,
}

impl Entry {
    fn is_fresh(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.stored_at) < LIFETIME
    }
}

#[derive(Debug, Default)]
pub struct SessionCache {
    entries: HashMap<CacheKey, Entry>,
}

impl SessionCache {
    pub fn get(&self, key: &CacheKey, now: Instant) -> Option<&PlayerStats> {
        self.entries
            .get(key)
            .filter(|entry| entry.is_fresh(now))
            .map(|entry| &entry.stats)
    }

    pub fn storing(self, rows: Vec<(CacheKey, PlayerStats)>, now: Instant) -> SessionCache {
        let changed: Vec<(CacheKey, Entry)> = rows
            .into_iter()
            .filter(|(key, stats)| {
                self.entries
                    .get(key)
                    .is_none_or(|entry| !entry.is_fresh(now) || entry.stats != *stats)
            })
            .map(|(key, stats)| {
                (
                    key,
                    Entry {
                        stats,
                        stored_at: now,
                    },
                )
            })
            .collect();
        if changed.is_empty() {
            return self;
        }
        let fresh: Vec<(CacheKey, Entry)> = self
            .entries
            .into_iter()
            .filter(|(_, entry)| entry.is_fresh(now))
            .chain(changed)
            .collect();
        SessionCache {
            entries: newest(fresh),
        }
    }
}

fn newest(entries: Vec<(CacheKey, Entry)>) -> HashMap<CacheKey, Entry> {
    let by_key: HashMap<CacheKey, Entry> = entries.into_iter().collect();
    if by_key.len() <= CAPACITY {
        return by_key;
    }
    let mut by_age: Vec<(CacheKey, Entry)> = by_key.into_iter().collect();
    by_age.sort_by_key(|(_, entry)| Reverse(entry.stored_at));
    by_age.into_iter().take(CAPACITY).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ShipStatsState, StatLine};

    fn row(account_id: u64, battles: u64) -> PlayerStats {
        PlayerStats::Loaded {
            account_id,
            overall: StatLine {
                battles,
                ..StatLine::default()
            },
            overall_solo: None,
            overall_div2: None,
            overall_div3: None,
            ship: None,
            ship_solo: None,
            ship_div2: None,
            ship_div3: None,
            same_class: None,
            same_class_solo: None,
            ship_state: ShipStatsState::Ready,
            created_at: None,
            karma: None,
            community_karma: None,
        }
    }

    fn key(name: &str) -> CacheKey {
        CacheKey::new(name, 7, StatMode::Random, Region::Eu)
    }

    fn minutes(count: u64) -> Duration {
        Duration::from_secs(count * 60)
    }

    #[test]
    fn a_row_is_served_for_thirty_minutes_after_it_was_stored() {
        let start = Instant::now();
        let cache = SessionCache::default().storing(vec![(key("Seen"), row(5, 10))], start);
        assert_eq!(
            cache.get(&key("Seen"), start + minutes(29)),
            Some(&row(5, 10))
        );
        assert_eq!(cache.get(&key("Seen"), start + minutes(30)), None);
    }

    #[test]
    fn the_name_matches_in_any_case_but_ship_mode_and_server_must_match() {
        let start = Instant::now();
        let cache = SessionCache::default().storing(vec![(key("Seen"), row(5, 10))], start);
        assert!(cache.get(&key("SEEN"), start).is_some());
        let other_ship = CacheKey::new("Seen", 8, StatMode::Random, Region::Eu);
        let other_mode = CacheKey::new("Seen", 7, StatMode::Ranked, Region::Eu);
        let other_server = CacheKey::new("Seen", 7, StatMode::Random, Region::Na);
        for other in [other_ship, other_mode, other_server] {
            assert_eq!(cache.get(&other, start), None, "{other:?}");
        }
    }

    #[test]
    fn a_newer_row_replaces_the_one_stored_before() {
        let start = Instant::now();
        let cache = SessionCache::default()
            .storing(vec![(key("Seen"), row(5, 10))], start)
            .storing(vec![(key("Seen"), row(5, 11))], start + minutes(20));
        assert_eq!(
            cache.get(&key("Seen"), start + minutes(45)),
            Some(&row(5, 11))
        );
    }

    #[test]
    fn storing_the_same_row_again_keeps_its_original_time() {
        let start = Instant::now();
        let cache = SessionCache::default()
            .storing(vec![(key("Seen"), row(5, 10))], start)
            .storing(vec![(key("Seen"), row(5, 10))], start + minutes(20));
        assert_eq!(cache.get(&key("Seen"), start + minutes(31)), None);
    }

    #[test]
    fn the_oldest_rows_make_way_beyond_three_hundred() {
        let start = Instant::now();
        let cache = (0..CAPACITY as u64 + 5).fold(SessionCache::default(), |cache, index| {
            cache.storing(
                vec![(key(&format!("player{index}")), row(index, 1))],
                start + Duration::from_secs(index),
            )
        });
        let later = start + minutes(10);
        assert_eq!(cache.entries.len(), CAPACITY);
        assert_eq!(cache.get(&key("player4"), later), None);
        assert!(cache.get(&key("player5"), later).is_some());
        assert!(
            cache
                .get(&key(&format!("player{}", CAPACITY + 4)), later)
                .is_some()
        );
    }

    #[test]
    fn expired_rows_are_dropped_when_new_ones_arrive() {
        let start = Instant::now();
        let cache = SessionCache::default()
            .storing(vec![(key("Old"), row(1, 1))], start)
            .storing(vec![(key("New"), row(2, 1))], start + minutes(31));
        assert_eq!(cache.entries.len(), 1);
    }
}
