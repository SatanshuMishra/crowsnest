use std::collections::HashMap;
use std::sync::Arc;

use time::OffsetDateTime;

use crate::model::{Region, StatMode};
use crate::ship_log::book::{Book, Check, Reckoning};
use crate::ship_log::clock::moment_of;
use crate::ship_log::outing::{Outing, Player, Stage};
use crate::ship_log::sheet::{
    Findings, LogCount, MODES, ShipLog, ShipLogState, ShipSheet, ShipTally, ship_rating, wire_time,
};
use crate::ship_log::source::{Source, Trouble};
use crate::ship_log::store::Account;
use crate::ship_log::{References, Sortie};
use crate::wg::catalog::ShipCatalog;
use crate::wg::dossier::ShipDossier;

#[derive(Clone)]
pub struct Showing {
    pub battle_id: String,
    pub player: Player,
    pub player_name: String,
    pub ship_id: u64,
    pub mode: StatMode,
    pub source: Source,
    pub table_awaited: bool,
    opened_at: OffsetDateTime,
    answered_at: Option<OffsetDateTime>,
    dossier: Option<Arc<ShipDossier>>,
}

#[derive(Clone)]
struct Tally {
    ships: Arc<Vec<ShipTally>>,
    stale: bool,
}

#[derive(Clone)]
pub struct Desk {
    pub generation: u64,
    pub log: ShipLog,
    pub showing: Option<Showing>,
    references: Arc<References>,
    outings: Vec<Outing>,
    unrecorded_starts: Vec<(Player, OffsetDateTime)>,
    accounts: HashMap<Player, Account>,
    books: HashMap<Account, Arc<Book>>,
    tallies: HashMap<(Account, StatMode), Tally>,
}

impl Desk {
    pub fn new(now: OffsetDateTime) -> Desk {
        Desk {
            generation: 0,
            log: ShipLog::none(now),
            showing: None,
            references: Arc::new(References {
                catalog: ShipCatalog::default(),
                expected: None,
            }),
            outings: Vec::new(),
            unrecorded_starts: Vec::new(),
            accounts: HashMap::new(),
            books: HashMap::new(),
            tallies: HashMap::new(),
        }
    }

    pub fn shows(&self, battle_id: &str) -> bool {
        self.showing
            .as_ref()
            .is_some_and(|showing| showing.battle_id == battle_id)
    }

    pub fn is_served_from(&self, region: Region) -> bool {
        self.showing
            .as_ref()
            .is_some_and(|showing| showing.player.region == region)
    }

    pub fn opening(self, sortie: Sortie, source: Source, now: OffsetDateTime) -> Desk {
        let player = Player::new(source.wargaming.region(), &sortie.player_name);
        let mode = if sortie.counted {
            sortie.mode
        } else {
            StatMode::Random
        };
        let dossier = self
            .showing
            .filter(|shown| shown.ship_id == sortie.ship_id && shown.player == player)
            .and_then(|shown| shown.dossier);
        let outing = sortie.counted.then(|| Outing {
            battle_id: sortie.battle_id.clone(),
            player: player.clone(),
            ship_id: sortie.ship_id,
            mode,
            map: sortie.map,
            began_at: moment_of(&sortie.started_at).map_or(now, |at| at.min(now)),
            started_at: sortie.started_at,
            checked_at: now,
            stage: Stage::Playing,
            given_up: false,
        });
        let state = match dossier {
            Some(_) => ShipLogState::Ready,
            None => ShipLogState::Loading,
        };
        Desk {
            generation: self.generation + 1,
            log: ShipLog {
                state,
                count: LogCount::Playing,
                player_name: Some(sortie.player_name.clone()),
                mode,
                ..self.log
            },
            outings: self
                .outings
                .into_iter()
                .filter(|outing| outing.battle_id != sortie.battle_id)
                .map(|outing| outing.left_behind(now).follow(&player))
                .chain(outing)
                .collect(),
            unrecorded_starts: self
                .unrecorded_starts
                .into_iter()
                .chain([(player.clone(), now)])
                .collect(),
            showing: Some(Showing {
                battle_id: sortie.battle_id,
                player,
                player_name: sortie.player_name,
                ship_id: sortie.ship_id,
                mode,
                source,
                table_awaited: false,
                opened_at: now,
                answered_at: None,
                dossier,
            }),
            ..self
        }
        .redrawn()
    }

    pub fn served_by(self, source: Source) -> Desk {
        let region = source.wargaming.region();
        let Some(showing) = self.showing.clone() else {
            return self;
        };
        if self.is_served_from(region) {
            return Desk {
                showing: Some(Showing { source, ..showing }),
                ..self
            };
        }
        let player = showing.player.clone().on(region);
        let desk = Desk {
            generation: self.generation + 1,
            log: ShipLog {
                state: ShipLogState::Loading,
                ..self.log
            },
            outings: self
                .outings
                .into_iter()
                .map(|outing| outing.follow(&player))
                .collect(),
            unrecorded_starts: self
                .unrecorded_starts
                .into_iter()
                .chain([(player.clone(), showing.opened_at)])
                .collect(),
            showing: Some(Showing {
                player,
                source,
                table_awaited: false,
                answered_at: None,
                dossier: None,
                ..showing
            }),
            ..self
        };
        let waits = |outing: &Outing| outing.next_check().is_some();
        let count = if desk.own_outing().is_some_and(waits) {
            LogCount::Counting
        } else {
            desk.log.count.clone()
        };
        desk.with_count(count).redrawn()
    }

    pub fn resumed(self) -> Desk {
        Desk {
            log: ShipLog {
                count: LogCount::Playing,
                ..self.log.clone()
            },
            ..self.with_own_outing(|outing| Outing {
                stage: Stage::Playing,
                ..outing
            })
        }
    }

    pub fn ended(self, now: OffsetDateTime) -> Desk {
        let Some(showing) = self.showing.as_ref() else {
            return self;
        };
        if self.log.count != LogCount::Playing {
            return self;
        }
        let count = if self.own_outing().is_some() {
            LogCount::Counting
        } else {
            LogCount::Current {
                at: wire_time(showing.answered_at.unwrap_or(now)),
            }
        };
        Desk {
            log: ShipLog {
                count,
                ..self.log.clone()
            },
            ..self.with_own_outing(|outing| Outing {
                stage: Stage::Ended(now),
                given_up: false,
                ..outing
            })
        }
    }

    pub fn refreshing(self) -> Desk {
        let account = self
            .showing
            .as_ref()
            .and_then(|showing| self.accounts.get(&showing.player).copied());
        let state = if self.log.sheets.is_empty() {
            ShipLogState::Loading
        } else {
            self.log.state
        };
        Desk {
            generation: self.generation + 1,
            log: ShipLog { state, ..self.log },
            tallies: self
                .tallies
                .into_iter()
                .map(|((owner, mode), tally)| {
                    let stale = tally.stale || Some(owner) == account;
                    ((owner, mode), Tally { stale, ..tally })
                })
                .collect(),
            ..self
        }
    }

    pub fn emptied(self, now: OffsetDateTime) -> Desk {
        Desk {
            generation: self.generation + 1,
            log: ShipLog::none(now),
            showing: None,
            tallies: HashMap::new(),
            ..self
        }
    }

    pub fn past_the_table(self) -> Desk {
        Desk {
            showing: self.showing.map(|showing| Showing {
                table_awaited: true,
                ..showing
            }),
            ..self
        }
    }

    pub fn with_references(self, latest: References) -> Desk {
        let known = &self.references;
        let references = References {
            catalog: if latest.catalog.is_empty() {
                known.catalog.clone()
            } else {
                latest.catalog
            },
            expected: latest.expected.or_else(|| known.expected.clone()),
        };
        Desk {
            references: Arc::new(references),
            ..self
        }
        .redrawn()
    }

    pub fn account(&self, player: &Player) -> Option<Account> {
        self.accounts.get(player).copied()
    }

    pub fn with_account(self, player: Player, account: Account) -> Desk {
        Desk {
            accounts: self
                .accounts
                .into_iter()
                .chain([(player, account)])
                .collect(),
            ..self
        }
    }

    pub fn book(&self, account: Account) -> Option<Arc<Book>> {
        self.books.get(&account).cloned()
    }

    pub fn with_book(self, account: Account, book: Arc<Book>) -> Desk {
        Desk {
            books: self.books.into_iter().chain([(account, book)]).collect(),
            ..self
        }
    }

    pub fn checked(
        self,
        account: Account,
        dossier: ShipDossier,
        now: OffsetDateTime,
    ) -> (Desk, bool) {
        let Some(showing) = self.showing.clone() else {
            return (self, false);
        };
        let ship_id = dossier.ship_id;
        let before = self.book(account).unwrap_or_default();
        let (own_starts, other_starts): (Vec<_>, Vec<_>) = self
            .unrecorded_starts
            .into_iter()
            .partition(|(player, _)| *player == showing.player);
        let (in_ship, elsewhere): (Vec<Outing>, Vec<Outing>) = self
            .outings
            .into_iter()
            .partition(|outing| outing.player == showing.player && outing.ship_id == ship_id);
        let expected = self.references.expected.as_ref();
        let Reckoning {
            book,
            uncounted,
            counted,
        } = own_starts
            .into_iter()
            .fold(before.as_ref().clone(), |book, (_, at)| {
                book.with_sortie(at)
            })
            .reckoned(
                &Check {
                    dossier: &dossier,
                    now,
                    rate: &|mode, totals| ship_rating(ship_id, mode, totals, expected),
                },
                in_ship,
            );
        let book_changed = *before != book;
        let desk = Desk {
            outings: elsewhere
                .into_iter()
                .chain(uncounted.into_iter().map(|outing| Outing {
                    checked_at: now,
                    given_up: false,
                    ..outing
                }))
                .collect(),
            unrecorded_starts: other_starts,
            tallies: self
                .tallies
                .into_iter()
                .map(|((owner, mode), tally)| {
                    let stale = tally.stale || (owner == account && counted.contains(&mode));
                    ((owner, mode), Tally { stale, ..tally })
                })
                .collect(),
            ..self
        }
        .with_book(account, Arc::new(book));
        if showing.ship_id != ship_id {
            return (desk.redrawn(), book_changed);
        }
        let desk = Desk {
            showing: Some(Showing {
                answered_at: Some(now),
                dossier: Some(newest(showing.dossier, dossier)),
                ..showing
            }),
            log: ShipLog {
                state: ShipLogState::Ready,
                ..desk.log
            },
            ..desk
        };
        let count = desk.count_after_answer(now);
        (desk.with_count(count).redrawn(), book_changed)
    }

    pub fn failed(self, ship_id: u64, trouble: &Trouble, now: OffsetDateTime) -> Desk {
        let Some(showing) = self.showing.clone() else {
            return self;
        };
        let hidden = *trouble == Trouble::Hidden;
        let desk = Desk {
            outings: self
                .outings
                .into_iter()
                .map(|outing| {
                    let asked = outing.player == showing.player && outing.ship_id == ship_id;
                    if asked || (hidden && outing.player == showing.player) {
                        Outing {
                            checked_at: now,
                            given_up: !trouble.may_pass(),
                            ..outing
                        }
                    } else {
                        outing
                    }
                })
                .collect(),
            ..self
        };
        let desk = if hidden {
            Desk {
                showing: Some(Showing {
                    dossier: None,
                    ..showing.clone()
                }),
                log: ShipLog {
                    state: ShipLogState::Hidden,
                    ..desk.log
                },
                ..desk
            }
            .redrawn()
        } else if showing.ship_id == ship_id && desk.log.sheets.is_empty() {
            Desk {
                log: ShipLog {
                    state: ShipLogState::Unavailable {
                        reason: trouble.reason().to_owned(),
                    },
                    ..desk.log
                },
                ..desk
            }
        } else {
            desk
        };
        let count = desk.count_after_failure(showing.answered_at.unwrap_or(now));
        desk.with_count(count)
    }

    pub fn tallied(self, account: Account, mode: StatMode, ships: Vec<ShipTally>) -> Desk {
        let tally = Tally {
            ships: Arc::new(ships),
            stale: false,
        };
        Desk {
            tallies: self
                .tallies
                .into_iter()
                .chain([((account, mode), tally)])
                .collect(),
            ..self
        }
        .redrawn()
    }

    pub fn modes_to_tally(&self) -> Vec<StatMode> {
        let Some(showing) = self.showing.as_ref() else {
            return Vec::new();
        };
        let Some(account) = self.account(&showing.player) else {
            return Vec::new();
        };
        let missing = |mode: &StatMode| {
            self.tallies
                .get(&(account, *mode))
                .is_none_or(|tally| tally.stale)
        };
        let shown = |mode: &StatMode| self.log.sheets.iter().any(|sheet| sheet.mode == *mode);
        std::iter::once(showing.mode)
            .chain(MODES.into_iter().filter(|mode| *mode != showing.mode))
            .filter(|mode| shown(mode) && missing(mode))
            .collect()
    }

    pub fn next_check(&self) -> Option<OffsetDateTime> {
        self.own_player_outings()
            .filter_map(Outing::next_check)
            .min()
    }

    pub fn ships_due(&self, now: OffsetDateTime) -> Vec<u64> {
        self.own_player_outings()
            .filter(|outing| outing.next_check().is_some_and(|due| due <= now))
            .map(|outing| outing.ship_id)
            .fold(Vec::new(), |ships, ship_id| {
                if ships.contains(&ship_id) {
                    ships
                } else {
                    ships.into_iter().chain([ship_id]).collect()
                }
            })
    }

    fn own_player_outings(&self) -> impl Iterator<Item = &Outing> {
        let player = self.showing.as_ref().map(|showing| &showing.player);
        self.outings
            .iter()
            .filter(move |outing| player == Some(&outing.player))
    }

    fn own_outing(&self) -> Option<&Outing> {
        self.own_player_outings()
            .find(|outing| self.shows(&outing.battle_id))
    }

    fn with_own_outing(self, change: impl Fn(Outing) -> Outing) -> Desk {
        let own = self.own_outing().cloned();
        Desk {
            outings: self
                .outings
                .into_iter()
                .map(|outing| {
                    if own.as_ref() == Some(&outing) {
                        change(outing)
                    } else {
                        outing
                    }
                })
                .collect(),
            ..self
        }
    }

    fn with_count(self, count: LogCount) -> Desk {
        Desk {
            log: ShipLog { count, ..self.log },
            ..self
        }
    }

    fn count_after_answer(&self, now: OffsetDateTime) -> LogCount {
        match self.own_outing() {
            None if self.log.count != LogCount::Playing => LogCount::Current { at: wire_time(now) },
            _ => self.count_after_failure(now),
        }
    }

    fn count_after_failure(&self, answered_at: OffsetDateTime) -> LogCount {
        match self.own_outing() {
            Some(outing) if outing.next_check().is_some() => LogCount::Counting,
            Some(outing) if outing.is_finished() => LogCount::Late {
                checked_at: wire_time(answered_at),
            },
            _ => self.log.count.clone(),
        }
    }

    fn redrawn(self) -> Desk {
        let ship_id = self.showing.as_ref().map(|showing| showing.ship_id);
        let log = ShipLog {
            ship: ship_id.and_then(|ship_id| self.references.catalog.get(ship_id).cloned()),
            expected: ship_id
                .and_then(|ship_id| self.references.expected.as_ref()?.for_ship(ship_id)),
            sheets: self.sheets(),
            ..self.log
        };
        Desk { log, ..self }
    }

    fn sheets(&self) -> Vec<ShipSheet> {
        let Some(showing) = self.showing.as_ref() else {
            return Vec::new();
        };
        let (Some(dossier), Some(account)) =
            (showing.dossier.as_ref(), self.account(&showing.player))
        else {
            return Vec::new();
        };
        let book = self.books.get(&account);
        Findings {
            dossier,
            pages: book.and_then(|book| book.pages(showing.ship_id)),
            tallies: &|mode| {
                self.tallies
                    .get(&(account, mode))
                    .map(|tally| tally.ships.as_slice())
            },
            references: &self.references,
        }
        .sheets(showing.mode)
    }
}

fn newest(shown: Option<Arc<ShipDossier>>, answered: ShipDossier) -> Arc<ShipDossier> {
    shown
        .filter(|shown| shown.last_battle_at > answered.last_battle_at)
        .unwrap_or_else(|| Arc::new(answered))
}
