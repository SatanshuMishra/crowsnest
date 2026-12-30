use time::Duration;

const OPENING_OFFSETS: [i64; 3] = [20, 40, 60];
const STEADY_STEP: i64 = 60;
const STEADY_UNTIL: i64 = 10 * 60;
const SLOW_STEP: i64 = 2 * 60;
const GIVE_UP_AFTER: i64 = 30 * 60;

pub fn after_battle(elapsed: Duration) -> Option<Duration> {
    let steady = every(STEADY_STEP, STEADY_UNTIL);
    let slow = every(SLOW_STEP, GIVE_UP_AFTER);
    next_offset(
        OPENING_OFFSETS.into_iter().chain(steady).chain(slow),
        elapsed,
    )
}

pub fn behind_a_new_battle(elapsed: Duration) -> Option<Duration> {
    next_offset(every(SLOW_STEP, GIVE_UP_AFTER), elapsed)
}

fn every(step: i64, until: i64) -> impl Iterator<Item = i64> {
    (1..=until / step).map(move |index| index * step)
}

fn next_offset(offsets: impl Iterator<Item = i64>, elapsed: Duration) -> Option<Duration> {
    offsets
        .map(Duration::seconds)
        .find(|offset| *offset > elapsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checks(next: fn(Duration) -> Option<Duration>) -> Vec<i64> {
        std::iter::successors(next(Duration::ZERO), |last| next(*last))
            .map(Duration::whole_seconds)
            .collect()
    }

    #[test]
    fn a_finished_battle_is_checked_quickly_at_first_and_for_half_an_hour() {
        let minutes = |minutes: &[i64]| minutes.iter().map(|minute| minute * 60).collect();
        let every_minute: Vec<i64> = minutes(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
        let every_other: Vec<i64> = minutes(&[12, 14, 16, 18, 20, 22, 24, 26, 28, 30]);
        assert_eq!(
            checks(after_battle),
            [vec![20, 40], every_minute, every_other].concat()
        );
    }

    #[test]
    fn a_battle_left_behind_is_checked_every_two_minutes_for_half_an_hour() {
        let every_other: Vec<i64> = (1..=15).map(|index| index * 120).collect();
        assert_eq!(checks(behind_a_new_battle), every_other);
    }

    #[test]
    fn checks_missed_while_another_request_ran_are_not_made_up() {
        assert_eq!(
            after_battle(Duration::seconds(75)),
            Some(Duration::seconds(120))
        );
    }
}
