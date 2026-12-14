use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::de::IgnoredAny;
use serde_json::Value;

pub const LIBRARY_FILE: &str = "chart-plans.json";
pub const LIBRARY_LIMIT: usize = 20 * 1024 * 1024;
pub const IMAGE_LIMIT: usize = 50 * 1024 * 1024;
const ENCODED_IMAGE_LIMIT: usize = IMAGE_LIMIT.div_ceil(3) * 4;
pub const ARCHIVE_LIMIT: usize = 200 * 1024 * 1024;
const ENCODED_ARCHIVE_LIMIT: usize = ARCHIVE_LIMIT.div_ceil(3) * 4;
const BACKUP_SUFFIX: &str = ".bak";
const SET_ASIDE_SUFFIX: &str = ".unreadable-";
const STAGING_SUFFIX: &str = ".tmp";
const PNG_EXTENSION: &str = "png";
const PNG_DATA_URL: &str = "data:image/png;base64,";
const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
const ZIP_EXTENSION: &str = "zip";
const ZIP_DATA_URL: &str = "data:application/zip;base64,";
const ZIP_SIGNATURE: [u8; 4] = [b'P', b'K', 0x03, 0x04];

struct Payload {
    extension: &'static str,
    data_url: &'static str,
    signature: &'static [u8],
    encoded_limit: usize,
    limit: usize,
    wrong_path: PlanError,
    too_large: PlanError,
    wrong_content: PlanError,
}

const PNG_PAYLOAD: Payload = Payload {
    extension: PNG_EXTENSION,
    data_url: PNG_DATA_URL,
    signature: &PNG_SIGNATURE,
    encoded_limit: ENCODED_IMAGE_LIMIT,
    limit: IMAGE_LIMIT,
    wrong_path: PlanError::NotPngPath,
    too_large: PlanError::ImageTooLarge,
    wrong_content: PlanError::NotPngImage,
};

const ZIP_PAYLOAD: Payload = Payload {
    extension: ZIP_EXTENSION,
    data_url: ZIP_DATA_URL,
    signature: &ZIP_SIGNATURE,
    encoded_limit: ENCODED_ARCHIVE_LIMIT,
    limit: ARCHIVE_LIMIT,
    wrong_path: PlanError::NotZipPath,
    too_large: PlanError::ArchiveTooLarge,
    wrong_content: PlanError::NotZipArchive,
};

static STAGING_COUNT: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    #[error("Crowsnest could not read your saved plans.")]
    LibraryUnreadable,
    #[error("Your plans are too large to save. Remove some pages and try again.")]
    LibraryTooLarge,
    #[error(
        "Crowsnest could not save your plans. Check that there is free disk space and try again."
    )]
    LibraryNotSaved,
    #[error("Pictures can only be saved as PNG files. Choose a file name ending in .png.")]
    NotPngPath,
    #[error("The picture is too large to save.")]
    ImageTooLarge,
    #[error("The picture could not be saved because it is not a PNG image.")]
    NotPngImage,
    #[error("Crowsnest could not save the picture there. Choose another folder and try again.")]
    ImageNotSaved,
    #[error("Picture sets can only be saved as ZIP files. Choose a file name ending in .zip.")]
    NotZipPath,
    #[error("The pictures are too large to save together. Pick fewer plans and try again.")]
    ArchiveTooLarge,
    #[error("The pictures could not be saved because the file is not a ZIP archive.")]
    NotZipArchive,
    #[error("Crowsnest could not save the pictures there. Choose another folder and try again.")]
    ArchiveNotSaved,
}

pub fn read_library(path: &Path) -> Result<Value, PlanError> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes).or_else(|error| {
            log::warn!("the saved plans are unreadable, reading their backup instead: {error}");
            read_backup(path)
        }),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Value::Null),
        Err(error) => {
            log::warn!("could not read the saved plans: {error}");
            Err(PlanError::LibraryUnreadable)
        }
    }
}

fn read_backup(path: &Path) -> Result<Value, PlanError> {
    fs::read(backup_path(path))
        .map_err(|error| error.to_string())
        .and_then(|bytes| serde_json::from_slice(&bytes).map_err(|error| error.to_string()))
        .map_err(|error| {
            log::warn!("the backup of the saved plans is unreadable too: {error}");
            PlanError::LibraryUnreadable
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviousPlans {
    Replace,
    SetAside,
}

pub fn save_library(
    path: &Path,
    previous: PreviousPlans,
    library: &Value,
) -> Result<(), PlanError> {
    let bytes = serde_json::to_vec(library).map_err(|error| {
        log::warn!("could not encode the plans: {error}");
        PlanError::LibraryNotSaved
    })?;
    if bytes.len() > LIBRARY_LIMIT {
        return Err(PlanError::LibraryTooLarge);
    }
    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| match previous {
            PreviousPlans::SetAside => set_aside(path),
            PreviousPlans::Replace => Ok(()),
        })
        .and_then(|()| keep_backup(path))
        .and_then(|()| write_atomically(path, &bytes))
        .map_err(|error| {
            log::warn!("could not save the plans: {error}");
            PlanError::LibraryNotSaved
        })
}

pub fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, BACKUP_SUFFIX)
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let name: OsString = [path.file_name().unwrap_or_default(), suffix.as_ref()]
        .into_iter()
        .collect();
    path.with_file_name(name)
}

fn set_aside(path: &Path) -> io::Result<()> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    let suffix = format!("{SET_ASIDE_SUFFIX}{stamp}");
    [path.to_path_buf(), backup_path(path)]
        .iter()
        .try_for_each(|kept| copy_if_present(kept, &with_suffix(kept, &suffix)))
}

fn copy_if_present(from: &Path, to: &Path) -> io::Result<()> {
    match fs::copy(from, to) {
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn keep_backup(path: &Path) -> io::Result<()> {
    match fs::read(path) {
        Ok(previous) if serde_json::from_slice::<IgnoredAny>(&previous).is_ok() => {
            write_atomically(&backup_path(path), &previous)
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn save_image(path: &Path, png_base64: &str) -> Result<(), PlanError> {
    let png = decoded_payload(&PNG_PAYLOAD, path, png_base64)?;
    write_atomically(path, &png).map_err(|error| {
        log::warn!("could not save a Chart room picture: {error}");
        PlanError::ImageNotSaved
    })
}

pub fn save_zip(path: &Path, zip_base64: &str) -> Result<(), PlanError> {
    let archive = decoded_payload(&ZIP_PAYLOAD, path, zip_base64)?;
    write_atomically(path, &archive).map_err(|error| {
        log::warn!("could not save a Chart room picture set: {error}");
        PlanError::ArchiveNotSaved
    })
}

fn has_absolute_path_with_extension(path: &Path, expected: &str) -> bool {
    path.is_absolute()
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case(expected))
}

fn decoded_payload(kind: &Payload, path: &Path, base64: &str) -> Result<Vec<u8>, PlanError> {
    if !has_absolute_path_with_extension(path, kind.extension) {
        return Err(kind.wrong_path);
    }
    let encoded = base64.trim();
    let encoded = encoded.strip_prefix(kind.data_url).unwrap_or(encoded);
    if encoded.len() > kind.encoded_limit {
        return Err(kind.too_large);
    }
    let bytes = STANDARD.decode(encoded).map_err(|_| kind.wrong_content)?;
    if bytes.len() > kind.limit {
        return Err(kind.too_large);
    }
    if !bytes.starts_with(kind.signature) {
        return Err(kind.wrong_content);
    }
    Ok(bytes)
}

fn write_atomically(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let staging = staging_path(path);
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staging)?;
    let saved = fill(file, bytes).and_then(|()| fs::rename(&staging, path));
    if saved.is_err() {
        let _ = fs::remove_file(&staging);
    }
    saved
}

fn fill(mut file: File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

fn staging_path(path: &Path) -> PathBuf {
    let count = STAGING_COUNT.fetch_add(1, Ordering::Relaxed);
    with_suffix(path, &format!(".{}-{count}{STAGING_SUFFIX}", process::id()))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use serde_json::json;

    use super::*;

    const PNG: [u8; 12] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];

    fn file_names(dir: &Path) -> BTreeSet<String> {
        fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn stored(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn saving_plans_keeps_the_previous_save_as_the_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LIBRARY_FILE);
        save_library(
            &path,
            PreviousPlans::Replace,
            &json!({"version": 1, "plans": {"a": 1}}),
        )
        .unwrap();
        assert_eq!(
            file_names(dir.path()),
            BTreeSet::from([LIBRARY_FILE.to_owned()])
        );
        save_library(
            &path,
            PreviousPlans::Replace,
            &json!({"version": 1, "plans": {"b": 2}}),
        )
        .unwrap();
        assert_eq!(
            read_library(&path),
            Ok(json!({"version": 1, "plans": {"b": 2}}))
        );
        assert_eq!(
            stored(&backup_path(&path)),
            json!({"version": 1, "plans": {"a": 1}})
        );
        let backup_name = backup_path(&path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert_eq!(
            file_names(dir.path()),
            BTreeSet::from([LIBRARY_FILE.to_owned(), backup_name])
        );
    }

    #[test]
    fn a_set_aside_save_keeps_the_rejected_plans_and_their_backup_for_good() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LIBRARY_FILE);
        fs::write(&path, json!({"version": 99}).to_string()).unwrap();
        fs::write(backup_path(&path), json!({"version": 98}).to_string()).unwrap();
        save_library(
            &path,
            PreviousPlans::SetAside,
            &json!({"version": 1, "plans": {"a": 1}}),
        )
        .unwrap();
        save_library(
            &path,
            PreviousPlans::Replace,
            &json!({"version": 1, "plans": {"b": 2}}),
        )
        .unwrap();
        save_library(
            &path,
            PreviousPlans::Replace,
            &json!({"version": 1, "plans": {"c": 3}}),
        )
        .unwrap();
        let kept = |prefix: &str| {
            file_names(dir.path())
                .into_iter()
                .find(|name| name.starts_with(prefix))
                .map(|name| stored(&dir.path().join(name)))
        };
        assert_eq!(
            kept("chart-plans.json.unreadable-"),
            Some(json!({"version": 99}))
        );
        assert_eq!(
            kept("chart-plans.json.bak.unreadable-"),
            Some(json!({"version": 98}))
        );
        assert_eq!(stored(&path), json!({"version": 1, "plans": {"c": 3}}));
    }

    #[test]
    fn plans_never_saved_read_as_nothing() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            read_library(&dir.path().join(LIBRARY_FILE)),
            Ok(Value::Null)
        );
    }

    #[test]
    fn unreadable_plans_are_read_from_their_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LIBRARY_FILE);
        fs::write(&path, "cut short").unwrap();
        assert_eq!(read_library(&path), Err(PlanError::LibraryUnreadable));
        fs::write(backup_path(&path), json!({"version": 1}).to_string()).unwrap();
        assert_eq!(read_library(&path), Ok(json!({"version": 1})));
    }

    #[test]
    fn an_unreadable_previous_save_never_replaces_a_good_backup() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LIBRARY_FILE);
        fs::write(&path, "cut short").unwrap();
        fs::write(backup_path(&path), json!({"version": 1}).to_string()).unwrap();
        save_library(
            &path,
            PreviousPlans::Replace,
            &json!({"version": 1, "plans": {}}),
        )
        .unwrap();
        assert_eq!(stored(&path), json!({"version": 1, "plans": {}}));
        assert_eq!(stored(&backup_path(&path)), json!({"version": 1}));
    }

    #[test]
    fn plans_over_twenty_megabytes_are_refused_and_the_saved_plans_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LIBRARY_FILE);
        save_library(&path, PreviousPlans::Replace, &json!({"version": 1})).unwrap();
        let oversized = json!({"version": 1, "notes": "x".repeat(LIBRARY_LIMIT)});
        assert_eq!(
            save_library(&path, PreviousPlans::Replace, &oversized),
            Err(PlanError::LibraryTooLarge)
        );
        assert_eq!(stored(&path), json!({"version": 1}));
        assert_eq!(
            file_names(dir.path()),
            BTreeSet::from([LIBRARY_FILE.to_owned()])
        );
    }

    #[test]
    fn a_png_is_written_whole_to_a_png_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Plan.PNG");
        fs::write(&path, "an older picture").unwrap();
        save_image(&path, &STANDARD.encode(PNG)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), PNG);
        let from_data_url = dir.path().join("plan-2.png");
        let data_url = format!("{PNG_DATA_URL}{}", STANDARD.encode(PNG));
        save_image(&from_data_url, &data_url).unwrap();
        assert_eq!(fs::read(&from_data_url).unwrap(), PNG);
        assert_eq!(
            file_names(dir.path()),
            BTreeSet::from(["Plan.PNG".to_owned(), "plan-2.png".to_owned()])
        );
    }

    #[test]
    fn pictures_go_only_to_absolute_png_paths() {
        let dir = tempfile::tempdir().unwrap();
        let encoded = STANDARD.encode(PNG);
        for path in [
            dir.path().join("plan.jpg"),
            dir.path().join("plan"),
            dir.path().join("plan.png.txt"),
            PathBuf::from("plan.png"),
        ] {
            assert_eq!(save_image(&path, &encoded), Err(PlanError::NotPngPath));
        }
        assert!(file_names(dir.path()).is_empty());
    }

    #[test]
    fn pictures_that_are_not_png_images_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.png");
        let gif = STANDARD.encode("GIF89a and more");
        assert_eq!(save_image(&path, &gif), Err(PlanError::NotPngImage));
        assert_eq!(
            save_image(&path, "not base64 at all!"),
            Err(PlanError::NotPngImage)
        );
        assert!(file_names(dir.path()).is_empty());
    }

    #[test]
    fn pictures_over_fifty_megabytes_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plan.png");
        let oversized = "A".repeat(ENCODED_IMAGE_LIMIT + 4);
        assert_eq!(save_image(&path, &oversized), Err(PlanError::ImageTooLarge));
        assert!(file_names(dir.path()).is_empty());
    }

    const ZIP: [u8; 8] = [b'P', b'K', 0x03, 0x04, 0, 0, 0, 0];

    #[test]
    fn a_zip_is_written_whole_to_a_zip_path() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Plans.ZIP");
        fs::write(&path, "an older archive").unwrap();
        save_zip(&path, &STANDARD.encode(ZIP)).unwrap();
        assert_eq!(fs::read(&path).unwrap(), ZIP);
        let from_data_url = dir.path().join("plans-2.zip");
        let data_url = format!("{ZIP_DATA_URL}{}", STANDARD.encode(ZIP));
        save_zip(&from_data_url, &data_url).unwrap();
        assert_eq!(fs::read(&from_data_url).unwrap(), ZIP);
        assert_eq!(
            file_names(dir.path()),
            BTreeSet::from(["Plans.ZIP".to_owned(), "plans-2.zip".to_owned()])
        );
    }

    #[test]
    fn archives_go_only_to_absolute_zip_paths() {
        let dir = tempfile::tempdir().unwrap();
        let encoded = STANDARD.encode(ZIP);
        for path in [
            dir.path().join("plans.png"),
            dir.path().join("plans"),
            dir.path().join("plans.zip.txt"),
            PathBuf::from("plans.zip"),
        ] {
            assert_eq!(save_zip(&path, &encoded), Err(PlanError::NotZipPath));
        }
        assert!(file_names(dir.path()).is_empty());
    }

    #[test]
    fn archives_that_are_not_zip_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plans.zip");
        let png = STANDARD.encode(PNG);
        assert_eq!(save_zip(&path, &png), Err(PlanError::NotZipArchive));
        assert_eq!(
            save_zip(&path, "not base64 at all!"),
            Err(PlanError::NotZipArchive)
        );
        assert!(file_names(dir.path()).is_empty());
    }

    #[test]
    fn archives_over_two_hundred_megabytes_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("plans.zip");
        let oversized = "A".repeat(ENCODED_ARCHIVE_LIMIT + 4);
        assert_eq!(save_zip(&path, &oversized), Err(PlanError::ArchiveTooLarge));
        assert!(file_names(dir.path()).is_empty());
    }
}
