use std::collections::{BTreeSet, HashMap};
use std::hash::{BuildHasher, RandomState};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use futures::stream::{self, StreamExt};
use reqwest::Url;
use reqwest::redirect::Policy;
use serde::Serialize;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::sync::Notify;

use crate::arena::division::{self, Divisions, SpecCache};
use crate::arena::watch::{ArenaEvent, ArenaWatcher};
use crate::captain::catalog::SkillCatalogs;
use crate::captain::impact::SkillImpacts;
use crate::captain::loadout::{self, CaptainReader};
use crate::clan::{CLAN_RATINGS_EVENT, ClanDesk, ClanReport, ClanSources};
use crate::game::{config, install};
use crate::karma::{self, COMMUNITY_KARMA_COLUMN};
use crate::model::{
    ArenaInfo, ArenaVehicle, Battle, CaptainImpacts, CaptainReport, Details, GameInstall,
    InstallSource, KarmaState, Notice, NoticeLevel, Phase, Player, PlayerStats, Region, Relation,
    ShipClass, ShipStatsState, SkillCatalog, Snapshot, StatLine, StatMode, StatSource, Team,
    Totals,
};
use crate::modes;
use crate::rating::expected::ExpectedValues;
use crate::rating::pr;
use crate::settings::Settings;
use crate::ship_log::{References, SHIP_LOG_EVENT, ShipLog, ShipLogger, Sortie, Sources};
use crate::wg::catalog::ShipCatalog;
use crate::wg::client::{AccountRecord, ClanBadge, ShipRecord, WgClient, WgError};
use crate::wg::profile::{self, KARMA_COLUMN};

mod answers;
mod cache;
mod heal;
mod report;

use answers::{Answers, Standing};
use cache::{CacheKey, SessionCache};
use heal::{ANSWER_RETRIES, Ask, Budget, Claim, Scope};
use report::{Gaps, Tally};

pub const SNAPSHOT_EVENT: &str = "snapshot";
const SHIP_STATS_CONCURRENCY: usize = 4;
const KARMA_CONCURRENCY: usize = 6;
const EXPECTED_VALUES_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const REFERENCE_RETRY_AFTER: Duration = Duration::from_secs(10 * 60);
const SUPERVISE_INTERVAL: Duration = Duration::from_secs(5);
const INSTALL_CHECK_EVERY: u64 = 12;
const DIVISION_RETRY: Duration = Duration::from_secs(3);
const DIVISION_ATTEMPTS: u32 = 30;

pub fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(concat!("Crowsnest/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(15))
        .connect_timeout(Duration::from_secs(5))
        .https_only(true)
        .referer(false)
        .redirect(redirects_within_one_site())
        .build()
        .unwrap_or_default()
}

fn redirects_within_one_site() -> Policy {
    Policy::custom(|attempt| {
        let previous = attempt.previous();
        let same_site = previous.last().and_then(Url::host_str) == attempt.url().host_str();
        if same_site && previous.len() <= MAX_REDIRECTS {
            attempt.follow()
        } else {
            attempt.stop()
        }
    })
}

#[derive(Default)]
struct CatalogCache {
    game_version: Option<String>,
    ships: ShipCatalog,
    fell_short_at: Option<Instant>,
}

impl CatalogCache {
    fn after_load(catalog: ShipCatalog, game_version: &str, now: Instant) -> CatalogCache {
        CatalogCache {
            game_version: (!catalog.is_stale()).then(|| game_version.to_owned()),
            fell_short_at: catalog.is_stale().then_some(now),
            ships: catalog,
        }
    }

    fn after_failure(self, now: Instant) -> CatalogCache {
        CatalogCache {
            fell_short_at: Some(now),
            ..self
        }
    }

    fn fell_short_lately(&self, now: Instant) -> bool {
        self.fell_short_at
            .is_some_and(|at| now.duration_since(at) < REFERENCE_RETRY_AFTER)
    }
}

#[derive(Clone)]
enum ExpectedCache {
    Empty,
    Loaded { values: ExpectedValues, at: Instant },
    Failed { at: Instant },
}

#[derive(Debug, PartialEq, Eq)]
enum ExpectedPlan {
    Reuse,
    Download,
    SkipAfterFailure,
}

fn expected_plan(cache: &ExpectedCache, now: Instant) -> ExpectedPlan {
    match cache {
        ExpectedCache::Loaded { at, .. } if now.duration_since(*at) < EXPECTED_VALUES_MAX_AGE => {
            ExpectedPlan::Reuse
        }
        ExpectedCache::Failed { at } if now.duration_since(*at) < REFERENCE_RETRY_AFTER => {
            ExpectedPlan::SkipAfterFailure
        }
        _ => ExpectedPlan::Download,
    }
}

struct SharedClient {
    region: Region,
    application_id: String,
    client: WgClient,
}

struct Shared {
    app: AppHandle,
    http: reqwest::Client,
    cache_dir: PathBuf,
    snapshot: Mutex<Snapshot>,
    settings: Mutex<Settings>,
    watcher: Mutex<Option<ArenaWatcher>>,
    attachment: AtomicU64,
    generation: AtomicU64,
    battle_live: AtomicBool,
    load_task: Mutex<Option<JoinHandle<()>>>,
    division_task: Mutex<Option<JoinHandle<()>>>,
    heal_task: Mutex<Option<JoinHandle<()>>>,
    refresh_task: Mutex<Option<JoinHandle<()>>>,
    battle_load: Mutex<Option<Arc<BattleLoad>>>,
    summarised_battle: Mutex<Option<String>>,
    session_cache: Mutex<SessionCache>,
    specs: Arc<SpecCache>,
    skills: SkillCatalogs,
    captains: CaptainReader,
    impacts: SkillImpacts,
    client: Mutex<Option<SharedClient>>,
    catalog: tokio::sync::Mutex<CatalogCache>,
    expected: tokio::sync::Mutex<ExpectedCache>,
    ship_log: ShipLogger,
    clans: ClanDesk,
}

struct BattleLoad {
    generation: u64,
    battle_id: String,
    humans: Vec<String>,
    planned: Option<StatMode>,
    client: WgClient,
    application_id: String,
    region_notice: Option<Notice>,
    own_application_id: bool,
    after_reload: bool,
    seed: u64,
    started: Instant,
    wake: Notify,
    passes: tokio::sync::Mutex<()>,
    progress: Mutex<Progress>,
    arena: ArenaInfo,
}

#[derive(Default)]
struct Progress {
    first_pass_done: bool,
    healing: bool,
    refreshing: bool,
    logged: bool,
    answers: Answers,
    catalog: ShipCatalog,
    expected: Option<ExpectedValues>,
    expected_notice: Option<Notice>,
    budget: Budget,
    tally: Tally,
    gaps: Gaps,
    karmas: Karmas,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum KarmaKind {
    Game,
    Community,
}

impl KarmaKind {
    const ALL: [KarmaKind; 2] = [KarmaKind::Game, KarmaKind::Community];

    fn column(self) -> &'static str {
        match self {
            KarmaKind::Game => KARMA_COLUMN,
            KarmaKind::Community => COMMUNITY_KARMA_COLUMN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Score {
    Asked,
    Answered(Option<i64>),
    Failed,
}

#[derive(Default)]
struct Scores(HashMap<u64, Score>);

impl Scores {
    fn due(&self, ids: &BTreeSet<u64>, scope: Scope) -> Vec<u64> {
        ids.iter()
            .copied()
            .filter(|id| match self.0.get(id) {
                None => true,
                Some(Score::Failed) => scope == Scope::Refresh,
                Some(Score::Asked | Score::Answered(_)) => false,
            })
            .collect()
    }

    fn marking(self, ids: &[u64], score: impl Fn(u64) -> Score) -> Scores {
        let marked = ids.iter().map(|id| (*id, score(*id)));
        Scores(self.0.into_iter().chain(marked).collect())
    }

    fn of(&self, account_id: u64) -> Option<i64> {
        match self.0.get(&account_id) {
            Some(Score::Answered(score)) => *score,
            _ => None,
        }
    }

    fn state(&self, wanted: bool, finding_players: bool) -> KarmaState {
        let any = |matches: fn(&Score) -> bool| self.0.values().any(matches);
        if !wanted {
            KarmaState::Off
        } else if any(|score| *score == Score::Asked) || (self.0.is_empty() && finding_players) {
            KarmaState::Pending
        } else if any(|score| matches!(score, Score::Answered(_))) {
            KarmaState::Ready
        } else {
            KarmaState::Unavailable
        }
    }
}

#[derive(Default)]
struct Karmas {
    game: Scores,
    community: Scores,
}

impl Karmas {
    fn scores(&self, kind: KarmaKind) -> &Scores {
        match kind {
            KarmaKind::Game => &self.game,
            KarmaKind::Community => &self.community,
        }
    }

    fn marking(self, kind: KarmaKind, ids: &[u64], score: impl Fn(u64) -> Score) -> Karmas {
        match kind {
            KarmaKind::Game => Karmas {
                game: self.game.marking(ids, score),
                ..self
            },
            KarmaKind::Community => Karmas {
                community: self.community.marking(ids, score),
                ..self
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RefreshPlan {
    Wait,
    Reload,
    FillGaps,
}

impl Progress {
    fn loading(&self) -> bool {
        !self.first_pass_done || self.refreshing
    }

    fn claiming<K>(
        self,
        current: bool,
        choose: impl FnOnce(&Answers, Budget) -> Claim<K>,
    ) -> (Progress, Vec<K>) {
        if !current {
            return (self, Vec::new());
        }
        let Claim {
            keys,
            requests,
            retries,
        } = choose(&self.answers, self.budget);
        let claimed = Progress {
            budget: self.budget.spending(retries),
            tally: self.tally.sending(requests, retries),
            ..self
        };
        (claimed, keys)
    }

    fn answering(
        self,
        humans: &[String],
        failure: Option<&'static str>,
        change: impl FnOnce(Answers) -> Answers,
    ) -> Progress {
        let answers = change(self.answers);
        Progress {
            budget: self.budget.within(answers.first_pass_requests(humans)),
            tally: self.tally.failing(failure),
            answers,
            ..self
        }
    }
}

fn shown_phase(progress: &Progress, battle_live: bool) -> Phase {
    if progress.loading() {
        Phase::Loading
    } else if battle_live {
        Phase::InBattle
    } else {
        Phase::Waiting
    }
}

fn summary_due(last_summarised: Option<&str>, battle_id: &str) -> bool {
    last_summarised != Some(battle_id)
}

fn refresh_plan(progress: &Progress, same_client: bool) -> RefreshPlan {
    if progress.loading() {
        RefreshPlan::Wait
    } else if !same_client || !progress.answers.roster_loaded() {
        RefreshPlan::Reload
    } else {
        RefreshPlan::FillGaps
    }
}

struct View {
    battle: Battle,
    gaps: Gaps,
}

struct CaptainSources {
    battle: Battle,
    game_root: PathBuf,
    watch_root: PathBuf,
}

#[derive(Clone)]
pub struct Monitor(Arc<Shared>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Monitor {
    pub fn new(
        app: AppHandle,
        cache_dir: PathBuf,
        ship_log_dir: PathBuf,
        settings: Settings,
    ) -> Monitor {
        Monitor(Arc::new(Shared {
            ship_log: ShipLogger::new(ship_log_dir, sending(&app, SHIP_LOG_EVENT)),
            clans: ClanDesk::new(sending(&app, CLAN_RATINGS_EVENT)),
            app,
            http: http_client(),
            cache_dir,
            snapshot: Mutex::new(Snapshot::initial()),
            settings: Mutex::new(settings),
            watcher: Mutex::new(None),
            attachment: AtomicU64::new(0),
            generation: AtomicU64::new(0),
            battle_live: AtomicBool::new(false),
            load_task: Mutex::new(None),
            division_task: Mutex::new(None),
            heal_task: Mutex::new(None),
            refresh_task: Mutex::new(None),
            battle_load: Mutex::new(None),
            summarised_battle: Mutex::new(None),
            session_cache: Mutex::new(SessionCache::default()),
            specs: Arc::new(SpecCache::default()),
            skills: SkillCatalogs::default(),
            captains: CaptainReader::default(),
            impacts: SkillImpacts::default(),
            client: Mutex::new(None),
            catalog: tokio::sync::Mutex::new(CatalogCache::default()),
            expected: tokio::sync::Mutex::new(ExpectedCache::Empty),
        }))
    }

    pub fn snapshot(&self) -> Snapshot {
        lock(&self.0.snapshot).clone()
    }

    pub fn settings(&self) -> Settings {
        lock(&self.0.settings).clone()
    }

    pub fn start(&self) {
        self.reconfigure(self.settings());
    }

    pub fn reconfigure(&self, settings: Settings) {
        *lock(&self.0.settings) = settings.clone();
        let attachment = self.0.attachment.fetch_add(1, Ordering::SeqCst) + 1;
        lock(&self.0.watcher).take();
        self.0.generation.fetch_add(1, Ordering::SeqCst);
        self.0.battle_live.store(false, Ordering::SeqCst);
        self.abort_load();
        self.0.ship_log.forget();

        let monitor = self.clone();
        tauri::async_runtime::spawn_blocking(move || monitor.attach(settings, attachment));
    }

    pub fn apply_settings(&self, settings: Settings) {
        let current = self.settings();
        if needs_reattach(&current, &settings) {
            self.reconfigure(settings);
            return;
        }
        let karma_toggled = KarmaKind::ALL
            .into_iter()
            .any(|kind| current.shows(kind.column()) != settings.shows(kind.column()));
        *lock(&self.0.settings) = settings;
        if karma_toggled {
            self.show_karma();
        }
    }

    fn show_karma(&self) {
        let Some(load) = self.current_load() else {
            return;
        };
        self.ask_karma(&load, Scope::Automatic);
        self.commit(&load, |progress| progress);
    }

    pub fn refresh(&self) {
        let Snapshot {
            battle, install, ..
        } = self.snapshot();
        let Some(shown) = battle else {
            return;
        };
        let Some(load) = self
            .current_load()
            .filter(|load| load.battle_id == shown.id)
        else {
            self.begin_battle(shown.arena);
            return;
        };
        let settings = self.settings();
        let (region, _) = resolved_region(install.as_ref(), &settings);
        let same_client = region.unwrap_or(Region::Eu) == load.client.region()
            && settings.effective_application_id().as_deref() == Some(load.application_id.as_str());
        let plan = {
            let mut progress = lock(&load.progress);
            let plan = refresh_plan(&progress, same_client);
            if plan == RefreshPlan::FillGaps {
                let started = Progress {
                    refreshing: true,
                    ..std::mem::take(&mut *progress)
                };
                *progress = self.show(&load, started);
            }
            plan
        };
        match plan {
            RefreshPlan::Wait => {}
            RefreshPlan::Reload => self.begin_battle(load.arena.clone()),
            RefreshPlan::FillGaps => self.fill_gaps(load),
        }
    }

    pub async fn captain_report(&self) -> Result<CaptainReport, String> {
        let CaptainSources {
            battle,
            game_root,
            watch_root,
        } = self.captain_sources()?;
        self.0
            .captains
            .report(Arc::clone(&self.0.specs), game_root, watch_root, battle)
            .await
            .map_err(str::to_owned)
    }

    pub async fn captain_impacts(&self) -> Result<CaptainImpacts, String> {
        let CaptainSources {
            battle,
            game_root,
            watch_root,
        } = self.captain_sources()?;
        let builds = self
            .0
            .captains
            .ship_builds(
                Arc::clone(&self.0.specs),
                game_root.clone(),
                watch_root,
                battle,
            )
            .await?;
        self.0
            .impacts
            .impacts(game_root, builds)
            .await
            .map_err(str::to_owned)
    }

    fn captain_sources(&self) -> Result<CaptainSources, &'static str> {
        let Snapshot {
            battle, install, ..
        } = self.snapshot();
        let battle = battle.ok_or(NO_BATTLE)?;
        let install = install.ok_or(loadout::REPLAY_MISSING)?;
        let replays_dir = self
            .settings()
            .replays_dir_override
            .unwrap_or(install.replays_dir);
        Ok(CaptainSources {
            battle,
            game_root: install.root,
            watch_root: watch_root(&replays_dir),
        })
    }

    pub async fn skill_catalog(&self, build: u32) -> Result<SkillCatalog, String> {
        let Snapshot {
            battle, install, ..
        } = self.snapshot();
        let client_versions: Vec<String> = battle
            .map(|battle| battle.arena.client_version)
            .into_iter()
            .chain(
                install
                    .as_ref()
                    .and_then(|install| install.client_version.clone()),
            )
            .collect();
        let game_root = install.as_ref().map(|install| install.root.as_path());
        self.0
            .skills
            .catalog(&self.0.cache_dir, game_root, build, &client_versions)
            .await
            .map(Arc::unwrap_or_clone)
            .map_err(str::to_owned)
    }

    fn prepare_skills(&self, game_root: PathBuf, client_version: String) {
        let monitor = self.clone();
        tauri::async_runtime::spawn(async move {
            monitor
                .0
                .skills
                .prepare(&monitor.0.cache_dir, &game_root, &client_version)
                .await;
        });
    }

    fn is_attachment(&self, attachment: u64) -> bool {
        self.0.attachment.load(Ordering::SeqCst) == attachment
    }

    fn attach(&self, settings: Settings, attachment: u64) {
        let (install, install_notice) = resolve_install(&settings);
        let Some(install) = install else {
            self.update_if(
                || self.is_attachment(attachment),
                |_| Snapshot {
                    notice: install_notice,
                    ..Snapshot::initial()
                },
            );
            return;
        };

        let replays_dir = settings
            .replays_dir_override
            .clone()
            .unwrap_or_else(|| install.replays_dir.clone());
        let phase = if settings.effective_application_id().is_none() {
            Phase::NeedsApplicationId
        } else if !install.replays_enabled && settings.replays_dir_override.is_none() {
            Phase::ReplaysDisabled
        } else {
            Phase::Waiting
        };
        self.update_if(
            || self.is_attachment(attachment),
            |_| Snapshot {
                phase,
                connected: false,
                install: Some(install.clone()),
                battle: None,
                notice: install_notice,
            },
        );
        if phase != Phase::Waiting {
            return;
        }
        self.supervise(attachment, watch_root(&replays_dir), install);
    }

    fn supervise(&self, attachment: u64, root: PathBuf, install: GameInstall) {
        let monitor = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut watching = monitor.watch(&root, attachment);
            for tick in 1u64.. {
                tokio::time::sleep(SUPERVISE_INTERVAL).await;
                if !monitor.is_attachment(attachment) {
                    return;
                }
                if watching == WatchState::FolderMissing && root.is_dir() {
                    watching = monitor.watch(&root, attachment);
                }
                let idle = !monitor.0.battle_live.load(Ordering::SeqCst);
                if tick % INSTALL_CHECK_EVERY == 0 && idle && install_moved(&install).await {
                    log::info!("the game installation changed; attaching again");
                    monitor.reconfigure(monitor.settings());
                    return;
                }
            }
        });
    }

    fn watch(&self, root: &Path, attachment: u64) -> WatchState {
        if !root.is_dir() {
            let message = format!(
                "Waiting for the replays folder {} to appear. The game creates it when your first battle starts.",
                root.display()
            );
            self.update_if(
                || self.is_attachment(attachment),
                |snapshot| Snapshot {
                    connected: false,
                    notice: Some(notice(NoticeLevel::Info, message)),
                    ..snapshot
                },
            );
            return WatchState::FolderMissing;
        }
        let monitor = self.clone();
        match ArenaWatcher::start(root.to_path_buf(), move |event| monitor.on_arena(event)) {
            Ok(watcher) => {
                let mut slot = lock(&self.0.watcher);
                if self.is_attachment(attachment) {
                    *slot = Some(watcher);
                }
                drop(slot);
                self.update_if(
                    || self.is_attachment(attachment),
                    |snapshot| Snapshot {
                        connected: true,
                        notice: snapshot
                            .notice
                            .filter(|notice| notice.level != NoticeLevel::Info),
                        ..snapshot
                    },
                );
                WatchState::Watching
            }
            Err(error) => {
                log::warn!("arena watcher failed to start: {error}");
                self.update_if(
                    || self.is_attachment(attachment),
                    |snapshot| Snapshot {
                        connected: false,
                        notice: Some(notice(NoticeLevel::Error, error.to_string())),
                        ..snapshot
                    },
                );
                WatchState::Failed
            }
        }
    }

    fn on_arena(&self, event: ArenaEvent) {
        match event {
            ArenaEvent::Started(arena) => {
                let was_live = self.0.battle_live.swap(true, Ordering::SeqCst);
                if !self.shows_battle(&arena.fingerprint()) {
                    self.begin_battle(arena);
                } else if !was_live {
                    self.resume();
                }
                self.log_sortie();
            }
            ArenaEvent::Ended => {
                self.0.battle_live.store(false, Ordering::SeqCst);
                self.0.ship_log.battle_ended();
                match self.current_load() {
                    Some(load) => {
                        self.commit(&load, |progress| progress);
                        load.wake.notify_one();
                    }
                    None => self.update(|snapshot| Snapshot {
                        phase: Phase::Waiting,
                        ..snapshot
                    }),
                }
            }
        }
    }

    fn log_sortie(&self) {
        let Some(load) = self.current_load() else {
            return;
        };
        if let Some(sortie) = sortie_of(&load.arena, load.planned) {
            let ship_id = sortie.ship_id;
            self.0
                .ship_log
                .battle_started(sortie, self.log_sources(&load, ship_id));
        }
    }

    fn log_client(&self, load: &BattleLoad) -> WgClient {
        let settings = self.settings();
        let install = lock(&self.0.snapshot).install.clone();
        let (region, _) = resolved_region(install.as_ref(), &settings);
        settings.effective_application_id().map_or_else(
            || load.client.clone(),
            |application_id| self.client_for(region.unwrap_or(Region::Eu), application_id),
        )
    }

    fn log_sources(&self, load: &BattleLoad, ship_id: u64) -> Sources {
        let monitor = self.clone();
        let client = self.log_client(load);
        let game_version = load.arena.client_version.clone();
        Sources {
            client: client.clone(),
            references: Arc::new(move || {
                let monitor = monitor.clone();
                let client = client.clone();
                let game_version = game_version.clone();
                Box::pin(async move {
                    let sailed = [ship_id];
                    let (catalog, (expected, _)) = futures::join!(
                        monitor.ships_at_hand(&client, &game_version, &sailed),
                        monitor.expected_values()
                    );
                    References { catalog, expected }
                })
            }),
            battle_loading: self.battle_loading(),
        }
    }

    fn battle_loading(&self) -> Arc<dyn Fn() -> bool + Send + Sync> {
        let monitor = self.clone();
        Arc::new(move || {
            monitor
                .current_load()
                .is_some_and(|load| lock(&load.progress).loading())
        })
    }

    pub fn ship_log(&self) -> ShipLog {
        self.0.ship_log.log()
    }

    pub fn refresh_ship_log(&self) {
        let (Some(load), Some(ship_id)) = (self.current_load(), self.0.ship_log.ship_id()) else {
            return;
        };
        self.0.ship_log.refresh(self.log_sources(&load, ship_id));
    }

    pub async fn clan_report(
        &self,
        clan_id: u64,
        region: Region,
        visit: u64,
    ) -> Result<ClanReport, String> {
        let application_id = self
            .settings()
            .effective_application_id()
            .ok_or(NO_APPLICATION_ID)?;
        let (expected, _) = self.expected_values().await;
        let sources = ClanSources {
            client: self.client_for(region, application_id),
            expected,
            battle_loading: self.battle_loading(),
        };
        self.0.clans.report(clan_id, visit, sources).await
    }

    pub fn leave_clan(&self, visit: u64) {
        self.0.clans.leave(visit);
    }

    fn begin_battle(&self, arena: ArenaInfo) {
        let settings = self.settings();
        let Some(application_id) = settings.effective_application_id() else {
            return;
        };
        self.abort_load();
        let generation = self.0.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let install = lock(&self.0.snapshot).install.clone();
        let (region, install_region) = resolved_region(install.as_ref(), &settings);
        let region_notice = region.is_none().then(|| {
            notice(
                NoticeLevel::Warning,
                "Could not tell which server you play on, so stats come from EU. Pick your server in Settings.".into(),
            )
        });
        let region = region.unwrap_or(Region::Eu);
        let planned = modes::planned_mode(&arena.match_group, &arena.game_type);

        let placeholder = assemble_battle(
            &arena,
            Some(region),
            modes::tentative_source(planned),
            &ShipCatalog::default(),
            None,
            |vehicle| {
                if vehicle.is_bot() {
                    PlayerStats::Bot
                } else {
                    PlayerStats::Pending
                }
            },
        );
        let after_reload = shows_loaded_stats(self.snapshot().battle.as_ref(), &placeholder.id);
        self.update(|snapshot| {
            let shown = keep_divisions(snapshot.battle.as_ref(), placeholder);
            let battle = keep_filled_rows(snapshot.battle.as_ref(), shown);
            Snapshot {
                phase: Phase::Loading,
                connected: snapshot.connected,
                install: snapshot.install.map(|install| GameInstall {
                    region: install_region.or(install.region),
                    ..install
                }),
                battle: Some(battle),
                notice: region_notice.clone(),
            }
        });

        let replays_dir = settings
            .replays_dir_override
            .clone()
            .or_else(|| install.as_ref().map(|install| install.replays_dir.clone()));
        if let (Some(install), Some(replays_dir)) = (install.as_ref(), replays_dir) {
            let monitor = self.clone();
            let game_root = install.root.clone();
            let arena = arena.clone();
            let task = tauri::async_runtime::spawn(async move {
                monitor
                    .find_divisions(generation, game_root, watch_root(&replays_dir), arena)
                    .await;
            });
            *lock(&self.0.division_task) = Some(task);
        }
        if let Some(install) = install.as_ref() {
            self.prepare_skills(install.root.clone(), arena.client_version.clone());
        }

        let humans = human_names(&arena);
        let load = Arc::new(BattleLoad {
            generation,
            battle_id: arena.fingerprint(),
            planned,
            client: self.client_for(region, application_id.clone()),
            application_id,
            region_notice,
            own_application_id: settings.has_own_application_id(),
            after_reload,
            seed: RandomState::new().hash_one(generation),
            started: Instant::now(),
            wake: Notify::new(),
            passes: tokio::sync::Mutex::new(()),
            progress: Mutex::new(Progress {
                budget: Budget::for_players(humans.len()),
                ..Progress::default()
            }),
            humans,
            arena,
        });
        *lock(&self.0.battle_load) = Some(Arc::clone(&load));
        let monitor = self.clone();
        let task = tauri::async_runtime::spawn(async move {
            monitor.load_battle(&load).await;
        });
        *lock(&self.0.load_task) = Some(task);
    }

    fn abort_load(&self) {
        for slot in [
            &self.0.load_task,
            &self.0.division_task,
            &self.0.heal_task,
            &self.0.refresh_task,
        ] {
            if let Some(task) = lock(slot).take() {
                task.abort();
            }
        }
        let previous = lock(&self.0.battle_load).take();
        if let Some(load) = previous {
            let mut progress = lock(&load.progress);
            *progress = self.log_once(&load, std::mem::take(&mut *progress));
        }
    }

    async fn find_divisions(
        &self,
        generation: u64,
        game_root: PathBuf,
        watch_root: PathBuf,
        arena: ArenaInfo,
    ) {
        for _ in 0..DIVISION_ATTEMPTS {
            if !self.is_current(generation) {
                return;
            }
            let found = division::read_divisions(
                Arc::clone(&self.0.specs),
                game_root.clone(),
                watch_root.clone(),
                arena.clone(),
            )
            .await;
            if let Some(divisions) = found {
                self.update_current(generation, |snapshot| Snapshot {
                    battle: snapshot
                        .battle
                        .map(|battle| with_found_divisions(battle, &divisions)),
                    ..snapshot
                });
                return;
            }
            tokio::time::sleep(DIVISION_RETRY).await;
        }
        if self.is_current(generation) {
            log::info!("could not read divisions for this battle from the replays folder");
        }
    }

    fn client_for(&self, region: Region, application_id: String) -> WgClient {
        let mut slot = lock(&self.0.client);
        let reusable = slot
            .as_ref()
            .filter(|shared| shared.region == region && shared.application_id == application_id)
            .map(|shared| shared.client.clone());
        reusable.unwrap_or_else(|| {
            let client = WgClient::new(self.0.http.clone(), region, application_id.clone());
            *slot = Some(SharedClient {
                region,
                application_id,
                client: client.clone(),
            });
            client
        })
    }

    fn is_current(&self, generation: u64) -> bool {
        self.0.generation.load(Ordering::SeqCst) == generation
    }

    fn current_load(&self) -> Option<Arc<BattleLoad>> {
        lock(&self.0.battle_load).clone()
    }

    fn shows_battle(&self, battle_id: &str) -> bool {
        lock(&self.0.snapshot)
            .battle
            .as_ref()
            .is_some_and(|battle| battle.id == battle_id)
    }

    fn is_live(&self, load: &BattleLoad) -> bool {
        self.is_current(load.generation) && self.0.battle_live.load(Ordering::SeqCst)
    }

    fn heals(&self, load: &BattleLoad, progress: &Progress) -> bool {
        self.is_live(load)
            && progress
                .answers
                .has_automatic_work(&load.humans, progress.budget)
    }

    async fn load_battle(&self, load: &BattleLoad) {
        let ship_ids: Vec<u64> = load
            .arena
            .vehicles
            .iter()
            .filter(|vehicle| !vehicle.is_bot())
            .map(|vehicle| vehicle.ship_id)
            .collect();
        let catalog = async {
            let catalog = self
                .ships(&load.client, &load.arena.client_version, &ship_ids)
                .await;
            self.commit(load, |progress| Progress {
                catalog,
                ..progress
            });
        };
        let expected = async {
            let (expected, expected_notice) = self.expected_values().await;
            self.commit(load, |progress| Progress {
                expected,
                expected_notice,
                ..progress
            });
        };
        let players = async {
            self.pass_alone(load, Scope::Automatic).await;
            if self.finish_first_pass(load) {
                self.heal(load).await;
            }
        };
        futures::join!(catalog, expected, players);
    }

    fn finish_first_pass(&self, load: &BattleLoad) -> bool {
        let mut progress = lock(&load.progress);
        let current = std::mem::take(&mut *progress);
        let healing = self.heals(load, &current);
        let settled = Progress {
            first_pass_done: true,
            healing,
            ..current
        };
        let shown = self.show(load, settled);
        *progress = if healing {
            shown
        } else {
            self.log_once(load, shown)
        };
        healing
    }

    async fn heal(&self, load: &BattleLoad) {
        for attempt in 0.. {
            if !self.healing_continues(load) {
                return;
            }
            self.rest(load, heal::healing_delay(attempt, load.seed))
                .await;
            if !self.healing_continues(load) {
                return;
            }
            self.pass_alone(load, Scope::Automatic).await;
        }
    }

    async fn rest(&self, load: &BattleLoad, delay: Duration) {
        let deadline = tokio::time::Instant::now() + delay;
        while tokio::time::Instant::now() < deadline && self.is_live(load) {
            tokio::select! {
                () = tokio::time::sleep_until(deadline) => {}
                () = load.wake.notified() => {}
            }
        }
    }

    fn healing_continues(&self, load: &BattleLoad) -> bool {
        let mut progress = lock(&load.progress);
        if self.heals(load, &progress) {
            return true;
        }
        let stopped = Progress {
            healing: false,
            ..std::mem::take(&mut *progress)
        };
        *progress = self.log_once(load, self.show(load, stopped));
        false
    }

    fn ensure_healing(&self, load: &Arc<BattleLoad>) {
        let starts = {
            let mut progress = lock(&load.progress);
            let starts =
                progress.first_pass_done && !progress.healing && self.heals(load, &progress);
            if starts {
                let healing = Progress {
                    healing: true,
                    ..std::mem::take(&mut *progress)
                };
                *progress = self.show(load, healing);
            }
            starts
        };
        if starts {
            let monitor = self.clone();
            let load = Arc::clone(load);
            let task = tauri::async_runtime::spawn(async move {
                monitor.heal(&load).await;
            });
            *lock(&self.0.heal_task) = Some(task);
        }
    }

    fn resume(&self) {
        let Some(load) = self.current_load() else {
            return;
        };
        self.commit(&load, |progress| progress);
        self.ensure_healing(&load);
    }

    fn fill_gaps(&self, load: Arc<BattleLoad>) {
        let monitor = self.clone();
        let task = tauri::async_runtime::spawn(async move {
            monitor.pass_alone(&load, Scope::Refresh).await;
            monitor.commit(&load, |progress| Progress {
                refreshing: false,
                ..progress
            });
            monitor.ensure_healing(&load);
        });
        *lock(&self.0.refresh_task) = Some(task);
    }

    async fn pass_alone(&self, load: &BattleLoad, scope: Scope) {
        let _turn = load.passes.lock().await;
        self.pass(load, scope).await;
    }

    async fn pass(&self, load: &BattleLoad, scope: Scope) {
        self.ask_names(load, scope).await;
        self.ask_karma(load, scope);
        futures::join!(self.ask_clans(load, scope), async {
            self.ask_accounts(load, scope).await;
            self.ask_ships(load, scope).await;
        });
    }

    fn ask_karma(&self, load: &BattleLoad, scope: Scope) {
        let settings = self.settings();
        let Some(load) = self
            .current_load()
            .filter(|current| current.generation == load.generation)
        else {
            return;
        };
        for kind in KarmaKind::ALL {
            if !settings.shows(kind.column()) {
                continue;
            }
            let ids = self.claim_scores(&load, kind, scope);
            if ids.is_empty() {
                continue;
            }
            let (monitor, load) = (self.clone(), Arc::clone(&load));
            tauri::async_runtime::spawn(async move {
                match kind {
                    KarmaKind::Game => monitor.ask_game_karma(&load, ids).await,
                    KarmaKind::Community => monitor.ask_community_karma(&load, ids).await,
                }
            });
        }
    }

    async fn ask_game_karma(&self, load: &BattleLoad, ids: Vec<u64>) {
        let (players, region) = (ids.len(), load.client.region());
        let failures: Vec<WgError> = stream::iter(ids)
            .take_while(|_| std::future::ready(self.is_current(load.generation)))
            .map(|id| async move { (id, profile::karma(&self.0.http, region, id).await) })
            .buffer_unordered(KARMA_CONCURRENCY)
            .filter_map(|(id, outcome)| {
                let score = match &outcome {
                    Ok(karma) => Score::Answered(*karma),
                    Err(_) => Score::Failed,
                };
                self.mark_scores(load, KarmaKind::Game, &[id], |_| score);
                std::future::ready(outcome.err())
            })
            .collect()
            .await;
        if let Some(error) = failures.first() {
            let missing = failures.len();
            log::warn!("karma unavailable for {missing} of {players} players: {error}");
        }
    }

    async fn ask_community_karma(&self, load: &BattleLoad, ids: Vec<u64>) {
        let outcome = karma::look_up(&self.0.http, load.client.region(), &ids).await;
        if let Err(error) = &outcome {
            log::warn!("community karma unavailable: {error}");
        }
        self.mark_scores(load, KarmaKind::Community, &ids, |id| match &outcome {
            Ok(votes) => Score::Answered(votes.get(&id).copied().flatten()),
            Err(_) => Score::Failed,
        });
    }

    fn mark_scores(
        &self,
        load: &BattleLoad,
        kind: KarmaKind,
        ids: &[u64],
        score: impl Fn(u64) -> Score,
    ) {
        self.commit(load, |progress| Progress {
            karmas: progress.karmas.marking(kind, ids, score),
            ..progress
        });
    }

    fn claim_scores(&self, load: &BattleLoad, kind: KarmaKind, scope: Scope) -> Vec<u64> {
        let shown = shown_account_ids(self.snapshot().battle.as_ref());
        let mut progress = lock(&load.progress);
        let players: BTreeSet<u64> = progress.answers.known_ids().chain(shown).collect();
        let ids = progress.karmas.scores(kind).due(&players, scope);
        if !ids.is_empty() {
            let current = std::mem::take(&mut *progress);
            let asked = Progress {
                karmas: current.karmas.marking(kind, &ids, |_| Score::Asked),
                ..current
            };
            *progress = self.show(load, asked);
        }
        ids
    }

    async fn ask_names(&self, load: &BattleLoad, scope: Scope) {
        let names = self.claim(load, |answers, budget| {
            heal::claim_batched(answers.names_wanted(&load.humans, scope), scope, budget)
        });
        if names.is_empty() {
            return;
        }
        let outcome = load.client.account_ids(&names).await;
        let failure = failure_of(&outcome, "player names");
        self.answer(load, failure, |answers| answers.with_names(&names, outcome));
    }

    async fn ask_accounts(&self, load: &BattleLoad, scope: Scope) {
        let ids = self.claim(load, |answers, budget| {
            heal::claim_batched(answers.accounts_wanted(scope), scope, budget)
        });
        if ids.is_empty() {
            return;
        }
        let outcome = load
            .client
            .accounts(&ids, &modes::account_blocks(load.planned))
            .await;
        let failure = failure_of(&outcome, "account statistics");
        self.answer(load, failure, |answers| {
            answers.with_accounts(&ids, outcome)
        });
    }

    async fn ask_clans(&self, load: &BattleLoad, scope: Scope) {
        let ids = self.claim(load, |answers, budget| {
            heal::claim_batched(answers.clans_wanted(scope), scope, budget)
        });
        if ids.is_empty() {
            return;
        }
        let outcome = load.client.clan_badges(&ids).await;
        let failure = failure_of(&outcome, "clan tags");
        self.answer(load, failure, |answers| answers.with_clans(&ids, outcome));
    }

    async fn ask_ships(&self, load: &BattleLoad, scope: Scope) {
        let mode = lock(&load.progress).answers.source(load.planned).mode;
        let blocks = modes::splits(mode).ship_request();
        let blocks = blocks.as_slice();
        let ids = self.claim(load, |answers, budget| {
            heal::claim_each(answers.ships_wanted(scope), scope, budget)
        });
        stream::iter(ids)
            .map(|account_id| async move {
                (account_id, load.client.ship_stats(account_id, blocks).await)
            })
            .buffer_unordered(SHIP_STATS_CONCURRENCY)
            .for_each(|(account_id, outcome)| {
                let failure = failure_of(&outcome, "ship statistics for one player");
                self.answer(load, failure, |answers| {
                    answers.with_ship_stats(account_id, outcome)
                });
                std::future::ready(())
            })
            .await;
    }

    fn claim<K>(
        &self,
        load: &BattleLoad,
        choose: impl FnOnce(&Answers, Budget) -> Claim<K>,
    ) -> Vec<K> {
        let mut progress = lock(&load.progress);
        let (claimed, keys) =
            std::mem::take(&mut *progress).claiming(self.is_current(load.generation), choose);
        *progress = claimed;
        keys
    }

    fn answer(
        &self,
        load: &BattleLoad,
        failure: Option<&'static str>,
        change: impl FnOnce(Answers) -> Answers,
    ) {
        self.commit(load, |progress| {
            progress.answering(&load.humans, failure, change)
        });
    }

    fn commit(&self, load: &BattleLoad, change: impl FnOnce(Progress) -> Progress) {
        let mut progress = lock(&load.progress);
        let changed = change(std::mem::take(&mut *progress));
        *progress = self.show(load, changed);
    }

    fn show(&self, load: &BattleLoad, progress: Progress) -> Progress {
        let View { battle, gaps } = self.view(load, &progress);
        let progress = Progress {
            tally: progress
                .tally
                .noting_full(gaps.full(), load.started.elapsed()),
            gaps,
            ..progress
        };
        let notice = battle_notice(load, &progress);
        self.update_current(load.generation, |snapshot| {
            let shown = keep_divisions(snapshot.battle.as_ref(), battle);
            let battle = keep_filled_rows(snapshot.battle.as_ref(), shown);
            Snapshot {
                phase: shown_phase(&progress, self.0.battle_live.load(Ordering::SeqCst)),
                battle: Some(battle),
                notice,
                ..snapshot
            }
        });
        progress
    }

    fn log_once(&self, load: &BattleLoad, progress: Progress) -> Progress {
        if progress.logged {
            return progress;
        }
        let mut summarised = lock(&self.0.summarised_battle);
        if summary_due(summarised.as_deref(), &load.battle_id) {
            log::info!(
                "{}",
                report::summary(load.humans.len(), &progress.tally, progress.gaps)
            );
            *summarised = Some(load.battle_id.clone());
        }
        Progress {
            logged: true,
            ..progress
        }
    }

    fn view(&self, load: &BattleLoad, progress: &Progress) -> View {
        let answers = &progress.answers;
        let source = answers.source(load.planned);
        let expected = rated_against(source, progress.expected.as_ref());
        let settings = self.settings();
        let wanted = |kind: KarmaKind| settings.shows(kind.column());
        let scores = |kind| wanted(kind).then(|| progress.karmas.scores(kind));
        let (game, community) = (scores(KarmaKind::Game), scores(KarmaKind::Community));
        let region = load.client.region();
        let now = Instant::now();
        let humans: Vec<(&ArenaVehicle, Standing, CacheKey)> = load
            .arena
            .vehicles
            .iter()
            .filter(|vehicle| !vehicle.is_bot())
            .map(|vehicle| {
                let key = CacheKey::new(&vehicle.name, vehicle.ship_id, source.mode, region);
                (vehicle, answers.standing(vehicle), key)
            })
            .collect();
        let rows: HashMap<&str, (PlayerStats, bool)> = {
            let mut cache = lock(&self.0.session_cache);
            let rows: HashMap<&str, (PlayerStats, bool)> = humans
                .iter()
                .map(|(vehicle, standing, key)| {
                    let cached = if standing.lacks_statistics() {
                        cache.get(key, now).cloned()
                    } else {
                        None
                    };
                    let row = match cached {
                        Some(stats) => (stats, true),
                        None => (
                            answers.row(vehicle, expected, source.mode, &progress.catalog),
                            false,
                        ),
                    };
                    (vehicle.name.as_str(), row)
                })
                .collect();
            let finished: Vec<(CacheKey, PlayerStats)> = humans
                .iter()
                .filter(|(_, standing, _)| *standing == Standing::Filled)
                .filter_map(|(vehicle, _, key)| {
                    rows.get(vehicle.name.as_str())
                        .filter(|(stats, _)| is_finished(stats))
                        .map(|(stats, _)| (key.clone(), stats.clone()))
                })
                .collect();
            *cache = std::mem::take(&mut *cache).storing(finished, now);
            rows
        };
        let gaps = Gaps::of(humans.iter().map(|(vehicle, standing, _)| {
            let cached = rows
                .get(vehicle.name.as_str())
                .is_some_and(|(_, cached)| *cached);
            (*standing, cached)
        }));
        let battle = with_clans(
            assemble_battle(
                &load.arena,
                Some(region),
                source,
                &progress.catalog,
                expected,
                |vehicle| {
                    rows.get(vehicle.name.as_str())
                        .map_or(PlayerStats::Bot, |(stats, _)| {
                            with_karma(stats.clone(), game, community)
                        })
                },
            ),
            &answers.roster,
        );
        let finding_players = progress.loading() || progress.healing;
        let state = |kind| {
            let scores = progress.karmas.scores(kind);
            scores.state(wanted(kind), finding_players)
        };
        let battle = Battle {
            karma: state(KarmaKind::Game),
            community_karma: state(KarmaKind::Community),
            ..battle
        };
        View { battle, gaps }
    }

    async fn ships(&self, client: &WgClient, game_version: &str, required: &[u64]) -> ShipCatalog {
        let mut cached = self.0.catalog.lock().await;
        let same_version = cached.game_version.as_deref() == Some(game_version);
        if same_version && !cached.ships.is_empty() {
            return cached.ships.clone();
        }
        match ShipCatalog::load(&self.0.cache_dir, client, game_version, required).await {
            Ok(catalog) => {
                *cached = CatalogCache::after_load(catalog.clone(), game_version, Instant::now());
                catalog
            }
            Err(error) => {
                log::warn!("ship catalog unavailable: {error}");
                *cached = std::mem::take(&mut *cached).after_failure(Instant::now());
                cached.ships.clone()
            }
        }
    }

    async fn ships_at_hand(
        &self,
        client: &WgClient,
        game_version: &str,
        required: &[u64],
    ) -> ShipCatalog {
        let at_hand = {
            let cached = self.0.catalog.lock().await;
            cached
                .fell_short_lately(Instant::now())
                .then(|| cached.ships.clone())
        };
        match at_hand {
            Some(ships) => ships,
            None => self.ships(client, game_version, required).await,
        }
    }

    async fn expected_values(&self) -> (Option<ExpectedValues>, Option<Notice>) {
        let unavailable = || {
            let message = "Personal rating is unavailable because the expected values could not be downloaded.";
            Some(notice(NoticeLevel::Warning, message.into()))
        };
        let mut cached = self.0.expected.lock().await;
        let now = Instant::now();
        match (expected_plan(&cached, now), cached.clone()) {
            (ExpectedPlan::Reuse, ExpectedCache::Loaded { values, .. }) => {
                return (Some(values), None);
            }
            (ExpectedPlan::SkipAfterFailure, _) => return (None, unavailable()),
            _ => {}
        }
        match ExpectedValues::load(&self.0.cache_dir, &self.0.http).await {
            Ok(values) => {
                *cached = ExpectedCache::Loaded {
                    values: values.clone(),
                    at: now,
                };
                (Some(values), None)
            }
            Err(error) => {
                log::warn!("expected values unavailable: {error}");
                *cached = ExpectedCache::Failed { at: now };
                (None, unavailable())
            }
        }
    }

    fn update(&self, change: impl FnOnce(Snapshot) -> Snapshot) {
        self.update_if(|| true, change);
    }

    fn update_current(&self, generation: u64, change: impl FnOnce(Snapshot) -> Snapshot) {
        self.update_if(|| self.is_current(generation), change);
    }

    fn update_if(
        &self,
        still_wanted: impl FnOnce() -> bool,
        change: impl FnOnce(Snapshot) -> Snapshot,
    ) {
        let mut guard = lock(&self.0.snapshot);
        if !still_wanted() {
            return;
        }
        *guard = change(guard.clone());
        if let Err(error) = self.0.app.emit(SNAPSHOT_EVENT, &*guard) {
            log::warn!("could not send the snapshot to the window: {error}");
        }
    }
}

fn sending<T: Serialize + Clone>(
    app: &AppHandle,
    event: &'static str,
) -> impl Fn(&T) + Send + Sync + 'static {
    let app = app.clone();
    move |payload| {
        if let Err(error) = app.emit(event, payload) {
            log::warn!("could not send {event} to the window: {error}");
        }
    }
}

fn map_of(arena: &ArenaInfo) -> &str {
    match arena.map_display_name.trim() {
        "" => arena.map_name.rsplit('/').next().unwrap_or_default(),
        named => named,
    }
}

fn sortie_of(arena: &ArenaInfo, planned: Option<StatMode>) -> Option<Sortie> {
    let own = arena
        .vehicles
        .iter()
        .find(|vehicle| vehicle.relation == Relation::Me && !vehicle.is_bot())?;
    Some(Sortie {
        battle_id: arena.fingerprint(),
        player_name: own.name.clone(),
        ship_id: own.ship_id,
        mode: planned.unwrap_or(StatMode::Random),
        counted: planned.is_some(),
        map: map_of(arena).to_owned(),
        started_at: arena.started_at.clone(),
    })
}

const MAX_REDIRECTS: usize = 5;
const NO_APPLICATION_ID: &str =
    "Crowsnest needs a Wargaming application ID to load clans. Add one in Settings.";
const BUNDLED_ID_BLOCKED: &str = "Wargaming has blocked the application ID built into Crowsnest. Enter your own free application ID in Settings to load stats again.";
const OWN_ID_BLOCKED: &str = "Wargaming has blocked your application ID. Create a new Standalone application on developers.wargaming.net and enter its ID in Settings.";

fn roster_failure_message(error: &WgError, own_application_id: bool) -> String {
    match (error, own_application_id) {
        (WgError::ApplicationBlocked, false) => BUNDLED_ID_BLOCKED.to_owned(),
        (WgError::ApplicationBlocked, true) => OWN_ID_BLOCKED.to_owned(),
        _ => error.to_string(),
    }
}

const FROM_BEFORE_THE_REFRESH: &str = "The statistics shown are from before the refresh.";
const NO_BATTLE: &str = "No battle is running.";

fn roster_failure_notice(after_reload: bool, message: &str) -> Notice {
    let message = if after_reload {
        format!("{} {FROM_BEFORE_THE_REFRESH}", as_sentence(message))
    } else {
        message.to_owned()
    };
    notice(NoticeLevel::Error, message)
}

fn battle_notice(load: &BattleLoad, progress: &Progress) -> Option<Notice> {
    if !progress.first_pass_done {
        return load.region_notice.clone();
    }
    let roster_failure = progress.answers.roster_failure().map(|error| {
        roster_failure_notice(
            load.after_reload,
            &roster_failure_message(error, load.own_application_id),
        )
    });
    roster_failure
        .or_else(|| load.region_notice.clone())
        .or_else(|| report::gap_notice(progress.gaps, progress.healing))
        .or_else(|| progress.expected_notice.clone())
}

fn failure_of<T>(outcome: &Result<T, WgError>, what: &str) -> Option<&'static str> {
    outcome.as_ref().err().map(|error| {
        log::warn!("{what} unavailable: {error}");
        report::failure_kind(error)
    })
}

fn human_names(arena: &ArenaInfo) -> Vec<String> {
    arena
        .vehicles
        .iter()
        .filter(|vehicle| !vehicle.is_bot())
        .map(|vehicle| vehicle.name.clone())
        .collect()
}

fn resolved_region(
    install: Option<&GameInstall>,
    settings: &Settings,
) -> (Option<Region>, Option<Region>) {
    let install_region =
        install.and_then(|install| config::active_region(&install.root).or(install.region));
    (settings.region_override.or(install_region), install_region)
}

fn as_sentence(message: &str) -> String {
    let capitalized: String = message
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .chain(message.chars().skip(1))
        .collect();
    if capitalized.ends_with('.') {
        capitalized
    } else {
        format!("{capitalized}.")
    }
}

fn notice(level: NoticeLevel, message: String) -> Notice {
    Notice { level, message }
}

fn shows_loaded_stats(previous: Option<&Battle>, next_id: &str) -> bool {
    previous
        .filter(|battle| battle.id == next_id)
        .is_some_and(|battle| {
            battle
                .allies
                .players
                .iter()
                .chain(&battle.enemies.players)
                .any(|player| matches!(player.stats, PlayerStats::Loaded { .. }))
        })
}

fn fullness(stats: &PlayerStats) -> u8 {
    match stats {
        PlayerStats::Loaded {
            ship_state: ShipStatsState::Ready,
            ..
        }
        | PlayerStats::Hidden { .. }
        | PlayerStats::Bot => 2,
        PlayerStats::Loaded { .. } => 1,
        PlayerStats::Pending | PlayerStats::NotFound | PlayerStats::Failed { .. } => 0,
    }
}

fn is_finished(stats: &PlayerStats) -> bool {
    matches!(
        stats,
        PlayerStats::Loaded {
            ship_state: ShipStatsState::Ready,
            ..
        }
    )
}

fn kept_row(before: &Player, next: Player) -> Player {
    let stats = if fullness(&before.stats) > fullness(&next.stats) {
        before.stats.clone()
    } else {
        next.stats
    };
    Player {
        clan_tag: next.clan_tag.or_else(|| before.clan_tag.clone()),
        clan_id: next.clan_id.or(before.clan_id),
        stats,
        ..next
    }
}

fn keep_filled_rows(previous: Option<&Battle>, next: Battle) -> Battle {
    let Some(previous) =
        previous.filter(|previous| previous.id == next.id && previous.region == next.region)
    else {
        return next;
    };
    let earlier: HashMap<&str, &Player> = previous
        .allies
        .players
        .iter()
        .chain(&previous.enemies.players)
        .map(|player| (player.name.as_str(), player))
        .collect();
    let keep = |team: Team| {
        let players = team
            .players
            .into_iter()
            .map(|player| match earlier.get(player.name.as_str()) {
                Some(before) => kept_row(before, player),
                None => player,
            })
            .collect();
        Team::of(players)
    };
    Battle {
        allies: keep(next.allies),
        enemies: keep(next.enemies),
        ..next
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchState {
    Watching,
    FolderMissing,
    Failed,
}

fn needs_reattach(current: &Settings, next: &Settings) -> bool {
    current.install_path != next.install_path
        || current.replays_dir_override != next.replays_dir_override
        || current.effective_application_id() != next.effective_application_id()
}

async fn install_moved(install: &GameInstall) -> bool {
    let root = install.root.clone();
    let source = install.source;
    let fresh = tauri::async_runtime::spawn_blocking(move || install::inspect(&root, source)).await;
    match fresh {
        Ok(Ok(fresh)) => {
            fresh.replays_dir != install.replays_dir
                || fresh.replays_enabled != install.replays_enabled
        }
        _ => false,
    }
}

fn resolve_install(settings: &Settings) -> (Option<GameInstall>, Option<Notice>) {
    let saved = settings
        .install_path
        .as_ref()
        .map(|path| install::inspect(path, InstallSource::Manual));
    match saved {
        Some(Ok(found)) => (Some(found), None),
        Some(Err(error)) => {
            let fallback = install::detect().into_iter().next();
            let tail = if fallback.is_some() {
                " Using the installation found automatically instead."
            } else {
                ""
            };
            let message = format!("The saved game folder can no longer be used ({error}).{tail}");
            (fallback, Some(notice(NoticeLevel::Warning, message)))
        }
        None => (install::detect().into_iter().next(), None),
    }
}

#[derive(Default)]
struct Roster {
    ids_by_name: HashMap<String, u64>,
    accounts: HashMap<u64, AccountRecord>,
    clans: HashMap<u64, ClanBadge>,
}

impl Roster {
    fn account_for(&self, vehicle: &ArenaVehicle) -> Option<&AccountRecord> {
        self.ids_by_name
            .get(&vehicle.name.to_lowercase())
            .and_then(|id| self.accounts.get(id))
    }

    fn source(&self, planned: Option<StatMode>) -> StatSource {
        modes::settled_source(
            planned,
            self.accounts
                .values()
                .filter(|account| account.shares_statistics())
                .map(|account| &account.blocks),
        )
    }

    fn stats_for(
        &self,
        vehicle: &ArenaVehicle,
        ships: &ShipResults,
        expected: Option<&ExpectedValues>,
        mode: StatMode,
        catalog: &ShipCatalog,
    ) -> PlayerStats {
        if vehicle.is_bot() {
            return PlayerStats::Bot;
        }
        let Some(account) = self.account_for(vehicle) else {
            return PlayerStats::NotFound;
        };
        if !account.shares_statistics() {
            return PlayerStats::Hidden {
                account_id: account.account_id,
            };
        }
        let splits = modes::splits(mode);
        let fleet = ships
            .records
            .get(&account.account_id)
            .map(|records| Fleet { records, expected });
        let account_line = |names: &[&str]| {
            modes::line(&account.blocks, names).map(|totals| {
                let detailed = Totals {
                    details: fleet.and_then(|fleet| fleet.details(names)),
                    ..totals
                };
                let rating = fleet.and_then(|fleet| fleet.rating(names));
                splits.recorded(StatLine::from_totals(detailed, rating))
            })
        };
        let ship_line = |names: &[&str]| {
            fleet
                .and_then(|fleet| fleet.ship(vehicle.ship_id, names))
                .map(|line| splits.recorded(line))
        };
        let class = catalog.get(vehicle.ship_id).map(|ship| ship.class);
        let class_line = |names: &[&str]| {
            fleet
                .zip(class)
                .and_then(|(fleet, class)| fleet.class(class, catalog, names))
                .map(|line| splits.recorded(line))
        };
        PlayerStats::Loaded {
            account_id: account.account_id,
            overall: account_line(splits.all)
                .unwrap_or_else(|| splits.recorded(StatLine::from_totals(Totals::default(), None))),
            overall_solo: account_line(splits.solo),
            overall_div2: account_line(splits.div2),
            overall_div3: account_line(splits.div3),
            ship: ship_line(splits.all),
            ship_solo: ship_line(splits.solo),
            ship_div2: ship_line(splits.div2),
            ship_div3: ship_line(splits.div3),
            same_class: class_line(splits.all),
            same_class_solo: class_line(splits.solo),
            ship_state: ships.state_of(account.account_id),
            created_at: account.created_at,
            karma: None,
            community_karma: None,
        }
    }
}

#[derive(Clone, Copy)]
struct Fleet<'a> {
    records: &'a [ShipRecord],
    expected: Option<&'a ExpectedValues>,
}

impl Fleet<'_> {
    fn played(self, names: &[&str]) -> impl Iterator<Item = (u64, Totals)> {
        self.records.iter().filter_map(move |record| {
            modes::line(&record.blocks, names).map(|totals| (record.ship_id, totals))
        })
    }

    fn details(self, names: &[&str]) -> Option<Details> {
        self.played(names)
            .filter_map(|(_, totals)| totals.details)
            .reduce(Details::plus)
    }

    fn rating(self, names: &[&str]) -> Option<f64> {
        let ships: Vec<(u64, Totals)> = self.played(names).collect();
        self.expected
            .and_then(|expected| pr::personal_rating(&ships, expected))
    }

    fn ship(self, ship_id: u64, names: &[&str]) -> Option<StatLine> {
        self.played(names)
            .find(|(own, _)| *own == ship_id)
            .map(|(_, totals)| {
                let rating = self
                    .expected
                    .and_then(|expected| pr::ship_rating(ship_id, totals, expected));
                StatLine::from_totals(totals, rating)
            })
    }

    fn class(self, class: ShipClass, catalog: &ShipCatalog, names: &[&str]) -> Option<StatLine> {
        let ships: Vec<(u64, Totals)> = self
            .played(names)
            .filter(|(ship_id, _)| {
                catalog
                    .get(*ship_id)
                    .is_some_and(|ship| ship.class == class)
            })
            .collect();
        let totals = ships
            .iter()
            .map(|(_, totals)| *totals)
            .reduce(Totals::plus)?;
        let rating = self
            .expected
            .and_then(|expected| pr::personal_rating(&ships, expected));
        Some(StatLine::from_totals(totals, rating))
    }
}

fn shown_account_ids(battle: Option<&Battle>) -> Vec<u64> {
    battle
        .into_iter()
        .flat_map(|battle| battle.allies.players.iter().chain(&battle.enemies.players))
        .filter_map(|player| match player.stats {
            PlayerStats::Loaded { account_id, .. } => Some(account_id),
            _ => None,
        })
        .collect()
}

fn with_karma(
    stats: PlayerStats,
    game: Option<&Scores>,
    community: Option<&Scores>,
) -> PlayerStats {
    let mut shown = stats;
    if let PlayerStats::Loaded {
        account_id,
        karma,
        community_karma,
        ..
    } = &mut shown
    {
        *karma = game.and_then(|scores| scores.of(*account_id));
        *community_karma = community.and_then(|scores| scores.of(*account_id));
    }
    shown
}

#[derive(Default)]
struct ShipResults {
    records: HashMap<u64, Vec<ShipRecord>>,
    failed: HashMap<u64, WgError>,
    incomplete: HashMap<u64, u8>,
}

impl ShipResults {
    fn with(self, account_id: u64, outcome: Result<Vec<ShipRecord>, WgError>) -> ShipResults {
        match outcome {
            Ok(records) => ShipResults {
                records: self
                    .records
                    .into_iter()
                    .chain([(account_id, records)])
                    .collect(),
                failed: self
                    .failed
                    .into_iter()
                    .filter(|(id, _)| *id != account_id)
                    .collect(),
                ..self
            },
            Err(_) if self.records.contains_key(&account_id) => self,
            Err(error @ WgError::Incomplete(_)) => {
                let answers = self
                    .incomplete
                    .get(&account_id)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(1);
                let counted = ShipResults {
                    incomplete: self
                        .incomplete
                        .into_iter()
                        .chain([(account_id, answers)])
                        .collect(),
                    ..self
                };
                if answers > ANSWER_RETRIES {
                    counted.with(account_id, Ok(Vec::new()))
                } else {
                    counted.failing(account_id, error)
                }
            }
            Err(error) => self.failing(account_id, error),
        }
    }

    fn failing(self, account_id: u64, error: WgError) -> ShipResults {
        ShipResults {
            failed: self
                .failed
                .into_iter()
                .chain([(account_id, error)])
                .collect(),
            ..self
        }
    }

    fn ask(&self, account_id: u64, scope: Scope) -> Option<Ask> {
        if self.records.contains_key(&account_id) {
            return None;
        }
        match self.failed.get(&account_id) {
            Some(error) => scope.retries(error).then_some(Ask::Retry),
            None => Some(Ask::First),
        }
    }

    fn standing(&self, account_id: u64) -> Standing {
        if self.records.contains_key(&account_id) {
            Standing::Filled
        } else {
            Standing::of_failure(self.failed.get(&account_id))
        }
    }

    fn state_of(&self, account_id: u64) -> ShipStatsState {
        if self.records.contains_key(&account_id) {
            ShipStatsState::Ready
        } else if self.failed.contains_key(&account_id) {
            ShipStatsState::Unavailable
        } else {
            ShipStatsState::Pending
        }
    }
}

fn rated_against(source: StatSource, expected: Option<&ExpectedValues>) -> Option<&ExpectedValues> {
    expected.filter(|_| source.mode.is_player_versus_player())
}

fn with_clans(battle: Battle, roster: &Roster) -> Battle {
    let tag = |team: Team| {
        let players = team
            .players
            .into_iter()
            .map(|player| {
                let badge = player
                    .stats
                    .account_id()
                    .and_then(|id| roster.clans.get(&id));
                match badge {
                    Some(badge) => Player {
                        clan_tag: Some(badge.tag.clone()),
                        clan_id: Some(badge.id),
                        ..player
                    },
                    None => player,
                }
            })
            .collect();
        Team::of(players)
    };
    Battle {
        allies: tag(battle.allies),
        enemies: tag(battle.enemies),
        ..battle
    }
}

fn with_divisions(battle: Battle, division_of: impl Fn(&str) -> Option<u8>) -> Battle {
    let mark = |team: Team| {
        let players = team
            .players
            .into_iter()
            .map(|player| Player {
                division: division_of(&player.name).or(player.division),
                ..player
            })
            .collect();
        Team::of(players)
    };
    Battle {
        allies: mark(battle.allies),
        enemies: mark(battle.enemies),
        ..battle
    }
}

fn with_found_divisions(battle: Battle, divisions: &Divisions) -> Battle {
    with_divisions(battle, |name| divisions.get(name).copied())
}

fn keep_divisions(previous: Option<&Battle>, next: Battle) -> Battle {
    let known: Divisions = previous
        .filter(|previous| previous.id == next.id)
        .into_iter()
        .flat_map(|previous| {
            previous
                .allies
                .players
                .iter()
                .chain(&previous.enemies.players)
        })
        .filter_map(|player| {
            player
                .division
                .map(|division| (player.name.clone(), division))
        })
        .collect();
    with_found_divisions(next, &known)
}

fn assemble_battle(
    arena: &ArenaInfo,
    region: Option<Region>,
    stat_source: StatSource,
    catalog: &ShipCatalog,
    expected: Option<&ExpectedValues>,
    stats_for: impl Fn(&ArenaVehicle) -> PlayerStats,
) -> Battle {
    let players: Vec<Player> = arena
        .vehicles
        .iter()
        .map(|vehicle| Player {
            name: vehicle.name.clone(),
            relation: vehicle.relation,
            clan_tag: None,
            clan_id: None,
            ship: catalog.get(vehicle.ship_id).cloned(),
            ship_id: vehicle.ship_id,
            expected: expected.and_then(|values| values.for_ship(vehicle.ship_id)),
            division: None,
            stats: stats_for(vehicle),
        })
        .collect();
    let (allies, enemies): (Vec<Player>, Vec<Player>) = players
        .into_iter()
        .partition(|player| player.relation.is_friendly());
    Battle {
        id: arena.fingerprint(),
        region,
        arena: arena.clone(),
        stat_source,
        karma: KarmaState::Off,
        community_karma: KarmaState::Off,
        allies: Team::of(sorted(allies)),
        enemies: Team::of(sorted(enemies)),
    }
}

fn sorted(players: Vec<Player>) -> Vec<Player> {
    let class = |player: &Player| {
        player
            .ship
            .as_ref()
            .map_or(u8::MAX, |ship| ship.class.sort_rank())
    };
    let tier = |player: &Player| player.ship.as_ref().map_or(0, |ship| ship.tier);
    let mut ordered = players;
    ordered.sort_by(|a, b| {
        class(a)
            .cmp(&class(b))
            .then(tier(b).cmp(&tier(a)))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    ordered
}

fn is_version_folder(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.contains('.')
                && name
                    .split('.')
                    .all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit()))
        })
}

fn watch_root(replays_dir: &Path) -> PathBuf {
    replays_dir
        .parent()
        .filter(|_| is_version_folder(replays_dir))
        .unwrap_or(replays_dir)
        .to_path_buf()
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    use super::*;
    use crate::model::{Relation, Ship, ShipClass};
    use crate::wg::client::StatBlocks;

    #[test]
    fn a_blocked_bundled_id_points_to_settings() {
        assert_eq!(
            roster_failure_message(&WgError::ApplicationBlocked, false),
            BUNDLED_ID_BLOCKED
        );
    }

    #[test]
    fn a_blocked_own_id_points_to_a_new_application() {
        assert_eq!(
            roster_failure_message(&WgError::ApplicationBlocked, true),
            OWN_ID_BLOCKED
        );
    }

    #[test]
    fn other_roster_failures_keep_their_own_message() {
        let error = WgError::TimedOut;
        assert_eq!(roster_failure_message(&error, false), error.to_string());
    }

    fn vehicle(name: &str, relation: Relation, ship_id: u64) -> ArenaVehicle {
        ArenaVehicle {
            player_id: 1,
            name: name.into(),
            relation,
            ship_id,
        }
    }

    #[test]
    fn a_ship_list_that_fell_short_is_kept_but_not_the_versions_and_rests_ten_minutes() {
        let start = Instant::now();
        let ships = || vec![ship(1, 10, ShipClass::Destroyer)];
        let loaded = |list| CatalogCache::after_load(list, "15.11", start);
        for (case, cache, version, fell_short) in [
            (
                "fresh",
                loaded(ShipCatalog::from_ships(ships())),
                Some("15.11"),
                false,
            ),
            (
                "stale",
                loaded(ShipCatalog::stale_copy(ships())),
                None,
                true,
            ),
            (
                "failed",
                loaded(ShipCatalog::from_ships(ships())).after_failure(start),
                Some("15.11"),
                true,
            ),
        ] {
            assert_eq!(cache.game_version.as_deref(), version, "{case}");
            assert_eq!(cache.ships.len(), 1, "{case}");
            let soon = start + Duration::from_secs(60);
            assert_eq!(cache.fell_short_lately(soon), fell_short, "{case}");
            let later = start + Duration::from_secs(11 * 60);
            assert!(!cache.fell_short_lately(later), "{case}");
        }
    }

    fn arena(vehicles: Vec<ArenaVehicle>) -> ArenaInfo {
        ArenaInfo {
            started_at: "2026-11-23T19:00:00".into(),
            map_id: Some(1),
            map_name: "spaces/38_Canada".into(),
            map_display_name: "38_Canada".into(),
            match_group: "pvp".into(),
            game_type: "RandomBattle".into(),
            scenario: "Domination".into(),
            players_per_team: 12,
            player_name: "Me".into(),
            player_vehicle: "PASB001".into(),
            client_version: "15,10,0,13533378".into(),
            vehicles,
            folder: None,
        }
    }

    fn ship(id: u64, tier: u8, class: ShipClass) -> Ship {
        Ship {
            id,
            name: format!("Ship {id}"),
            tier,
            class,
            nation: "usa".into(),
            is_premium: false,
            is_special: false,
        }
    }

    fn badge(id: u64, tag: &str) -> ClanBadge {
        ClanBadge {
            id,
            tag: tag.to_owned(),
        }
    }

    fn pvp_only(totals: Totals) -> StatBlocks {
        with_block(StatBlocks::default(), "pvp", totals)
    }

    fn with_block(blocks: StatBlocks, name: &str, totals: Totals) -> StatBlocks {
        blocks
            .into_iter()
            .chain([(name.to_owned(), totals)])
            .collect()
    }

    fn empty_roster() -> Roster {
        Roster {
            ids_by_name: HashMap::new(),
            accounts: HashMap::new(),
            clans: HashMap::new(),
        }
    }

    #[test]
    fn players_split_into_teams_with_me_among_allies() {
        let battle = assemble_battle(
            &arena(vec![
                vehicle("Me", Relation::Me, 1),
                vehicle("Friend", Relation::Ally, 2),
                vehicle("Foe", Relation::Enemy, 3),
            ]),
            Some(Region::Eu),
            StatSource::RANDOM,
            &ShipCatalog::default(),
            None,
            |_| PlayerStats::Pending,
        );
        let ally_names: Vec<&str> = battle
            .allies
            .players
            .iter()
            .map(|player| player.name.as_str())
            .collect();
        assert_eq!(ally_names, ["Friend", "Me"]);
        assert_eq!(battle.enemies.players.len(), 1);
    }

    #[test]
    fn players_sort_by_class_then_higher_tier_first() {
        let catalog = ShipCatalog::from_ships(vec![
            ship(1, 10, ShipClass::Destroyer),
            ship(2, 8, ShipClass::Battleship),
            ship(3, 10, ShipClass::Battleship),
            ship(4, 10, ShipClass::AirCarrier),
        ]);
        let battle = assemble_battle(
            &arena(vec![
                vehicle("dd", Relation::Ally, 1),
                vehicle("bb8", Relation::Ally, 2),
                vehicle("bb10", Relation::Ally, 3),
                vehicle("cv", Relation::Ally, 4),
            ]),
            None,
            StatSource::RANDOM,
            &catalog,
            None,
            |_| PlayerStats::Pending,
        );
        let order: Vec<&str> = battle
            .allies
            .players
            .iter()
            .map(|player| player.name.as_str())
            .collect();
        assert_eq!(order, ["cv", "bb10", "bb8", "dd"]);
    }

    #[test]
    fn a_hidden_profile_never_shows_stats() {
        let roster = Roster {
            ids_by_name: HashMap::from([("shy".to_string(), 7)]),
            accounts: HashMap::from([(
                7,
                AccountRecord {
                    account_id: 7,
                    hidden: true,
                    created_at: None,
                    blocks: pvp_only(Totals {
                        battles: 10,
                        ..Totals::default()
                    }),
                },
            )]),
            clans: HashMap::new(),
        };
        let stats = roster.stats_for(
            &vehicle("Shy", Relation::Enemy, 1),
            &ShipResults::default(),
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        assert_eq!(stats, PlayerStats::Hidden { account_id: 7 });
    }

    #[test]
    fn a_name_wargaming_does_not_know_is_reported_as_not_found() {
        let stats = empty_roster().stats_for(
            &vehicle("Ghost", Relation::Ally, 1),
            &ShipResults::default(),
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        assert_eq!(stats, PlayerStats::NotFound);
    }

    #[test]
    fn bots_are_never_looked_up() {
        let colon_bot = ArenaVehicle {
            player_id: 0,
            name: ":IDS_OP_BOT".into(),
            relation: Relation::Enemy,
            ship_id: 1,
        };
        let operations_bot = vehicle("IDS_OP_02_02_BOT_01_1", Relation::Ally, 1);
        for bot in [colon_bot, operations_bot] {
            assert_eq!(
                empty_roster().stats_for(
                    &bot,
                    &ShipResults::default(),
                    None,
                    StatMode::Operations,
                    &ShipCatalog::default()
                ),
                PlayerStats::Bot,
                "{}",
                bot.name
            );
        }
    }

    #[test]
    fn clan_tags_attach_by_account() {
        let roster = Roster {
            ids_by_name: HashMap::new(),
            accounts: HashMap::new(),
            clans: HashMap::from([(9, badge(1_000, "NEST"))]),
        };
        let battle = assemble_battle(
            &arena(vec![vehicle("Tagged", Relation::Ally, 1)]),
            None,
            StatSource::RANDOM,
            &ShipCatalog::default(),
            None,
            |_| PlayerStats::Hidden { account_id: 9 },
        );
        let tagged = with_clans(battle, &roster);
        assert_eq!(tagged.allies.players[0].clan_tag.as_deref(), Some("NEST"));
    }

    #[test]
    fn the_ship_log_follows_the_players_own_ship_and_counts_only_battles_wargaming_records() {
        let fought = arena(vec![
            vehicle("Other", Relation::Ally, 2),
            vehicle("Seen", Relation::Me, 7),
        ]);
        let ranked = sortie_of(&fought, Some(StatMode::Ranked)).unwrap();
        assert_eq!(
            (ranked.player_name.as_str(), ranked.ship_id, ranked.mode),
            ("Seen", 7, StatMode::Ranked)
        );
        assert_eq!(ranked.battle_id, fought.fingerprint());
        assert!(ranked.counted);

        let brawl = sortie_of(&fought, None).unwrap();
        assert_eq!(brawl.mode, StatMode::Random);
        assert!(!brawl.counted);

        let watched = arena(vec![vehicle("Other", Relation::Ally, 2)]);
        assert!(sortie_of(&watched, Some(StatMode::Random)).is_none());
    }

    #[test]
    fn versioned_replays_folders_are_watched_from_their_parent() {
        let base = Path::new("C:/Games/World_of_Warships/replays");
        assert_eq!(watch_root(&base.join("15.10.0.0")), base);
        assert_eq!(watch_root(base), base);
        assert_eq!(
            watch_root(Path::new("D:/my.replays")),
            Path::new("D:/my.replays")
        );
        assert_eq!(
            watch_root(Path::new("D:/replays/15..0")),
            Path::new("D:/replays/15..0")
        );
    }

    fn visible_roster() -> Roster {
        Roster {
            ids_by_name: HashMap::from([("seen".to_string(), 5)]),
            accounts: HashMap::from([(
                5,
                AccountRecord {
                    account_id: 5,
                    hidden: false,
                    created_at: None,
                    blocks: pvp_only(Totals {
                        battles: 10,
                        wins: 6,
                        ..Totals::default()
                    }),
                },
            )]),
            clans: HashMap::new(),
        }
    }

    fn ship_state_of(stats: PlayerStats) -> Option<ShipStatsState> {
        match stats {
            PlayerStats::Loaded { ship_state, .. } => Some(ship_state),
            _ => None,
        }
    }

    #[test]
    fn ship_stats_are_pending_until_they_are_fetched() {
        let stats = visible_roster().stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &ShipResults::default(),
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        assert_eq!(ship_state_of(stats), Some(ShipStatsState::Pending));
    }

    #[test]
    fn a_failed_ship_stats_request_is_unavailable_not_empty() {
        let fetched = ShipResults::default().with(5, Err(WgError::TimedOut));
        let stats = visible_roster().stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        assert_eq!(ship_state_of(stats), Some(ShipStatsState::Unavailable));
    }

    #[test]
    fn a_player_without_battles_in_the_ship_is_ready_with_no_ship_line() {
        let other_ship = ShipRecord {
            ship_id: 2,
            blocks: pvp_only(Totals {
                battles: 3,
                ..Totals::default()
            }),
        };
        let fetched = ShipResults::default().with(5, Ok(vec![other_ship]));
        let stats = visible_roster().stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        assert!(matches!(
            stats,
            PlayerStats::Loaded {
                ship: None,
                ship_state: ShipStatsState::Ready,
                ..
            }
        ));
    }

    #[test]
    fn division_lines_come_from_the_account_and_the_ship_in_battle() {
        let base = visible_roster();
        let base_account = base.accounts[&5].clone();
        let account = AccountRecord {
            blocks: with_block(
                base_account.blocks.clone(),
                "pvp_div2",
                Totals {
                    battles: 4,
                    wins: 3,
                    ..Totals::default()
                },
            ),
            ..base_account
        };
        let roster = Roster {
            accounts: HashMap::from([(5, account)]),
            ..base
        };
        let in_battle = ShipRecord {
            ship_id: 1,
            blocks: with_block(
                pvp_only(Totals {
                    battles: 9,
                    wins: 5,
                    ..Totals::default()
                }),
                "pvp_div3",
                Totals {
                    battles: 2,
                    wins: 2,
                    ..Totals::default()
                },
            ),
        };
        let fetched = ShipResults::default().with(5, Ok(vec![in_battle]));
        let stats = roster.stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        let PlayerStats::Loaded {
            overall_div2,
            overall_div3,
            ship_div2,
            ship_div3,
            ..
        } = stats
        else {
            panic!("expected loaded stats");
        };
        assert_eq!(overall_div2.map(|line| line.battles), Some(4));
        assert_eq!(overall_div3, None);
        assert_eq!(ship_div2, None);
        assert_eq!(ship_div3.map(|line| line.battles), Some(2));
    }

    fn spotted(battles: u64, wins: u64, spotting: u64) -> Totals {
        Totals {
            battles,
            wins,
            details: Some(Details {
                spotting,
                ..Details::default()
            }),
            ..Totals::default()
        }
    }

    #[test]
    fn same_class_and_account_details_add_up_the_players_ships() {
        let catalog = ShipCatalog::from_ships(vec![
            ship(1, 10, ShipClass::Destroyer),
            ship(2, 8, ShipClass::Destroyer),
            ship(3, 9, ShipClass::Cruiser),
        ]);
        let record = |ship_id, totals| ShipRecord {
            ship_id,
            blocks: pvp_only(totals),
        };
        let fetched = ShipResults::default().with(
            5,
            Ok(vec![
                record(1, spotted(2, 1, 10_000)),
                record(2, spotted(3, 1, 20_000)),
                record(3, spotted(5, 4, 70_000)),
            ]),
        );
        let stats = visible_roster().stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Random,
            &catalog,
        );
        let PlayerStats::Loaded {
            overall,
            ship,
            same_class,
            same_class_solo,
            ..
        } = stats
        else {
            panic!("expected loaded stats");
        };
        let spotting = |line: StatLine| line.detail.and_then(|detail| detail.avg_spotting);
        assert_eq!(ship.map(|line| line.battles), Some(2));
        assert_eq!(
            same_class.map(|line| (line.battles, line.wins, spotting(line))),
            Some((5, 2, Some(6_000.0)))
        );
        assert_eq!(same_class_solo, None);
        assert_eq!(overall.battles, 10);
        assert_eq!(spotting(overall), Some(10_000.0));
    }

    #[tokio::test]
    async fn a_redirect_to_another_site_is_not_followed() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for (path, stream) in ["/moved", "http://localhost/"]
                .into_iter()
                .zip(listener.incoming())
            {
                let mut stream = stream.unwrap();
                let _ = stream.read(&mut [0; 4096]);
                let _ = write!(
                    stream,
                    "HTTP/1.1 302 Found\r\nlocation: {path}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"
                );
            }
        });
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(redirects_within_one_site())
            .build()
            .unwrap();
        let answer = http
            .get(format!("http://127.0.0.1:{port}/"))
            .send()
            .await
            .unwrap();
        assert_eq!(
            (answer.status().as_u16(), answer.url().path()),
            (302, "/moved")
        );
    }

    #[test]
    fn karma_is_asked_once_a_player_and_again_only_after_a_failure() {
        let players = BTreeSet::from([1, 2, 3, 4]);
        let scores = Scores(HashMap::from([
            (1, Score::Asked),
            (2, Score::Answered(None)),
            (3, Score::Failed),
        ]));
        assert_eq!(scores.due(&players, Scope::Automatic), [4]);
        assert_eq!(scores.due(&players, Scope::Refresh), [3, 4]);
    }

    #[test]
    fn karma_says_how_far_it_got() {
        let state = |scores: &[Score], wanted, finding_players| {
            Scores((1..).zip(scores.iter().copied()).collect()).state(wanted, finding_players)
        };
        let answered = Score::Answered(Some(4));
        let cases = [
            (vec![Score::Asked], false, true, KarmaState::Off),
            (vec![], true, true, KarmaState::Pending),
            (vec![], true, false, KarmaState::Unavailable),
            (vec![Score::Asked], true, false, KarmaState::Pending),
            (
                vec![answered, Score::Asked],
                true,
                false,
                KarmaState::Pending,
            ),
            (vec![answered, Score::Failed], true, true, KarmaState::Ready),
            (vec![Score::Failed], true, true, KarmaState::Unavailable),
        ];
        for (scores, wanted, finding_players, expected) in cases {
            assert_eq!(
                state(&scores, wanted, finding_players),
                expected,
                "{scores:?}, wanted {wanted}, finding players {finding_players}"
            );
        }
    }

    #[test]
    fn each_karma_shows_its_own_scores_and_never_the_other() {
        let stats = visible_roster().stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &ShipResults::default(),
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        let answered = |score| Scores(HashMap::from([(5, Score::Answered(Some(score)))]));
        let (game, votes) = (answered(234), answered(-2));
        let shown = |game, community| match with_karma(stats.clone(), game, community) {
            PlayerStats::Loaded {
                karma,
                community_karma,
                ..
            } => (karma, community_karma),
            _ => (None, None),
        };
        assert_eq!(shown(Some(&game), Some(&votes)), (Some(234), Some(-2)));
        assert_eq!(shown(Some(&game), None), (Some(234), None));
        assert_eq!(shown(None, Some(&votes)), (None, Some(-2)));
        assert_eq!(shown(Some(&Scores::default()), None), (None, None));
    }

    fn roster_with_blocks(blocks: StatBlocks) -> Roster {
        let base = visible_roster();
        let account = AccountRecord {
            blocks,
            ..base.accounts[&5].clone()
        };
        Roster {
            accounts: HashMap::from([(5, account)]),
            ..base
        }
    }

    fn battles(battles: u64, wins: u64) -> Totals {
        Totals {
            battles,
            wins,
            ..Totals::default()
        }
    }

    #[test]
    fn a_coop_battle_reads_every_line_from_coop_blocks() {
        let roster = roster_with_blocks(with_block(
            with_block(pvp_only(battles(900, 470)), "pve", battles(30, 27)),
            "pve_solo",
            battles(12, 11),
        ));
        let in_battle = ShipRecord {
            ship_id: 1,
            blocks: with_block(pvp_only(battles(80, 40)), "pve", battles(6, 6)),
        };
        let fetched = ShipResults::default().with(5, Ok(vec![in_battle]));
        let stats = roster.stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Coop,
            &ShipCatalog::default(),
        );
        let PlayerStats::Loaded {
            overall,
            overall_solo,
            overall_div2,
            ship,
            ..
        } = stats
        else {
            panic!("expected loaded stats");
        };
        assert_eq!((overall.battles, overall.wins), (30, 27));
        assert_eq!(overall_solo.map(|line| line.battles), Some(12));
        assert_eq!(overall_div2, None);
        assert_eq!(ship.map(|line| line.battles), Some(6));
    }

    #[test]
    fn an_operation_shows_no_damage_or_frags_because_the_game_records_none() {
        let with_damage = Totals {
            damage: 400_000,
            frags: 20,
            ..battles(9, 7)
        };
        let roster = roster_with_blocks(with_block(
            pvp_only(battles(900, 470)),
            "oper_div_hard",
            with_damage,
        ));
        let in_battle = ShipRecord {
            ship_id: 1,
            blocks: with_block(pvp_only(battles(80, 40)), "oper_solo", battles(5, 4)),
        };
        let fetched = ShipResults::default().with(5, Ok(vec![in_battle]));
        let stats = roster.stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Operations,
            &ShipCatalog::default(),
        );
        let PlayerStats::Loaded { overall, ship, .. } = stats else {
            panic!("expected loaded stats");
        };
        let ship = ship.expect("ship line");
        assert_eq!((overall.battles, ship.battles), (9, 5));
        assert!(overall.win_rate.is_some());
        assert_eq!((overall.avg_damage, overall.avg_frags), (None, None));
        assert_eq!((ship.avg_damage, ship.avg_frags), (None, None));
    }

    #[test]
    fn a_player_new_to_the_mode_shows_no_battles_rather_than_random_ones() {
        let roster = roster_with_blocks(pvp_only(battles(900, 470)));
        let in_battle = ShipRecord {
            ship_id: 1,
            blocks: pvp_only(battles(80, 40)),
        };
        let fetched = ShipResults::default().with(5, Ok(vec![in_battle]));
        let stats = roster.stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &fetched,
            None,
            StatMode::Coop,
            &ShipCatalog::default(),
        );
        assert!(matches!(
            stats,
            PlayerStats::Loaded {
                overall: StatLine { battles: 0, .. },
                ship: None,
                ship_state: ShipStatsState::Ready,
                ..
            }
        ));
    }

    #[test]
    fn the_roster_settles_the_source_from_visible_players_only() {
        let base = roster_with_blocks(pvp_only(battles(900, 470)));
        let hidden = AccountRecord {
            account_id: 6,
            hidden: true,
            created_at: None,
            blocks: with_block(pvp_only(battles(50, 20)), "pve", battles(40, 30)),
        };
        let roster = Roster {
            accounts: base.accounts.into_iter().chain([(6, hidden)]).collect(),
            ..base
        };
        assert_eq!(
            roster.source(Some(StatMode::Coop)),
            StatSource::random_instead()
        );
        let played = roster_with_blocks(with_block(pvp_only(battles(9, 4)), "pve", battles(1, 1)));
        assert_eq!(
            played.source(Some(StatMode::Coop)),
            StatSource::of(StatMode::Coop)
        );
    }

    #[test]
    fn only_player_versus_player_statistics_are_rated() {
        let expected = ExpectedValues {
            ships: HashMap::new(),
        };
        assert!(rated_against(StatSource::RANDOM, Some(&expected)).is_some());
        assert!(rated_against(StatSource::of(StatMode::Ranked), Some(&expected)).is_some());
        assert!(rated_against(StatSource::random_instead(), Some(&expected)).is_some());
        assert!(rated_against(StatSource::of(StatMode::Coop), Some(&expected)).is_none());
        assert!(rated_against(StatSource::of(StatMode::Operations), Some(&expected)).is_none());
    }

    fn divisions_by_name(battle: &Battle) -> Vec<(String, Option<u8>)> {
        battle
            .allies
            .players
            .iter()
            .chain(&battle.enemies.players)
            .map(|player| (player.name.clone(), player.division))
            .collect()
    }

    fn loaded_battle(arena: &ArenaInfo) -> Battle {
        assemble_battle(
            arena,
            None,
            StatSource::RANDOM,
            &ShipCatalog::default(),
            None,
            |vehicle| {
                visible_roster().stats_for(
                    vehicle,
                    &ShipResults::default(),
                    None,
                    StatMode::Random,
                    &ShipCatalog::default(),
                )
            },
        )
    }

    fn failed_battle(arena: &ArenaInfo) -> Battle {
        assemble_battle(
            arena,
            None,
            StatSource::RANDOM,
            &ShipCatalog::default(),
            None,
            |_| PlayerStats::Failed {
                reason: "offline".into(),
            },
        )
    }

    #[test]
    fn reloading_a_battle_that_shows_stats_is_told_apart() {
        let shown = loaded_battle(&arena(vec![vehicle("Seen", Relation::Ally, 1)]));
        assert!(shows_loaded_stats(Some(&shown), &shown.id));
    }

    #[test]
    fn a_new_battle_or_one_without_stats_is_not_a_reload() {
        let first = arena(vec![vehicle("Seen", Relation::Ally, 1)]);
        let next = ArenaInfo {
            started_at: "2026-11-23T19:30:00".into(),
            ..first.clone()
        };
        let loaded = loaded_battle(&first);
        let failed = failed_battle(&first);
        assert!(!shows_loaded_stats(None, &loaded.id));
        assert!(!shows_loaded_stats(Some(&loaded), &next.fingerprint()));
        assert!(!shows_loaded_stats(Some(&failed), &failed.id));
    }

    fn stats_of(battle: &Battle) -> Vec<PlayerStats> {
        battle
            .allies
            .players
            .iter()
            .chain(&battle.enemies.players)
            .map(|player| player.stats.clone())
            .collect()
    }

    fn ready_battle(arena: &ArenaInfo, battles: u64) -> Battle {
        let base = visible_roster();
        let account = AccountRecord {
            blocks: pvp_only(Totals {
                battles,
                ..Totals::default()
            }),
            ..base.accounts[&5].clone()
        };
        let roster = Roster {
            accounts: HashMap::from([(5, account)]),
            ..base
        };
        let ships = ShipResults::default().with(5, Ok(Vec::new()));
        assemble_battle(
            arena,
            None,
            StatSource::RANDOM,
            &ShipCatalog::default(),
            None,
            |vehicle| {
                roster.stats_for(
                    vehicle,
                    &ships,
                    None,
                    StatMode::Random,
                    &ShipCatalog::default(),
                )
            },
        )
    }

    #[test]
    fn a_filled_row_never_turns_back_into_an_empty_one() {
        let battle_arena = arena(vec![vehicle("Seen", Relation::Ally, 1)]);
        let shown = loaded_battle(&battle_arena);
        let kept = keep_filled_rows(Some(&shown), failed_battle(&battle_arena));
        assert_eq!(stats_of(&kept), stats_of(&shown));
        let pending = keep_filled_rows(Some(&shown), pending_battle(&battle_arena));
        assert_eq!(stats_of(&pending), stats_of(&shown));
    }

    #[test]
    fn ship_statistics_already_shown_survive_a_row_still_waiting_for_them() {
        let battle_arena = arena(vec![vehicle("Seen", Relation::Ally, 1)]);
        let ready = ready_battle(&battle_arena, 10);
        let kept = keep_filled_rows(Some(&ready), loaded_battle(&battle_arena));
        assert_eq!(stats_of(&kept), stats_of(&ready));
    }

    #[test]
    fn a_newer_filled_row_replaces_the_one_shown_before() {
        let battle_arena = arena(vec![vehicle("Seen", Relation::Ally, 1)]);
        let earlier = ready_battle(&battle_arena, 10);
        let fresh = ready_battle(&battle_arena, 11);
        let shown = keep_filled_rows(Some(&earlier), fresh.clone());
        assert_eq!(stats_of(&shown), stats_of(&fresh));
        let filled = keep_filled_rows(Some(&failed_battle(&battle_arena)), fresh.clone());
        assert_eq!(stats_of(&filled), stats_of(&fresh));
    }

    #[test]
    fn rows_are_never_kept_from_another_battle_or_server() {
        let battle_arena = arena(vec![vehicle("Seen", Relation::Ally, 1)]);
        let next_arena = ArenaInfo {
            started_at: "2026-11-23T19:30:00".into(),
            ..battle_arena.clone()
        };
        let shown = loaded_battle(&battle_arena);
        let next_battle = failed_battle(&next_arena);
        assert_eq!(
            stats_of(&keep_filled_rows(Some(&shown), next_battle.clone())),
            stats_of(&next_battle)
        );
        let other_server = Battle {
            region: Some(Region::Na),
            ..failed_battle(&battle_arena)
        };
        assert_eq!(
            stats_of(&keep_filled_rows(Some(&shown), other_server.clone())),
            stats_of(&other_server)
        );
    }

    #[test]
    fn a_clan_tag_already_shown_stays_until_the_new_one_arrives() {
        let battle_arena = arena(vec![vehicle("Seen", Relation::Ally, 1)]);
        let tagged = with_clans(
            loaded_battle(&battle_arena),
            &Roster {
                clans: HashMap::from([(5, badge(1_000, "NEST"))]),
                ..visible_roster()
            },
        );
        let kept = keep_filled_rows(Some(&tagged), failed_battle(&battle_arena));
        assert_eq!(kept.allies.players[0].clan_tag.as_deref(), Some("NEST"));
    }

    #[test]
    fn a_failed_reload_says_the_statistics_are_from_before_it() {
        let timed_out = WgError::TimedOut.to_string();
        assert_eq!(
            roster_failure_notice(true, &timed_out).message,
            "Could not reach Wargaming: the request timed out. The statistics shown are from before the refresh."
        );
        assert_eq!(
            roster_failure_notice(true, OWN_ID_BLOCKED).message,
            format!("{OWN_ID_BLOCKED} {FROM_BEFORE_THE_REFRESH}")
        );
        assert_eq!(roster_failure_notice(false, &timed_out).message, timed_out);
    }

    #[test]
    fn a_player_stays_pending_while_other_players_ship_stats_arrive() {
        let others_done = ShipResults::default()
            .with(6, Ok(Vec::new()))
            .with(7, Err(WgError::TimedOut));
        let stats = visible_roster().stats_for(
            &vehicle("Seen", Relation::Ally, 1),
            &others_done,
            None,
            StatMode::Random,
            &ShipCatalog::default(),
        );
        assert_eq!(ship_state_of(stats), Some(ShipStatsState::Pending));
    }

    fn settled_progress() -> Progress {
        Progress {
            first_pass_done: true,
            ..Progress::default()
        }
    }

    #[test]
    fn refresh_waits_while_the_first_pass_or_another_refresh_runs() {
        assert_eq!(refresh_plan(&Progress::default(), true), RefreshPlan::Wait);
        let refreshing = Progress {
            refreshing: true,
            ..settled_progress()
        };
        assert_eq!(refresh_plan(&refreshing, true), RefreshPlan::Wait);
    }

    #[test]
    fn refresh_fills_only_the_gaps_once_the_roster_has_loaded() {
        assert_eq!(
            refresh_plan(&settled_progress(), true),
            RefreshPlan::FillGaps
        );
    }

    #[test]
    fn refresh_reloads_the_battle_when_the_roster_never_loaded_or_the_server_changed() {
        let unreachable = Progress {
            answers: Answers::default().with_names(&["Seen".to_owned()], Err(WgError::TimedOut)),
            ..settled_progress()
        };
        assert_eq!(refresh_plan(&unreachable, true), RefreshPlan::Reload);
        assert_eq!(
            refresh_plan(&settled_progress(), false),
            RefreshPlan::Reload
        );
    }

    fn seen_only() -> Vec<String> {
        vec!["Seen".to_owned()]
    }

    fn ship_statistics_failed() -> Answers {
        Answers::default()
            .with_names(&seen_only(), Ok(HashMap::from([("Seen".to_owned(), 5)])))
            .with_accounts(&[5], Ok(visible_roster().accounts))
            .with_clans(&[5], Ok(HashMap::new()))
            .with_ship_stats(5, Err(WgError::TimedOut))
    }

    fn refresh_ships(answers: &Answers, budget: Budget) -> Claim<u64> {
        heal::claim_each(answers.ships_wanted(Scope::Refresh), Scope::Refresh, budget)
    }

    #[test]
    fn a_refresh_spends_the_budget_so_healing_stops_yet_the_refresh_still_asks() {
        let nearly_spent = Progress {
            answers: ship_statistics_failed(),
            budget: Budget::for_players(1).spending(3),
            ..settled_progress()
        };
        assert!(
            nearly_spent
                .answers
                .has_automatic_work(&seen_only(), nearly_spent.budget)
        );
        let (refreshed, asked) = nearly_spent.claiming(true, refresh_ships);
        assert_eq!(asked, [5]);
        assert_eq!(refreshed.budget.left(), 0);
        assert!(
            !refreshed
                .answers
                .has_automatic_work(&seen_only(), refreshed.budget)
        );
        let (_, asked_again) = refreshed.claiming(true, refresh_ships);
        assert_eq!(asked_again, [5]);
    }

    #[test]
    fn a_replaced_load_claims_nothing_and_spends_nothing() {
        let progress = Progress {
            answers: ship_statistics_failed(),
            budget: Budget::for_players(1),
            ..settled_progress()
        };
        let (after, asked) = progress.claiming(false, refresh_ships);
        assert!(asked.is_empty());
        assert_eq!(after.budget, Budget::for_players(1));
        assert_eq!(after.tally, Tally::default());
    }

    #[test]
    fn accounts_that_hide_their_statistics_lower_the_budget_and_nothing_raises_it() {
        let players = vec!["Seen".to_owned(), "Shy".to_owned()];
        let shy = AccountRecord {
            account_id: 6,
            hidden: true,
            created_at: None,
            blocks: pvp_only(battles(10, 5)),
        };
        let accounts: HashMap<u64, AccountRecord> = visible_roster()
            .accounts
            .into_iter()
            .chain([(6, shy)])
            .collect();
        let named = Progress {
            budget: Budget::for_players(2),
            ..Progress::default()
        }
        .answering(&players, None, |answers| {
            answers.with_names(
                &players,
                Ok(HashMap::from([("Seen".into(), 5), ("Shy".into(), 6)])),
            )
        });
        assert_eq!(named.budget.left(), 5);
        let known = named.answering(&players, None, |answers| {
            answers.with_accounts(&[5, 6], Ok(accounts.clone()))
        });
        assert_eq!(known.budget.left(), 4);
        let never_raised = Progress {
            budget: Budget::for_players(0),
            ..Progress::default()
        }
        .answering(&players, None, |answers| {
            answers.with_accounts(&[5, 6], Ok(accounts))
        });
        assert_eq!(never_raised.budget.left(), 0);
    }

    #[test]
    fn the_phase_stays_loading_while_the_first_pass_or_a_refresh_runs_even_after_the_battle_ends() {
        assert_eq!(shown_phase(&Progress::default(), false), Phase::Loading);
        assert_eq!(shown_phase(&Progress::default(), true), Phase::Loading);
        let refreshing = Progress {
            refreshing: true,
            ..settled_progress()
        };
        assert_eq!(shown_phase(&refreshing, false), Phase::Loading);
    }

    #[test]
    fn a_settled_load_shows_the_battle_while_live_and_waits_once_it_ends() {
        assert_eq!(shown_phase(&settled_progress(), true), Phase::InBattle);
        assert_eq!(shown_phase(&settled_progress(), false), Phase::Waiting);
    }

    #[test]
    fn a_battle_already_summarised_is_not_summarised_again() {
        assert!(summary_due(None, "battle"));
        assert!(!summary_due(Some("battle"), "battle"));
        assert!(summary_due(Some("battle"), "next battle"));
    }

    #[test]
    fn incomplete_ship_statistics_show_as_unavailable_until_they_settle() {
        let incomplete = || WgError::Incomplete("no ship statistics for account 5".into());
        let once = ShipResults::default().with(5, Err(incomplete()));
        let seen = vehicle("Seen", Relation::Ally, 1);
        assert_eq!(
            ship_state_of(visible_roster().stats_for(
                &seen,
                &once,
                None,
                StatMode::Random,
                &ShipCatalog::default()
            )),
            Some(ShipStatsState::Unavailable)
        );
        let settled = once.with(5, Err(incomplete())).with(5, Err(incomplete()));
        assert_eq!(
            ship_state_of(visible_roster().stats_for(
                &seen,
                &settled,
                None,
                StatMode::Random,
                &ShipCatalog::default()
            )),
            Some(ShipStatsState::Ready)
        );
    }

    fn pending_battle(arena: &ArenaInfo) -> Battle {
        assemble_battle(
            arena,
            None,
            StatSource::RANDOM,
            &ShipCatalog::default(),
            None,
            |_| PlayerStats::Pending,
        )
    }

    #[test]
    fn found_divisions_survive_a_later_assembly_of_the_same_battle() {
        let battle_arena = arena(vec![
            vehicle("Me", Relation::Me, 1),
            vehicle("Mate", Relation::Ally, 2),
            vehicle("Foe", Relation::Enemy, 3),
        ]);
        let found: Divisions = [("Me".to_string(), 1), ("Mate".to_string(), 1)]
            .into_iter()
            .collect();
        let shown = with_found_divisions(pending_battle(&battle_arena), &found);
        let reassembled = keep_divisions(Some(&shown), pending_battle(&battle_arena));
        assert_eq!(
            divisions_by_name(&reassembled),
            vec![
                ("Mate".to_string(), Some(1)),
                ("Me".to_string(), Some(1)),
                ("Foe".to_string(), None),
            ]
        );
    }

    #[test]
    fn divisions_never_carry_into_another_battle() {
        let first = arena(vec![
            vehicle("Me", Relation::Me, 1),
            vehicle("Mate", Relation::Ally, 2),
        ]);
        let next = ArenaInfo {
            started_at: "2026-11-23T19:30:00".into(),
            ..first.clone()
        };
        let found: Divisions = [("Me".to_string(), 1), ("Mate".to_string(), 1)]
            .into_iter()
            .collect();
        let shown = with_found_divisions(pending_battle(&first), &found);
        let following = keep_divisions(Some(&shown), pending_battle(&next));
        assert!(
            divisions_by_name(&following)
                .iter()
                .all(|(_, division)| division.is_none())
        );
    }

    #[test]
    fn saving_display_settings_keeps_the_battle() {
        let current = Settings::default();
        let display_only = Settings {
            theme: crate::settings::Theme::Light,
            always_on_top: true,
            solo_stats: true,
            region_override: Some(Region::Na),
            ..Settings::default()
        };
        assert!(!needs_reattach(&current, &display_only));
    }

    #[test]
    fn changing_the_game_folder_replays_folder_or_application_id_reattaches() {
        let current = Settings::default();
        let folder = Settings {
            install_path: Some(PathBuf::from("D:/Games/World_of_Warships")),
            ..Settings::default()
        };
        let replays = Settings {
            replays_dir_override: Some(PathBuf::from("D:/replays")),
            ..Settings::default()
        };
        let application_id = Settings {
            application_id: Some("0123456789abcdef0123456789abcdef".into()),
            ..Settings::default()
        };
        assert!(needs_reattach(&current, &folder));
        assert!(needs_reattach(&current, &replays));
        assert!(needs_reattach(&current, &application_id));
    }

    #[test]
    fn expected_values_are_reused_for_a_day_and_retried_ten_minutes_after_a_failure() {
        let start = Instant::now();
        let loaded = ExpectedCache::Loaded {
            values: ExpectedValues {
                ships: HashMap::new(),
            },
            at: start,
        };
        let failed = ExpectedCache::Failed { at: start };
        let hour = Duration::from_secs(60 * 60);

        assert_eq!(
            expected_plan(&ExpectedCache::Empty, start),
            ExpectedPlan::Download
        );
        assert_eq!(expected_plan(&loaded, start + hour), ExpectedPlan::Reuse);
        assert_eq!(
            expected_plan(&loaded, start + 25 * hour),
            ExpectedPlan::Download
        );
        assert_eq!(
            expected_plan(&failed, start + Duration::from_secs(60)),
            ExpectedPlan::SkipAfterFailure
        );
        assert_eq!(expected_plan(&failed, start + hour), ExpectedPlan::Download);
    }
}
