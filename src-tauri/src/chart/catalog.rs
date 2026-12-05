use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::{Mutex, oneshot};
use wowsunpack::data::Version;
use wowsunpack::game_data::{load_game_resources, translations_path};
use wowsunpack::game_params::convert::game_params_to_pickle;
use wowsunpack::vfs::VfsPath;

use crate::arena::division::PARSER_STACK;
use crate::model::GameInstall;

use super::layouts::{self, RawLayout};
use super::maps::{self, MapSpace};
use super::model::{CatalogState, ChartCatalog, ChartLayout, ChartShip, MapLayer};
use super::plans::{self, PlanError};
use super::ships;

pub const CATALOG_UNREADABLE: &str =
    "Crowsnest could not read the maps and ships from the game files.";
pub const NO_GAME: &str = "Crowsnest has not found World of Warships on this computer yet.";
pub const LAYOUTS_UNAVAILABLE: &str =
    "Crowsnest could not read the capture points from your replays.";
pub const UNKNOWN_MAP: &str = "That map is not in the Chart room.";
pub const MAP_IMAGE_MISSING: &str = "Crowsnest could not load the picture of this map.";

const CHART_FOLDER: &str = "chart";
const CATALOG_FILE: &str = "catalog.json";
const MAPS_FOLDER: &str = "maps";
const LAYOUT_STORE: &str = "layouts.json";
const GAME_PARAMS: &str = "content/GameParams.data";
const PNG_DATA_URL: &str = "data:image/png;base64,";

type BuildError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildCatalog {
    pub build: u32,
    pub spaces: Vec<MapSpace>,
    pub ships: Vec<ChartShip>,
    pub harvested: Vec<RawLayout>,
}

#[derive(Debug, Clone)]
pub struct GameSource {
    pub root: PathBuf,
    pub build: u32,
    pub version: Option<Version>,
}

impl GameSource {
    pub fn of(install: &GameInstall) -> Option<GameSource> {
        let version = install
            .client_version
            .as_deref()
            .and_then(Version::try_from_client_exe);
        let build = version
            .as_ref()
            .and_then(Version::build_number)
            .or(install.build)?;
        Some(GameSource {
            root: install.root.clone(),
            build,
            version,
        })
    }
}

enum Outcome {
    Built(BuildCatalog),
    Failed,
    NotAttempted,
}

struct Known {
    build: u32,
    catalog: Option<Arc<BuildCatalog>>,
}

pub struct ChartState {
    cache_dir: PathBuf,
    library_file: PathBuf,
    known: Mutex<Option<Known>>,
    harvesting: Mutex<()>,
    saving: Mutex<()>,
}

impl ChartState {
    pub fn new(app_cache_dir: &Path, app_config_dir: &Path) -> ChartState {
        ChartState {
            cache_dir: app_cache_dir.join(CHART_FOLDER),
            library_file: app_config_dir.join(plans::LIBRARY_FILE),
            known: Mutex::new(None),
            harvesting: Mutex::new(()),
            saving: Mutex::new(()),
        }
    }

    pub async fn catalog(&self, install: Option<&GameInstall>) -> ChartCatalog {
        let Some(install) = install else {
            return empty_catalog(None, CatalogState::NoInstall);
        };
        let Some(source) = GameSource::of(install) else {
            return empty_catalog(None, CatalogState::Unreadable);
        };
        match self.loaded(&source).await {
            Ok(catalog) => chart_catalog(&catalog),
            Err(_) => empty_catalog(Some(source.build), CatalogState::Unreadable),
        }
    }

    pub async fn refresh_layouts(
        &self,
        install: &GameInstall,
        replays_dir: PathBuf,
    ) -> Result<Vec<ChartLayout>, &'static str> {
        let source = GameSource::of(install).ok_or(CATALOG_UNREADABLE)?;
        let version = source.version.ok_or(LAYOUTS_UNAVAILABLE)?;
        let _harvesting = self.harvesting.lock().await;
        let catalog = self.loaded(&source).await?;
        let store_file = self.cache_dir.join(LAYOUT_STORE);
        let harvested = harvest_off_thread(store_file, replays_dir, source.root, version)
            .await
            .ok_or(LAYOUTS_UNAVAILABLE)?;
        let refreshed = BuildCatalog {
            harvested,
            ..(*catalog).clone()
        };
        let layouts = layouts_of(&refreshed, &layouts::seed_layouts());
        self.keep(refreshed).await;
        Ok(layouts)
    }

    async fn keep(&self, refreshed: BuildCatalog) {
        let mut held = self.known.lock().await;
        if held
            .as_ref()
            .is_none_or(|known| known.build != refreshed.build)
        {
            return;
        }
        if let Err(error) = write_cached(&self.cache_dir, &refreshed) {
            log::warn!("could not save the refreshed Chart room layouts for later: {error}");
        }
        *held = Some(Known {
            build: refreshed.build,
            catalog: Some(Arc::new(refreshed)),
        });
    }

    pub async fn map_image(
        &self,
        install: Option<&GameInstall>,
        map_id: &str,
        layer: MapLayer,
    ) -> Result<String, &'static str> {
        let source = install.and_then(GameSource::of).ok_or(NO_GAME)?;
        let catalog = self.loaded(&source).await?;
        let path = image_file(&self.cache_dir, &catalog, map_id, layer).ok_or(UNKNOWN_MAP)?;
        let png = fs::read(&path).map_err(|error| {
            log::warn!("could not read the picture of {map_id}: {error}");
            MAP_IMAGE_MISSING
        })?;
        Ok(format!("{PNG_DATA_URL}{}", STANDARD.encode(png)))
    }

    pub async fn library(&self) -> Result<Value, PlanError> {
        let _saving = self.saving.lock().await;
        let library_file = self.library_file.clone();
        tauri::async_runtime::spawn_blocking(move || plans::read_library(&library_file))
            .await
            .unwrap_or(Err(PlanError::LibraryUnreadable))
    }

    pub async fn save_library(
        &self,
        previous: plans::PreviousPlans,
        library: Value,
    ) -> Result<(), PlanError> {
        let _saving = self.saving.lock().await;
        let library_file = self.library_file.clone();
        tauri::async_runtime::spawn_blocking(move || {
            plans::save_library(&library_file, previous, &library)
        })
        .await
        .unwrap_or(Err(PlanError::LibraryNotSaved))
    }

    async fn loaded(&self, source: &GameSource) -> Result<Arc<BuildCatalog>, &'static str> {
        let mut held = self.known.lock().await;
        if let Some(known) = held.as_ref().filter(|known| known.build == source.build) {
            return known.catalog.clone().ok_or(CATALOG_UNREADABLE);
        }
        let catalog = match build_off_thread(&self.cache_dir, source).await {
            Outcome::NotAttempted => return Err(CATALOG_UNREADABLE),
            Outcome::Failed => None,
            Outcome::Built(catalog) => Some(Arc::new(catalog)),
        };
        *held = Some(Known {
            build: source.build,
            catalog: catalog.clone(),
        });
        catalog.ok_or(CATALOG_UNREADABLE)
    }
}

fn chart_catalog(catalog: &BuildCatalog) -> ChartCatalog {
    let seed = layouts::seed_layouts();
    let borders = layouts::map_borders(&seed, &catalog.harvested);
    ChartCatalog {
        build: Some(catalog.build),
        state: CatalogState::Ready,
        maps: maps::chart_maps(&catalog.spaces, &borders),
        layouts: layouts_of(catalog, &seed),
        ships: catalog.ships.clone(),
    }
}

fn layouts_of(catalog: &BuildCatalog, seed: &[RawLayout]) -> Vec<ChartLayout> {
    let units: HashMap<String, f64> = catalog
        .spaces
        .iter()
        .map(|space| (space.id.clone(), space.units))
        .collect();
    layouts::chart_layouts(seed, &catalog.harvested, &units)
}

fn empty_catalog(build: Option<u32>, state: CatalogState) -> ChartCatalog {
    ChartCatalog {
        build,
        state,
        maps: Vec::new(),
        layouts: Vec::new(),
        ships: Vec::new(),
    }
}

fn image_file(
    cache_dir: &Path,
    catalog: &BuildCatalog,
    map_id: &str,
    layer: MapLayer,
) -> Option<PathBuf> {
    catalog
        .spaces
        .iter()
        .find(|space| space.id == map_id && maps::is_safe_space_id(&space.id))
        .map(|space| maps::image_path(&maps_dir(cache_dir, catalog.build), &space.id, layer))
}

async fn harvest_off_thread(
    store_file: PathBuf,
    replays_dir: PathBuf,
    game_root: PathBuf,
    version: Version,
) -> Option<Vec<RawLayout>> {
    let (sender, receiver) = oneshot::channel();
    thread::Builder::new()
        .name("chart layouts".into())
        .stack_size(PARSER_STACK)
        .spawn(move || sender.send(harvested(&store_file, &replays_dir, &game_root, &version)))
        .ok()?;
    receiver.await.ok().flatten()
}

fn harvested(
    store_file: &Path,
    replays_dir: &Path,
    game_root: &Path,
    version: &Version,
) -> Option<Vec<RawLayout>> {
    if let Some(folder) = store_file.parent()
        && let Err(error) = fs::create_dir_all(folder)
    {
        log::warn!("could not prepare the Chart room layout store: {error}");
    }
    panic::catch_unwind(AssertUnwindSafe(|| {
        layouts::harvest(store_file, replays_dir, game_root, version)
    }))
    .inspect_err(|_| {
        log::warn!(
            "the Chart room layouts are unavailable: a replay is in a shape Crowsnest cannot read"
        );
    })
    .ok()
}

async fn build_off_thread(cache_dir: &Path, source: &GameSource) -> Outcome {
    let cache_dir = cache_dir.to_path_buf();
    let source = source.clone();
    let (sender, receiver) = oneshot::channel();
    let spawned = thread::Builder::new()
        .name("chart catalog".into())
        .stack_size(PARSER_STACK)
        .spawn(move || sender.send(cached_or_built(&cache_dir, &source)));
    if spawned.is_err() {
        return Outcome::NotAttempted;
    }
    receiver.await.unwrap_or(Outcome::Failed)
}

fn cached_or_built(cache_dir: &Path, source: &GameSource) -> Outcome {
    if let Some(catalog) = read_cached(cache_dir, source.build) {
        return Outcome::Built(catalog);
    }
    let Some(version) = source.version else {
        return Outcome::NotAttempted;
    };
    let Some(catalog) = built_catalog(cache_dir, &source.root, &version) else {
        return Outcome::Failed;
    };
    match write_cached(cache_dir, &catalog) {
        Ok(()) => remove_other_builds(cache_dir, catalog.build),
        Err(error) => log::warn!("could not save the Chart room catalog for later: {error}"),
    }
    Outcome::Built(catalog)
}

fn built_catalog(cache_dir: &Path, game_root: &Path, version: &Version) -> Option<BuildCatalog> {
    match panic::catch_unwind(AssertUnwindSafe(|| {
        read_game(cache_dir, game_root, version)
    })) {
        Ok(Ok(catalog)) => Some(catalog),
        Ok(Err(error)) => {
            log::warn!("the Chart room catalog is unavailable: {error}");
            None
        }
        Err(_) => {
            log::warn!(
                "the Chart room catalog is unavailable: this game build's files are in a shape Crowsnest cannot read"
            );
            None
        }
    }
}

fn read_game(
    cache_dir: &Path,
    game_root: &Path,
    version: &Version,
) -> Result<BuildCatalog, BuildError> {
    let build = version
        .build_number()
        .ok_or("the game version has no build number")?;
    let resources = load_game_resources(game_root, version)?;
    let translations = gettext::Catalog::parse(File::open(translations_path(game_root, build))?)?;
    let names = |key: &str| translated(&translations, key);
    let laid_out = layouts::seed_layouts()
        .into_iter()
        .map(|layout| layout.map_id)
        .collect();
    let spaces = maps::read_spaces(&resources.vfs, &names, &laid_out)?;
    if spaces.is_empty() {
        return Err("the game files list no maps".into());
    }
    let ships = read_ships(&resources.vfs, &names)?;
    maps::extract_images(&resources.vfs, &spaces, &maps_dir(cache_dir, build))?;
    Ok(BuildCatalog {
        build,
        spaces,
        ships,
        harvested: Vec::new(),
    })
}

fn read_ships(
    vfs: &VfsPath,
    names: &impl Fn(&str) -> Option<String>,
) -> Result<Vec<ChartShip>, BuildError> {
    let mut game_params = Vec::new();
    vfs.join(GAME_PARAMS)?
        .open_file()?
        .read_to_end(&mut game_params)?;
    let decoded = game_params_to_pickle(game_params)?;
    ships::read_ships(&decoded, names)
        .filter(|ships| !ships.is_empty())
        .ok_or_else(|| "the game parameters hold no ships".into())
}

fn translated(translations: &gettext::Catalog, key: &str) -> Option<String> {
    let text = translations.gettext(key);
    (text != key && !text.is_empty()).then(|| text.to_owned())
}

fn build_dir(cache_dir: &Path, build: u32) -> PathBuf {
    cache_dir.join(build.to_string())
}

fn maps_dir(cache_dir: &Path, build: u32) -> PathBuf {
    build_dir(cache_dir, build).join(MAPS_FOLDER)
}

fn catalog_path(cache_dir: &Path, build: u32) -> PathBuf {
    build_dir(cache_dir, build).join(CATALOG_FILE)
}

fn read_cached(cache_dir: &Path, build: u32) -> Option<BuildCatalog> {
    let bytes = fs::read(catalog_path(cache_dir, build)).ok()?;
    serde_json::from_slice::<BuildCatalog>(&bytes)
        .inspect_err(|error| log::warn!("ignoring an unreadable Chart room cache: {error}"))
        .ok()
        .filter(|catalog| {
            catalog.build == build && maps::has_images(&maps_dir(cache_dir, build), &catalog.spaces)
        })
}

fn write_cached(cache_dir: &Path, catalog: &BuildCatalog) -> io::Result<()> {
    fs::create_dir_all(build_dir(cache_dir, catalog.build))?;
    let target = catalog_path(cache_dir, catalog.build);
    let staging = target.with_extension("json.tmp");
    fs::write(
        &staging,
        serde_json::to_vec(catalog).map_err(io::Error::other)?,
    )?;
    fs::rename(&staging, &target).inspect_err(|_| {
        let _ = fs::remove_file(&staging);
    })
}

fn remove_other_builds(cache_dir: &Path, kept: u32) {
    fs::read_dir(cache_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir() && is_other_build(path, kept))
        .for_each(|path| {
            if let Err(error) = fs::remove_dir_all(&path) {
                log::warn!("could not remove an old Chart room cache: {error}");
            }
        });
}

fn is_other_build(path: &Path, kept: u32) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.parse::<u32>().ok())
        .is_some_and(|build| build != kept)
}

#[cfg(test)]
mod tests {
    use crate::model::InstallSource;

    use super::*;
    use serde_json::json;

    const BUILD: u32 = 13_699_633;
    const CLIENT_VERSION: &str = "15,11,0,13699633";
    const PNG: [u8; 8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A];

    fn install(root: &Path) -> GameInstall {
        GameInstall {
            root: root.to_path_buf(),
            source: InstallSource::Manual,
            build: Some(BUILD),
            client_version: Some(CLIENT_VERSION.into()),
            replays_dir: root.join("replays"),
            replays_enabled: true,
            region: None,
        }
    }

    fn saved_catalog(cache_dir: &Path) -> BuildCatalog {
        let catalog = BuildCatalog {
            build: BUILD,
            spaces: vec![MapSpace {
                id: "00_CO_ocean".into(),
                name: "Ocean".into(),
                units: 1200.0,
            }],
            ships: Vec::new(),
            harvested: Vec::new(),
        };
        write_cached(cache_dir, &catalog).unwrap();
        catalog
    }

    fn save_pictures(cache_dir: &Path, catalog: &BuildCatalog) {
        catalog.spaces.iter().for_each(|space| {
            let picture = maps::image_path(
                &maps_dir(cache_dir, catalog.build),
                &space.id,
                MapLayer::Land,
            );
            fs::create_dir_all(picture.parent().unwrap()).unwrap();
            fs::write(picture, PNG).unwrap();
        });
    }

    #[tokio::test]
    async fn without_a_game_install_the_catalog_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let chart = ChartState::new(dir.path(), dir.path());
        assert_eq!(
            chart.catalog(None).await,
            ChartCatalog {
                build: None,
                state: CatalogState::NoInstall,
                maps: Vec::new(),
                layouts: Vec::new(),
                ships: Vec::new(),
            }
        );
    }

    #[tokio::test]
    async fn a_catalog_saved_for_a_build_is_served_without_reading_the_game() {
        let cache = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        let chart = ChartState::new(cache.path(), cache.path());
        save_pictures(&chart.cache_dir, &saved_catalog(&chart.cache_dir));
        let served = chart.catalog(Some(&install(game.path()))).await;
        assert_eq!(
            (served.state, served.build),
            (CatalogState::Ready, Some(BUILD))
        );
        let maps: Vec<(&str, &str)> = served
            .maps
            .iter()
            .map(|map| (map.id.as_str(), map.name.as_str()))
            .collect();
        assert_eq!(maps, [("00_CO_ocean", "Ocean")]);
        let picture = chart
            .map_image(Some(&install(game.path())), "00_CO_ocean", MapLayer::Land)
            .await;
        assert_eq!(
            picture,
            Ok(format!("{PNG_DATA_URL}{}", STANDARD.encode(PNG)))
        );
    }

    #[tokio::test]
    async fn a_saved_catalog_missing_its_map_pictures_is_read_again_from_the_game() {
        let cache = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        let chart = ChartState::new(cache.path(), cache.path());
        saved_catalog(&chart.cache_dir);
        let served = chart.catalog(Some(&install(game.path()))).await;
        assert_eq!(
            (served.state, served.build),
            (CatalogState::Unreadable, Some(BUILD))
        );
        assert!(served.maps.is_empty());
    }

    #[test]
    fn map_pictures_are_found_only_for_maps_in_the_catalog() {
        let cache = tempfile::tempdir().unwrap();
        let catalog = saved_catalog(cache.path());
        let found = |map_id: &str| image_file(cache.path(), &catalog, map_id, MapLayer::Water);
        assert_eq!(
            found("00_CO_ocean"),
            Some(
                cache
                    .path()
                    .join("13699633")
                    .join("maps")
                    .join("00_CO_ocean")
                    .join("minimap_water.png")
            )
        );
        assert_eq!(found("05_Ring"), None);
        assert_eq!(found("../13699633/catalog.json"), None);
        assert_eq!(found(""), None);
    }

    const GAME_ROOT: &str = "C:/Games/World_of_Warships";

    fn installed_game() -> GameInstall {
        crate::game::install::inspect(Path::new(GAME_ROOT), InstallSource::Manual).unwrap()
    }

    fn charted(catalog: &ChartCatalog, id: &str) -> Value {
        catalog
            .ships
            .iter()
            .find(|ship| ship.id == id)
            .map_or(Value::Null, |ship| serde_json::to_value(ship).unwrap())
    }

    #[tokio::test]
    #[ignore = "reads the World of Warships install at C:/Games/World_of_Warships"]
    async fn the_installed_game_charts_its_maps_and_ships() {
        let cache = tempfile::tempdir().unwrap();
        let chart = ChartState::new(cache.path(), cache.path());
        let older_build = chart.cache_dir.join("13533378");
        fs::create_dir_all(&older_build).unwrap();
        let install = installed_game();
        let catalog = chart.catalog(Some(&install)).await;
        assert_eq!(catalog.state, CatalogState::Ready);
        assert_eq!(catalog.maps.len(), 38);
        let map = |id: &str| {
            catalog
                .maps
                .iter()
                .find(|map| map.id == id)
                .map(|map| (map.name.as_str(), map.image_km))
        };
        assert_eq!(map("00_CO_ocean"), Some(("Ocean", 36.0)));
        assert_eq!(map("58_RidgeNew"), Some(("Mountain Range", 48.0)));
        assert_eq!(map("37_Ridge"), None);
        assert_eq!(map("44_Path_warrior"), Some(("Warrior's Path", 48.0)));
        assert_eq!(map("55_Seychelles"), Some(("Seychelles", 48.0)));
        assert_eq!(map("s03_Labyrinth"), None);
        assert_eq!(
            charted(&catalog, "PASC020"),
            json!({"id": "PASC020", "name": "Des Moines", "tier": 10, "cls": "ca", "nation": "USA",
                "conceal": 13.44, "air": 7.9, "speed": 33.0, "main": 15.83, "torp": [],
                "radar": 10.0, "hydro": 5.0, "hydroTorp": 3.5, "airstrike": 8.0,
                "subLoc": null, "hydrophone": null, "ping": null})
        );
        assert_eq!(
            charted(&catalog, "PJSD012"),
            json!({"id": "PJSD012", "name": "Shimakaze", "tier": 10, "cls": "dd", "nation": "Japan",
                "conceal": 6.9, "air": 3.38, "speed": 39.0, "main": null, "torp": [8.0, 12.0, 20.0],
                "radar": null, "hydro": null, "hydroTorp": null, "airstrike": null,
                "subLoc": null, "hydrophone": null, "ping": null})
        );
        assert_eq!(
            charted(&catalog, "PJSB018"),
            json!({"id": "PJSB018", "name": "Yamato", "tier": 10, "cls": "bb", "nation": "Japan",
                "conceal": 17.46, "air": 10.0, "speed": 27.0, "main": 26.63, "torp": [],
                "radar": null, "hydro": null, "hydroTorp": null, "airstrike": 11.0,
                "subLoc": null, "hydrophone": null, "ping": null})
        );
        assert_eq!(
            charted(&catalog, "PWSD610"),
            json!({"id": "PWSD610", "name": "Småland", "tier": 10, "cls": "dd", "nation": "Europe",
                "conceal": 7.59, "air": 3.47, "speed": 35.0, "main": 11.45, "torp": [12.0],
                "radar": 7.5, "hydro": null, "hydroTorp": null, "airstrike": null,
                "subLoc": null, "hydrophone": null, "ping": null})
        );
        assert_eq!(
            charted(&catalog, "PWSD110"),
            json!({"id": "PWSD110", "name": "Halland", "tier": 10, "cls": "dd", "nation": "Europe",
                "conceal": 7.39, "air": 3.38, "speed": 35.0, "main": 10.45, "torp": [15.0],
                "radar": null, "hydro": null, "hydroTorp": null, "airstrike": null,
                "subLoc": null, "hydrophone": null, "ping": null})
        );
        let water = chart
            .map_image(Some(&install), "00_CO_ocean", MapLayer::Water)
            .await
            .unwrap();
        assert!(water.starts_with("data:image/png;base64,iVBORw0KGgo"));
        assert!(!older_build.exists());
    }
}
