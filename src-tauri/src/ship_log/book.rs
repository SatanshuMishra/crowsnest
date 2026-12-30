use std::collections::{BTreeMap, HashMap};

use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};

use crate::model::{StatMode, Totals};
use crate::modes;
use crate::ship_log::outing::Outing;
use crate::ship_log::sheet::{LogEntry, MODES, wire_time};
use crate::wg::dossier::{Dossier, ShipDossier};

const KEPT_ENTRIES: usize = 40;
const SESSION_GAP: Duration = Duration::hours(4);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub totals: Totals,
    pub draws: u64,
}

impl From<Dossier> for Standing {
    fn from(dossier: Dossier) -> Standing {
        Standing {
            totals: dossier.totals,
            draws: dossier.draws,
        }
    }
}

impl Standing {
    fn minus(self, earlier: Standing) -> Standing {
        Standing {
            totals: self.totals.minus(earlier.totals),
            draws: self.draws.saturating_sub(earlier.draws),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Page {
    pub last: Standing,
    pub last_battle_at: Option<i64>,
    pub session_start: Option<Totals>,
    pub entries: Vec<LogEntry>,
}

impl Page {
    fn opened(now: Standing, last_battle_at: Option<i64>) -> Page {
        Page {
            last: now,
            last_battle_at,
            session_start: Some(now.totals),
            entries: Vec::new(),
        }
    }

    fn in_a_session(self) -> Page {
        Page {
            session_start: self.session_start.or(Some(self.last.totals)),
            ..self
        }
    }

    fn between_sessions(self) -> Page {
        Page {
            session_start: None,
            entries: self
                .entries
                .into_iter()
                .map(|entry| LogEntry {
                    this_session: false,
                    ..entry
                })
                .collect(),
            ..self
        }
    }

    fn standing_at(self, now: Standing, last_battle_at: Option<i64>) -> Page {
        Page {
            last: now,
            last_battle_at,
            session_start: self
                .session_start
                .filter(|start| start.battles <= now.totals.battles)
                .or(Some(now.totals)),
            ..self
        }
    }

    fn listing(self, entry: LogEntry) -> Page {
        let entry = LogEntry {
            id: self.unused_id(entry.id),
            ..entry
        };
        Page {
            entries: std::iter::once(entry)
                .chain(self.entries)
                .take(KEPT_ENTRIES)
                .collect(),
            ..self
        }
    }

    fn unused_id(&self, wanted: String) -> String {
        let taken = |id: &String| self.entries.iter().any(|entry| entry.id == *id);
        if !taken(&wanted) {
            return wanted;
        }
        (2..)
            .map(|copy| format!("{wanted}#{copy}"))
            .find(|id| !taken(id))
            .unwrap_or(wanted)
    }
}

pub type ShipPages = HashMap<StatMode, Page>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Book {
    last_sortie_at: Option<i64>,
    ships: BTreeMap<u64, ShipPages>,
}

pub struct Check<'a> {
    pub dossier: &'a ShipDossier,
    pub now: OffsetDateTime,
    pub rate: &'a dyn Fn(StatMode, Totals) -> Option<f64>,
}

pub struct Reckoning {
    pub book: Book,
    pub uncounted: Vec<Outing>,
    pub counted: Vec<StatMode>,
}

impl Book {
    pub fn pages(&self, ship_id: u64) -> Option<&ShipPages> {
        self.ships.get(&ship_id)
    }

    pub fn has_battles_in(&self, ship_id: u64) -> bool {
        self.pages(ship_id)
            .is_some_and(|pages| pages.values().any(|page| page.last.totals.battles > 0))
    }

    fn last_battle_in(&self, ship_id: u64) -> Option<i64> {
        self.pages(ship_id)?
            .values()
            .filter_map(|page| page.last_battle_at)
            .max()
    }

    fn holds_in_its_session(&self, outing: &Outing) -> bool {
        self.last_sortie_at.is_some_and(|last| {
            last - outing.began_at.unix_timestamp() < SESSION_GAP.whole_seconds()
        })
    }

    pub fn with_sortie(self, started_at: OffsetDateTime) -> Book {
        let started_at = started_at.unix_timestamp();
        let opens_session = self
            .last_sortie_at
            .is_none_or(|last| started_at - last >= SESSION_GAP.whole_seconds());
        let ships = if opens_session {
            self.ships
                .into_iter()
                .map(|(ship_id, pages)| (ship_id, between_sessions(pages)))
                .collect()
        } else {
            self.ships
        };
        Book {
            last_sortie_at: self.last_sortie_at.max(Some(started_at)),
            ships,
        }
    }

    pub fn reckoned(self, check: &Check, outings: Vec<Outing>) -> Reckoning {
        let ship_id = check.dossier.ship_id;
        if check.dossier.last_battle_at < self.last_battle_in(ship_id) {
            return Reckoning {
                book: self,
                uncounted: outings,
                counted: Vec::new(),
            };
        }
        let pages = self.ships.get(&ship_id).cloned().unwrap_or_default();
        let in_session = |outing: &Outing| self.holds_in_its_session(outing);
        let nothing_yet = (ShipPages::new(), outings, Vec::new());
        let (pages, uncounted, counted) =
            MODES
                .into_iter()
                .fold(nothing_yet, |(turned, outings, counted), mode| {
                    let turn =
                        turned_page(pages.get(&mode).cloned(), mode, check, outings, &in_session);
                    (
                        with(turned, mode, turn.page),
                        turn.uncounted,
                        counted
                            .into_iter()
                            .chain(turn.found_battles.then_some(mode))
                            .collect(),
                    )
                });
        Reckoning {
            book: Book {
                ships: with(self.ships, ship_id, pages),
                ..self
            },
            uncounted,
            counted,
        }
    }
}

fn with<Map, Key, Value>(map: Map, key: Key, value: Value) -> Map
where
    Map: IntoIterator<Item = (Key, Value)> + FromIterator<(Key, Value)>,
{
    map.into_iter().chain([(key, value)]).collect()
}

fn between_sessions(pages: ShipPages) -> ShipPages {
    pages
        .into_iter()
        .map(|(mode, page)| (mode, page.between_sessions()))
        .collect()
}

struct Turn {
    page: Page,
    uncounted: Vec<Outing>,
    found_battles: bool,
}

fn turned_page(
    page: Option<Page>,
    mode: StatMode,
    check: &Check,
    outings: Vec<Outing>,
    in_session: &dyn Fn(&Outing) -> bool,
) -> Turn {
    let last_battle_at = check.dossier.last_battle_at;
    let now: Standing = check
        .dossier
        .sum(modes::splits(mode).all)
        .map(Standing::from)
        .unwrap_or_default();
    let Some(page) = page else {
        return Turn {
            page: Page::opened(now, last_battle_at),
            uncounted: outings
                .into_iter()
                .filter(|outing| outing.mode != mode || !outing.had_begun_by(last_battle_at))
                .collect(),
            found_battles: false,
        };
    };
    if now.totals.battles <= page.last.totals.battles {
        return Turn {
            page: page.standing_at(now, last_battle_at),
            uncounted: outings,
            found_battles: false,
        };
    }
    let gained = now.minus(page.last);
    let battles = gained.totals.battles;
    let (counted, uncounted) = if battles == 1 {
        without_the_counted_one(outings, mode, last_battle_at)
    } else {
        without_all_counted(outings, mode, last_battle_at)
    };
    let page = if counted.len() as u64 == battles && counted.iter().all(in_session) {
        page.in_a_session()
    } else {
        page
    };
    let own = counted.into_iter().next().filter(|_| battles == 1);
    let entry = log_entry(mode, check, gained, now, own, page.session_start.is_some());
    Turn {
        page: page.listing(entry).standing_at(now, last_battle_at),
        uncounted,
        found_battles: true,
    }
}

fn without_the_counted_one(
    outings: Vec<Outing>,
    mode: StatMode,
    last_battle_at: Option<i64>,
) -> (Vec<Outing>, Vec<Outing>) {
    let own = counted_outing(&outings, mode, last_battle_at).map(|index| outings[index].clone());
    outings
        .into_iter()
        .partition(|outing| own.as_ref() == Some(outing))
}

fn counted_outing(
    outings: &[Outing],
    mode: StatMode,
    last_battle_at: Option<i64>,
) -> Option<usize> {
    let counted = |outing: &Outing| outing.mode == mode && outing.may_be_counted(last_battle_at);
    let finished = |outing: &Outing| counted(outing) && outing.is_finished();
    if last_battle_at.is_none() {
        return outings.iter().position(finished);
    }
    outings
        .iter()
        .rposition(finished)
        .or_else(|| outings.iter().rposition(counted))
}

fn without_all_counted(
    outings: Vec<Outing>,
    mode: StatMode,
    last_battle_at: Option<i64>,
) -> (Vec<Outing>, Vec<Outing>) {
    outings
        .into_iter()
        .partition(|outing| outing.mode == mode && outing.may_be_counted(last_battle_at))
}

fn log_entry(
    mode: StatMode,
    check: &Check,
    gained: Standing,
    now: Standing,
    own: Option<Outing>,
    this_session: bool,
) -> LogEntry {
    let recorded = |value: u64| modes::splits(mode).records_damage.then_some(value);
    let totals = gained.totals;
    let (id, at, map) = match own {
        Some(outing) => (outing.battle_id, outing.started_at, Some(outing.map)),
        None => {
            let at = check
                .dossier
                .last_battle_at
                .and_then(|at| OffsetDateTime::from_unix_timestamp(at).ok())
                .unwrap_or(check.now);
            let id = format!("{}|{}", now.totals.battles, at.unix_timestamp());
            (id, wire_time(at), None)
        }
    };
    LogEntry {
        id,
        at,
        map,
        battles: totals.battles,
        wins: totals.wins,
        draws: gained.draws,
        survived: totals.survived,
        damage: recorded(totals.damage),
        frags: recorded(totals.frags),
        planes: totals.details.and_then(|details| recorded(details.planes)),
        xp: totals.xp,
        personal_rating: (check.rate)(mode, totals),
        rating_after: (check.rate)(mode, now.totals),
        this_session,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Totals;
    use crate::ship_log::outing::Stage;
    use crate::ship_log::samples::{SALEM, after, finished, noon, ship, won};

    fn check(book: Book, dossier: &ShipDossier, outings: Vec<Outing>) -> Reckoning {
        let rate = |_: StatMode, totals: Totals| Some(totals.battles as f64);
        book.reckoned(
            &Check {
                dossier,
                now: after(7_200),
                rate: &rate,
            },
            outings,
        )
    }

    fn salem(blocks: &[(&str, Dossier)]) -> ShipDossier {
        ship(SALEM, after(600), blocks)
    }

    fn book_with(battles: u64) -> Book {
        check(
            Book::default().with_sortie(noon()),
            &salem(&[("pvp", won(battles))]),
            Vec::new(),
        )
        .book
    }

    fn random(book: &Book) -> &Page {
        &book.pages(SALEM).unwrap()[&StatMode::Random]
    }

    type Row<'a> = (u64, Option<&'a str>, &'a str);

    fn rows(book: &Book) -> Vec<Row<'_>> {
        random(book)
            .entries
            .iter()
            .map(|entry| (entry.battles, entry.map.as_deref(), entry.at.as_str()))
            .collect()
    }

    const LAST_BATTLE: &str = "2026-12-30T12:10:00Z";

    #[test]
    fn new_battles_become_one_row_that_belongs_to_the_battle_waiting_for_it() {
        let own = |battle| finished(battle, noon());
        let ranked = Outing {
            mode: StatMode::Ranked,
            ..own("ranked")
        };
        let playing = Outing {
            stage: Stage::Playing,
            ..finished("on now", after(900))
        };
        let named: Row = (1, Some("map of first"), "start of first");
        let unnamed: Row = (1, None, LAST_BATTLE);
        let several: Row = (3, None, LAST_BATTLE);
        for (case, battles, waiting, expected, still_waiting) in [
            ("no new battle", 10, vec![own("first")], None, vec!["first"]),
            ("a correction", 9, vec![own("first")], None, vec!["first"]),
            (
                "its own battle",
                11,
                vec![own("first")],
                Some(named),
                vec![],
            ),
            ("nothing waiting", 11, vec![], Some(unnamed), vec![]),
            (
                "another mode waiting",
                11,
                vec![ranked.clone()],
                Some(unnamed),
                vec!["ranked"],
            ),
            (
                "one still being played",
                11,
                vec![playing.clone()],
                Some(unnamed),
                vec!["on now"],
            ),
            (
                "two waiting, the earlier counted",
                11,
                vec![own("first"), finished("second", after(1_500))],
                Some(named),
                vec!["second"],
            ),
            (
                "two waiting, the earlier never counted",
                11,
                vec![finished("lost", after(-1_500)), own("first")],
                Some(named),
                vec!["lost"],
            ),
            (
                "two waiting, the second begun soon after the first",
                11,
                vec![own("first"), finished("second", after(800))],
                Some(named),
                vec!["second"],
            ),
            (
                "one rejoined a minute after Wargaming dated it",
                11,
                vec![
                    finished("first", after(570)),
                    finished("rejoined", after(657)),
                ],
                Some((1, Some("map of rejoined"), "start of rejoined")),
                vec!["first"],
            ),
            (
                "one from soon before the battle still being played",
                11,
                vec![Outing {
                    stage: Stage::Playing,
                    ..finished("on now", after(800))
                }],
                Some(unnamed),
                vec!["on now"],
            ),
            (
                "one from before the battle waiting",
                11,
                vec![finished("later", after(1_500))],
                Some(unnamed),
                vec!["later"],
            ),
            (
                "several from before the battle waiting",
                13,
                vec![finished("later", after(1_500))],
                Some(several),
                vec!["later"],
            ),
            (
                "several at once",
                13,
                vec![own("first"), own("second"), ranked, playing],
                Some(several),
                vec!["ranked", "on now"],
            ),
        ] {
            let dossier = salem(&[("pvp", won(battles))]);
            let reckoning = check(book_with(10), &dossier, waiting);
            let left: Vec<&str> = reckoning
                .uncounted
                .iter()
                .map(|outing| outing.battle_id.as_str())
                .collect();
            assert_eq!(rows(&reckoning.book), Vec::from_iter(expected), "{case}");
            assert_eq!(left, still_waiting, "{case}");
            assert_eq!(!reckoning.counted.is_empty(), expected.is_some(), "{case}");
            assert_eq!(
                random(&reckoning.book).last.totals.battles,
                battles,
                "{case}"
            );
        }
    }

    #[test]
    fn a_battle_counted_while_its_result_is_still_on_screen_is_recognised() {
        let on_screen = Outing {
            stage: Stage::Playing,
            ..finished("first", noon())
        };
        let reckoning = check(book_with(10), &salem(&[("pvp", won(11))]), vec![on_screen]);
        assert_eq!(rows(&reckoning.book)[0].1, Some("map of first"));
        assert!(reckoning.uncounted.is_empty());
    }

    #[test]
    fn a_ship_is_only_remembered_when_it_is_first_seen_and_its_very_first_battle_is_a_row() {
        let unplayed = check(Book::default(), &ShipDossier::unplayed(SALEM), Vec::new());
        assert!(rows(&unplayed.book).is_empty());
        let first = check(
            unplayed.book,
            &salem(&[("pvp", won(1))]),
            vec![finished("first", noon())],
        );
        assert_eq!(
            rows(&first.book),
            [(1, Some("map of first"), "start of first")]
        );
    }

    #[test]
    fn the_first_numbers_of_a_ship_end_the_wait_for_the_battles_they_include() {
        let on_screen = Outing {
            stage: Stage::Playing,
            ..finished("still on screen", after(300))
        };
        let waiting = vec![
            finished("included", noon()),
            on_screen,
            finished("later", after(900)),
        ];
        let opened = check(Book::default(), &salem(&[("pvp", won(11))]), waiting);
        assert!(rows(&opened.book).is_empty());
        let left = opened.uncounted.iter();
        assert_eq!(
            left.map(|outing| outing.battle_id.as_str())
                .collect::<Vec<_>>(),
            ["later"]
        );
    }

    #[test]
    fn an_answer_older_than_the_last_one_changes_nothing() {
        let counted = check(book_with(10), &salem(&[("pvp", won(11))]), Vec::new()).book;
        let outdated = ship(SALEM, after(60), &[("pvp", won(10))]);
        let waiting = vec![finished("next", after(900))];
        let unmoved = check(counted.clone(), &outdated, waiting.clone());
        assert_eq!(unmoved.book, counted);
        assert_eq!(unmoved.uncounted, waiting);
        assert!(unmoved.counted.is_empty());
    }

    #[test]
    fn a_row_holds_what_that_battle_added() {
        let drawn = Dossier {
            totals: Totals {
                battles: 11,
                survived: 11,
                damage: won(10).totals.damage + 84_000,
                xp: won(10).totals.xp + 900,
                ..won(10).totals
            },
            draws: 1,
            ..won(10)
        };
        let after_draw = check(book_with(10), &salem(&[("pvp", drawn)]), Vec::new());
        let entry = &random(&after_draw.book).entries[0];
        assert_eq!((entry.wins, entry.draws, entry.survived), (0, 1, 1));
        assert_eq!(
            (entry.damage, entry.frags, entry.planes, entry.xp),
            (Some(84_000), Some(0), Some(0), 900)
        );
        assert_eq!(
            (entry.personal_rating, entry.rating_after),
            (Some(1.0), Some(11.0))
        );
    }

    #[test]
    fn operations_give_rows_without_damage_frags_or_planes() {
        let operation = |battles| Dossier {
            totals: Totals {
                battles,
                wins: battles,
                xp: battles * 1_000,
                ..Totals::default()
            },
            ..Dossier::default()
        };
        let before = salem(&[("oper_solo", operation(4)), ("oper_div", operation(2))]);
        let now = salem(&[("oper_solo", operation(4)), ("oper_div", operation(3))]);
        let book = check(Book::default(), &before, Vec::new()).book;
        let book = check(book, &now, Vec::new()).book;
        let entry = &book.pages(SALEM).unwrap()[&StatMode::Operations].entries[0];
        assert_eq!(
            (entry.damage, entry.frags, entry.planes),
            (None, None, None)
        );
        assert_eq!(
            (entry.battles, entry.wins, entry.draws, entry.xp),
            (1, 1, 0, 1_000)
        );
    }

    #[test]
    fn a_sortie_four_hours_after_the_last_opens_a_session_from_the_numbers_it_finds() {
        let played = check(book_with(10), &salem(&[("pvp", won(11))]), Vec::new()).book;
        assert!(random(&played).entries[0].this_session);

        let hours = |hours: f64| noon() + Duration::seconds_f64(hours * 3_600.0);
        let same = check(
            played.clone().with_sortie(hours(3.9)),
            &salem(&[("pvp", won(12))]),
            Vec::new(),
        )
        .book;
        let marks = |book: &Book| -> Vec<bool> {
            let entries = random(book).entries.iter();
            entries.map(|entry| entry.this_session).collect()
        };
        assert_eq!(marks(&same), [true, true]);
        assert_eq!(random(&same).session_start, Some(won(10).totals));

        let next = check(
            played.with_sortie(hours(4.0)),
            &salem(&[("pvp", won(12))]),
            Vec::new(),
        )
        .book;
        assert_eq!(marks(&next), [false, false]);
        assert_eq!(random(&next).session_start, Some(won(12).totals));
    }

    #[test]
    fn a_session_whose_first_numbers_arrive_after_its_first_battles_still_counts_them() {
        let evening = after(5 * 3_600);
        let own = |battle| finished(battle, evening);
        for (case, waiting, battles, this_session, start) in [
            ("its only battle", vec![own("first")], 11, true, 10),
            (
                "both its battles",
                vec![own("first"), own("second")],
                12,
                true,
                10,
            ),
            ("one of two not seen", vec![own("first")], 12, false, 12),
            (
                "one from the last session",
                vec![finished("noon", noon())],
                11,
                false,
                11,
            ),
        ] {
            let dossier = ship(SALEM, evening, &[("pvp", won(battles))]);
            let book = check(book_with(10).with_sortie(evening), &dossier, waiting).book;
            let page = random(&book);
            assert_eq!(page.entries[0].this_session, this_session, "{case}");
            assert_eq!(page.session_start, Some(won(start).totals), "{case}");
        }
    }

    #[test]
    fn a_correction_below_the_session_start_never_shows_a_session_of_fewer_than_no_battles() {
        let corrected = check(book_with(10), &salem(&[("pvp", won(8))]), Vec::new()).book;
        assert_eq!(random(&corrected).session_start, Some(won(8).totals));
    }

    #[test]
    fn the_newest_forty_rows_are_kept_and_each_has_its_own_id() {
        let once_more = |book: Book, battles| {
            check(
                book,
                &salem(&[("pvp", won(battles))]),
                vec![finished("same battle", noon())],
            )
            .book
        };
        let book = (11..=60).fold(book_with(10), once_more);
        let entries = &random(&book).entries;
        let ids: std::collections::BTreeSet<&str> =
            entries.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!((entries.len(), ids.len()), (40, 40));
        assert_eq!(entries[0].rating_after, Some(60.0));
        assert_eq!(entries[39].rating_after, Some(21.0));
    }
}
