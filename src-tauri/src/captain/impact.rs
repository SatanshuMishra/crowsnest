use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::slice;
use std::thread;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::sync::{Mutex, oneshot};
use wowsunpack::Rc;
use wowsunpack::data::{ResourceLoader, Version};
use wowsunpack::game_assets::GuiAsset;
use wowsunpack::game_data::{load_game_resources, translations_path};
use wowsunpack::game_params::keys::{
    UC_TYPE_ARTILLERY, UC_TYPE_ENGINE, UC_TYPE_HULL, UC_TYPE_SUO, UC_TYPE_TORPEDOES,
};
use wowsunpack::game_params::provider::GameMetadataProvider;
use wowsunpack::game_params::skill_grid_data::skill_grid;
use wowsunpack::game_params::translations::{
    generated_param_description, translate_exterior, translate_module,
};
use wowsunpack::game_params::ttx::components::ShipTtxComponents;
use wowsunpack::game_params::ttx::effects::TriggerCondition;
use wowsunpack::game_params::ttx::labels::TtxStat;
use wowsunpack::game_params::ttx::model::StatRow;
use wowsunpack::game_params::ttx::modifiers::ModifierBundle;
use wowsunpack::game_params::ttx::{
    EffectActivation, EffectId, EffectKind, EffectsState, HealthFraction, Loadout,
    ShipUpgradeSelection,
};
use wowsunpack::game_params::types::{
    CrewSkill, CrewSkillModifier, CrewSkillName, CrewSkillType, GameParamProvider, Interpolator,
    KnownCrewSkill, Param, Species,
};
use wowsunpack::game_types::GameParamId;

use crate::arena::division::PARSER_STACK;
use crate::captain::loadout::{AlliedBuilds, EXTERIORS_LIMIT, ShipBuild, UPGRADE_SLOTS_LIMIT};
use crate::model::{
    CaptainImpacts, ImpactEffect, ImpactLine, ImpactUnit, LoadoutItem, ShipLoadout, SkillCondition,
    SkillImpact,
};

pub const IMPACTS_UNAVAILABLE: &str = "Crowsnest could not work out what the captain skills, upgrades and signal flags change on these ships.";

const HALF_HEALTH: f32 = 0.5;
const ONE_STACK: u32 = 1;
const UNCHANGED_WITHIN: f32 = 1e-6;
const PERCENT_PER_FRACTION: f64 = 100.0;
const UNKNOWN_CONSUMABLE: &str = "Consumable";
const UNKNOWN_UPGRADE: &str = "Unknown upgrade";
const PNG_DATA_URL: &str = "data:image/png;base64,";
const NO_BREAK_SPACE: char = '\u{a0}';

const CONSUMABLE_NAMES: [(&str, &str); 27] = [
    ("activeManeuvering", "Evasive Maneuvers"),
    ("airDefenseDisp", "Defensive AA Fire"),
    ("artilleryBoosters", "Main Battery Reload Booster"),
    ("auxTorpBooster", "Weaponry Coordination"),
    ("callFighters", "Patrol Fighters"),
    ("crashCrew", "Damage Control Party"),
    ("depthCharges", "Depth Charges"),
    ("fastRudders", "Enhanced Rudder Gears"),
    ("fighter", "Fighters"),
    ("goDeep", "Dive"),
    ("healForsage", "Engine Cooling"),
    ("hydrophone", "Hydrophone"),
    ("minefield", "Minefield"),
    ("planeSmokeGenerator", "Smoke Curtain Generator"),
    ("planeTacticalFighters", "Patrol Fighters"),
    ("regenCrew", "Repair Party"),
    ("regenerateHealth", "Repair"),
    ("rls", "Surveillance Radar"),
    ("scout", "Spotting Aircraft"),
    ("smokeGenerator", "Smoke Generator"),
    ("sonar", "Hydroacoustic Search"),
    ("speedBoosters", "Engine Boost"),
    ("submarineLocator", "Submarine Surveillance"),
    ("subsEnergyFreeze", "Reserve Battery Unit"),
    ("torpedoReloader", "Torpedo Reload Booster"),
    ("weaponReloadBooster", "Main Armament Firing Rate"),
    ("reconnaissanceSquad", "Patrol Bombers"),
];

const AMMO_NAMES: [(&str, &str); 3] = [("HE", "HE"), ("AP", "AP"), ("CS", "SAP")];

type Modernizations = Vec<(String, Vec<CrewSkillModifier>)>;
type ImpactError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Helps {
    Higher,
    Lower,
    Neither,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    Plain,
    Ammo,
    Mount,
    Torpedo,
    Consumable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StatSpec {
    name: &'static str,
    unit: ImpactUnit,
    helps: Helps,
    naming: Naming,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Situation {
    condition: SkillCondition,
    activation: EffectActivation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Variant {
    skills: Vec<u8>,
    layers: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Sides {
    before: Variant,
    after: Variant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ItemKind {
    Upgrade,
    Signal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slot {
    Empty,
    Unknown(u64),
    Fitted(usize),
}

struct Layered<F> {
    full: Variant,
    full_rows: Vec<StatRow>,
    rows: F,
}

struct Computed {
    battle_id: String,
    builds: BTreeMap<String, ShipBuild>,
    impacts: CaptainImpacts,
}

#[derive(Default)]
pub struct SkillImpacts(Mutex<Option<Computed>>);

impl SkillImpacts {
    pub async fn impacts(
        &self,
        game_root: PathBuf,
        builds: AlliedBuilds,
    ) -> Result<CaptainImpacts, &'static str> {
        self.cached_or(builds, |builds| compute_off_thread(game_root, builds))
            .await
    }

    async fn cached_or<F, Fut>(
        &self,
        builds: AlliedBuilds,
        compute: F,
    ) -> Result<CaptainImpacts, &'static str>
    where
        F: FnOnce(AlliedBuilds) -> Fut,
        Fut: Future<Output = Result<CaptainImpacts, &'static str>>,
    {
        let mut held = self.0.lock().await;
        if let Some(known) = held.as_ref().filter(|known| covers(known, &builds)) {
            return Ok(known.impacts.clone());
        }
        let battle_id = builds.battle_id.clone();
        let ships = builds.ships.clone();
        let outcome = compute(builds).await;
        if let Ok(impacts) = &outcome {
            *held = Some(Computed {
                battle_id,
                builds: ships,
                impacts: impacts.clone(),
            });
        }
        outcome
    }
}

fn covers(known: &Computed, builds: &AlliedBuilds) -> bool {
    known.battle_id == builds.battle_id
        && builds
            .ships
            .iter()
            .all(|(name, build)| known.builds.get(name) == Some(build))
}

async fn compute_off_thread(
    game_root: PathBuf,
    builds: AlliedBuilds,
) -> Result<CaptainImpacts, &'static str> {
    let (sender, receiver) = oneshot::channel();
    thread::Builder::new()
        .name("skill impacts".into())
        .stack_size(PARSER_STACK)
        .spawn(move || sender.send(guarded(&game_root, &builds)))
        .map_err(|_| IMPACTS_UNAVAILABLE)?;
    receiver.await.unwrap_or(Err(IMPACTS_UNAVAILABLE))
}

fn guarded(game_root: &Path, builds: &AlliedBuilds) -> Result<CaptainImpacts, &'static str> {
    match panic::catch_unwind(AssertUnwindSafe(|| impacts_in_game(game_root, builds))) {
        Ok(Ok(impacts)) => Ok(impacts),
        Ok(Err(error)) => {
            log::warn!("captain skill impacts are unavailable: {error}");
            Err(IMPACTS_UNAVAILABLE)
        }
        Err(_) => {
            log::warn!(
                "captain skill impacts are unavailable: this game build's parameters are in a shape Crowsnest cannot read"
            );
            Err(IMPACTS_UNAVAILABLE)
        }
    }
}

fn impacts_in_game(game_root: &Path, builds: &AlliedBuilds) -> Result<CaptainImpacts, ImpactError> {
    if builds.ships.is_empty() {
        return Ok(CaptainImpacts {
            battle_id: builds.battle_id.clone(),
            players: BTreeMap::new(),
            icons: BTreeMap::new(),
        });
    }
    let version = builds.version;
    let resources = load_game_resources(game_root, &version)?;
    let provider = GameMetadataProvider::from_vfs(&resources.vfs)?;
    let text = translated(&provider, game_root, &version);
    let players: BTreeMap<String, ShipLoadout> = builds
        .ships
        .iter()
        .filter_map(|(name, build)| {
            Some((name.clone(), loadout_for(build, &provider, text, version)?))
        })
        .collect();
    let icons = icons_of(&players, |asset| asset.read(&resources.vfs, Some(&version)));
    Ok(CaptainImpacts {
        battle_id: builds.battle_id.clone(),
        players,
        icons,
    })
}

fn translated<'p>(
    provider: &'p GameMetadataProvider,
    game_root: &Path,
    version: &Version,
) -> Option<&'p dyn ResourceLoader> {
    match load_translations(provider, game_root, version) {
        Ok(()) => Some(provider),
        Err(error) => {
            log::warn!("upgrade and signal flag names are unavailable: {error}");
            None
        }
    }
}

fn load_translations(
    provider: &GameMetadataProvider,
    game_root: &Path,
    version: &Version,
) -> Result<(), ImpactError> {
    let build = version
        .build_number()
        .ok_or("the game version has no build number")?;
    let translations = File::open(translations_path(game_root, build))?;
    provider.set_translations(gettext::Catalog::parse(translations)?);
    Ok(())
}

fn loadout_for(
    build: &ShipBuild,
    provider: &dyn GameParamProvider,
    text: Option<&dyn ResourceLoader>,
    version: Version,
) -> Option<ShipLoadout> {
    let param = provider.game_param_by_id(GameParamId::from(build.ship_params_id))?;
    let ship = FittedShip::of(&param, &build.units, provider)?;
    let crew = crew_param(build.crew_params_id, provider)?;
    let skills = crew.crew()?.skills()?;
    let (slots, fitted) = slots_of(within(&build.upgrades, UPGRADE_SLOTS_LIMIT), provider);
    let equipped: Vec<Rc<Param>> = fitted
        .iter()
        .cloned()
        .chain(signal_flags(
            within(&build.exteriors, EXTERIORS_LIMIT),
            provider,
        ))
        .collect();
    let modernizations = modernizations_of(&equipped, ship.species, version);
    let full = full_build(&build.skills, equipped.len());
    let layered = Layered::new(full, |variant: &Variant, state: &EffectsState| {
        let chosen: Modernizations = variant
            .layers
            .iter()
            .filter_map(|at| modernizations.get(*at).cloned())
            .collect();
        ship.rows(
            &picked(skills, &variant.skills),
            &chosen,
            state,
            provider,
            version,
        )
    });
    if layered.is_none() {
        log::warn!("the full build of {} could not be worked out", param.name());
    }
    let items: Vec<LoadoutItem> = equipped
        .iter()
        .zip(&modernizations)
        .enumerate()
        .map(|(at, (param, (_, modifiers)))| {
            let kind = if at < fitted.len() {
                ItemKind::Upgrade
            } else {
                ItemKind::Signal
            };
            let lines = match &layered {
                Some(layered) if !modifiers.is_empty() => layered
                    .lines(&layer_sides(&layered.full, at), None)
                    .unwrap_or_else(|| {
                        log::warn!("the build without {} could not be worked out", param.name());
                        Vec::new()
                    }),
                _ => Vec::new(),
            };
            item_of(param, kind, lines, ship.species, text, version)
        })
        .collect();
    Some(ShipLoadout {
        skills: layered
            .as_ref()
            .map(|layered| ship.skill_impacts(layered, skills, provider, version))
            .unwrap_or_default(),
        upgrades: slots.iter().map(|slot| slot_item(*slot, &items)).collect(),
        signals: items.iter().skip(fitted.len()).cloned().collect(),
    })
}

fn within<T>(items: &[T], limit: usize) -> &[T] {
    items.get(..limit).unwrap_or(items)
}

fn picked(skills: &[CrewSkill], ids: &[u8]) -> Vec<CrewSkill> {
    ids.iter()
        .filter_map(|id| {
            skills
                .iter()
                .find(|skill| u8::try_from(skill.skill_type().raw()).ok() == Some(*id))
                .cloned()
        })
        .collect()
}

fn crew_param(id: Option<u64>, provider: &dyn GameParamProvider) -> Option<Rc<Param>> {
    let has_skills = |param: &Param| param.crew().is_some_and(|crew| crew.skills().is_some());
    id.and_then(|id| provider.game_param_by_id(GameParamId::from(id)))
        .filter(|param| has_skills(param))
        .or_else(|| {
            provider
                .params()
                .iter()
                .find(|param| has_skills(param))
                .cloned()
        })
}

fn slots_of(
    upgrades: &[Option<u64>],
    provider: &dyn GameParamProvider,
) -> (Vec<Slot>, Vec<Rc<Param>>) {
    upgrades.iter().fold(
        (Vec::new(), Vec::new()),
        |(slots, fitted), upgrade| match upgrade.map(|id| (id, upgrade_param(id, provider))) {
            None => ([slots, vec![Slot::Empty]].concat(), fitted),
            Some((id, None)) => ([slots, vec![Slot::Unknown(id)]].concat(), fitted),
            Some((_, Some(param))) => {
                let slot = Slot::Fitted(fitted.len());
                ([slots, vec![slot]].concat(), [fitted, vec![param]].concat())
            }
        },
    )
}

fn upgrade_param(id: u64, provider: &dyn GameParamProvider) -> Option<Rc<Param>> {
    provider
        .game_param_by_id(GameParamId::from(id))
        .filter(|param| param.modernization().is_some())
}

fn signal_flags(exteriors: &[u64], provider: &dyn GameParamProvider) -> Vec<Rc<Param>> {
    exteriors
        .iter()
        .filter_map(|id| provider.game_param_by_id(GameParamId::from(*id)))
        .filter(|param| is_signal_flag(param))
        .collect()
}

fn is_signal_flag(param: &Param) -> bool {
    param.species().and_then(|species| species.known()) == Some(&Species::Flags)
}

fn modernizations_of(equipped: &[Rc<Param>], species: Species, version: Version) -> Modernizations {
    equipped
        .iter()
        .map(|param| {
            let kept = classifiable(modifiers_of(param), species, version);
            (param.name().to_owned(), kept)
        })
        .collect()
}

fn modifiers_of(param: &Param) -> &[CrewSkillModifier] {
    param
        .modernization()
        .map(|upgrade| upgrade.modifiers())
        .or_else(|| param.exterior().map(|exterior| exterior.modifiers()))
        .unwrap_or_default()
}

fn classifiable(
    modifiers: &[CrewSkillModifier],
    species: Species,
    version: Version,
) -> Vec<CrewSkillModifier> {
    modifiers
        .iter()
        .filter(|modifier| {
            ModifierBundle::from_modifiers(slice::from_ref(*modifier), species, version).is_ok()
        })
        .cloned()
        .collect()
}

fn item_of(
    param: &Param,
    kind: ItemKind,
    lines: Vec<ImpactLine>,
    species: Species,
    text: Option<&dyn ResourceLoader>,
    version: Version,
) -> LoadoutItem {
    let name = text
        .and_then(|loader| translated_name(param, kind, loader))
        .map_or_else(|| param.name().to_owned(), |name| plain_spaces(&name));
    let effects = text
        .and_then(|loader| generated_param_description(param, species, loader, version))
        .map(|description| effect_lines(&description))
        .unwrap_or_default();
    LoadoutItem {
        key: param.name().to_owned(),
        name,
        effects,
        lines,
    }
}

fn translated_name(param: &Param, kind: ItemKind, loader: &dyn ResourceLoader) -> Option<String> {
    let name = match kind {
        ItemKind::Upgrade => translate_module(param.name(), loader).0,
        ItemKind::Signal => translate_exterior(param, loader).0,
    };
    name.filter(|name| !name.trim().is_empty())
}

fn unknown_upgrade(id: u64) -> LoadoutItem {
    LoadoutItem {
        key: id.to_string(),
        name: UNKNOWN_UPGRADE.to_owned(),
        effects: Vec::new(),
        lines: Vec::new(),
    }
}

fn slot_item(slot: Slot, items: &[LoadoutItem]) -> Option<LoadoutItem> {
    match slot {
        Slot::Empty => None,
        Slot::Unknown(id) => Some(unknown_upgrade(id)),
        Slot::Fitted(at) => items.get(at).cloned(),
    }
}

fn effect_lines(description: &str) -> Vec<String> {
    description
        .lines()
        .map(|line| plain_spaces(line.trim()))
        .filter(|line| line.chars().any(|letter| letter.is_ascii_digit()))
        .collect()
}

fn plain_spaces(text: &str) -> String {
    text.replace(NO_BREAK_SPACE, " ")
}

fn icons_of(
    players: &BTreeMap<String, ShipLoadout>,
    read: impl Fn(&GuiAsset<'_>) -> Option<Vec<u8>>,
) -> BTreeMap<String, String> {
    icon_keys(players)
        .into_iter()
        .filter_map(|(key, kind)| {
            let asset = match kind {
                ItemKind::Upgrade => GuiAsset::Modernization(&key),
                ItemKind::Signal => GuiAsset::SignalFlag(&key),
            };
            let png = read(&asset)?;
            Some((
                key.clone(),
                format!("{PNG_DATA_URL}{}", STANDARD.encode(png)),
            ))
        })
        .collect()
}

fn icon_keys(players: &BTreeMap<String, ShipLoadout>) -> BTreeMap<String, ItemKind> {
    players
        .values()
        .flat_map(|loadout| {
            let upgrades = loadout
                .upgrades
                .iter()
                .flatten()
                .map(|item| (item.key.clone(), ItemKind::Upgrade));
            let signals = loadout
                .signals
                .iter()
                .map(|item| (item.key.clone(), ItemKind::Signal));
            upgrades.chain(signals)
        })
        .collect()
}

fn selection_of(
    ship: &Param,
    units: &[u64],
    provider: &dyn GameParamProvider,
) -> ShipUpgradeSelection {
    let stock = ShipUpgradeSelection::stock(ship);
    let fitted: Vec<(String, String)> = units
        .iter()
        .filter_map(|id| {
            let unit = provider.game_param_by_id(GameParamId::from(*id))?;
            let slot = unit.unit()?.uc_type()?.to_owned();
            Some((slot, unit.name().to_owned()))
        })
        .collect();
    match ship.vehicle().and_then(|vehicle| vehicle.ttx_components()) {
        Some(components) => selection_from(&fitted, components, &stock),
        None => stock,
    }
}

fn selection_from(
    fitted: &[(String, String)],
    components: &ShipTtxComponents,
    stock: &ShipUpgradeSelection,
) -> ShipUpgradeSelection {
    let pick = |slot: &str, known: &dyn Fn(&str) -> bool, fallback: &Option<String>| {
        fitted
            .iter()
            .find(|(fitted_slot, name)| fitted_slot == slot && known(name))
            .map(|(_, name)| name.clone())
            .or_else(|| fallback.clone())
    };
    ShipUpgradeSelection::new(
        pick(
            UC_TYPE_HULL,
            &|name| components.hulls.contains_key(name),
            &stock.hull,
        ),
        pick(
            UC_TYPE_ENGINE,
            &|name| components.engines.contains_key(name),
            &stock.engine,
        ),
        pick(
            UC_TYPE_ARTILLERY,
            &|name| components.artillery.contains_key(name),
            &stock.artillery,
        ),
        pick(
            UC_TYPE_TORPEDOES,
            &|name| components.torpedoes.contains_key(name),
            &stock.torpedoes,
        ),
        pick(
            UC_TYPE_SUO,
            &|name| components.fire_controls.contains_key(name),
            &stock.fire_control,
        ),
    )
}

struct FittedShip<'a> {
    param: &'a Param,
    species: Species,
    level: u32,
    selection: ShipUpgradeSelection,
}

impl<'a> FittedShip<'a> {
    fn of(param: &'a Param, units: &[u64], provider: &dyn GameParamProvider) -> Option<Self> {
        Some(Self {
            param,
            species: param
                .species()
                .and_then(|species| species.known().copied())?,
            level: param.vehicle()?.level(),
            selection: selection_of(param, units, provider),
        })
    }
}

impl FittedShip<'_> {
    fn rows(
        &self,
        skills: &[CrewSkill],
        modernizations: &[(String, Vec<CrewSkillModifier>)],
        state: &EffectsState,
        provider: &dyn GameParamProvider,
        version: Version,
    ) -> Option<Vec<StatRow>> {
        let loadout = Loadout {
            skills,
            modernizations,
            ship: self.param,
        };
        let modifiers = loadout
            .effects(provider, version)
            .resolve(state, self.species, version)
            .ok()?;
        Some(
            modifiers
                .stats(self.param, &self.selection, self.level, provider)
                .rows(),
        )
    }

    fn situation_of(
        &self,
        skill: &CrewSkill,
        provider: &dyn GameParamProvider,
        version: Version,
    ) -> Option<Situation> {
        let alone = [skill.clone()];
        let own = EffectId::Skill(skill.internal_name().clone());
        Loadout {
            skills: &alone,
            modernizations: &[],
            ship: self.param,
        }
        .effects(provider, version)
        .iter()
        .filter(|effect| *effect.id() == own)
        .find_map(|effect| situation(effect.kind()))
        .or_else(|| health_scaled(skill.internal_name(), skill.skill_type()))
    }

    fn skill_impacts<F>(
        &self,
        layered: &Layered<F>,
        skills: &[CrewSkill],
        provider: &dyn GameParamProvider,
        version: Version,
    ) -> Vec<SkillImpact>
    where
        F: Fn(&Variant, &EffectsState) -> Option<Vec<StatRow>>,
    {
        let Some(grid) = skill_grid(&version, self.species) else {
            return Vec::new();
        };
        grid.iter()
            .filter_map(|slot| {
                skills
                    .iter()
                    .find(|skill| skill.internal_name().as_str() == slot.skill)
            })
            .filter_map(|skill| {
                let id = u8::try_from(skill.skill_type().raw()).ok()?;
                self.impact_of(layered, skill, id, provider, version)
            })
            .collect()
    }

    fn impact_of<F>(
        &self,
        layered: &Layered<F>,
        skill: &CrewSkill,
        id: u8,
        provider: &dyn GameParamProvider,
        version: Version,
    ) -> Option<SkillImpact>
    where
        F: Fn(&Variant, &EffectsState) -> Option<Vec<StatRow>>,
    {
        let situation = self.situation_of(skill, provider, version);
        let state = situation.map(|situation| {
            EffectsState::default().set(
                EffectId::Skill(skill.internal_name().clone()),
                situation.activation,
            )
        });
        let lines = layered.lines(&skill_sides(&layered.full, id), state.as_ref())?;
        let condition = situation.map(|situation| situation.condition);
        (!lines.is_empty()).then_some(SkillImpact {
            id,
            lines,
            condition,
        })
    }
}

impl<F> Layered<F>
where
    F: Fn(&Variant, &EffectsState) -> Option<Vec<StatRow>>,
{
    fn new(full: Variant, rows: F) -> Option<Self> {
        let full_rows = rows(&full, &EffectsState::default())?;
        Some(Self {
            full,
            full_rows,
            rows,
        })
    }

    fn rows_of(
        &self,
        variant: &Variant,
        state: Option<&EffectsState>,
    ) -> Option<Cow<'_, [StatRow]>> {
        match state {
            None if *variant == self.full => Some(Cow::Borrowed(self.full_rows.as_slice())),
            None => (self.rows)(variant, &EffectsState::default()).map(Cow::Owned),
            Some(state) => (self.rows)(variant, state).map(Cow::Owned),
        }
    }

    fn lines(&self, sides: &Sides, state: Option<&EffectsState>) -> Option<Vec<ImpactLine>> {
        let before = self.rows_of(&sides.before, state)?;
        let after = self.rows_of(&sides.after, state)?;
        Some(lines_between(&before, &after))
    }
}

fn full_build(learned: &[u8], layers: usize) -> Variant {
    Variant {
        skills: learned.to_vec(),
        layers: (0..layers).collect(),
    }
}

fn skill_sides(full: &Variant, skill: u8) -> Sides {
    if full.skills.contains(&skill) {
        let without = Variant {
            skills: full
                .skills
                .iter()
                .copied()
                .filter(|id| *id != skill)
                .collect(),
            ..full.clone()
        };
        Sides {
            before: without,
            after: full.clone(),
        }
    } else {
        let with = Variant {
            skills: full.skills.iter().copied().chain([skill]).collect(),
            ..full.clone()
        };
        Sides {
            before: full.clone(),
            after: with,
        }
    }
}

fn layer_sides(full: &Variant, without: usize) -> Sides {
    let rest = Variant {
        layers: full
            .layers
            .iter()
            .copied()
            .filter(|at| *at != without)
            .collect(),
        ..full.clone()
    };
    Sides {
        before: rest,
        after: full.clone(),
    }
}

fn situation(kind: &EffectKind) -> Option<Situation> {
    let (condition, activation) = match kind {
        EffectKind::AlwaysOn
        | EffectKind::Consumable { .. }
        | EffectKind::InnateAdrenaline { .. } => {
            return None;
        }
        EffectKind::Binary { condition } => (condition_of(condition), EffectActivation::On),
        EffectKind::HealthScaledReload => (
            SkillCondition::Damaged,
            EffectActivation::Health(HealthFraction::new(HALF_HEALTH)),
        ),
        EffectKind::StackingPerCount { .. } | EffectKind::StackingRepeated => (
            SkillCondition::Stacking,
            EffectActivation::Stacks(ONE_STACK),
        ),
        EffectKind::Heat { heat_interpolator } => (
            SkillCondition::Other,
            EffectActivation::Heat(first_heat_level(heat_interpolator)),
        ),
    };
    Some(Situation {
        condition,
        activation,
    })
}

fn condition_of(trigger: &TriggerCondition) -> SkillCondition {
    match trigger {
        TriggerCondition::Undetected => SkillCondition::Undetected,
        TriggerCondition::Detected | TriggerCondition::OnDetected { .. } => {
            SkillCondition::Detected
        }
        TriggerCondition::EnemyWithinDetectionRange
        | TriggerCondition::EnemyWithinMainGunRange
        | TriggerCondition::EnemyWithinSecondaryRange => SkillCondition::EnemyNearby,
        TriggerCondition::NoEnemyWithinDetectionRange => SkillCondition::NoEnemyNearby,
        TriggerCondition::Outnumbered => SkillCondition::Outnumbered,
        TriggerCondition::ActiveAirDefense => SkillCondition::AirDefenseActive,
        TriggerCondition::OnConsumableActive(_) => SkillCondition::ConsumableActive,
        TriggerCondition::SubmarineBatteryLow => SkillCondition::LowBattery,
        TriggerCondition::Other(_) => SkillCondition::Other,
    }
}

fn health_scaled(name: &CrewSkillName, kind: CrewSkillType) -> Option<Situation> {
    let recognized = KnownCrewSkill::recognize(name, kind);
    let adrenaline = matches!(
        recognized.known(),
        Some(KnownCrewSkill::AdrenalineRush | KnownCrewSkill::SubmarineAdrenalineRush)
    );
    adrenaline
        .then(|| situation(&EffectKind::HealthScaledReload))
        .flatten()
}

fn first_heat_level(heat: &Interpolator) -> f32 {
    heat.points()
        .iter()
        .find(|(_, ratio)| *ratio > 0.0)
        .map_or(0.0, |(seconds, _)| *seconds)
}

fn lines_between(before: &[StatRow], after: &[StatRow]) -> Vec<ImpactLine> {
    let earlier: HashMap<(TtxStat, Option<&str>), f32> = before
        .iter()
        .filter_map(|row| Some(((row.stat, row.qualifier.as_deref()), row.value.as_f32()?)))
        .collect();
    let torpedoes = torpedo_numbers(after);
    let lines = after.iter().filter_map(|row| {
        let was = *earlier.get(&(row.stat, row.qualifier.as_deref()))?;
        let now = row.value.as_f32()?;
        changed(was, now).then(|| line(row, was, now, &torpedoes))
    });
    lines.fold(Vec::new(), |kept, line| {
        if kept.contains(&line) {
            kept
        } else {
            kept.into_iter().chain([line]).collect()
        }
    })
}

fn changed(was: f32, now: f32) -> bool {
    (now - was).abs() > UNCHANGED_WITHIN * was.abs().max(now.abs())
}

fn line(row: &StatRow, was: f32, now: f32, torpedoes: &HashMap<&str, usize>) -> ImpactLine {
    let spec = spec_of(row.stat);
    let before = in_unit(row.stat, was);
    let after = in_unit(row.stat, now);
    ImpactLine {
        label: label_of(&spec, row.qualifier.as_deref(), torpedoes),
        before,
        after,
        unit: spec.unit,
        effect: effect_of(spec.helps, before, after),
    }
}

fn in_unit(stat: TtxStat, value: f32) -> f64 {
    let widened = value.to_string().parse().unwrap_or(f64::from(value));
    match stat {
        TtxStat::ConsumableRegenerationHpSpeed => widened * PERCENT_PER_FRACTION,
        _ => widened,
    }
}

fn effect_of(helps: Helps, before: f64, after: f64) -> ImpactEffect {
    match (helps, after.partial_cmp(&before)) {
        (Helps::Higher, Some(Ordering::Greater)) | (Helps::Lower, Some(Ordering::Less)) => {
            ImpactEffect::Better
        }
        (Helps::Higher, Some(Ordering::Less)) | (Helps::Lower, Some(Ordering::Greater)) => {
            ImpactEffect::Worse
        }
        _ => ImpactEffect::Neutral,
    }
}

fn label_of(spec: &StatSpec, qualifier: Option<&str>, torpedoes: &HashMap<&str, usize>) -> String {
    match (spec.naming, qualifier) {
        (Naming::Ammo, Some(kind)) => format!("{} ({})", spec.name, ammo_name(kind)),
        (Naming::Mount, Some(mount)) => format!("{} ({mount})", spec.name),
        (Naming::Torpedo, Some(torpedo)) => torpedoes.get(torpedo).map_or_else(
            || spec.name.to_owned(),
            |number| format!("{} ({number})", spec.name),
        ),
        (Naming::Consumable, Some(consumable)) => {
            format!("{} {}", consumable_name(consumable), spec.name)
        }
        (Naming::Consumable, None) => format!("{UNKNOWN_CONSUMABLE} {}", spec.name),
        _ => spec.name.to_owned(),
    }
}

fn ammo_name(kind: &str) -> &str {
    AMMO_NAMES
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or(kind, |(_, name)| name)
}

fn consumable_name(label: &str) -> String {
    let (kind, repeat) = label.split_once(' ').unwrap_or((label, ""));
    let name = CONSUMABLE_NAMES
        .iter()
        .find(|(known, _)| *known == kind)
        .map_or_else(|| humanized(kind), |(_, name)| (*name).to_owned());
    format!("{name} {repeat}").trim_end().to_owned()
}

fn humanized(raw: &str) -> String {
    let spaced: String = raw
        .chars()
        .flat_map(|letter| {
            if letter.is_uppercase() {
                vec![' ', letter.to_ascii_lowercase()]
            } else {
                vec![letter]
            }
        })
        .collect();
    let trimmed = spaced.trim();
    trimmed
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .chain(trimmed.chars().skip(1))
        .collect()
}

fn torpedo_numbers(rows: &[StatRow]) -> HashMap<&str, usize> {
    let kinds = rows
        .iter()
        .filter(|row| spec_of(row.stat).naming == Naming::Torpedo)
        .filter_map(|row| row.qualifier.as_deref())
        .fold(Vec::new(), |kinds: Vec<&str>, kind| {
            if kinds.contains(&kind) {
                kinds
            } else {
                kinds.into_iter().chain([kind]).collect()
            }
        });
    match kinds.len() {
        0 | 1 => HashMap::new(),
        _ => kinds.into_iter().zip(1..).collect(),
    }
}

const fn spec(name: &'static str, unit: ImpactUnit, helps: Helps, naming: Naming) -> StatSpec {
    StatSpec {
        name,
        unit,
        helps,
        naming,
    }
}

fn spec_of(stat: TtxStat) -> StatSpec {
    use Helps::{Higher, Lower, Neither};
    use ImpactUnit::{
        Count, DegreesPerSecond, HitPoints, Kilometres, Knots, Metres, Millimetres, Percent, Plain,
        Seconds,
    };
    use Naming::{Ammo, Consumable, Mount, Torpedo};
    let plain = Naming::Plain;
    match stat {
        TtxStat::Health => spec("Hit points", HitPoints, Higher, plain),
        TtxStat::TorpedoProtection => spec("Torpedo protection", Percent, Higher, plain),
        TtxStat::Speed => spec("Top speed", Knots, Higher, plain),
        TtxStat::TurningRadius => spec("Turning circle radius", Metres, Lower, plain),
        TtxStat::RudderTime => spec("Rudder shift time", Seconds, Lower, plain),
        TtxStat::ArmorMin => spec("Thinnest armour", Millimetres, Higher, plain),
        TtxStat::ArmorMax => spec("Thickest armour", Millimetres, Higher, plain),
        TtxStat::BatteryCapacity => spec("Dive capacity", Plain, Higher, plain),
        TtxStat::BatteryRegeneration => spec("Dive capacity recharge", Plain, Higher, plain),
        TtxStat::ArtilleryReloadTime => spec("Main battery reload", Seconds, Lower, plain),
        TtxStat::ArtilleryRange => spec("Main battery range", Kilometres, Higher, plain),
        TtxStat::ArtilleryDispersion => spec("Main battery dispersion", Metres, Lower, plain),
        TtxStat::ArtilleryDispersionVertical => {
            spec("Main battery vertical dispersion", Metres, Lower, plain)
        }
        TtxStat::ArtilleryAmmoSwitchTime => spec("Shell switch time", Seconds, Lower, plain),
        TtxStat::GunCaliber => spec("Main battery calibre", Millimetres, Neither, plain),
        TtxStat::GunNumBarrels => spec("Barrels per main turret", Count, Neither, plain),
        TtxStat::GunNumGuns => spec("Main battery turrets", Count, Neither, plain),
        TtxStat::GunRotationSpeed => spec("Main battery traverse", DegreesPerSecond, Higher, plain),
        TtxStat::GunRotationTime => spec("Main battery turn time", Seconds, Lower, plain),
        TtxStat::ShellDamage => spec("Shell damage", HitPoints, Higher, Ammo),
        TtxStat::ShellCaliber => spec("Shell calibre", Millimetres, Neither, Ammo),
        TtxStat::ShellSpeed => spec("Shell velocity", Plain, Neither, Ammo),
        TtxStat::ShellPenetration => spec("Shell penetration", Millimetres, Higher, Ammo),
        TtxStat::ShellBurnChance => spec("Fire chance", Percent, Higher, Ammo),
        TtxStat::ShellFloodChance => spec("Flooding chance", Percent, Higher, Ammo),
        TtxStat::ShellMaxAmmo => spec("Shells carried", Count, Higher, Ammo),
        TtxStat::ShellDisabledUnderwater => {
            spec("Shells disabled underwater", Plain, Neither, Ammo)
        }
        TtxStat::SecondaryRange => spec("Secondary range", Kilometres, Higher, plain),
        TtxStat::SecondaryReloadTime => spec("Secondary reload", Seconds, Lower, Mount),
        TtxStat::SecondaryDispersion => spec("Secondary dispersion", Metres, Lower, Mount),
        TtxStat::SecondaryDispersionVertical => {
            spec("Secondary vertical dispersion", Metres, Lower, Mount)
        }
        TtxStat::SecondaryGunCaliber => spec("Secondary calibre", Millimetres, Neither, Mount),
        TtxStat::SecondaryGunNumBarrels => {
            spec("Barrels per secondary mount", Count, Neither, Mount)
        }
        TtxStat::SecondaryGunNumGuns => spec("Secondary mounts", Count, Neither, Mount),
        TtxStat::SecondaryGunRotationSpeed => {
            spec("Secondary traverse", DegreesPerSecond, Higher, Mount)
        }
        TtxStat::SecondaryGunRotationTime => spec("Secondary turn time", Seconds, Lower, Mount),
        TtxStat::SecondaryShellDamage => spec("Secondary shell damage", HitPoints, Higher, Mount),
        TtxStat::SecondaryShellCaliber => {
            spec("Secondary shell calibre", Millimetres, Neither, Mount)
        }
        TtxStat::SecondaryShellSpeed => spec("Secondary shell velocity", Plain, Neither, Mount),
        TtxStat::SecondaryShellPenetration => {
            spec("Secondary penetration", Millimetres, Higher, Mount)
        }
        TtxStat::SecondaryShellBurnChance => spec("Secondary fire chance", Percent, Higher, Mount),
        TtxStat::SecondaryShellFloodChance => {
            spec("Secondary flooding chance", Percent, Higher, Mount)
        }
        TtxStat::SecondaryShellMaxAmmo => spec("Secondary shells carried", Count, Higher, Mount),
        TtxStat::TorpedoReloadTime => spec("Torpedo reload", Seconds, Lower, plain),
        TtxStat::LauncherRotationSpeed => {
            spec("Torpedo tube traverse", DegreesPerSecond, Higher, plain)
        }
        TtxStat::LauncherRotationTime => spec("Torpedo tube turn time", Seconds, Lower, plain),
        TtxStat::LauncherNumBarrels => spec("Tubes per launcher", Count, Neither, plain),
        TtxStat::TorpedoDamage => spec("Torpedo damage", HitPoints, Higher, Torpedo),
        TtxStat::TorpedoSpeed => spec("Torpedo speed", Knots, Higher, Torpedo),
        TtxStat::TorpedoRange => spec("Torpedo range", Kilometres, Higher, Torpedo),
        TtxStat::TorpedoVisibility => spec("Torpedo detectability", Kilometres, Lower, Torpedo),
        TtxStat::TorpedoDistanceOfMaxDamage => {
            spec("Torpedo full damage distance", Kilometres, Neither, Torpedo)
        }
        TtxStat::TorpedoIsDamageIncreasing => spec(
            "Torpedo damage grows with distance",
            Plain,
            Neither,
            Torpedo,
        ),
        TtxStat::TorpedoDisabledUnderwater => {
            spec("Torpedoes disabled underwater", Plain, Neither, Torpedo)
        }
        TtxStat::FireControlMaxDist => spec("Fire control range", Kilometres, Higher, plain),
        TtxStat::ConsumableReloadTime => spec("reload", Seconds, Lower, Consumable),
        TtxStat::ConsumableWorkTime => spec("action time", Seconds, Higher, Consumable),
        TtxStat::ConsumableCharges => spec("charges", Count, Higher, Consumable),
        TtxStat::ConsumablePreparationTime => spec("preparation time", Seconds, Lower, Consumable),
        TtxStat::ConsumableMaxCapacity => spec("capacity", Plain, Higher, Consumable),
        TtxStat::ConsumableDetectionRadius => spec("range", Metres, Higher, Consumable),
        TtxStat::ConsumableRegenerationHpSpeed => spec("heal rate", Percent, Higher, Consumable),
        TtxStat::ConsumableSmokeRadius => spec("smoke radius", Kilometres, Higher, Consumable),
        TtxStat::ConsumableSmokeLifetime => spec("smoke lifetime", Seconds, Higher, Consumable),
        TtxStat::ConsumableFightersCount => spec("fighters", Count, Higher, Consumable),
        TtxStat::ConsumableCallFightersRadius => {
            spec("patrol radius", Kilometres, Higher, Consumable)
        }
        TtxStat::ConsumableCallFightersTimeDelay => {
            spec("attack delay", Seconds, Lower, Consumable)
        }
        TtxStat::ConsumableCallFightersTimeFromHeaven => {
            spec("arrival delay", Seconds, Lower, Consumable)
        }
        TtxStat::ConsumablePlaneRegenerationRate => {
            spec("aircraft heal rate", Plain, Higher, Consumable)
        }
        TtxStat::SeaDetection => spec("Detection by sea", Kilometres, Lower, plain),
        TtxStat::SeaDetectionOnFire => spec("Detection by sea on fire", Kilometres, Lower, plain),
        TtxStat::AirDetection => spec("Detection by air", Kilometres, Lower, plain),
        TtxStat::AirDetectionOnFire => spec("Detection by air on fire", Kilometres, Lower, plain),
        TtxStat::DetectionInSmoke => spec("Detection firing from smoke", Kilometres, Lower, plain),
        TtxStat::MainGunRangeDetection => spec(
            "Detection after firing main battery",
            Kilometres,
            Lower,
            plain,
        ),
        TtxStat::SecondaryRangeDetection => spec(
            "Detection after firing secondaries",
            Kilometres,
            Lower,
            plain,
        ),
        TtxStat::PeriscopeDepthDetection => {
            spec("Detection at periscope depth", Kilometres, Lower, plain)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::atomic::{self, AtomicUsize};

    use wowsunpack::data::TranslationKey;
    use wowsunpack::game_params::ttx::components::{EngineComponentStats, HullComponentStats};
    use wowsunpack::game_params::ttx::model::{AmmoCount, Hp, Knots, Seconds, StatValue};
    use wowsunpack::game_params::types::{Exterior, Km, Modernization, ParamData};
    use wowsunpack::game_types::Consumable;
    use wowsunpack::recognized::Recognized;
    use wowsunpack::rpc::entitydefs::EntitySpec;

    use super::*;

    const BATTLE_ID: &str = "2026-12-03T18:15:25|spaces/20_NE_two_brothers|Rook";
    const NEXT_BATTLE_ID: &str = "2026-12-03T18:45:10|spaces/28_naval_mission|Rook";

    fn row(stat: TtxStat, qualifier: Option<&str>, value: StatValue) -> StatRow {
        StatRow {
            stat,
            qualifier: qualifier.map(str::to_owned),
            value,
        }
    }

    fn km(value: f32) -> StatValue {
        StatValue::Km(Km::from(value))
    }

    fn seconds(value: f32) -> StatValue {
        StatValue::Seconds(Seconds::from(value))
    }

    fn damage(value: f32) -> StatValue {
        StatValue::Hp(Hp::from(value))
    }

    fn knots(value: f32) -> StatValue {
        StatValue::Knots(Knots::from(value))
    }

    fn impact_line(
        label: &str,
        (before, after): (f64, f64),
        unit: ImpactUnit,
        effect: ImpactEffect,
    ) -> ImpactLine {
        ImpactLine {
            label: label.to_owned(),
            before,
            after,
            unit,
            effect,
        }
    }

    fn labels(lines: &[ImpactLine]) -> Vec<&str> {
        lines.iter().map(|line| line.label.as_str()).collect()
    }

    fn sorted(ids: Vec<u8>) -> Vec<u8> {
        let ordered: BTreeSet<u8> = ids.into_iter().collect();
        ordered.into_iter().collect()
    }

    fn named(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    fn builds(battle_id: &str, names: &[&str]) -> AlliedBuilds {
        AlliedBuilds {
            battle_id: battle_id.to_owned(),
            version: Version::default(),
            ships: names
                .iter()
                .map(|name| {
                    let build = ShipBuild {
                        ship_params_id: 4_181_895_088,
                        skills: vec![12],
                        crew_params_id: None,
                        units: Vec::new(),
                        upgrades: Vec::new(),
                        exteriors: Vec::new(),
                    };
                    ((*name).to_owned(), build)
                })
                .collect(),
        }
    }

    async fn worked_out(
        builds: AlliedBuilds,
        computes: &AtomicUsize,
    ) -> Result<CaptainImpacts, &'static str> {
        computes.fetch_add(1, atomic::Ordering::SeqCst);
        Ok(CaptainImpacts {
            battle_id: builds.battle_id,
            players: builds
                .ships
                .into_keys()
                .map(|name| (name, unequipped()))
                .collect(),
            icons: BTreeMap::new(),
        })
    }

    fn unequipped() -> ShipLoadout {
        ShipLoadout {
            skills: Vec::new(),
            upgrades: Vec::new(),
            signals: Vec::new(),
        }
    }

    #[test]
    fn a_learned_skill_is_weighed_against_the_full_build_without_it() {
        let full = full_build(&[3, 8, 12], 2);
        let Sides { before, after } = skill_sides(&full, 8);
        assert_eq!(
            before,
            Variant {
                skills: vec![3, 12],
                layers: vec![0, 1],
            }
        );
        assert_eq!(after, full);
    }

    #[test]
    fn a_skill_not_learned_is_weighed_as_an_addition_to_the_full_build() {
        let full = full_build(&[3, 8, 12], 2);
        let Sides { before, after } = skill_sides(&full, 25);
        assert_eq!(before, full);
        assert_eq!(sorted(after.skills), vec![3, 8, 12, 25]);
        assert_eq!(after.layers, vec![0, 1]);
    }

    #[test]
    fn a_fitted_upgrade_or_flown_flag_is_weighed_against_the_full_build_without_it() {
        let full = full_build(&[3, 8], 3);
        let Sides { before, after } = layer_sides(&full, 1);
        assert_eq!(
            before,
            Variant {
                skills: vec![3, 8],
                layers: vec![0, 2],
            }
        );
        assert_eq!(after, full);
    }

    #[test]
    fn every_card_for_what_a_ship_carries_ends_at_the_full_build_value_of_each_stat() {
        let weights = [0.4_f32, 0.7, 1.3];
        let order_sensitive = |variant: &Variant, _: &EffectsState| {
            let skilled = variant
                .skills
                .iter()
                .fold(30.0_f32, |speed, id| speed * 1.01 + f32::from(*id) / 100.0);
            let speed = variant
                .layers
                .iter()
                .fold(skilled, |speed, at| speed * 1.05 + weights[*at]);
            Some(vec![
                row(TtxStat::Speed, None, knots(speed)),
                row(TtxStat::SeaDetection, None, km(40.0 - speed / 4.0)),
            ])
        };
        let layered =
            Layered::new(full_build(&[3, 8, 12], weights.len()), order_sensitive).unwrap();
        let stock = [
            row(TtxStat::Speed, None, knots(0.0)),
            row(TtxStat::SeaDetection, None, km(0.0)),
        ];
        let full: HashMap<String, f64> = lines_between(&stock, &layered.full_rows)
            .into_iter()
            .map(|line| (line.label, line.after))
            .collect();
        let carried = [3_u8, 8, 12]
            .iter()
            .map(|id| skill_sides(&layered.full, *id))
            .chain((0..weights.len()).map(|at| layer_sides(&layered.full, at)));
        for sides in carried {
            let lines = layered.lines(&sides, None).unwrap();
            assert_eq!(
                labels(&lines),
                ["Top speed", "Detection by sea"],
                "{sides:?}"
            );
            for line in &lines {
                assert_eq!(Some(&line.after), full.get(&line.label), "{sides:?}");
            }
        }
        let unlearned = layered
            .lines(&skill_sides(&layered.full, 25), None)
            .unwrap();
        for line in &unlearned {
            assert_eq!(Some(&line.before), full.get(&line.label));
        }
    }

    #[test]
    fn rows_that_changed_become_lines_saying_whether_the_change_helps() {
        let before = [
            row(TtxStat::SeaDetection, None, km(14.34)),
            row(TtxStat::ArtilleryReloadTime, None, seconds(27.0)),
            row(TtxStat::ArtilleryRange, None, km(20.1)),
        ];
        let after = [
            row(TtxStat::SeaDetection, None, km(12.906)),
            row(TtxStat::ArtilleryReloadTime, None, seconds(29.7)),
            row(TtxStat::ArtilleryRange, None, km(20.1)),
        ];
        assert_eq!(
            lines_between(&before, &after),
            vec![
                impact_line(
                    "Detection by sea",
                    (14.34, 12.906),
                    ImpactUnit::Kilometres,
                    ImpactEffect::Better
                ),
                impact_line(
                    "Main battery reload",
                    (27.0, 29.7),
                    ImpactUnit::Seconds,
                    ImpactEffect::Worse
                ),
            ]
        );
    }

    #[test]
    fn rows_without_a_number_or_seen_on_one_side_only_are_left_out() {
        let before = [
            row(
                TtxStat::TorpedoIsDamageIncreasing,
                None,
                StatValue::Bool(false),
            ),
            row(
                TtxStat::ShellMaxAmmo,
                Some("HE"),
                StatValue::Ammo(AmmoCount::Infinite),
            ),
            row(TtxStat::Health, None, damage(50_000.0)),
        ];
        let after = [
            row(
                TtxStat::TorpedoIsDamageIncreasing,
                None,
                StatValue::Bool(true),
            ),
            row(
                TtxStat::ShellMaxAmmo,
                Some("HE"),
                StatValue::Ammo(AmmoCount::Infinite),
            ),
            row(TtxStat::Speed, None, knots(30.0)),
        ];
        assert_eq!(lines_between(&before, &after), Vec::new());
    }

    #[test]
    fn rows_are_matched_on_their_qualifier_and_named_after_it() {
        let rows = |he: f32, sap: f32, big: f32, repair: f32, unknown: f32| {
            [
                row(TtxStat::ShellDamage, Some("HE"), damage(he)),
                row(TtxStat::ShellDamage, Some("AP"), damage(8_700.0)),
                row(TtxStat::ShellDamage, Some("CS"), damage(sap)),
                row(TtxStat::SecondaryReloadTime, Some("150 mm"), seconds(big)),
                row(TtxStat::SecondaryReloadTime, Some("105 mm"), seconds(3.0)),
                row(
                    TtxStat::ConsumableReloadTime,
                    Some("regenCrew"),
                    seconds(repair),
                ),
                row(
                    TtxStat::ConsumableReloadTime,
                    Some("exoticBoost"),
                    seconds(unknown),
                ),
            ]
        };
        let lines = lines_between(
            &rows(4_250.0, 5_000.0, 7.5, 80.0, 120.0),
            &rows(4_462.5, 5_250.0, 6.75, 72.0, 108.0),
        );
        assert_eq!(
            labels(&lines),
            [
                "Shell damage (HE)",
                "Shell damage (SAP)",
                "Secondary reload (150 mm)",
                "Repair Party reload",
                "Exotic boost reload",
            ]
        );
        assert_eq!(lines[2].unit, ImpactUnit::Seconds);
        assert_eq!(lines[2].effect, ImpactEffect::Better);
    }

    #[test]
    fn torpedo_tubes_changing_alike_read_as_one_line_and_two_torpedoes_are_numbered() {
        let rows =
            |turn: f32, speeds: &[(&str, f32)]| -> Vec<StatRow> {
                [
                    row(TtxStat::LauncherRotationTime, Some("0"), seconds(turn)),
                    row(TtxStat::LauncherRotationTime, Some("1"), seconds(turn)),
                ]
                .into_iter()
                .chain(speeds.iter().map(|(torpedo, speed)| {
                    row(TtxStat::TorpedoSpeed, Some(torpedo), knots(*speed))
                }))
                .collect()
            };
        let one_kind = lines_between(
            &rows(7.2, &[("PFPT027_550", 60.0)]),
            &rows(6.5, &[("PFPT027_550", 62.5)]),
        );
        assert_eq!(
            labels(&one_kind),
            ["Torpedo tube turn time", "Torpedo speed"]
        );
        let two_kinds = lines_between(
            &rows(7.2, &[("PJPT_SHALLOW", 60.0), ("PJPT_DEEP", 66.0)]),
            &rows(7.2, &[("PJPT_SHALLOW", 62.5), ("PJPT_DEEP", 68.5)]),
        );
        assert_eq!(
            labels(&two_kinds),
            ["Torpedo speed (1)", "Torpedo speed (2)"]
        );
    }

    #[test]
    fn the_repair_party_heal_rate_reads_in_percent_of_hit_points_per_second() {
        let heal = |rate: f32| {
            [row(
                TtxStat::ConsumableRegenerationHpSpeed,
                Some("regenCrew"),
                StatValue::Float(rate),
            )]
        };
        let lines = lines_between(&heal(0.005), &heal(0.006));
        assert_eq!(labels(&lines), ["Repair Party heal rate"]);
        assert!((lines[0].before - 0.5).abs() < 1e-9);
        assert!((lines[0].after - 0.6).abs() < 1e-9);
        assert_eq!(lines[0].unit, ImpactUnit::Percent);
    }

    #[test]
    fn each_stat_says_which_way_of_changing_helps_the_ship() {
        let lower_helps = [
            TtxStat::ArtilleryReloadTime,
            TtxStat::TorpedoReloadTime,
            TtxStat::SeaDetection,
            TtxStat::AirDetection,
            TtxStat::ArtilleryDispersion,
            TtxStat::RudderTime,
            TtxStat::TurningRadius,
            TtxStat::GunRotationTime,
            TtxStat::ConsumableReloadTime,
        ];
        let higher_helps = [
            TtxStat::ArtilleryRange,
            TtxStat::SecondaryRange,
            TtxStat::ShellDamage,
            TtxStat::ShellPenetration,
            TtxStat::ShellBurnChance,
            TtxStat::Health,
            TtxStat::Speed,
            TtxStat::GunRotationSpeed,
            TtxStat::ConsumableCharges,
            TtxStat::ConsumableWorkTime,
        ];
        for stat in lower_helps {
            assert_eq!(
                effect_of(spec_of(stat).helps, 10.0, 9.0),
                ImpactEffect::Better,
                "{stat:?}"
            );
            assert_eq!(
                effect_of(spec_of(stat).helps, 9.0, 10.0),
                ImpactEffect::Worse,
                "{stat:?}"
            );
        }
        for stat in higher_helps {
            assert_eq!(
                effect_of(spec_of(stat).helps, 9.0, 10.0),
                ImpactEffect::Better,
                "{stat:?}"
            );
            assert_eq!(
                effect_of(spec_of(stat).helps, 10.0, 9.0),
                ImpactEffect::Worse,
                "{stat:?}"
            );
        }
        for stat in [TtxStat::GunCaliber, TtxStat::ShellSpeed] {
            assert_eq!(
                effect_of(spec_of(stat).helps, 9.0, 10.0),
                ImpactEffect::Neutral,
                "{stat:?}"
            );
        }
        for stat in TtxStat::ALL {
            assert!(!spec_of(*stat).name.is_empty(), "{stat:?}");
        }
    }

    #[test]
    fn each_trigger_reads_as_the_situation_a_player_would_name() {
        let pairs = [
            (TriggerCondition::Undetected, SkillCondition::Undetected),
            (TriggerCondition::Detected, SkillCondition::Detected),
            (
                TriggerCondition::OnDetected { duration: 15.0 },
                SkillCondition::Detected,
            ),
            (
                TriggerCondition::EnemyWithinDetectionRange,
                SkillCondition::EnemyNearby,
            ),
            (
                TriggerCondition::EnemyWithinMainGunRange,
                SkillCondition::EnemyNearby,
            ),
            (
                TriggerCondition::EnemyWithinSecondaryRange,
                SkillCondition::EnemyNearby,
            ),
            (
                TriggerCondition::NoEnemyWithinDetectionRange,
                SkillCondition::NoEnemyNearby,
            ),
            (TriggerCondition::Outnumbered, SkillCondition::Outnumbered),
            (
                TriggerCondition::ActiveAirDefense,
                SkillCondition::AirDefenseActive,
            ),
            (
                TriggerCondition::OnConsumableActive(Consumable::Hydrophone),
                SkillCondition::ConsumableActive,
            ),
            (
                TriggerCondition::SubmarineBatteryLow,
                SkillCondition::LowBattery,
            ),
            (
                TriggerCondition::Other("newTrigger".into()),
                SkillCondition::Other,
            ),
        ];
        for (trigger, expected) in pairs {
            assert_eq!(condition_of(&trigger), expected, "{trigger:?}");
        }
    }

    #[test]
    fn each_conditional_effect_is_forced_on_in_the_situation_it_needs() {
        let forced = |condition, activation| {
            Some(Situation {
                condition,
                activation,
            })
        };
        let heat = Interpolator::from_points(vec![(0.0, 0.0), (5.0, 0.25), (10.0, 1.0)]);
        let cases = [
            (
                EffectKind::Binary {
                    condition: TriggerCondition::Outnumbered,
                },
                forced(SkillCondition::Outnumbered, EffectActivation::On),
            ),
            (
                EffectKind::HealthScaledReload,
                forced(
                    SkillCondition::Damaged,
                    EffectActivation::Health(HealthFraction::new(0.5)),
                ),
            ),
            (
                EffectKind::StackingPerCount { blocks: Vec::new() },
                forced(SkillCondition::Stacking, EffectActivation::Stacks(1)),
            ),
            (
                EffectKind::StackingRepeated,
                forced(SkillCondition::Stacking, EffectActivation::Stacks(1)),
            ),
            (
                EffectKind::Heat {
                    heat_interpolator: heat,
                },
                forced(SkillCondition::Other, EffectActivation::Heat(5.0)),
            ),
            (
                EffectKind::Heat {
                    heat_interpolator: Interpolator::default(),
                },
                forced(SkillCondition::Other, EffectActivation::Heat(0.0)),
            ),
            (EffectKind::AlwaysOn, None),
            (
                EffectKind::Consumable {
                    artillery_dist_coeff: 1.0,
                },
                None,
            ),
        ];
        for (kind, expected) in cases {
            assert_eq!(situation(&kind), expected, "{kind:?}");
        }
    }

    #[test]
    fn adrenaline_rush_reads_as_needing_damage_at_half_hit_points_whatever_its_effect() {
        let at_half_health = Some(Situation {
            condition: SkillCondition::Damaged,
            activation: EffectActivation::Health(HealthFraction::new(0.5)),
        });
        let recognised = |name: &str, kind: u32| {
            health_scaled(&CrewSkillName::from(name), CrewSkillType::new(kind))
        };
        assert_eq!(recognised("ArmamentReloadAaDamage", 23), at_half_health);
        assert_eq!(recognised("ArmamentReloadSubmarine", 82), at_half_health);
        assert_eq!(recognised("DetectionVisibilityRange", 12), None);
    }

    #[test]
    fn fitted_modules_are_used_where_the_ship_knows_them_and_stock_ones_elsewhere() {
        let components = ShipTtxComponents {
            hulls: HashMap::from([
                ("A_HULL".to_owned(), HullComponentStats::default()),
                ("B_HULL".to_owned(), HullComponentStats::default()),
            ]),
            engines: HashMap::from([("ENGINE".to_owned(), EngineComponentStats::default())]),
            fire_controls: HashMap::from([
                ("SUO_STOCK".to_owned(), 1.0),
                ("SUO_TOP".to_owned(), 1.1),
            ]),
            ..ShipTtxComponents::default()
        };
        let stock = ShipUpgradeSelection::new(
            Some("A_HULL".into()),
            Some("ENGINE".into()),
            Some("ART_STOCK".into()),
            None,
            Some("SUO_STOCK".into()),
        );
        let fitted = [
            (UC_TYPE_HULL.to_owned(), "B_HULL".to_owned()),
            (UC_TYPE_SUO.to_owned(), "SUO_TOP".to_owned()),
            (UC_TYPE_ARTILLERY.to_owned(), "ART_UNKNOWN".to_owned()),
        ];
        assert_eq!(
            selection_from(&fitted, &components, &stock),
            ShipUpgradeSelection::new(
                Some("B_HULL".into()),
                Some("ENGINE".into()),
                Some("ART_STOCK".into()),
                None,
                Some("SUO_TOP".into()),
            )
        );
    }

    const CONCEALMENT: &str = "PCM027_ConcealmentMeasures_Mod_I";
    const CONCEALMENT_ID: u64 = 4_265_791_408;
    const SIERRA_MIKE: &str = "PCEF005_SM_SignalFlag";
    const SIERRA_MIKE_ID: u64 = 4_290_000_005;
    const INDIA_YANKEE: &str = "PCEF008_IY_SignalFlag";
    const INDIA_YANKEE_ID: u64 = 4_290_000_008;
    const CAMOUFLAGE_ID: u64 = 4_270_000_001;
    const ENSIGN_ID: u64 = 4_270_000_002;
    const UNKNOWN_ID: u64 = 4_260_000_099;

    struct Catalogue(Vec<Rc<Param>>);

    impl GameParamProvider for Catalogue {
        fn game_param_by_id(&self, id: GameParamId) -> Option<Rc<Param>> {
            self.0.iter().find(|param| param.id() == id).cloned()
        }

        fn game_param_by_index(&self, index: &str) -> Option<Rc<Param>> {
            self.0.iter().find(|param| param.index() == index).cloned()
        }

        fn game_param_by_name(&self, name: &str) -> Option<Rc<Param>> {
            self.0.iter().find(|param| param.name() == name).cloned()
        }

        fn params(&self) -> &[Rc<Param>] {
            &self.0
        }
    }

    struct Words(Vec<(&'static str, &'static str)>);

    impl ResourceLoader for Words {
        fn localized_name_from_param(&self, _param: &Param) -> Option<String> {
            None
        }

        fn localized_name_from_id(&self, id: &TranslationKey) -> Option<String> {
            self.0
                .iter()
                .find(|(key, _)| *key == id.as_str())
                .map(|(_, text)| (*text).to_owned())
        }

        fn game_param_by_id(&self, _id: GameParamId) -> Option<Rc<Param>> {
            None
        }

        fn entity_specs(&self) -> &[EntitySpec] {
            &[]
        }
    }

    fn current_version() -> Version {
        Version::try_from_client_exe("15,11,0,13699633").unwrap()
    }

    fn modifier(name: &str, value: f32) -> CrewSkillModifier {
        CrewSkillModifier::builder()
            .name(name.to_owned())
            .aircraft_carrier(value)
            .auxiliary(value)
            .battleship(value)
            .cruiser(value)
            .destroyer(value)
            .submarine(value)
            .excluded_consumables(Vec::new())
            .build()
    }

    fn param(id: u64, name: &str, species: Species, data: ParamData) -> Rc<Param> {
        Rc::new(
            Param::builder()
                .id(GameParamId::from(id))
                .index(name.to_owned())
                .name(name.to_owned())
                .species(Recognized::Known(species))
                .nation(String::new())
                .data(data)
                .build(),
        )
    }

    fn upgrade(id: u64, name: &str, modifiers: Vec<CrewSkillModifier>) -> Rc<Param> {
        let modernization = Modernization::new(
            modifiers,
            Some(0),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
        );
        param(
            id,
            name,
            Species::Upgrade,
            ParamData::Modernization(modernization),
        )
    }

    fn exterior(
        id: u64,
        name: &str,
        species: Species,
        modifiers: Vec<CrewSkillModifier>,
    ) -> Rc<Param> {
        let exterior = Exterior::builder().modifiers(modifiers).build();
        param(id, name, species, ParamData::Exterior(exterior))
    }

    fn concealment() -> Rc<Param> {
        upgrade(
            CONCEALMENT_ID,
            CONCEALMENT,
            vec![modifier("visibilityDistCoeff", 0.9)],
        )
    }

    fn sierra_mike() -> Rc<Param> {
        exterior(
            SIERRA_MIKE_ID,
            SIERRA_MIKE,
            Species::Flags,
            vec![modifier("speedCoef", 1.05)],
        )
    }

    fn names(params: &[Rc<Param>]) -> Vec<&str> {
        params.iter().map(|param| param.name()).collect()
    }

    fn item(key: &str) -> LoadoutItem {
        LoadoutItem {
            key: key.to_owned(),
            name: key.to_owned(),
            effects: Vec::new(),
            lines: Vec::new(),
        }
    }

    #[test]
    fn an_empty_slot_stays_empty_and_an_upgrade_the_game_does_not_know_keeps_its_slot() {
        let catalogue = Catalogue(vec![concealment(), sierra_mike()]);
        let upgrades = [
            None,
            Some(UNKNOWN_ID),
            Some(CONCEALMENT_ID),
            Some(SIERRA_MIKE_ID),
        ];
        let (slots, fitted) = slots_of(&upgrades, &catalogue);
        assert_eq!(
            slots,
            [
                Slot::Empty,
                Slot::Unknown(UNKNOWN_ID),
                Slot::Fitted(0),
                Slot::Unknown(SIERRA_MIKE_ID),
            ]
        );
        assert_eq!(names(&fitted), [CONCEALMENT]);
        let shown: Vec<Option<LoadoutItem>> = slots
            .iter()
            .map(|slot| slot_item(*slot, &[item(CONCEALMENT)]))
            .collect();
        let unknown = LoadoutItem {
            key: UNKNOWN_ID.to_string(),
            name: "Unknown upgrade".to_owned(),
            effects: Vec::new(),
            lines: Vec::new(),
        };
        assert_eq!(
            shown,
            [
                None,
                Some(unknown),
                Some(item(CONCEALMENT)),
                Some(unknown_upgrade(SIERRA_MIKE_ID)),
            ]
        );
    }

    #[test]
    fn the_signals_are_the_flown_exteriors_whose_species_is_flags_in_the_order_flown() {
        let catalogue = Catalogue(vec![
            exterior(
                CAMOUFLAGE_ID,
                "PCEM221_Ind250_10lvl",
                Species::Camouflage,
                Vec::new(),
            ),
            exterior(
                ENSIGN_ID,
                "PCEE046_Pirate_Day_flag",
                Species::Ensign,
                Vec::new(),
            ),
            exterior(
                INDIA_YANKEE_ID,
                INDIA_YANKEE,
                Species::Flags,
                vec![modifier("burnTime", 0.8)],
            ),
            sierra_mike(),
            concealment(),
        ]);
        let flown = [
            CAMOUFLAGE_ID,
            SIERRA_MIKE_ID,
            ENSIGN_ID,
            UNKNOWN_ID,
            CONCEALMENT_ID,
            INDIA_YANKEE_ID,
        ];
        assert_eq!(
            names(&signal_flags(&flown, &catalogue)),
            [SIERRA_MIKE, INDIA_YANKEE]
        );
    }

    #[test]
    fn an_unclassifiable_modifier_is_dropped_instead_of_failing_the_build() {
        let version = current_version();
        let sierra_bravo = vec![
            modifier("auxTorpBoosterReloadCoeff", 0.9),
            modifier("speedCoef", 1.05),
        ];
        assert!(ModifierBundle::from_modifiers(&sierra_bravo, Species::Cruiser, version).is_err());
        let kept = classifiable(&sierra_bravo, Species::Cruiser, version);
        assert_eq!(kept, vec![modifier("speedCoef", 1.05)]);
        assert!(ModifierBundle::from_modifiers(&kept, Species::Cruiser, version).is_ok());
        let equipped = [
            concealment(),
            exterior(SIERRA_MIKE_ID, SIERRA_MIKE, Species::Flags, sierra_bravo),
        ];
        assert_eq!(
            modernizations_of(&equipped, Species::Cruiser, version),
            vec![
                (
                    CONCEALMENT.to_owned(),
                    vec![modifier("visibilityDistCoeff", 0.9)]
                ),
                (SIERRA_MIKE.to_owned(), vec![modifier("speedCoef", 1.05)]),
            ]
        );
    }

    #[test]
    fn effect_lines_without_a_number_are_dropped_and_their_spaces_are_plain() {
        assert_eq!(
            effect_lines(
                "+10% Evasive Maneuvers consumable action time\nHP per second\n-10\u{a0}% Ship detectability range\n"
            ),
            [
                "+10% Evasive Maneuvers consumable action time",
                "-10 % Ship detectability range",
            ]
        );
    }

    #[test]
    fn names_come_from_the_game_text_and_fall_back_to_the_param_name_without_it() {
        let version = current_version();
        let words = Words(vec![
            (
                "IDS_TITLE_PCM027_CONCEALMENTMEASURES_MOD_I",
                "Concealment System Modification\u{a0}1",
            ),
            ("IDS_PCEF005_SM_SIGNALFLAG", "Sierra Mike"),
        ]);
        let named = |param: &Param, kind, text| {
            item_of(param, kind, Vec::new(), Species::Cruiser, text, version)
        };
        assert_eq!(
            named(&concealment(), ItemKind::Upgrade, Some(&words)).name,
            "Concealment System Modification 1"
        );
        assert_eq!(
            named(&sierra_mike(), ItemKind::Signal, Some(&words)).name,
            "Sierra Mike"
        );
        assert_eq!(
            named(&sierra_mike(), ItemKind::Signal, None),
            item(SIERRA_MIKE)
        );
        assert_eq!(
            named(&concealment(), ItemKind::Upgrade, None),
            item(CONCEALMENT)
        );
    }

    #[test]
    fn icons_are_read_once_for_each_upgrade_and_signal_shown() {
        let reads = AtomicUsize::new(0);
        let carrying =
            |upgrades: Vec<Option<LoadoutItem>>, signals: Vec<LoadoutItem>| ShipLoadout {
                skills: Vec::new(),
                upgrades,
                signals,
            };
        let players = BTreeMap::from([
            (
                "Rook".to_owned(),
                carrying(vec![Some(item(CONCEALMENT)), None], vec![item(SIERRA_MIKE)]),
            ),
            (
                "Knight".to_owned(),
                carrying(
                    vec![Some(item(CONCEALMENT)), Some(unknown_upgrade(UNKNOWN_ID))],
                    vec![item(SIERRA_MIKE), item(INDIA_YANKEE)],
                ),
            ),
        ]);
        let icons = icons_of(&players, |asset| {
            reads.fetch_add(1, atomic::Ordering::SeqCst);
            match asset {
                GuiAsset::Modernization(name) if name.starts_with("PCM") => {
                    Some(format!("upgrade {name}").into_bytes())
                }
                GuiAsset::SignalFlag(name) => Some(format!("signal {name}").into_bytes()),
                _ => None,
            }
        });
        let png = |text: &str| format!("{PNG_DATA_URL}{}", STANDARD.encode(text));
        assert_eq!(
            icons,
            BTreeMap::from([
                (
                    CONCEALMENT.to_owned(),
                    png("upgrade PCM027_ConcealmentMeasures_Mod_I")
                ),
                (SIERRA_MIKE.to_owned(), png("signal PCEF005_SM_SignalFlag")),
                (INDIA_YANKEE.to_owned(), png("signal PCEF008_IY_SignalFlag")),
            ])
        );
        assert_eq!(reads.load(atomic::Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn impacts_worked_out_for_a_battle_are_served_again_without_working_them_out() {
        let computes = AtomicUsize::new(0);
        let impacts = SkillImpacts::default();
        let first = impacts
            .cached_or(builds(BATTLE_ID, &["Rook"]), |builds| {
                worked_out(builds, &computes)
            })
            .await;
        let again = impacts
            .cached_or(builds(BATTLE_ID, &["Rook"]), |builds| {
                worked_out(builds, &computes)
            })
            .await;
        assert_eq!(first, again);
        assert_eq!(computes.load(atomic::Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn an_ally_newly_resolved_has_every_ally_worked_out_again() {
        let computes = AtomicUsize::new(0);
        let impacts = SkillImpacts::default();
        let ask = |names: &'static [&'static str]| {
            impacts.cached_or(builds(BATTLE_ID, names), |builds| {
                worked_out(builds, &computes)
            })
        };
        ask(&["Rook"]).await.unwrap();
        let both = ask(&["Rook", "Knight"]).await.unwrap();
        let fewer = ask(&["Rook"]).await.unwrap();
        assert_eq!(computes.load(atomic::Ordering::SeqCst), 2);
        assert_eq!(
            both.players.into_keys().collect::<Vec<_>>(),
            named(&["Knight", "Rook"])
        );
        assert_eq!(
            fewer.players.into_keys().collect::<Vec<_>>(),
            named(&["Knight", "Rook"])
        );
    }

    #[tokio::test]
    async fn a_changed_build_for_a_known_ally_is_worked_out_again() {
        let computes = AtomicUsize::new(0);
        let impacts = SkillImpacts::default();
        let first = builds(BATTLE_ID, &["Rook"]);
        let relearned = AlliedBuilds {
            ships: first
                .ships
                .iter()
                .map(|(name, build)| {
                    let changed = ShipBuild {
                        skills: vec![2, 5],
                        ..build.clone()
                    };
                    (name.clone(), changed)
                })
                .collect(),
            ..first.clone()
        };
        for asked in [first.clone(), relearned.clone(), relearned] {
            impacts
                .cached_or(asked, |builds| worked_out(builds, &computes))
                .await
                .unwrap();
        }
        assert_eq!(computes.load(atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_failed_computation_is_tried_again_on_the_next_request() {
        let computes = AtomicUsize::new(0);
        let impacts = SkillImpacts::default();
        let failed = impacts
            .cached_or(builds(BATTLE_ID, &["Rook"]), |_| async {
                computes.fetch_add(1, atomic::Ordering::SeqCst);
                Err(IMPACTS_UNAVAILABLE)
            })
            .await;
        assert_eq!(failed.err(), Some(IMPACTS_UNAVAILABLE));
        let retried = impacts
            .cached_or(builds(BATTLE_ID, &["Rook"]), |builds| {
                worked_out(builds, &computes)
            })
            .await;
        assert!(retried.is_ok());
        assert_eq!(computes.load(atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_new_battle_is_worked_out_afresh() {
        let computes = AtomicUsize::new(0);
        let impacts = SkillImpacts::default();
        for battle_id in [BATTLE_ID, NEXT_BATTLE_ID] {
            let served = impacts
                .cached_or(builds(battle_id, &["Rook"]), |builds| {
                    worked_out(builds, &computes)
                })
                .await
                .unwrap();
            assert_eq!(served.battle_id, battle_id);
        }
        assert_eq!(computes.load(atomic::Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_battle_with_no_resolved_allies_needs_no_game_files() {
        let missing = tempfile::tempdir()
            .unwrap()
            .path()
            .join("World_of_Warships");
        let served = SkillImpacts::default()
            .impacts(missing, builds(BATTLE_ID, &[]))
            .await;
        assert_eq!(
            served,
            Ok(CaptainImpacts {
                battle_id: BATTLE_ID.to_owned(),
                players: BTreeMap::new(),
                icons: BTreeMap::new(),
            })
        );
    }

    #[tokio::test]
    async fn unreadable_game_files_leave_the_impacts_unavailable() {
        let game = tempfile::tempdir().unwrap();
        let served = SkillImpacts::default()
            .impacts(game.path().to_path_buf(), builds(BATTLE_ID, &["Rook"]))
            .await;
        assert_eq!(served.err(), Some(IMPACTS_UNAVAILABLE));
    }
}
