use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::future::Future;
use std::io::Read;
use std::iter;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::Duration;

use tokio::sync::{Mutex, oneshot, watch};
use wows_replays::ReplayFile;
use wows_replays::analyzer::arena_scan::scan_arena_state;
use wows_replays::packet2::{PacketType, Parser};
use wowsunpack::data::Version;
use wowsunpack::data::ship_config::parse_ship_config_value;
use wowsunpack::game_types::GameParamId;
use wowsunpack::rpc::entitydefs::EntitySpec;
use wowsunpack::rpc::typedefs::ArgValue;

use crate::arena::division::{
    CONTAINER_MAGIC, PARSER_STACK, REPLAY_FILE_NAME, SpecCache, battle_folders,
};
use crate::arena::info::{self, ArenaFile};
use crate::model::{ArenaInfo, Battle, CaptainBuild, CaptainReport, Player, ShipClass};

pub const REPLAY_MISSING: &str = "Crowsnest could not find this battle’s replay file.";
pub const REPLAY_UNREADABLE: &str = "Crowsnest could not read this battle’s replay file.";
pub const GAME_FILES_UNREADABLE: &str =
    "Crowsnest could not read the game files for this battle’s game version.";
pub const ROSTER_NOT_WRITTEN: &str =
    "The game has not written this battle’s player list yet. Open this tab again in a moment.";
pub const REPLAY_STILL_FINISHING: &str =
    "The game is still finishing this battle’s replay. Open this tab again after the battle ends.";

const RETRY_PAUSE: Duration = Duration::from_secs(3);
const RETRY_WINDOW: Duration = Duration::from_secs(90);
const ARENA_READ_ATTEMPTS: usize = 3;
const ARENA_READ_PAUSE: Duration = Duration::from_millis(250);
const FINISHED_REPLAY_EXTENSION: &str = "wowsreplay";

const REPLAY_READ_LIMIT: u64 = 64 << 20;
const VEHICLE_ENTITY: &str = "Vehicle";
const AVATAR_ENTITY: &str = "Avatar";
const OWNER_PROPERTY: &str = "owner";
const TEAM_PROPERTY: &str = "teamId";
const CREW_PROPERTY: &str = "crewModifiersCompactParams";
const SHIP_CONFIG_PROPERTY: &str = "shipConfig";
const LEARNED_SKILLS: &str = "learnedSkills";
const CREW_PARAMS_ID: &str = "paramsId";
const SHIP_CONFIG_HEADER_WORDS: usize = 3;
const UNIT_SPACER_SINCE: Version = Version::base(13, 2, 0);
const MODERNIZATION_OPTIONS_LIMIT: u32 = 64;
const SLOT_LISTS_SINCE: Version = Version::base(15, 10, 0);
pub const UPGRADE_SLOTS_LIMIT: usize = 16;
pub const EXTERIORS_LIMIT: usize = 32;

type RawPlayer = HashMap<i64, String>;
type LearnedSkills = Vec<Vec<u8>>;
type Vehicles = HashMap<i64, Vehicle>;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Vehicle {
    owner: Option<i64>,
    team: Option<i64>,
    learned: Option<LearnedSkills>,
    crew_params_id: Option<u64>,
    ship_params_id: Option<u64>,
    units: Vec<u64>,
    upgrades: Vec<Option<u64>>,
    exteriors: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Sighting {
    Recorder {
        avatar: i64,
    },
    Created {
        id: i64,
        vehicle: Vehicle,
    },
    Relearned {
        id: i64,
        learned: Option<LearnedSkills>,
        crew_params_id: Option<u64>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Fitted {
    ship_params_id: Option<u64>,
    units: Vec<u64>,
    upgrades: Vec<Option<u64>>,
    exteriors: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Outfit {
    upgrades: Vec<Option<u64>>,
    exteriors: Vec<u64>,
}

struct Sightings {
    build: u32,
    version: Version,
    roster: Vec<RawPlayer>,
    vehicles: Vehicles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipBuild {
    pub ship_params_id: u64,
    pub skills: Vec<u8>,
    pub crew_params_id: Option<u64>,
    pub units: Vec<u64>,
    pub upgrades: Vec<Option<u64>>,
    pub exteriors: Vec<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlliedBuilds {
    pub battle_id: String,
    pub version: Version,
    pub ships: BTreeMap<String, ShipBuild>,
}

struct ReplaySource {
    replay: PathBuf,
    meta: Vec<u8>,
    length: u64,
}

#[derive(Debug, Clone, Copy)]
enum Stage {
    Live,
    Finished,
}

enum Located {
    Live(ReplaySource),
    Waiting(PathBuf),
    Unsettled(Miss),
    Gone,
}

struct Sources {
    specs: Arc<SpecCache>,
    game_root: PathBuf,
    watch_root: PathBuf,
}

#[derive(Debug)]
struct Miss {
    message: &'static str,
    reason: String,
}

enum Attempt {
    Read(Arc<Sightings>),
    Failed(Miss),
    Pending(Miss),
}

struct Remembered {
    battle_id: String,
    length: u64,
    sightings: Arc<Sightings>,
}

type Outcome = Result<Arc<Sightings>, &'static str>;

struct Lookup {
    battle_id: String,
    outcome: watch::Receiver<Option<Outcome>>,
}

enum Role<'a> {
    Lead(Leading<'a>),
    Follow(watch::Receiver<Option<Outcome>>),
}

struct Leading<'a> {
    slot: &'a std::sync::Mutex<Option<Lookup>>,
    outcome: watch::Sender<Option<Outcome>>,
}

impl Leading<'_> {
    fn finish(self, found: Outcome) {
        self.outcome.send_replace(Some(found));
    }
}

impl Drop for Leading<'_> {
    fn drop(&mut self) {
        let mut slot = self.slot.lock().unwrap_or_else(PoisonError::into_inner);
        let ours = slot
            .as_ref()
            .is_some_and(|lookup| lookup.outcome.same_channel(&self.outcome.subscribe()));
        if ours {
            *slot = None;
        }
    }
}

#[derive(Default)]
pub struct CaptainReader {
    remembered: Mutex<Option<Remembered>>,
    last_logged: Mutex<Option<String>>,
    lookup: std::sync::Mutex<Option<Lookup>>,
}

impl CaptainReader {
    pub async fn report(
        &self,
        specs: Arc<SpecCache>,
        game_root: PathBuf,
        watch_root: PathBuf,
        battle: Battle,
    ) -> Result<CaptainReport, &'static str> {
        let sources = Sources {
            specs,
            game_root,
            watch_root,
        };
        let sightings = self.sightings(&sources, &battle).await?;
        Ok(CaptainReport {
            battle_id: battle.id.clone(),
            build: sightings.build,
            players: builds_in(&sightings.roster, &sightings.vehicles, &players_of(&battle)),
        })
    }

    pub async fn ship_builds(
        &self,
        specs: Arc<SpecCache>,
        game_root: PathBuf,
        watch_root: PathBuf,
        battle: Battle,
    ) -> Result<AlliedBuilds, &'static str> {
        let sources = Sources {
            specs,
            game_root,
            watch_root,
        };
        let sightings = self.sightings(&sources, &battle).await?;
        Ok(AlliedBuilds {
            battle_id: battle.id.clone(),
            version: sightings.version,
            ships: ship_builds_in(&sightings.roster, &sightings.vehicles, &players_of(&battle)),
        })
    }

    async fn sightings(
        &self,
        sources: &Sources,
        battle: &Battle,
    ) -> Result<Arc<Sightings>, &'static str> {
        self.sightings_pausing(sources, battle, tokio::time::sleep)
            .await
    }

    async fn sightings_pausing<Pause, Paused>(
        &self,
        sources: &Sources,
        battle: &Battle,
        pause: Pause,
    ) -> Outcome
    where
        Pause: Fn(Duration) -> Paused,
        Paused: Future<Output = ()>,
    {
        loop {
            match self.join(&battle.id) {
                Role::Lead(leading) => {
                    let found = self.retried(sources, battle, &pause).await;
                    leading.finish(found.clone());
                    return found;
                }
                Role::Follow(mut outcome) => {
                    let settled = outcome
                        .wait_for(Option::is_some)
                        .await
                        .ok()
                        .and_then(|seen| (*seen).clone());
                    if let Some(found) = settled {
                        return found;
                    }
                }
            }
        }
    }

    fn join(&self, battle_id: &str) -> Role<'_> {
        let mut slot = self.lookup.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(lookup) = slot.as_ref().filter(|lookup| lookup.battle_id == battle_id) {
            return Role::Follow(lookup.outcome.clone());
        }
        let (outcome, receiver) = watch::channel(None);
        *slot = Some(Lookup {
            battle_id: battle_id.to_owned(),
            outcome: receiver,
        });
        Role::Lead(Leading {
            slot: &self.lookup,
            outcome,
        })
    }

    async fn retried<Pause, Paused>(
        &self,
        sources: &Sources,
        battle: &Battle,
        pause: &Pause,
    ) -> Outcome
    where
        Pause: Fn(Duration) -> Paused,
        Paused: Future<Output = ()>,
    {
        let mut retries_made = 0;
        loop {
            match (
                self.attempt(sources, battle).await,
                pause_before_retry(retries_made),
            ) {
                (Attempt::Read(sightings), _) => return Ok(sightings),
                (Attempt::Pending(_), Some(wait)) => {
                    pause(wait).await;
                    retries_made += 1;
                }
                (Attempt::Pending(miss) | Attempt::Failed(miss), _) => {
                    return Err(self.reported(&battle.arena, retries_made, miss).await);
                }
            }
        }
    }

    async fn attempt(&self, sources: &Sources, battle: &Battle) -> Attempt {
        let arena = battle.arena.clone();
        let in_folder = off_runtime(move || in_battle_folder(&arena))
            .await
            .flatten();
        let located = match in_folder {
            Some(located) => located,
            None if battle.arena.folder.is_some() && self.remembers(&battle.id).await => {
                Located::Gone
            }
            None => {
                let arena = battle.arena.clone();
                let watch_root = sources.watch_root.clone();
                off_runtime(move || searched(&watch_root, &arena))
                    .await
                    .unwrap_or(Located::Gone)
            }
        };
        self.resolve(sources, battle, located).await
    }

    async fn remembers(&self, battle_id: &str) -> bool {
        self.remembered
            .lock()
            .await
            .as_ref()
            .is_some_and(|memo| memo.battle_id == battle_id)
    }

    async fn resolve(&self, sources: &Sources, battle: &Battle, located: Located) -> Attempt {
        let mut remembered = self.remembered.lock().await;
        let known = remembered
            .as_ref()
            .filter(|memo| memo.battle_id == battle.id)
            .map(|memo| (memo.length, Arc::clone(&memo.sightings)));
        let (source, stage) = match (located, known.clone()) {
            (Located::Live(source), _) => (source, Stage::Live),
            (Located::Waiting(_) | Located::Unsettled(_) | Located::Gone, Some((_, sightings))) => {
                return Attempt::Read(sightings);
            }
            (Located::Waiting(folder), None) => return Attempt::Pending(waiting_in(&folder)),
            (Located::Unsettled(miss), None) => return Attempt::Pending(miss),
            (Located::Gone, None) => {
                let arena = battle.arena.clone();
                match off_runtime(move || finished_source(&arena))
                    .await
                    .unwrap_or_else(|| Err(unchecked()))
                {
                    Ok(source) => (source, Stage::Finished),
                    Err(miss) => return Attempt::Failed(miss),
                }
            }
        };
        if let Some((_, sightings)) = known
            .as_ref()
            .filter(|(length, _)| *length == source.length)
        {
            return Attempt::Read(Arc::clone(sightings));
        }
        let replay = source.replay.clone();
        let length = source.length;
        let read = read_off_thread(
            Arc::clone(&sources.specs),
            sources.game_root.clone(),
            source,
        )
        .await;
        match (read, known) {
            (Ok(sightings), _) => {
                let sightings = Arc::new(sightings);
                *remembered = Some(Remembered {
                    battle_id: battle.id.clone(),
                    length,
                    sightings: Arc::clone(&sightings),
                });
                Attempt::Read(sightings)
            }
            (Err(_), Some((_, sightings))) => Attempt::Read(sightings),
            (Err(message), None) => after_failed_read(stage, &replay, message),
        }
    }

    async fn reported(&self, arena: &ArenaInfo, retries_made: u32, miss: Miss) -> &'static str {
        let line = format!(
            "captain lookup failed for the battle on {:?} at {:?} after {retries_made} retries: {}",
            arena.map_display_name, arena.started_at, miss.reason
        );
        let mut last_logged = self.last_logged.lock().await;
        if last_logged.as_deref() != Some(line.as_str()) {
            log::info!("{line}");
            *last_logged = Some(line);
        }
        miss.message
    }
}

async fn off_runtime<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

fn pause_before_retry(retries_made: u32) -> Option<Duration> {
    (RETRY_PAUSE * (retries_made + 1) <= RETRY_WINDOW).then_some(RETRY_PAUSE)
}

fn after_failed_read(stage: Stage, replay: &Path, message: &'static str) -> Attempt {
    let miss = Miss {
        message,
        reason: format!("{} could not be read: {message}", replay.display()),
    };
    match stage {
        Stage::Live if message != GAME_FILES_UNREADABLE => Attempt::Pending(miss),
        Stage::Live | Stage::Finished => Attempt::Failed(miss),
    }
}

fn waiting_in(folder: &Path) -> Miss {
    Miss {
        message: REPLAY_MISSING,
        reason: format!(
            "{REPLAY_FILE_NAME} has not appeared beside the arena file in {}",
            folder.display()
        ),
    }
}

fn unchecked() -> Miss {
    Miss {
        message: REPLAY_MISSING,
        reason: "the battle’s folder could not be checked for its finished replay".into(),
    }
}

fn players_of(battle: &Battle) -> Vec<&Player> {
    battle
        .allies
        .players
        .iter()
        .chain(&battle.enemies.players)
        .collect()
}

fn in_battle_folder(arena: &ArenaInfo) -> Option<Located> {
    let folder = arena.folder.clone()?;
    match read_patiently(&folder.join(info::FILE_NAME)) {
        ArenaFile::Written {
            meta,
            arena: written,
        } if written.fingerprint() == arena.fingerprint() => Some(located_in(folder, meta)),
        ArenaFile::Unsettled(reason) => Some(Located::Unsettled(unsettled_in(&folder, &reason))),
        _ => None,
    }
}

fn unsettled_in(folder: &Path, reason: &str) -> Miss {
    Miss {
        message: REPLAY_MISSING,
        reason: format!(
            "{} in {} could not be read: {reason}",
            info::FILE_NAME,
            folder.display()
        ),
    }
}

fn searched(watch_root: &Path, arena: &ArenaInfo) -> Located {
    battle_folders(watch_root, arena, read_patiently)
        .into_iter()
        .map(|(folder, meta)| located_in(folder, meta))
        .min_by_key(|located| !matches!(located, Located::Live(_)))
        .unwrap_or(Located::Gone)
}

fn located_in(folder: PathBuf, meta: Vec<u8>) -> Located {
    let replay = folder.join(REPLAY_FILE_NAME);
    match fs::metadata(&replay) {
        Ok(found) if found.is_file() => Located::Live(ReplaySource {
            replay,
            meta,
            length: found.len(),
        }),
        _ => Located::Waiting(folder),
    }
}

fn read_patiently(path: &Path) -> ArenaFile {
    patiently(
        ARENA_READ_ATTEMPTS,
        || thread::sleep(ARENA_READ_PAUSE),
        || info::read_file(path),
    )
}

fn patiently(attempts: usize, pause: impl Fn(), read: impl Fn() -> ArenaFile) -> ArenaFile {
    (1..attempts).fold(read(), |seen, _| match seen {
        ArenaFile::Unsettled(_) => {
            pause();
            read()
        }
        settled => settled,
    })
}

fn finished_source(arena: &ArenaInfo) -> Result<ReplaySource, Miss> {
    let folder = arena.folder.as_deref().ok_or_else(|| Miss {
        message: REPLAY_MISSING,
        reason: "no folder holds this battle’s arena file and the watcher named none".into(),
    })?;
    let name = finished_replay_name(arena).ok_or_else(|| Miss {
        message: REPLAY_MISSING,
        reason: format!(
            "no replay file name follows from the battle start {:?}, ship {:?} and map {:?}",
            arena.started_at, arena.player_vehicle, arena.map_name
        ),
    })?;
    let replay = folder.join(name);
    match fs::metadata(&replay) {
        Ok(found) if found.is_file() => Ok(ReplaySource {
            replay,
            meta: Vec::new(),
            length: found.len(),
        }),
        _ => Err(Miss {
            message: REPLAY_STILL_FINISHING,
            reason: format!(
                "the temporary files are gone and {} is not written yet",
                replay.display()
            ),
        }),
    }
}

fn finished_replay_name(arena: &ArenaInfo) -> Option<String> {
    let (date, time) = arena.started_at.split_once('T')?;
    let map = arena
        .map_name
        .rsplit('/')
        .next()
        .filter(|map| is_replay_name_part(map))?;
    let vehicle =
        Some(arena.player_vehicle.as_str()).filter(|vehicle| is_replay_name_part(vehicle))?;
    Some(format!(
        "{}_{}_{vehicle}_{map}.{FINISHED_REPLAY_EXTENSION}",
        digits_of(date, 8)?,
        digits_of(time, 6)?
    ))
}

fn is_replay_name_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

fn digits_of(part: &str, count: usize) -> Option<String> {
    let digits: String = part.chars().filter(|c| !matches!(c, '-' | ':')).collect();
    (digits.len() == count && digits.bytes().all(|byte| byte.is_ascii_digit())).then_some(digits)
}

async fn read_off_thread(
    specs: Arc<SpecCache>,
    game_root: PathBuf,
    source: ReplaySource,
) -> Result<Sightings, &'static str> {
    let (sender, receiver) = oneshot::channel();
    thread::Builder::new()
        .name("captain reader".into())
        .stack_size(PARSER_STACK)
        .spawn(move || sender.send(read_sightings(&specs, &game_root, &source)))
        .map_err(|_| REPLAY_UNREADABLE)?;
    receiver.await.unwrap_or(Err(REPLAY_UNREADABLE))
}

fn read_sightings(
    specs: &SpecCache,
    game_root: &Path,
    source: &ReplaySource,
) -> Result<Sightings, &'static str> {
    let stream = read_whole(&source.replay).ok_or(REPLAY_UNREADABLE)?;
    let replay = replay_from(stream, &source.meta).ok_or(REPLAY_UNREADABLE)?;
    let version =
        Version::try_from_client_exe(&replay.meta.clientVersionFromExe).ok_or(REPLAY_UNREADABLE)?;
    let build = version.build_number().ok_or(REPLAY_UNREADABLE)?;
    let specs = specs
        .specs_for(game_root, &version)
        .ok_or(GAME_FILES_UNREADABLE)?;
    let arena = scan_arena_state(&specs, version, &replay).ok_or(ROSTER_NOT_WRITTEN)?;
    let sighted = sightings_in(&specs, version, replay.packet_data());
    let (roster, vehicles) = recording_team_only(
        arena
            .players
            .iter()
            .map(|player| player.raw().clone())
            .collect(),
        recording_avatar(&sighted),
        vehicles_from(sighted),
    );
    Ok(Sightings {
        build,
        version,
        roster,
        vehicles,
    })
}

fn read_whole(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(REPLAY_READ_LIMIT)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(bytes)
}

fn replay_from(stream: Vec<u8>, meta: &[u8]) -> Option<ReplayFile> {
    if stream.starts_with(&CONTAINER_MAGIC) {
        ReplayFile::from_partial_bytes(&stream).ok()
    } else {
        ReplayFile::from_decrypted_parts(meta.to_vec(), stream).ok()
    }
}

fn sightings_in(specs: &[EntitySpec], version: Version, packets: &[u8]) -> Vec<Sighting> {
    let mut parser = Parser::with_version(specs, version);
    let mut remaining = packets;
    iter::from_fn(|| {
        (!remaining.is_empty())
            .then(|| parser.parse_packet(&mut remaining).ok())
            .flatten()
    })
    .filter_map(|packet| sighting(&packet.payload, &version))
    .collect()
}

fn sighting(payload: &PacketType<'_, '_>, version: &Version) -> Option<Sighting> {
    match payload {
        PacketType::BasePlayerCreate(created) if created.entity_type == AVATAR_ENTITY => {
            Some(Sighting::Recorder {
                avatar: i64::from(created.entity_id.raw()),
            })
        }
        PacketType::EntityCreate(created) if created.entity_type == VEHICLE_ENTITY => {
            let crew = created.props.get(CREW_PROPERTY);
            let Fitted {
                ship_params_id,
                units,
                upgrades,
                exteriors,
            } = created
                .props
                .get(SHIP_CONFIG_PROPERTY)
                .and_then(|config| fitted_in(config, version))
                .unwrap_or_default();
            Some(Sighting::Created {
                id: i64::from(created.entity_id.raw()),
                vehicle: Vehicle {
                    owner: created.props.get(OWNER_PROPERTY).and_then(ArgValue::as_i64),
                    team: created.props.get(TEAM_PROPERTY).and_then(ArgValue::as_i64),
                    learned: crew.and_then(learned_skills),
                    crew_params_id: crew.and_then(crew_params_id),
                    ship_params_id,
                    units,
                    upgrades,
                    exteriors,
                },
            })
        }
        PacketType::EntityProperty(changed) if changed.property == CREW_PROPERTY => {
            Some(Sighting::Relearned {
                id: i64::from(changed.entity_id.raw()),
                learned: learned_skills(&changed.value),
                crew_params_id: crew_params_id(&changed.value),
            })
        }
        _ => None,
    }
}

fn crew_field<'v, 'a>(value: &'v ArgValue<'a>, name: &str) -> Option<&'v ArgValue<'a>> {
    match value {
        ArgValue::FixedDict(fields) | ArgValue::NullableFixedDict(Some(fields)) => fields.get(name),
        _ => None,
    }
}

fn learned_skills(value: &ArgValue<'_>) -> Option<LearnedSkills> {
    let per_class = crew_field(value, LEARNED_SKILLS)?.array_ref()?;
    Some(
        per_class
            .iter()
            .map(|skills| {
                skills
                    .array_ref()
                    .map(|ids| {
                        ids.iter()
                            .filter_map(|id| id.uint_8_ref().copied())
                            .collect()
                    })
                    .unwrap_or_default()
            })
            .collect(),
    )
}

fn crew_params_id(value: &ArgValue<'_>) -> Option<u64> {
    crew_field(value, CREW_PARAMS_ID)?
        .as_u64()
        .filter(|id| *id != 0)
}

fn fitted_in(value: &ArgValue<'_>, version: &Version) -> Option<Fitted> {
    let config = parse_ship_config_value(value, version)?;
    let Outfit {
        upgrades,
        exteriors,
    } = match value {
        ArgValue::Blob(blob) if version.is_at_least(&SLOT_LISTS_SINCE) => {
            slotted_outfit(blob, version)
        }
        _ => listed_outfit(config.modernization()),
    };
    Some(Fitted {
        ship_params_id: Some(config.ship_params_id().raw()),
        units: ids_of(config.units().iter().map(|id| id.raw())),
        upgrades,
        exteriors,
    })
}

fn ids_of(ids: impl IntoIterator<Item = u64>) -> Vec<u64> {
    ids.into_iter().filter(|id| *id != 0).collect()
}

fn listed_outfit(listed: &[GameParamId]) -> Outfit {
    let upgrades = if listed.len() <= UPGRADE_SLOTS_LIMIT {
        ids_of(listed.iter().map(|id| id.raw()))
            .into_iter()
            .map(Some)
            .collect()
    } else {
        Vec::new()
    };
    Outfit {
        upgrades,
        exteriors: Vec::new(),
    }
}

fn slotted_outfit(blob: &[u8], version: &Version) -> Outfit {
    let words: Vec<u32> = blob
        .as_chunks::<4>()
        .0
        .iter()
        .map(|word| u32::from_le_bytes(*word))
        .collect();
    upgrade_slots(&words, version).map_or_else(Outfit::default, |(upgrades, exterior_section)| {
        Outfit {
            upgrades,
            exteriors: exteriors_at(&words, exterior_section).unwrap_or_default(),
        }
    })
}

fn upgrade_slots(words: &[u32], version: &Version) -> Option<(Vec<Option<u64>>, usize)> {
    let unit_count = usize::try_from(*words.get(SHIP_CONFIG_HEADER_WORDS)?).ok()?;
    let spacer = usize::from(version.is_at_least(&UNIT_SPACER_SINCE));
    let section = SHIP_CONFIG_HEADER_WORDS + 1 + unit_count + spacer;
    let slots = usize::try_from(*words.get(section)?)
        .ok()
        .filter(|slots| *slots <= UPGRADE_SLOTS_LIMIT)?;
    (0..slots).try_fold((Vec::new(), section + 1), |(fitted, at), _| {
        let chosen = *words.get(at)?;
        let owned = *words.get(at + 1)?;
        let first_option = at + 2;
        let next = first_option + usize::try_from(owned).ok()?;
        let options = words.get(first_option..next)?;
        let consistent =
            owned <= MODERNIZATION_OPTIONS_LIMIT && (chosen == 0 || options.contains(&chosen));
        consistent.then(|| ([fitted, vec![slot_upgrade(chosen)]].concat(), next))
    })
}

fn exteriors_at(words: &[u32], section: usize) -> Option<Vec<u64>> {
    let count = usize::try_from(*words.get(section)?)
        .ok()
        .filter(|count| *count <= EXTERIORS_LIMIT)?;
    let first = section + 1;
    let exteriors = words.get(first..first + count)?;
    Some(ids_of(exteriors.iter().copied().map(u64::from)))
}

fn slot_upgrade(chosen: u32) -> Option<u64> {
    (chosen != 0).then(|| u64::from(chosen))
}

fn vehicles_from(sightings: impl IntoIterator<Item = Sighting>) -> Vehicles {
    sightings
        .into_iter()
        .fold(Vehicles::new(), |vehicles, sighting| match sighting {
            Sighting::Recorder { .. } => vehicles,
            Sighting::Created { id, vehicle } => {
                let merged = match vehicles.get(&id).cloned() {
                    Some(known) => Vehicle {
                        owner: vehicle.owner.or(known.owner),
                        team: vehicle.team.or(known.team),
                        learned: newer_skills(known.learned, vehicle.learned),
                        crew_params_id: vehicle.crew_params_id.or(known.crew_params_id),
                        ship_params_id: vehicle.ship_params_id.or(known.ship_params_id),
                        units: newer_ids(known.units, vehicle.units),
                        upgrades: newer_ids(known.upgrades, vehicle.upgrades),
                        exteriors: newer_ids(known.exteriors, vehicle.exteriors),
                    },
                    None => vehicle,
                };
                with_vehicle(vehicles, id, merged)
            }
            Sighting::Relearned {
                id,
                learned,
                crew_params_id,
            } => match vehicles.get(&id).cloned() {
                Some(known) => {
                    let relearned = Vehicle {
                        learned: newer_skills(known.learned, learned),
                        crew_params_id: crew_params_id.or(known.crew_params_id),
                        ..known
                    };
                    with_vehicle(vehicles, id, relearned)
                }
                None => vehicles,
            },
        })
}

fn newer_skills(
    earlier: Option<LearnedSkills>,
    later: Option<LearnedSkills>,
) -> Option<LearnedSkills> {
    match later {
        Some(later) if later.iter().any(|skills| !skills.is_empty()) => Some(later),
        later => earlier.or(later),
    }
}

fn newer_ids<T>(earlier: Vec<T>, later: Vec<T>) -> Vec<T> {
    if later.is_empty() { earlier } else { later }
}

fn with_vehicle(vehicles: Vehicles, id: i64, vehicle: Vehicle) -> Vehicles {
    vehicles.into_iter().chain([(id, vehicle)]).collect()
}

fn recording_avatar(sightings: &[Sighting]) -> Option<i64> {
    sole(sightings.iter().filter_map(|sighting| match sighting {
        Sighting::Recorder { avatar } => Some(*avatar),
        _ => None,
    }))
}

fn recording_team_only(
    roster: Vec<RawPlayer>,
    recorder: Option<i64>,
    vehicles: Vehicles,
) -> (Vec<RawPlayer>, Vehicles) {
    let Some(team) = recorder.and_then(|avatar| team_of(avatar, &vehicles)) else {
        return (Vec::new(), Vehicles::new());
    };
    let on_team: Vehicles = vehicles
        .into_iter()
        .filter(|(_, vehicle)| vehicle.team == Some(team))
        .collect();
    let seated = roster
        .into_iter()
        .filter(|entry| !vehicle_ids(entry, &on_team).is_empty())
        .collect();
    (seated, on_team)
}

fn team_of(avatar: i64, vehicles: &Vehicles) -> Option<i64> {
    sole(
        vehicles
            .values()
            .filter(|vehicle| vehicle.owner == Some(avatar))
            .map(|vehicle| vehicle.team),
    )
    .flatten()
}

fn sole<T: Ord>(items: impl IntoIterator<Item = T>) -> Option<T> {
    let distinct: Vec<T> = items
        .into_iter()
        .collect::<BTreeSet<T>>()
        .into_iter()
        .collect();
    <[T; 1]>::try_from(distinct).ok().map(|[only]| only)
}

fn builds_in(
    roster: &[RawPlayer],
    vehicles: &Vehicles,
    players: &[&Player],
) -> BTreeMap<String, CaptainBuild> {
    friendly_vehicles(roster, vehicles, players)
        .into_iter()
        .map(|(player, vehicle)| {
            let build = vehicle
                .and_then(|vehicle| learned_by(player, vehicle))
                .map_or(CaptainBuild::Unknown, |skills| CaptainBuild::Learned {
                    skills,
                });
            (player.name.clone(), build)
        })
        .collect()
}

fn ship_builds_in(
    roster: &[RawPlayer],
    vehicles: &Vehicles,
    players: &[&Player],
) -> BTreeMap<String, ShipBuild> {
    friendly_vehicles(roster, vehicles, players)
        .into_iter()
        .filter_map(|(player, vehicle)| {
            let vehicle = vehicle?;
            let skills = learned_by(player, vehicle)?;
            let build = ShipBuild {
                ship_params_id: player.ship_id,
                skills,
                crew_params_id: vehicle.crew_params_id,
                units: vehicle.units.clone(),
                upgrades: vehicle.upgrades.clone(),
                exteriors: vehicle.exteriors.clone(),
            };
            Some((player.name.clone(), build))
        })
        .collect()
}

fn friendly_vehicles<'p, 'v>(
    roster: &[RawPlayer],
    vehicles: &'v Vehicles,
    players: &[&'p Player],
) -> Vec<(&'p Player, Option<&'v Vehicle>)> {
    let quoted: HashMap<String, &str> = players
        .iter()
        .map(|player| (format!("{:?}", player.name), player.name.as_str()))
        .collect();
    let named: Vec<(&str, &RawPlayer)> = roster
        .iter()
        .filter_map(|raw| Some((name_in(raw, &quoted)?, raw)))
        .collect();
    players
        .iter()
        .filter(|player| player.relation.is_friendly())
        .map(|player| {
            let seats = players
                .iter()
                .filter(|other| other.name == player.name)
                .count();
            let entries: Vec<&RawPlayer> = named
                .iter()
                .filter(|(name, _)| *name == player.name)
                .map(|(_, raw)| *raw)
                .collect();
            let vehicle = match (seats, entries.as_slice()) {
                (1, [entry]) => vehicle_of(entry, vehicles),
                _ => None,
            };
            (*player, vehicle)
        })
        .collect()
}

fn vehicle_of<'v>(entry: &RawPlayer, vehicles: &'v Vehicles) -> Option<&'v Vehicle> {
    let matched: Vec<&Vehicle> = vehicle_ids(entry, vehicles)
        .iter()
        .filter_map(|id| vehicles.get(id))
        .collect();
    match matched.as_slice() {
        [vehicle] => Some(*vehicle),
        _ => None,
    }
}

fn vehicle_ids(entry: &RawPlayer, vehicles: &Vehicles) -> BTreeSet<i64> {
    entry
        .values()
        .map(String::as_str)
        .filter_map(integer)
        .filter(|id| vehicles.contains_key(id))
        .collect()
}

fn learned_by(player: &Player, vehicle: &Vehicle) -> Option<Vec<u8>> {
    let sails_this_ship = vehicle.ship_params_id.is_none_or(|id| id == player.ship_id);
    let slot = player
        .ship
        .as_ref()
        .and_then(|ship| class_slot(ship.class))?;
    let skills = vehicle.learned.as_ref()?.get(slot)?;
    sails_this_ship.then(|| skills.clone())
}

fn class_slot(class: ShipClass) -> Option<usize> {
    match class {
        ShipClass::AirCarrier => Some(0),
        ShipClass::Battleship => Some(1),
        ShipClass::Cruiser => Some(2),
        ShipClass::Destroyer => Some(3),
        ShipClass::Submarine => Some(5),
        ShipClass::Unknown => None,
    }
}

fn name_in<'a>(raw: &RawPlayer, names: &HashMap<String, &'a str>) -> Option<&'a str> {
    raw.iter()
        .filter_map(|(index, value)| Some((*index, *names.get(quoted_text(value)?)?)))
        .min_by_key(|(index, _)| *index)
        .map(|(_, name)| name)
}

fn quoted_text(value: &str) -> Option<&str> {
    let inner = value.strip_prefix("String(")?;
    let start = inner.find('"')?;
    let end = inner.rfind('"')?;
    (end > start).then(|| &inner[start..=end])
}

fn integer(value: &str) -> Option<i64> {
    value.strip_prefix("I64(")?.strip_suffix(')')?.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::future;

    use pickled::Value;
    use wows_replays::packet2::{BasePlayerCreatePacket, EntityCreatePacket, Rot3, Vec3};
    use wows_replays::types::EntityId;

    use super::*;
    use crate::model::{PlayerStats, Relation, Ship, StatSource, Team};

    const SHIP_ID: u64 = 4_181_895_088;
    const CREW_ID: u64 = 3_865_224_400;
    const HULL_ID: u64 = 4_260_032_400;
    const MODERNIZATION_ID: u64 = 4_260_000_016;
    const SIGNAL_FLAG_ID: u64 = 4_290_000_005;
    const NAME_AT: i64 = 26;
    const VEHICLE_AT: i64 = NAME_AT + 9;
    const CRUISER_BUILD: [&[u8]; 6] = [&[], &[], &[3, 8, 12, 17, 23, 25, 27, 47], &[], &[], &[]];

    fn pickled(value: Value) -> String {
        format!("{value:?}")
    }

    fn roster_entry(name: &str, fields: &[(i64, i64)]) -> RawPlayer {
        (0..40)
            .map(|index| (index, pickled(Value::I64(1000 + index))))
            .chain([(NAME_AT, pickled(Value::String(name.to_string().into())))])
            .chain(
                fields
                    .iter()
                    .map(|(index, value)| (*index, pickled(Value::I64(*value)))),
            )
            .collect()
    }

    fn seated(name: &str, vehicle_id: i64) -> RawPlayer {
        roster_entry(name, &[(VEHICLE_AT, vehicle_id)])
    }

    fn sailing(ship: Option<Ship>, name: &str, relation: Relation) -> Player {
        Player {
            name: name.into(),
            relation,
            clan_tag: None,
            clan_id: None,
            ship,
            ship_id: SHIP_ID,
            expected: None,
            division: None,
            stats: PlayerStats::Pending,
        }
    }

    fn player(name: &str, relation: Relation, class: ShipClass) -> Player {
        let ship = Ship {
            id: SHIP_ID,
            name: "Hawaii".into(),
            tier: 10,
            class,
            nation: "usa".into(),
            is_premium: false,
            is_special: false,
        };
        sailing(Some(ship), name, relation)
    }

    fn vehicle_with(per_class: [&[u8]; 6]) -> Vehicle {
        Vehicle {
            learned: Some(per_class.iter().map(|skills| skills.to_vec()).collect()),
            crew_params_id: Some(CREW_ID),
            ship_params_id: Some(SHIP_ID),
            units: vec![HULL_ID],
            upgrades: vec![Some(MODERNIZATION_ID), None],
            exteriors: vec![SIGNAL_FLAG_ID],
            ..Vehicle::default()
        }
    }

    fn vehicles(pairs: &[(i64, Vehicle)]) -> Vehicles {
        pairs.iter().cloned().collect()
    }

    fn read(
        roster: &[RawPlayer],
        vehicles: &Vehicles,
        players: &[Player],
    ) -> BTreeMap<String, CaptainBuild> {
        let borrowed: Vec<&Player> = players.iter().collect();
        builds_in(roster, vehicles, &borrowed)
    }

    fn builds(pairs: &[(&str, CaptainBuild)]) -> BTreeMap<String, CaptainBuild> {
        pairs
            .iter()
            .map(|(name, build)| ((*name).to_string(), build.clone()))
            .collect()
    }

    fn learned(skills: &[u8]) -> CaptainBuild {
        CaptainBuild::Learned {
            skills: skills.to_vec(),
        }
    }

    fn skill_ids(ids: &[u8]) -> ArgValue<'static> {
        ArgValue::Array(ids.iter().copied().map(ArgValue::Uint8).collect())
    }

    #[test]
    fn learned_skills_are_read_for_each_ship_class_from_the_crew_parameters() {
        let parameters = ArgValue::FixedDict(HashMap::from([
            ("paramsId", ArgValue::Uint32(4_293_044_208)),
            ("isInAdaption", ArgValue::Uint8(0)),
            (
                LEARNED_SKILLS,
                ArgValue::Array(vec![
                    skill_ids(&[1]),
                    skill_ids(&[]),
                    skill_ids(&[3, 8]),
                    skill_ids(&[4]),
                    skill_ids(&[]),
                    skill_ids(&[9]),
                ]),
            ),
        ]));
        assert_eq!(
            learned_skills(&parameters),
            Some(vec![vec![1], vec![], vec![3, 8], vec![4], vec![], vec![9]])
        );
    }

    #[test]
    fn crew_parameters_without_a_skill_list_read_as_unknown() {
        let without = ArgValue::FixedDict(HashMap::from([("paramsId", ArgValue::Uint32(1))]));
        assert_eq!(learned_skills(&without), None);
        assert_eq!(learned_skills(&ArgValue::Uint8(0)), None);
    }

    #[test]
    fn a_later_skill_list_replaces_the_one_the_vehicle_was_created_with() {
        let created = Sighting::Created {
            id: 7,
            vehicle: vehicle_with([&[], &[], &[1], &[], &[], &[]]),
        };
        let relearned = Sighting::Relearned {
            id: 7,
            learned: Some(vec![vec![], vec![], vec![2, 5]]),
            crew_params_id: None,
        };
        let expected = Vehicle {
            learned: Some(vec![vec![], vec![], vec![2, 5]]),
            ..vehicle_with([&[], &[], &[1], &[], &[], &[]])
        };
        assert_eq!(
            vehicles_from([created, relearned]),
            vehicles(&[(7, expected)])
        );
    }

    #[test]
    fn an_empty_or_missing_later_skill_list_keeps_the_skills_already_seen() {
        let original = vehicle_with(CRUISER_BUILD);
        let sightings = [
            Sighting::Created {
                id: 7,
                vehicle: original.clone(),
            },
            Sighting::Relearned {
                id: 7,
                learned: Some(vec![vec![]; 6]),
                crew_params_id: None,
            },
            Sighting::Relearned {
                id: 7,
                learned: None,
                crew_params_id: None,
            },
            Sighting::Created {
                id: 7,
                vehicle: Vehicle::default(),
            },
        ];
        assert_eq!(vehicles_from(sightings), vehicles(&[(7, original)]));
    }

    #[test]
    fn a_later_outfit_replaces_the_one_seen_and_a_sighting_without_one_keeps_it() {
        let refitted = Vehicle {
            upgrades: vec![None, Some(MODERNIZATION_ID + 1)],
            exteriors: vec![SIGNAL_FLAG_ID + 1],
            ..vehicle_with(CRUISER_BUILD)
        };
        let unfitted = Vehicle {
            upgrades: Vec::new(),
            exteriors: Vec::new(),
            ..refitted.clone()
        };
        let sightings = [
            created(7, vehicle_with(CRUISER_BUILD)),
            created(7, refitted.clone()),
            created(7, unfitted),
        ];
        assert_eq!(vehicles_from(sightings), vehicles(&[(7, refitted)]));
    }

    #[test]
    fn a_skill_list_for_a_vehicle_never_created_is_ignored() {
        let stray = Sighting::Relearned {
            id: 7,
            learned: Some(vec![vec![1]]),
            crew_params_id: None,
        };
        assert_eq!(vehicles_from([stray]), Vehicles::new());
    }

    #[test]
    fn each_player_gets_the_skills_of_the_vehicle_their_roster_entry_names() {
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("Knight", Relation::Ally, ShipClass::Cruiser),
        ];
        let roster = [seated("Rook", 500_101), seated("Knight", 500_202)];
        let sighted = vehicles(&[
            (500_101, vehicle_with(CRUISER_BUILD)),
            (500_202, vehicle_with([&[], &[], &[4, 6], &[], &[], &[]])),
        ]);
        assert_eq!(
            read(&roster, &sighted, &players),
            builds(&[
                ("Rook", learned(&[3, 8, 12, 17, 23, 25, 27, 47])),
                ("Knight", learned(&[4, 6])),
            ])
        );
    }

    #[test]
    fn the_vehicle_id_is_found_wherever_the_game_version_puts_it() {
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("Bishop", Relation::Ally, ShipClass::Cruiser),
        ];
        let roster = [
            roster_entry("Rook", &[(NAME_AT + 8, 500_101)]),
            roster_entry("Bishop", &[(NAME_AT + 9, 500_102)]),
        ];
        let sighted = vehicles(&[
            (500_101, vehicle_with(CRUISER_BUILD)),
            (500_102, vehicle_with([&[], &[], &[5], &[], &[], &[]])),
        ]);
        assert_eq!(
            read(&roster, &sighted, &players),
            builds(&[
                ("Rook", learned(&[3, 8, 12, 17, 23, 25, 27, 47])),
                ("Bishop", learned(&[5])),
            ])
        );
    }

    #[test]
    fn a_roster_entry_naming_two_created_vehicles_reads_as_unknown() {
        let players = [player("Rook", Relation::Me, ShipClass::Cruiser)];
        let roster = [roster_entry(
            "Rook",
            &[(VEHICLE_AT, 500_101), (VEHICLE_AT + 3, 500_102)],
        )];
        let sighted = vehicles(&[
            (500_101, vehicle_with(CRUISER_BUILD)),
            (500_102, vehicle_with(CRUISER_BUILD)),
        ]);
        assert_eq!(
            read(&roster, &sighted, &players),
            builds(&[("Rook", CaptainBuild::Unknown)])
        );
    }

    #[test]
    fn an_enemy_captain_is_never_reported_even_once_its_ship_has_been_seen() {
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("King", Relation::Enemy, ShipClass::Cruiser),
            player("Queen", Relation::Enemy, ShipClass::Destroyer),
        ];
        let roster = [
            seated("Rook", 500_101),
            seated("King", 500_202),
            seated("Queen", 500_203),
        ];
        let sighted = vehicles(&[
            (500_101, vehicle_with(CRUISER_BUILD)),
            (500_202, vehicle_with(CRUISER_BUILD)),
        ]);
        assert_eq!(
            read(&roster, &sighted, &players),
            builds(&[("Rook", learned(&[3, 8, 12, 17, 23, 25, 27, 47]))])
        );
    }

    #[test]
    fn an_ally_whose_vehicle_was_never_created_reads_as_unknown() {
        let players = [player("Bishop", Relation::Ally, ShipClass::Destroyer)];
        assert_eq!(
            read(&[seated("Bishop", 500_102)], &Vehicles::new(), &players),
            builds(&[("Bishop", CaptainBuild::Unknown)])
        );
    }

    #[test]
    fn a_player_missing_from_the_roster_reads_as_unknown() {
        let players = [player("Knight", Relation::Ally, ShipClass::Cruiser)];
        let sighted = vehicles(&[(500_202, vehicle_with(CRUISER_BUILD))]);
        assert_eq!(
            read(&[seated("Stranger", 500_202)], &sighted, &players),
            builds(&[("Knight", CaptainBuild::Unknown)])
        );
    }

    #[test]
    fn players_sharing_a_name_read_as_unknown() {
        let players = [
            player(":Pohl:", Relation::Ally, ShipClass::Cruiser),
            player(":Pohl:", Relation::Ally, ShipClass::Cruiser),
        ];
        let sighted = vehicles(&[(500_202, vehicle_with(CRUISER_BUILD))]);
        assert_eq!(
            read(&[seated(":Pohl:", 500_202)], &sighted, &players),
            builds(&[(":Pohl:", CaptainBuild::Unknown)])
        );
    }

    #[test]
    fn the_skills_shown_are_those_for_the_class_of_ship_sailed_in_this_battle() {
        let roster = [seated("Rook", 500_101)];
        let sighted = vehicles(&[(500_101, vehicle_with([&[1], &[2], &[3], &[4], &[5], &[6]]))]);
        for (class, expected) in [
            (ShipClass::AirCarrier, learned(&[1])),
            (ShipClass::Battleship, learned(&[2])),
            (ShipClass::Cruiser, learned(&[3])),
            (ShipClass::Destroyer, learned(&[4])),
            (ShipClass::Submarine, learned(&[6])),
            (ShipClass::Unknown, CaptainBuild::Unknown),
        ] {
            let players = [player("Rook", Relation::Me, class)];
            assert_eq!(
                read(&roster, &sighted, &players),
                builds(&[("Rook", expected)]),
                "{class:?}"
            );
        }
        let unlisted_ship = [sailing(None, "Rook", Relation::Me)];
        assert_eq!(
            read(&roster, &sighted, &unlisted_ship),
            builds(&[("Rook", CaptainBuild::Unknown)])
        );
    }

    #[test]
    fn a_vehicle_sailing_another_ship_than_the_arena_lists_reads_as_unknown() {
        let players = [player("Rook", Relation::Me, ShipClass::Cruiser)];
        let elsewhere = Vehicle {
            ship_params_id: Some(SHIP_ID + 1),
            ..vehicle_with(CRUISER_BUILD)
        };
        assert_eq!(
            read(
                &[seated("Rook", 500_101)],
                &vehicles(&[(500_101, elsewhere)]),
                &players
            ),
            builds(&[("Rook", CaptainBuild::Unknown)])
        );
    }

    const ARTILLERY_ID: u32 = 4_260_032_401;
    const FITTED_IN_SLOT_ONE: u32 = 4_260_000_001;
    const OWNED_IN_SLOT_ONE: u32 = 4_260_000_002;
    const FITTED_IN_SLOT_THREE: u32 = 4_260_000_003;
    const OWNED_IN_SLOT_THREE: u32 = 4_260_000_004;
    const CAMOUFLAGE_FLOWN: u32 = 4_270_000_001;
    const SIGNAL_FLAG_FLOWN: u32 = 4_270_000_002;

    fn word(id: u64) -> u32 {
        u32::try_from(id).unwrap()
    }

    fn blob(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_le_bytes()).collect()
    }

    fn current_version() -> Version {
        Version::try_from_client_exe("15,11,0,13699633").unwrap()
    }

    #[test]
    fn the_commander_is_read_from_the_crew_parameters() {
        let parameters = ArgValue::FixedDict(HashMap::from([
            (CREW_PARAMS_ID, ArgValue::Uint32(word(CREW_ID))),
            (LEARNED_SKILLS, ArgValue::Array(vec![])),
        ]));
        assert_eq!(crew_params_id(&parameters), Some(CREW_ID));
        let unassigned =
            ArgValue::FixedDict(HashMap::from([(CREW_PARAMS_ID, ArgValue::Uint32(0))]));
        assert_eq!(crew_params_id(&unassigned), None);
        assert_eq!(crew_params_id(&ArgValue::Uint8(0)), None);
    }

    #[test]
    fn each_upgrade_slot_keeps_its_place_and_the_exteriors_after_the_last_slot_are_read() {
        let config = blob(&[
            1,
            word(SHIP_ID),
            21,
            3,
            word(HULL_ID),
            ARTILLERY_ID,
            0,
            0,
            3,
            FITTED_IN_SLOT_ONE,
            2,
            FITTED_IN_SLOT_ONE,
            OWNED_IN_SLOT_ONE,
            0,
            1,
            OWNED_IN_SLOT_ONE,
            FITTED_IN_SLOT_THREE,
            2,
            OWNED_IN_SLOT_THREE,
            FITTED_IN_SLOT_THREE,
            2,
            CAMOUFLAGE_FLOWN,
            SIGNAL_FLAG_FLOWN,
            0,
            0,
        ]);
        assert_eq!(
            fitted_in(&ArgValue::Blob(&config), &current_version()),
            Some(Fitted {
                ship_params_id: Some(SHIP_ID),
                units: vec![HULL_ID, u64::from(ARTILLERY_ID)],
                upgrades: vec![
                    Some(u64::from(FITTED_IN_SLOT_ONE)),
                    None,
                    Some(u64::from(FITTED_IN_SLOT_THREE)),
                ],
                exteriors: vec![u64::from(CAMOUFLAGE_FLOWN), u64::from(SIGNAL_FLAG_FLOWN)],
            })
        );
    }

    #[test]
    fn the_exteriors_are_read_up_to_their_cap_and_an_inconsistent_list_keeps_the_slots() {
        let slotted = [
            1,
            word(SHIP_ID),
            21,
            3,
            word(HULL_ID),
            ARTILLERY_ID,
            0,
            0,
            1,
            FITTED_IN_SLOT_ONE,
            1,
            FITTED_IN_SLOT_ONE,
        ];
        let config = |exteriors: &[u32]| blob(&[slotted.as_slice(), exteriors].concat());
        let outfit = |exteriors: &[u32]| slotted_outfit(&config(exteriors), &current_version());
        let cap = u32::try_from(EXTERIORS_LIMIT).unwrap();
        let most: Vec<u32> = (0..cap).map(|offset| SIGNAL_FLAG_FLOWN + offset).collect();
        let slots_alone = Outfit {
            upgrades: vec![Some(u64::from(FITTED_IN_SLOT_ONE))],
            exteriors: Vec::new(),
        };
        assert_eq!(
            outfit(&[[cap].as_slice(), &most].concat()),
            Outfit {
                exteriors: most.iter().copied().map(u64::from).collect(),
                ..slots_alone.clone()
            }
        );
        let too_many = [[cap + 1].as_slice(), &most, &[CAMOUFLAGE_FLOWN]].concat();
        assert_eq!(outfit(&too_many), slots_alone);
        assert_eq!(
            outfit(&[3, CAMOUFLAGE_FLOWN, SIGNAL_FLAG_FLOWN]),
            slots_alone
        );
        assert_eq!(outfit(&[]), slots_alone);
    }

    #[test]
    fn every_slot_is_kept_in_place_when_only_the_exterior_list_is_inconsistent() {
        let config = blob(&[
            1,
            word(SHIP_ID),
            21,
            3,
            word(HULL_ID),
            ARTILLERY_ID,
            0,
            0,
            3,
            FITTED_IN_SLOT_ONE,
            2,
            FITTED_IN_SLOT_ONE,
            OWNED_IN_SLOT_ONE,
            0,
            1,
            OWNED_IN_SLOT_ONE,
            FITTED_IN_SLOT_THREE,
            2,
            OWNED_IN_SLOT_THREE,
            FITTED_IN_SLOT_THREE,
            3,
            CAMOUFLAGE_FLOWN,
        ]);
        let fitted = fitted_in(&ArgValue::Blob(&config), &current_version()).unwrap();
        assert_eq!(
            fitted.upgrades,
            vec![
                Some(u64::from(FITTED_IN_SLOT_ONE)),
                None,
                Some(u64::from(FITTED_IN_SLOT_THREE)),
            ]
        );
        assert!(fitted.exteriors.is_empty());
    }

    fn before_slot_lists() -> Version {
        Version::try_from_client_exe("15,9,0,13500000").unwrap()
    }

    #[test]
    fn a_ship_configuration_claiming_more_upgrade_slots_than_any_ship_has_gives_no_upgrades() {
        let header = [1, word(SHIP_ID), 21, 3, word(HULL_ID), ARTILLERY_ID, 0, 0];
        let slotted = |slots: usize| {
            let empty_slots = vec![0; slots * 2];
            let count = u32::try_from(slots).unwrap();
            let words = [header.as_slice(), &[count], &empty_slots, &[0]].concat();
            slotted_outfit(&blob(&words), &current_version())
        };
        assert_eq!(
            slotted(UPGRADE_SLOTS_LIMIT),
            Outfit {
                upgrades: vec![None; UPGRADE_SLOTS_LIMIT],
                exteriors: Vec::new(),
            }
        );
        assert_eq!(slotted(UPGRADE_SLOTS_LIMIT + 1), Outfit::default());
    }

    #[test]
    fn a_ship_configuration_listing_its_upgrades_plainly_is_read_as_listed_before_slot_lists() {
        let config = blob(&[
            1,
            word(SHIP_ID),
            9,
            1,
            word(HULL_ID),
            0,
            2,
            FITTED_IN_SLOT_ONE,
            FITTED_IN_SLOT_THREE,
        ]);
        let fitted = fitted_in(&ArgValue::Blob(&config), &before_slot_lists()).unwrap();
        assert_eq!(
            fitted.upgrades,
            vec![
                Some(u64::from(FITTED_IN_SLOT_ONE)),
                Some(u64::from(FITTED_IN_SLOT_THREE))
            ]
        );
        assert!(fitted.exteriors.is_empty());
        assert_eq!(fitted.units, vec![HULL_ID]);
    }

    #[test]
    fn a_plain_upgrade_list_longer_than_any_ship_has_gives_no_upgrades() {
        let listed = |count: usize| {
            let ids = vec![FITTED_IN_SLOT_ONE; count];
            let words = [
                [1, word(SHIP_ID), 9, 1, word(HULL_ID), 0].as_slice(),
                &[u32::try_from(count).unwrap()],
                &ids,
            ]
            .concat();
            fitted_in(&ArgValue::Blob(&blob(&words)), &before_slot_lists())
                .unwrap()
                .upgrades
        };
        assert_eq!(
            listed(UPGRADE_SLOTS_LIMIT),
            vec![Some(u64::from(FITTED_IN_SLOT_ONE)); UPGRADE_SLOTS_LIMIT]
        );
        assert!(listed(UPGRADE_SLOTS_LIMIT + 1).is_empty());
        assert!(listed(1_000).is_empty());
    }

    #[test]
    fn a_slot_list_that_cannot_be_read_gives_no_upgrades_rather_than_a_plain_misreading() {
        let config = blob(&[
            1,
            word(SHIP_ID),
            9,
            1,
            word(HULL_ID),
            0,
            2,
            FITTED_IN_SLOT_ONE,
            FITTED_IN_SLOT_THREE,
        ]);
        let fitted = fitted_in(&ArgValue::Blob(&config), &current_version()).unwrap();
        assert!(fitted.upgrades.is_empty());
        assert!(fitted.exteriors.is_empty());
    }

    #[test]
    fn a_new_commander_seen_later_replaces_the_one_the_vehicle_was_created_with() {
        let created = Sighting::Created {
            id: 7,
            vehicle: vehicle_with(CRUISER_BUILD),
        };
        let reassigned = Sighting::Relearned {
            id: 7,
            learned: None,
            crew_params_id: Some(CREW_ID + 1),
        };
        let expected = Vehicle {
            crew_params_id: Some(CREW_ID + 1),
            ..vehicle_with(CRUISER_BUILD)
        };
        assert_eq!(
            vehicles_from([created, reassigned]),
            vehicles(&[(7, expected)])
        );
    }

    #[test]
    fn ship_builds_are_given_for_allies_whose_skills_are_known_and_never_for_enemies() {
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("Knight", Relation::Ally, ShipClass::Cruiser),
            player("King", Relation::Enemy, ShipClass::Cruiser),
        ];
        let roster = [
            seated("Rook", 500_101),
            seated("Knight", 500_202),
            seated("King", 500_303),
        ];
        let sighted = vehicles(&[
            (500_101, vehicle_with(CRUISER_BUILD)),
            (500_303, vehicle_with(CRUISER_BUILD)),
        ]);
        let borrowed: Vec<&Player> = players.iter().collect();
        let expected = BTreeMap::from([(
            "Rook".to_owned(),
            ShipBuild {
                ship_params_id: SHIP_ID,
                skills: vec![3, 8, 12, 17, 23, 25, 27, 47],
                crew_params_id: Some(CREW_ID),
                units: vec![HULL_ID],
                upgrades: vec![Some(MODERNIZATION_ID), None],
                exteriors: vec![SIGNAL_FLAG_ID],
            },
        )]);
        assert_eq!(ship_builds_in(&roster, &sighted, &borrowed), expected);
    }

    const ROOK_AVATAR: i64 = 500_100;
    const KNIGHT_AVATAR: i64 = 500_201;
    const KING_AVATAR: i64 = 500_302;
    const RECORDING_TEAM: i64 = 1;
    const OTHER_TEAM: i64 = 0;

    fn crewed(owner: i64, team: i64, per_class: [&[u8]; 6]) -> Vehicle {
        Vehicle {
            owner: Some(owner),
            team: Some(team),
            ..vehicle_with(per_class)
        }
    }

    fn created(id: i64, vehicle: Vehicle) -> Sighting {
        Sighting::Created { id, vehicle }
    }

    fn recorded_by(avatar: i64) -> Sighting {
        Sighting::Recorder { avatar }
    }

    fn gated(roster: &[RawPlayer], sightings: Vec<Sighting>) -> (Vec<RawPlayer>, Vehicles) {
        recording_team_only(
            roster.to_vec(),
            recording_avatar(&sightings),
            vehicles_from(sightings),
        )
    }

    fn ship_builds_for(
        roster: &[RawPlayer],
        vehicles: &Vehicles,
        players: &[Player],
    ) -> Vec<String> {
        let borrowed: Vec<&Player> = players.iter().collect();
        ship_builds_in(roster, vehicles, &borrowed)
            .into_keys()
            .collect()
    }

    #[test]
    fn an_arena_file_marking_an_enemy_as_an_ally_gives_that_enemy_no_build() {
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("King", Relation::Ally, ShipClass::Cruiser),
        ];
        let roster = [seated("Rook", 500_101), seated("King", 500_303)];
        let (seated, sighted) = gated(
            &roster,
            vec![
                recorded_by(ROOK_AVATAR),
                created(500_101, crewed(ROOK_AVATAR, RECORDING_TEAM, CRUISER_BUILD)),
                created(500_303, crewed(KING_AVATAR, OTHER_TEAM, CRUISER_BUILD)),
            ],
        );
        assert_eq!(
            read(&seated, &sighted, &players),
            builds(&[
                ("Rook", learned(CRUISER_BUILD[2])),
                ("King", CaptainBuild::Unknown),
            ])
        );
        assert_eq!(ship_builds_for(&seated, &sighted, &players), ["Rook"]);
    }

    #[test]
    fn an_ally_on_the_recording_team_keeps_its_build_and_no_enemy_vehicle_is_kept() {
        let knight_build: [&[u8]; 6] = [&[], &[], &[4, 6], &[], &[], &[]];
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("Knight", Relation::Ally, ShipClass::Cruiser),
            player("King", Relation::Enemy, ShipClass::Cruiser),
        ];
        let roster = [
            seated("Rook", 500_101),
            seated("Knight", 500_202),
            seated("King", 500_303),
        ];
        let (seated, sighted) = gated(
            &roster,
            vec![
                created(500_303, crewed(KING_AVATAR, OTHER_TEAM, CRUISER_BUILD)),
                recorded_by(ROOK_AVATAR),
                created(500_101, crewed(ROOK_AVATAR, RECORDING_TEAM, CRUISER_BUILD)),
                created(500_202, crewed(KNIGHT_AVATAR, RECORDING_TEAM, knight_build)),
            ],
        );
        assert_eq!(
            sighted.keys().copied().collect::<BTreeSet<i64>>(),
            BTreeSet::from([500_101, 500_202])
        );
        assert_eq!(seated, roster[..2]);
        assert_eq!(
            read(&seated, &sighted, &players),
            builds(&[
                ("Rook", learned(CRUISER_BUILD[2])),
                ("Knight", learned(&[4, 6])),
            ])
        );
        assert_eq!(
            ship_builds_for(&seated, &sighted, &players),
            ["Knight", "Rook"]
        );
    }

    #[test]
    fn no_build_is_given_when_the_recording_team_cannot_be_found() {
        let players = [
            player("Rook", Relation::Me, ShipClass::Cruiser),
            player("Knight", Relation::Ally, ShipClass::Cruiser),
        ];
        let roster = [seated("Rook", 500_101), seated("Knight", 500_202)];
        let fleet = || {
            vec![
                created(500_101, crewed(ROOK_AVATAR, RECORDING_TEAM, CRUISER_BUILD)),
                created(
                    500_202,
                    crewed(KNIGHT_AVATAR, RECORDING_TEAM, CRUISER_BUILD),
                ),
            ]
        };
        let teamless = Vehicle {
            team: None,
            ..crewed(ROOK_AVATAR, RECORDING_TEAM, CRUISER_BUILD)
        };
        let unfound = [
            fleet(),
            [vec![recorded_by(KING_AVATAR)], fleet()].concat(),
            [
                vec![recorded_by(ROOK_AVATAR), recorded_by(KNIGHT_AVATAR)],
                fleet(),
            ]
            .concat(),
            vec![
                recorded_by(ROOK_AVATAR),
                created(500_101, teamless),
                created(
                    500_202,
                    crewed(KNIGHT_AVATAR, RECORDING_TEAM, CRUISER_BUILD),
                ),
            ],
        ];
        for (case, sightings) in unfound.into_iter().enumerate() {
            let (seated, sighted) = gated(&roster, sightings);
            assert!(seated.is_empty(), "{case}");
            assert!(sighted.is_empty(), "{case}");
            assert_eq!(
                read(&seated, &sighted, &players),
                builds(&[
                    ("Rook", CaptainBuild::Unknown),
                    ("Knight", CaptainBuild::Unknown),
                ]),
                "{case}"
            );
            assert!(
                ship_builds_for(&seated, &sighted, &players).is_empty(),
                "{case}"
            );
        }
    }

    #[test]
    fn the_recording_avatar_and_each_vehicle_owner_and_team_are_read_from_the_packets() {
        let base_player = |entity_type| {
            PacketType::BasePlayerCreate(BasePlayerCreatePacket {
                entity_id: EntityId::from(433_574_u32),
                entity_type,
                props: HashMap::new(),
                component_data: Vec::new(),
            })
        };
        let vehicle = PacketType::EntityCreate(EntityCreatePacket {
            entity_id: EntityId::from(433_575_u32),
            spec_idx: 0,
            entity_type: VEHICLE_ENTITY,
            space_id: 0,
            vehicle_id: None,
            position: Vec3 {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            rotation: Rot3 {
                yaw: 0.0,
                pitch: 0.0,
                roll: 0.0,
            },
            state_length: 0,
            props: HashMap::from([
                (OWNER_PROPERTY, ArgValue::Int32(433_574)),
                (TEAM_PROPERTY, ArgValue::Int8(1)),
            ]),
        });
        let version = current_version();
        assert_eq!(
            sighting(&base_player(AVATAR_ENTITY), &version),
            Some(recorded_by(433_574))
        );
        assert_eq!(sighting(&base_player("Account"), &version), None);
        assert_eq!(
            sighting(&vehicle, &version),
            Some(created(
                433_575,
                Vehicle {
                    owner: Some(433_574),
                    team: Some(1),
                    ..Vehicle::default()
                }
            ))
        );
    }

    const ARENA_FILE: &str = include_str!("../arena/fixtures/tempArenaInfo.json");
    const FINISHED_NAME: &str = "20261029_192149_PRSB108-Vladivostok_38_Canada.wowsreplay";
    const VERSION_FOLDER: &str = "15.11.0.0";

    type Looked = (Result<Arc<Sightings>, &'static str>, Vec<Duration>);

    fn arena_in(folder: Option<&Path>) -> ArenaInfo {
        ArenaInfo {
            folder: folder.map(Path::to_path_buf),
            ..info::parse(ARENA_FILE.as_bytes()).unwrap()
        }
    }

    fn battle_in(folder: Option<&Path>) -> Battle {
        let arena = arena_in(folder);
        Battle {
            id: arena.fingerprint(),
            region: None,
            arena,
            stat_source: StatSource::RANDOM,
            karma: crate::model::KarmaState::Off,
            community_karma: crate::model::KarmaState::Off,
            allies: Team::of(Vec::new()),
            enemies: Team::of(Vec::new()),
        }
    }

    fn sources_under(root: &Path) -> Sources {
        Sources {
            specs: Arc::new(SpecCache::default()),
            game_root: root.join("game"),
            watch_root: root.to_path_buf(),
        }
    }

    fn earlier_arena_file() -> String {
        ARENA_FILE.replace("29.10.2026 19:21:49", "28.10.2026 18:02:11")
    }

    fn holding(folder: &Path, arena_file: &str, replay: Option<&[u8]>) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join(info::FILE_NAME), arena_file).unwrap();
        if let Some(stream) = replay {
            fs::write(folder.join(REPLAY_FILE_NAME), stream).unwrap();
        }
    }

    fn reader() -> CaptainReader {
        CaptainReader::default()
    }

    fn remembering(battle: &Battle) -> (CaptainReader, Arc<Sightings>) {
        let sightings = Arc::new(Sightings {
            build: 13_699_633,
            version: current_version(),
            roster: Vec::new(),
            vehicles: Vehicles::new(),
        });
        let reader = CaptainReader {
            remembered: Mutex::new(Some(Remembered {
                battle_id: battle.id.clone(),
                length: 1,
                sightings: Arc::clone(&sightings),
            })),
            ..CaptainReader::default()
        };
        (reader, sightings)
    }

    async fn looked_up_while(
        reader: &CaptainReader,
        root: &Path,
        battle: &Battle,
        on_pause: impl Fn(),
    ) -> Looked {
        let pauses = RefCell::new(Vec::new());
        let found = reader
            .sightings_pausing(&sources_under(root), battle, |wait| {
                on_pause();
                pauses.borrow_mut().push(wait);
                future::ready(())
            })
            .await;
        (found, pauses.into_inner())
    }

    async fn looked_up(reader: &CaptainReader, root: &Path, battle: &Battle) -> Looked {
        looked_up_while(reader, root, battle, || {}).await
    }

    fn is_remembered(
        found: &Result<Arc<Sightings>, &'static str>,
        remembered: &Arc<Sightings>,
    ) -> bool {
        found
            .as_ref()
            .is_ok_and(|sightings| Arc::ptr_eq(sightings, remembered))
    }

    #[test]
    fn the_finished_replay_is_named_from_the_battle_start_the_ship_and_the_map() {
        assert_eq!(
            finished_replay_name(&arena_in(None)).as_deref(),
            Some(FINISHED_NAME)
        );
        let zigzag = ArenaInfo {
            started_at: "2026-12-12T14:57:32".into(),
            player_vehicle: "PVSD010-20-de-Julio".into(),
            map_name: "spaces/45_Zigzag".into(),
            ..arena_in(None)
        };
        assert_eq!(
            finished_replay_name(&zigzag).as_deref(),
            Some("20261212_145732_PVSD010-20-de-Julio_45_Zigzag.wowsreplay")
        );
        for unnamed in [
            ArenaInfo {
                started_at: "29.10.2026 19:21:49".into(),
                ..arena_in(None)
            },
            ArenaInfo {
                player_vehicle: "../PRSB108-Vladivostok".into(),
                ..arena_in(None)
            },
            ArenaInfo {
                player_vehicle: "PASB001-X:stream".into(),
                ..arena_in(None)
            },
            ArenaInfo {
                map_name: "spaces/..\\Canada".into(),
                ..arena_in(None)
            },
            ArenaInfo {
                player_vehicle: String::new(),
                ..arena_in(None)
            },
            ArenaInfo {
                map_name: String::new(),
                ..arena_in(None)
            },
        ] {
            assert_eq!(finished_replay_name(&unnamed), None, "{unnamed:?}");
        }
    }

    #[test]
    fn a_retry_comes_every_three_seconds_and_the_last_ninety_seconds_after_the_first_try() {
        let pauses: Vec<Duration> = (0..).map_while(pause_before_retry).collect();
        assert_eq!(pauses, vec![Duration::from_secs(3); 30]);
        assert_eq!(pauses.iter().sum::<Duration>(), Duration::from_secs(90));
    }

    #[test]
    fn a_live_replay_not_readable_yet_is_tried_again_and_every_other_failure_is_final() {
        let replay = Path::new(REPLAY_FILE_NAME);
        for message in [REPLAY_UNREADABLE, ROSTER_NOT_WRITTEN] {
            assert!(
                matches!(after_failed_read(Stage::Live, replay, message), Attempt::Pending(miss) if miss.message == message),
                "{message}"
            );
        }
        assert!(matches!(
            after_failed_read(Stage::Live, replay, GAME_FILES_UNREADABLE),
            Attempt::Failed(miss) if miss.message == GAME_FILES_UNREADABLE
        ));
        for message in [REPLAY_UNREADABLE, ROSTER_NOT_WRITTEN, GAME_FILES_UNREADABLE] {
            assert!(
                matches!(after_failed_read(Stage::Finished, replay, message), Attempt::Failed(miss) if miss.message == message),
                "{message}"
            );
        }
    }

    fn read_through(answers: Vec<ArenaFile>) -> (ArenaFile, usize, usize) {
        let remaining = RefCell::new(answers.into_iter());
        let reads = Cell::new(0);
        let pauses = Cell::new(0);
        let settled = patiently(
            ARENA_READ_ATTEMPTS,
            || pauses.set(pauses.get() + 1),
            || {
                reads.set(reads.get() + 1);
                remaining.borrow_mut().next().unwrap_or(ArenaFile::Missing)
            },
        );
        (settled, reads.get(), pauses.get())
    }

    #[test]
    fn an_arena_file_still_being_written_is_read_again_briefly_and_a_missing_one_is_not() {
        let written = || ArenaFile::Written {
            meta: ARENA_FILE.as_bytes().to_vec(),
            arena: arena_in(None),
        };
        let unsettled = || ArenaFile::Unsettled("tempArenaInfo.json is not valid JSON yet".into());

        let (settled, reads, pauses) = read_through(vec![unsettled(), written()]);
        assert!(matches!(settled, ArenaFile::Written { .. }));
        assert_eq!((reads, pauses), (2, 1));

        let (settled, reads, pauses) = read_through((0..5).map(|_| unsettled()).collect());
        assert!(matches!(settled, ArenaFile::Unsettled(_)));
        assert_eq!(
            (reads, pauses),
            (ARENA_READ_ATTEMPTS, ARENA_READ_ATTEMPTS - 1)
        );

        let (settled, reads, pauses) = read_through(vec![ArenaFile::Missing, written()]);
        assert!(matches!(settled, ArenaFile::Missing));
        assert_eq!((reads, pauses), (1, 0));
    }

    #[test]
    fn the_folder_the_watcher_named_is_read_before_any_other_holding_the_battle() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(root.path(), ARENA_FILE, Some(b"stream at the top"));
        holding(&named, ARENA_FILE, Some(b"stream in the version folder"));
        let arena = arena_in(Some(&named));

        let Some(Located::Live(found)) = in_battle_folder(&arena) else {
            panic!("the named folder holds this battle");
        };
        assert_eq!(found.replay, named.join(REPLAY_FILE_NAME));
        assert_eq!(found.meta, ARENA_FILE.as_bytes());
        let Located::Live(searched_first) = searched(root.path(), &arena) else {
            panic!("the search finds this battle");
        };
        assert_eq!(searched_first.replay, root.path().join(REPLAY_FILE_NAME));
    }

    #[test]
    fn a_named_folder_that_no_longer_holds_the_battle_falls_back_to_the_search() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        let elsewhere = root.path().join("15.10.0.0");
        holding(&named, &earlier_arena_file(), Some(b"another battle"));
        holding(&elsewhere, ARENA_FILE, Some(b"this battle"));
        let arena = arena_in(Some(&named));

        assert!(in_battle_folder(&arena).is_none());
        let Located::Live(found) = searched(root.path(), &arena) else {
            panic!("the search finds this battle");
        };
        assert_eq!(found.replay, elsewhere.join(REPLAY_FILE_NAME));
    }

    #[test]
    fn the_search_prefers_a_folder_whose_replay_has_appeared() {
        let root = tempfile::tempdir().unwrap();
        let elsewhere = root.path().join(VERSION_FOLDER);
        holding(root.path(), ARENA_FILE, None);
        holding(&elsewhere, ARENA_FILE, Some(b"this battle"));

        let Located::Live(found) = searched(root.path(), &arena_in(None)) else {
            panic!("the search finds this battle");
        };
        assert_eq!(found.replay, elsewhere.join(REPLAY_FILE_NAME));
        assert!(matches!(
            searched(&elsewhere.join("empty"), &arena_in(None)),
            Located::Gone
        ));
    }

    #[tokio::test]
    async fn what_was_read_answers_once_the_battle_files_are_deleted() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        fs::create_dir(&named).unwrap();
        fs::write(named.join(FINISHED_NAME), b"not a replay").unwrap();
        let battle = battle_in(Some(&named));
        let (reader, remembered) = remembering(&battle);

        let (found, pauses) = looked_up(&reader, root.path(), &battle).await;

        assert!(is_remembered(&found, &remembered));
        assert!(pauses.is_empty());
    }

    #[tokio::test]
    async fn what_was_read_answers_when_the_replay_is_deleted_before_the_arena_file() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, ARENA_FILE, None);
        let battle = battle_in(Some(&named));
        let (reader, remembered) = remembering(&battle);

        let (found, pauses) = looked_up(&reader, root.path(), &battle).await;

        assert!(is_remembered(&found, &remembered));
        assert!(pauses.is_empty());
    }

    #[tokio::test]
    async fn what_was_read_answers_when_the_grown_replay_cannot_be_read_again() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, ARENA_FILE, Some(b"grown since it was read"));
        let battle = battle_in(Some(&named));
        let (reader, remembered) = remembering(&battle);

        let (found, pauses) = looked_up(&reader, root.path(), &battle).await;

        assert!(is_remembered(&found, &remembered));
        assert!(pauses.is_empty());
    }

    #[tokio::test]
    async fn a_finished_battle_whose_replay_is_not_written_yet_says_the_game_is_still_finishing() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        fs::create_dir(&named).unwrap();

        let (found, pauses) = looked_up(&reader(), root.path(), &battle_in(Some(&named))).await;

        assert_eq!(found.err(), Some(REPLAY_STILL_FINISHING));
        assert!(pauses.is_empty());
    }

    #[tokio::test]
    async fn a_finished_battle_reads_its_replay_from_the_named_folder_once_the_temp_files_are_gone()
    {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        fs::create_dir(&named).unwrap();
        fs::write(named.join(FINISHED_NAME), b"not a replay").unwrap();

        let (found, pauses) = looked_up(&reader(), root.path(), &battle_in(Some(&named))).await;

        assert_eq!(found.err(), Some(REPLAY_UNREADABLE));
        assert!(pauses.is_empty());
    }

    #[tokio::test]
    async fn a_live_battle_whose_replay_has_not_appeared_is_tried_every_three_seconds_for_ninety_seconds()
     {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, ARENA_FILE, None);

        let (found, pauses) = looked_up(&reader(), root.path(), &battle_in(Some(&named))).await;

        assert_eq!(found.err(), Some(REPLAY_MISSING));
        assert_eq!(pauses, vec![Duration::from_secs(3); 30]);
    }

    #[tokio::test]
    async fn lookups_for_one_battle_at_the_same_time_share_one_round_of_retries() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, ARENA_FILE, None);
        let battle = battle_in(Some(&named));
        let reader = reader();

        let ((first, first_pauses), (second, second_pauses)) = futures::join!(
            looked_up(&reader, root.path(), &battle),
            looked_up(&reader, root.path(), &battle)
        );

        assert_eq!(first.err(), Some(REPLAY_MISSING));
        assert_eq!(second.err(), Some(REPLAY_MISSING));
        assert_eq!(first_pauses.len() + second_pauses.len(), 30);
    }

    #[tokio::test]
    async fn a_lookup_after_the_shared_one_finished_starts_afresh() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, ARENA_FILE, None);
        let battle = battle_in(Some(&named));
        let reader = reader();

        let (_, first_pauses) = looked_up(&reader, root.path(), &battle).await;
        let (_, second_pauses) = looked_up(&reader, root.path(), &battle).await;

        assert_eq!(first_pauses.len(), 30);
        assert_eq!(second_pauses.len(), 30);
    }

    #[tokio::test]
    async fn an_arena_file_that_cannot_be_read_yet_is_waited_for_rather_than_taken_as_gone() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, "{\"vehicles\": [", None);
        let arena_file = named.join(info::FILE_NAME);

        let (found, pauses) =
            looked_up_while(&reader(), root.path(), &battle_in(Some(&named)), || {
                fs::remove_file(&arena_file).unwrap_or_default();
            })
            .await;

        assert_eq!(found.err(), Some(REPLAY_STILL_FINISHING));
        assert_eq!(pauses, vec![Duration::from_secs(3)]);
    }

    #[tokio::test]
    async fn waiting_ends_as_soon_as_the_battle_files_are_gone() {
        let root = tempfile::tempdir().unwrap();
        let named = root.path().join(VERSION_FOLDER);
        holding(&named, ARENA_FILE, None);
        let arena_file = named.join(info::FILE_NAME);

        let (found, pauses) =
            looked_up_while(&reader(), root.path(), &battle_in(Some(&named)), || {
                fs::remove_file(&arena_file).unwrap_or_default();
            })
            .await;

        assert_eq!(found.err(), Some(REPLAY_STILL_FINISHING));
        assert_eq!(pauses, vec![Duration::from_secs(3)]);
    }

    #[tokio::test]
    async fn a_battle_no_folder_holds_is_missing_at_once_when_the_watcher_named_none() {
        let root = tempfile::tempdir().unwrap();
        holding(root.path(), &earlier_arena_file(), Some(b"another battle"));

        let (found, pauses) = looked_up(&reader(), root.path(), &battle_in(None)).await;

        assert_eq!(found.err(), Some(REPLAY_MISSING));
        assert!(pauses.is_empty());
    }
}
