use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use wowsunpack::vfs::{VfsPath, VfsResult};

use super::model::{ChartMap, MapLayer};
use super::{KM_PER_UNIT, rounded};

const SPACES_FOLDER: &str = "spaces";
const SETTINGS_FILE: &str = "space.settings";
const LAND_IMAGE: &str = "minimap.png";
const WATER_IMAGE: &str = "minimap_water.png";
const NAME_KEY_PREFIX: &str = "IDS_SPACES/";
const DEFAULT_CHUNK_SIZE: f64 = 100.0;
const BORDER_CHUNKS: i64 = 4;
const KM_PLACES: usize = 2;
const LEADING_DIGITS: usize = 2;

static CHUNK_SIZE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"<chunkSize>\s*([\d.]+)").ok());

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapSpace {
    pub id: String,
    pub name: String,
    pub units: f64,
}

pub fn space_units(settings: &str) -> Option<f64> {
    let min_x = bound(settings, "minX")?;
    let max_x = bound(settings, "maxX")?;
    let chunks = max_x - min_x + 1 - BORDER_CHUNKS;
    Some(chunks as f64 * chunk_size(settings)?)
}

fn bound(settings: &str, key: &str) -> Option<i64> {
    [
        format!(r#"{key}="\s*(-?\d+)"#),
        format!(r"<{key}>\s*(-?\d+)"),
    ]
    .iter()
    .filter_map(|pattern| Regex::new(pattern).ok())
    .find_map(|pattern| pattern.captures(settings)?.get(1)?.as_str().parse().ok())
}

fn chunk_size(settings: &str) -> Option<f64> {
    match CHUNK_SIZE.as_ref()?.captures(settings) {
        Some(found) => found.get(1)?.as_str().parse().ok(),
        None => Some(DEFAULT_CHUNK_SIZE),
    }
}

pub fn is_safe_space_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_' || letter == '-')
}

pub fn is_battle_space_id(id: &str, laid_out: &HashSet<String>) -> bool {
    let leading_digits = id.chars().take_while(char::is_ascii_digit).count();
    is_safe_space_id(id) && (leading_digits >= LEADING_DIGITS || laid_out.contains(id))
}

pub fn read_spaces(
    vfs: &VfsPath,
    names: &impl Fn(&str) -> Option<String>,
    laid_out: &HashSet<String>,
) -> VfsResult<Vec<MapSpace>> {
    let listed: Vec<MapSpace> = vfs
        .join(SPACES_FOLDER)?
        .read_dir()?
        .filter_map(|space| map_space(&space, names, laid_out))
        .collect();
    Ok(newest_per_name(&listed))
}

fn newest_per_name(spaces: &[MapSpace]) -> Vec<MapSpace> {
    spaces
        .iter()
        .filter(|space| {
            !spaces
                .iter()
                .any(|other| other.name == space.name && map_order(other) > map_order(space))
        })
        .cloned()
        .collect()
}

fn map_order(space: &MapSpace) -> (u32, &str) {
    let digits: String = space.id.chars().take_while(char::is_ascii_digit).collect();
    (digits.parse().unwrap_or_default(), &space.id)
}

fn map_space(
    space: &VfsPath,
    names: &impl Fn(&str) -> Option<String>,
    laid_out: &HashSet<String>,
) -> Option<MapSpace> {
    let id = space.filename();
    if !is_battle_space_id(&id, laid_out) {
        return None;
    }
    let name = names(&format!("{NAME_KEY_PREFIX}{}", id.to_uppercase()))
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())?;
    if !space
        .join(LAND_IMAGE)
        .and_then(|image| image.exists())
        .ok()?
    {
        return None;
    }
    let units = space_units(&read_text(&space.join(SETTINGS_FILE).ok()?)?)?;
    (units > 0.0).then_some(MapSpace { id, name, units })
}

fn read_text(file: &VfsPath) -> Option<String> {
    let mut bytes = Vec::new();
    file.open_file().ok()?.read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

pub fn chart_maps(spaces: &[MapSpace], borders: &HashMap<String, f64>) -> Vec<ChartMap> {
    let mut maps: Vec<ChartMap> = spaces
        .iter()
        .map(|space| {
            let border = borders
                .get(&space.id)
                .copied()
                .filter(|border| *border > 0.0)
                .unwrap_or(space.units);
            ChartMap {
                id: space.id.clone(),
                name: space.name.clone(),
                image_km: rounded(space.units * KM_PER_UNIT, KM_PLACES),
                km: rounded(border * KM_PER_UNIT, KM_PLACES),
            }
        })
        .collect();
    maps.sort_by(|left, right| (&left.name, &left.id).cmp(&(&right.name, &right.id)));
    maps
}

fn image_file(layer: MapLayer) -> &'static str {
    match layer {
        MapLayer::Land => LAND_IMAGE,
        MapLayer::Water => WATER_IMAGE,
    }
}

pub fn image_path(maps_dir: &Path, map_id: &str, layer: MapLayer) -> PathBuf {
    maps_dir.join(map_id).join(image_file(layer))
}

pub fn has_images(maps_dir: &Path, spaces: &[MapSpace]) -> bool {
    spaces
        .iter()
        .all(|space| image_path(maps_dir, &space.id, MapLayer::Land).is_file())
}

pub fn extract_images(vfs: &VfsPath, spaces: &[MapSpace], maps_dir: &Path) -> io::Result<()> {
    spaces.iter().try_for_each(|space| {
        let source = vfs
            .join(SPACES_FOLDER)
            .and_then(|folder| folder.join(&space.id))
            .map_err(io::Error::other)?;
        let target = maps_dir.join(&space.id);
        fs::create_dir_all(&target)?;
        [MapLayer::Land, MapLayer::Water]
            .into_iter()
            .try_for_each(|layer| extract_image(&source, &target, layer))
    })
}

fn extract_image(space: &VfsPath, target: &Path, layer: MapLayer) -> io::Result<()> {
    let source = space.join(image_file(layer)).map_err(io::Error::other)?;
    if !source.exists().map_err(io::Error::other)? {
        return Ok(());
    }
    let mut png = Vec::new();
    source
        .open_file()
        .map_err(io::Error::other)?
        .read_to_end(&mut png)?;
    fs::write(target.join(image_file(layer)), png)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::io::Write;

    use wowsunpack::vfs::MemoryFS;

    use super::*;

    const ELEMENT_SETTINGS: &str = "<space.settings>
	<chunkSize>	100.0000	</chunkSize>
	<bounds>
		<minX>	-10	</minX>
		<maxX>	9	</maxX>
		<minY>	-10	</minY>
		<maxY>	9	</maxY>
	</bounds>
</space.settings>";

    const ATTRIBUTE_SETTINGS: &str = r#"<space.settings>
	<bounds
			minX="-9"
			maxX="8"
			minY="-9"
			maxY="8" />
</space.settings>"#;

    fn space(id: &str, name: &str, units: f64) -> MapSpace {
        MapSpace {
            id: id.into(),
            name: name.into(),
            units,
        }
    }

    fn put(root: &VfsPath, path: &str, bytes: &[u8]) {
        let file = root.join(path).unwrap();
        file.parent().create_dir_all().unwrap();
        file.create_file().unwrap().write_all(bytes).unwrap();
    }

    fn names(key: &str) -> Option<String> {
        match key {
            "IDS_SPACES/00_CO_OCEAN" => Some("Ocean".into()),
            "IDS_SPACES/01_SOLOMON_ISLANDS" => Some("Solomon Islands".into()),
            "IDS_SPACES/03_LABYRINTH" => Some("Labyrinth\u{a0}".into()),
            "IDS_SPACES/DOCK" => Some("Port".into()),
            _ => None,
        }
    }

    #[test]
    fn a_space_spans_its_x_chunks_less_the_four_border_chunks() {
        assert_eq!(space_units(ELEMENT_SETTINGS), Some(1600.0));
        assert_eq!(
            space_units(&ELEMENT_SETTINGS.replace("100.0000", "50.0")),
            Some(800.0)
        );
    }

    #[test]
    fn bounds_written_as_attributes_count_and_the_chunk_size_defaults_to_one_hundred() {
        assert_eq!(space_units(ATTRIBUTE_SETTINGS), Some(1400.0));
    }

    #[test]
    fn a_space_without_x_bounds_has_no_size() {
        assert_eq!(
            space_units("<space.settings><bounds /></space.settings>"),
            None
        );
        assert_eq!(
            space_units(&ELEMENT_SETTINGS.replace("100.0000", "1.0.0")),
            None
        );
    }

    #[test]
    fn battle_maps_start_with_two_digits_or_have_a_known_cap_layout() {
        let laid_out = HashSet::from(["r01_military_navigation".to_owned()]);
        assert!(is_battle_space_id("00_CO_ocean", &laid_out));
        assert!(is_battle_space_id("58_RidgeNew", &laid_out));
        assert!(is_battle_space_id("r01_military_navigation", &laid_out));
        assert!(!is_battle_space_id(
            "r01_military_navigation",
            &HashSet::new()
        ));
        assert!(!is_battle_space_id("Dock_ocean", &laid_out));
        assert!(!is_battle_space_id("s03_Labyrinth", &laid_out));
        assert!(!is_battle_space_id("5_Ring", &laid_out));
        assert!(!is_battle_space_id("00_../secrets", &laid_out));
    }

    #[test]
    fn safe_space_ids_hold_only_plain_letters() {
        assert!(is_safe_space_id("r01_military_navigation"));
        assert!(!is_safe_space_id("00_../secrets"));
        assert!(!is_safe_space_id("00_ring/minimap"));
        assert!(!is_safe_space_id(""));
    }

    #[test]
    fn a_known_border_sets_the_playable_size_and_maps_sort_by_name() {
        let spaces = [
            space("55_Seychelles", "Seychelles", 1600.0),
            space("00_CO_ocean", "Ocean", 1200.0),
            space("05_Ring", "Ring", 1200.0),
        ];
        let borders = HashMap::from([
            ("55_Seychelles".to_owned(), 1400.0),
            ("05_Ring".to_owned(), 0.0),
        ]);
        let maps = chart_maps(&spaces, &borders);
        let summary: Vec<(&str, f64, f64)> = maps
            .iter()
            .map(|map| (map.id.as_str(), map.image_km, map.km))
            .collect();
        assert_eq!(
            summary,
            [
                ("00_CO_ocean", 36.0, 36.0),
                ("05_Ring", 36.0, 36.0),
                ("55_Seychelles", 48.0, 42.0),
            ]
        );
    }

    #[test]
    fn only_numbered_named_spaces_with_a_minimap_are_listed() {
        let root = VfsPath::new(MemoryFS::new());
        let settings = ELEMENT_SETTINGS.as_bytes();
        put(&root, "spaces/00_CO_ocean/space.settings", settings);
        put(&root, "spaces/00_CO_ocean/minimap.png", b"land");
        put(&root, "spaces/01_solomon_islands/space.settings", settings);
        put(&root, "spaces/02_unnamed/space.settings", settings);
        put(&root, "spaces/02_unnamed/minimap.png", b"land");
        put(
            &root,
            "spaces/03_Labyrinth/space.settings",
            ATTRIBUTE_SETTINGS.as_bytes(),
        );
        put(&root, "spaces/03_Labyrinth/minimap.png", b"land");
        put(&root, "spaces/Dock/space.settings", settings);
        put(&root, "spaces/Dock/minimap.png", b"land");
        let listed = read_spaces(&root, &names, &HashSet::new()).unwrap();
        let sorted = chart_maps(&listed, &HashMap::new());
        let summary: Vec<(&str, &str)> = sorted
            .iter()
            .map(|map| (map.id.as_str(), map.name.as_str()))
            .collect();
        assert_eq!(
            summary,
            [("03_Labyrinth", "Labyrinth"), ("00_CO_ocean", "Ocean")]
        );
    }

    #[test]
    fn a_retired_map_sharing_its_name_with_a_newer_map_is_left_out() {
        let root = VfsPath::new(MemoryFS::new());
        for id in ["37_Ridge", "58_RidgeNew", "100_Ridge2", "45_Zigzag"] {
            put(
                &root,
                &format!("spaces/{id}/space.settings"),
                ELEMENT_SETTINGS.as_bytes(),
            );
            put(&root, &format!("spaces/{id}/minimap.png"), b"land");
        }
        let ridges = |key: &str| match key {
            "IDS_SPACES/37_RIDGE" | "IDS_SPACES/58_RIDGENEW" => Some("Mountain Range".to_owned()),
            "IDS_SPACES/45_ZIGZAG" => Some("Loop".to_owned()),
            _ => None,
        };
        let listed = read_spaces(&root, &ridges, &HashSet::new()).unwrap();
        let ids: BTreeSet<&str> = listed.iter().map(|space| space.id.as_str()).collect();
        assert_eq!(ids, BTreeSet::from(["45_Zigzag", "58_RidgeNew"]));
        let renamed = |key: &str| {
            ridges(key)
                .or_else(|| (key == "IDS_SPACES/100_RIDGE2").then(|| "Mountain Range".to_owned()))
        };
        let newest: Vec<String> = read_spaces(&root, &renamed, &HashSet::new())
            .unwrap()
            .into_iter()
            .filter(|space| space.name == "Mountain Range")
            .map(|space| space.id)
            .collect();
        assert_eq!(newest, ["100_Ridge2"]);
    }

    #[test]
    fn both_minimap_layers_are_extracted_when_the_game_has_them() {
        let root = VfsPath::new(MemoryFS::new());
        put(&root, "spaces/00_CO_ocean/minimap.png", b"land");
        put(&root, "spaces/00_CO_ocean/minimap_water.png", b"water");
        put(&root, "spaces/05_Ring/minimap.png", b"ring");
        let spaces = [
            space("00_CO_ocean", "Ocean", 1200.0),
            space("05_Ring", "Ring", 1200.0),
        ];
        let dir = tempfile::tempdir().unwrap();
        extract_images(&root, &spaces, dir.path()).unwrap();
        let read = |id: &str, layer: MapLayer| fs::read(image_path(dir.path(), id, layer)).ok();
        assert_eq!(read("00_CO_ocean", MapLayer::Land), Some(b"land".to_vec()));
        assert_eq!(
            read("00_CO_ocean", MapLayer::Water),
            Some(b"water".to_vec())
        );
        assert_eq!(read("05_Ring", MapLayer::Land), Some(b"ring".to_vec()));
        assert_eq!(read("05_Ring", MapLayer::Water), None);
        assert!(has_images(dir.path(), &spaces));
    }
}
