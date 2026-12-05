use std::cell::Ref;
use std::cmp::Reverse;
use std::collections::BTreeSet;

use pickled::object::DictObject;
use pickled::{Dict, HashableValue, Value};
use serde_json::{Number, Value as Json};

use super::model::{ChartShip, ChartShipClass};
use super::{KM_PER_UNIT, rounded};

const ROOT_KEY: &str = "";
const SHIP_TYPE: &str = "Ship";
const GUN_TYPE: &str = "Gun";
const TORPEDO_SPECIES: &str = "Torpedo";
const KEPT_GROUPS: [&str; 7] = [
    "special",
    "upgradeable",
    "ultimate",
    "superShip",
    "specialUnsellable",
    "premium",
    "earlyAccess",
];
const CLASSES: [(&str, ChartShipClass, &str); 5] = [
    ("Destroyer", ChartShipClass::Destroyer, "dd"),
    ("Cruiser", ChartShipClass::Cruiser, "ca"),
    ("Battleship", ChartShipClass::Battleship, "bb"),
    ("AirCarrier", ChartShipClass::AirCarrier, "cv"),
    ("Submarine", ChartShipClass::Submarine, "ss"),
];
const LOWEST_TIER: u64 = 6;
const NAME_KEY_PREFIX: &str = "IDS_";
const SHIP_DEPTH: usize = 5;
const REFERENCED_DEPTH: usize = 3;
const METERS_PER_KM: f64 = 1000.0;
const FINE_PLACES: usize = 2;
const COARSE_PLACES: usize = 1;
const RADAR: &str = "rls";
const HYDRO: &str = "sonar";
const SUB_LOCATOR: &str = "submarineLocator";
const SUB_SURVEILLANCE_PREFIX: &str = "PCY048";
const HYDROPHONE_PREFIX: &str = "PCY045";
const AIR_SUPPORT: &str = "A_AirSupport";

static ABSENT: Json = Json::Null;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Consumables {
    radar: Option<f64>,
    hydro: Option<f64>,
    hydro_torp: Option<f64>,
    sub_loc: Option<f64>,
    hydrophone: Option<f64>,
}

pub fn read_ships(
    game_params: &Value,
    names: &impl Fn(&str) -> Option<String>,
) -> Option<Vec<ChartShip>> {
    let outer = fields(game_params)?;
    let nested = entry(&outer, ROOT_KEY).and_then(fields);
    let params: &Dict = nested.as_deref().unwrap_or(&outer);
    let lookup = |name: &str| entry(params, name).map(|param| plain(param, REFERENCED_DEPTH));
    let ships = params
        .values()
        .filter(|param| is_ship_param(param))
        .filter_map(|param| chart_ship(&plain(param, SHIP_DEPTH), names, &lookup))
        .collect();
    Some(in_catalog_order(ships))
}

fn fields(value: &Value) -> Option<Ref<'_, Dict>> {
    match value {
        Value::Dict(dict) => Some(dict.inner()),
        Value::Object(object) => Ref::filter_map(object.inner(), |held| {
            held.as_any()
                .downcast_ref::<DictObject>()
                .map(DictObject::state)
        })
        .ok(),
        _ => None,
    }
}

fn entry<'a>(dict: &'a Dict, key: &str) -> Option<&'a Value> {
    dict.get(&HashableValue::String(key.to_owned().into()))
}

fn is_ship_param(param: &Value) -> bool {
    fields(param).is_some_and(|param| {
        entry(&param, "typeinfo")
            .and_then(fields)
            .is_some_and(|info| {
                matches!(entry(&info, "type"), Some(Value::String(kind)) if kind.inner() == SHIP_TYPE)
            })
    })
}

fn plain(value: &Value, depth: usize) -> Json {
    match value {
        Value::Bool(flag) => Json::Bool(*flag),
        Value::I64(number) => Json::from(*number),
        Value::F64(number) => Number::from_f64(*number).map_or(Json::Null, Json::Number),
        Value::String(text) => Json::String(text.inner().clone()),
        Value::Bytes(bytes) => Json::String(String::from_utf8_lossy(bytes.inner()).into_owned()),
        Value::List(items) => plain_items(items.inner().iter(), depth),
        Value::Tuple(items) => plain_items(items.inner().iter(), depth),
        Value::Dict(_) | Value::Object(_) => plain_fields(value, depth),
        _ => Json::Null,
    }
}

fn plain_items<'a>(items: impl Iterator<Item = &'a Value>, depth: usize) -> Json {
    match depth.checked_sub(1) {
        Some(inner) => Json::Array(items.map(|item| plain(item, inner)).collect()),
        None => Json::Null,
    }
}

fn plain_fields(value: &Value, depth: usize) -> Json {
    match (depth.checked_sub(1), fields(value)) {
        (Some(inner), Some(dict)) => Json::Object(
            dict.iter()
                .filter_map(|(key, item)| Some((plain_key(key)?, plain(item, inner))))
                .collect(),
        ),
        _ => Json::Null,
    }
}

fn plain_key(key: &HashableValue) -> Option<String> {
    match key {
        HashableValue::String(text) => Some(text.inner().clone()),
        HashableValue::I64(number) => Some(number.to_string()),
        _ => None,
    }
}

pub fn chart_ship(
    ship: &Json,
    names: &impl Fn(&str) -> Option<String>,
    lookup: &impl Fn(&str) -> Option<Json>,
) -> Option<ChartShip> {
    let info = &ship["typeinfo"];
    if info["type"] != SHIP_TYPE {
        return None;
    }
    let group = ship["group"].as_str()?;
    if !KEPT_GROUPS.contains(&group) {
        return None;
    }
    let tier = ship["level"].as_u64().filter(|tier| *tier >= LOWEST_TIER)?;
    let cls = class_of(info["species"].as_str()?)?;
    let id = ship["index"].as_str()?;
    let name = names(&format!("{NAME_KEY_PREFIX}{id}")).filter(|name| !name.is_empty())?;
    let hull = top_hull(ship);
    let consumables = consumables(ship, lookup);
    Some(ChartShip {
        id: id.to_owned(),
        name,
        tier: u32::try_from(tier).ok()?,
        cls,
        nation: info["nation"].as_str()?.to_owned(),
        conceal: rounded(number(hull, "visibilityFactor").unwrap_or(0.0), FINE_PLACES),
        air: rounded(
            number(hull, "visibilityFactorByPlane").unwrap_or(0.0),
            FINE_PLACES,
        ),
        speed: number(hull, "maxSpeed"),
        main: main_battery(ship),
        torp: torpedo_ranges(ship, lookup),
        radar: consumables.radar,
        hydro: consumables.hydro,
        hydro_torp: consumables.hydro_torp,
        airstrike: airstrike(ship),
        sub_loc: consumables.sub_loc,
        hydrophone: consumables.hydrophone,
        ping: ping(ship),
    })
}

fn class_of(species: &str) -> Option<ChartShipClass> {
    CLASSES
        .iter()
        .find(|(known, _, _)| *known == species)
        .map(|(_, cls, _)| *cls)
}

fn class_code(cls: ChartShipClass) -> &'static str {
    CLASSES
        .iter()
        .find(|(_, known, _)| *known == cls)
        .map_or("", |(_, _, code)| code)
}

fn number(value: &Json, key: &str) -> Option<f64> {
    value.get(key)?.as_f64()
}

fn components(ship: &Json) -> impl Iterator<Item = (&String, &Json)> {
    ship.as_object()
        .into_iter()
        .flatten()
        .filter(|(_, component)| component.is_object())
}

fn top_hull(ship: &Json) -> &Json {
    components(ship)
        .filter(|(_, component)| component.get("visibilityFactor").is_some())
        .max_by(|(left, _), (right, _)| left.cmp(right))
        .map_or(&ABSENT, |(_, hull)| hull)
}

fn component_numbers<'a>(
    ship: &'a Json,
    kind: &'a str,
    key: &'a str,
) -> impl Iterator<Item = f64> + 'a {
    components(ship)
        .filter(move |(name, _)| name.contains(kind))
        .filter_map(move |(_, component)| number(component, key))
}

fn main_battery(ship: &Json) -> Option<f64> {
    let longest = component_numbers(ship, "Artillery", "maxDist").max_by(f64::total_cmp)?;
    let coefficient = component_numbers(ship, "FireControl", "maxDistCoef")
        .max_by(f64::total_cmp)
        .unwrap_or(1.0);
    Some(rounded(longest * coefficient / METERS_PER_KM, FINE_PLACES))
}

fn guns<'a>(component: &'a Json, species: &'a str) -> impl Iterator<Item = &'a Json> + 'a {
    component
        .as_object()
        .into_iter()
        .flat_map(|fields| fields.values())
        .filter(move |gun| {
            gun["typeinfo"]["species"] == species && gun["typeinfo"]["type"] == GUN_TYPE
        })
}

fn ammo_names(gun: &Json) -> impl Iterator<Item = &str> {
    gun["ammoList"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Json::as_str)
}

fn torpedo_ranges(ship: &Json, lookup: &impl Fn(&str) -> Option<Json>) -> Vec<f64> {
    let ammo: BTreeSet<&str> = components(ship)
        .flat_map(|(_, component)| guns(component, TORPEDO_SPECIES))
        .flat_map(ammo_names)
        .collect();
    let mut ranges: Vec<f64> = ammo
        .into_iter()
        .filter_map(|name| number(&lookup(name)?, "maxDist"))
        .map(|distance| rounded(distance * KM_PER_UNIT, COARSE_PLACES))
        .collect();
    ranges.sort_by(f64::total_cmp);
    ranges.dedup();
    ranges
}

fn abilities(ship: &Json) -> impl Iterator<Item = (&str, &str)> {
    ship["ShipAbilities"]
        .as_object()
        .into_iter()
        .flat_map(|slots| slots.values())
        .flat_map(|slot| slot["abils"].as_array().into_iter().flatten())
        .filter_map(|pair| Some((pair.get(0)?.as_str()?, pair.get(1)?.as_str()?)))
}

fn consumables(ship: &Json, lookup: &impl Fn(&str) -> Option<Json>) -> Consumables {
    abilities(ship).fold(Consumables::default(), |found, (ability, variant)| {
        let category = lookup(ability)
            .and_then(|param| param.get(variant).cloned())
            .unwrap_or(Json::Null);
        with_consumable(found, ability, &category)
    })
}

fn with_consumable(found: Consumables, ability: &str, category: &Json) -> Consumables {
    let logic = &category["logic"];
    let reach = |key: &str| {
        Some(rounded(
            number(logic, key).unwrap_or(0.0) * KM_PER_UNIT,
            FINE_PLACES,
        ))
    };
    let typed = match category["consumableType"].as_str() {
        Some(RADAR) => Consumables {
            radar: reach("distShip"),
            ..found
        },
        Some(HYDRO) => Consumables {
            hydro: reach("distShip"),
            hydro_torp: reach("distTorpedo"),
            ..found
        },
        Some(SUB_LOCATOR) => Consumables {
            sub_loc: reach("distShip"),
            ..found
        },
        _ => found,
    };
    let surveyed = if ability.starts_with(SUB_SURVEILLANCE_PREFIX) {
        Consumables {
            sub_loc: reach("distShip"),
            ..typed
        }
    } else {
        typed
    };
    if ability.starts_with(HYDROPHONE_PREFIX) {
        let radius = number(logic, "hydrophoneWaveRadius").unwrap_or(0.0);
        Consumables {
            hydrophone: Some(rounded(radius / METERS_PER_KM, COARSE_PLACES)),
            ..surveyed
        }
    } else {
        surveyed
    }
}

fn airstrike(ship: &Json) -> Option<f64> {
    number(&ship[AIR_SUPPORT], "maxDist")
        .filter(|reach| *reach != 0.0)
        .map(|reach| rounded(reach / METERS_PER_KM, COARSE_PLACES))
}

fn ping(ship: &Json) -> Option<f64> {
    components(ship)
        .filter(|(name, _)| name.contains("Pinger"))
        .filter_map(|(name, pinger)| Some((name, number(pinger, "waveDistance")?)))
        .min_by(|(left, _), (right, _)| left.cmp(right))
        .map(|(_, reach)| rounded(reach / METERS_PER_KM, COARSE_PLACES))
}

fn in_catalog_order(ships: Vec<ChartShip>) -> Vec<ChartShip> {
    let mut ordered = ships;
    ordered.sort_by(|left, right| catalog_key(left).cmp(&catalog_key(right)));
    ordered
}

fn catalog_key(ship: &ChartShip) -> (Reverse<u32>, &str, &str) {
    (Reverse(ship.tier), class_code(ship.cls), &ship.name)
}

#[cfg(test)]
mod tests {
    use pickled::PickleObject;
    use pickled::value::Shared;
    use serde_json::json;

    use super::*;

    fn names(key: &str) -> Option<String> {
        match key {
            "IDS_PASC020" => Some("Des Moines".into()),
            "IDS_PASS210" => Some("Balao".into()),
            "IDS_PJSD012" => Some("Shimakaze".into()),
            "IDS_PZSX001" => Some(String::new()),
            _ => None,
        }
    }

    fn params() -> Json {
        json!({
            "PAPT_Short": {"maxDist": 266.67},
            "PAPT_Long": {"maxDist": 400.0},
            "PCY020_RLSSearchPremium": {
                "US_10_CA": {"consumableType": "rls", "logic": {"distShip": 333.33}}
            },
            "PCY016_SonarSearchPremium": {
                "C_8_10": {
                    "consumableType": "sonar",
                    "logic": {"distShip": 166.67, "distTorpedo": 116.67}
                }
            },
            "PCY048_SubmarineLocator": {"Default": {"consumableType": "other", "logic": {"distShip": 200.0}}},
            "PCY045_Hydrophone": {"Default": {"consumableType": "hydrophone", "logic": {"hydrophoneWaveRadius": 9000.0}}}
        })
    }

    fn lookup(name: &str) -> Option<Json> {
        params().get(name).cloned()
    }

    fn torpedo_gun(ammo: &[&str]) -> Json {
        json!({"typeinfo": {"species": "Torpedo", "type": "Gun"}, "ammoList": ammo})
    }

    fn cruiser() -> Json {
        json!({
            "typeinfo": {"type": "Ship", "species": "Cruiser", "nation": "USA"},
            "group": "upgradeable",
            "level": 10,
            "index": "PASC020",
            "A_Hull": {"visibilityFactor": 14.1, "visibilityFactorByPlane": 8.2, "maxSpeed": 32.5},
            "B_Hull": {"visibilityFactor": 13.44, "visibilityFactorByPlane": 7.9, "maxSpeed": 33.0},
            "A_Artillery": {"maxDist": 13500.0},
            "B_Artillery": {"maxDist": 14390.0},
            "A_FireControl": {"maxDistCoef": 1.0},
            "B_FireControl": {"maxDistCoef": 1.1},
            "A_Torpedoes": {
                "HP_AGT_1": torpedo_gun(&["PAPT_Long", "PAPT_Short"]),
                "HP_AGT_2": torpedo_gun(&["PAPT_Short"]),
                "HP_AGM_1": {"typeinfo": {"species": "Main", "type": "Gun"}, "ammoList": ["PAPT_Missing"]}
            },
            "A_AirSupport": {"maxDist": 8000.0},
            "ShipAbilities": {
                "AbilitySlot1": {"abils": [["PCY016_SonarSearchPremium", "C_8_10"]]},
                "AbilitySlot2": {"abils": [["PCY020_RLSSearchPremium", "US_10_CA"]]}
            }
        })
    }

    #[test]
    fn a_ship_takes_its_top_hull_best_fire_control_distinct_torpedoes_and_consumables() {
        let ship = chart_ship(&cruiser(), &names, &lookup).unwrap();
        assert_eq!(
            ship,
            ChartShip {
                id: "PASC020".into(),
                name: "Des Moines".into(),
                tier: 10,
                cls: ChartShipClass::Cruiser,
                nation: "USA".into(),
                conceal: 13.44,
                air: 7.9,
                speed: Some(33.0),
                main: Some(15.83),
                torp: vec![8.0, 12.0],
                radar: Some(10.0),
                hydro: Some(5.0),
                hydro_torp: Some(3.5),
                airstrike: Some(8.0),
                sub_loc: None,
                hydrophone: None,
                ping: None,
            }
        );
    }

    fn changed(field: &str, value: Json) -> Json {
        let mut ship = cruiser();
        ship[field] = value;
        ship
    }

    #[test]
    fn only_named_warships_of_tier_six_and_up_from_kept_groups_are_charted() {
        let charted = |ship: Json| chart_ship(&ship, &names, &lookup).map(|ship| ship.tier);
        assert_eq!(charted(changed("level", json!(6))), Some(6));
        assert_eq!(charted(changed("level", json!(5))), None);
        assert_eq!(charted(changed("group", json!("demoWithoutStats"))), None);
        assert_eq!(charted(changed("index", json!("PZSX001"))), None);
        assert_eq!(charted(changed("index", json!("PXXX999"))), None);
        let auxiliary = json!({"type": "Ship", "species": "Auxiliary", "nation": "USA"});
        assert_eq!(charted(changed("typeinfo", auxiliary)), None);
        let aircraft = json!({"type": "Aircraft", "species": "Cruiser", "nation": "USA"});
        assert_eq!(charted(changed("typeinfo", aircraft)), None);
    }

    #[test]
    fn a_submarine_pings_from_its_first_pinger_and_names_set_surveillance_and_hydrophone() {
        let submarine = json!({
            "typeinfo": {"type": "Ship", "species": "Submarine", "nation": "USA"},
            "group": "special",
            "level": 10,
            "index": "PASS210",
            "A_Hull": {"visibilityFactor": 5.86, "visibilityFactorByPlane": 2.17, "maxSpeed": 30.0},
            "B_Pinger": {"waveDistance": 10500.0},
            "A_Pinger": {"waveDistance": 12000.0},
            "ShipAbilities": {
                "AbilitySlot0": {
                    "abils": [["PCY048_SubmarineLocator", "Default"], ["PCY045_Hydrophone", "Default"]]
                }
            }
        });
        let ship = chart_ship(&submarine, &names, &lookup).unwrap();
        assert_eq!(
            (
                ship.cls,
                ship.ping,
                ship.sub_loc,
                ship.hydrophone,
                ship.main
            ),
            (
                ChartShipClass::Submarine,
                Some(12.0),
                Some(6.0),
                Some(9.0),
                None
            )
        );
    }

    fn key(name: &str) -> HashableValue {
        HashableValue::String(name.to_owned().into())
    }

    fn text(value: &str) -> Value {
        Value::String(value.to_owned().into())
    }

    fn dict(entries: Vec<(&str, Value)>) -> Value {
        Value::Dict(Shared::new(
            entries
                .into_iter()
                .map(|(name, value)| (key(name), value))
                .collect(),
        ))
    }

    fn object(entries: Vec<(&str, Value)>) -> Value {
        let built = entries.into_iter().fold(
            DictObject::new("GameParams".into(), "GPData".into()),
            |mut built, (name, value)| {
                built.state_mut().insert(key(name), value);
                built
            },
        );
        Value::Object(Shared::new(Box::new(built) as Box<dyn PickleObject>))
    }

    #[test]
    fn ships_are_read_from_the_pickled_game_parameters() {
        let launcher = object(vec![
            (
                "typeinfo",
                dict(vec![("species", text("Torpedo")), ("type", text("Gun"))]),
            ),
            (
                "ammoList",
                Value::List(Shared::new(vec![text("PJPT_Long")])),
            ),
        ]);
        let shimakaze = object(vec![
            (
                "typeinfo",
                dict(vec![
                    ("type", text("Ship")),
                    ("species", text("Destroyer")),
                    ("nation", text("Japan")),
                ]),
            ),
            ("group", text("upgradeable")),
            ("level", Value::I64(10)),
            ("index", text("PJSD012")),
            (
                "A_Hull",
                object(vec![
                    ("visibilityFactor", Value::F64(6.9)),
                    ("visibilityFactorByPlane", Value::F64(3.38)),
                    ("maxSpeed", Value::F64(39.0)),
                ]),
            ),
            ("A_Torpedoes", dict(vec![("HP_AGT_1", launcher)])),
        ]);
        let torpedo = object(vec![
            ("typeinfo", dict(vec![("type", text("Projectile"))])),
            ("maxDist", Value::F64(666.67)),
        ]);
        let game_params = dict(vec![(
            "",
            dict(vec![
                ("PJPT_Long", torpedo),
                ("PJSD012_Shimakaze", shimakaze),
            ]),
        )]);
        assert_eq!(
            read_ships(&game_params, &names),
            Some(vec![ChartShip {
                id: "PJSD012".into(),
                name: "Shimakaze".into(),
                tier: 10,
                cls: ChartShipClass::Destroyer,
                nation: "Japan".into(),
                conceal: 6.9,
                air: 3.38,
                speed: Some(39.0),
                main: None,
                torp: vec![20.0],
                radar: None,
                hydro: None,
                hydro_torp: None,
                airstrike: None,
                sub_loc: None,
                hydrophone: None,
                ping: None,
            }])
        );
    }
}
