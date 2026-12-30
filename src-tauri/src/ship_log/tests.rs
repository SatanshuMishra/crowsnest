use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration as Wait;

use futures::FutureExt;
use tokio::sync::watch;

use super::*;
use crate::model::Region;
use crate::ship_log::samples::{HALLAND, SALEM, after, noon, references, ship, won};
use crate::ship_log::sheet::{LogCount, ShipLogState, ShipSheet, wire_time};
use crate::ship_log::source::Wargaming;
use crate::wg::client::WgError;
use crate::wg::dossier::Dossiers;

const PLAYER: &str = "Kestrel_7";
const ACCOUNT: u64 = 1_019_563_719;
const PATIENCE: Wait = Wait::from_secs(10);

struct SteppedClock {
    now: Arc<Mutex<OffsetDateTime>>,
    allowed: watch::Sender<OffsetDateTime>,
}

impl SteppedClock {
    fn at(start: OffsetDateTime) -> Arc<SteppedClock> {
        Arc::new(SteppedClock {
            now: Arc::new(Mutex::new(start)),
            allowed: watch::Sender::new(start),
        })
    }

    fn run_until(&self, moment: OffsetDateTime) {
        self.allowed.send_replace(moment);
    }

    fn jump_to(&self, moment: OffsetDateTime) {
        *lock(&self.now) = moment;
        self.run_until(moment);
    }
}

impl Clock for SteppedClock {
    fn now(&self) -> OffsetDateTime {
        *lock(&self.now)
    }

    fn sleep(&self, length: Duration) -> BoxFuture<'static, ()> {
        let due = self.now() + length;
        let now = Arc::clone(&self.now);
        let mut allowed = self.allowed.subscribe();
        async move {
            let reached = allowed.wait_for(|allowed| *allowed >= due).await.is_ok();
            let mut now = lock(&now);
            *now = if reached { due.max(*now) } else { *now };
        }
        .boxed()
    }
}

type Request = (i64, Option<u64>, String);
type Answer = Result<Dossiers, WgError>;

struct Service {
    region: Region,
    clock: Arc<SteppedClock>,
    answers: Vec<(i64, Answer)>,
    requests: Mutex<Vec<Request>>,
}

impl Service {
    fn on(region: Region, clock: &Arc<SteppedClock>, answers: Vec<(i64, Answer)>) -> Arc<Service> {
        Arc::new(Service {
            region,
            clock: Arc::clone(clock),
            answers,
            requests: Mutex::new(Vec::new()),
        })
    }

    fn ship_checks(&self, ship_id: u64) -> Vec<i64> {
        lock(&self.requests)
            .iter()
            .filter(|(_, asked, _)| *asked == Some(ship_id))
            .map(|(at, _, _)| *at)
            .collect()
    }

    fn account_checks(&self) -> Vec<String> {
        lock(&self.requests)
            .iter()
            .filter(|(_, asked, _)| asked.is_none())
            .map(|(_, _, blocks)| blocks.clone())
            .collect()
    }
}

impl Wargaming for Service {
    fn region(&self) -> Region {
        self.region
    }

    fn account_ids(&self, _: String) -> BoxFuture<'_, Result<HashMap<String, u64>, WgError>> {
        let known = HashMap::from([(PLAYER.to_owned(), ACCOUNT)]);
        async move { Ok(known) }.boxed()
    }

    fn dossiers<'a>(
        &'a self,
        _: u64,
        ship_id: Option<u64>,
        blocks: &'a [&'static str],
    ) -> BoxFuture<'a, Answer> {
        let at = (self.clock.now() - noon()).whole_seconds();
        lock(&self.requests).push((at, ship_id, blocks.join(",")));
        let answer = self
            .answers
            .iter()
            .rfind(|(from, _)| *from <= at)
            .map(|(_, answer)| answer.clone())
            .expect("an answer for this moment");
        async move { answer }.boxed()
    }
}

fn fleet(salem: u64, halland: u64) -> Answer {
    fleet_after_a_battle_at(-900, salem, halland)
}

fn fleet_after_a_battle_at(last_battle: i64, salem: u64, halland: u64) -> Answer {
    let sailed = |ship_id, battles| ship(ship_id, after(last_battle), &[("pvp", won(battles))]);
    Ok(Dossiers::Shared(vec![
        sailed(SALEM, salem),
        sailed(HALLAND, halland),
    ]))
}

fn source_of(service: &Arc<Service>) -> Source {
    Source {
        wargaming: service.clone(),
        references: Arc::new(|| async { references() }.boxed()),
        battle_loading: Arc::new(|| false),
    }
}

struct Bridge {
    logger: ShipLogger,
    clock: Arc<SteppedClock>,
    service: Arc<Service>,
    published: mpsc::Receiver<ShipLog>,
}

impl Bridge {
    fn over(folder: &Path, start: OffsetDateTime, answers: Vec<(i64, Answer)>) -> Bridge {
        let clock = SteppedClock::at(start);
        let (publish, published) = mpsc::channel();
        let publish = Mutex::new(publish);
        let logger = ShipLogger::keeping_time_by(clock.clone(), folder.to_owned(), move |log| {
            let _ = lock(&publish).send(log.clone());
        });
        Bridge {
            logger,
            service: Service::on(Region::Eu, &clock, answers),
            clock,
            published,
        }
    }

    fn sail(&self, battle_id: &str, ship_id: u64) {
        self.sail_as(PLAYER, battle_id, ship_id, true, || false);
    }

    fn sail_as(
        &self,
        player_name: &str,
        battle_id: &str,
        ship_id: u64,
        counted: bool,
        battle_loading: impl Fn() -> bool + Send + Sync + 'static,
    ) {
        let sortie = Sortie {
            battle_id: battle_id.to_owned(),
            player_name: player_name.to_owned(),
            ship_id,
            mode: StatMode::Random,
            counted,
            map: format!("map of {battle_id}"),
            started_at: format!("start of {battle_id}"),
        };
        let source = Source {
            battle_loading: Arc::new(battle_loading),
            ..source_of(&self.service)
        };
        self.logger.follow(sortie, source);
    }

    fn refresh(&self) {
        self.refresh_from(&self.service);
    }

    fn refresh_from(&self, service: &Arc<Service>) {
        self.logger.refresh_from(source_of(service));
    }

    fn until(&self, wanted: impl Fn(&ShipLog) -> bool) -> ShipLog {
        std::iter::repeat_with(|| self.published.recv_timeout(PATIENCE))
            .map(|log| log.expect("the log to reach the wanted state"))
            .find(wanted)
            .expect("a published log")
    }

    fn until_loaded(&self) -> ShipLog {
        self.until(|log| account_battles(log).is_some())
    }
}

fn sheet(log: &ShipLog) -> Option<&ShipSheet> {
    log.sheets.first()
}

fn maps(log: &ShipLog) -> Vec<Option<&str>> {
    sheet(log).map_or_else(Vec::new, |sheet| {
        let entries = sheet.entries.iter();
        entries.map(|entry| entry.map.as_deref()).collect()
    })
}

fn account_battles(log: &ShipLog) -> Option<u64> {
    Some(sheet(log)?.account?.battles)
}

fn time(seconds: i64) -> String {
    wire_time(after(seconds))
}

#[test]
fn a_battle_gets_its_row_at_the_first_check_after_wargaming_counted_it() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![(0, fleet(10, 5)), (210, fleet_after_a_battle_at(5, 11, 5))];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    assert_eq!(bridge.logger.log().state, ShipLogState::None);
    bridge.sail("first", SALEM);
    let opened = bridge.until_loaded();
    assert_eq!(opened.state, ShipLogState::Ready);
    assert_eq!(opened.count, LogCount::Playing);
    assert_eq!(opened.ship.as_ref().unwrap().name, "Salem");
    assert!(maps(&opened).is_empty());
    assert_eq!(account_battles(&opened), Some(15));

    bridge.logger.battle_ended();
    assert_eq!(bridge.logger.log().count, LogCount::Counting);
    bridge.clock.run_until(after(3_600));
    let counted = bridge.until(|log| account_battles(log) == Some(16));
    assert_eq!(counted.count, LogCount::Current { at: time(240) });
    assert_eq!(maps(&counted), [Some("map of first")]);
    let shown = sheet(&counted).unwrap();
    assert!(shown.entries[0].this_session);
    assert_eq!(shown.session.unwrap().battles, 1);
    assert_eq!(
        bridge.service.ship_checks(SALEM),
        [0, 20, 40, 60, 120, 180, 240]
    );
    assert_eq!(bridge.service.account_checks(), ["pvp", "pvp"]);
}

#[test]
fn checks_end_late_after_half_an_hour_or_at_a_failure_that_will_not_pass() {
    let rejected = Err(WgError::InvalidApplicationId);
    for (case, answers, checked_at, last_request_at) in [
        ("never counted", vec![(0, fleet(10, 5))], 1_800, 1_800),
        ("refused", vec![(0, fleet(10, 5)), (50, rejected)], 40, 60),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let bridge = Bridge::over(folder.path(), noon(), answers);
        bridge.sail("first", SALEM);
        bridge.until_loaded();
        bridge.logger.battle_ended();
        bridge.clock.run_until(after(7_200));
        let late = bridge.until(|log| matches!(log.count, LogCount::Late { .. }));
        let checked_at = time(checked_at);
        assert_eq!(late.count, LogCount::Late { checked_at }, "{case}");
        assert_eq!(late.state, ShipLogState::Ready, "{case}");
        assert!(maps(&late).is_empty(), "{case}");
        let requests = bridge.service.ship_checks(SALEM);
        assert_eq!(requests.last(), Some(&last_request_at), "{case}");
    }
}

#[test]
fn a_battle_counted_during_the_next_one_still_lands_on_its_own_row() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![(0, fleet(10, 5)), (130, fleet_after_a_battle_at(5, 11, 5))];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.sail("second", HALLAND);
    let next = bridge.until(|log| log.ship.as_ref().is_some_and(|ship| ship.id == HALLAND));
    assert_eq!(next.state, ShipLogState::Loading);
    assert!(next.sheets.is_empty());
    bridge.until_loaded();
    bridge.clock.run_until(after(600));
    let counted = bridge.until(|log| account_battles(log) == Some(16));
    assert_eq!(counted.count, LogCount::Playing);
    assert!(maps(&counted).is_empty());
    assert_eq!(bridge.service.ship_checks(SALEM), [0, 120, 240]);

    bridge.sail("third", SALEM);
    let back = bridge.until_loaded();
    assert_eq!(maps(&back), [Some("map of first")]);
}

#[test]
fn the_next_battle_in_the_same_ship_keeps_its_sheets_on_screen() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![(0, fleet(10, 5)), (900, fleet_after_a_battle_at(5, 11, 5))];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.clock.jump_to(after(900));
    bridge.sail("second", SALEM);
    let kept = bridge.logger.log();
    assert_eq!(kept.state, ShipLogState::Ready);
    assert_eq!(kept.count, LogCount::Playing);
    assert_eq!(kept.sheets.len(), 1);
    let counted = bridge.until(|log| !maps(log).is_empty());
    assert_eq!(maps(&counted), [Some("map of first")]);
    assert_eq!(counted.count, LogCount::Playing);
}

#[test]
fn a_refresh_on_the_result_screen_finds_the_battle_so_nothing_is_left_to_wait_for() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![(0, fleet(10, 5)), (900, fleet_after_a_battle_at(5, 11, 5))];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.clock.jump_to(after(900));
    bridge.refresh();
    let counted = bridge.until(|log| account_battles(log) == Some(16));
    assert_eq!(maps(&counted), [Some("map of first")]);
    assert_eq!(counted.count, LogCount::Playing);
    bridge.logger.battle_ended();
    let at = time(900);
    assert_eq!(bridge.logger.log().count, LogCount::Current { at });
}

#[test]
fn a_refresh_adds_up_the_account_again_even_when_the_ship_has_no_new_battle() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![(0, fleet(10, 5)), (900, fleet(10, 8))];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.clock.jump_to(after(900));
    bridge.refresh();
    let refreshed = bridge.until(|log| account_battles(log) == Some(18));
    assert!(maps(&refreshed).is_empty());
}

#[test]
fn the_same_battle_starting_again_is_played_on() {
    let folder = tempfile::tempdir().unwrap();
    let bridge = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.sail("first", SALEM);
    let resumed = bridge.logger.log();
    assert_eq!(resumed.state, ShipLogState::Ready);
    assert_eq!(resumed.count, LogCount::Playing);
    bridge.logger.battle_ended();
    assert_eq!(bridge.logger.log().count, LogCount::Counting);
}

#[test]
fn an_earlier_untracked_battle_never_takes_this_battles_row() {
    let folder = tempfile::tempdir().unwrap();
    let earlier = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
    earlier.sail("opening", SALEM);
    earlier.until_loaded();

    let answers = vec![
        (4_000, fleet(10, 5)),
        (4_010, fleet_after_a_battle_at(3_300, 11, 5)),
        (4_200, fleet_after_a_battle_at(4_000, 12, 5)),
    ];
    let bridge = Bridge::over(folder.path(), after(4_000), answers);
    bridge.sail("tracked", SALEM);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.clock.run_until(after(7_200));
    let untracked = bridge.until(|log| maps(log).len() == 1);
    assert_eq!(maps(&untracked), [None]);
    assert_eq!(untracked.count, LogCount::Counting);
    let both = bridge.until(|log| maps(log).len() == 2);
    assert_eq!(maps(&both), [Some("map of tracked"), None]);
    assert_eq!(both.count, LogCount::Current { at: time(4_240) });
}

#[test]
fn a_battle_the_first_numbers_already_include_is_not_waited_for() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![
        (0, Err(WgError::InvalidApplicationId)),
        (10, fleet_after_a_battle_at(5, 11, 5)),
    ];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    bridge.sail("first", SALEM);
    bridge.until(|log| matches!(log.state, ShipLogState::Unavailable { .. }));
    bridge.logger.battle_ended();
    bridge.clock.run_until(after(3_600));
    let opened = bridge.until_loaded();
    assert_eq!(opened.count, LogCount::Current { at: time(20) });
    assert_eq!(account_battles(&opened), Some(16));
}

#[test]
fn a_refresh_after_a_server_change_asks_the_new_server() {
    let folder = tempfile::tempdir().unwrap();
    let stranger = vec![(0, fleet(900, 5))];
    let bridge = Bridge::over(folder.path(), noon(), stranger);
    bridge.sail("first", SALEM);
    let wrong = bridge.until_loaded();
    assert_eq!(account_battles(&wrong), Some(905));
    bridge.logger.battle_ended();
    bridge.clock.jump_to(after(10));

    let answers = vec![(0, fleet(10, 5)), (100, fleet_after_a_battle_at(5, 11, 5))];
    let home = Service::on(Region::Na, &bridge.clock, answers);
    bridge.refresh_from(&home);
    let moving = bridge.logger.log();
    assert_eq!(moving.state, ShipLogState::Loading);
    assert!(moving.sheets.is_empty());
    let right = bridge.until(|log| account_battles(log) == Some(15));
    assert_eq!(right.count, LogCount::Counting);
    bridge.clock.run_until(after(3_600));
    let counted = bridge.until(|log| account_battles(log) == Some(16));
    assert_eq!(maps(&counted), [Some("map of first")]);
    assert_eq!(bridge.service.ship_checks(SALEM), [0]);
}

#[test]
fn a_battle_still_waiting_when_the_next_one_starts_follows_a_server_change() {
    let folder = tempfile::tempdir().unwrap();
    let bridge = Bridge::over(folder.path(), noon(), vec![(0, fleet(900, 5))]);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.clock.jump_to(after(15));

    let answers = vec![(0, fleet(10, 5)), (200, fleet_after_a_battle_at(5, 11, 5))];
    let home = Service::on(Region::Na, &bridge.clock, answers);
    let bridge = Bridge {
        service: home,
        ..bridge
    };
    bridge.sail("second", HALLAND);
    bridge.until(|log| account_battles(log) == Some(15));
    bridge.clock.run_until(after(600));
    bridge.until(|log| account_battles(log) == Some(16));
    assert_eq!(bridge.service.ship_checks(SALEM), [135, 255]);
}

#[test]
fn a_history_that_cannot_be_opened_is_never_written_over() {
    let folder = tempfile::tempdir().unwrap();
    let blocked = folder.path().join(format!("eu-{ACCOUNT}.json"));
    std::fs::create_dir(&blocked).unwrap();
    let bridge = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
    bridge.sail("first", SALEM);
    bridge.clock.run_until(after(60));
    let told = bridge.until(|log| log.state != ShipLogState::Loading);
    let reason = "Crowsnest could not open your saved battles on this PC. Try again in a moment.";
    let reason = reason.to_owned();
    assert_eq!(told.state, ShipLogState::Unavailable { reason });

    std::fs::remove_dir(&blocked).unwrap();
    bridge.refresh();
    assert_eq!(account_battles(&bridge.until_loaded()), Some(15));
}

#[test]
fn a_battle_wargaming_keeps_no_statistics_for_is_not_waited_for() {
    let folder = tempfile::tempdir().unwrap();
    let bridge = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
    bridge.sail_as(PLAYER, "brawl", SALEM, false, || false);
    bridge.until_loaded();
    bridge.clock.jump_to(after(600));
    bridge.logger.battle_ended();
    let at = time(0);
    assert_eq!(bridge.logger.log().count, LogCount::Current { at });
}

#[test]
fn a_player_without_numbers_to_show_is_told_why() {
    let unavailable = |reason: &str| ShipLogState::Unavailable {
        reason: reason.to_owned(),
    };
    let blocked =
        unavailable("Wargaming has blocked the application ID. Enter another one in Settings.");
    let unknown = unavailable(
        "Wargaming does not know your player name on this server. Check the server in Settings.",
    );
    for (player, answer, wanted) in [
        (PLAYER, Ok(Dossiers::Hidden), ShipLogState::Hidden),
        (PLAYER, Err(WgError::ApplicationBlocked), blocked),
        ("Nobody", fleet(10, 5), unknown),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let bridge = Bridge::over(folder.path(), noon(), vec![(0, answer)]);
        bridge.sail_as(player, "first", SALEM, true, || false);
        let told = bridge.until(|log| log.state != ShipLogState::Loading);
        assert_eq!(told.state, wanted);
        assert!(told.sheets.is_empty());
    }
}

#[test]
fn battles_played_while_crowsnest_was_closed_are_one_row_from_before_the_session() {
    let folder = tempfile::tempdir().unwrap();
    let before = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
    before.sail("first", SALEM);
    before.until_loaded();
    let evening = 5 * 3_600;
    let later = Bridge::over(
        folder.path(),
        after(evening),
        vec![(evening, fleet_after_a_battle_at(0, 13, 5))],
    );
    later.sail("second", SALEM);
    let opened = later.until_loaded();
    let shown = sheet(&opened).unwrap();
    assert_eq!(shown.entries.len(), 1);
    let row = &shown.entries[0];
    assert_eq!((row.battles, row.map.as_deref()), (3, None));
    assert_eq!(
        (row.at.as_str(), row.this_session),
        (time(0).as_str(), false)
    );
    assert_eq!(shown.session.unwrap().battles, 0);
}

#[test]
fn the_battle_table_loads_first_but_is_waited_for_at_most_eight_seconds() {
    for (table_ready_at, first_request_at) in [(1, 1), (60, 8)] {
        let folder = tempfile::tempdir().unwrap();
        let bridge = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
        let clock = Arc::clone(&bridge.clock);
        let table_loading = move || clock.now() < after(table_ready_at);
        bridge.sail_as(PLAYER, "first", SALEM, true, table_loading);
        bridge.clock.run_until(after(3_600));
        bridge.until_loaded();
        assert_eq!(bridge.service.ship_checks(SALEM), [first_request_at]);
    }
}

#[test]
fn forgetting_empties_the_log_and_ends_its_work() {
    let folder = tempfile::tempdir().unwrap();
    let bridge = Bridge::over(folder.path(), noon(), vec![(0, fleet(10, 5))]);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.logger.forget();
    bridge.clock.run_until(after(3_600));
    let emptied = bridge.until(|log| log.state == ShipLogState::None);
    assert_eq!(emptied.ship, None);
    assert!(emptied.sheets.is_empty());
    bridge.refresh();
    bridge.logger.battle_ended();
    assert_eq!(bridge.logger.log().state, ShipLogState::None);
    assert_eq!(bridge.service.ship_checks(SALEM), [0]);
}

#[test]
fn a_battle_found_again_after_forgetting_is_waited_for_once() {
    let folder = tempfile::tempdir().unwrap();
    let answers = vec![(0, fleet(10, 5)), (30, fleet_after_a_battle_at(5, 11, 5))];
    let bridge = Bridge::over(folder.path(), noon(), answers);
    bridge.sail("first", SALEM);
    bridge.until_loaded();
    bridge.logger.forget();
    bridge.sail("first", SALEM);
    bridge.until(|log| log.state == ShipLogState::None);
    bridge.until_loaded();
    bridge.logger.battle_ended();
    bridge.clock.run_until(after(3_600));
    let counted = bridge.until(|log| account_battles(log) == Some(16));
    assert_eq!(counted.count, LogCount::Current { at: time(40) });
    assert_eq!(maps(&counted), [Some("map of first")]);
}
