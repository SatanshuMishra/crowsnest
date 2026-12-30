use std::collections::HashMap;

use time::{Duration, OffsetDateTime};

use crate::model::{Bests, Details, Region, Ship, ShipClass, StatMode, Totals};
use crate::rating::expected::{Expected, ExpectedValues};
use crate::ship_log::References;
use crate::ship_log::outing::{Outing, Player, Stage};
use crate::wg::catalog::ShipCatalog;
use crate::wg::dossier::{Dossier, ShipDossier};

pub const SALEM: u64 = 10;
pub const HALLAND: u64 = 20;
const DAMAGE: u64 = 100_000;

pub fn noon() -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(1_798_632_000).unwrap()
}

pub fn after(seconds: i64) -> OffsetDateTime {
    noon() + Duration::seconds(seconds)
}

pub fn won(battles: u64) -> Dossier {
    Dossier {
        totals: Totals {
            battles,
            wins: battles,
            survived: battles,
            damage: battles * DAMAGE,
            frags: battles,
            xp: battles * 1_500,
            details: Some(Details {
                planes: battles * 3,
                bests: Some(Bests {
                    damage: DAMAGE + battles,
                    frags: 5,
                    xp: 2_400,
                    planes: 9,
                }),
                ..Details::default()
            }),
        },
        ..Dossier::default()
    }
}

pub fn ship(ship_id: u64, last_battle: OffsetDateTime, blocks: &[(&str, Dossier)]) -> ShipDossier {
    ShipDossier {
        ship_id,
        distance: Some(4_321),
        last_battle_at: Some(last_battle.unix_timestamp()),
        blocks: blocks
            .iter()
            .map(|(name, dossier)| ((*name).to_owned(), *dossier))
            .collect(),
    }
}

pub fn finished(battle_id: &str, began_at: OffsetDateTime) -> Outing {
    Outing {
        battle_id: battle_id.to_owned(),
        player: Player::new(Region::Eu, "Kestrel_7"),
        ship_id: SALEM,
        mode: StatMode::Random,
        map: format!("map of {battle_id}"),
        started_at: format!("start of {battle_id}"),
        began_at,
        checked_at: began_at,
        stage: Stage::Ended(began_at + Duration::minutes(10)),
        given_up: false,
    }
}

pub fn references() -> References {
    let cruiser = |id, name: &str| Ship {
        id,
        name: name.to_owned(),
        tier: 10,
        class: ShipClass::Cruiser,
        nation: "usa".to_owned(),
        is_premium: false,
        is_special: false,
    };
    let usual = Expected {
        damage: DAMAGE as f64,
        frags: 1.0,
        win_rate: 50.0,
    };
    References {
        catalog: ShipCatalog::from_ships(vec![
            cruiser(SALEM, "Salem"),
            cruiser(HALLAND, "Halland"),
        ]),
        expected: Some(ExpectedValues {
            ships: HashMap::from([(SALEM, usual), (HALLAND, usual)]),
        }),
    }
}
