use std::collections::{BTreeMap, HashMap, VecDeque};
use std::future::Future;
use std::hash::Hash;
use std::iter;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once, PoisonError};
use std::time::Duration;

use futures::future::try_join_all;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::sync::Mutex;
use tokio::time::Instant;

use crate::body::{BodyError, MAX_RESPONSE_BYTES, read_limited};
use crate::model::{Bests, Details, Region, Ship, ShipClass, Shots, Totals};

const BATCH_SIZE: usize = 100;
const SHIPS_PAGE_SIZE: usize = 100;
const MAX_SHIPS_PAGES: u32 = 50;
const MAX_STARTS_PER_WINDOW: usize = 8;
const RATE_WINDOW: Duration = Duration::from_secs(1);
const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(15);
const REQUEST_LIMIT_HOLD: Duration = Duration::from_secs(2);
const VERIFY_RETRY_DELAYS: [Duration; 1] = [Duration::from_secs(1)];
const TOTALS_FIELDS: [&str; 6] = [
    "battles",
    "wins",
    "survived_battles",
    "damage_dealt",
    "frags",
    "xp",
];
const RATING_FIELDS: [&str; 4] = ["battles", "wins", "damage_dealt", "frags"];
const DETAIL_FIELDS: [&str; 15] = [
    "planes_killed",
    "damage_scouting",
    "art_agro",
    "torpedo_agro",
    "ships_spotted",
    "main_battery.shots",
    "main_battery.hits",
    "torpedoes.shots",
    "torpedoes.hits",
    "second_battery.shots",
    "second_battery.hits",
    "max_damage_dealt",
    "max_frags_battle",
    "max_xp",
    "max_planes_killed",
];
const OBJECTIVE_FIELDS: [&str; 2] = ["capture_points", "dropped_capture_points"];
const INVALID_FIELD: u16 = 407;
const BLOCK_RETURNED_UNASKED: &str = "pvp";
const SHIP_FIELDS: &str = "ship_id,name,tier,type,nation,is_premium,is_special";

#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum WgError {
    #[error("the Wargaming application ID was rejected")]
    InvalidApplicationId,
    #[error("Wargaming has blocked this application ID")]
    ApplicationBlocked,
    #[error("Wargaming is rate limiting requests; try again shortly")]
    RateLimited,
    #[error("Wargaming returned an error: {code} {message}")]
    Api { code: u16, message: String },
    #[error("could not reach Wargaming: {0}")]
    Network(String),
    #[error("could not reach Wargaming: {0}")]
    Unavailable(String),
    #[error("could not reach Wargaming: the request timed out")]
    TimedOut,
    #[error("unexpected response from Wargaming: {0}")]
    Decode(String),
    #[error("Wargaming left out part of the answer: {0}")]
    Incomplete(String),
    #[error("the request to Wargaming cannot succeed: {0}")]
    BadRequest(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatBlocks(Vec<(Box<str>, Totals)>);

impl StatBlocks {
    pub fn get(&self, name: &str) -> Option<Totals> {
        self.0
            .iter()
            .find(|(own, _)| own.as_ref() == name)
            .map(|(_, totals)| *totals)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl IntoIterator for StatBlocks {
    type Item = (String, Totals);
    type IntoIter = std::vec::IntoIter<(String, Totals)>;

    fn into_iter(self) -> Self::IntoIter {
        self.0
            .into_iter()
            .map(|(name, totals)| (name.into_string(), totals))
            .collect::<Vec<_>>()
            .into_iter()
    }
}

impl FromIterator<(String, Totals)> for StatBlocks {
    fn from_iter<I: IntoIterator<Item = (String, Totals)>>(entries: I) -> StatBlocks {
        let mut blocks: Vec<(Box<str>, Totals)> = entries
            .into_iter()
            .map(|(name, totals)| (name.into_boxed_str(), totals))
            .collect();
        blocks.sort_by(|(left, _), (right, _)| left.cmp(right));
        blocks.shrink_to_fit();
        StatBlocks(blocks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    Rating,
    Totals,
    Details,
    DetailsWithoutObjectives,
}

impl Depth {
    fn fields(self) -> impl Iterator<Item = &'static str> {
        let (basic, detail, objectives): (&[&str], &[&str], &[&str]) = match self {
            Depth::Rating => (&RATING_FIELDS, &[], &[]),
            Depth::Totals => (&TOTALS_FIELDS, &[], &[]),
            Depth::Details => (&TOTALS_FIELDS, &DETAIL_FIELDS, &OBJECTIVE_FIELDS),
            Depth::DetailsWithoutObjectives => (&TOTALS_FIELDS, &DETAIL_FIELDS, &[]),
        };
        basic.iter().chain(detail).chain(objectives).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockRequest {
    pub name: &'static str,
    pub depth: Depth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRecord {
    pub account_id: u64,
    pub hidden: bool,
    pub created_at: Option<i64>,
    pub karma: Option<i64>,
    pub blocks: StatBlocks,
}

impl AccountRecord {
    pub fn shares_statistics(&self) -> bool {
        !self.hidden && !self.blocks.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipRecord {
    pub ship_id: u64,
    pub blocks: StatBlocks,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClanBadge {
    pub id: u64,
    pub tag: String,
}

#[derive(Clone)]
pub struct WgClient {
    http: reqwest::Client,
    region: Region,
    origin: Arc<str>,
    application_id: Arc<str>,
    limiter: Arc<RateLimiter>,
    karma_retired: Arc<AtomicBool>,
}

impl WgClient {
    pub fn new(http: reqwest::Client, region: Region, application_id: String) -> WgClient {
        WgClient::with_origin(http, region, application_id, &api_origin(region))
    }

    fn with_origin(
        http: reqwest::Client,
        region: Region,
        application_id: String,
        origin: &str,
    ) -> WgClient {
        WgClient {
            http,
            region,
            origin: Arc::from(origin),
            application_id: Arc::from(application_id),
            limiter: Arc::new(RateLimiter::new(MAX_STARTS_PER_WINDOW, RATE_WINDOW)),
            karma_retired: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn region(&self) -> Region {
        self.region
    }

    pub async fn verify_application_id(&self) -> Result<(), WgError> {
        self.verify_application_id_after(&VERIFY_RETRY_DELAYS).await
    }

    async fn verify_application_id_after(&self, delays: &[Duration]) -> Result<(), WgError> {
        let request = game_version_request();
        retry_while(
            delays,
            is_transient,
            |error, delay| {
                log::info!(
                    "could not check the application ID ({error}); trying again in {} ms",
                    delay.as_millis()
                )
            },
            || self.call(&request),
        )
        .await
        .map(|_| ())
    }

    pub async fn account_ids(&self, names: &[String]) -> Result<HashMap<String, u64>, WgError> {
        self.gather(account_list_requests(names), parse_account_ids)
            .await
    }

    pub async fn accounts(
        &self,
        ids: &[u64],
        blocks: &[&str],
    ) -> Result<HashMap<u64, AccountRecord>, WgError> {
        if self.karma_retired.load(Ordering::SeqCst) {
            return self.accounts_with(ids, blocks, Karma::Skipped).await;
        }
        match self.accounts_with(ids, blocks, Karma::Asked).await {
            Err(WgError::Api {
                code: INVALID_FIELD,
                ..
            }) => {
                let without_karma = self.accounts_with(ids, blocks, Karma::Skipped).await;
                if without_karma.is_ok() {
                    log::info!("Wargaming no longer publishes karma; asking without it");
                    self.karma_retired.store(true, Ordering::SeqCst);
                }
                without_karma
            }
            outcome => outcome,
        }
    }

    async fn accounts_with(
        &self,
        ids: &[u64],
        blocks: &[&str],
        karma: Karma,
    ) -> Result<HashMap<u64, AccountRecord>, WgError> {
        self.gather(account_info_requests(ids, blocks, karma), parse_accounts)
            .await
    }

    pub async fn ship_stats(
        &self,
        account_id: u64,
        blocks: &[BlockRequest],
    ) -> Result<Vec<ShipRecord>, WgError> {
        let payload = self.call(&ship_stats_request(account_id, blocks)).await?;
        parse_ship_stats(payload, account_id)
    }

    pub async fn clan_badges(&self, ids: &[u64]) -> Result<HashMap<u64, ClanBadge>, WgError> {
        self.gather(clan_membership_requests(ids), parse_clan_badges)
            .await
    }

    pub async fn ships_page(&self, page_no: u32) -> Result<ShipsPage, WgError> {
        parse_ships_page(self.call(&encyclopedia_ships_request(page_no)).await?)
    }

    async fn gather<K: Eq + Hash, V>(
        &self,
        requests: Vec<ApiRequest>,
        parse: fn(Payload) -> Result<HashMap<K, V>, WgError>,
    ) -> Result<HashMap<K, V>, WgError> {
        let parts = try_join_all(
            requests
                .iter()
                .map(|request| async move { parse(self.call(request).await?) }),
        )
        .await?;
        Ok(parts.into_iter().flatten().collect())
    }

    pub(super) async fn call(&self, request: &ApiRequest) -> Result<Payload, WgError> {
        if self.application_id.trim().is_empty() {
            return Err(WgError::InvalidApplicationId);
        }
        let url = request_url(&self.origin, &self.application_id, request)?;
        self.limiter.acquire().await;
        exchange(self.single_attempt(url))
            .await
            .inspect_err(|error| {
                if *error == WgError::RateLimited {
                    log::info!(
                        "Wargaming reported its request limit; holding new requests for {} s",
                        REQUEST_LIMIT_HOLD.as_secs()
                    );
                    self.limiter.hold_for(REQUEST_LIMIT_HOLD);
                }
            })
    }

    fn single_attempt(&self, url: reqwest::Url) -> reqwest::RequestBuilder {
        self.http.get(url).timeout(ATTEMPT_TIMEOUT)
    }
}

pub async fn every_ship<F, Fut>(fetch_page: F) -> Result<Vec<Ship>, WgError>
where
    F: Fn(u32) -> Fut,
    Fut: Future<Output = Result<ShipsPage, WgError>>,
{
    let first = fetch_page(1).await?;
    let rest = try_join_all((2..=first.page_total).map(&fetch_page)).await?;
    Ok(sorted_by_id(
        iter::once(first).chain(rest).flat_map(|page| page.ships),
    ))
}

async fn exchange(request: reqwest::RequestBuilder) -> Result<Payload, WgError> {
    let response = request.send().await.map_err(transport_failure)?;
    let status = response.status();
    if !status.is_success() {
        return Err(status_failure(status.as_u16()));
    }
    let body = read_limited(response, MAX_RESPONSE_BYTES)
        .await
        .map_err(body_failure)?;
    decode_envelope(&body)
}

fn body_failure(error: BodyError) -> WgError {
    match error {
        BodyError::TooLarge(_) => WgError::Unavailable(error.to_string()),
        BodyError::Transport(error) => transport_failure(error),
    }
}

fn transport_failure(error: reqwest::Error) -> WgError {
    if error.is_timeout() {
        WgError::TimedOut
    } else if error.is_connect() {
        WgError::Unavailable("the connection could not be established".to_owned())
    } else if error.is_builder() || error.is_redirect() {
        WgError::BadRequest(error.without_url().to_string())
    } else {
        WgError::Network(error.without_url().to_string())
    }
}

const REQUEST_TIMEOUT: u16 = 408;
const TOO_MANY_REQUESTS: u16 = 429;

fn status_failure(status: u16) -> WgError {
    let description = format!("Wargaming answered with HTTP status {status}");
    match status {
        REQUEST_TIMEOUT | TOO_MANY_REQUESTS | 500..=599 => WgError::Unavailable(description),
        _ => WgError::BadRequest(description),
    }
}

const SOURCE_NOT_AVAILABLE: u16 = 504;

pub fn is_transient(error: &WgError) -> bool {
    matches!(
        error,
        WgError::RateLimited
            | WgError::Unavailable(_)
            | WgError::TimedOut
            | WgError::Network(_)
            | WgError::Incomplete(_)
            | WgError::Api {
                code: SOURCE_NOT_AVAILABLE,
                ..
            }
    )
}

pub async fn retry_while<T, F, Fut>(
    delays: &[Duration],
    retryable: fn(&WgError) -> bool,
    on_retry: impl Fn(&WgError, Duration),
    attempt: F,
) -> Result<T, WgError>
where
    F: Fn() -> Fut,
    Fut: Future<Output = Result<T, WgError>>,
{
    let mut outcome = attempt().await;
    for &delay in delays {
        match &outcome {
            Err(error) if retryable(error) => on_retry(error, delay),
            _ => break,
        }
        tokio::time::sleep(delay).await;
        outcome = attempt().await;
    }
    outcome
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StartLog {
    capacity: usize,
    window: Duration,
    recent: VecDeque<Instant>,
}

impl StartLog {
    fn new(capacity: usize, window: Duration) -> StartLog {
        StartLog {
            capacity: capacity.max(1),
            window,
            recent: VecDeque::new(),
        }
    }

    fn earliest_start(&self, now: Instant) -> Instant {
        match self.recent.front() {
            Some(oldest) if self.recent.len() >= self.capacity => now.max(*oldest + self.window),
            _ => now,
        }
    }

    fn with_start(&self, start: Instant) -> StartLog {
        let overflow = (self.recent.len() + 1).saturating_sub(self.capacity);
        StartLog {
            capacity: self.capacity,
            window: self.window,
            recent: self
                .recent
                .iter()
                .copied()
                .chain(iter::once(start))
                .skip(overflow)
                .collect(),
        }
    }
}

struct RateLimiter {
    log: Mutex<StartLog>,
    held_until: std::sync::Mutex<Instant>,
}

impl RateLimiter {
    fn new(capacity: usize, window: Duration) -> RateLimiter {
        RateLimiter {
            log: Mutex::new(StartLog::new(capacity, window)),
            held_until: std::sync::Mutex::new(Instant::now()),
        }
    }

    fn held_until(&self) -> Instant {
        *self
            .held_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn hold_for(&self, pause: Duration) {
        let until = Instant::now() + pause;
        let mut held = self
            .held_until
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *held = (*held).max(until);
    }

    async fn acquire(&self) {
        let mut log = self.log.lock().await;
        loop {
            let now = Instant::now();
            let start = log.earliest_start(now).max(self.held_until());
            if start <= now {
                break;
            }
            tokio::time::sleep_until(start).await;
        }
        *log = log.with_start(Instant::now());
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ApiRequest {
    section: &'static str,
    method: &'static str,
    params: Vec<(&'static str, String)>,
}

impl ApiRequest {
    pub(super) fn new(
        section: &'static str,
        method: &'static str,
        params: Vec<(&'static str, String)>,
    ) -> ApiRequest {
        ApiRequest {
            section,
            method,
            params,
        }
    }
}

fn api_origin(region: Region) -> String {
    format!("https://{}", region.api_host())
}

fn request_url(
    origin: &str,
    application_id: &str,
    request: &ApiRequest,
) -> Result<reqwest::Url, WgError> {
    let base = format!("{origin}/wows/{}/{}/", request.section, request.method);
    let params = iter::once(("application_id", application_id)).chain(
        request
            .params
            .iter()
            .map(|(name, value)| (*name, value.as_str())),
    );
    reqwest::Url::parse_with_params(&base, params)
        .map_err(|error| WgError::BadRequest(format!("invalid request address: {error}")))
}

fn game_version_request() -> ApiRequest {
    ApiRequest::new(
        "encyclopedia",
        "info",
        vec![("fields", "game_version".to_owned())],
    )
}

fn account_list_requests(names: &[String]) -> Vec<ApiRequest> {
    names
        .chunks(BATCH_SIZE)
        .map(|chunk| {
            ApiRequest::new(
                "account",
                "list",
                vec![
                    ("search", chunk.join(",")),
                    ("type", "exact".to_owned()),
                    ("limit", BATCH_SIZE.to_string()),
                    ("fields", "nickname,account_id".to_owned()),
                ],
            )
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Karma {
    Asked,
    Skipped,
}

fn account_info_requests(ids: &[u64], blocks: &[&str], karma: Karma) -> Vec<ApiRequest> {
    let prefixed: Vec<String> = blocks
        .iter()
        .map(|block| format!("statistics.{block}"))
        .collect();
    let prefixed: Vec<&str> = prefixed.iter().map(String::as_str).collect();
    ids.chunks(BATCH_SIZE)
        .map(|chunk| {
            ApiRequest::new(
                "account",
                "info",
                with_extra(
                    vec![
                        ("account_id", joined(chunk)),
                        ("fields", account_info_fields(&prefixed, karma)),
                    ],
                    blocks,
                    "statistics.",
                ),
            )
        })
        .collect()
}

fn ship_stats_request(account_id: u64, blocks: &[BlockRequest]) -> ApiRequest {
    let names: Vec<&str> = blocks.iter().map(|block| block.name).collect();
    ApiRequest::new(
        "ships",
        "stats",
        with_extra(
            vec![
                ("account_id", account_id.to_string()),
                ("fields", ship_stats_fields(blocks)),
            ],
            &names,
            "",
        ),
    )
}

pub(super) fn with_extra(
    params: Vec<(&'static str, String)>,
    blocks: &[&str],
    prefix: &str,
) -> Vec<(&'static str, String)> {
    let extra: Vec<String> = blocks
        .iter()
        .filter(|block| **block != BLOCK_RETURNED_UNASKED)
        .map(|block| format!("{prefix}{block}"))
        .collect();
    let extra = (!extra.is_empty()).then(|| ("extra", extra.join(",")));
    params.into_iter().chain(extra).collect()
}

fn clan_membership_requests(ids: &[u64]) -> Vec<ApiRequest> {
    ids.chunks(BATCH_SIZE)
        .map(|chunk| {
            ApiRequest::new(
                "clans",
                "accountinfo",
                vec![("account_id", joined(chunk)), ("extra", "clan".to_owned())],
            )
        })
        .collect()
}

fn encyclopedia_ships_request(page_no: u32) -> ApiRequest {
    ApiRequest::new(
        "encyclopedia",
        "ships",
        vec![
            ("fields", SHIP_FIELDS.to_owned()),
            ("limit", SHIPS_PAGE_SIZE.to_string()),
            ("page_no", page_no.to_string()),
        ],
    )
}

fn joined(ids: &[u64]) -> String {
    ids.iter().map(u64::to_string).collect::<Vec<_>>().join(",")
}

fn block_fields(prefix: &str, depth: Depth) -> impl Iterator<Item = String> {
    depth.fields().map(move |field| format!("{prefix}.{field}"))
}

fn account_info_fields(blocks: &[&str], karma: Karma) -> String {
    ["account_id", "hidden_profile", "created_at"]
        .into_iter()
        .chain((karma == Karma::Asked).then_some("karma"))
        .map(str::to_owned)
        .chain(
            blocks
                .iter()
                .flat_map(|block| block_fields(block, Depth::Totals)),
        )
        .collect::<Vec<_>>()
        .join(",")
}

fn ship_stats_fields(blocks: &[BlockRequest]) -> String {
    iter::once("ship_id".to_owned())
        .chain(
            blocks
                .iter()
                .flat_map(|block| block_fields(block.name, block.depth)),
        )
        .collect::<Vec<_>>()
        .join(",")
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub(super) struct Meta {
    page_total: Option<u32>,
    hidden: Option<Vec<u64>>,
}

impl Meta {
    pub(super) fn lists_hidden(&self, account_id: u64) -> bool {
        self.hidden
            .as_ref()
            .is_some_and(|hidden| hidden.contains(&account_id))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Payload {
    pub(super) meta: Meta,
    pub(super) data: Value,
}

#[derive(Deserialize)]
struct Envelope {
    status: String,
    meta: Option<Meta>,
    #[serde(default)]
    data: Value,
    error: Option<ApiErrorBody>,
}

#[derive(Deserialize)]
struct ApiErrorBody {
    code: Option<u16>,
    message: Option<String>,
}

pub(super) fn decode_envelope(body: &[u8]) -> Result<Payload, WgError> {
    let envelope: Envelope = serde_json::from_slice(body).map_err(not_an_envelope)?;
    match envelope.status.as_str() {
        "ok" => Ok(Payload {
            meta: envelope.meta.unwrap_or_default(),
            data: envelope.data,
        }),
        "error" => Err(envelope.error.map_or_else(
            || WgError::Decode("error response without details".to_owned()),
            api_error,
        )),
        other => Err(WgError::Decode(format!("unknown response status {other}"))),
    }
}

fn api_error(error: ApiErrorBody) -> WgError {
    let message = error.message.unwrap_or_default();
    match message.as_str() {
        "INVALID_APPLICATION_ID" | "APPLICATION_ID_NOT_SPECIFIED" => WgError::InvalidApplicationId,
        "APPLICATION_IS_BLOCKED" => WgError::ApplicationBlocked,
        "REQUEST_LIMIT_EXCEEDED" => WgError::RateLimited,
        _ => WgError::Api {
            code: error.code.unwrap_or_default(),
            message,
        },
    }
}

fn not_an_envelope(error: serde_json::Error) -> WgError {
    WgError::Unavailable(format!(
        "its answer was cut short or not in its usual form ({error})"
    ))
}

fn decode_failure(error: serde_json::Error) -> WgError {
    WgError::Decode(error.to_string())
}

pub(super) fn data_as<T: DeserializeOwned>(data: Value) -> Result<T, WgError> {
    serde_json::from_value(data).map_err(decode_failure)
}

#[derive(Deserialize)]
struct RawTotals {
    battles: Option<u64>,
    wins: Option<u64>,
    survived_battles: Option<u64>,
    damage_dealt: Option<u64>,
    frags: Option<u64>,
    xp: Option<u64>,
}

#[derive(Deserialize)]
struct RawDetails {
    planes_killed: Option<u64>,
    damage_scouting: Option<u64>,
    art_agro: Option<u64>,
    torpedo_agro: Option<u64>,
    ships_spotted: Option<u64>,
    capture_points: Option<u64>,
    dropped_capture_points: Option<u64>,
    main_battery: Option<RawShots>,
    torpedoes: Option<RawShots>,
    second_battery: Option<RawShots>,
    max_damage_dealt: Option<u64>,
    max_frags_battle: Option<u64>,
    max_xp: Option<u64>,
    max_planes_killed: Option<u64>,
}

#[derive(Clone, Copy, Default, Deserialize)]
struct RawShots {
    shots: Option<u64>,
    hits: Option<u64>,
}

impl From<RawShots> for Shots {
    fn from(raw: RawShots) -> Shots {
        Shots {
            fired: raw.shots.unwrap_or_default(),
            hit: raw.hits.unwrap_or_default(),
        }
    }
}

impl RawDetails {
    fn details(&self) -> Option<Details> {
        let planes = self.planes_killed?;
        Some(Details {
            planes,
            spotting: self.damage_scouting.unwrap_or_default(),
            potential: self.art_agro.unwrap_or_default() + self.torpedo_agro.unwrap_or_default(),
            ships_spotted: self.ships_spotted.unwrap_or_default(),
            capture: self.capture_points.unwrap_or_default(),
            defence: self.dropped_capture_points.unwrap_or_default(),
            main_battery: self.main_battery.unwrap_or_default().into(),
            torpedoes: self.torpedoes.unwrap_or_default().into(),
            secondaries: self.second_battery.unwrap_or_default().into(),
            bests: self.max_damage_dealt.map(|damage| Bests {
                damage,
                frags: self.max_frags_battle.unwrap_or_default(),
                xp: self.max_xp.unwrap_or_default(),
                planes: self.max_planes_killed.unwrap_or_default(),
            }),
        })
    }
}

static ODD_DETAILS_LOGGED: Once = Once::new();

pub(super) fn totals_in(block: &Value) -> Result<Totals, serde_json::Error> {
    let basics = RawTotals::deserialize(block)?;
    let details = RawDetails::deserialize(block)
        .inspect_err(|error| {
            ODD_DETAILS_LOGGED.call_once(|| {
                log::warn!("Wargaming sent detailed statistics in an unexpected form: {error}")
            });
        })
        .ok()
        .and_then(|raw| raw.details());
    Ok(Totals {
        battles: basics.battles.unwrap_or_default(),
        wins: basics.wins.unwrap_or_default(),
        survived: basics.survived_battles.unwrap_or_default(),
        damage: basics.damage_dealt.unwrap_or_default(),
        frags: basics.frags.unwrap_or_default(),
        xp: basics.xp.unwrap_or_default(),
        details,
    })
}

#[derive(Deserialize)]
struct RawListedAccount {
    nickname: String,
    account_id: u64,
}

#[derive(Deserialize)]
struct RawAccount {
    hidden_profile: Option<bool>,
    created_at: Option<i64>,
    karma: Option<i64>,
    statistics: Option<HashMap<String, Value>>,
}

#[derive(Deserialize)]
struct RawShipStats {
    ship_id: u64,
    #[serde(flatten)]
    blocks: HashMap<String, Value>,
}

fn stat_blocks(raw: HashMap<String, Value>) -> StatBlocks {
    raw.into_iter()
        .filter(|(_, value)| value.is_object())
        .filter_map(|(name, value)| totals_in(&value).ok().map(|totals| (name, totals)))
        .collect()
}

#[derive(Deserialize)]
struct RawClanMembership {
    clan: Option<RawClan>,
}

#[derive(Deserialize)]
struct RawClan {
    clan_id: Option<u64>,
    tag: Option<String>,
}

#[derive(Deserialize)]
struct RawShip {
    name: String,
    tier: u8,
    #[serde(rename = "type")]
    class: Option<String>,
    nation: Option<String>,
    is_premium: Option<bool>,
    is_special: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShipsPage {
    ships: Vec<Ship>,
    page_total: u32,
}

fn parse_account_ids(payload: Payload) -> Result<HashMap<String, u64>, WgError> {
    let listed: Option<Vec<RawListedAccount>> = data_as(payload.data)?;
    Ok(listed
        .unwrap_or_default()
        .into_iter()
        .map(|account| (account.nickname, account.account_id))
        .collect())
}

fn parse_accounts(payload: Payload) -> Result<HashMap<u64, AccountRecord>, WgError> {
    let entries: Option<HashMap<u64, Option<RawAccount>>> = data_as(payload.data)?;
    Ok(entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(account_id, raw)| {
            raw.map(|raw| {
                let listed_hidden = payload.meta.lists_hidden(account_id);
                (account_id, account_record(account_id, raw, listed_hidden))
            })
        })
        .collect())
}

fn account_record(account_id: u64, raw: RawAccount, listed_hidden: bool) -> AccountRecord {
    AccountRecord {
        account_id,
        hidden: raw.hidden_profile.unwrap_or_default() || listed_hidden,
        created_at: raw.created_at,
        karma: raw.karma,
        blocks: stat_blocks(raw.statistics.unwrap_or_default()),
    }
}

fn parse_ship_stats(payload: Payload, account_id: u64) -> Result<Vec<ShipRecord>, WgError> {
    if payload.meta.lists_hidden(account_id) {
        return Ok(Vec::new());
    }
    let entries: Option<HashMap<u64, Option<Vec<RawShipStats>>>> = data_as(payload.data)?;
    let ships = entries
        .unwrap_or_default()
        .into_iter()
        .find_map(|(id, ships)| (id == account_id).then_some(ships))
        .flatten()
        .ok_or_else(|| {
            WgError::Incomplete(format!("no ship statistics for account {account_id}"))
        })?;
    Ok(ships.into_iter().map(ship_record).collect())
}

fn ship_record(raw: RawShipStats) -> ShipRecord {
    ShipRecord {
        ship_id: raw.ship_id,
        blocks: stat_blocks(raw.blocks),
    }
}

fn parse_clan_badges(payload: Payload) -> Result<HashMap<u64, ClanBadge>, WgError> {
    let entries: Option<HashMap<u64, Option<RawClanMembership>>> = data_as(payload.data)?;
    Ok(entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(account_id, membership)| {
            let clan = membership?.clan?;
            let (id, tag) = (clan.clan_id?, clan.tag?);
            (!tag.is_empty()).then_some((account_id, ClanBadge { id, tag }))
        })
        .collect())
}

fn parse_ships_page(payload: Payload) -> Result<ShipsPage, WgError> {
    let page_total = payload.meta.page_total.unwrap_or(1);
    if page_total > MAX_SHIPS_PAGES {
        return Err(WgError::Decode(format!(
            "the ship list claims {page_total} pages"
        )));
    }
    let entries: Option<HashMap<u64, Option<RawShip>>> = data_as(payload.data)?;
    let ships = entries
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(ship_id, raw)| raw.map(|raw| ship(ship_id, raw)));
    Ok(ShipsPage {
        ships: sorted_by_id(ships),
        page_total,
    })
}

fn ship(ship_id: u64, raw: RawShip) -> Ship {
    Ship {
        id: ship_id,
        name: raw.name,
        tier: raw.tier,
        class: ShipClass::from_api(raw.class.as_deref().unwrap_or_default()),
        nation: raw.nation.unwrap_or_default(),
        is_premium: raw.is_premium.unwrap_or_default(),
        is_special: raw.is_special.unwrap_or_default(),
    }
}

fn sorted_by_id(ships: impl Iterator<Item = Ship>) -> Vec<Ship> {
    ships
        .map(|ship| (ship.id, ship))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::io::{self, BufRead, BufReader, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;
    use crate::model::{Bests, Shots, StatMode};
    use crate::modes::splits;

    const APPLICATION_ID: &str = "test-application-id";
    const ACCOUNT_LIST: &str = include_str!("fixtures/account_list.json");
    const ACCOUNT_INFO: &str = include_str!("fixtures/account_info.json");
    const SHIPS_STATS: &str = include_str!("fixtures/ships_stats.json");
    const CLANS_ACCOUNTINFO: &str = include_str!("fixtures/clans_accountinfo.json");
    const ENCYCLOPEDIA_SHIPS: &str = include_str!("fixtures/encyclopedia_ships.json");

    fn payload(body: &str) -> Payload {
        decode_envelope(body.as_bytes()).expect("an ok envelope")
    }

    fn error_body(code: u16, message: &str) -> String {
        format!(
            r#"{{"status":"error","error":{{"field":null,"message":"{message}","code":{code},"value":null}}}}"#
        )
    }

    fn param<'a>(request: &'a ApiRequest, name: &str) -> Option<&'a str> {
        request
            .params
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.as_str())
    }

    fn query(url: &reqwest::Url) -> HashMap<String, String> {
        url.query_pairs().into_owned().collect()
    }

    fn nicknames(count: usize) -> Vec<String> {
        (0..count)
            .map(|index| format!("Deckhand_{index:03}"))
            .collect()
    }

    fn account_ids(count: u64) -> Vec<u64> {
        (0..count).map(|index| 500_300_000 + index).collect()
    }

    fn client(application_id: &str) -> WgClient {
        WgClient::new(
            reqwest::Client::new(),
            Region::Eu,
            application_id.to_owned(),
        )
    }

    const RANDOM_BLOCKS: [&str; 4] = ["pvp", "pvp_solo", "pvp_div2", "pvp_div3"];

    fn basic(names: &[&'static str]) -> Vec<BlockRequest> {
        names
            .iter()
            .map(|name| BlockRequest {
                name,
                depth: Depth::Totals,
            })
            .collect()
    }

    fn blocks(entries: &[(&str, Totals)]) -> StatBlocks {
        entries
            .iter()
            .map(|(name, totals)| ((*name).to_owned(), *totals))
            .collect()
    }

    fn totals(battles: u64, wins: u64, survived: u64, damage: u64, frags: u64, xp: u64) -> Totals {
        Totals {
            battles,
            wins,
            survived,
            damage,
            frags,
            xp,
            details: None,
        }
    }

    #[test]
    fn ok_envelope_carries_meta_and_data() {
        let decoded = payload(ENCYCLOPEDIA_SHIPS);
        assert_eq!(decoded.meta.page_total, Some(3));
        assert_eq!(decoded.meta.hidden, None);
        assert!(decoded.data.is_object());
    }

    #[test]
    fn application_id_errors_map_to_invalid_application_id() {
        for (code, message) in [
            (407, "INVALID_APPLICATION_ID"),
            (402, "APPLICATION_ID_NOT_SPECIFIED"),
        ] {
            assert_eq!(
                decode_envelope(error_body(code, message).as_bytes()),
                Err(WgError::InvalidApplicationId)
            );
        }
    }

    #[test]
    fn a_blocked_application_maps_to_application_blocked() {
        assert_eq!(
            decode_envelope(error_body(407, "APPLICATION_IS_BLOCKED").as_bytes()),
            Err(WgError::ApplicationBlocked)
        );
    }

    #[test]
    fn request_limit_maps_to_rate_limited() {
        assert_eq!(
            decode_envelope(error_body(407, "REQUEST_LIMIT_EXCEEDED").as_bytes()),
            Err(WgError::RateLimited)
        );
    }

    #[test]
    fn other_api_errors_keep_their_code_and_message() {
        assert_eq!(
            decode_envelope(error_body(407, "INVALID_SEARCH").as_bytes()),
            Err(WgError::Api {
                code: 407,
                message: "INVALID_SEARCH".to_owned(),
            })
        );
    }

    #[test]
    fn answers_that_are_not_an_envelope_are_unavailable_and_worth_asking_again() {
        for body in [
            "",
            "not json",
            "<!DOCTYPE html><html><body>Maintenance</body></html>",
            r#"{"status":"ok","meta":{"count":1},"data":{"7":{"hidden_pro"#,
            r#"{"data":{}}"#,
            "[]",
        ] {
            let error = decode_envelope(body.as_bytes()).unwrap_err();
            assert!(matches!(error, WgError::Unavailable(_)), "{body}");
            assert!(is_transient(&error), "{body}");
        }
    }

    #[test]
    fn envelopes_with_an_unknown_status_map_to_decode() {
        for body in [r#"{"status":"pending","data":{}}"#, r#"{"status":"error"}"#] {
            let error = decode_envelope(body.as_bytes()).unwrap_err();
            assert!(matches!(error, WgError::Decode(_)), "{body}");
            assert!(!is_transient(&error), "{body}");
        }
    }

    #[test]
    fn unexpected_data_shapes_map_to_decode() {
        let wrong_account = payload(
            r#"{"status":"ok","meta":{"count":1},"data":{"7":{"hidden_profile":"sometimes"}}}"#,
        );
        assert!(matches!(
            parse_accounts(wrong_account),
            Err(WgError::Decode(_))
        ));
        let wrong_list = payload(r#"{"status":"ok","data":{"nickname":1}}"#);
        let error = parse_account_ids(wrong_list).unwrap_err();
        assert!(matches!(error, WgError::Decode(_)));
        assert!(!is_transient(&error));
    }

    #[test]
    fn account_ids_keep_the_nickname_exactly_as_returned() {
        let ids = parse_account_ids(payload(ACCOUNT_LIST)).expect("account ids");
        assert_eq!(ids.len(), 3);
        assert_eq!(ids.get("Harbor_Pilot"), Some(&500_100_001));
        assert_eq!(ids.get("TideWatcher_77"), Some(&500_100_003));
        assert!(!ids.contains_key("harbor_pilot"));
    }

    #[test]
    fn empty_account_search_yields_no_ids() {
        let none = payload(r#"{"status":"ok","meta":{"count":0},"data":[]}"#);
        assert_eq!(parse_account_ids(none), Ok(HashMap::new()));
    }

    #[test]
    fn accounts_map_visible_hidden_and_missing_players() {
        let accounts = parse_accounts(payload(ACCOUNT_INFO)).expect("accounts");
        assert_eq!(accounts.len(), 3);
        assert_eq!(
            accounts[&500_100_001],
            AccountRecord {
                account_id: 500_100_001,
                hidden: false,
                created_at: Some(1_420_070_400),
                karma: None,
                blocks: blocks(&[
                    (
                        "pvp",
                        totals(4210, 2315, 1580, 194_502_300, 4630, 5_262_500)
                    ),
                    (
                        "pvp_solo",
                        totals(3100, 1674, 1120, 140_120_400, 3350, 3_844_000)
                    ),
                    (
                        "pvp_div2",
                        totals(800, 462, 330, 39_200_000, 920, 1_020_000)
                    ),
                    ("pvp_div3", totals(310, 179, 130, 15_181_900, 360, 398_500)),
                ]),
            }
        );
        assert_eq!(
            accounts[&500_100_002],
            AccountRecord {
                account_id: 500_100_002,
                hidden: true,
                created_at: Some(1_451_606_400),
                karma: None,
                blocks: StatBlocks::default(),
            }
        );
        assert_eq!(
            accounts[&500_100_003].blocks,
            blocks(&[("pvp", totals(12, 5, 3, 301_200, 6, 9800))])
        );
        assert!(!accounts.contains_key(&500_100_004));
    }

    #[test]
    fn ship_stats_map_every_ship_with_optional_solo_and_division_totals() {
        let records = parse_ship_stats(payload(SHIPS_STATS), 500_100_001).expect("ship stats");
        assert_eq!(records.len(), 3);
        assert_eq!(
            records[0],
            ShipRecord {
                ship_id: 4_181_604_176,
                blocks: blocks(&[
                    ("pvp", totals(310, 182, 121, 30_380_000, 372, 527_000)),
                    ("pvp_solo", totals(240, 137, 90, 23_280_000, 281, 400_800)),
                    ("pvp_div2", totals(50, 32, 22, 5_100_000, 65, 90_000)),
                    ("pvp_div3", totals(20, 13, 9, 2_000_000, 26, 36_200)),
                ]),
            }
        );
        assert!(records[1].blocks.get("pvp_solo").is_none());
        assert!(records[2].blocks.get("pvp_solo").is_none());
        assert!(records[1].blocks.get("pvp_div2").is_none());
        assert!(records[2].blocks.get("pvp_div3").is_none());
        assert_eq!(
            records[2].blocks.get("pvp"),
            Some(totals(7, 4, 2, 361_000, 5, 8400))
        );
    }

    #[test]
    fn hidden_ship_stats_yield_no_records() {
        let hidden = payload(
            r#"{"status":"ok","meta":{"count":1,"hidden":[500100002]},"data":{"500100002":null}}"#,
        );
        assert_eq!(parse_ship_stats(hidden, 500_100_002), Ok(Vec::new()));
    }

    #[test]
    fn missing_ship_stats_for_a_visible_account_are_incomplete_and_worth_asking_again() {
        let null = payload(
            r#"{"status":"ok","meta":{"count":1,"hidden":null},"data":{"500100009":null}}"#,
        );
        let absent = payload(r#"{"status":"ok","meta":{"count":0},"data":null}"#);
        for outcome in [
            parse_ship_stats(null, 500_100_009),
            parse_ship_stats(absent, 500_100_009),
        ] {
            let error = outcome.unwrap_err();
            assert!(matches!(error, WgError::Incomplete(_)));
            assert!(is_transient(&error));
        }
    }

    #[test]
    fn an_empty_ship_list_for_a_visible_account_is_a_complete_answer() {
        let empty = payload(r#"{"status":"ok","meta":{"count":1},"data":{"500100009":[]}}"#);
        assert_eq!(parse_ship_stats(empty, 500_100_009), Ok(Vec::new()));
    }

    fn badge(id: u64, tag: &str) -> ClanBadge {
        ClanBadge {
            id,
            tag: tag.to_owned(),
        }
    }

    #[test]
    fn clan_badges_cover_only_players_in_a_clan() {
        let badges = parse_clan_badges(payload(CLANS_ACCOUNTINFO)).expect("clan tags");
        assert_eq!(
            badges,
            HashMap::from([
                (500_100_001, badge(500_200_001, "GULL")),
                (500_100_003, badge(500_200_002, "-NF-")),
            ])
        );
    }

    #[test]
    fn ships_page_refuses_an_implausible_page_total() {
        let body = ENCYCLOPEDIA_SHIPS.replace("\"page_total\": 3", "\"page_total\": 5000");
        assert!(matches!(
            parse_ships_page(payload(&body)),
            Err(WgError::Decode(_))
        ));
    }

    #[test]
    fn ships_page_maps_types_and_reports_the_page_total() {
        let page = parse_ships_page(payload(ENCYCLOPEDIA_SHIPS)).expect("ships page");
        assert_eq!(page.page_total, 3);
        let ids: Vec<u64> = page.ships.iter().map(|ship| ship.id).collect();
        assert_eq!(
            ids,
            vec![
                3_340_678_960,
                3_751_704_560,
                3_762_206_416,
                4_074_649_552,
                4_181_604_176
            ]
        );
        let classes: Vec<ShipClass> = page.ships.iter().map(|ship| ship.class).collect();
        assert_eq!(
            classes,
            vec![
                ShipClass::Unknown,
                ShipClass::Battleship,
                ShipClass::Submarine,
                ShipClass::AirCarrier,
                ShipClass::Destroyer
            ]
        );
        assert_eq!(
            page.ships[1],
            Ship {
                id: 3_751_704_560,
                name: "Bastion".to_owned(),
                tier: 8,
                class: ShipClass::Battleship,
                nation: "uk".to_owned(),
                is_premium: true,
                is_special: false,
            }
        );
        assert!(page.ships[3].is_special);
    }

    #[test]
    fn two_hundred_thirty_names_make_three_exact_searches() {
        let requests = account_list_requests(&nicknames(230));
        let batch_sizes: Vec<usize> = requests
            .iter()
            .map(|request| param(request, "search").map_or(0, |search| search.split(',').count()))
            .collect();
        assert_eq!(batch_sizes, vec![100, 100, 30]);
        assert!(
            requests
                .iter()
                .all(|request| param(request, "type") == Some("exact"))
        );
        assert!(
            param(&requests[1], "search")
                .is_some_and(|search| search.starts_with("Deckhand_100,Deckhand_101"))
        );
    }

    #[test]
    fn request_url_targets_region_section_and_method() {
        let requests = account_list_requests(&nicknames(230));
        let url = request_url(&api_origin(Region::Na), APPLICATION_ID, &requests[2]).expect("url");
        assert_eq!(url.scheme(), "https");
        assert_eq!(url.host_str(), Some("api.worldofwarships.com"));
        assert_eq!(url.path(), "/wows/account/list/");
        let pairs = query(&url);
        assert_eq!(pairs["application_id"], APPLICATION_ID);
        assert_eq!(pairs["type"], "exact");
        assert_eq!(pairs["limit"], "100");
        assert_eq!(pairs["search"].split(',').count(), 30);
    }

    #[test]
    fn account_and_clan_lookups_batch_ids_by_one_hundred() {
        let ids = account_ids(230);
        let info = account_info_requests(&ids, &RANDOM_BLOCKS, Karma::Asked);
        let clans = clan_membership_requests(&ids);
        for requests in [&info, &clans] {
            let batch_sizes: Vec<usize> = requests
                .iter()
                .map(|request| param(request, "account_id").map_or(0, |ids| ids.split(',').count()))
                .collect();
            assert_eq!(batch_sizes, vec![100, 100, 30]);
        }
        assert_eq!(
            param(&info[0], "extra"),
            Some("statistics.pvp_solo,statistics.pvp_div2,statistics.pvp_div3")
        );
        let fields: Vec<&str> =
            param(&info[0], "fields").map_or(Vec::new(), |fields| fields.split(',').collect());
        assert!(fields.contains(&"hidden_profile"));
        assert!(fields.contains(&"statistics.pvp.survived_battles"));
        assert!(fields.contains(&"statistics.pvp_solo.damage_dealt"));
        assert!(fields.contains(&"statistics.pvp_div2.wins"));
        assert!(fields.contains(&"statistics.pvp_div3.xp"));
        assert!(fields.contains(&"karma"));
        assert_eq!(fields.len(), 28);
        assert_eq!(param(&clans[0], "extra"), Some("clan"));
        let url = request_url(&api_origin(Region::Asia), APPLICATION_ID, &clans[0]).expect("url");
        assert_eq!(url.host_str(), Some("api.worldofwarships.asia"));
        assert_eq!(url.path(), "/wows/clans/accountinfo/");
    }

    #[test]
    fn empty_inputs_need_no_requests() {
        assert!(account_list_requests(&[]).is_empty());
        assert!(account_info_requests(&[], &RANDOM_BLOCKS, Karma::Asked).is_empty());
        assert!(clan_membership_requests(&[]).is_empty());
    }

    #[test]
    fn ship_stats_request_asks_for_every_ship_of_one_account() {
        let request = ship_stats_request(500_100_001, &basic(&RANDOM_BLOCKS));
        let url = request_url(&api_origin(Region::Eu), APPLICATION_ID, &request).expect("url");
        assert_eq!(url.host_str(), Some("api.worldofwarships.eu"));
        assert_eq!(url.path(), "/wows/ships/stats/");
        let pairs = query(&url);
        assert_eq!(pairs["account_id"], "500100001");
        assert_eq!(pairs["extra"], "pvp_solo,pvp_div2,pvp_div3");
        assert!(!pairs.contains_key("ship_id"));
        assert!(pairs["fields"].starts_with("ship_id,pvp.battles"));
        assert!(pairs["fields"].contains("pvp_solo.xp"));
        assert!(pairs["fields"].contains("pvp_div2.frags"));
        assert!(pairs["fields"].contains("pvp_div3.xp"));
    }

    #[test]
    fn every_mode_asks_for_its_details_within_the_hundred_fields_wargaming_accepts() {
        for mode in [
            StatMode::Random,
            StatMode::Ranked,
            StatMode::Coop,
            StatMode::Operations,
            StatMode::Clan,
        ] {
            let request = ship_stats_request(1, &splits(mode).ship_request());
            let fields = param(&request, "fields").unwrap_or_default();
            let count = fields.split(',').count();
            assert!(count <= 100, "{mode:?} asks for {count}");
        }
        let ranked = ship_stats_request(1, &splits(StatMode::Ranked).ship_request());
        let ranked_fields = param(&ranked, "fields").unwrap_or_default();
        assert!(ranked_fields.contains("rank_solo.damage_scouting"));
        assert!(!ranked_fields.contains("capture_points"));
    }

    #[test]
    fn a_detailed_block_reads_every_figure_and_adds_both_kinds_of_potential_damage() {
        let body = r#"{"status":"ok","meta":{"count":1},"data":{"7":[{"ship_id":9,"pvp":{
            "battles":2,"wins":1,"survived_battles":1,"damage_dealt":150000,"frags":3,"xp":2400,
            "planes_killed":11,"damage_scouting":40000,"art_agro":900000,"torpedo_agro":100000,
            "ships_spotted":5,"capture_points":80,"dropped_capture_points":20,
            "main_battery":{"shots":300,"hits":90},"torpedoes":{"shots":10,"hits":1},
            "second_battery":{"shots":40,"hits":8},
            "max_damage_dealt":100000,"max_frags_battle":2,"max_xp":1500,"max_planes_killed":8}}]}}"#;
        let records = parse_ship_stats(payload(body), 7).expect("ship stats");
        assert_eq!(
            records[0]
                .blocks
                .get("pvp")
                .and_then(|totals| totals.details),
            Some(Details {
                planes: 11,
                spotting: 40_000,
                potential: 1_000_000,
                ships_spotted: 5,
                capture: 80,
                defence: 20,
                main_battery: Shots {
                    fired: 300,
                    hit: 90
                },
                torpedoes: Shots { fired: 10, hit: 1 },
                secondaries: Shots { fired: 40, hit: 8 },
                bests: Some(Bests {
                    damage: 100_000,
                    frags: 2,
                    xp: 1_500,
                    planes: 8,
                }),
            })
        );
    }

    #[tokio::test]
    async fn accounts_still_load_once_wargaming_removes_the_karma_field() {
        let refusal = error_body(407, "INVALID_FIELDS");
        let server = Loopback::serving(vec![
            json_answer(&refusal),
            json_answer(ACCOUNT_INFO),
            json_answer(ACCOUNT_INFO),
        ]);
        let client = server.client();
        for _ in 0..2 {
            let accounts = client.accounts(&[500_100_001], &["pvp"]).await;
            assert!(accounts.is_ok_and(|found| found.contains_key(&500_100_001)));
        }
        assert_eq!(server.connections(), 3);
    }

    #[test]
    fn mode_blocks_other_than_random_totals_are_asked_for_as_extras() {
        let coop = ["pve", "pve_solo", "pvp"];
        let info = account_info_requests(&account_ids(2), &coop, Karma::Asked);
        assert_eq!(
            param(&info[0], "extra"),
            Some("statistics.pve,statistics.pve_solo")
        );
        let fields = param(&info[0], "fields").unwrap_or_default();
        assert!(fields.contains("statistics.pve.damage_dealt"));
        assert!(fields.contains("statistics.pvp.battles"));
        let ships = ship_stats_request(500_100_001, &basic(&coop));
        assert_eq!(param(&ships, "extra"), Some("pve,pve_solo"));
        assert!(param(&ships, "fields").is_some_and(|fields| fields.contains("pve_solo.frags")));
        let random_only = ship_stats_request(500_100_001, &basic(&["pvp"]));
        assert_eq!(param(&random_only, "extra"), None);
    }

    #[test]
    fn any_returned_block_is_read_and_non_totals_are_skipped() {
        let body = r#"{"status":"ok","meta":{"count":1},"data":{"7":{"hidden_profile":false,"created_at":1,"statistics":{"pve":{"battles":3,"wins":2},"pve_div2":null,"battles":12}}}}"#;
        let accounts = parse_accounts(payload(body)).expect("accounts");
        assert_eq!(
            accounts[&7].blocks,
            blocks(&[("pve", totals(3, 2, 0, 0, 0, 0))])
        );
        assert!(accounts[&7].shares_statistics());
    }

    #[test]
    fn encyclopedia_requests_page_ships_and_read_the_game_version() {
        let page = encyclopedia_ships_request(4);
        assert_eq!(param(&page, "page_no"), Some("4"));
        assert_eq!(param(&page, "limit"), Some("100"));
        assert_eq!(param(&page, "fields"), Some(SHIP_FIELDS));
        let info = request_url(
            &api_origin(Region::Eu),
            APPLICATION_ID,
            &game_version_request(),
        )
        .expect("url");
        assert_eq!(info.path(), "/wows/encyclopedia/info/");
        assert_eq!(query(&info)["fields"], "game_version");
    }

    async fn retry_once<T, F, Fut>(delay: Duration, attempt: F) -> Result<T, WgError>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<T, WgError>>,
    {
        retry_while(&[delay], is_transient, |_, _| {}, attempt).await
    }

    fn transient_errors() -> Vec<WgError> {
        vec![
            WgError::RateLimited,
            WgError::Unavailable("Wargaming answered with HTTP status 503".to_owned()),
            WgError::TimedOut,
            WgError::Network("connection reset".to_owned()),
            WgError::Api {
                code: 504,
                message: "SOURCE_NOT_AVAILABLE".to_owned(),
            },
            WgError::Incomplete("no ship statistics for account 7".to_owned()),
        ]
    }

    fn permanent_errors() -> Vec<WgError> {
        vec![
            WgError::InvalidApplicationId,
            WgError::ApplicationBlocked,
            WgError::Api {
                code: 407,
                message: "INVALID_SEARCH".to_owned(),
            },
            WgError::Decode("missing data".to_owned()),
            WgError::BadRequest("Wargaming answered with HTTP status 404".to_owned()),
        ]
    }

    #[test]
    fn only_failures_that_may_clear_up_are_transient() {
        assert!(transient_errors().iter().all(is_transient));
        assert!(!permanent_errors().iter().any(is_transient));
    }

    #[tokio::test]
    async fn a_transient_failure_is_tried_again_after_the_delay() {
        for error in transient_errors() {
            let delay = Duration::from_millis(2);
            let attempts = Cell::new(0);
            let started = Instant::now();
            let outcome = retry_once(delay, || {
                attempts.set(attempts.get() + 1);
                let attempt = attempts.get();
                let error = error.clone();
                async move {
                    if attempt == 1 {
                        Err(error)
                    } else {
                        Ok(attempt)
                    }
                }
            })
            .await;
            assert_eq!(outcome, Ok(2), "{error}");
            assert!(started.elapsed() >= delay, "{error}");
        }
    }

    #[tokio::test]
    async fn a_persistent_transient_failure_surfaces_once_the_delays_run_out() {
        let attempts = Cell::new(0);
        let outcome: Result<(), WgError> = retry_once(Duration::from_millis(1), || {
            attempts.set(attempts.get() + 1);
            async { Err(WgError::RateLimited) }
        })
        .await;
        assert_eq!(outcome, Err(WgError::RateLimited));
        assert_eq!(attempts.get(), 2);
    }

    #[tokio::test]
    async fn a_permanent_failure_is_not_tried_again() {
        for error in permanent_errors() {
            let attempts = Cell::new(0);
            let outcome: Result<(), WgError> = retry_once(Duration::from_millis(1), || {
                attempts.set(attempts.get() + 1);
                let error = error.clone();
                async move { Err(error) }
            })
            .await;
            assert_eq!(outcome, Err(error.clone()));
            assert_eq!(attempts.get(), 1, "{error}");
        }
    }

    #[tokio::test]
    async fn each_delay_buys_one_more_attempt_and_is_reported() {
        let attempts = Cell::new(0);
        let reported = RefCell::new(Vec::new());
        let delays = [Duration::from_millis(1), Duration::from_millis(2)];
        let outcome: Result<(), WgError> = retry_while(
            &delays,
            is_transient,
            |error, delay| reported.borrow_mut().push((error.clone(), delay)),
            || {
                attempts.set(attempts.get() + 1);
                async { Err(WgError::TimedOut) }
            },
        )
        .await;
        assert_eq!(outcome, Err(WgError::TimedOut));
        assert_eq!(attempts.get(), 3);
        assert_eq!(
            reported.into_inner(),
            vec![
                (WgError::TimedOut, delays[0]),
                (WgError::TimedOut, delays[1])
            ]
        );
    }

    #[test]
    fn http_statuses_map_by_whether_asking_again_can_help() {
        assert_eq!(
            status_failure(503),
            WgError::Unavailable("Wargaming answered with HTTP status 503".to_owned())
        );
        for status in [408, 429, 500, 502, 503, 504] {
            let error = status_failure(status);
            assert!(matches!(error, WgError::Unavailable(_)), "{status}");
            assert!(is_transient(&error), "{status}");
        }
        for status in [100, 300, 301, 302, 304, 400, 401, 403, 404, 410] {
            let error = status_failure(status);
            assert!(matches!(error, WgError::BadRequest(_)), "{status}");
            assert!(!is_transient(&error), "{status}");
        }
    }

    #[test]
    fn a_body_too_large_to_be_an_envelope_is_unavailable() {
        let error = body_failure(BodyError::TooLarge(MAX_RESPONSE_BYTES));
        assert!(matches!(error, WgError::Unavailable(_)));
    }

    #[test]
    fn a_request_that_cannot_be_built_is_a_bad_request() {
        let unbuildable = reqwest::Client::new()
            .get("not an address")
            .build()
            .unwrap_err();
        let error = transport_failure(unbuildable);
        assert!(matches!(error, WgError::BadRequest(_)));
        assert!(!is_transient(&error));
    }

    #[test]
    fn a_timeout_still_reads_as_a_network_failure() {
        assert_eq!(
            WgError::TimedOut.to_string(),
            "could not reach Wargaming: the request timed out"
        );
    }

    fn schedule(log: StartLog, arrival: Instant, count: usize) -> Vec<Instant> {
        (0..count)
            .fold((log, Vec::new()), |(log, starts), _| {
                let start = log.earliest_start(arrival);
                let starts = starts.into_iter().chain(iter::once(start)).collect();
                (log.with_start(start), starts)
            })
            .1
    }

    #[test]
    fn start_log_admits_eight_starts_per_rolling_second() {
        let origin = Instant::now();
        let starts = schedule(
            StartLog::new(MAX_STARTS_PER_WINDOW, RATE_WINDOW),
            origin,
            20,
        );
        assert!(starts[..8].iter().all(|start| *start == origin));
        assert!(
            starts[8..16]
                .iter()
                .all(|start| *start == origin + RATE_WINDOW)
        );
        assert!(
            starts[16..]
                .iter()
                .all(|start| *start == origin + RATE_WINDOW * 2)
        );
    }

    #[test]
    fn start_log_frees_capacity_once_the_window_rolls_past() {
        let origin = Instant::now();
        let busy = (0..MAX_STARTS_PER_WINDOW).fold(
            StartLog::new(MAX_STARTS_PER_WINDOW, RATE_WINDOW),
            |log, _| log.with_start(origin),
        );
        let midway = origin + Duration::from_millis(400);
        assert_eq!(busy.earliest_start(midway), origin + RATE_WINDOW);
        let later = origin + Duration::from_millis(1500);
        assert_eq!(busy.earliest_start(later), later);
        assert_eq!(busy.with_start(later).recent.len(), MAX_STARTS_PER_WINDOW);
    }

    fn sorted_instants(instants: Vec<Instant>) -> Vec<Instant> {
        let mut ordered = instants;
        ordered.sort();
        ordered
    }

    #[tokio::test]
    async fn limiter_holds_concurrent_callers_to_the_window() {
        let window = Duration::from_millis(100);
        let limiter = Arc::new(RateLimiter::new(2, window));
        let origin = Instant::now();
        let starts = futures::future::join_all((0..5).map(|_| {
            let limiter = Arc::clone(&limiter);
            async move {
                limiter.acquire().await;
                Instant::now()
            }
        }))
        .await;
        let ordered = sorted_instants(starts);
        assert!(
            ordered
                .windows(3)
                .all(|three| three[2] - three[0] >= window)
        );
        assert!(
            ordered
                .last()
                .is_some_and(|last| *last - origin >= window * 2)
        );
    }

    #[test]
    fn client_is_clone_send_and_sync() {
        fn assert_shareable<T: Clone + Send + Sync + 'static>() {}
        assert_shareable::<WgClient>();
    }

    #[test]
    fn client_futures_can_move_across_threads() {
        fn assert_send<T: Send>(_: T) {}
        let client = client(APPLICATION_ID);
        assert_send(client.verify_application_id());
        assert_send(client.account_ids(&[]));
        assert_send(client.accounts(&[], &RANDOM_BLOCKS));
        assert_send(client.ship_stats(1, &[]));
        assert_send(client.clan_badges(&[]));
        assert_send(client.ships_page(1));
    }

    #[test]
    fn clones_share_one_rate_limiter() {
        let original = client(APPLICATION_ID);
        let copy = original.clone();
        assert!(Arc::ptr_eq(&original.limiter, &copy.limiter));
        assert_eq!(copy.region(), Region::Eu);
    }

    #[tokio::test]
    async fn blank_application_id_is_rejected_without_a_request() {
        assert_eq!(
            client("   ").verify_application_id().await,
            Err(WgError::InvalidApplicationId)
        );
    }

    #[tokio::test]
    async fn empty_lookups_resolve_without_a_request() {
        let client = client(APPLICATION_ID);
        assert_eq!(client.account_ids(&[]).await, Ok(HashMap::new()));
        assert_eq!(
            client.accounts(&[], &RANDOM_BLOCKS).await,
            Ok(HashMap::new())
        );
        assert_eq!(client.clan_badges(&[]).await, Ok(HashMap::new()));
    }

    #[tokio::test]
    async fn a_hold_delays_the_next_start() {
        let limiter = RateLimiter::new(MAX_STARTS_PER_WINDOW, RATE_WINDOW);
        let pause = Duration::from_millis(30);
        let held_at = Instant::now();
        limiter.hold_for(pause);
        limiter.acquire().await;
        assert!(Instant::now() >= held_at + pause);
    }

    #[tokio::test]
    async fn a_hold_reaches_a_caller_already_waiting_for_the_window() {
        let limiter = RateLimiter::new(1, Duration::from_millis(20));
        let pause = Duration::from_millis(60);
        limiter.acquire().await;
        let (started, held_at) = futures::future::join(
            async {
                limiter.acquire().await;
                Instant::now()
            },
            async {
                tokio::time::sleep(Duration::from_millis(5)).await;
                let held_at = Instant::now();
                limiter.hold_for(pause);
                held_at
            },
        )
        .await;
        assert!(started >= held_at + pause);
    }

    #[test]
    fn a_shorter_hold_never_cuts_a_longer_one_short() {
        let limiter = RateLimiter::new(MAX_STARTS_PER_WINDOW, RATE_WINDOW);
        let held_at = Instant::now();
        limiter.hold_for(Duration::from_millis(60));
        limiter.hold_for(Duration::from_millis(10));
        assert!(limiter.held_until() >= held_at + Duration::from_millis(60));
    }

    fn listed_ship(id: u64) -> Ship {
        Ship {
            id,
            name: format!("Ship {id}"),
            tier: 10,
            class: ShipClass::Cruiser,
            nation: "usa".to_owned(),
            is_premium: false,
            is_special: false,
        }
    }

    fn ships_page(ids: &[u64], page_total: u32) -> ShipsPage {
        ShipsPage {
            ships: ids.iter().copied().map(listed_ship).collect(),
            page_total,
        }
    }

    fn sorted_pages(pages: Vec<u32>) -> Vec<u32> {
        let mut ordered = pages;
        ordered.sort_unstable();
        ordered
    }

    #[tokio::test]
    async fn every_ship_reads_each_page_once_and_sorts_by_id() {
        let pages = HashMap::from([
            (1, ships_page(&[5, 1], 3)),
            (2, ships_page(&[4], 3)),
            (3, ships_page(&[3, 2], 3)),
        ]);
        let asked = RefCell::new(Vec::new());
        let ships = every_ship(|page_no| {
            asked.borrow_mut().push(page_no);
            let page = pages.get(&page_no).cloned();
            async move { page.ok_or_else(|| WgError::Decode(format!("no page {page_no}"))) }
        })
        .await
        .expect("every ship");
        let ids: Vec<u64> = ships.iter().map(|ship| ship.id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4, 5]);
        assert_eq!(sorted_pages(asked.into_inner()), vec![1, 2, 3]);
    }

    #[tokio::test]
    async fn one_failed_page_fails_the_ship_list() {
        let outcome = every_ship(|page_no| async move {
            match page_no {
                1 => Ok(ships_page(&[1], 2)),
                _ => Err(WgError::TimedOut),
            }
        })
        .await;
        assert_eq!(outcome, Err(WgError::TimedOut));
    }

    enum Reply {
        Answer(String),
        HangUp,
        Silence,
    }

    fn http_answer(status_line: &str, content_type: &str, body: &str) -> Reply {
        Reply::Answer(format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ))
    }

    fn json_answer(body: &str) -> Reply {
        http_answer("200 OK", "application/json", body)
    }

    fn status_answer(status_line: &str) -> Reply {
        http_answer(status_line, "text/plain", "")
    }

    const GAME_VERSION_OK: &str =
        r#"{"status":"ok","meta":{"count":1},"data":{"game_version":"15.11"}}"#;

    struct Loopback {
        address: std::net::SocketAddr,
        connections: Arc<AtomicUsize>,
    }

    impl Loopback {
        fn serving(replies: Vec<Reply>) -> Loopback {
            let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener");
            let address = listener.local_addr().expect("loopback address");
            let connections = Arc::new(AtomicUsize::new(0));
            let counted = Arc::clone(&connections);
            std::thread::spawn(move || {
                for reply in replies {
                    let Ok((stream, _)) = listener.accept() else {
                        return;
                    };
                    counted.fetch_add(1, Ordering::SeqCst);
                    serve(stream, reply);
                }
            });
            Loopback {
                address,
                connections,
            }
        }

        fn origin(&self) -> String {
            format!("http://{}", self.address)
        }

        fn url(&self) -> reqwest::Url {
            reqwest::Url::parse(&format!("{}/wows/encyclopedia/info/", self.origin()))
                .expect("loopback url")
        }

        fn connections(&self) -> usize {
            self.connections.load(Ordering::SeqCst)
        }

        fn release_the_unused_reply(&self) {
            let _ = TcpStream::connect(self.address);
        }

        fn client(&self) -> WgClient {
            WgClient::with_origin(
                loopback_http(),
                Region::Eu,
                APPLICATION_ID.to_owned(),
                &self.origin(),
            )
        }
    }

    fn serve(stream: TcpStream, reply: Reply) {
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
            line.clear();
        }
        match reply {
            Reply::Answer(raw) => {
                let _ = reader.get_mut().write_all(raw.as_bytes());
            }
            Reply::HangUp => {}
            Reply::Silence => {
                let _ = io::copy(&mut reader, &mut io::sink());
            }
        }
    }

    fn loopback_http() -> reqwest::Client {
        reqwest::Client::builder()
            .no_proxy()
            .build()
            .expect("loopback http client")
    }

    async fn exchange_once(reply: Reply, timeout: Duration) -> Result<Payload, WgError> {
        let server = Loopback::serving(vec![reply]);
        exchange(loopback_http().get(server.url()).timeout(timeout)).await
    }

    const PATIENT: Duration = Duration::from_secs(5);

    #[tokio::test]
    async fn an_ok_envelope_over_the_wire_is_decoded() {
        let payload = exchange_once(json_answer(GAME_VERSION_OK), PATIENT)
            .await
            .expect("payload");
        assert_eq!(payload.data["game_version"], "15.11");
    }

    #[tokio::test]
    async fn server_trouble_over_the_wire_is_unavailable() {
        for status_line in [
            "503 Service Unavailable",
            "408 Request Timeout",
            "429 Too Many Requests",
        ] {
            let outcome = exchange_once(status_answer(status_line), PATIENT).await;
            assert!(
                matches!(outcome, Err(WgError::Unavailable(_))),
                "{status_line}"
            );
        }
    }

    #[tokio::test]
    async fn a_redirect_without_a_destination_is_a_bad_request() {
        let outcome = exchange_once(status_answer("302 Found"), PATIENT).await;
        assert!(matches!(outcome, Err(WgError::BadRequest(_))));
    }

    #[tokio::test]
    async fn a_redirect_that_never_settles_is_a_bad_request() {
        let hop = || {
            Reply::Answer(
                "HTTP/1.1 302 Found\r\nLocation: /again\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_owned(),
            )
        };
        let server = Loopback::serving((0..=10).map(|_| hop()).collect());
        let outcome = exchange(loopback_http().get(server.url()).timeout(PATIENT)).await;
        assert!(matches!(outcome, Err(WgError::BadRequest(_))));
    }

    #[tokio::test]
    async fn a_client_error_status_over_the_wire_is_a_bad_request() {
        let outcome = exchange_once(status_answer("404 Not Found"), PATIENT).await;
        assert!(matches!(outcome, Err(WgError::BadRequest(_))));
    }

    #[tokio::test]
    async fn a_maintenance_page_sent_as_ok_is_unavailable() {
        let page = http_answer(
            "200 OK",
            "text/html",
            "<html><body>Down for maintenance</body></html>",
        );
        let outcome = exchange_once(page, PATIENT).await;
        assert!(matches!(outcome, Err(WgError::Unavailable(_))));
    }

    #[tokio::test]
    async fn a_connection_dropped_before_the_answer_is_a_transient_network_failure() {
        let error = exchange_once(Reply::HangUp, PATIENT).await.unwrap_err();
        assert!(matches!(error, WgError::Network(_)), "{error:?}");
        assert!(is_transient(&error));
    }

    #[tokio::test]
    async fn a_body_cut_off_mid_transfer_is_a_transient_network_failure() {
        let cut_off = Reply::Answer(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 400\r\nConnection: close\r\n\r\n{\"status\":\"ok\",\"data\":{"
                .to_owned(),
        );
        let error = exchange_once(cut_off, PATIENT).await.unwrap_err();
        assert!(matches!(error, WgError::Network(_)), "{error:?}");
        assert!(is_transient(&error));
    }

    #[tokio::test]
    async fn an_answer_that_never_comes_times_out() {
        let outcome = exchange_once(Reply::Silence, Duration::from_millis(50)).await;
        assert_eq!(outcome.unwrap_err(), WgError::TimedOut);
    }

    #[test]
    fn every_attempt_waits_fifteen_seconds_for_a_slow_answer() {
        let url = request_url(
            &api_origin(Region::Eu),
            APPLICATION_ID,
            &game_version_request(),
        )
        .expect("url");
        let attempt = client(APPLICATION_ID)
            .single_attempt(url)
            .build()
            .expect("request");
        assert_eq!(attempt.timeout(), Some(&Duration::from_secs(15)));
    }

    #[tokio::test]
    async fn a_call_makes_exactly_one_attempt() {
        let server = Loopback::serving(vec![
            status_answer("503 Service Unavailable"),
            json_answer(GAME_VERSION_OK),
        ]);
        let outcome = server.client().call(&game_version_request()).await;
        assert!(matches!(outcome, Err(WgError::Unavailable(_))));
        assert_eq!(server.connections(), 1);
        server.release_the_unused_reply();
    }

    #[tokio::test]
    async fn a_request_limit_answer_holds_every_new_start_for_two_seconds() {
        let server = Loopback::serving(vec![json_answer(&error_body(
            407,
            "REQUEST_LIMIT_EXCEEDED",
        ))]);
        let client = server.client();
        let copy = client.clone();
        let asked_at = Instant::now();
        let outcome = client.call(&game_version_request()).await;
        assert!(matches!(outcome, Err(WgError::RateLimited)));
        let held_until = copy.limiter.held_until();
        assert!(held_until >= asked_at + REQUEST_LIMIT_HOLD);
        assert!(held_until <= Instant::now() + REQUEST_LIMIT_HOLD);
        assert_eq!(REQUEST_LIMIT_HOLD, Duration::from_secs(2));
    }

    #[tokio::test]
    async fn other_failures_leave_the_limiter_free() {
        let server = Loopback::serving(vec![status_answer("503 Service Unavailable")]);
        let client = server.client();
        let outcome = client.call(&game_version_request()).await;
        assert!(matches!(outcome, Err(WgError::Unavailable(_))));
        assert!(client.limiter.held_until() <= Instant::now());
    }

    const VERIFY_DELAYS: [Duration; 1] = [Duration::from_millis(1)];

    #[tokio::test]
    async fn the_application_id_check_asks_once_more_after_a_transient_failure() {
        let server = Loopback::serving(vec![
            status_answer("503 Service Unavailable"),
            json_answer(GAME_VERSION_OK),
        ]);
        let outcome = server
            .client()
            .verify_application_id_after(&VERIFY_DELAYS)
            .await;
        assert_eq!(outcome, Ok(()));
        assert_eq!(server.connections(), 2);
    }

    #[tokio::test]
    async fn the_application_id_check_asks_again_only_once() {
        let server = Loopback::serving(vec![
            status_answer("503 Service Unavailable"),
            status_answer("503 Service Unavailable"),
            json_answer(GAME_VERSION_OK),
        ]);
        let outcome = server
            .client()
            .verify_application_id_after(&VERIFY_DELAYS)
            .await;
        assert!(matches!(outcome, Err(WgError::Unavailable(_))));
        assert_eq!(server.connections(), 2);
        server.release_the_unused_reply();
    }

    #[tokio::test]
    async fn the_application_id_check_does_not_ask_again_about_a_rejected_id() {
        let server = Loopback::serving(vec![json_answer(&error_body(
            407,
            "INVALID_APPLICATION_ID",
        ))]);
        let outcome = server
            .client()
            .verify_application_id_after(&VERIFY_DELAYS)
            .await;
        assert_eq!(outcome, Err(WgError::InvalidApplicationId));
        assert_eq!(server.connections(), 1);
    }

    #[test]
    fn the_application_id_check_waits_about_a_second_before_asking_again() {
        assert_eq!(VERIFY_RETRY_DELAYS, [Duration::from_secs(1)]);
    }
}
