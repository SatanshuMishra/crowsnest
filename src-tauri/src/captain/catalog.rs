use std::fs::{self, File};
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use std::thread;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use regex::{Captures, Regex};
use tokio::sync::{Mutex, oneshot};
use wowsunpack::data::Version;
use wowsunpack::game_assets::GuiAsset;
use wowsunpack::game_data::{load_game_resources, translations_path};
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::skill_grid_data::{GridSlot, skill_grid};
use wowsunpack::game_params::types::{Crew, GameParamProvider, Species};
use wowsunpack::vfs::VfsPath;

use crate::arena::division::PARSER_STACK;
use crate::model::{ShipClass, SkillCatalog, SkillGrid, SkillSlot};

pub const SKILLS_UNAVAILABLE: &str =
    "Crowsnest could not read the captain skills from the game files.";

const CACHE_FILE_PREFIX: &str = "skills-";
const CACHE_FILE_SUFFIX: &str = ".json";
const PNG_DATA_URL: &str = "data:image/png;base64,";
const GRID_CLASSES: [(Species, ShipClass); 5] = [
    (Species::AirCarrier, ShipClass::AirCarrier),
    (Species::Battleship, ShipClass::Battleship),
    (Species::Cruiser, ShipClass::Cruiser),
    (Species::Destroyer, ShipClass::Destroyer),
    (Species::Submarine, ShipClass::Submarine),
];

const KEY_NAMES: [(&str, &str); 3] = [
    ("SHOOT", "the fire key"),
    ("FREE_CURSOR", "the free cursor key"),
    ("SET_PRIORITY_SECTOR", "the priority sector key"),
];

static KEY_PLACEHOLDER: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"\[CMD_([A-Z0-9_]+)\]").ok());

type BuildError = Box<dyn std::error::Error + Send + Sync>;

enum Outcome {
    Built(SkillCatalog),
    Failed,
    NotAttempted,
}

struct Known {
    build: u32,
    catalog: Option<Arc<SkillCatalog>>,
}

#[derive(Default)]
pub struct SkillCatalogs(Mutex<Option<Known>>);

impl SkillCatalogs {
    pub async fn catalog(
        &self,
        cache_dir: &Path,
        game_root: Option<&Path>,
        build: u32,
        client_versions: &[String],
    ) -> Result<Arc<SkillCatalog>, &'static str> {
        let mut held = self.0.lock().await;
        if let Some(known) = held.as_ref().filter(|known| known.build == build) {
            return known.catalog.clone().ok_or(SKILLS_UNAVAILABLE);
        }
        let version = version_of_build(build, client_versions);
        let catalog = match build_off_thread(cache_dir, game_root, build, version).await {
            Outcome::NotAttempted => return Err(SKILLS_UNAVAILABLE),
            Outcome::Failed => None,
            Outcome::Built(catalog) => Some(Arc::new(catalog)),
        };
        *held = Some(Known {
            build,
            catalog: catalog.clone(),
        });
        catalog.ok_or(SKILLS_UNAVAILABLE)
    }

    pub async fn prepare(&self, cache_dir: &Path, game_root: &Path, client_version: &str) {
        let Some(build) = build_of(client_version) else {
            return;
        };
        let versions = [client_version.to_owned()];
        if let Err(error) = self
            .catalog(cache_dir, Some(game_root), build, &versions)
            .await
        {
            log::info!("captain skills were not prepared for game build {build}: {error}");
        }
    }
}

fn build_of(client_version: &str) -> Option<u32> {
    Version::try_from_client_exe(client_version)?.build_number()
}

fn version_of_build(build: u32, client_versions: &[String]) -> Option<Version> {
    client_versions
        .iter()
        .filter_map(|raw| Version::try_from_client_exe(raw))
        .find(|version| version.build_number() == Some(build))
}

async fn build_off_thread(
    cache_dir: &Path,
    game_root: Option<&Path>,
    build: u32,
    version: Option<Version>,
) -> Outcome {
    let cache_dir = cache_dir.to_path_buf();
    let game_root = game_root.map(Path::to_path_buf);
    let (sender, receiver) = oneshot::channel();
    let spawned = thread::Builder::new()
        .name("skill catalog".into())
        .stack_size(PARSER_STACK)
        .spawn(move || {
            sender.send(cached_or_built(
                &cache_dir,
                game_root.as_deref(),
                build,
                version,
            ))
        });
    if spawned.is_err() {
        return Outcome::NotAttempted;
    }
    receiver.await.unwrap_or(Outcome::Failed)
}

fn cached_or_built(
    cache_dir: &Path,
    game_root: Option<&Path>,
    build: u32,
    version: Option<Version>,
) -> Outcome {
    if let Some(catalog) = read_cached(cache_dir, build) {
        return Outcome::Built(catalog);
    }
    let (Some(game_root), Some(version)) = (game_root, version) else {
        return Outcome::NotAttempted;
    };
    let Some(catalog) = build_catalog(game_root, &version) else {
        return Outcome::Failed;
    };
    if let Err(error) = write_cached(cache_dir, &catalog) {
        log::warn!("could not save the captain skills for later: {error}");
    }
    Outcome::Built(catalog)
}

fn build_catalog(game_root: &Path, version: &Version) -> Option<SkillCatalog> {
    match panic::catch_unwind(AssertUnwindSafe(|| read_catalog(game_root, version))) {
        Ok(Ok(catalog)) => Some(catalog),
        Ok(Err(error)) => {
            log::warn!("captain skills are unavailable: {error}");
            None
        }
        Err(_) => {
            log::warn!(
                "captain skills are unavailable: this game build's parameters are in a shape Crowsnest cannot read"
            );
            None
        }
    }
}

fn read_catalog(game_root: &Path, version: &Version) -> Result<SkillCatalog, BuildError> {
    let build = version
        .build_number()
        .ok_or("the game version has no build number")?;
    let resources = load_game_resources(game_root, version)?;
    let provider = GameMetadataProvider::from_vfs(&resources.vfs)?;
    let translations = File::open(translations_path(game_root, build))?;
    provider.set_translations(gettext::Catalog::parse(translations)?);
    let crew = provider
        .params()
        .iter()
        .find_map(|param| param.crew().filter(|crew| crew.skills().is_some()))
        .ok_or("no commander in the game parameters has skills")?;
    let grids = GRID_CLASSES
        .iter()
        .filter_map(|(species, class)| {
            let slots = skill_grid(version, *species)?;
            let skills = slots
                .iter()
                .filter_map(|slot| {
                    skill_slot(crew, slot, *species, &provider, &resources.vfs, version)
                })
                .collect();
            Some(SkillGrid {
                ship_class: *class,
                skills,
            })
        })
        .collect();
    Ok(SkillCatalog { build, grids })
}

fn skill_slot(
    crew: &Crew,
    slot: &GridSlot,
    species: Species,
    provider: &GameMetadataProvider,
    vfs: &VfsPath,
    version: &Version,
) -> Option<SkillSlot> {
    let skill = crew
        .skills()?
        .iter()
        .find(|skill| skill.internal_name().as_str() == slot.skill)?;
    let icon = GuiAsset::CrewSkill {
        name: skill.internal_name(),
    }
    .read(vfs, Some(version))
    .map(|png| format!("{PNG_DATA_URL}{}", STANDARD.encode(png)));
    Some(SkillSlot {
        id: u8::try_from(skill.skill_type().raw()).ok()?,
        name: skill
            .translated_name(provider, version)
            .unwrap_or_else(|| skill.internal_name().to_string()),
        description: skill
            .description(species, provider, version)
            .map(|text| with_plain_keys(&text)),
        cost: slot.tier + 1,
        column: slot.column,
        icon,
    })
}

fn with_plain_keys(description: &str) -> String {
    match KEY_PLACEHOLDER.as_ref() {
        Some(placeholder) => placeholder
            .replace_all(description, |command: &Captures| key_name(&command[1]))
            .into_owned(),
        None => description.to_owned(),
    }
}

fn key_name(command: &str) -> String {
    KEY_NAMES
        .iter()
        .find(|(known, _)| *known == command)
        .map(|(_, name)| (*name).to_owned())
        .unwrap_or_else(|| format!("the {} key", command.to_lowercase().replace('_', " ")))
}

fn cache_path(cache_dir: &Path, build: u32) -> PathBuf {
    cache_dir.join(format!("{CACHE_FILE_PREFIX}{build}{CACHE_FILE_SUFFIX}"))
}

fn read_cached(cache_dir: &Path, build: u32) -> Option<SkillCatalog> {
    let bytes = fs::read(cache_path(cache_dir, build)).ok()?;
    serde_json::from_slice::<SkillCatalog>(&bytes)
        .inspect_err(|error| log::warn!("ignoring an unreadable captain skills cache: {error}"))
        .ok()
        .filter(|catalog| catalog.build == build)
}

fn write_cached(cache_dir: &Path, catalog: &SkillCatalog) -> io::Result<()> {
    fs::create_dir_all(cache_dir)?;
    let target = cache_path(cache_dir, catalog.build);
    let staging = target.with_extension("json.tmp");
    fs::write(
        &staging,
        serde_json::to_vec(catalog).map_err(io::Error::other)?,
    )?;
    fs::rename(&staging, &target).inspect_err(|_| {
        let _ = fs::remove_file(&staging);
    })?;
    remove_other_catalogs(cache_dir, &target);
    Ok(())
}

fn remove_other_catalogs(cache_dir: &Path, kept: &Path) {
    fs::read_dir(cache_dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != kept && is_catalog_file(path))
        .for_each(|path| {
            if let Err(error) = fs::remove_file(&path) {
                log::warn!("could not remove an old captain skills cache: {error}");
            }
        });
}

fn is_catalog_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_prefix(CACHE_FILE_PREFIX))
        .and_then(|rest| rest.strip_suffix(CACHE_FILE_SUFFIX))
        .is_some_and(|build| build.parse::<u32>().is_ok())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const BUILD: u32 = 13_699_633;
    const EARLIER_BUILD: u32 = 13_533_378;

    fn catalog(build: u32) -> SkillCatalog {
        SkillCatalog {
            build,
            grids: vec![SkillGrid {
                ship_class: ShipClass::Cruiser,
                skills: vec![SkillSlot {
                    id: 3,
                    name: "Grease the Gears".into(),
                    description: Some("+15% Main battery traverse speed".into()),
                    cost: 1,
                    column: 1,
                    icon: Some(format!("{PNG_DATA_URL}iVBORw0KGgo=")),
                }],
            }],
        }
    }

    fn file_names(dir: &Path) -> BTreeSet<String> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[tokio::test]
    async fn a_catalog_saved_for_a_build_is_served_without_the_game_files() {
        let dir = tempfile::tempdir().unwrap();
        write_cached(dir.path(), &catalog(BUILD)).unwrap();
        let served = SkillCatalogs::default()
            .catalog(dir.path(), None, BUILD, &[])
            .await;
        assert_eq!(served.as_deref(), Ok(&catalog(BUILD)));
    }

    #[tokio::test]
    async fn a_catalog_once_served_is_kept_in_memory() {
        let dir = tempfile::tempdir().unwrap();
        write_cached(dir.path(), &catalog(BUILD)).unwrap();
        let catalogs = SkillCatalogs::default();
        catalogs
            .catalog(dir.path(), None, BUILD, &[])
            .await
            .unwrap();
        fs::remove_file(cache_path(dir.path(), BUILD)).unwrap();
        let served = catalogs.catalog(dir.path(), None, BUILD, &[]).await;
        assert_eq!(served.as_deref(), Ok(&catalog(BUILD)));
    }

    #[tokio::test]
    async fn a_build_with_no_saved_catalog_and_no_game_files_is_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        write_cached(dir.path(), &catalog(EARLIER_BUILD)).unwrap();
        let served = SkillCatalogs::default()
            .catalog(dir.path(), None, BUILD, &[])
            .await;
        assert_eq!(served.err(), Some(SKILLS_UNAVAILABLE));
    }

    #[tokio::test]
    async fn a_build_whose_game_files_could_not_be_read_is_not_read_again() {
        let cache = tempfile::tempdir().unwrap();
        let game = tempfile::tempdir().unwrap();
        let versions = ["15,11,0,13699633".to_owned()];
        let catalogs = SkillCatalogs::default();
        let first = catalogs
            .catalog(cache.path(), Some(game.path()), BUILD, &versions)
            .await;
        assert_eq!(first.err(), Some(SKILLS_UNAVAILABLE));
        write_cached(cache.path(), &catalog(BUILD)).unwrap();
        let again = catalogs
            .catalog(cache.path(), Some(game.path()), BUILD, &versions)
            .await;
        assert_eq!(again.err(), Some(SKILLS_UNAVAILABLE));
    }

    #[tokio::test]
    async fn a_build_requested_before_its_game_files_are_known_is_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let catalogs = SkillCatalogs::default();
        let first = catalogs.catalog(dir.path(), None, BUILD, &[]).await;
        assert_eq!(first.err(), Some(SKILLS_UNAVAILABLE));
        write_cached(dir.path(), &catalog(BUILD)).unwrap();
        let again = catalogs.catalog(dir.path(), None, BUILD, &[]).await;
        assert_eq!(again.as_deref(), Ok(&catalog(BUILD)));
    }

    #[test]
    fn saving_a_catalog_removes_the_catalogs_of_other_builds_only() {
        let dir = tempfile::tempdir().unwrap();
        write_cached(dir.path(), &catalog(EARLIER_BUILD)).unwrap();
        fs::write(dir.path().join("ships-eu.json"), b"{}").unwrap();
        fs::write(dir.path().join("skills-notes.json"), b"{}").unwrap();
        write_cached(dir.path(), &catalog(BUILD)).unwrap();
        let expected: BTreeSet<String> =
            ["ships-eu.json", "skills-13699633.json", "skills-notes.json"]
                .into_iter()
                .map(String::from)
                .collect();
        assert_eq!(file_names(dir.path()), expected);
        assert_eq!(read_cached(dir.path(), BUILD), Some(catalog(BUILD)));
    }

    #[test]
    fn key_placeholders_in_descriptions_read_as_plain_key_names() {
        assert_eq!(
            with_plain_keys(
                "press [CMD_FREE_CURSOR], hover the cursor over an enemy ship and press [CMD_SHOOT]."
            ),
            "press the free cursor key, hover the cursor over an enemy ship and press the fire key."
        );
        assert_eq!(
            with_plain_keys(
                "AA Defense Priority is activated by pressing [CMD_SET_PRIORITY_SECTOR]."
            ),
            "AA Defense Priority is activated by pressing the priority sector key."
        );
        assert_eq!(
            with_plain_keys("Hold [CMD_ZOOM_IN_2] to look closer."),
            "Hold the zoom in 2 key to look closer."
        );
        assert_eq!(
            with_plain_keys("+15% Main battery traverse speed"),
            "+15% Main battery traverse speed"
        );
    }

    #[test]
    fn the_game_version_for_a_build_comes_from_the_client_version_carrying_it() {
        let versions = ["15,10,0,13533378".to_owned(), "15,11,0,13699633".to_owned()];
        assert_eq!(
            version_of_build(BUILD, &versions),
            Version::try_from_client_exe("15,11,0,13699633")
        );
        assert_eq!(version_of_build(13_000_000, &versions), None);
    }
}
