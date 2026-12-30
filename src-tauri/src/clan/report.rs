use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use crate::model::{Region, StatLine};
use crate::modes;
use crate::wg::clans::{ClanRecord, ClanRole, MemberRecord};
use crate::wg::client::AccountRecord;

pub const RANDOM_BLOCK: &str = "pvp";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RatingState {
    Pending,
    Ready,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanMember {
    pub account_id: u64,
    pub name: String,
    pub role: ClanRole,
    pub joined_at: i64,
    pub last_battle_at: Option<i64>,
    pub overall: Option<StatLine>,
    pub hidden: bool,
    pub rating_state: RatingState,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanReport {
    pub id: u64,
    pub region: Region,
    pub tag: String,
    pub name: String,
    pub description: String,
    pub leader_name: String,
    pub created_at: i64,
    pub members: Vec<ClanMember>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClanRatings {
    pub clan_id: u64,
    pub ratings: BTreeMap<u64, Option<f64>>,
}

impl ClanReport {
    pub fn unrated(
        region: Region,
        clan: ClanRecord,
        accounts: &HashMap<u64, AccountRecord>,
        last_battles: &HashMap<u64, i64>,
    ) -> ClanReport {
        let mut members: Vec<ClanMember> = clan
            .members
            .into_iter()
            .map(|member| {
                let account = accounts.get(&member.account_id);
                let last_battle_at = last_battles.get(&member.account_id).copied();
                ClanMember::unrated(member, account, last_battle_at)
            })
            .collect();
        members.sort_by_cached_key(|member| (member.role, member.name.to_lowercase()));
        ClanReport {
            id: clan.id,
            region,
            tag: clan.tag,
            name: clan.name,
            description: clan.description,
            leader_name: clan.leader_name,
            created_at: clan.created_at,
            members,
        }
    }

    pub fn with_known_ratings(self, known: impl Fn(u64) -> Option<Option<f64>>) -> ClanReport {
        self.with_pending_members(|member| match known(member.account_id) {
            Some(rating) => member.rated(rating),
            None => member,
        })
    }

    pub fn without_ratings(self) -> ClanReport {
        self.with_pending_members(|member| member.rated(None))
    }

    pub fn awaiting_ratings(&self) -> Vec<u64> {
        self.members
            .iter()
            .filter(|member| member.rating_state == RatingState::Pending)
            .map(|member| member.account_id)
            .collect()
    }

    fn with_pending_members(self, change: impl Fn(ClanMember) -> ClanMember) -> ClanReport {
        ClanReport {
            members: self
                .members
                .into_iter()
                .map(|member| match member.rating_state {
                    RatingState::Pending => change(member),
                    RatingState::Ready | RatingState::Unavailable => member,
                })
                .collect(),
            ..self
        }
    }
}

impl ClanMember {
    fn unrated(
        member: MemberRecord,
        account: Option<&AccountRecord>,
        last_battle_at: Option<i64>,
    ) -> ClanMember {
        let totals = account
            .filter(|account| account.shares_statistics())
            .map(|account| modes::line(&account.blocks, &[RANDOM_BLOCK]).unwrap_or_default());
        let has_battles = totals.is_some_and(|totals| totals.battles > 0);
        ClanMember {
            account_id: member.account_id,
            name: member.name,
            role: member.role,
            joined_at: member.joined_at,
            last_battle_at,
            overall: totals.map(|totals| StatLine::from_totals(totals, None)),
            hidden: totals.is_none(),
            rating_state: if has_battles {
                RatingState::Pending
            } else {
                RatingState::Unavailable
            },
        }
    }

    fn rated(self, rating: Option<f64>) -> ClanMember {
        ClanMember {
            overall: self.overall.map(|line| StatLine {
                personal_rating: rating,
                ..line
            }),
            rating_state: rating.map_or(RatingState::Unavailable, |_| RatingState::Ready),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::Totals;
    use crate::wg::client::StatBlocks;

    fn member(account_id: u64, name: &str, role: ClanRole) -> MemberRecord {
        MemberRecord {
            account_id,
            name: name.to_owned(),
            role,
            joined_at: 1_546_300_800,
        }
    }

    fn account(account_id: u64, blocks: StatBlocks) -> (u64, AccountRecord) {
        (
            account_id,
            AccountRecord {
                account_id,
                hidden: false,
                created_at: None,
                karma: None,
                blocks,
            },
        )
    }

    fn random_battles(battles: u64) -> StatBlocks {
        let totals = Totals {
            battles,
            wins: battles / 2,
            survived: battles / 4,
            damage: battles * 50_000,
            frags: battles,
            xp: battles * 1_200,
            details: None,
        };
        [("pvp".to_owned(), totals)].into_iter().collect()
    }

    fn unrated(members: Vec<MemberRecord>, accounts: &[(u64, AccountRecord)]) -> ClanReport {
        let clan = ClanRecord {
            id: 7,
            tag: "GULL".to_owned(),
            name: "Gull Squadron".to_owned(),
            description: "Est. 2018".to_owned(),
            leader_name: "Harbor_Pilot".to_owned(),
            created_at: 1_514_764_800,
            members,
        };
        ClanReport::unrated(
            Region::Eu,
            clan,
            &accounts.iter().cloned().collect(),
            &HashMap::from([(1, 1_750_000_000)]),
        )
    }

    type Standing = (u64, bool, Option<u64>, Option<f64>, RatingState);

    fn standings(report: &ClanReport) -> Vec<Standing> {
        report
            .members
            .iter()
            .map(|member| {
                (
                    member.account_id,
                    member.hidden,
                    member.overall.map(|line| line.battles),
                    member.overall.and_then(|line| line.personal_rating),
                    member.rating_state,
                )
            })
            .collect()
    }

    #[test]
    fn each_member_shows_what_is_shared_and_known_about_them() {
        let private = |id: u64| member(id, &format!("deckhand_{id}"), ClanRole::Private);
        let (_, visible) = account(2, random_battles(80));
        let hidden = AccountRecord {
            hidden: true,
            ..visible
        };
        let report = unrated(
            (1..=6).map(private).collect(),
            &[
                account(1, random_battles(100)),
                (2, hidden),
                account(3, random_battles(0)),
                account(4, random_battles(40)),
                account(5, random_battles(60)),
            ],
        );
        let known = HashMap::from([(1, Some(1650.0)), (4, None)]);
        assert_eq!(
            standings(
                &report
                    .clone()
                    .with_known_ratings(|id| known.get(&id).copied())
            ),
            vec![
                (1, false, Some(100), Some(1650.0), RatingState::Ready),
                (2, true, None, None, RatingState::Unavailable),
                (3, false, Some(0), None, RatingState::Unavailable),
                (4, false, Some(40), None, RatingState::Unavailable),
                (5, false, Some(60), None, RatingState::Pending),
                (6, true, None, None, RatingState::Unavailable),
            ]
        );
        assert!(
            report
                .without_ratings()
                .members
                .iter()
                .all(|member| member.rating_state == RatingState::Unavailable)
        );
    }

    #[test]
    fn missing_ratings_are_asked_for_by_role_and_then_by_name() {
        let members = vec![
            member(1, "alpha", ClanRole::Private),
            member(2, "Zulu", ClanRole::Officer),
            member(3, "Bravo", ClanRole::Private),
            member(4, "yankee", ClanRole::Commander),
            member(5, "Charlie", ClanRole::Officer),
        ];
        let accounts: Vec<(u64, AccountRecord)> =
            (1..=5).map(|id| account(id, random_battles(9))).collect();
        assert_eq!(
            unrated(members, &accounts).awaiting_ratings(),
            vec![4, 5, 2, 1, 3]
        );
    }

    #[test]
    fn the_report_and_its_ratings_reach_the_sheet_under_the_names_it_reads() {
        let members = vec![member(1, "Harbor_Pilot", ClanRole::ExecutiveOfficer)];
        let report = unrated(members, &[account(1, random_battles(100))]);
        assert_eq!(
            serde_json::to_value(&report).unwrap(),
            json!({
                "id": 7,
                "region": "eu",
                "tag": "GULL",
                "name": "Gull Squadron",
                "description": "Est. 2018",
                "leaderName": "Harbor_Pilot",
                "createdAt": 1_514_764_800,
                "members": [{
                    "accountId": 1,
                    "name": "Harbor_Pilot",
                    "role": "executiveOfficer",
                    "joinedAt": 1_546_300_800,
                    "lastBattleAt": 1_750_000_000,
                    "overall": {
                        "battles": 100,
                        "wins": 50,
                        "winRate": 50.0,
                        "avgDamage": 50_000.0,
                        "avgFrags": 1.0,
                        "avgXp": 1_200.0,
                        "survivalRate": 25.0,
                        "personalRating": null,
                        "detail": null,
                    },
                    "hidden": false,
                    "ratingState": "pending",
                }],
            })
        );
        let ratings = ClanRatings {
            clan_id: 7,
            ratings: BTreeMap::from([(1, Some(1650.0)), (2, None)]),
        };
        assert_eq!(
            serde_json::to_value(&ratings).unwrap(),
            json!({ "clanId": 7, "ratings": { "1": 1650.0, "2": null } })
        );
    }
}
