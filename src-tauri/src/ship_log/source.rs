use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use futures::FutureExt;
use futures::future::BoxFuture;

use crate::model::Region;
use crate::modes;
use crate::ship_log::sheet::MODES;
use crate::ship_log::{References, Sources};
use crate::wg::client::{WgClient, WgError, is_transient, retry_while};
use crate::wg::dossier::{Dossiers, ShipDossier};

const RETRY_DELAYS: [Duration; 3] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
];

pub trait Wargaming: Send + Sync {
    fn region(&self) -> Region;

    fn account_ids(&self, name: String) -> BoxFuture<'_, Result<HashMap<String, u64>, WgError>>;

    fn dossiers<'a>(
        &'a self,
        account_id: u64,
        ship_id: Option<u64>,
        blocks: &'a [&'static str],
    ) -> BoxFuture<'a, Result<Dossiers, WgError>>;
}

impl Wargaming for WgClient {
    fn region(&self) -> Region {
        WgClient::region(self)
    }

    fn account_ids(&self, name: String) -> BoxFuture<'_, Result<HashMap<String, u64>, WgError>> {
        async move { WgClient::account_ids(self, &[name]).await }.boxed()
    }

    fn dossiers<'a>(
        &'a self,
        account_id: u64,
        ship_id: Option<u64>,
        blocks: &'a [&'static str],
    ) -> BoxFuture<'a, Result<Dossiers, WgError>> {
        WgClient::dossiers(self, account_id, ship_id, blocks).boxed()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    Hidden,
    UnknownPlayer,
    HistoryClosed,
    Request(WgError),
}

impl From<WgError> for Trouble {
    fn from(error: WgError) -> Trouble {
        Trouble::Request(error)
    }
}

impl Trouble {
    pub fn may_pass(&self) -> bool {
        match self {
            Trouble::Hidden | Trouble::UnknownPlayer => false,
            Trouble::HistoryClosed => true,
            Trouble::Request(error) => is_transient(error),
        }
    }

    pub fn reason(&self) -> &'static str {
        match self {
            Trouble::Hidden => "Your profile is hidden, so Wargaming shares no statistics.",
            Trouble::UnknownPlayer => {
                "Wargaming does not know your player name on this server. Check the server in Settings."
            }
            Trouble::HistoryClosed => {
                "Crowsnest could not open your saved battles on this PC. Try again in a moment."
            }
            Trouble::Request(WgError::InvalidApplicationId) => {
                "Wargaming rejected the application ID. Check it in Settings."
            }
            Trouble::Request(WgError::ApplicationBlocked) => {
                "Wargaming has blocked the application ID. Enter another one in Settings."
            }
            Trouble::Request(WgError::RateLimited) => {
                "Wargaming is limiting requests at the moment. Try again shortly."
            }
            Trouble::Request(WgError::Network(_) | WgError::Unavailable(_) | WgError::TimedOut) => {
                "Crowsnest could not reach Wargaming. Try again in a few minutes."
            }
            Trouble::Request(
                WgError::Api { .. }
                | WgError::Decode(_)
                | WgError::Incomplete(_)
                | WgError::BadRequest(_),
            ) => "Wargaming could not answer the request. Try again in a few minutes.",
        }
    }
}

#[derive(Clone)]
pub struct Source {
    pub wargaming: Arc<dyn Wargaming>,
    pub references: Arc<dyn Fn() -> BoxFuture<'static, References> + Send + Sync>,
    pub battle_loading: Arc<dyn Fn() -> bool + Send + Sync>,
}

impl From<Sources> for Source {
    fn from(sources: Sources) -> Source {
        Source {
            wargaming: Arc::new(sources.client),
            references: sources.references,
            battle_loading: sources.battle_loading,
        }
    }
}

impl Source {
    pub async fn account_id(&self, player_name: &str) -> Result<u64, Trouble> {
        let ids = patiently(|| self.wargaming.account_ids(player_name.to_owned())).await?;
        ids.into_iter()
            .find(|(name, _)| name.to_lowercase() == player_name.to_lowercase())
            .map(|(_, id)| id)
            .ok_or(Trouble::UnknownPlayer)
    }

    pub async fn ship(
        &self,
        account_id: u64,
        ship_id: u64,
        has_battles: bool,
    ) -> Result<ShipDossier, Trouble> {
        let blocks: Vec<&'static str> = MODES
            .into_iter()
            .flat_map(|mode| modes::splits(mode).blocks())
            .collect();
        let blocks = blocks.as_slice();
        let answer = patiently(|| async move {
            let answer = self
                .wargaming
                .dossiers(account_id, Some(ship_id), blocks)
                .await?;
            only_ship(answer, ship_id, has_battles)
        })
        .await?;
        answer.ok_or(Trouble::Hidden)
    }

    pub async fn every_ship(
        &self,
        account_id: u64,
        blocks: &[&'static str],
    ) -> Result<Vec<ShipDossier>, Trouble> {
        match patiently(|| self.wargaming.dossiers(account_id, None, blocks)).await? {
            Dossiers::Hidden => Err(Trouble::Hidden),
            Dossiers::Shared(ships) => Ok(ships),
        }
    }
}

fn only_ship(
    answer: Dossiers,
    ship_id: u64,
    has_battles: bool,
) -> Result<Option<ShipDossier>, WgError> {
    let Dossiers::Shared(ships) = answer else {
        return Ok(None);
    };
    let ship = ships
        .into_iter()
        .find(|ship| ship.ship_id == ship_id)
        .unwrap_or_else(|| ShipDossier::unplayed(ship_id));
    if has_battles && !ship.has_battles() {
        return Err(WgError::Incomplete(format!(
            "no battles in ship {ship_id}, which had some before"
        )));
    }
    Ok(Some(ship))
}

async fn patiently<T, F, Fut>(attempt: F) -> Result<T, WgError>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<T, WgError>>,
{
    retry_while(
        &RETRY_DELAYS,
        is_transient,
        |error, delay| {
            log::info!(
                "a ship log request failed ({error}); trying again in {} s",
                delay.as_secs()
            )
        },
        attempt,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ship_log::samples::{HALLAND, SALEM, noon, ship, won};

    #[test]
    fn a_ship_that_had_battles_cannot_turn_out_never_played() {
        let salem = ship(SALEM, noon(), &[("pvp", won(10))]);
        let halland = ship(HALLAND, noon(), &[("pvp", won(5))]);
        let emptied = ship(SALEM, noon(), &[]);
        let shared = |ships: &[ShipDossier]| Dossiers::Shared(ships.to_vec());
        assert_eq!(only_ship(Dossiers::Hidden, SALEM, true), Ok(None));
        assert_eq!(
            only_ship(shared(&[halland.clone(), salem.clone()]), SALEM, true),
            Ok(Some(salem))
        );
        assert_eq!(
            only_ship(shared(&[]), SALEM, false),
            Ok(Some(ShipDossier::unplayed(SALEM)))
        );
        for ships in [vec![], vec![halland], vec![emptied]] {
            let answer = only_ship(shared(&ships), SALEM, true);
            assert!(answer.is_err_and(|error| is_transient(&error)));
        }
    }
}
