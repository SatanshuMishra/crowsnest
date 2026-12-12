use std::collections::BTreeMap;
use std::time::Duration;

use crate::model::{Notice, NoticeLevel};
use crate::wg::client::WgError;

use super::answers::Standing;

const SOURCE_NOT_AVAILABLE: u16 = 504;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Gaps {
    pub waiting: usize,
    pub retrying: usize,
    pub stuck: usize,
    pub cached: usize,
}

impl Gaps {
    pub fn of(rows: impl IntoIterator<Item = (Standing, bool)>) -> Gaps {
        rows.into_iter()
            .fold(Gaps::default(), |gaps, (standing, cached)| {
                match (standing, cached) {
                    (Standing::Waiting, _) => Gaps {
                        waiting: gaps.waiting + 1,
                        ..gaps
                    },
                    (_, true) => Gaps {
                        cached: gaps.cached + 1,
                        ..gaps
                    },
                    (Standing::Retrying, false) => Gaps {
                        retrying: gaps.retrying + 1,
                        ..gaps
                    },
                    (Standing::Stuck, false) => Gaps {
                        stuck: gaps.stuck + 1,
                        ..gaps
                    },
                    (Standing::Filled | Standing::Absent, false) => gaps,
                }
            })
    }

    pub fn unfilled(self) -> usize {
        self.waiting + self.retrying + self.stuck
    }

    pub fn full(self) -> bool {
        self.unfilled() == 0
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    let noun = if count == 1 { one } else { many };
    format!("{count} {noun}")
}

fn players(count: usize) -> String {
    counted(count, "player", "players")
}

pub fn gap_notice(gaps: Gaps, retrying: bool) -> Option<Notice> {
    let unfilled = gaps.unfilled();
    if unfilled > 0 && retrying && gaps.retrying > 0 {
        Some(Notice {
            level: NoticeLevel::Info,
            message: format!(
                "Wargaming did not answer for {}. Trying again.",
                players(unfilled)
            ),
        })
    } else if unfilled > 0 {
        Some(Notice {
            level: NoticeLevel::Warning,
            message: format!(
                "Wargaming did not return ship statistics for {}. Press Refresh to try again.",
                players(unfilled)
            ),
        })
    } else if gaps.cached > 0 {
        Some(Notice {
            level: NoticeLevel::Info,
            message: format!(
                "Showing statistics from earlier this session for {}.",
                players(gaps.cached)
            ),
        })
    } else {
        None
    }
}

pub fn failure_kind(error: &WgError) -> &'static str {
    match error {
        WgError::InvalidApplicationId => "invalid application ID",
        WgError::ApplicationBlocked => "application ID blocked",
        WgError::RateLimited => "rate limited",
        WgError::Api {
            code: SOURCE_NOT_AVAILABLE,
            ..
        } => "source not available",
        WgError::Api { .. } => "other API error",
        WgError::Network(_) => "network",
        WgError::Unavailable(_) => "unavailable",
        WgError::TimedOut => "timed out",
        WgError::Decode(_) => "unexpected answer",
        WgError::Incomplete(_) => "incomplete",
        WgError::BadRequest(_) => "bad request",
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    requests: u32,
    retries: u32,
    failures: BTreeMap<&'static str, u32>,
    full_after: Option<Duration>,
}

impl Tally {
    pub fn sending(self, requests: u32, retries: u32) -> Tally {
        Tally {
            requests: self.requests + requests,
            retries: self.retries + retries,
            ..self
        }
    }

    pub fn failing(self, kind: Option<&'static str>) -> Tally {
        let Some(kind) = kind else {
            return self;
        };
        let count = self.failures.get(kind).copied().unwrap_or(0) + 1;
        Tally {
            failures: self.failures.into_iter().chain([(kind, count)]).collect(),
            ..self
        }
    }

    pub fn noting_full(self, full: bool, elapsed: Duration) -> Tally {
        Tally {
            full_after: self.full_after.or(full.then_some(elapsed)),
            ..self
        }
    }
}

pub fn summary(players_in_battle: usize, tally: &Tally, gaps: Gaps) -> String {
    let failures = if tally.failures.is_empty() {
        "none".to_owned()
    } else {
        tally
            .failures
            .iter()
            .map(|(kind, count)| format!("{kind} {count}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let filled = match tally.full_after {
        Some(elapsed) => format!("table full after {:.1} s", elapsed.as_secs_f64()),
        None => format!(
            "table never full, {} without statistics",
            players(gaps.unfilled())
        ),
    };
    format!(
        "battle statistics: {}, {}, {}, failures: {failures}; {} from cache; {filled}",
        players(players_in_battle),
        counted(
            usize::try_from(tally.requests).unwrap_or(usize::MAX),
            "request",
            "requests"
        ),
        counted(
            usize::try_from(tally.retries).unwrap_or(usize::MAX),
            "retry",
            "retries"
        ),
        counted(gaps.cached, "row", "rows"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(notice: Option<Notice>) -> Option<(NoticeLevel, String)> {
        notice.map(|notice| (notice.level, notice.message))
    }

    #[test]
    fn players_being_retried_are_counted_in_an_info_notice() {
        let gaps = Gaps {
            retrying: 2,
            stuck: 1,
            ..Gaps::default()
        };
        assert_eq!(
            message(gap_notice(gaps, true)),
            Some((
                NoticeLevel::Info,
                "Wargaming did not answer for 3 players. Trying again.".to_owned()
            ))
        );
        let one = Gaps {
            retrying: 1,
            ..Gaps::default()
        };
        assert_eq!(
            message(gap_notice(one, true)).map(|(_, text)| text),
            Some("Wargaming did not answer for 1 player. Trying again.".to_owned())
        );
    }

    #[test]
    fn gaps_left_once_retrying_stops_ask_for_refresh() {
        let gaps = Gaps {
            retrying: 2,
            ..Gaps::default()
        };
        assert_eq!(
            message(gap_notice(gaps, false)),
            Some((
                NoticeLevel::Warning,
                "Wargaming did not return ship statistics for 2 players. Press Refresh to try again."
                    .to_owned()
            ))
        );
        let stuck_only = Gaps {
            stuck: 1,
            ..Gaps::default()
        };
        assert_eq!(
            message(gap_notice(stuck_only, true)).map(|(level, _)| level),
            Some(NoticeLevel::Warning)
        );
    }

    #[test]
    fn rows_from_earlier_this_session_are_named_once_nothing_is_missing() {
        let gaps = Gaps {
            cached: 1,
            ..Gaps::default()
        };
        assert_eq!(
            message(gap_notice(gaps, true)),
            Some((
                NoticeLevel::Info,
                "Showing statistics from earlier this session for 1 player.".to_owned()
            ))
        );
        assert_eq!(gap_notice(Gaps::default(), true), None);
    }

    #[test]
    fn cached_rows_count_as_filled_and_settled_names_need_nothing() {
        let gaps = Gaps::of([
            (Standing::Filled, false),
            (Standing::Absent, false),
            (Standing::Retrying, true),
            (Standing::Stuck, true),
            (Standing::Retrying, false),
            (Standing::Waiting, false),
        ]);
        assert_eq!(
            gaps,
            Gaps {
                waiting: 1,
                retrying: 1,
                stuck: 0,
                cached: 2,
            }
        );
        assert!(!gaps.full());
        assert!(Gaps::of([(Standing::Retrying, true), (Standing::Filled, false)]).full());
    }

    #[test]
    fn the_tally_keeps_the_first_moment_the_table_was_full() {
        let tally = Tally::default()
            .noting_full(false, Duration::from_secs(1))
            .noting_full(true, Duration::from_secs(3))
            .noting_full(true, Duration::from_secs(9));
        assert_eq!(tally.full_after, Some(Duration::from_secs(3)));
    }

    #[test]
    fn the_summary_names_requests_failures_cache_and_time_to_full() {
        let source_down = WgError::Api {
            code: 504,
            message: "SOURCE_NOT_AVAILABLE".into(),
        };
        let tally = Tally::default()
            .sending(27, 0)
            .sending(4, 4)
            .failing(Some(failure_kind(&source_down)))
            .failing(Some(failure_kind(&source_down)))
            .failing(Some(failure_kind(&WgError::TimedOut)))
            .failing(None)
            .noting_full(true, Duration::from_millis(6_240));
        let gaps = Gaps {
            cached: 1,
            ..Gaps::default()
        };
        assert_eq!(
            summary(24, &tally, gaps),
            "battle statistics: 24 players, 31 requests, 4 retries, failures: source not available 2, timed out 1; 1 row from cache; table full after 6.2 s"
        );
    }

    #[test]
    fn the_summary_says_when_the_table_never_filled() {
        let gaps = Gaps {
            retrying: 2,
            ..Gaps::default()
        };
        assert_eq!(
            summary(1, &Tally::default().sending(4, 0), gaps),
            "battle statistics: 1 player, 4 requests, 0 retries, failures: none; 0 rows from cache; table never full, 2 players without statistics"
        );
    }
}
