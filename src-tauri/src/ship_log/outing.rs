use time::{Duration, OffsetDateTime};

use crate::model::{Region, StatMode};
use crate::ship_log::pace;

const REJOINED_WITHIN: Duration = Duration::seconds(90);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Player {
    pub region: Region,
    name: String,
}

impl Player {
    pub fn new(region: Region, name: &str) -> Player {
        Player {
            region,
            name: name.to_lowercase(),
        }
    }

    pub fn on(self, region: Region) -> Player {
        Player { region, ..self }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Playing,
    Ended(OffsetDateTime),
    Behind(OffsetDateTime),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outing {
    pub battle_id: String,
    pub player: Player,
    pub ship_id: u64,
    pub mode: StatMode,
    pub map: String,
    pub started_at: String,
    pub began_at: OffsetDateTime,
    pub checked_at: OffsetDateTime,
    pub stage: Stage,
    pub given_up: bool,
}

impl Outing {
    pub fn is_finished(&self) -> bool {
        self.stage != Stage::Playing
    }

    pub fn had_begun_by(&self, last_battle_at: Option<i64>) -> bool {
        let earliest = (self.began_at - REJOINED_WITHIN).unix_timestamp();
        last_battle_at.is_some_and(|at| at >= earliest)
    }

    pub fn may_be_counted(&self, last_battle_at: Option<i64>) -> bool {
        self.had_begun_by(last_battle_at) || (last_battle_at.is_none() && self.is_finished())
    }

    pub fn follow(self, player: &Player) -> Outing {
        if self.player == *player || self.player.name != player.name {
            return self;
        }
        Outing {
            player: player.clone(),
            given_up: false,
            ..self
        }
    }

    pub fn next_check(&self) -> Option<OffsetDateTime> {
        let (since, next_offset): (_, fn(Duration) -> Option<Duration>) = match self.stage {
            _ if self.given_up => return None,
            Stage::Playing => return None,
            Stage::Ended(at) => (at, pace::after_battle),
            Stage::Behind(at) => (at, pace::behind_a_new_battle),
        };
        let checked_after = (self.checked_at - since).max(Duration::ZERO);
        next_offset(checked_after).map(|offset| since + offset)
    }

    pub fn left_behind(self, now: OffsetDateTime) -> Outing {
        match self.stage {
            Stage::Behind(_) => self,
            Stage::Playing | Stage::Ended(_) => Outing {
                stage: Stage::Behind(now),
                given_up: false,
                ..self
            },
        }
    }
}
