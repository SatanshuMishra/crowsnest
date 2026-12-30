use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::future::BoxFuture;
use tauri::async_runtime::JoinHandle;
use time::{Duration, OffsetDateTime};
use tokio::sync::Notify;

use crate::model::StatMode;
use crate::modes;
use crate::rating::expected::ExpectedValues;
use crate::wg::catalog::ShipCatalog;
use crate::wg::client::WgClient;
use crate::wg::dossier::ShipDossier;

mod book;
mod clock;
mod desk;
mod outing;
mod pace;
#[cfg(test)]
mod samples;
mod sheet;
mod source;
mod store;
#[cfg(test)]
mod tests;

pub use sheet::ShipLog;

use book::Book;
use clock::{Clock, SystemClock};
use desk::Desk;
use outing::Player;
use source::{Source, Trouble};
use store::Account;

pub const SHIP_LOG_EVENT: &str = "ship-log";
const HISTORY_RETRY_DELAYS: [Duration; 3] = [
    Duration::seconds(1),
    Duration::seconds(3),
    Duration::seconds(10),
];
const TABLE_PATIENCE: Duration = Duration::seconds(8);
const TABLE_POLL: Duration = Duration::milliseconds(250);

pub struct References {
    pub catalog: ShipCatalog,
    pub expected: Option<ExpectedValues>,
}

pub struct Sources {
    pub client: WgClient,
    pub references: Arc<dyn Fn() -> BoxFuture<'static, References> + Send + Sync>,
    pub battle_loading: Arc<dyn Fn() -> bool + Send + Sync>,
}

pub struct Sortie {
    pub battle_id: String,
    pub player_name: String,
    pub ship_id: u64,
    pub mode: StatMode,
    pub counted: bool,
    pub map: String,
    pub started_at: String,
}

struct Shared {
    folder: PathBuf,
    publish: Box<dyn Fn(&ShipLog) + Send + Sync>,
    clock: Arc<dyn Clock>,
    desk: Mutex<Desk>,
    task: Mutex<Option<JoinHandle<()>>>,
    writing: Mutex<()>,
    wake: Notify,
}

#[derive(Clone)]
pub struct ShipLogger(Arc<Shared>);

struct Errand {
    generation: u64,
    source: Source,
    player: Player,
    player_name: String,
    ship_id: u64,
    table_awaited: bool,
}

impl Errand {
    fn of(desk: &Desk) -> Option<Errand> {
        desk.showing.as_ref().map(|showing| Errand {
            generation: desk.generation,
            source: showing.source.clone(),
            player: showing.player.clone(),
            player_name: showing.player_name.clone(),
            ship_id: showing.ship_id,
            table_awaited: showing.table_awaited,
        })
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ShipLogger {
    pub fn new(folder: PathBuf, publish: impl Fn(&ShipLog) + Send + Sync + 'static) -> ShipLogger {
        ShipLogger::keeping_time_by(Arc::new(SystemClock), folder, publish)
    }

    fn keeping_time_by(
        clock: Arc<dyn Clock>,
        folder: PathBuf,
        publish: impl Fn(&ShipLog) + Send + Sync + 'static,
    ) -> ShipLogger {
        let desk = Desk::new(clock.now());
        ShipLogger(Arc::new(Shared {
            folder,
            publish: Box::new(publish),
            clock,
            desk: Mutex::new(desk),
            task: Mutex::new(None),
            writing: Mutex::new(()),
            wake: Notify::new(),
        }))
    }

    pub fn log(&self) -> ShipLog {
        lock(&self.0.desk).log.clone()
    }

    pub fn battle_started(&self, sortie: Sortie, sources: Sources) {
        self.follow(sortie, Source::from(sources));
    }

    fn follow(&self, sortie: Sortie, source: Source) {
        let now = self.0.clock.now();
        let mut task = lock(&self.0.task);
        let (shown, same_server) = {
            let desk = lock(&self.0.desk);
            let region = source.wargaming.region();
            (desk.shows(&sortie.battle_id), desk.is_served_from(region))
        };
        if shown && same_server {
            self.turn(Desk::resumed);
            self.0.wake.notify_one();
            return;
        }
        if shown {
            let errand = self.turn(|desk| desk.served_by(source).resumed());
            self.restart(&mut task, errand);
            return;
        }
        let errand = self.turn(|desk| desk.opening(sortie, source, now));
        self.restart(&mut task, errand);
    }

    pub fn battle_ended(&self) {
        let now = self.0.clock.now();
        self.turn(|desk| desk.ended(now));
        self.0.wake.notify_one();
    }

    pub fn ship_id(&self) -> Option<u64> {
        let desk = lock(&self.0.desk);
        desk.showing.as_ref().map(|showing| showing.ship_id)
    }

    pub fn refresh(&self, sources: Sources) {
        self.refresh_from(Source::from(sources));
    }

    fn refresh_from(&self, source: Source) {
        let mut task = lock(&self.0.task);
        if lock(&self.0.desk).showing.is_none() {
            return;
        }
        let errand = self.turn(|desk| desk.served_by(source).refreshing());
        self.restart(&mut task, errand);
    }

    pub fn forget(&self) {
        let now = self.0.clock.now();
        let mut task = lock(&self.0.task);
        self.turn(|desk| desk.emptied(now));
        self.restart(&mut task, None);
    }

    fn restart(&self, task: &mut Option<JoinHandle<()>>, errand: Option<Errand>) {
        if let Some(replaced) = task.take() {
            replaced.abort();
        }
        *task = errand.map(|errand| {
            let logger = self.clone();
            tauri::async_runtime::spawn(async move { logger.run(errand).await })
        });
    }

    fn turn(&self, change: impl FnOnce(Desk) -> Desk) -> Option<Errand> {
        let mut desk = lock(&self.0.desk);
        self.put(&mut desk, change);
        Errand::of(&desk)
    }

    fn put(&self, desk: &mut Desk, change: impl FnOnce(Desk) -> Desk) {
        let next = change(desk.clone());
        let changed = next.log != desk.log;
        *desk = next;
        if changed {
            (self.0.publish)(&desk.log);
        }
    }

    fn turn_for(&self, errand: &Errand, change: impl FnOnce(Desk) -> Desk) -> bool {
        let mut desk = lock(&self.0.desk);
        let current = desk.generation == errand.generation;
        if current {
            self.put(&mut desk, change);
        }
        current
    }

    fn seen_by<T>(&self, errand: &Errand, look: impl FnOnce(&Desk) -> T) -> Option<T> {
        let desk = lock(&self.0.desk);
        (desk.generation == errand.generation).then(|| look(&desk))
    }

    async fn run(&self, errand: Errand) {
        self.wait_for_the_table(&errand).await;
        self.check(&errand, errand.ship_id).await;
        self.tally(&errand).await;
        while let Some(due) = self.seen_by(&errand, Desk::next_check) {
            let Some(due) = due else {
                self.0.wake.notified().await;
                continue;
            };
            tokio::select! {
                () = self.0.clock.sleep(due - self.0.clock.now()) => self.recheck(&errand).await,
                () = self.0.wake.notified() => {}
            }
        }
    }

    async fn wait_for_the_table(&self, errand: &Errand) {
        if errand.table_awaited {
            return;
        }
        let until = self.0.clock.now() + TABLE_PATIENCE;
        while (errand.source.battle_loading)() && self.0.clock.now() < until {
            self.0.clock.sleep(TABLE_POLL).await;
        }
        self.turn_for(errand, Desk::past_the_table);
    }

    async fn recheck(&self, errand: &Errand) {
        let now = self.0.clock.now();
        let ships = self
            .seen_by(errand, |desk| desk.ships_due(now))
            .unwrap_or_default();
        for ship_id in ships {
            if self.check(errand, ship_id).await {
                self.tally(errand).await;
            }
        }
    }

    async fn check(&self, errand: &Errand, ship_id: u64) -> bool {
        let references = (errand.source.references)().await;
        self.turn_for(errand, |desk| desk.with_references(references));
        let answer = self.ask(errand, ship_id).await;
        let now = self.0.clock.now();
        match answer {
            Ok((account, dossier)) => {
                self.settle(errand, account, dossier, now).await;
                true
            }
            Err(trouble) => {
                log::warn!("the ship log could not check a ship: {trouble:?}");
                self.turn_for(errand, |desk| desk.failed(ship_id, &trouble, now));
                false
            }
        }
    }

    async fn settle(
        &self,
        errand: &Errand,
        account: Account,
        dossier: ShipDossier,
        now: OffsetDateTime,
    ) {
        let mut changed = false;
        self.turn_for(errand, |desk| {
            let (desk, book_changed) = desk.checked(account, dossier, now);
            changed = book_changed;
            desk
        });
        if changed {
            self.save(account).await;
        }
    }

    async fn ask(&self, errand: &Errand, ship_id: u64) -> Result<(Account, ShipDossier), Trouble> {
        let account = self.account(errand).await?;
        let has_battles = self.book(errand, account).await?.has_battles_in(ship_id);
        let dossier = errand.source.ship(account.id, ship_id, has_battles).await?;
        Ok((account, dossier))
    }

    async fn account(&self, errand: &Errand) -> Result<Account, Trouble> {
        let known = lock(&self.0.desk).account(&errand.player);
        if let Some(account) = known {
            return Ok(account);
        }
        let account = Account {
            region: errand.player.region,
            id: errand.source.account_id(&errand.player_name).await?,
        };
        self.turn_for(errand, |desk| {
            desk.with_account(errand.player.clone(), account)
        });
        Ok(account)
    }

    async fn book(&self, errand: &Errand, account: Account) -> Result<Arc<Book>, Trouble> {
        let known = lock(&self.0.desk).book(account);
        if let Some(book) = known {
            return Ok(book);
        }
        let book = Arc::new(self.history(account).await?);
        self.turn_for(errand, |desk| desk.with_book(account, Arc::clone(&book)));
        Ok(book)
    }

    async fn history(&self, account: Account) -> Result<Book, Trouble> {
        for delay in HISTORY_RETRY_DELAYS {
            if let Some(book) = self.saved_book(account).await {
                return Ok(book);
            }
            self.0.clock.sleep(delay).await;
        }
        self.saved_book(account).await.ok_or(Trouble::HistoryClosed)
    }

    async fn saved_book(&self, account: Account) -> Option<Book> {
        let folder = self.0.folder.clone();
        let read = move || store::read(&folder, account);
        match tauri::async_runtime::spawn_blocking(read).await {
            Ok(Ok(book)) => Some(book),
            Ok(Err(error)) => {
                log::warn!("could not open the ship log's history: {error}");
                None
            }
            Err(_) => None,
        }
    }

    async fn save(&self, account: Account) {
        let logger = self.clone();
        let write = move || {
            let _turn = lock(&logger.0.writing);
            let book = lock(&logger.0.desk).book(account);
            book.map_or(Ok(()), |book| {
                store::write(&logger.0.folder, account, &book)
            })
        };
        if let Ok(Err(error)) = tauri::async_runtime::spawn_blocking(write).await {
            log::warn!("could not save the ship log's history: {error}");
        }
    }

    async fn tally(&self, errand: &Errand) {
        let modes = self
            .seen_by(errand, Desk::modes_to_tally)
            .unwrap_or_default();
        let Some(account) = lock(&self.0.desk).account(&errand.player) else {
            return;
        };
        for mode in modes {
            let blocks = modes::splits(mode).all;
            match errand.source.every_ship(account.id, blocks).await {
                Ok(ships) => {
                    let ships = sheet::tallies(&ships, mode);
                    self.turn_for(errand, |desk| desk.tallied(account, mode, ships));
                }
                Err(trouble) => {
                    log::warn!("the ship log could not add up the account: {trouble:?}");
                    if !trouble.may_pass() {
                        return;
                    }
                }
            }
        }
    }
}
