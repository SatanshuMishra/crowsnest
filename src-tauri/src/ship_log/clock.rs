use futures::FutureExt;
use futures::future::BoxFuture;
use time::format_description::well_known::Iso8601;
use time::{Duration, OffsetDateTime, PrimitiveDateTime, UtcOffset};

pub trait Clock: Send + Sync {
    fn now(&self) -> OffsetDateTime;
    fn sleep(&self, length: Duration) -> BoxFuture<'static, ()>;
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> OffsetDateTime {
        OffsetDateTime::now_utc()
    }

    fn sleep(&self, length: Duration) -> BoxFuture<'static, ()> {
        let length = std::time::Duration::try_from(length).unwrap_or_default();
        tokio::time::sleep(length).boxed()
    }
}

pub fn moment_of(local_time: &str) -> Option<OffsetDateTime> {
    let local = PrimitiveDateTime::parse(local_time, &Iso8601::PARSING).ok()?;
    let nearby = UtcOffset::local_offset_at(local.assume_utc()).ok()?;
    let offset = UtcOffset::local_offset_at(local.assume_offset(nearby)).ok()?;
    Some(local.assume_offset(offset))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ship_log::samples::noon;

    #[test]
    fn a_time_the_game_wrote_is_read_on_this_computers_clock() {
        let here = noon().to_offset(UtcOffset::local_offset_at(noon()).unwrap());
        let written = format!(
            "{}T{:02}:{:02}:{:02}",
            here.date(),
            here.hour(),
            here.minute(),
            here.second()
        );
        assert_eq!(moment_of(&written), Some(noon()));
        assert_eq!(moment_of("30.12.2026 noon"), None);
    }
}
