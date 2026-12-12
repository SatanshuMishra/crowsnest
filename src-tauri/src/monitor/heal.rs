use std::time::Duration;

use crate::wg::client::{WgError, is_transient};

const OPENING_DELAYS: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];
const STEADY_DELAY: Duration = Duration::from_secs(30);
const JITTER_SPREAD: f64 = 0.2;
const LOOKUP_BATCH: usize = 100;
const LOOKUPS_PER_BATCH: u32 = 3;
pub const ANSWER_RETRIES: u8 = 2;

pub fn base_delay(attempt: usize) -> Duration {
    OPENING_DELAYS.get(attempt).copied().unwrap_or(STEADY_DELAY)
}

pub fn healing_delay(attempt: usize, seed: u64) -> Duration {
    jittered(
        base_delay(attempt),
        unit_interval(mixed(seed, attempt as u64)),
    )
}

fn jittered(delay: Duration, unit: f64) -> Duration {
    delay.mul_f64(1.0 - JITTER_SPREAD + 2.0 * JITTER_SPREAD * unit.clamp(0.0, 1.0))
}

fn mixed(seed: u64, step: u64) -> u64 {
    let z = seed.wrapping_add(step.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn unit_interval(bits: u64) -> f64 {
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Automatic,
    Refresh,
}

impl Scope {
    pub fn retries(self, error: &WgError) -> bool {
        self == Scope::Refresh || is_transient(error)
    }

    pub fn asks_again(self, misses: u8) -> bool {
        self == Scope::Refresh || misses <= ANSWER_RETRIES
    }

    fn limited_by_budget(self) -> bool {
        self == Scope::Automatic
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    First,
    Retry,
}

pub type Wanted<K> = Vec<(K, Ask)>;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Budget {
    granted: u32,
    spent: u32,
}

impl Budget {
    pub fn for_players(players: usize) -> Budget {
        Budget {
            granted: first_pass_requests(players, players),
            spent: 0,
        }
    }

    pub fn within(self, requests: u32) -> Budget {
        Budget {
            granted: self.granted.min(requests),
            ..self
        }
    }

    pub fn left(self) -> u32 {
        self.granted.saturating_sub(self.spent)
    }

    pub fn spending(self, units: u32) -> Budget {
        Budget {
            spent: self.spent.saturating_add(units),
            ..self
        }
    }
}

pub fn first_pass_requests(players: usize, ship_requests: usize) -> u32 {
    LOOKUPS_PER_BATCH
        .saturating_mul(batches(players))
        .saturating_add(count(ship_requests))
}

fn batches(keys: usize) -> u32 {
    count(keys.div_ceil(LOOKUP_BATCH))
}

fn count(keys: usize) -> u32 {
    u32::try_from(keys).unwrap_or(u32::MAX)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim<K> {
    pub keys: Vec<K>,
    pub requests: u32,
    pub retries: u32,
}

pub fn claim_batched<K>(wanted: Wanted<K>, scope: Scope, budget: Budget) -> Claim<K> {
    let retrying = wanted.iter().any(|(_, ask)| *ask == Ask::Retry);
    let cost = if retrying { batches(wanted.len()) } else { 0 };
    let affordable = !scope.limited_by_budget() || cost <= budget.left();
    let keys: Vec<K> = wanted
        .into_iter()
        .filter(|(_, ask)| affordable || *ask == Ask::First)
        .map(|(key, _)| key)
        .collect();
    let requests = batches(keys.len());
    Claim {
        keys,
        requests,
        retries: if affordable { cost } else { 0 },
    }
}

pub fn claim_each<K>(wanted: Wanted<K>, scope: Scope, budget: Budget) -> Claim<K> {
    let allowance = if scope.limited_by_budget() {
        usize::try_from(budget.left()).unwrap_or(usize::MAX)
    } else {
        usize::MAX
    };
    let (first, retry): (Wanted<K>, Wanted<K>) =
        wanted.into_iter().partition(|(_, ask)| *ask == Ask::First);
    let retried: Vec<K> = retry
        .into_iter()
        .take(allowance)
        .map(|(key, _)| key)
        .collect();
    let retries = count(retried.len());
    let keys: Vec<K> = first
        .into_iter()
        .map(|(key, _)| key)
        .chain(retried)
        .collect();
    let requests = count(keys.len());
    Claim {
        keys,
        requests,
        retries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn healing_waits_two_five_ten_twenty_then_every_thirty_seconds() {
        let delays: Vec<u64> = (0..7)
            .map(|attempt| base_delay(attempt).as_secs())
            .collect();
        assert_eq!(delays, [2, 5, 10, 20, 30, 30, 30]);
    }

    const TOLERANCE: f64 = 1e-6;

    fn close_to(actual: Duration, expected_seconds: f64) -> bool {
        (actual.as_secs_f64() - expected_seconds).abs() < TOLERANCE
    }

    #[test]
    fn every_healing_delay_stays_within_twenty_percent_of_the_schedule() {
        for seed in [0, 1, 42, u64::MAX, 0xDEAD_BEEF] {
            for attempt in 0..12 {
                let base = base_delay(attempt).as_secs_f64();
                let delay = healing_delay(attempt, seed).as_secs_f64();
                assert!(
                    delay >= base * 0.8 - TOLERANCE && delay <= base * 1.2 + TOLERANCE,
                    "seed {seed}, attempt {attempt}: {delay} s against {base} s"
                );
            }
        }
    }

    #[test]
    fn battles_with_different_seeds_retry_at_different_moments() {
        let first: Vec<Duration> = (0..5).map(|attempt| healing_delay(attempt, 7)).collect();
        let second: Vec<Duration> = (0..5).map(|attempt| healing_delay(attempt, 8)).collect();
        assert_ne!(first, second);
        assert_eq!(
            first,
            (0..5)
                .map(|attempt| healing_delay(attempt, 7))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn the_jitter_reaches_both_ends_of_its_range() {
        let ten = Duration::from_secs(10);
        assert!(close_to(jittered(ten, 0.0), 8.0));
        assert!(close_to(jittered(ten, 1.0), 12.0));
        assert!(close_to(jittered(ten, 0.5), 10.0));
    }

    #[test]
    fn a_random_battle_may_send_twenty_seven_more_requests() {
        assert_eq!(Budget::for_players(24).left(), 27);
        assert_eq!(Budget::for_players(14).left(), 17);
        assert_eq!(Budget::for_players(0).left(), 0);
    }

    #[test]
    fn the_budget_never_goes_below_zero() {
        let budget = Budget::for_players(1).spending(3).spending(9);
        assert_eq!(budget.left(), 0);
    }

    fn players(asks: &[(u64, Ask)]) -> Vec<(u64, Ask)> {
        asks.to_vec()
    }

    #[test]
    fn automatic_retries_spend_the_budget_and_first_asks_are_free() {
        let wanted = players(&[(1, Ask::First), (2, Ask::Retry), (3, Ask::Retry)]);
        let claim = claim_each(wanted, Scope::Automatic, Budget::for_players(24));
        assert_eq!(claim.keys, [1, 2, 3]);
        assert_eq!((claim.requests, claim.retries), (3, 2));
    }

    #[test]
    fn retries_stop_where_the_budget_runs_out_but_first_asks_still_go() {
        let budget = Budget::for_players(1).spending(3);
        assert_eq!(budget.left(), 1);
        let wanted = players(&[(1, Ask::Retry), (2, Ask::First), (3, Ask::Retry)]);
        let claim = claim_each(wanted, Scope::Automatic, budget);
        assert_eq!(claim.keys, [2, 1]);
        assert_eq!(claim.retries, 1);

        let spent = budget.spending(1);
        let claim = claim_each(
            players(&[(1, Ask::Retry), (2, Ask::Retry)]),
            Scope::Automatic,
            spent,
        );
        assert!(claim.keys.is_empty());
    }

    #[test]
    fn a_refresh_asks_for_everything_even_once_the_budget_is_spent() {
        let spent = Budget::for_players(1).spending(4);
        let claim = claim_each(
            players(&[(1, Ask::Retry), (2, Ask::Retry)]),
            Scope::Refresh,
            spent,
        );
        assert_eq!(claim.keys, [1, 2]);
        assert_eq!(claim.retries, 2);

        let batched = claim_batched(players(&[(1, Ask::Retry)]), Scope::Refresh, spent);
        assert_eq!(batched.keys, [1]);
        assert_eq!((batched.requests, batched.retries), (1, 1));
    }

    #[test]
    fn the_grant_follows_the_ship_requests_the_first_pass_sends() {
        assert_eq!(first_pass_requests(24, 20), 23);
        assert_eq!(first_pass_requests(150, 0), 6);
    }

    #[test]
    fn a_lower_grant_never_raises_the_budget() {
        assert_eq!(Budget::for_players(24).within(23).left(), 23);
        assert_eq!(Budget::for_players(1).within(23).left(), 4);
        assert_eq!(Budget::for_players(24).spending(5).within(23).left(), 18);
    }

    #[test]
    fn a_batched_lookup_costs_one_unit_per_hundred_players() {
        let wanted: Vec<(u64, Ask)> = (0..150)
            .map(|id| (id, if id == 0 { Ask::Retry } else { Ask::First }))
            .collect();
        let claim = claim_batched(wanted, Scope::Automatic, Budget::for_players(24));
        assert_eq!(claim.keys.len(), 150);
        assert_eq!((claim.requests, claim.retries), (2, 2));
    }

    #[test]
    fn a_batched_retry_the_budget_cannot_cover_keeps_only_first_asks() {
        let spent = Budget::for_players(0);
        let claim = claim_batched(
            players(&[(1, Ask::Retry), (2, Ask::First)]),
            Scope::Automatic,
            spent,
        );
        assert_eq!(claim.keys, [2]);
        assert_eq!((claim.requests, claim.retries), (1, 0));

        let nothing = claim_batched(players(&[(1, Ask::Retry)]), Scope::Automatic, spent);
        assert!(nothing.keys.is_empty());
        assert_eq!(nothing.requests, 0);
    }

    #[test]
    fn only_temporary_failures_are_retried_on_their_own() {
        let temporary = [
            WgError::TimedOut,
            WgError::RateLimited,
            WgError::Incomplete("no ship statistics".into()),
            WgError::Api {
                code: 504,
                message: "SOURCE_NOT_AVAILABLE".into(),
            },
        ];
        for error in &temporary {
            assert!(Scope::Automatic.retries(error), "{error}");
        }
        let lasting = WgError::InvalidApplicationId;
        assert!(!Scope::Automatic.retries(&lasting));
        assert!(Scope::Refresh.retries(&lasting));
    }

    #[test]
    fn a_missing_answer_is_asked_for_twice_more_then_settles() {
        assert!(Scope::Automatic.asks_again(1));
        assert!(Scope::Automatic.asks_again(2));
        assert!(!Scope::Automatic.asks_again(3));
        assert!(Scope::Refresh.asks_again(3));
    }
}
