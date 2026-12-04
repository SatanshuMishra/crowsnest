use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::Read;
use std::iter;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use tokio::sync::{Mutex, oneshot};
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
use crate::model::{ArenaInfo, Battle, CaptainBuild, CaptainReport, Player, ShipClass};

pub const REPLAY_MISSING: &str = "Crowsnest could not find this battle’s replay file.";
pub const REPLAY_UNREADABLE: &str = "Crowsnest could not read this battle’s replay file.";
pub const GAME_FILES_UNREADABLE: &str =
    "Crowsnest could not read the game files for this battle’s game version.";
pub const ROSTER_NOT_WRITTEN: &str =
    "The game has not written this battle’s player list yet. Open this tab again in a moment.";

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

struct Remembered {
    battle_id: String,
    length: u64,
    sightings: Arc<Sightings>,
}

#[derive(Default)]
pub struct CaptainReader(Mutex<Option<Remembered>>);

impl CaptainReader {
    pub async fn report(
        &self,
        specs: Arc<SpecCache>,
        game_root: PathBuf,
        watch_root: PathBuf,
        battle: Battle,
    ) -> Result<CaptainReport, &'static str> {
        let sightings = self
            .sightings(specs, game_root, watch_root, &battle)
            .await?;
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
        let sightings = self
            .sightings(specs, game_root, watch_root, &battle)
            .await?;
        Ok(AlliedBuilds {
            battle_id: battle.id.clone(),
            version: sightings.version,
            ships: ship_builds_in(&sightings.roster, &sightings.vehicles, &players_of(&battle)),
        })
    }

    async fn sightings(
        &self,
        specs: Arc<SpecCache>,
        game_root: PathBuf,
        watch_root: PathBuf,
        battle: &Battle,
    ) -> Result<Arc<Sightings>, &'static str> {
        let arena = battle.arena.clone();
        let source = tokio::task::spawn_blocking(move || locate(&watch_root, &arena))
            .await
            .ok()
            .flatten()
            .ok_or(REPLAY_MISSING)?;
        let mut remembered = self.0.lock().await;
        let unchanged = remembered
            .as_ref()
            .filter(|memo| memo.battle_id == battle.id && memo.length == source.length)
            .map(|memo| Arc::clone(&memo.sightings));
        if let Some(sightings) = unchanged {
            return Ok(sightings);
        }
        let length = source.length;
        let sightings = Arc::new(read_off_thread(specs, game_root, source).await?);
        *remembered = Some(Remembered {
            battle_id: battle.id.clone(),
            length,
            sightings: Arc::clone(&sightings),
        });
        Ok(sightings)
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

fn locate(watch_root: &Path, arena: &ArenaInfo) -> Option<ReplaySource> {
    battle_folders(watch_root, arena)
        .into_iter()
        .find_map(|(folder, meta)| {
            let replay = folder.join(REPLAY_FILE_NAME);
            let length = fs::metadata(&replay).ok()?.len();
            Some(ReplaySource {
                replay,
                meta,
                length,
            })
        })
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
    use pickled::Value;
    use wows_replays::packet2::{BasePlayerCreatePacket, EntityCreatePacket, Rot3, Vec3};
    use wows_replays::types::EntityId;

    use super::*;
    use crate::model::{PlayerStats, Relation, Ship};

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
}
