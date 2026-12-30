use std::collections::HashMap;
use std::time::Duration;

use serde::Deserialize;

use crate::model::Region;
use crate::wg::client::{WgError, answer_body, decoded, is_transient, retry_while};

pub const KARMA_COLUMN: &str = "account.karma";
const TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_DELAYS: [Duration; 1] = [Duration::from_secs(1)];
const MAX_ANSWER_BYTES: usize = 256 * 1024;

#[derive(Deserialize)]
struct Answer {
    data: HashMap<u64, Option<Profile>>,
}

#[derive(Deserialize)]
struct Profile {
    statistics: Option<Statistics>,
}

#[derive(Deserialize)]
struct Statistics {
    basic: Option<Basic>,
}

#[derive(Deserialize)]
struct Basic {
    karma: Option<i64>,
}

fn origin(region: Region) -> &'static str {
    match region {
        Region::Eu => "https://vortex.worldofwarships.eu",
        Region::Na => "https://vortex.worldofwarships.com",
        Region::Asia => "https://vortex.worldofwarships.asia",
    }
}

pub async fn karma(
    http: &reqwest::Client,
    region: Region,
    account_id: u64,
) -> Result<Option<i64>, WgError> {
    karma_after(&RETRY_DELAYS, http, origin(region), account_id).await
}

async fn karma_after(
    delays: &[Duration],
    http: &reqwest::Client,
    origin: &str,
    account_id: u64,
) -> Result<Option<i64>, WgError> {
    retry_while(
        delays,
        is_transient,
        |_, _| (),
        || ask(http, origin, account_id),
    )
    .await
}

async fn ask(
    http: &reqwest::Client,
    origin: &str,
    account_id: u64,
) -> Result<Option<i64>, WgError> {
    let request = http
        .get(format!("{origin}/api/accounts/{account_id}/"))
        .timeout(TIMEOUT);
    let answer: Answer = decoded(&answer_body(request, MAX_ANSWER_BYTES).await?)?;
    Ok(answer
        .data
        .into_iter()
        .find(|(id, _)| *id == account_id)
        .and_then(|(_, profile)| profile?.statistics?.basic?.karma))
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{self, Receiver};
    use std::thread;

    use super::*;

    const PLAYER: u64 = 500_100_001;
    const NO_WAIT: [Duration; 1] = [Duration::ZERO];

    fn serving(answers: Vec<(&'static str, &'static str)>) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("loopback listener");
        let origin = format!("http://{}", listener.local_addr().expect("address"));
        let (seen, asked) = mpsc::channel();
        thread::spawn(move || {
            for (status, body) in answers {
                let (mut stream, _) = listener.accept().expect("connection");
                let mut chunk = [0; 4096];
                let read = stream.read(&mut chunk).unwrap_or_default();
                let _ = seen.send(String::from_utf8_lossy(&chunk[..read]).into_owned());
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        (origin, asked)
    }

    async fn karma_from(
        answers: Vec<(&'static str, &'static str)>,
    ) -> (Result<Option<i64>, WgError>, Vec<String>) {
        let (origin, asked) = serving(answers);
        let http = reqwest::Client::builder().no_proxy().build().expect("http");
        let karma = karma_after(&NO_WAIT, &http, &origin, PLAYER).await;
        (karma, asked.try_iter().collect())
    }

    #[tokio::test]
    async fn karma_is_read_from_the_profile_of_the_player_asked_for() {
        for (case, body, expected) in [
            (
                "a score",
                r#"{"status":"ok","data":{"500100001":{"name":"Kestrel_7","statistics":{"basic":{"karma":234,"leveling_tier":16},"pvp":{}}}}}"#,
                Some(234),
            ),
            (
                "none yet",
                r#"{"status":"ok","data":{"500100001":{"statistics":{"basic":{"karma":0}}}}}"#,
                Some(0),
            ),
            (
                "a hidden profile",
                r#"{"status":"ok","data":{"500100001":{"name":"Kestrel_7","hidden_profile":true}}}"#,
                None,
            ),
            (
                "no statistics",
                r#"{"status":"ok","data":{"500100001":{"statistics":{}}}}"#,
                None,
            ),
            (
                "someone else",
                r#"{"status":"ok","data":{"500100002":{"statistics":{"basic":{"karma":9}}}}}"#,
                None,
            ),
        ] {
            let (karma, asked) = karma_from(vec![("200 OK", body)]).await;
            assert_eq!(karma, Ok(expected), "{case}");
            assert!(asked[0].starts_with("GET /api/accounts/500100001/ "));
        }
    }

    #[tokio::test]
    async fn a_passing_failure_is_asked_again_once_and_any_other_is_an_error() {
        let score = r#"{"data":{"500100001":{"statistics":{"basic":{"karma":7}}}}}"#;
        let busy = ("503 Service Unavailable", "");
        let (karma, _) = karma_from(vec![busy, ("200 OK", score)]).await;
        assert_eq!(karma, Ok(Some(7)));
        let (karma, _) = karma_from(vec![busy, busy]).await;
        assert!(matches!(karma, Err(WgError::Unavailable(_))));
        let (karma, _) = karma_from(vec![("404 Not Found", "")]).await;
        assert!(matches!(karma, Err(WgError::BadRequest(_))));
        let (karma, _) = karma_from(vec![("200 OK", r#"{"message":"maintenance"}"#)]).await;
        assert!(matches!(karma, Err(WgError::Decode(_))));
    }
}
