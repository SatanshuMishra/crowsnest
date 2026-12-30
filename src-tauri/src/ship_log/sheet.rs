use std::cmp::Reverse;

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use crate::model::{Bests, ExpectedStats, Ship, StatLine, StatMode, Totals};
use crate::modes::{self, Splits};
use crate::rating::expected::ExpectedValues;
use crate::rating::pr;
use crate::ship_log::References;
use crate::ship_log::book::ShipPages;
use crate::wg::catalog::ShipCatalog;
use crate::wg::dossier::{Dossier, ShipDossier, Weapon, Weapons};

pub const MODES: [StatMode; 5] = [
    StatMode::Random,
    StatMode::Ranked,
    StatMode::Coop,
    StatMode::Operations,
    StatMode::Clan,
];

pub fn wire_time(at: OffsetDateTime) -> String {
    let whole_seconds = at.replace_nanosecond(0).unwrap_or(at);
    whole_seconds.format(&Rfc3339).unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum ShipLogState {
    None,
    Loading,
    Ready,
    Hidden,
    Unavailable { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum LogCount {
    Playing,
    Counting,
    Late { checked_at: String },
    Current { at: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShipLog {
    pub state: ShipLogState,
    pub count: LogCount,
    pub player_name: Option<String>,
    pub ship: Option<Ship>,
    pub mode: StatMode,
    pub expected: Option<ExpectedStats>,
    pub sheets: Vec<ShipSheet>,
}

impl ShipLog {
    pub fn none(now: OffsetDateTime) -> ShipLog {
        ShipLog {
            state: ShipLogState::None,
            count: LogCount::Current { at: wire_time(now) },
            player_name: None,
            ship: None,
            mode: StatMode::Random,
            expected: None,
            sheets: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShipSheet {
    pub mode: StatMode,
    pub lines: SplitLines,
    pub account: Option<StatLine>,
    pub record: ShipRecord,
    pub account_bests: AccountBests,
    pub session_start: Option<StatLine>,
    pub session: Option<StatLine>,
    pub entries: Vec<LogEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitLines {
    pub all: Option<StatLine>,
    pub solo: Option<StatLine>,
    pub div2: Option<StatLine>,
    pub div3: Option<StatLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShipRecord {
    pub wins: u64,
    pub losses: u64,
    pub draws: u64,
    pub survived: u64,
    pub survived_wins: u64,
    pub distance: Option<u64>,
    pub max_damage: Option<u64>,
    pub max_frags: Option<u64>,
    pub max_xp: Option<u64>,
    pub max_planes: Option<u64>,
    pub max_spotting: Option<u64>,
    pub max_potential: Option<u64>,
    pub max_ships_spotted: Option<u64>,
    pub weapons: WeaponRecords,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponRecords {
    pub main: WeaponRecord,
    pub secondary: WeaponRecord,
    pub torpedoes: WeaponRecord,
    pub aircraft: WeaponRecord,
    pub ramming: WeaponRecord,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponRecord {
    pub shots: Option<u64>,
    pub hits: Option<u64>,
    pub frags: u64,
    pub best_frags: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBests {
    pub max_damage: Option<AccountBest>,
    pub max_frags: Option<AccountBest>,
    pub max_xp: Option<AccountBest>,
    pub max_planes: Option<AccountBest>,
    pub max_spotting: Option<AccountBest>,
    pub max_potential: Option<AccountBest>,
    pub max_ships_spotted: Option<AccountBest>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountBest {
    pub value: u64,
    pub ship: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: String,
    pub at: String,
    pub map: Option<String>,
    pub battles: u64,
    pub wins: u64,
    pub draws: u64,
    pub survived: u64,
    pub damage: Option<u64>,
    pub frags: Option<u64>,
    pub planes: Option<u64>,
    pub xp: u64,
    pub personal_rating: Option<f64>,
    pub rating_after: Option<f64>,
    pub this_session: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShipTally {
    pub ship_id: u64,
    pub dossier: Dossier,
}

pub fn tallies(ships: &[ShipDossier], mode: StatMode) -> Vec<ShipTally> {
    ships
        .iter()
        .filter_map(|ship| {
            ship.sum(modes::splits(mode).all).map(|dossier| ShipTally {
                ship_id: ship.ship_id,
                dossier,
            })
        })
        .collect()
}

fn rated(mode: StatMode, expected: Option<&ExpectedValues>) -> Option<&ExpectedValues> {
    expected.filter(|_| mode.is_player_versus_player())
}

pub fn ship_rating(
    ship_id: u64,
    mode: StatMode,
    totals: Totals,
    expected: Option<&ExpectedValues>,
) -> Option<f64> {
    pr::ship_rating(ship_id, totals, rated(mode, expected)?)
}

pub struct Findings<'a> {
    pub dossier: &'a ShipDossier,
    pub pages: Option<&'a ShipPages>,
    pub tallies: &'a dyn Fn(StatMode) -> Option<&'a [ShipTally]>,
    pub references: &'a References,
}

impl Findings<'_> {
    pub fn sheets(&self, sortie_mode: StatMode) -> Vec<ShipSheet> {
        MODES
            .into_iter()
            .filter(|mode| {
                *mode == sortie_mode || self.dossier.sum(modes::splits(*mode).all).is_some()
            })
            .map(|mode| self.sheet(mode))
            .collect()
    }

    fn sheet(&self, mode: StatMode) -> ShipSheet {
        let splits = modes::splits(mode);
        let page = self.pages.and_then(|pages| pages.get(&mode));
        let start = page.and_then(|page| page.session_start);
        let tallies = (self.tallies)(mode);
        ShipSheet {
            mode,
            lines: self.split_lines(mode, splits),
            account: tallies.and_then(|ships| self.account_line(mode, ships)),
            record: self
                .dossier
                .sum(splits.all)
                .map(|dossier| ship_record(dossier, self.distance(mode)))
                .unwrap_or_else(unplayed_record),
            account_bests: account_bests(tallies.unwrap_or_default(), &self.references.catalog),
            session_start: start.map(|start| self.line(mode, start)),
            session: page
                .zip(start)
                .map(|(page, start)| self.line(mode, page.last.totals.minus(start))),
            entries: page.map(|page| page.entries.clone()).unwrap_or_default(),
        }
    }

    fn split_lines(&self, mode: StatMode, splits: Splits) -> SplitLines {
        let line = |blocks: &[&str]| {
            self.dossier
                .sum(blocks)
                .map(|dossier| self.line(mode, dossier.totals))
        };
        SplitLines {
            all: line(splits.all),
            solo: line(splits.solo),
            div2: line(splits.div2),
            div3: line(splits.div3),
        }
    }

    fn line(&self, mode: StatMode, totals: Totals) -> StatLine {
        let expected = self.references.expected.as_ref();
        let rating = ship_rating(self.dossier.ship_id, mode, totals, expected);
        modes::splits(mode).recorded(StatLine::from_totals(totals, rating))
    }

    fn account_line(&self, mode: StatMode, ships: &[ShipTally]) -> Option<StatLine> {
        let totals = ships
            .iter()
            .map(|ship| ship.dossier.totals)
            .reduce(Totals::plus)?;
        let by_ship: Vec<(u64, Totals)> = ships
            .iter()
            .map(|ship| (ship.ship_id, ship.dossier.totals))
            .collect();
        let rating = rated(mode, self.references.expected.as_ref())
            .and_then(|expected| pr::personal_rating(&by_ship, expected));
        Some(modes::splits(mode).recorded(StatLine::from_totals(totals, rating)))
    }

    fn distance(&self, mode: StatMode) -> Option<u64> {
        self.dossier.distance.filter(|_| mode == StatMode::Random)
    }
}

fn bests(dossier: &Dossier) -> Option<Bests> {
    dossier.totals.details.and_then(|details| details.bests)
}

fn ship_record(dossier: Dossier, distance: Option<u64>) -> ShipRecord {
    let bests = bests(&dossier);
    ShipRecord {
        wins: dossier.totals.wins,
        losses: dossier.losses,
        draws: dossier.draws,
        survived: dossier.totals.survived,
        survived_wins: dossier.survived_wins,
        distance,
        max_damage: bests.map(|bests| bests.damage),
        max_frags: bests.map(|bests| bests.frags),
        max_xp: bests.map(|bests| bests.xp),
        max_planes: bests.map(|bests| bests.planes),
        max_spotting: bests.map(|_| dossier.spotting_best),
        max_potential: bests.map(|_| dossier.potential_best),
        max_ships_spotted: bests.map(|_| dossier.ships_spotted_best),
        weapons: weapon_records(dossier.weapons),
    }
}

fn unplayed_record() -> ShipRecord {
    ShipRecord {
        weapons: weapon_records(Weapons::default()),
        ..ShipRecord::default()
    }
}

fn weapon_records(weapons: Weapons) -> WeaponRecords {
    WeaponRecords {
        main: aimed(weapons.main),
        secondary: aimed(weapons.secondary),
        torpedoes: aimed(weapons.torpedoes),
        aircraft: unaimed(weapons.aircraft),
        ramming: unaimed(weapons.ramming),
    }
}

fn aimed(weapon: Weapon) -> WeaponRecord {
    WeaponRecord {
        shots: Some(weapon.shots.fired),
        hits: Some(weapon.shots.hit),
        ..unaimed(weapon)
    }
}

fn unaimed(weapon: Weapon) -> WeaponRecord {
    WeaponRecord {
        shots: None,
        hits: None,
        frags: weapon.frags,
        best_frags: weapon.best_frags,
    }
}

fn account_bests(ships: &[ShipTally], catalog: &ShipCatalog) -> AccountBests {
    let best = |value: fn(&Dossier) -> u64| {
        ships
            .iter()
            .map(|ship| (value(&ship.dossier), Reverse(ship.ship_id)))
            .max()
            .filter(|(value, _)| *value > 0)
            .map(|(value, Reverse(ship_id))| AccountBest {
                value,
                ship: catalog.get(ship_id).map(|ship| ship.name.clone()),
            })
    };
    AccountBests {
        max_damage: best(|dossier| bests(dossier).unwrap_or_default().damage),
        max_frags: best(|dossier| bests(dossier).unwrap_or_default().frags),
        max_xp: best(|dossier| bests(dossier).unwrap_or_default().xp),
        max_planes: best(|dossier| bests(dossier).unwrap_or_default().planes),
        max_spotting: best(|dossier| dossier.spotting_best),
        max_potential: best(|dossier| dossier.potential_best),
        max_ships_spotted: best(|dossier| dossier.ships_spotted_best),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::{Details, Shots};
    use crate::ship_log::book::{Book, Check};
    use crate::ship_log::samples::{HALLAND, SALEM, after, finished, noon, references, ship, won};

    const RETIRED_SHIP: u64 = 30;

    fn sheets_of(dossier: &ShipDossier, sortie_mode: StatMode) -> Vec<ShipSheet> {
        Findings {
            dossier,
            pages: None,
            tallies: &|_| None,
            references: &references(),
        }
        .sheets(sortie_mode)
    }

    #[test]
    fn the_modes_played_in_the_ship_and_the_mode_of_the_battle_each_have_a_sheet() {
        let dossier = ship(
            SALEM,
            noon(),
            &[
                ("pvp", won(10)),
                ("pvp_solo", won(6)),
                ("pvp_div2", won(4)),
                ("pvp_div3", Dossier::default()),
                ("rank_solo", won(3)),
                ("rank_div2", won(2)),
                ("pve", Dossier::default()),
            ],
        );
        let sheets = sheets_of(&dossier, StatMode::Clan);
        let battles = |line: &Option<StatLine>| line.map(|line| line.battles);
        let seen: Vec<_> = sheets
            .iter()
            .map(|sheet| {
                let lines = &sheet.lines;
                let counts = [&lines.all, &lines.solo, &lines.div2, &lines.div3].map(battles);
                (sheet.mode, counts, sheet.record.distance)
            })
            .collect();
        assert_eq!(
            seen,
            [
                (
                    StatMode::Random,
                    [Some(10), Some(6), Some(4), None],
                    Some(4_321)
                ),
                (StatMode::Ranked, [Some(5), Some(3), Some(2), None], None),
                (StatMode::Clan, [None; 4], None),
            ]
        );
        assert_eq!(sheets[2].record, unplayed_record());
        assert_eq!(sheets[2].record.max_damage, None);
    }

    #[test]
    fn only_player_versus_player_modes_are_rated_and_operations_show_no_damage() {
        let dossier = ship(
            SALEM,
            noon(),
            &[("pvp", won(10)), ("pve", won(10)), ("oper_solo", won(10))],
        );
        let sheets = sheets_of(&dossier, StatMode::Random);
        let shown: Vec<_> = sheets
            .iter()
            .map(|sheet| {
                let line = sheet.lines.all.unwrap();
                (sheet.mode, line.personal_rating.is_some(), line.avg_damage)
            })
            .collect();
        assert_eq!(
            shown,
            [
                (StatMode::Random, true, Some(100_000.0)),
                (StatMode::Coop, false, Some(100_000.0)),
                (StatMode::Operations, false, None),
            ]
        );
    }

    #[test]
    fn the_account_adds_up_every_ship_and_names_the_ship_behind_each_best() {
        let potential = |battles, potential, best| {
            let totals = won(battles).totals;
            Dossier {
                totals: Totals {
                    details: totals.details.map(|details| Details {
                        potential,
                        ..details
                    }),
                    ..totals
                },
                potential_best: best,
                ..won(battles)
            }
        };
        let fleet = [
            ship(
                SALEM,
                noon(),
                &[("pvp", potential(10, 3_000_000_000, 5_000_000))],
            ),
            ship(HALLAND, noon(), &[("pvp", potential(30, 3_000_000_000, 0))]),
            ship(
                RETIRED_SHIP,
                noon(),
                &[("pvp", potential(20, 0, 7_000_000))],
            ),
            ship(RETIRED_SHIP + 1, noon(), &[("pve", won(99))]),
        ];
        let ships = tallies(&fleet, StatMode::Random);
        let sheets = Findings {
            dossier: &fleet[0],
            pages: None,
            tallies: &|_| Some(ships.as_slice()),
            references: &references(),
        }
        .sheets(StatMode::Random);
        let account = sheets[0].account.unwrap();
        assert_eq!((account.battles, account.avg_xp), (60, Some(1_500.0)));
        assert_eq!(account.detail.unwrap().avg_potential, Some(100_000_000.0));
        assert_eq!(account.personal_rating.map(f64::round), Some(1_650.0));
        let best = |value, ship: Option<&str>| {
            Some(AccountBest {
                value,
                ship: ship.map(str::to_owned),
            })
        };
        let bests = &sheets[0].account_bests;
        assert_eq!(bests.max_damage, best(100_030, Some("Halland")));
        assert_eq!(bests.max_potential, best(7_000_000, None));
        assert_eq!(bests.max_spotting, None);
    }

    #[test]
    fn the_log_reaches_the_page_under_the_names_it_reads() {
        let weapon = |fired, hit, frags| Weapon {
            shots: Shots { fired, hit },
            frags,
            best_frags: 2,
        };
        let played = |battles| Dossier {
            losses: 1,
            draws: 2,
            survived_wins: 3,
            spotting_best: 4,
            potential_best: 5,
            ships_spotted_best: 6,
            weapons: Weapons {
                main: weapon(100, 30, 7),
                secondary: weapon(50, 5, 1),
                torpedoes: weapon(20, 2, 3),
                aircraft: weapon(0, 0, 4),
                ramming: weapon(0, 0, 5),
            },
            ..won(battles)
        };
        let seen = |book: Book, battles| {
            let dossier = ship(SALEM, after(600), &[("pvp", played(battles))]);
            let check = Check {
                dossier: &dossier,
                now: after(900),
                rate: &|_, _| Some(1_500.0),
            };
            let book = book.reckoned(&check, vec![finished("first", noon())]).book;
            (book, dossier)
        };
        let (book, _) = seen(Book::default(), 1);
        let (book, dossier) = seen(book, 2);
        let ships = tallies(std::slice::from_ref(&dossier), StatMode::Random);
        let references = references();
        let log = ShipLog {
            state: ShipLogState::Ready,
            count: LogCount::Late {
                checked_at: wire_time(noon()),
            },
            player_name: Some("Kestrel_7".to_owned()),
            ship: references.catalog.get(SALEM).cloned(),
            mode: StatMode::Random,
            expected: references
                .expected
                .as_ref()
                .and_then(|expected| expected.for_ship(SALEM)),
            sheets: Findings {
                dossier: &dossier,
                pages: book.pages(SALEM),
                tallies: &|_| Some(ships.as_slice()),
                references: &references,
            }
            .sheets(StatMode::Random),
        };
        let line = |battles: u64, detail_bests: [Option<u64>; 4]| {
            let [damage, frags, xp, planes] = detail_bests;
            json!({
                "battles": battles, "wins": battles, "winRate": 100.0,
                "avgDamage": 100_000.0, "avgFrags": 1.0, "avgXp": 1_500.0,
                "survivalRate": 100.0, "personalRating": 1_650.0,
                "detail": {
                    "killRatio": battles as f64, "avgPlanes": 3.0, "avgSpotting": 0.0,
                    "avgPotential": 0.0, "avgShipsSpotted": 0.0, "avgCapture": 0.0,
                    "avgDefence": 0.0, "mainAccuracy": null, "torpedoAccuracy": null,
                    "secondaryAccuracy": null, "maxDamage": damage, "maxFrags": frags,
                    "maxXp": xp, "maxPlanes": planes,
                },
            })
        };
        let bests = |damage: u64| [Some(damage), Some(5), Some(2_400), Some(9)];
        let best = |value: u64| json!({ "value": value, "ship": "Salem" });
        assert_eq!(
            serde_json::to_value(&log).unwrap(),
            json!({
                "state": { "kind": "ready" },
                "count": { "kind": "late", "checkedAt": "2026-12-30T12:00:00Z" },
                "playerName": "Kestrel_7",
                "ship": {
                    "id": SALEM, "name": "Salem", "tier": 10, "class": "cruiser",
                    "nation": "usa", "isPremium": false, "isSpecial": false,
                },
                "mode": "random",
                "expected": { "damage": 100_000.0, "frags": 1.0, "winRate": 50.0 },
                "sheets": [{
                    "mode": "random",
                    "lines": {
                        "all": line(2, bests(100_002)), "solo": null, "div2": null, "div3": null,
                    },
                    "account": line(2, bests(100_002)),
                    "record": {
                        "wins": 2, "losses": 1, "draws": 2, "survived": 2, "survivedWins": 3,
                        "distance": 4_321, "maxDamage": 100_002, "maxFrags": 5, "maxXp": 2_400,
                        "maxPlanes": 9, "maxSpotting": 4, "maxPotential": 5, "maxShipsSpotted": 6,
                        "weapons": {
                            "main": { "shots": 100, "hits": 30, "frags": 7, "bestFrags": 2 },
                            "secondary": { "shots": 50, "hits": 5, "frags": 1, "bestFrags": 2 },
                            "torpedoes": { "shots": 20, "hits": 2, "frags": 3, "bestFrags": 2 },
                            "aircraft": { "shots": null, "hits": null, "frags": 4, "bestFrags": 2 },
                            "ramming": { "shots": null, "hits": null, "frags": 5, "bestFrags": 2 },
                        },
                    },
                    "accountBests": {
                        "maxDamage": best(100_002), "maxFrags": best(5), "maxXp": best(2_400),
                        "maxPlanes": best(9), "maxSpotting": best(4), "maxPotential": best(5),
                        "maxShipsSpotted": best(6),
                    },
                    "sessionStart": line(1, bests(100_001)),
                    "session": line(1, [None; 4]),
                    "entries": [{
                        "id": "first", "at": "start of first", "map": "map of first",
                        "battles": 1, "wins": 1, "draws": 0, "survived": 1, "damage": 100_000,
                        "frags": 1, "planes": 3, "xp": 1_500, "personalRating": 1_500.0,
                        "ratingAfter": 1_500.0, "thisSession": true,
                    }],
                }],
            })
        );
        let others = [
            (json!(ShipLogState::None), json!({ "kind": "none" })),
            (json!(ShipLogState::Hidden), json!({ "kind": "hidden" })),
            (
                json!(ShipLogState::Unavailable {
                    reason: "Try again.".into()
                }),
                json!({ "kind": "unavailable", "reason": "Try again." }),
            ),
            (json!(LogCount::Counting), json!({ "kind": "counting" })),
            (
                json!(LogCount::Current { at: "now".into() }),
                json!({ "kind": "current", "at": "now" }),
            ),
        ];
        for (written, read) in others {
            assert_eq!(written, read);
        }
    }
}
