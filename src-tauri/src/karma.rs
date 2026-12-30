use std::collections::HashMap;
use std::time::Duration;

use serde::Deserialize;

use crate::body::read_limited;
use crate::model::Region;

pub const COMMUNITY_KARMA_COLUMN: &str = "account.communityKarma";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ANSWER_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KarmaRecord {
    pub game: Option<i64>,
    pub community: Option<i64>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum KarmaError {
    #[error("could not reach wows-karma.com: {0}")]
    Network(String),
    #[error("wows-karma.com answered with HTTP status {0}")]
    Status(u16),
    #[error("wows-karma.com answered in an unexpected form: {0}")]
    Decode(String),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawKarma {
    id: u64,
    game_karma: Option<i64>,
    platform_karma: Option<i64>,
}

fn origin(region: Region) -> &'static str {
    match region {
        Region::Eu => "https://api.wows-karma.com",
        Region::Na => "https://api.na.wows-karma.com",
        Region::Asia => "https://api.asia.wows-karma.com",
    }
}

fn parse(body: &[u8]) -> Result<HashMap<u64, KarmaRecord>, KarmaError> {
    let listed: Vec<RawKarma> = serde_json::from_slice(body).map_err(|error| {
        KarmaError::Decode(format!(
            "{:?} error at line {} column {}",
            error.classify(),
            error.line(),
            error.column()
        ))
    })?;
    Ok(listed
        .into_iter()
        .map(|raw| {
            (
                raw.id,
                KarmaRecord {
                    game: raw.game_karma,
                    community: raw.platform_karma,
                },
            )
        })
        .collect())
}

pub async fn look_up(
    http: &reqwest::Client,
    region: Region,
    ids: &[u64],
) -> Result<HashMap<u64, KarmaRecord>, KarmaError> {
    ask(http, origin(region), ids).await
}

async fn ask(
    http: &reqwest::Client,
    origin: &str,
    ids: &[u64],
) -> Result<HashMap<u64, KarmaRecord>, KarmaError> {
    let response = http
        .post(format!("{origin}/api/Player/karmas-full"))
        .timeout(TIMEOUT)
        .json(ids)
        .send()
        .await
        .map_err(|error| KarmaError::Network(error.without_url().to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(KarmaError::Status(status.as_u16()));
    }
    let body = read_limited(response, MAX_ANSWER_BYTES)
        .await
        .map_err(|error| KarmaError::Network(error.to_string()))?;
    parse(&body)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use super::*;

    const ANSWER: &str = r#"[
        {"id":500100001,"gameKarma":21,"platformKarma":-4,"performance":1,"teamplay":0,"courtesy":-5,"karma":17},
        {"id":500100002,"gameKarma":null,"platformKarma":null}
    ]"#;

    fn serving_once(status: &'static str, body: &'static str) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener");
        let origin = format!("http://{}", listener.local_addr().expect("address"));
        let served = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("connection");
            let mut seen = Vec::new();
            let mut chunk = [0; 4096];
            while !seen.ends_with(b"]") {
                match stream.read(&mut chunk) {
                    Ok(read) if read > 0 => seen.extend_from_slice(&chunk[..read]),
                    _ => break,
                }
            }
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            String::from_utf8_lossy(&seen).into_owned()
        });
        (origin, served)
    }

    fn http() -> reqwest::Client {
        reqwest::Client::builder().no_proxy().build().expect("http")
    }

    #[tokio::test]
    async fn one_request_brings_both_karmas_for_every_player_listed() {
        let (origin, served) = serving_once("200 OK", ANSWER);
        let found = ask(&http(), &origin, &[500_100_001, 500_100_002]).await;
        assert_eq!(
            found,
            Ok(HashMap::from([
                (
                    500_100_001,
                    KarmaRecord {
                        game: Some(21),
                        community: Some(-4)
                    }
                ),
                (
                    500_100_002,
                    KarmaRecord {
                        game: None,
                        community: None
                    }
                ),
            ]))
        );
        let request = served.join().expect("served");
        assert!(request.starts_with("POST /api/Player/karmas-full "));
        assert!(request.ends_with("[500100001,500100002]"));
    }

    #[tokio::test]
    async fn a_refusal_or_an_unexpected_answer_is_an_error() {
        let (origin, _) = serving_once("503 Service Unavailable", "[]");
        assert_eq!(
            ask(&http(), &origin, &[1]).await,
            Err(KarmaError::Status(503))
        );
        let (origin, _) = serving_once("200 OK", r#"{"message":"maintenance"}"#);
        assert!(matches!(
            ask(&http(), &origin, &[1]).await,
            Err(KarmaError::Decode(_))
        ));
    }
}
