use std::cell::OnceCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::iter;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use wows_replays::ReplayFile;
use wows_replays::packet2::{EntityCreatePacket, PacketType, Parser};
use wowsunpack::data::Version;
use wowsunpack::game_data::load_game_resources;
use wowsunpack::rpc::entitydefs::EntitySpec;
use wowsunpack::rpc::typedefs::ArgValue;

use super::model::{ChartCap, ChartLayout};
use crate::arena::division::REPLAY_FILE_NAME;

const SEED_JSON: &str = include_str!("layouts-seed.json");
const STORE_FORMAT: u32 = 1;
const STAGED_EXTENSION: &str = "tmp";
const NEW_REPLAYS_PER_CALL: usize = 300;
const REPLAY_EXTENSION: &str = "wowsreplay";
const REPLAY_PREFIX_BYTES: u64 = 1 << 20;
const LAYOUT_SECONDS: f32 = 20.0;
const ZONE_ENTITY: &str = "InteractiveZone";
const LOGIC_ENTITY: &str = "BattleLogic";
const COMPONENTS_PROPERTY: &str = "componentsState";
const CONTROL_POINT: &str = "controlPoint";
const POINT_INDEX: &str = "index";
const POINT_KIND: &str = "type";
const TEAM_PROPERTY: &str = "teamId";
const RADIUS_PROPERTY: &str = "radius";
const BORDER_PROPERTY: &str = "mapBorder";
const BORDER_PARAMS: &str = "paramsId";
const BORDER_UNITS: [(u32, f64); 9] = [
    (4_285_319_088, 600.0),
    (4_286_367_664, 3000.0),
    (4_287_416_240, 1600.0),
    (4_288_464_816, 1800.0),
    (4_289_513_392, 1400.0),
    (4_290_561_968, 1200.0),
    (4_291_610_544, 1000.0),
    (4_292_659_120, 400.0),
    (4_293_707_696, 800.0),
];
const TENTHS_PER_UNIT: f64 = 10.0;
const KM_PER_UNIT: f64 = 0.03;
const METRES_PER_KM: f64 = 1000.0;
const BASE_KIND: u8 = 5;

static SEED: LazyLock<Vec<RawLayout>> = LazyLock::new(|| {
    serde_json::from_str(SEED_JSON).unwrap_or_else(|error| {
        log::warn!("the bundled cap layouts did not load: {error}");
        Vec::new()
    })
});

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawCap {
    pub index: i32,
    pub x: f64,
    pub z: f64,
    pub radius: f64,
    pub kind: u8,
    pub team: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawLayout {
    pub map_id: String,
    pub mode_id: String,
    pub caps: Vec<RawCap>,
    pub border: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Store {
    version: u32,
    seen: BTreeMap<String, u64>,
    layouts: Vec<RawLayout>,
}

struct FoundReplay {
    path: PathBuf,
    name: String,
    modified: u64,
}

enum Reading {
    Settled(Option<RawLayout>),
    Deferred,
}

enum Sighting {
    Cap(RawCap),
    Border(Option<f64>),
}

struct GameSpecs<'a> {
    game_root: &'a Path,
    version: &'a Version,
    loaded: OnceCell<Option<Vec<EntitySpec>>>,
}

pub fn seed_layouts() -> Vec<RawLayout> {
    SEED.clone()
}

pub fn harvest(
    store_file: &Path,
    replays_dir: &Path,
    game_root: &Path,
    version: &Version,
) -> Vec<RawLayout> {
    let stored = read_store(store_file);
    let Some(build) = version.build_number() else {
        log::warn!("cap layouts were not harvested: the game version names no build");
        return stored.layouts;
    };
    let found = unseen_replays(replays_dir, &stored.seen);
    if found.is_empty() {
        return stored.layouts;
    }
    let specs = GameSpecs {
        game_root,
        version,
        loaded: OnceCell::new(),
    };
    let readings = found
        .into_iter()
        .map(|replay| {
            let reading = read_guarded(&replay, build, &specs);
            (replay, reading)
        })
        .collect();
    let updated = stored.updated_with(readings);
    if let Err(error) = write_store(store_file, &updated) {
        log::warn!(
            "harvested cap layouts were not saved to {}: {error}",
            store_file.display()
        );
    }
    updated.layouts
}

pub fn chart_layouts(
    seed: &[RawLayout],
    harvested: &[RawLayout],
    space_units: &HashMap<String, f64>,
) -> Vec<ChartLayout> {
    merged(seed, harvested)
        .into_iter()
        .filter_map(|layout| {
            let units = *space_units.get(&layout.map_id)?;
            Some(chart_layout(layout, units))
        })
        .collect()
}

pub fn map_borders(seed: &[RawLayout], harvested: &[RawLayout]) -> HashMap<String, f64> {
    borders_by_map(seed)
        .into_iter()
        .chain(borders_by_map(harvested))
        .collect()
}

impl Store {
    fn empty() -> Self {
        Self {
            version: STORE_FORMAT,
            seen: BTreeMap::new(),
            layouts: Vec::new(),
        }
    }

    fn updated_with(self, readings: Vec<(FoundReplay, Reading)>) -> Self {
        let Self { seen, layouts, .. } = self;
        let settled: Vec<(FoundReplay, Option<RawLayout>)> = readings
            .into_iter()
            .filter_map(|(replay, reading)| match reading {
                Reading::Settled(layout) => Some((replay, layout)),
                Reading::Deferred => None,
            })
            .collect();
        let seen = seen
            .into_iter()
            .chain(
                settled
                    .iter()
                    .map(|(replay, _)| (replay.name.clone(), replay.modified)),
            )
            .collect();
        let oldest_first: Vec<RawLayout> = settled
            .into_iter()
            .rev()
            .filter_map(|(_, layout)| layout)
            .collect();
        Self {
            version: STORE_FORMAT,
            seen,
            layouts: merged(&layouts, &oldest_first),
        }
    }
}

impl GameSpecs<'_> {
    fn get(&self) -> Option<&[EntitySpec]> {
        self.loaded
            .get_or_init(|| load_specs(self.game_root, self.version))
            .as_deref()
    }
}

fn read_store(store_file: &Path) -> Store {
    let text = match fs::read_to_string(store_file) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Store::empty(),
        Err(error) => {
            log::warn!(
                "harvested cap layouts were not read from {}: {error}",
                store_file.display()
            );
            return Store::empty();
        }
    };
    match serde_json::from_str::<Store>(&text) {
        Ok(store) if store.version == STORE_FORMAT => store,
        Ok(store) => {
            log::warn!(
                "harvested cap layouts start afresh: the store has format {}, not {STORE_FORMAT}",
                store.version
            );
            Store::empty()
        }
        Err(error) => {
            log::warn!("harvested cap layouts start afresh: the store did not parse: {error}");
            Store::empty()
        }
    }
}

fn write_store(store_file: &Path, store: &Store) -> io::Result<()> {
    if let Some(folder) = store_file.parent() {
        fs::create_dir_all(folder)?;
    }
    let staged = store_file.with_extension(STAGED_EXTENSION);
    fs::write(
        &staged,
        serde_json::to_string(store).map_err(io::Error::other)?,
    )?;
    fs::rename(&staged, store_file)
}

fn unseen_replays(replays_dir: &Path, seen: &BTreeMap<String, u64>) -> Vec<FoundReplay> {
    let mut unseen: Vec<FoundReplay> = iter::once(replays_dir.to_path_buf())
        .chain(subfolders(replays_dir))
        .flat_map(|folder| replays_in(&folder))
        .filter(|replay| seen.get(&replay.name) != Some(&replay.modified))
        .collect();
    unseen.sort_by(|newer, older| {
        older
            .modified
            .cmp(&newer.modified)
            .then_with(|| older.name.cmp(&newer.name))
    });
    unseen.truncate(NEW_REPLAYS_PER_CALL);
    unseen
}

fn subfolders(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .map(|entry| entry.path())
        .collect()
}

fn replays_in(folder: &Path) -> Vec<FoundReplay> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let metadata = entry.metadata().ok()?;
            (metadata.is_file() && is_finished_replay(&name)).then(|| FoundReplay {
                path: entry.path(),
                modified: modified_seconds(&metadata),
                name,
            })
        })
        .collect()
}

fn is_finished_replay(name: &str) -> bool {
    !name.eq_ignore_ascii_case(REPLAY_FILE_NAME)
        && Path::new(name)
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case(REPLAY_EXTENSION))
}

fn modified_seconds(metadata: &Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |age| age.as_secs())
}

fn read_guarded(replay: &FoundReplay, build: u32, specs: &GameSpecs<'_>) -> Reading {
    panic::catch_unwind(AssertUnwindSafe(|| read_replay(replay, build, specs))).unwrap_or_else(
        |_| {
            log::warn!(
                "no cap layout was read from {}: the replay is in a shape Crowsnest cannot read",
                replay.name
            );
            Reading::Settled(None)
        },
    )
}

fn read_replay(replay: &FoundReplay, build: u32, specs: &GameSpecs<'_>) -> Reading {
    let Some((prefix, meta)) = read_prefix(&replay.path).and_then(|bytes| {
        ReplayFile::meta_from_bytes(&bytes)
            .ok()
            .map(|meta| (bytes, meta))
    }) else {
        log::warn!(
            "no cap layout was read from {}: the replay did not open",
            replay.name
        );
        return Reading::Settled(None);
    };
    let Some(recorded) = Version::try_from_client_exe(&meta.clientVersionFromExe) else {
        log::warn!(
            "no cap layout was read from {}: the replay names no game version",
            replay.name
        );
        return Reading::Settled(None);
    };
    match recorded
        .build_number()
        .map(|recorded_build| recorded_build.cmp(&build))
    {
        Some(Ordering::Equal) => specs.get().map_or(Reading::Deferred, |specs| {
            Reading::Settled(
                ReplayFile::from_partial_bytes(&prefix)
                    .ok()
                    .and_then(|opened| layout_in(&opened, specs, recorded)),
            )
        }),
        Some(Ordering::Greater) => Reading::Deferred,
        Some(Ordering::Less) | None => Reading::Settled(None),
    }
}

fn read_prefix(path: &Path) -> Option<Vec<u8>> {
    let mut prefix = Vec::new();
    File::open(path)
        .ok()?
        .take(REPLAY_PREFIX_BYTES)
        .read_to_end(&mut prefix)
        .ok()?;
    Some(prefix)
}

fn load_specs(game_root: &Path, version: &Version) -> Option<Vec<EntitySpec>> {
    match panic::catch_unwind(AssertUnwindSafe(|| load_game_resources(game_root, version))) {
        Ok(Ok(resources)) => Some(resources.specs),
        Ok(Err(error)) => {
            log::warn!(
                "cap layouts were not harvested: the game’s entity definitions did not load: {error}"
            );
            None
        }
        Err(_) => {
            log::warn!(
                "cap layouts were not harvested: this game build’s entity definitions are in a shape Crowsnest cannot read"
            );
            None
        }
    }
}

fn layout_in(replay: &ReplayFile, specs: &[EntitySpec], version: Version) -> Option<RawLayout> {
    let sightings = sightings_in(specs, version, replay.packet_data());
    let caps: Vec<RawCap> = sightings
        .iter()
        .filter_map(|sighting| match sighting {
            Sighting::Cap(cap) => Some((cap.index, cap.clone())),
            Sighting::Border(_) => None,
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect();
    let border = sightings
        .iter()
        .find_map(|sighting| match sighting {
            Sighting::Border(border) => Some(*border),
            Sighting::Cap(_) => None,
        })
        .flatten();
    let map_id = replay
        .meta
        .mapName
        .rsplit('/')
        .next()
        .filter(|map_id| !map_id.is_empty())?;
    let mode_id = Some(replay.meta.scenario.as_str()).filter(|mode_id| !mode_id.is_empty())?;
    (!caps.is_empty()).then(|| RawLayout {
        map_id: map_id.to_owned(),
        mode_id: mode_id.to_owned(),
        caps,
        border,
    })
}

fn sightings_in(specs: &[EntitySpec], version: Version, packets: &[u8]) -> Vec<Sighting> {
    let mut parser = Parser::with_version(specs, version);
    let mut remaining = packets;
    iter::from_fn(|| {
        (!remaining.is_empty())
            .then(|| parser.parse_packet(&mut remaining).ok())
            .flatten()
    })
    .take_while(|packet| packet.clock.0 <= LAYOUT_SECONDS)
    .filter_map(|packet| sighting(&packet.payload))
    .collect()
}

fn sighting(payload: &PacketType<'_, '_>) -> Option<Sighting> {
    match payload {
        PacketType::EntityCreate(created) if created.entity_type == ZONE_ENTITY => {
            cap_in(created).map(Sighting::Cap)
        }
        PacketType::EntityCreate(created) if created.entity_type == LOGIC_ENTITY => {
            Some(Sighting::Border(border_in(created)))
        }
        _ => None,
    }
}

fn field<'v, 'a>(value: &'v ArgValue<'a>, name: &str) -> Option<&'v ArgValue<'a>> {
    match value {
        ArgValue::FixedDict(fields) | ArgValue::NullableFixedDict(Some(fields)) => fields.get(name),
        _ => None,
    }
}

fn cap_in(created: &EntityCreatePacket<'_>) -> Option<RawCap> {
    let point = field(created.props.get(COMPONENTS_PROPERTY)?, CONTROL_POINT)?;
    let radius = created.props.get(RADIUS_PROPERTY)?.as_f32()?;
    let placed = [created.position.x, created.position.z, radius];
    if !placed.iter().all(|value| value.is_finite()) || radius <= 0.0 {
        return None;
    }
    Some(RawCap {
        index: field(point, POINT_INDEX)?.as_i32()?,
        x: to_tenth(created.position.x),
        z: to_tenth(created.position.z),
        radius: to_tenth(radius),
        kind: u8::try_from(field(point, POINT_KIND)?.as_u32()?).ok()?,
        team: created.props.get(TEAM_PROPERTY)?.as_i32()?,
    })
}

fn border_in(created: &EntityCreatePacket<'_>) -> Option<f64> {
    let params_id = field(created.props.get(BORDER_PROPERTY)?, BORDER_PARAMS)?.as_u32()?;
    BORDER_UNITS
        .iter()
        .find(|(known, _)| *known == params_id)
        .map(|(_, units)| *units)
}

fn to_tenth(units: f32) -> f64 {
    (f64::from(units) * TENTHS_PER_UNIT).round() / TENTHS_PER_UNIT
}

fn merged(older: &[RawLayout], newer: &[RawLayout]) -> Vec<RawLayout> {
    older
        .iter()
        .chain(newer)
        .map(|layout| {
            (
                (layout.map_id.clone(), layout.mode_id.clone()),
                layout.clone(),
            )
        })
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

fn chart_layout(layout: RawLayout, units: f64) -> ChartLayout {
    let half = units / 2.0;
    let by_index: BTreeMap<i32, RawCap> = layout
        .caps
        .into_iter()
        .map(|cap| (cap.index, cap))
        .collect();
    ChartLayout {
        map_id: layout.map_id,
        mode_id: layout.mode_id,
        caps: by_index
            .values()
            .filter_map(|cap| chart_cap(cap, half))
            .collect(),
    }
}

fn chart_cap(cap: &RawCap, half: f64) -> Option<ChartCap> {
    Some(ChartCap {
        letter: cap_letter(cap.index)?,
        x: to_km(cap.x + half),
        y: to_km(half - cap.z),
        r: to_km(cap.radius),
        base: cap.kind == BASE_KIND,
        team: cap.team,
    })
}

fn cap_letter(index: i32) -> Option<String> {
    let offset = usize::try_from(index).ok()?;
    (b'A'..=b'Z')
        .nth(offset)
        .map(|letter| char::from(letter).to_string())
}

fn to_km(units: f64) -> f64 {
    (units * KM_PER_UNIT * METRES_PER_KM).round() / METRES_PER_KM
}

fn borders_by_map(layouts: &[RawLayout]) -> HashMap<String, f64> {
    let map_ids: BTreeSet<&str> = layouts
        .iter()
        .map(|layout| layout.map_id.as_str())
        .collect();
    map_ids
        .into_iter()
        .filter_map(|map_id| {
            let borders: Vec<f64> = layouts
                .iter()
                .filter(|layout| layout.map_id == map_id)
                .filter_map(|layout| layout.border)
                .collect();
            most_common(&borders).map(|border| (map_id.to_owned(), border))
        })
        .collect()
}

fn most_common(borders: &[f64]) -> Option<f64> {
    let tally = |border: f64| borders.iter().filter(|other| **other == border).count();
    borders
        .iter()
        .copied()
        .max_by(|one, other| tally(*one).cmp(&tally(*other)).then(one.total_cmp(other)))
}

#[cfg(test)]
mod tests {
    use std::fs::FileTimes;
    use std::thread;
    use std::time::{Duration, SystemTime};

    use super::*;
    use crate::arena::division::PARSER_STACK;
    use crate::game::config::client_version;

    const RECORDED: SystemTime = SystemTime::UNIX_EPOCH;
    const VERSION_FOLDER: &str = "15.11.0.0";
    const GAME_ROOT: &str = "C:/Games/World_of_Warships";

    fn cap(index: i32, x: f64, z: f64, radius: f64, kind: u8, team: i32) -> RawCap {
        RawCap {
            index,
            x,
            z,
            radius,
            kind,
            team,
        }
    }

    fn layout(map_id: &str, mode_id: &str, caps: Vec<RawCap>, border: Option<f64>) -> RawLayout {
        RawLayout {
            map_id: map_id.to_owned(),
            mode_id: mode_id.to_owned(),
            caps,
            border,
        }
    }

    fn drawn_cap(letter: &str, x: f64, y: f64, r: f64, base: bool, team: i32) -> ChartCap {
        ChartCap {
            letter: letter.to_owned(),
            x,
            y,
            r,
            base,
            team,
        }
    }

    fn units(sizes: &[(&str, f64)]) -> HashMap<String, f64> {
        sizes
            .iter()
            .map(|(map_id, size)| ((*map_id).to_owned(), *size))
            .collect()
    }

    fn installed() -> Version {
        Version::try_from_client_exe("15,11,0,13699633").expect("a well-formed client version")
    }

    fn write_replay(folder: &Path, name: &str, recorded_after: u64) {
        let path = folder.join(name);
        fs::write(&path, b"not a replay").expect("the replay is written");
        File::options()
            .write(true)
            .open(&path)
            .and_then(|file| {
                file.set_times(
                    FileTimes::new().set_modified(RECORDED + Duration::from_secs(recorded_after)),
                )
            })
            .expect("the replay is dated");
    }

    fn replay_name(order: u64) -> String {
        format!("{order:05}_ship_map.wowsreplay")
    }

    fn replays_folder(root: &Path, count: u64) -> PathBuf {
        let replays = root.join("replays");
        let versioned = replays.join(VERSION_FOLDER);
        fs::create_dir_all(&versioned).expect("the replay folders are made");
        (0..count).for_each(|order| {
            let folder = if order % 2 == 0 { &replays } else { &versioned };
            write_replay(folder, &replay_name(order), 1_000 + order);
        });
        write_replay(&versioned, REPLAY_FILE_NAME, 1_000_000);
        replays
    }

    fn seen_in(store_file: &Path) -> BTreeMap<String, u64> {
        let text = fs::read_to_string(store_file).expect("the store is written");
        let store: serde_json::Value = serde_json::from_str(&text).expect("the store parses");
        serde_json::from_value(store["seen"].clone()).expect("the store lists seen replays")
    }

    #[test]
    fn caps_convert_to_the_kilometres_the_mock_up_draws() {
        let raw = [
            layout(
                "35_NE_north_winter",
                "domination_4point",
                vec![
                    cap(0, -330.0, 225.0, 110.0, 1, 0),
                    cap(1, -330.0, -225.0, 110.0, 1, 1),
                    cap(2, -16.0, 0.0, 80.0, 1, -1),
                    cap(3, 374.0, 3.0, 95.0, 1, -1),
                ],
                Some(1600.0),
            ),
            layout(
                "38_Canada",
                "domination_2point",
                vec![
                    cap(0, -90.0, 310.0, 180.0, 5, 0),
                    cap(1, -90.0, -310.0, 180.0, 5, 1),
                ],
                Some(1600.0),
            ),
        ];
        let sizes = units(&[("35_NE_north_winter", 1600.0), ("38_Canada", 1600.0)]);

        assert_eq!(
            chart_layouts(&raw, &[], &sizes),
            vec![
                ChartLayout {
                    map_id: "35_NE_north_winter".to_owned(),
                    mode_id: "domination_4point".to_owned(),
                    caps: vec![
                        drawn_cap("A", 14.1, 17.25, 3.3, false, 0),
                        drawn_cap("B", 14.1, 30.75, 3.3, false, 1),
                        drawn_cap("C", 23.52, 24.0, 2.4, false, -1),
                        drawn_cap("D", 35.22, 23.91, 2.85, false, -1),
                    ],
                },
                ChartLayout {
                    map_id: "38_Canada".to_owned(),
                    mode_id: "domination_2point".to_owned(),
                    caps: vec![
                        drawn_cap("A", 21.3, 14.7, 5.4, true, 0),
                        drawn_cap("B", 21.3, 33.3, 5.4, true, 1),
                    ],
                },
            ]
        );
    }

    #[test]
    fn caps_are_lettered_and_ordered_by_their_index() {
        let raw = [layout(
            "01_map",
            "domination_3point",
            vec![
                cap(2, 300.0, 0.0, 100.0, 1, -1),
                cap(0, -300.0, 0.0, 100.0, 1, -1),
                cap(1, 0.0, 0.0, 100.0, 1, -1),
            ],
            None,
        )];

        let caps = &chart_layouts(&raw, &[], &units(&[("01_map", 1000.0)]))[0].caps;

        assert_eq!(
            caps.iter()
                .map(|cap| (cap.letter.as_str(), cap.x))
                .collect::<Vec<_>>(),
            vec![("A", 6.0), ("B", 15.0), ("C", 24.0)]
        );
    }

    #[test]
    fn a_harvested_layout_replaces_the_seed_layout_for_its_map_and_mode() {
        let seed = [
            layout(
                "01_map",
                "domination_3point",
                vec![cap(0, 0.0, 0.0, 100.0, 1, -1)],
                None,
            ),
            layout(
                "01_map",
                "domination_4point",
                vec![cap(0, 100.0, 0.0, 100.0, 1, -1)],
                None,
            ),
        ];
        let harvested = [layout(
            "01_map",
            "domination_3point",
            vec![cap(0, -100.0, 0.0, 100.0, 1, -1)],
            None,
        )];

        let drawn = chart_layouts(&seed, &harvested, &units(&[("01_map", 1000.0)]));

        assert_eq!(
            drawn
                .iter()
                .map(|layout| (layout.mode_id.as_str(), layout.caps[0].x))
                .collect::<Vec<_>>(),
            vec![("domination_3point", 12.0), ("domination_4point", 18.0)]
        );
    }

    #[test]
    fn layouts_of_maps_with_no_known_size_are_left_out_and_the_rest_sorted() {
        let seed = [
            layout(
                "02_map",
                "domination_3point",
                vec![cap(0, 0.0, 0.0, 100.0, 1, -1)],
                None,
            ),
            layout(
                "09_unknown",
                "domination_3point",
                vec![cap(0, 0.0, 0.0, 100.0, 1, -1)],
                None,
            ),
            layout(
                "01_map",
                "domination_4point",
                vec![cap(0, 0.0, 0.0, 100.0, 1, -1)],
                None,
            ),
            layout(
                "01_map",
                "cvc_domination",
                vec![cap(0, 0.0, 0.0, 100.0, 1, -1)],
                None,
            ),
        ];

        let drawn = chart_layouts(
            &seed,
            &[],
            &units(&[("01_map", 1000.0), ("02_map", 1000.0)]),
        );

        assert_eq!(
            drawn
                .iter()
                .map(|layout| (layout.map_id.as_str(), layout.mode_id.as_str()))
                .collect::<Vec<_>>(),
            vec![
                ("01_map", "cvc_domination"),
                ("01_map", "domination_4point"),
                ("02_map", "domination_3point"),
            ]
        );
    }

    #[test]
    fn each_map_takes_its_most_common_border_and_harvested_borders_come_first() {
        let seed = [
            layout("01_map", "domination_3point", vec![], Some(1400.0)),
            layout("01_map", "domination_4point", vec![], Some(1400.0)),
            layout("01_map", "domination_2point", vec![], Some(1600.0)),
            layout("01_map", "cvc_domination", vec![], None),
            layout("02_map", "domination_3point", vec![], Some(1200.0)),
            layout("03_map", "domination_3point", vec![], Some(1000.0)),
        ];
        let harvested = [
            layout("02_map", "domination_3point", vec![], Some(1400.0)),
            layout("03_map", "cvc_domination", vec![], None),
        ];

        assert_eq!(
            map_borders(&seed, &harvested),
            units(&[("01_map", 1400.0), ("02_map", 1400.0), ("03_map", 1000.0)])
        );
    }

    #[test]
    fn the_bundled_seed_holds_the_layouts_read_from_replays() {
        let canada = layout(
            "38_Canada",
            "domination_2point",
            vec![
                cap(0, -90.0, 310.0, 180.0, 5, 0),
                cap(1, -90.0, -310.0, 180.0, 5, 1),
            ],
            Some(1600.0),
        );

        assert!(seed_layouts().contains(&canada));
    }

    #[test]
    fn the_store_keeps_harvested_layouts_and_seen_replays_between_calls() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let store_file = dir.path().join("chart").join("layouts.json");
        let documented = serde_json::json!({
            "version": 1,
            "seen": {},
            "layouts": [{
                "mapId": "38_Canada",
                "modeId": "domination_2point",
                "caps": [{"index": 0, "x": -90.0, "z": 310.0, "radius": 180.0, "kind": 5, "team": 0}],
                "border": 1600.0
            }]
        });
        fs::create_dir_all(dir.path().join("chart")).expect("the store folder is made");
        fs::write(&store_file, documented.to_string()).expect("the store is written");
        let replays = replays_folder(dir.path(), 1);
        let kept = vec![layout(
            "38_Canada",
            "domination_2point",
            vec![cap(0, -90.0, 310.0, 180.0, 5, 0)],
            Some(1600.0),
        )];

        let first = harvest(&store_file, &replays, dir.path(), &installed());
        let second = harvest(&store_file, &replays, dir.path(), &installed());

        assert_eq!(first, kept);
        assert_eq!(second, kept);
        assert_eq!(
            seen_in(&store_file),
            BTreeMap::from([(replay_name(0), 1_000)])
        );
    }

    #[test]
    fn a_call_reads_at_most_the_three_hundred_newest_unseen_replays() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let store_file = dir.path().join("layouts.json");
        let replays = replays_folder(dir.path(), 301);

        harvest(&store_file, &replays, dir.path(), &installed());
        let after_first = seen_in(&store_file);
        harvest(&store_file, &replays, dir.path(), &installed());
        let after_second = seen_in(&store_file);

        assert_eq!(after_first.len(), 300);
        assert!(!after_first.contains_key(&replay_name(0)));
        assert_eq!(after_second.len(), 301);
        assert!(!after_second.contains_key(REPLAY_FILE_NAME));
    }

    #[test]
    fn a_replay_seen_at_its_modified_time_is_not_read_again() {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let store_file = dir.path().join("layouts.json");
        let replays = replays_folder(dir.path(), 301);
        let seen = BTreeMap::from([(replay_name(300), 1_300)]);
        let documented = serde_json::json!({"version": 1, "seen": seen, "layouts": []});
        fs::write(&store_file, documented.to_string()).expect("the store is written");

        harvest(&store_file, &replays, dir.path(), &installed());

        assert_eq!(seen_in(&store_file).len(), 301);
    }

    #[test]
    #[ignore = "reads the replays and game files of the World of Warships install on this machine"]
    fn layouts_are_harvested_from_the_replays_of_a_real_install() {
        let game_root = PathBuf::from(GAME_ROOT);
        let version = client_version(&game_root)
            .and_then(|raw| Version::try_from_client_exe(&raw))
            .expect("the installed client version is read");
        let dir = tempfile::tempdir().expect("a temporary folder");
        let store_file = dir.path().join("layouts.json");
        let worker_store = store_file.clone();

        let harvested = thread::Builder::new()
            .stack_size(PARSER_STACK)
            .spawn(move || {
                harvest(
                    &worker_store,
                    &game_root.join("replays"),
                    &game_root,
                    &version,
                )
            })
            .expect("the harvest thread starts")
            .join()
            .expect("the harvest finishes");

        assert!(!harvested.is_empty());
        assert!(harvested.iter().all(|layout| !layout.caps.is_empty()));
        assert!(
            harvested
                .iter()
                .any(|layout| seed_layouts().contains(layout))
        );
        assert!(!seen_in(&store_file).is_empty());
    }
}
