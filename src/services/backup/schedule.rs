//! Machine-specific paths and history stay outside the portable database.
use super::{AppError, DatabaseState, create_locked, file_checksum, invalid};
use crate::models::backup::{BackupSummary, Entry, Frequency, Journal, Kind, Policy, Status};
use std::{
    fs,
    path::{Path, PathBuf},
};

const JOURNAL: &str = "backups.json";
const HISTORY_LIMIT: usize = 200;

fn read(db: &DatabaseState) -> Result<Journal, AppError> {
    let path = db.profile_dir().join(JOURNAL);
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Journal::default()),
        Err(e) => return Err(e.into()),
    };
    let log: Journal = serde_json::from_slice(&bytes).map_err(|_| {
        invalid("Nie można odczytać historii i ustawień kopii. Zachowano plik backups.json.")
    })?;
    check(&log.policy)?;
    Ok(log)
}

fn save(db: &DatabaseState, log: &Journal) -> Result<(), AppError> {
    let mut tmp = tempfile::NamedTempFile::new_in(db.profile_dir())?;
    serde_json::to_writer(&mut tmp, log)
        .map_err(|_| invalid("Nie można zapisać ustawień i historii kopii."))?;
    tmp.as_file().sync_all()?;
    tmp.persist(db.profile_dir().join(JOURNAL))
        .map_err(|e| e.error)?;
    Ok(())
}

pub(super) fn record(
    db: &DatabaseState,
    kind: Kind,
    summary: &BackupSummary,
) -> Result<(), AppError> {
    let mut log = read(db)?;
    append(&mut log, kind, summary, jiff::Timestamp::now().as_second());
    save(db, &log)
}

fn append(log: &mut Journal, kind: Kind, summary: &BackupSummary, completed: i64) {
    log.history.insert(
        0,
        Entry {
            kind,
            completed,
            summary: summary.clone(),
        },
    );
    log.history.truncate(HISTORY_LIMIT);
}

fn directory(db: &DatabaseState, policy: &Policy) -> PathBuf {
    policy
        .directory
        .clone()
        .unwrap_or_else(|| db.profile_dir().join("backups"))
}

fn local(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        path.is_absolute()
            && matches!(path.components().next(), Some(Component::Prefix(p))
            if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
    }
    #[cfg(not(windows))]
    path.is_absolute()
}

// A mapped Windows network share can also have a drive letter.
fn mounted_local(path: &Path) -> bool {
    if !local(path) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return false;
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return false;
        };
        let root = [u16::from(letter), 58, 92, 0];
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetDriveTypeW(root: *const u16) -> u32;
        }
        // SAFETY: root holds a live, NUL-terminated UTF-16 drive root for this call.
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        matches!(kind, 2 | 3 | 6) // removable disk, fixed disk or RAM disk
    }
    #[cfg(not(windows))]
    true
}

fn check(policy: &Policy) -> Result<(), AppError> {
    if !matches!(policy.keep, 3 | 7 | 14 | 30) {
        return Err(invalid("Wybierz limit 3, 7, 14 lub 30 kopii."));
    }
    if policy.directory.as_deref().is_some_and(|p| !local(p)) {
        return Err(invalid("Wybierz lokalny katalog kopii."));
    }
    Ok(())
}

fn destination(db: &DatabaseState, policy: &Policy) -> Result<PathBuf, AppError> {
    let dir = directory(db, policy);
    if !mounted_local(&dir) {
        return Err(invalid(
            "Podłącz lokalny dysk kopii lub wybierz inny katalog.",
        ));
    }
    if policy.directory.is_none() {
        fs::create_dir_all(&dir)?;
    }
    let full = dir.canonicalize()?;
    if !mounted_local(&full)
        || !full.is_dir()
        || full.starts_with(db.data_dir().canonicalize()?)
        || full.starts_with(db.recovery_dir().canonicalize()?)
        || full.starts_with(db.profile_dir().canonicalize()?.join("work"))
    {
        return Err(invalid(
            "Wybierz katalog lokalny poza danymi, plikami roboczymi i kopiami bezpieczeństwa.",
        ));
    }
    Ok(dir)
}

pub fn configure(db: &DatabaseState, policy: Policy) -> Result<(), AppError> {
    db.with_assets(|| {
        check(&policy)?;
        let mut log = read(db)?;
        if policy.frequency != Frequency::Off || policy.directory != log.policy.directory {
            let path = destination(db, &policy)?;
            tempfile::NamedTempFile::new_in(&path)?.close()?;
        }
        log.policy = policy;
        save(db, &log)
    })
}

fn unchanged(summary: &BackupSummary) -> bool {
    mounted_local(&summary.path)
        && fs::symlink_metadata(&summary.path)
            .is_ok_and(|m| m.is_file() && m.len() == summary.size_bytes)
        && file_checksum(&summary.path).is_ok_and(|hash| hash == summary.fingerprint)
}

pub fn status(db: &DatabaseState) -> Result<Status, AppError> {
    let journal = db.with_assets(|| read(db))?;
    let directory = directory(db, &journal.policy);
    let mut unavailable = 0;
    let valid = journal.history.iter().find(|e| {
        let ok = unchanged(&e.summary);
        if !ok {
            unavailable += 1;
        }
        ok
    });
    let last_verified = valid.map(|entry| super::local_time(&entry.summary.created_at_utc));
    Ok(Status {
        journal,
        directory,
        last_verified,
        unavailable,
    })
}

// The caller holds the assets lock. Never scan a user directory for deletions.
// Only matching, previously verified files in the active destination qualify.
fn prune(log: &mut Journal, dir: &Path) -> Result<(), AppError> {
    let mut kept = 0;
    let mut failure = false;
    log.history.retain(|entry| {
        let path = &entry.summary.path;
        if entry.kind != Kind::Automatic
            || path.parent() != Some(dir)
            || !path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("dzg-auto-") && n.ends_with(".zip"))
        {
            return true;
        }
        if !unchanged(&entry.summary) {
            return true;
        }
        if kept < log.policy.keep {
            kept = kept.saturating_add(1);
            return true;
        }
        if fs::remove_file(path).is_err() {
            failure = true;
            return true;
        }
        false
    });
    if failure {
        return Err(invalid(
            "Kopia powstała. Nie udało się usunąć części starszych kopii automatycznych.",
        ));
    }
    Ok(())
}

pub fn run_due(db: &DatabaseState) -> Result<bool, AppError> {
    run_at(db, jiff::Timestamp::now().as_second())
}

fn run_at(db: &DatabaseState, now: i64) -> Result<bool, AppError> {
    db.with_assets(|| {
        let mut log = read(db)?;
        let interval = match log.policy.frequency {
            Frequency::Off => return Ok(false),
            Frequency::Hourly => 3600,
            Frequency::Daily => 86400,
            Frequency::Weekly => 604800,
        };
        let dir = destination(db, &log.policy)?;
        if let Some(last) = log
            .history
            .iter()
            .find(|e| e.kind == Kind::Automatic && e.summary.path.parent() == Some(&dir))
            && (0..interval).contains(&now.saturating_sub(last.completed))
            && fs::symlink_metadata(&last.summary.path)
                .is_ok_and(|m| m.is_file() && m.len() == last.summary.size_bytes)
        {
            return Ok(false);
        }
        let path = dir.join(format!("dzg-auto-{now}.zip"));
        let summary = db.with_connection(|c| create_locked(db, c, &path))?;
        append(&mut log, Kind::Automatic, &summary, now);
        save(db, &log)?;
        let result = prune(&mut log, &dir);
        save(db, &log)?;
        result?;
        Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::backup::{create_backup, inspect_backup};

    #[test]
    fn hourly_daily_weekly_off_restart_and_clock_changes() {
        let temp = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(temp.path().into()).unwrap();
        let mut policy = Policy::default();
        for (index, (freq, delta)) in [
            (Frequency::Hourly, 3600),
            (Frequency::Daily, 86400),
            (Frequency::Weekly, 604800),
        ]
        .into_iter()
        .enumerate()
        {
            policy.frequency = freq;
            configure(&db, policy.clone()).unwrap();
            let start = 1_800_000_000 + (index as i64) * 1_000_000;
            assert!(run_at(&db, start).unwrap());
            assert!(!run_at(&db, start + delta - 1).unwrap());
            assert!(run_at(&db, start + delta).unwrap());
        }
        assert!(run_at(&db, 1_799_999_999).unwrap());
        policy.frequency = Frequency::Off;
        configure(&db, policy.clone()).unwrap();
        drop(db);
        let reopened = DatabaseState::open(temp.path().into()).unwrap();
        assert_eq!(status(&reopened).unwrap().journal.policy, policy);
        assert!(!run_at(&reopened, 2_000_000_000).unwrap());
    }

    #[test]
    fn retention_protects_manual_foreign_modified_and_unavailable_archives() {
        let temp = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(temp.path().join("profile")).unwrap();
        let dir = temp.path().join("custom");
        fs::create_dir(&dir).unwrap();
        let policy = Policy {
            directory: Some(dir.clone()),
            frequency: Frequency::Hourly,
            keep: 3,
        };
        configure(&db, policy).unwrap();
        let manual = create_backup(&db, dir.join("dzg-auto-manual.zip")).unwrap();
        let foreign = dir.join("dzg-auto-999.zip");
        fs::write(&foreign, b"preserve").unwrap();
        for i in 1..=4 {
            assert!(run_at(&db, i * 3600).unwrap());
        }
        assert!(!dir.join("dzg-auto-3600.zip").exists());
        let modified = dir.join("dzg-auto-7200.zip");
        fs::write(&modified, b"unrelated").unwrap();
        assert!(run_at(&db, 5 * 3600).unwrap());
        assert_eq!(fs::read(modified).unwrap(), b"unrelated");
        assert_eq!(fs::read(foreign).unwrap(), b"preserve");
        assert_eq!(
            inspect_backup(&manual.path).unwrap().fingerprint,
            manual.fingerprint
        );
        let latest = status(&db).unwrap().journal.history[0].summary.path.clone();
        let len = fs::metadata(&latest).unwrap().len();
        fs::write(&latest, vec![0; len as usize]).unwrap();
        let info = status(&db).unwrap();
        assert_eq!(info.unavailable, 1);
        assert!(info.last_verified.is_some());
        fs::remove_file(latest).unwrap();
        assert!(run_at(&db, 5 * 3600 + 10).unwrap());
        fs::rename(&dir, temp.path().join("disconnected")).unwrap();
        assert!(run_at(&db, 6 * 3600 + 10).is_err());
        assert!(!dir.exists());
        assert!(status(&db).unwrap().last_verified.is_none());
    }

    #[test]
    fn invalid_schedule_and_parallel_checks_do_not_duplicate_or_overwrite() {
        let temp = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(temp.path().to_owned()).unwrap();
        for path in [
            db.data_dir(),
            db.assets_dir(),
            db.recovery_dir(),
            Path::new("relative"),
        ] {
            assert!(
                configure(
                    &db,
                    Policy {
                        directory: Some(path.into()),
                        ..Default::default()
                    }
                )
                .is_err()
            );
        }
        assert!(
            configure(
                &db,
                Policy {
                    keep: 0,
                    ..Default::default()
                }
            )
            .is_err()
        );
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| run_at(&db, 100).unwrap());
            }
        });
        let info = status(&db).unwrap();
        assert_eq!(info.journal.history.len(), 1);
        assert_eq!(fs::read_dir(&info.directory).unwrap().count(), 1);
        let file = db.profile_dir().join(JOURNAL);
        fs::write(&file, b"{broken").unwrap();
        assert!(run_at(&db, 90000).is_err());
        assert_eq!(fs::read(&file).unwrap(), b"{broken");
        assert!(info.journal.history[0].summary.path.exists());
    }
}
