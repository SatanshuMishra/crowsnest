use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use crate::model::{ArenaVehicle, PlayerStats, StatMode, StatSource};
use crate::modes;
use crate::rating::expected::ExpectedValues;
use crate::wg::catalog::ShipCatalog;
use crate::wg::client::{AccountRecord, ClanBadge, ShipRecord, WgError, is_transient};

use super::heal::{
    ANSWER_RETRIES, Ask, Budget, Scope, Wanted, claim_batched, claim_each, first_pass_requests,
};
use super::{Roster, ShipResults};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Waiting,
    Filled,
    Absent,
    Retrying,
    Stuck,
}

impl Standing {
    pub fn lacks_statistics(self) -> bool {
        matches!(
            self,
            Standing::Absent | Standing::Retrying | Standing::Stuck
        )
    }

    pub fn of_failure(error: Option<&WgError>) -> Standing {
        match error {
            None => Standing::Waiting,
            Some(error) if is_transient(error) => Standing::Retrying,
            Some(_) => Standing::Stuck,
        }
    }
}

#[derive(Debug, Clone)]
struct Ledger<K> {
    answered: HashSet<K>,
    failed: HashMap<K, WgError>,
    misses: HashMap<K, u8>,
}

impl<K> Default for Ledger<K> {
    fn default() -> Ledger<K> {
        Ledger {
            answered: HashSet::new(),
            failed: HashMap::new(),
            misses: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash + Clone> Ledger<K> {
    fn ask(&self, key: &K, scope: Scope) -> Option<Ask> {
        if self.answered.contains(key) {
            return None;
        }
        if let Some(error) = self.failed.get(key) {
            return scope.retries(error).then_some(Ask::Retry);
        }
        match self.misses.get(key) {
            Some(misses) => scope.asks_again(*misses).then_some(Ask::Retry),
            None => Some(Ask::First),
        }
    }

    fn standing(&self, key: &K) -> Standing {
        if self.answered.contains(key) {
            return Standing::Filled;
        }
        match (self.failed.get(key), self.misses.get(key)) {
            (Some(error), _) => Standing::of_failure(Some(error)),
            (None, Some(misses)) if *misses > ANSWER_RETRIES => Standing::Absent,
            (None, Some(_)) => Standing::Retrying,
            (None, None) => Standing::Waiting,
        }
    }

    fn unanswered(&self, key: &K) -> PlayerStats {
        match (self.failed.get(key), self.misses.contains_key(key)) {
            (Some(error), _) => PlayerStats::Failed {
                reason: error.to_string(),
            },
            (None, true) => PlayerStats::NotFound,
            (None, false) => PlayerStats::Pending,
        }
    }

    fn answering(self, asked: &[K], found: impl Fn(&K) -> bool) -> Ledger<K> {
        let (hits, misses): (Vec<&K>, Vec<&K>) = asked.iter().partition(|key| found(key));
        Ledger {
            answered: self
                .answered
                .into_iter()
                .chain(hits.into_iter().cloned())
                .collect(),
            failed: self
                .failed
                .into_iter()
                .filter(|(key, _)| !asked.contains(key))
                .collect(),
            misses: bumped(self.misses, misses.into_iter().cloned()),
        }
    }

    fn failing(self, asked: &[K], error: &WgError) -> Ledger<K> {
        Ledger {
            failed: self
                .failed
                .into_iter()
                .chain(asked.iter().map(|key| (key.clone(), error.clone())))
                .collect(),
            ..self
        }
    }
}

fn bumped<K: Eq + Hash + Clone>(
    counts: HashMap<K, u8>,
    keys: impl IntoIterator<Item = K>,
) -> HashMap<K, u8> {
    let bumps: Vec<(K, u8)> = keys
        .into_iter()
        .map(|key| {
            let count = counts.get(&key).copied().unwrap_or(0).saturating_add(1);
            (key, count)
        })
        .collect();
    counts.into_iter().chain(bumps).collect()
}

#[derive(Default)]
pub struct Answers {
    pub roster: Roster,
    pub ships: ShipResults,
    names: Ledger<String>,
    accounts: Ledger<u64>,
    clans: Ledger<u64>,
}

impl Answers {
    pub fn with_names(
        self,
        asked: &[String],
        outcome: Result<HashMap<String, u64>, WgError>,
    ) -> Answers {
        let keys: Vec<String> = asked.iter().map(|name| name.to_lowercase()).collect();
        match outcome {
            Ok(found) => {
                let found: HashMap<String, u64> = found
                    .into_iter()
                    .map(|(name, id)| (name.to_lowercase(), id))
                    .collect();
                let names = self.names.answering(&keys, |key| found.contains_key(key));
                Answers {
                    names,
                    roster: Roster {
                        ids_by_name: self.roster.ids_by_name.into_iter().chain(found).collect(),
                        ..self.roster
                    },
                    ..self
                }
            }
            Err(error) => Answers {
                names: self.names.failing(&keys, &error),
                ..self
            },
        }
    }

    pub fn with_accounts(
        self,
        asked: &[u64],
        outcome: Result<HashMap<u64, AccountRecord>, WgError>,
    ) -> Answers {
        match outcome {
            Ok(found) => {
                let accounts = self.accounts.answering(asked, |id| found.contains_key(id));
                Answers {
                    accounts,
                    roster: Roster {
                        accounts: self.roster.accounts.into_iter().chain(found).collect(),
                        ..self.roster
                    },
                    ..self
                }
            }
            Err(error) => Answers {
                accounts: self.accounts.failing(asked, &error),
                ..self
            },
        }
    }

    pub fn with_clans(
        self,
        asked: &[u64],
        outcome: Result<HashMap<u64, ClanBadge>, WgError>,
    ) -> Answers {
        match outcome {
            Ok(badges) => Answers {
                clans: self.clans.answering(asked, |_| true),
                roster: Roster {
                    clans: self.roster.clans.into_iter().chain(badges).collect(),
                    ..self.roster
                },
                ..self
            },
            Err(error) => Answers {
                clans: self.clans.failing(asked, &error),
                ..self
            },
        }
    }

    pub fn with_ship_stats(
        self,
        account_id: u64,
        outcome: Result<Vec<ShipRecord>, WgError>,
    ) -> Answers {
        Answers {
            ships: self.ships.with(account_id, outcome),
            ..self
        }
    }

    pub fn known_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.roster.ids_by_name.values().copied()
    }

    pub fn names_wanted(&self, humans: &[String], scope: Scope) -> Wanted<String> {
        humans
            .iter()
            .filter_map(|name| {
                self.names
                    .ask(&name.to_lowercase(), scope)
                    .map(|ask| (name.clone(), ask))
            })
            .collect()
    }

    pub fn accounts_wanted(&self, scope: Scope) -> Wanted<u64> {
        self.known_ids()
            .filter_map(|id| self.accounts.ask(&id, scope).map(|ask| (id, ask)))
            .collect()
    }

    pub fn clans_wanted(&self, scope: Scope) -> Wanted<u64> {
        self.known_ids()
            .filter_map(|id| self.clans.ask(&id, scope).map(|ask| (id, ask)))
            .collect()
    }

    pub fn ships_wanted(&self, scope: Scope) -> Wanted<u64> {
        self.roster
            .accounts
            .values()
            .filter(|account| account.shares_statistics())
            .filter_map(|account| {
                self.ships
                    .ask(account.account_id, scope)
                    .map(|ask| (account.account_id, ask))
            })
            .collect()
    }

    pub fn first_pass_requests(&self, humans: &[String]) -> u32 {
        let ship_requests = humans
            .iter()
            .filter(|name| {
                self.account_named(name)
                    .is_none_or(AccountRecord::shares_statistics)
            })
            .count();
        first_pass_requests(humans.len(), ship_requests)
    }

    fn account_named(&self, name: &str) -> Option<&AccountRecord> {
        self.roster
            .ids_by_name
            .get(&name.to_lowercase())
            .and_then(|id| self.roster.accounts.get(id))
    }

    pub fn has_automatic_work(&self, humans: &[String], budget: Budget) -> bool {
        let scope = Scope::Automatic;
        !claim_batched(self.names_wanted(humans, scope), scope, budget)
            .keys
            .is_empty()
            || !claim_batched(self.accounts_wanted(scope), scope, budget)
                .keys
                .is_empty()
            || !claim_batched(self.clans_wanted(scope), scope, budget)
                .keys
                .is_empty()
            || !claim_each(self.ships_wanted(scope), scope, budget)
                .keys
                .is_empty()
    }

    pub fn standing(&self, vehicle: &ArenaVehicle) -> Standing {
        if vehicle.is_bot() {
            return Standing::Filled;
        }
        let name = vehicle.name.to_lowercase();
        let Some(id) = self.roster.ids_by_name.get(&name) else {
            return self.names.standing(&name);
        };
        match self.roster.accounts.get(id) {
            None => self.accounts.standing(id),
            Some(account) if !account.shares_statistics() => Standing::Filled,
            Some(_) => self.ships.standing(*id),
        }
    }

    pub fn row(
        &self,
        vehicle: &ArenaVehicle,
        expected: Option<&ExpectedValues>,
        mode: StatMode,
        catalog: &ShipCatalog,
    ) -> PlayerStats {
        match self
            .roster
            .stats_for(vehicle, &self.ships, expected, mode, catalog)
        {
            PlayerStats::NotFound => {
                let name = vehicle.name.to_lowercase();
                match self.roster.ids_by_name.get(&name) {
                    None => self.names.unanswered(&name),
                    Some(id) => self.accounts.unanswered(id),
                }
            }
            stats => stats,
        }
    }

    pub fn source(&self, planned: Option<StatMode>) -> StatSource {
        if self.roster.accounts.is_empty() {
            modes::tentative_source(planned)
        } else {
            self.roster.source(planned)
        }
    }

    pub fn roster_failure(&self) -> Option<&WgError> {
        self.names
            .failed
            .values()
            .chain(self.accounts.failed.values())
            .find(|error| !is_transient(error))
    }

    pub fn roster_loaded(&self) -> bool {
        !self.roster.accounts.is_empty()
            || (self.names.failed.is_empty() && self.accounts.failed.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Relation, ShipStatsState, Totals};
    use crate::wg::client::StatBlocks;

    fn vehicle(name: &str) -> ArenaVehicle {
        ArenaVehicle {
            player_id: 1,
            name: name.into(),
            relation: Relation::Ally,
            ship_id: 1,
        }
    }

    fn account(account_id: u64, hidden: bool) -> AccountRecord {
        AccountRecord {
            account_id,
            hidden,
            created_at: None,
            karma: None,
            blocks: StatBlocks::from_iter([(
                "pvp".to_owned(),
                Totals {
                    battles: 10,
                    wins: 5,
                    ..Totals::default()
                },
            )]),
        }
    }

    fn names(pairs: &[(&str, u64)]) -> HashMap<String, u64> {
        pairs
            .iter()
            .map(|(name, id)| ((*name).to_owned(), *id))
            .collect()
    }

    fn humans(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| (*name).to_owned()).collect()
    }

    fn timed_out() -> WgError {
        WgError::TimedOut
    }

    fn incomplete() -> WgError {
        WgError::Incomplete("no ship statistics for account 5".into())
    }

    fn keys<K: Ord + Clone>(wanted: &[(K, Ask)]) -> Vec<K> {
        let mut sorted: Vec<K> = wanted.iter().map(|(key, _)| key.clone()).collect();
        sorted.sort();
        sorted
    }

    fn loaded_roster() -> Answers {
        let asked = humans(&["Seen", "Shy"]);
        Answers::default()
            .with_names(&asked, Ok(names(&[("seen", 5), ("Shy", 6)])))
            .with_accounts(
                &[5, 6],
                Ok(HashMap::from([
                    (5, account(5, false)),
                    (6, account(6, true)),
                ])),
            )
    }

    #[test]
    fn every_player_is_asked_for_once_at_first() {
        let players = humans(&["Seen", "Shy"]);
        let fresh = Answers::default();
        let wanted = fresh.names_wanted(&players, Scope::Automatic);
        assert_eq!(keys(&wanted), ["Seen", "Shy"]);
        assert!(wanted.iter().all(|(_, ask)| *ask == Ask::First));
        assert_eq!(fresh.standing(&vehicle("Seen")), Standing::Waiting);
        assert_eq!(
            fresh.row(
                &vehicle("Seen"),
                None,
                StatMode::Random,
                &ShipCatalog::default()
            ),
            PlayerStats::Pending
        );
    }

    #[test]
    fn the_name_lookup_is_kept_while_account_statistics_are_retried() {
        let players = humans(&["Seen"]);
        let answers = Answers::default()
            .with_names(&players, Ok(names(&[("Seen", 5)])))
            .with_accounts(&[5], Err(timed_out()));
        assert!(answers.names_wanted(&players, Scope::Automatic).is_empty());
        assert_eq!(answers.accounts_wanted(Scope::Automatic), [(5, Ask::Retry)]);
        assert_eq!(answers.standing(&vehicle("Seen")), Standing::Retrying);
        assert!(matches!(
            answers.row(
                &vehicle("Seen"),
                None,
                StatMode::Random,
                &ShipCatalog::default()
            ),
            PlayerStats::Failed { .. }
        ));
        assert!(!answers.roster_loaded());
    }

    #[test]
    fn a_failed_name_lookup_is_retried_until_it_answers() {
        let players = humans(&["Seen"]);
        let failed = Answers::default().with_names(&players, Err(timed_out()));
        assert_eq!(
            failed.names_wanted(&players, Scope::Automatic),
            [("Seen".to_owned(), Ask::Retry)]
        );
        let answered = failed.with_names(&players, Ok(names(&[("Seen", 5)])));
        assert!(answered.names_wanted(&players, Scope::Automatic).is_empty());
        assert_eq!(
            answered.accounts_wanted(Scope::Automatic),
            [(5, Ask::First)]
        );
    }

    #[test]
    fn a_name_wargaming_leaves_out_is_asked_twice_more_then_settles_as_not_found() {
        let players = humans(&["Ghost"]);
        let missed_once = Answers::default().with_names(&players, Ok(HashMap::new()));
        assert_eq!(missed_once.standing(&vehicle("Ghost")), Standing::Retrying);
        assert_eq!(
            missed_once.row(
                &vehicle("Ghost"),
                None,
                StatMode::Random,
                &ShipCatalog::default()
            ),
            PlayerStats::NotFound
        );
        let missed_twice = missed_once.with_names(&players, Ok(HashMap::new()));
        assert_eq!(
            missed_twice.names_wanted(&players, Scope::Automatic).len(),
            1
        );
        let settled = missed_twice.with_names(&players, Ok(HashMap::new()));
        assert!(settled.names_wanted(&players, Scope::Automatic).is_empty());
        assert_eq!(settled.standing(&vehicle("Ghost")), Standing::Absent);
        assert_eq!(
            settled.names_wanted(&players, Scope::Refresh),
            [("Ghost".to_owned(), Ask::Retry)]
        );
    }

    #[test]
    fn a_failed_request_does_not_count_against_a_missing_name() {
        let players = humans(&["Ghost"]);
        let answers = Answers::default()
            .with_names(&players, Ok(HashMap::new()))
            .with_names(&players, Err(timed_out()))
            .with_names(&players, Ok(HashMap::new()));
        assert_eq!(answers.names_wanted(&players, Scope::Automatic).len(), 1);
    }

    #[test]
    fn an_account_returned_as_null_is_asked_twice_more_then_settles() {
        let players = humans(&["Seen"]);
        let named = Answers::default().with_names(&players, Ok(names(&[("Seen", 5)])));
        let settled = (0..3).fold(named, |answers, _| {
            answers.with_accounts(&[5], Ok(HashMap::new()))
        });
        assert!(settled.accounts_wanted(Scope::Automatic).is_empty());
        assert_eq!(settled.standing(&vehicle("Seen")), Standing::Absent);
        assert_eq!(
            settled.row(
                &vehicle("Seen"),
                None,
                StatMode::Random,
                &ShipCatalog::default()
            ),
            PlayerStats::NotFound
        );
    }

    #[test]
    fn ship_statistics_start_for_visible_players_only() {
        let answers = loaded_roster();
        assert_eq!(answers.ships_wanted(Scope::Automatic), [(5, Ask::First)]);
        assert_eq!(answers.standing(&vehicle("Shy")), Standing::Filled);
        assert_eq!(answers.standing(&vehicle("Seen")), Standing::Waiting);
    }

    #[test]
    fn only_failed_ship_statistics_are_retried() {
        let answers = loaded_roster().with_ship_stats(5, Err(timed_out()));
        assert_eq!(answers.ships_wanted(Scope::Automatic), [(5, Ask::Retry)]);
        assert_eq!(answers.standing(&vehicle("Seen")), Standing::Retrying);
        let filled = answers.with_ship_stats(5, Ok(Vec::new()));
        assert!(filled.ships_wanted(Scope::Automatic).is_empty());
        assert_eq!(filled.standing(&vehicle("Seen")), Standing::Filled);
    }

    #[test]
    fn incomplete_ship_statistics_are_retried_twice_then_settle_as_ready() {
        let twice = loaded_roster()
            .with_ship_stats(5, Err(incomplete()))
            .with_ship_stats(5, Err(incomplete()));
        assert_eq!(twice.ships_wanted(Scope::Automatic), [(5, Ask::Retry)]);
        let settled = twice.with_ship_stats(5, Err(incomplete()));
        assert!(settled.ships_wanted(Scope::Automatic).is_empty());
        assert_eq!(settled.standing(&vehicle("Seen")), Standing::Filled);
        assert!(matches!(
            settled.row(
                &vehicle("Seen"),
                None,
                StatMode::Random,
                &ShipCatalog::default()
            ),
            PlayerStats::Loaded {
                ship: None,
                ship_state: ShipStatsState::Ready,
                ..
            }
        ));
    }

    #[test]
    fn a_lasting_failure_waits_for_refresh() {
        let answers = loaded_roster().with_ship_stats(5, Err(WgError::Decode("shape".into())));
        assert!(answers.ships_wanted(Scope::Automatic).is_empty());
        assert_eq!(answers.standing(&vehicle("Seen")), Standing::Stuck);
        assert_eq!(answers.ships_wanted(Scope::Refresh), [(5, Ask::Retry)]);
    }

    #[test]
    fn a_later_failure_never_undoes_ship_statistics_already_loaded() {
        let answers = loaded_roster()
            .with_ship_stats(5, Ok(Vec::new()))
            .with_ship_stats(5, Err(timed_out()));
        assert_eq!(answers.standing(&vehicle("Seen")), Standing::Filled);
    }

    #[test]
    fn clan_tags_are_asked_alongside_accounts_and_never_hold_up_rows() {
        let players = humans(&["Seen"]);
        let named = Answers::default().with_names(&players, Ok(names(&[("Seen", 5)])));
        assert_eq!(named.clans_wanted(Scope::Automatic), [(5, Ask::First)]);
        let failed = named.with_clans(&[5], Err(timed_out()));
        assert_eq!(failed.clans_wanted(Scope::Automatic), [(5, Ask::Retry)]);
        let tagged = failed.with_clans(
            &[5],
            Ok(HashMap::from([(
                5,
                ClanBadge {
                    id: 1_000,
                    tag: "NEST".to_owned(),
                },
            )])),
        );
        assert!(tagged.clans_wanted(Scope::Automatic).is_empty());
        assert_eq!(
            tagged.roster.clans.get(&5).map(|clan| clan.tag.as_str()),
            Some("NEST")
        );
        assert_eq!(tagged.standing(&vehicle("Seen")), Standing::Waiting);
    }

    #[test]
    fn automatic_work_ends_when_only_lasting_failures_remain_or_the_budget_is_spent() {
        let players = humans(&["Seen", "Shy"]);
        let answers = loaded_roster()
            .with_clans(&[5, 6], Ok(HashMap::new()))
            .with_ship_stats(5, Err(timed_out()));
        assert!(answers.has_automatic_work(&players, Budget::for_players(2)));
        let spent = Budget::for_players(2).spending(8);
        assert!(!answers.has_automatic_work(&players, spent));
        let lasting = answers.with_ship_stats(5, Err(WgError::InvalidApplicationId));
        assert!(!lasting.has_automatic_work(&players, Budget::for_players(2)));
    }

    #[test]
    fn the_first_pass_asks_for_ships_of_players_who_share_or_are_not_known_yet() {
        let players = humans(&["Seen", "Shy", "Ghost"]);
        assert_eq!(Answers::default().first_pass_requests(&players), 6);
        assert_eq!(loaded_roster().first_pass_requests(&players), 5);
    }

    #[test]
    fn a_lasting_roster_failure_is_reported() {
        let players = humans(&["Seen"]);
        let blocked = Answers::default().with_names(&players, Err(WgError::ApplicationBlocked));
        assert_eq!(blocked.roster_failure(), Some(&WgError::ApplicationBlocked));
        assert_eq!(blocked.standing(&vehicle("Seen")), Standing::Stuck);
        let temporary = Answers::default().with_names(&players, Err(timed_out()));
        assert_eq!(temporary.roster_failure(), None);
    }

    #[test]
    fn the_roster_counts_as_loaded_once_accounts_answer() {
        let players = humans(&["Ghost"]);
        assert!(loaded_roster().roster_loaded());
        let nobody = Answers::default().with_names(&players, Ok(HashMap::new()));
        assert!(nobody.roster_loaded());
        let unreachable = Answers::default().with_names(&players, Err(timed_out()));
        assert!(!unreachable.roster_loaded());
    }
}
