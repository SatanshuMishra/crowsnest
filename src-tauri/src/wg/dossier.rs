use std::collections::{BTreeMap, HashMap};

use serde::Deserialize;
use serde_json::Value;

use crate::model::{Shots, Totals};
use crate::wg::client::{ApiRequest, Payload, WgClient, WgError, data_as, totals_in, with_extra};

const SHIP_FIELDS: [&str; 3] = ["ship_id", "distance", "last_battle_time"];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weapon {
    pub shots: Shots,
    pub frags: u64,
    pub best_frags: u64,
}

impl Weapon {
    fn plus(self, other: Weapon) -> Weapon {
        Weapon {
            shots: self.shots.plus(other.shots),
            frags: self.frags + other.frags,
            best_frags: self.best_frags.max(other.best_frags),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Weapons {
    pub main: Weapon,
    pub secondary: Weapon,
    pub torpedoes: Weapon,
    pub aircraft: Weapon,
    pub ramming: Weapon,
}

impl Weapons {
    fn plus(self, other: Weapons) -> Weapons {
        Weapons {
            main: self.main.plus(other.main),
            secondary: self.secondary.plus(other.secondary),
            torpedoes: self.torpedoes.plus(other.torpedoes),
            aircraft: self.aircraft.plus(other.aircraft),
            ramming: self.ramming.plus(other.ramming),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dossier {
    pub totals: Totals,
    pub losses: u64,
    pub draws: u64,
    pub survived_wins: u64,
    pub spotting_best: u64,
    pub potential_best: u64,
    pub ships_spotted_best: u64,
    pub weapons: Weapons,
}

impl Dossier {
    pub fn plus(self, other: Dossier) -> Dossier {
        Dossier {
            totals: self.totals.plus(other.totals),
            losses: self.losses + other.losses,
            draws: self.draws + other.draws,
            survived_wins: self.survived_wins + other.survived_wins,
            spotting_best: self.spotting_best.max(other.spotting_best),
            potential_best: self.potential_best.max(other.potential_best),
            ships_spotted_best: self.ships_spotted_best.max(other.ships_spotted_best),
            weapons: self.weapons.plus(other.weapons),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShipDossier {
    pub ship_id: u64,
    pub distance: Option<u64>,
    pub last_battle_at: Option<i64>,
    pub blocks: BTreeMap<String, Dossier>,
}

impl ShipDossier {
    pub fn unplayed(ship_id: u64) -> ShipDossier {
        ShipDossier {
            ship_id,
            ..ShipDossier::default()
        }
    }

    pub fn has_battles(&self) -> bool {
        self.blocks
            .values()
            .any(|dossier| dossier.totals.battles > 0)
    }

    pub fn sum(&self, blocks: &[&str]) -> Option<Dossier> {
        blocks
            .iter()
            .filter_map(|name| self.blocks.get(*name).copied())
            .reduce(Dossier::plus)
            .filter(|dossier| dossier.totals.battles > 0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dossiers {
    Hidden,
    Shared(Vec<ShipDossier>),
}

impl WgClient {
    pub async fn dossiers(
        &self,
        account_id: u64,
        ship_id: Option<u64>,
        blocks: &[&str],
    ) -> Result<Dossiers, WgError> {
        let payload = self
            .call(&dossiers_request(account_id, ship_id, blocks))
            .await?;
        parse_dossiers(payload, account_id, ship_id)
    }
}

fn dossiers_request(account_id: u64, ship_id: Option<u64>, blocks: &[&str]) -> ApiRequest {
    let fields = [&SHIP_FIELDS, blocks].concat().join(",");
    let params = [("account_id", account_id.to_string())]
        .into_iter()
        .chain(ship_id.map(|ship_id| ("ship_id", ship_id.to_string())))
        .chain([("fields", fields)])
        .collect();
    ApiRequest::new("ships", "stats", with_extra(params, blocks, ""))
}

#[derive(Deserialize)]
struct RawShipDossier {
    ship_id: u64,
    distance: Option<u64>,
    last_battle_time: Option<i64>,
    #[serde(flatten)]
    blocks: HashMap<String, Value>,
}

#[derive(Deserialize)]
struct RawRecord {
    losses: Option<u64>,
    draws: Option<u64>,
    survived_wins: Option<u64>,
    max_damage_scouting: Option<u64>,
    max_total_agro: Option<u64>,
    max_ships_spotted: Option<u64>,
    main_battery: Option<RawWeapon>,
    second_battery: Option<RawWeapon>,
    torpedoes: Option<RawWeapon>,
    aircraft: Option<RawWeapon>,
    ramming: Option<RawWeapon>,
}

#[derive(Deserialize)]
struct RawWeapon {
    shots: Option<u64>,
    hits: Option<u64>,
    frags: Option<u64>,
    max_frags_battle: Option<u64>,
}

impl From<RawWeapon> for Weapon {
    fn from(raw: RawWeapon) -> Weapon {
        Weapon {
            shots: Shots {
                fired: raw.shots.unwrap_or_default(),
                hit: raw.hits.unwrap_or_default(),
            },
            frags: raw.frags.unwrap_or_default(),
            best_frags: raw.max_frags_battle.unwrap_or_default(),
        }
    }
}

fn weapon(raw: Option<RawWeapon>) -> Weapon {
    raw.map(Weapon::from).unwrap_or_default()
}

fn dossier(block: Value) -> Result<Dossier, WgError> {
    let totals = totals_in(&block).map_err(|error| WgError::Decode(error.to_string()))?;
    let record: RawRecord = data_as(block)?;
    Ok(Dossier {
        totals,
        losses: record.losses.unwrap_or_default(),
        draws: record.draws.unwrap_or_default(),
        survived_wins: record.survived_wins.unwrap_or_default(),
        spotting_best: record.max_damage_scouting.unwrap_or_default(),
        potential_best: record.max_total_agro.unwrap_or_default(),
        ships_spotted_best: record.max_ships_spotted.unwrap_or_default(),
        weapons: Weapons {
            main: weapon(record.main_battery),
            secondary: weapon(record.second_battery),
            torpedoes: weapon(record.torpedoes),
            aircraft: weapon(record.aircraft),
            ramming: weapon(record.ramming),
        },
    })
}

fn ship_dossier(raw: RawShipDossier) -> Result<ShipDossier, WgError> {
    Ok(ShipDossier {
        ship_id: raw.ship_id,
        distance: raw.distance,
        last_battle_at: raw.last_battle_time.filter(|at| *at > 0),
        blocks: raw
            .blocks
            .into_iter()
            .filter(|(_, block)| block.is_object())
            .map(|(name, block)| dossier(block).map(|dossier| (name, dossier)))
            .collect::<Result<_, _>>()?,
    })
}

fn parse_dossiers(
    payload: Payload,
    account_id: u64,
    ship_id: Option<u64>,
) -> Result<Dossiers, WgError> {
    if payload.meta.lists_hidden(account_id) {
        return Ok(Dossiers::Hidden);
    }
    let entries: Option<HashMap<u64, Option<Vec<RawShipDossier>>>> = data_as(payload.data)?;
    let answer = entries
        .unwrap_or_default()
        .into_iter()
        .find_map(|(id, ships)| (id == account_id).then_some(ships));
    match (answer, ship_id) {
        (Some(Some(ships)), _) => ships
            .into_iter()
            .map(ship_dossier)
            .collect::<Result<_, _>>()
            .map(Dossiers::Shared),
        (Some(None), Some(_)) => Ok(Dossiers::Shared(Vec::new())),
        _ => Err(WgError::Incomplete(format!(
            "no ship statistics for account {account_id}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Bests, Details};
    use crate::wg::client::decode_envelope;

    const ACCOUNT: u64 = 500_100_001;
    const SALEM: u64 = 4_181_604_176;

    fn parsed(body: &str, ship_id: Option<u64>) -> Result<Dossiers, WgError> {
        parse_dossiers(decode_envelope(body.as_bytes()).unwrap(), ACCOUNT, ship_id)
    }

    fn only_ship(body: &str) -> ShipDossier {
        match parsed(body, Some(SALEM)) {
            Ok(Dossiers::Shared(ships)) => ships.into_iter().next().unwrap(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_request_names_whole_blocks_and_lists_all_but_random_as_extra() {
        assert_eq!(
            dossiers_request(ACCOUNT, Some(SALEM), &["pvp", "pvp_solo", "clan"]),
            ApiRequest::new(
                "ships",
                "stats",
                vec![
                    ("account_id", "500100001".to_owned()),
                    ("ship_id", "4181604176".to_owned()),
                    (
                        "fields",
                        "ship_id,distance,last_battle_time,pvp,pvp_solo,clan".to_owned()
                    ),
                    ("extra", "pvp_solo,clan".to_owned()),
                ],
            )
        );
        assert_eq!(
            dossiers_request(ACCOUNT, None, &["pvp"]),
            ApiRequest::new(
                "ships",
                "stats",
                vec![
                    ("account_id", "500100001".to_owned()),
                    ("fields", "ship_id,distance,last_battle_time,pvp".to_owned()),
                ],
            )
        );
    }

    #[test]
    fn a_ship_s_whole_record_is_read_from_its_blocks() {
        let ship = only_ship(
            r#"{"status":"ok","meta":{"count":1,"hidden":null},"data":{"500100001":[{
                "ship_id":4181604176,"distance":5120,"last_battle_time":1798611582,
                "pvp":{
                    "battles":10,"wins":6,"losses":3,"draws":1,"survived_battles":4,
                    "survived_wins":3,"damage_dealt":900000,"frags":12,"xp":15000,
                    "planes_killed":20,"damage_scouting":300000,"art_agro":5000000,
                    "torpedo_agro":1000000,"ships_spotted":14,"capture_points":70,
                    "dropped_capture_points":30,"max_damage_dealt":210000,
                    "max_frags_battle":4,"max_xp":2900,"max_planes_killed":11,
                    "max_damage_scouting":80000,"max_total_agro":2400000,"max_ships_spotted":5,
                    "main_battery":{"shots":3000,"hits":900,"frags":7,"max_frags_battle":3},
                    "second_battery":{"shots":500,"hits":60,"frags":1,"max_frags_battle":1},
                    "torpedoes":{"shots":80,"hits":6,"frags":2,"max_frags_battle":2},
                    "aircraft":{"frags":1,"max_frags_battle":1,"max_frags_ship_id":1},
                    "ramming":{"frags":1,"max_frags_battle":1}
                },
                "pvp_solo":null
            }]}}"#,
        );
        assert_eq!((ship.ship_id, ship.distance), (SALEM, Some(5_120)));
        assert_eq!(ship.last_battle_at, Some(1_798_611_582));
        let weapon = |fired, hit, frags, best_frags| Weapon {
            shots: Shots { fired, hit },
            frags,
            best_frags,
        };
        let shots = |fired, hit| Shots { fired, hit };
        let expected = Dossier {
            totals: Totals {
                battles: 10,
                wins: 6,
                survived: 4,
                damage: 900_000,
                frags: 12,
                xp: 15_000,
                details: Some(Details {
                    planes: 20,
                    spotting: 300_000,
                    potential: 6_000_000,
                    ships_spotted: 14,
                    capture: 70,
                    defence: 30,
                    main_battery: shots(3_000, 900),
                    torpedoes: shots(80, 6),
                    secondaries: shots(500, 60),
                    bests: Some(Bests {
                        damage: 210_000,
                        frags: 4,
                        xp: 2_900,
                        planes: 11,
                    }),
                }),
            },
            losses: 3,
            draws: 1,
            survived_wins: 3,
            spotting_best: 80_000,
            potential_best: 2_400_000,
            ships_spotted_best: 5,
            weapons: Weapons {
                main: weapon(3_000, 900, 7, 3),
                secondary: weapon(500, 60, 1, 1),
                torpedoes: weapon(80, 6, 2, 2),
                aircraft: weapon(0, 0, 1, 1),
                ramming: weapon(0, 0, 1, 1),
            },
        };
        assert_eq!(ship.blocks, BTreeMap::from([("pvp".to_owned(), expected)]));
    }

    #[test]
    fn modes_that_record_less_still_count_their_battles() {
        let ship = only_ship(
            r#"{"status":"ok","meta":{"count":1,"hidden":null},"data":{"500100001":[{
                "ship_id":4181604176,"distance":null,"last_battle_time":0,
                "rank_solo":{"battles":4,"wins":2,"losses":2,"draws":0,"planes_killed":3,
                    "max_damage_dealt":90000,"max_total_agro":100,
                    "main_battery":{"shots":10,"hits":4,"frags":2,"max_frags_battle":2}},
                "rank_div2":{"battles":2,"wins":2,"losses":0,"draws":0,"planes_killed":1,
                    "max_damage_dealt":120000,"max_total_agro":50,
                    "main_battery":{"shots":5,"hits":1,"frags":3,"max_frags_battle":1}},
                "oper_solo":{"battles":3,"wins":1,"losses":2,"survived_battles":1,
                    "survived_wins":1,"xp":4500}
            }]}}"#,
        );
        assert_eq!((ship.distance, ship.last_battle_at), (None, None));
        let ranked = ship.sum(&["rank_solo", "rank_div2", "rank_div3"]).unwrap();
        assert_eq!((ranked.totals.battles, ranked.losses), (6, 2));
        assert_eq!(ranked.potential_best, 100);
        assert_eq!(ranked.weapons.main.shots, Shots { fired: 15, hit: 5 });
        assert_eq!(
            (ranked.weapons.main.frags, ranked.weapons.main.best_frags),
            (5, 2)
        );
        let bests = ranked.totals.details.and_then(|details| details.bests);
        assert_eq!(bests.map(|bests| bests.damage), Some(120_000));
        let operations = ship.sum(&["oper_solo"]).unwrap();
        assert_eq!(
            (operations.totals.battles, operations.totals.xp),
            (3, 4_500)
        );
        assert_eq!(operations.totals.details, None);
    }

    #[test]
    fn a_hidden_profile_a_ship_never_played_and_a_missing_account_are_told_apart() {
        let hidden =
            r#"{"status":"ok","meta":{"count":1,"hidden":[500100001]},"data":{"500100001":null}}"#;
        let empty = r#"{"status":"ok","meta":{"count":1,"hidden":null},"data":{"500100001":null}}"#;
        let absent = r#"{"status":"ok","meta":{"count":0,"hidden":null},"data":{}}"#;
        assert_eq!(parsed(hidden, Some(SALEM)), Ok(Dossiers::Hidden));
        assert_eq!(parsed(hidden, None), Ok(Dossiers::Hidden));
        assert_eq!(parsed(empty, Some(SALEM)), Ok(Dossiers::Shared(Vec::new())));
        for (body, ship_id) in [(empty, None), (absent, None), (absent, Some(SALEM))] {
            assert!(
                matches!(parsed(body, ship_id), Err(WgError::Incomplete(_))),
                "{body}"
            );
        }
    }

    #[test]
    fn a_block_that_cannot_be_read_fails_the_answer_instead_of_reading_as_no_battles() {
        let body = r#"{"status":"ok","data":{"500100001":[{"ship_id":4181604176,"pvp":{"battles":"many"}}]}}"#;
        assert!(matches!(parsed(body, Some(SALEM)), Err(WgError::Decode(_))));
    }
}
