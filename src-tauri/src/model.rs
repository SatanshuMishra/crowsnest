use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Region {
    Eu,
    Na,
    Asia,
}

impl Region {
    pub const ALL: [Region; 3] = [Region::Eu, Region::Na, Region::Asia];

    pub fn api_host(self) -> &'static str {
        match self {
            Region::Eu => "api.worldofwarships.eu",
            Region::Na => "api.worldofwarships.com",
            Region::Asia => "api.worldofwarships.asia",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InstallSource {
    GameCenter,
    Steam,
    DefaultPath,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameInstall {
    pub root: PathBuf,
    pub source: InstallSource,
    pub build: Option<u32>,
    pub client_version: Option<String>,
    pub replays_dir: PathBuf,
    pub replays_enabled: bool,
    pub region: Option<Region>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Relation {
    Me,
    Ally,
    Enemy,
}

impl Relation {
    pub fn from_code(code: u8) -> Self {
        match code {
            0 => Relation::Me,
            1 => Relation::Ally,
            _ => Relation::Enemy,
        }
    }

    pub fn is_friendly(self) -> bool {
        matches!(self, Relation::Me | Relation::Ally)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShipClass {
    Destroyer,
    Cruiser,
    Battleship,
    AirCarrier,
    Submarine,
    Unknown,
}

impl ShipClass {
    pub fn from_api(value: &str) -> Self {
        match value {
            "Destroyer" => ShipClass::Destroyer,
            "Cruiser" => ShipClass::Cruiser,
            "Battleship" => ShipClass::Battleship,
            "AirCarrier" => ShipClass::AirCarrier,
            "Submarine" => ShipClass::Submarine,
            _ => ShipClass::Unknown,
        }
    }

    pub fn sort_rank(self) -> u8 {
        match self {
            ShipClass::AirCarrier => 0,
            ShipClass::Battleship => 1,
            ShipClass::Cruiser => 2,
            ShipClass::Destroyer => 3,
            ShipClass::Submarine => 4,
            ShipClass::Unknown => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ship {
    pub id: u64,
    pub name: String,
    pub tier: u8,
    pub class: ShipClass,
    pub nation: String,
    pub is_premium: bool,
    pub is_special: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArenaVehicle {
    pub player_id: i64,
    pub name: String,
    pub relation: Relation,
    pub ship_id: u64,
}

const GAME_TEXT_KEY_PREFIX: &str = "IDS_";

impl ArenaVehicle {
    pub fn is_bot(&self) -> bool {
        self.name.starts_with(':') || self.player_id <= 0 || is_game_text_key(&self.name)
    }
}

fn is_game_text_key(name: &str) -> bool {
    name.strip_prefix(GAME_TEXT_KEY_PREFIX).is_some_and(|key| {
        key.bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArenaInfo {
    pub started_at: String,
    pub map_id: Option<i64>,
    pub map_name: String,
    pub map_display_name: String,
    pub match_group: String,
    pub game_type: String,
    pub scenario: String,
    pub players_per_team: u32,
    pub player_name: String,
    pub player_vehicle: String,
    pub client_version: String,
    pub vehicles: Vec<ArenaVehicle>,
    #[serde(skip)]
    pub folder: Option<PathBuf>,
}

impl ArenaInfo {
    pub fn fingerprint(&self) -> String {
        format!("{}|{}|{}", self.started_at, self.map_name, self.player_name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatMode {
    Random,
    Ranked,
    Coop,
    Operations,
    Clan,
}

impl StatMode {
    pub fn is_player_versus_player(self) -> bool {
        matches!(self, StatMode::Random | StatMode::Ranked | StatMode::Clan)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatSource {
    pub mode: StatMode,
    pub fallback: bool,
}

impl StatSource {
    pub const RANDOM: StatSource = StatSource {
        mode: StatMode::Random,
        fallback: false,
    };

    pub fn random_instead() -> StatSource {
        StatSource {
            mode: StatMode::Random,
            fallback: true,
        }
    }

    pub fn of(mode: StatMode) -> StatSource {
        StatSource {
            mode,
            fallback: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub battles: u64,
    pub wins: u64,
    pub survived: u64,
    pub damage: u64,
    pub frags: u64,
    pub xp: u64,
}

impl Totals {
    pub fn plus(self, other: Totals) -> Totals {
        Totals {
            battles: self.battles + other.battles,
            wins: self.wins + other.wins,
            survived: self.survived + other.survived,
            damage: self.damage + other.damage,
            frags: self.frags + other.frags,
            xp: self.xp + other.xp,
        }
    }

    fn per_battle(self, value: u64) -> Option<f64> {
        (self.battles > 0).then_some(value as f64 / self.battles as f64)
    }

    pub fn win_rate(self) -> Option<f64> {
        self.per_battle(self.wins).map(|ratio| ratio * 100.0)
    }

    pub fn survival_rate(self) -> Option<f64> {
        self.per_battle(self.survived).map(|ratio| ratio * 100.0)
    }

    pub fn avg_damage(self) -> Option<f64> {
        self.per_battle(self.damage)
    }

    pub fn avg_frags(self) -> Option<f64> {
        self.per_battle(self.frags)
    }

    pub fn avg_xp(self) -> Option<f64> {
        self.per_battle(self.xp)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatLine {
    pub battles: u64,
    pub wins: u64,
    pub win_rate: Option<f64>,
    pub avg_damage: Option<f64>,
    pub avg_frags: Option<f64>,
    pub avg_xp: Option<f64>,
    pub survival_rate: Option<f64>,
    pub personal_rating: Option<f64>,
}

impl StatLine {
    pub fn without_damage_and_frags(self) -> StatLine {
        StatLine {
            avg_damage: None,
            avg_frags: None,
            ..self
        }
    }

    pub fn from_totals(totals: Totals, personal_rating: Option<f64>) -> StatLine {
        StatLine {
            battles: totals.battles,
            wins: totals.wins,
            win_rate: totals.win_rate(),
            avg_damage: totals.avg_damage(),
            avg_frags: totals.avg_frags(),
            avg_xp: totals.avg_xp(),
            survival_rate: totals.survival_rate(),
            personal_rating,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShipStatsState {
    Pending,
    Ready,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[allow(clippy::large_enum_variant)]
pub enum PlayerStats {
    Pending,
    Bot,
    Hidden {
        account_id: u64,
    },
    NotFound,
    Failed {
        reason: String,
    },
    Loaded {
        account_id: u64,
        overall: StatLine,
        overall_solo: Option<StatLine>,
        overall_div2: Option<StatLine>,
        overall_div3: Option<StatLine>,
        ship: Option<StatLine>,
        ship_solo: Option<StatLine>,
        ship_div2: Option<StatLine>,
        ship_div3: Option<StatLine>,
        ship_state: ShipStatsState,
        created_at: Option<i64>,
    },
}

impl PlayerStats {
    pub fn account_id(&self) -> Option<u64> {
        match self {
            PlayerStats::Hidden { account_id } | PlayerStats::Loaded { account_id, .. } => {
                Some(*account_id)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExpectedStats {
    pub damage: f64,
    pub frags: f64,
    pub win_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub name: String,
    pub relation: Relation,
    pub clan_tag: Option<String>,
    pub ship: Option<Ship>,
    pub ship_id: u64,
    pub expected: Option<ExpectedStats>,
    pub division: Option<u8>,
    pub stats: PlayerStats,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub players: Vec<Player>,
}

impl Team {
    pub fn of(players: Vec<Player>) -> Team {
        Team { players }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Battle {
    pub id: String,
    pub region: Option<Region>,
    pub arena: ArenaInfo,
    pub stat_source: StatSource,
    pub allies: Team,
    pub enemies: Team,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSlot {
    pub id: u8,
    pub name: String,
    pub description: Option<String>,
    pub cost: u8,
    pub column: u8,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillGrid {
    pub ship_class: ShipClass,
    pub skills: Vec<SkillSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillCatalog {
    pub build: u32,
    pub grids: Vec<SkillGrid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum CaptainBuild {
    Learned { skills: Vec<u8> },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptainReport {
    pub battle_id: String,
    pub build: u32,
    pub players: BTreeMap<String, CaptainBuild>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImpactUnit {
    Kilometres,
    Metres,
    Millimetres,
    Seconds,
    Knots,
    DegreesPerSecond,
    Percent,
    HitPoints,
    Count,
    Plain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ImpactEffect {
    Better,
    Worse,
    Neutral,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImpactLine {
    pub label: String,
    pub before: f64,
    pub after: f64,
    pub unit: ImpactUnit,
    pub effect: ImpactEffect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkillCondition {
    Undetected,
    Detected,
    EnemyNearby,
    NoEnemyNearby,
    Outnumbered,
    AirDefenseActive,
    ConsumableActive,
    LowBattery,
    Damaged,
    Stacking,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillImpact {
    pub id: u8,
    pub lines: Vec<ImpactLine>,
    pub condition: Option<SkillCondition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadoutItem {
    pub key: String,
    pub name: String,
    pub effects: Vec<String>,
    pub lines: Vec<ImpactLine>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShipLoadout {
    pub skills: Vec<SkillImpact>,
    pub upgrades: Vec<Option<LoadoutItem>>,
    pub signals: Vec<LoadoutItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptainImpacts {
    pub battle_id: String,
    pub players: BTreeMap<String, ShipLoadout>,
    pub icons: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    NeedsInstall,
    NeedsApplicationId,
    ReplaysDisabled,
    Waiting,
    Loading,
    InBattle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NoticeLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub level: NoticeLevel,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    pub connected: bool,
    pub install: Option<GameInstall>,
    pub battle: Option<Battle>,
    pub notice: Option<Notice>,
}

impl Snapshot {
    pub fn initial() -> Snapshot {
        Snapshot {
            phase: Phase::NeedsInstall,
            connected: false,
            install: None,
            battle: None,
            notice: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vehicle(player_id: i64, name: &str) -> ArenaVehicle {
        ArenaVehicle {
            player_id,
            name: name.into(),
            relation: Relation::Enemy,
            ship_id: 1,
        }
    }

    #[test]
    fn bots_are_told_apart_in_every_form_the_game_writes() {
        for bot in [
            vehicle(268_553_601, ":Pohl:"),
            vehicle(-3, "IDS_OP_01_02_MOB_WARSHIP_01"),
            vehicle(4, "IDS_OP_02_02_BOT_01_1"),
            vehicle(1, "IDS_OP_CONVOY_FLAGSHIP"),
            vehicle(0, "Anything"),
        ] {
            assert!(bot.is_bot(), "{}", bot.name);
        }
    }

    #[test]
    fn players_with_ordinary_names_are_never_bots() {
        for player in [
            vehicle(10_080, "Kestrel_7"),
            vehicle(1_043_512, "IDS_fan"),
            vehicle(1_043_513, "IDS"),
            vehicle(1_043_514, "Ids_OP_01"),
        ] {
            assert!(!player.is_bot(), "{}", player.name);
        }
    }

    #[test]
    fn the_folder_an_arena_was_read_from_never_reaches_the_wire() {
        let arena = ArenaInfo {
            started_at: "2026-10-29T19:21:49".into(),
            map_id: Some(38),
            map_name: "spaces/38_Canada".into(),
            map_display_name: "38_Canada".into(),
            match_group: "pvp".into(),
            game_type: "RandomBattle".into(),
            scenario: "Domination".into(),
            players_per_team: 12,
            player_name: "Rook".into(),
            player_vehicle: "PRSB108-Vladivostok".into(),
            client_version: "15,10,0,13533378".into(),
            vehicles: vec![vehicle(10_080, "Rook")],
            folder: Some(PathBuf::from("replays").join("15.11.0.0")),
        };
        let wire = serde_json::to_value(&arena).unwrap();
        assert!(wire.get("folder").is_none());
        assert_eq!(wire["playerVehicle"], "PRSB108-Vladivostok");
        let returned: ArenaInfo = serde_json::from_value(wire).unwrap();
        assert_eq!(
            returned,
            ArenaInfo {
                folder: None,
                ..arena
            }
        );
    }

    #[test]
    fn a_new_snapshot_reports_no_game_connection_on_the_wire() {
        let wire = serde_json::to_value(Snapshot::initial()).unwrap();
        assert_eq!(wire["connected"], serde_json::Value::Bool(false));
    }

    #[test]
    fn player_stats_fields_are_camel_case_on_the_wire() {
        let line = StatLine::from_totals(Totals::default(), None);
        let loaded = PlayerStats::Loaded {
            account_id: 7,
            overall: line,
            overall_solo: None,
            overall_div2: None,
            overall_div3: None,
            ship: None,
            ship_solo: None,
            ship_div2: None,
            ship_div3: None,
            ship_state: ShipStatsState::Unavailable,
            created_at: None,
        };
        let json = serde_json::to_value(&loaded).unwrap();
        assert_eq!(json["kind"], "loaded");
        assert_eq!(json["accountId"], 7);
        assert!(json.get("overallSolo").is_some());
        assert!(json.get("shipSolo").is_some());
        assert!(json.get("overallDiv2").is_some());
        assert!(json.get("shipDiv3").is_some());
        assert!(json.get("createdAt").is_some());
        assert_eq!(json["shipState"], "unavailable");
        let hidden = serde_json::to_value(PlayerStats::Hidden { account_id: 3 }).unwrap();
        assert_eq!(hidden["kind"], "hidden");
        assert_eq!(hidden["accountId"], 3);
        let not_found = serde_json::to_value(PlayerStats::NotFound).unwrap();
        assert_eq!(not_found["kind"], "notFound");
    }

    #[test]
    fn captain_builds_are_tagged_by_kind_in_camel_case_on_the_wire() {
        let report = CaptainReport {
            battle_id: "2026-12-03T18:15:25|spaces/20_NE_two_brothers|Rook".into(),
            build: 13_699_633,
            players: BTreeMap::from([
                (
                    "Rook".to_owned(),
                    CaptainBuild::Learned { skills: vec![3, 8] },
                ),
                ("Pawn".to_owned(), CaptainBuild::Unknown),
            ]),
        };
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            serde_json::json!({
                "battleId": "2026-12-03T18:15:25|spaces/20_NE_two_brothers|Rook",
                "build": 13_699_633,
                "players": {
                    "Rook": { "kind": "learned", "skills": [3, 8] },
                    "Pawn": { "kind": "unknown" }
                }
            })
        );
    }

    #[test]
    fn ship_loadouts_name_their_slots_units_effects_and_conditions_in_camel_case_on_the_wire() {
        let detection = ImpactLine {
            label: "Detection by sea".into(),
            before: 12.9,
            after: 11.61,
            unit: ImpactUnit::Kilometres,
            effect: ImpactEffect::Better,
        };
        let impacts = CaptainImpacts {
            battle_id: "2026-12-03T18:15:25|spaces/20_NE_two_brothers|Rook".into(),
            players: BTreeMap::from([(
                "Rook".to_owned(),
                ShipLoadout {
                    skills: vec![SkillImpact {
                        id: 25,
                        lines: vec![ImpactLine {
                            label: "Main battery traverse".into(),
                            before: 7.2,
                            after: 8.28,
                            unit: ImpactUnit::DegreesPerSecond,
                            effect: ImpactEffect::Better,
                        }],
                        condition: Some(SkillCondition::EnemyNearby),
                    }],
                    upgrades: vec![
                        Some(LoadoutItem {
                            key: "PCM027_ConcealmentMeasures_Mod_I".into(),
                            name: "Concealment System Modification 1".into(),
                            effects: vec!["-10% Ship detectability range".into()],
                            lines: vec![detection],
                        }),
                        None,
                    ],
                    signals: vec![LoadoutItem {
                        key: "PCEF008_IY_SignalFlag".into(),
                        name: "India Yankee".into(),
                        effects: vec!["-20% Fire extinguishing time".into()],
                        lines: Vec::new(),
                    }],
                },
            )]),
            icons: BTreeMap::from([(
                "PCEF008_IY_SignalFlag".to_owned(),
                "data:image/png;base64,iVBORw0KGgo=".to_owned(),
            )]),
        };
        assert_eq!(
            serde_json::to_value(&impacts).unwrap(),
            serde_json::json!({
                "battleId": "2026-12-03T18:15:25|spaces/20_NE_two_brothers|Rook",
                "players": {
                    "Rook": {
                        "skills": [{
                            "id": 25,
                            "lines": [{
                                "label": "Main battery traverse",
                                "before": 7.2,
                                "after": 8.28,
                                "unit": "degreesPerSecond",
                                "effect": "better"
                            }],
                            "condition": "enemyNearby"
                        }],
                        "upgrades": [
                            {
                                "key": "PCM027_ConcealmentMeasures_Mod_I",
                                "name": "Concealment System Modification 1",
                                "effects": ["-10% Ship detectability range"],
                                "lines": [{
                                    "label": "Detection by sea",
                                    "before": 12.9,
                                    "after": 11.61,
                                    "unit": "kilometres",
                                    "effect": "better"
                                }]
                            },
                            null
                        ],
                        "signals": [{
                            "key": "PCEF008_IY_SignalFlag",
                            "name": "India Yankee",
                            "effects": ["-20% Fire extinguishing time"],
                            "lines": []
                        }]
                    }
                },
                "icons": {
                    "PCEF008_IY_SignalFlag": "data:image/png;base64,iVBORw0KGgo="
                }
            })
        );
    }

    #[test]
    fn skill_grids_name_their_ship_class_in_camel_case_on_the_wire() {
        let catalog = SkillCatalog {
            build: 13_699_633,
            grids: vec![SkillGrid {
                ship_class: ShipClass::AirCarrier,
                skills: vec![SkillSlot {
                    id: 3,
                    name: "Grease the Gears".into(),
                    description: None,
                    cost: 1,
                    column: 2,
                    icon: None,
                }],
            }],
        };
        assert_eq!(
            serde_json::to_value(&catalog).unwrap(),
            serde_json::json!({
                "build": 13_699_633,
                "grids": [{
                    "shipClass": "airCarrier",
                    "skills": [{
                        "id": 3,
                        "name": "Grease the Gears",
                        "description": null,
                        "cost": 1,
                        "column": 2,
                        "icon": null
                    }]
                }]
            })
        );
    }
}
