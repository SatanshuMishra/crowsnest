mod memory;
mod report;

use std::collections::{BTreeMap, HashMap};
use std::iter;
use std::pin::pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use futures::future::try_join;
use futures::stream::{self, Stream, StreamExt};
use tauri::async_runtime::JoinHandle;
use tokio::time::sleep;

use crate::model::{Region, Totals};
use crate::rating::expected::ExpectedValues;
use crate::rating::pr;
use crate::wg::client::{
    BlockRequest, Depth, ShipRecord, WgClient, WgError, is_transient, retry_while,
};

use self::memory::Memory;
use self::report::RANDOM_BLOCK;
pub use self::report::{ClanRatings, ClanReport};

pub const CLAN_RATINGS_EVENT: &str = "clan-ratings";

const CLAN_GONE: &str = "This clan no longer exists.";
const CLAN_LEFT: &str = "This clan is no longer open.";
const RATINGS_AT_ONCE: usize = 2;
const RATING_RETRY_DELAYS: [Duration; 1] = [Duration::from_secs(3)];
const GROUPING_WINDOW: Duration = Duration::from_millis(250);
const BATTLE_CHECK_INTERVAL: Duration = Duration::from_millis(500);
const RATING_BLOCKS: [BlockRequest; 1] = [BlockRequest {
    name: RANDOM_BLOCK,
    depth: Depth::Rating,
}];

type RegionalId = (Region, u64);
type RatingMemory = Memory<RegionalId, Option<f64>, 30, 2_000>;
type ReportMemory = Memory<RegionalId, ClanReport, 5, 50>;

pub struct ClanSources {
    pub client: WgClient,
    pub expected: Option<ExpectedValues>,
    pub battle_loading: Arc<dyn Fn() -> bool + Send + Sync>,
}

struct RatingWork {
    clan_id: u64,
    account_ids: Vec<u64>,
    client: WgClient,
    expected: ExpectedValues,
    battle_loading: Arc<dyn Fn() -> bool + Send + Sync>,
}

struct Visit {
    number: u64,
    rating_task: Option<JoinHandle<()>>,
}

impl Visit {
    fn end(self) {
        if let Some(task) = self.rating_task {
            task.abort();
        }
    }
}

#[derive(Default)]
struct Door {
    last_left: u64,
    open: Option<Visit>,
}

impl Door {
    fn admits(&self, number: u64) -> bool {
        number > self.last_left && self.open.as_ref().is_none_or(|open| number > open.number)
    }
}

struct Shared {
    publish: Box<dyn Fn(&ClanRatings) + Send + Sync>,
    unrated_reports: Mutex<ReportMemory>,
    ratings: Mutex<RatingMemory>,
    door: Mutex<Door>,
}

#[derive(Clone)]
pub struct ClanDesk(Arc<Shared>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ClanDesk {
    pub fn new(publish: impl Fn(&ClanRatings) + Send + Sync + 'static) -> ClanDesk {
        ClanDesk(Arc::new(Shared {
            publish: Box::new(publish),
            unrated_reports: Mutex::new(ReportMemory::default()),
            ratings: Mutex::new(RatingMemory::default()),
            door: Mutex::new(Door::default()),
        }))
    }

    pub async fn report(
        &self,
        clan_id: u64,
        visit: u64,
        sources: ClanSources,
    ) -> Result<ClanReport, String> {
        if !self.enter(visit) {
            return Err(CLAN_LEFT.to_owned());
        }
        let unrated = self.unrated_report(clan_id, &sources.client).await?;
        let Some(expected) = sources.expected else {
            return Ok(unrated.without_ratings());
        };
        let report = self.with_remembered_ratings(unrated);
        self.start_rating(
            visit,
            RatingWork {
                clan_id,
                account_ids: report.awaiting_ratings(),
                client: sources.client,
                expected,
                battle_loading: sources.battle_loading,
            },
        );
        Ok(report)
    }

    pub fn leave(&self, visit: u64) {
        let mut door = lock(&self.0.door);
        door.last_left = door.last_left.max(visit);
        if let Some(open) = door.open.take_if(|open| open.number <= visit) {
            open.end();
        }
    }

    fn enter(&self, visit: u64) -> bool {
        let mut door = lock(&self.0.door);
        let admitted = door.admits(visit);
        if admitted {
            let previous = door.open.replace(Visit {
                number: visit,
                rating_task: None,
            });
            if let Some(previous) = previous {
                previous.end();
            }
        }
        admitted
    }

    fn start_rating(&self, visit: u64, work: RatingWork) {
        if work.account_ids.is_empty() {
            return;
        }
        let mut door = lock(&self.0.door);
        if let Some(open) = door.open.as_mut().filter(|open| open.number == visit) {
            let desk = self.clone();
            open.rating_task = Some(tauri::async_runtime::spawn(async move {
                desk.rate(&work).await;
            }));
        }
    }

    async fn unrated_report(&self, clan_id: u64, client: &WgClient) -> Result<ClanReport, String> {
        let key = (client.region(), clan_id);
        let remembered = lock(&self.0.unrated_reports)
            .get(&key, Instant::now())
            .cloned();
        if let Some(report) = remembered {
            return Ok(report);
        }
        let report = fetch_report(clan_id, client)
            .await
            .map_err(|error| error.to_string())?
            .ok_or(CLAN_GONE)?;
        remember(&self.0.unrated_reports, key, report.clone());
        Ok(report)
    }

    fn with_remembered_ratings(&self, unrated: ClanReport) -> ClanReport {
        let ratings = lock(&self.0.ratings);
        let now = Instant::now();
        let region = unrated.region;
        unrated.with_known_ratings(|account_id| ratings.get(&(region, account_id), now).copied())
    }

    async fn rate(&self, work: &RatingWork) {
        let mut finished = pin!(
            stream::iter(work.account_ids.iter().copied())
                .map(|account_id| async move { (account_id, self.rating(account_id, work).await) })
                .buffer_unordered(RATINGS_AT_ONCE)
        );
        while let Some(ratings) = next_group(&mut finished).await {
            (self.0.publish)(&ClanRatings {
                clan_id: work.clan_id,
                ratings,
            });
        }
    }

    async fn rating(&self, account_id: u64, work: &RatingWork) -> Option<f64> {
        let outcome = retry_while(
            &RATING_RETRY_DELAYS,
            is_transient,
            |error, delay| {
                log::info!(
                    "ship statistics for one clan member failed ({error}); trying again in {} ms",
                    delay.as_millis()
                )
            },
            || async {
                battle_table_loaded(&*work.battle_loading).await;
                work.client.ship_stats(account_id, &RATING_BLOCKS).await
            },
        )
        .await;
        match outcome {
            Ok(ships) => {
                let rating = pr::personal_rating(&random_totals(&ships), &work.expected);
                let key = (work.client.region(), account_id);
                remember(&self.0.ratings, key, rating);
                rating
            }
            Err(error) => {
                log::warn!("could not rate one clan member: {error}");
                None
            }
        }
    }
}

fn remember<V, const MINUTES: u64, const CAPACITY: usize>(
    memory: &Mutex<Memory<RegionalId, V, MINUTES, CAPACITY>>,
    key: RegionalId,
    value: V,
) {
    let mut slot = lock(memory);
    *slot = std::mem::take(&mut *slot).storing(key, value, Instant::now());
}

async fn fetch_report(clan_id: u64, client: &WgClient) -> Result<Option<ClanReport>, WgError> {
    let Some(clan) = client.clan(clan_id).await? else {
        return Ok(None);
    };
    let ids: Vec<u64> = clan
        .members
        .iter()
        .map(|member| member.account_id)
        .collect();
    let (accounts, last_battles) = try_join(client.accounts(&ids, &[RANDOM_BLOCK]), async {
        Ok(client.last_battles(&ids).await.unwrap_or_else(|error| {
            log::warn!("could not fetch when clan members last played: {error}");
            HashMap::new()
        }))
    })
    .await?;
    Ok(Some(ClanReport::unrated(
        client.region(),
        clan,
        &accounts,
        &last_battles,
    )))
}

async fn battle_table_loaded(battle_loading: &(dyn Fn() -> bool + Send + Sync)) {
    while battle_loading() {
        sleep(BATTLE_CHECK_INTERVAL).await;
    }
}

async fn next_group(
    finished: &mut (impl Stream<Item = (u64, Option<f64>)> + Unpin),
) -> Option<BTreeMap<u64, Option<f64>>> {
    let first = finished.next().await?;
    let rest: Vec<(u64, Option<f64>)> = finished.take_until(sleep(GROUPING_WINDOW)).collect().await;
    Some(iter::once(first).chain(rest).collect())
}

fn random_totals(ships: &[ShipRecord]) -> Vec<(u64, Totals)> {
    ships
        .iter()
        .filter_map(|ship| {
            ship.blocks
                .get(RANDOM_BLOCK)
                .map(|totals| (ship.ship_id, totals))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;
    use tokio::time::timeout;

    use super::report::{ClanMember, RatingState};
    use super::*;
    use crate::model::StatLine;
    use crate::wg::clans::ClanRole;

    const REJECTED: &str = "the Wargaming application ID was rejected";

    fn sources_without_application_id() -> ClanSources {
        ClanSources {
            client: WgClient::new(reqwest::Client::new(), Region::Eu, String::new()),
            expected: Some(ExpectedValues::default()),
            battle_loading: Arc::new(|| false),
        }
    }

    fn unrated_member(account_id: u64) -> ClanMember {
        ClanMember {
            account_id,
            name: format!("deckhand_{account_id}"),
            role: ClanRole::Private,
            joined_at: 1_546_300_800,
            last_battle_at: None,
            overall: Some(StatLine {
                battles: 10,
                ..StatLine::default()
            }),
            hidden: false,
            rating_state: RatingState::Pending,
        }
    }

    fn unrated_clan(id: u64) -> ClanReport {
        ClanReport {
            id,
            region: Region::Eu,
            tag: "GULL".to_owned(),
            name: "Gull Squadron".to_owned(),
            description: String::new(),
            leader_name: "Harbor_Pilot".to_owned(),
            created_at: 1_514_764_800,
            members: vec![unrated_member(1), unrated_member(2)],
        }
    }

    #[tokio::test]
    async fn a_clan_that_cannot_be_asked_for_says_why() {
        let desk = ClanDesk::new(|_| {});
        let outcome = desk.report(7, 1, sources_without_application_id()).await;
        assert_eq!(outcome, Err(REJECTED.to_owned()));
    }

    #[tokio::test]
    async fn ratings_that_fail_are_published_as_unknown_and_wanted_again_next_time() {
        let (sender, mut published) = mpsc::unbounded_channel();
        let desk = ClanDesk::new(move |ratings| {
            let _ = sender.send(ratings.clone());
        });
        remember(&desk.0.unrated_reports, (Region::Eu, 7), unrated_clan(7));
        let opened = desk.report(7, 1, sources_without_application_id()).await;
        assert_eq!(opened, Ok(unrated_clan(7)));
        let update = timeout(Duration::from_secs(10), published.recv())
            .await
            .expect("ratings are published");
        assert_eq!(
            update,
            Some(ClanRatings {
                clan_id: 7,
                ratings: BTreeMap::from([(1, None), (2, None)]),
            })
        );
        let reopened = desk.report(7, 2, sources_without_application_id()).await;
        assert_eq!(reopened, Ok(unrated_clan(7)));
    }

    #[tokio::test]
    async fn a_report_asked_for_after_its_sheet_closed_starts_nothing() {
        let (sender, mut published) = mpsc::unbounded_channel();
        let desk = ClanDesk::new(move |ratings| {
            let _ = sender.send(ratings.clone());
        });
        remember(&desk.0.unrated_reports, (Region::Eu, 7), unrated_clan(7));
        desk.leave(1);
        let outcome = desk.report(7, 1, sources_without_application_id()).await;
        assert_eq!(outcome, Err(CLAN_LEFT.to_owned()));
        assert!(published.try_recv().is_err());
        let reopened = desk.report(7, 2, sources_without_application_id()).await;
        assert_eq!(reopened, Ok(unrated_clan(7)));
    }
}
