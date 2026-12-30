use std::collections::HashMap;

use futures::future::try_join_all;
use serde::{Deserialize, Serialize};

use crate::wg::client::{ApiRequest, Payload, WgClient, WgError, data_as};

const BATCH_SIZE: usize = 100;
const CLAN_FIELDS: &str =
    "clan_id,tag,name,description,leader_name,created_at,is_clan_disbanded,members";
const LAST_BATTLE_FIELDS: &str = "account_id,last_battle_time";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ClanRole {
    Commander,
    ExecutiveOfficer,
    RecruitmentOfficer,
    CommissionedOfficer,
    Officer,
    Private,
}

impl ClanRole {
    fn from_api(value: &str) -> ClanRole {
        match value {
            "commander" => ClanRole::Commander,
            "executive_officer" => ClanRole::ExecutiveOfficer,
            "recruitment_officer" => ClanRole::RecruitmentOfficer,
            "commissioned_officer" => ClanRole::CommissionedOfficer,
            "officer" => ClanRole::Officer,
            _ => ClanRole::Private,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClanRecord {
    pub id: u64,
    pub tag: String,
    pub name: String,
    pub description: String,
    pub leader_name: String,
    pub created_at: i64,
    pub members: Vec<MemberRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberRecord {
    pub account_id: u64,
    pub name: String,
    pub role: ClanRole,
    pub joined_at: i64,
}

impl WgClient {
    pub async fn clan(&self, clan_id: u64) -> Result<Option<ClanRecord>, WgError> {
        parse_clan(self.call(&clan_request(clan_id)).await?, clan_id)
    }

    pub async fn last_battles(&self, ids: &[u64]) -> Result<HashMap<u64, i64>, WgError> {
        let requests = last_battle_requests(ids);
        let parts = try_join_all(
            requests
                .iter()
                .map(|request| async move { parse_last_battles(self.call(request).await?) }),
        )
        .await?;
        Ok(parts.into_iter().flatten().collect())
    }
}

fn clan_request(clan_id: u64) -> ApiRequest {
    ApiRequest::new(
        "clans",
        "info",
        vec![
            ("clan_id", clan_id.to_string()),
            ("extra", "members".to_owned()),
            ("fields", CLAN_FIELDS.to_owned()),
        ],
    )
}

fn last_battle_requests(ids: &[u64]) -> Vec<ApiRequest> {
    ids.chunks(BATCH_SIZE)
        .map(|chunk| {
            let joined: Vec<String> = chunk.iter().map(u64::to_string).collect();
            ApiRequest::new(
                "account",
                "info",
                vec![
                    ("account_id", joined.join(",")),
                    ("fields", LAST_BATTLE_FIELDS.to_owned()),
                ],
            )
        })
        .collect()
}

#[derive(Deserialize)]
struct RawClan {
    tag: Option<String>,
    name: Option<String>,
    description: Option<String>,
    leader_name: Option<String>,
    created_at: Option<i64>,
    is_clan_disbanded: Option<bool>,
    members: Option<HashMap<u64, RawMember>>,
}

#[derive(Deserialize)]
struct RawMember {
    account_name: Option<String>,
    joined_at: Option<i64>,
    role: Option<String>,
}

#[derive(Deserialize)]
struct RawLastBattle {
    last_battle_time: Option<i64>,
}

fn parse_clan(payload: Payload, clan_id: u64) -> Result<Option<ClanRecord>, WgError> {
    let entries: Option<HashMap<u64, Option<RawClan>>> = data_as(payload.data)?;
    Ok(entries
        .unwrap_or_default()
        .remove(&clan_id)
        .flatten()
        .filter(|raw| !raw.is_clan_disbanded.unwrap_or_default())
        .map(|raw| clan_record(clan_id, raw)))
}

fn clan_record(id: u64, raw: RawClan) -> ClanRecord {
    ClanRecord {
        id,
        tag: raw.tag.unwrap_or_default(),
        name: raw.name.unwrap_or_default(),
        description: raw.description.unwrap_or_default(),
        leader_name: raw.leader_name.unwrap_or_default(),
        created_at: raw.created_at.unwrap_or_default(),
        members: raw
            .members
            .unwrap_or_default()
            .into_iter()
            .map(|(account_id, raw)| member_record(account_id, raw))
            .collect(),
    }
}

fn member_record(account_id: u64, raw: RawMember) -> MemberRecord {
    MemberRecord {
        account_id,
        name: raw.account_name.unwrap_or_default(),
        role: ClanRole::from_api(raw.role.as_deref().unwrap_or_default()),
        joined_at: raw.joined_at.unwrap_or_default(),
    }
}

fn parse_last_battles(payload: Payload) -> Result<HashMap<u64, i64>, WgError> {
    let entries: Option<HashMap<u64, Option<RawLastBattle>>> = data_as(payload.data)?;
    Ok(entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(account_id, raw)| {
            let time = raw?.last_battle_time?;
            (time > 0).then_some((account_id, time))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wg::client::decode_envelope;

    fn payload(data: &str) -> Payload {
        decode_envelope(format!(r#"{{"status":"ok","meta":{{}},"data":{data}}}"#).as_bytes())
            .expect("an ok envelope")
    }

    #[test]
    fn a_clan_is_read_with_the_role_of_every_member() {
        let roles = [
            ("commander", ClanRole::Commander),
            ("executive_officer", ClanRole::ExecutiveOfficer),
            ("recruitment_officer", ClanRole::RecruitmentOfficer),
            ("commissioned_officer", ClanRole::CommissionedOfficer),
            ("officer", ClanRole::Officer),
            ("private", ClanRole::Private),
            ("quartermaster", ClanRole::Private),
        ];
        for (sent, role) in roles {
            let answer = payload(&format!(
                r#"{{"7":{{"clan_id":7,"tag":"GULL","name":"","description":"Est. 2018",
                "leader_name":"Harbor_Pilot","created_at":1514764800,"is_clan_disbanded":false,
                "members":{{"5":{{"account_id":5,"account_name":"Harbor_Pilot",
                "joined_at":1546300800,"role":"{sent}"}}}}}}}}"#
            ));
            assert_eq!(
                parse_clan(answer, 7),
                Ok(Some(ClanRecord {
                    id: 7,
                    tag: "GULL".to_owned(),
                    name: String::new(),
                    description: "Est. 2018".to_owned(),
                    leader_name: "Harbor_Pilot".to_owned(),
                    created_at: 1_514_764_800,
                    members: vec![MemberRecord {
                        account_id: 5,
                        name: "Harbor_Pilot".to_owned(),
                        role,
                        joined_at: 1_546_300_800,
                    }],
                })),
                "{sent}"
            );
        }
    }

    #[test]
    fn an_unknown_or_disbanded_clan_is_absent() {
        for gone in [
            r#"{"7":null}"#,
            r#"{"7":{"clan_id":7,"is_clan_disbanded":true}}"#,
        ] {
            assert_eq!(parse_clan(payload(gone), 7), Ok(None), "{gone}");
        }
    }

    #[test]
    fn a_last_battle_is_known_only_for_accounts_that_report_one() {
        let answer = payload(
            r#"{"5":{"account_id":5,"last_battle_time":1750000000},
            "6":{"account_id":6,"last_battle_time":0},
            "8":{"account_id":8,"last_battle_time":null},"9":null}"#,
        );
        assert_eq!(
            parse_last_battles(answer),
            Ok(HashMap::from([(5, 1_750_000_000)]))
        );
    }
}
