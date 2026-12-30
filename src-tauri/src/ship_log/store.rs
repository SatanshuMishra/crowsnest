use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::Region;
use crate::settings::write_atomically;
use crate::ship_log::book::Book;

const FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Account {
    pub region: Region,
    pub id: u64,
}

#[derive(Serialize)]
struct Written<'a> {
    version: u32,
    book: &'a Book,
}

#[derive(Deserialize)]
struct Versioned {
    version: u32,
}

#[derive(Deserialize)]
struct Read {
    book: Book,
}

#[derive(Debug, thiserror::Error)]
enum Unreadable {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("{0}")]
    Parse(#[from] serde_json::Error),
    #[error("its format version {0} is unknown")]
    Version(u32),
}

pub fn read(folder: &Path, account: Account) -> io::Result<Book> {
    let path = book_path(folder, account);
    match parsed(&path) {
        Ok(book) => Ok(book),
        Err(Unreadable::Io(error)) => Err(error),
        Err(unusable) => {
            log::warn!("could not use the ship log's history: {unusable}; starting a new one");
            fs::rename(&path, path.with_extension("json.unreadable"))?;
            Ok(Book::default())
        }
    }
}

pub fn write(folder: &Path, account: Account, book: &Book) -> io::Result<()> {
    let written = Written {
        version: FORMAT_VERSION,
        book,
    };
    let bytes = serde_json::to_vec(&written).map_err(io::Error::other)?;
    write_atomically(&book_path(folder, account), &bytes)
}

fn parsed(path: &Path) -> Result<Book, Unreadable> {
    let bytes = match fs::read(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Book::default()),
        outcome => outcome?,
    };
    let Versioned { version } = serde_json::from_slice(&bytes)?;
    if version != FORMAT_VERSION {
        return Err(Unreadable::Version(version));
    }
    let Read { book } = serde_json::from_slice(&bytes)?;
    Ok(book)
}

fn book_path(folder: &Path, account: Account) -> PathBuf {
    let region = match account.region {
        Region::Eu => "eu",
        Region::Na => "na",
        Region::Asia => "asia",
    };
    folder.join(format!("{region}-{}.json", account.id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StatMode;
    use crate::ship_log::book::Check;
    use crate::ship_log::samples::{SALEM, after, finished, noon, ship, won};

    const ACCOUNT: Account = Account {
        region: Region::Na,
        id: 1_019_563_719,
    };

    fn history() -> Book {
        [won(10), won(11)]
            .into_iter()
            .fold(Book::default().with_sortie(noon()), |book, dossier| {
                let dossier = ship(SALEM, after(600), &[("pvp", dossier)]);
                let check = Check {
                    dossier: &dossier,
                    now: after(900),
                    rate: &|_, _| Some(1_234.5),
                };
                book.reckoned(&check, vec![finished("first", noon())]).book
            })
    }

    #[test]
    fn an_account_s_history_reads_back_from_its_own_file() {
        let folder = tempfile::tempdir().unwrap();
        write(folder.path(), ACCOUNT, &history()).unwrap();
        assert!(folder.path().join("na-1019563719.json").is_file());
        let read_back = read(folder.path(), ACCOUNT).unwrap();
        assert_eq!(read_back, history());
        let pages = read_back.pages(SALEM).unwrap();
        assert_eq!(pages[&StatMode::Random].entries.len(), 1);
        let neighbour = Account {
            region: Region::Eu,
            ..ACCOUNT
        };
        assert_eq!(read(folder.path(), neighbour).unwrap(), Book::default());
    }

    #[test]
    fn a_file_that_cannot_be_used_is_set_aside_and_a_new_history_begins() {
        for unusable in [
            "not json",
            r#"{"version":99,"book":{}}"#,
            r#"{"version":1}"#,
        ] {
            let folder = tempfile::tempdir().unwrap();
            fs::write(folder.path().join("na-1019563719.json"), unusable).unwrap();
            let begun = read(folder.path(), ACCOUNT).unwrap();
            assert_eq!(begun, Book::default(), "{unusable}");
            write(folder.path(), ACCOUNT, &history()).unwrap();
            let read_back = read(folder.path(), ACCOUNT).unwrap();
            assert_eq!(read_back, history(), "{unusable}");
            let aside = folder.path().join("na-1019563719.json.unreadable");
            assert_eq!(fs::read_to_string(aside).unwrap(), unusable);
        }
    }

    #[test]
    fn a_file_that_cannot_be_opened_is_an_error_and_not_an_empty_history() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("na-1019563719.json")).unwrap();
        assert!(read(folder.path(), ACCOUNT).is_err());
    }
}
