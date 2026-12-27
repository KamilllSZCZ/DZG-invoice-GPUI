use dualzone_garage_lib::{
    db::DatabaseState,
    models::{
        backup::{Frequency, Kind, Policy},
        invoice::Draft,
    },
    services::{
        backup::{self, schedule},
        invoices, recovery,
    },
};
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{Duration, Instant},
};

fn setup() -> (tempfile::TempDir, DatabaseState) {
    let dir = tempfile::tempdir().unwrap();
    let db = DatabaseState::open_single_instance(dir.path().join("profile")).unwrap();
    (dir, db)
}

#[test]
fn full_database_and_read_only_session_preserve_the_manual_draft() {
    let (_temp, db) = setup();
    let original = Draft::default();
    let id = invoices::save(&db, None, &original).unwrap();
    let mut edit = original.clone();
    edit.notes = "Test".repeat(16000);
    db.with_connection(|c| {
        let pages: i64 = c.query_row("PRAGMA page_count", [], |r| r.get(0))?;
        let limit: i64 =
            c.query_row(&format!("PRAGMA max_page_count={pages}"), [], |r| r.get(0))?;
        assert_eq!(limit, pages);
        Ok(())
    })
    .unwrap();
    let err = invoices::save(&db, Some(id), &edit).unwrap_err();
    assert!(err.message.contains("full"), "{err}");
    assert_eq!(invoices::draft(&db, id).unwrap(), original);
    db.with_connection(|c| {
        c.execute_batch("PRAGMA max_page_count=1000000; PRAGMA query_only=ON;")?;
        Ok(())
    })
    .unwrap();
    edit.notes = "Zmiana".into();
    assert!(invoices::save(&db, Some(id), &edit).is_err());
    assert_eq!(invoices::draft(&db, id).unwrap(), original);
    db.with_connection(|c| {
        c.execute_batch("PRAGMA query_only=OFF")?;
        Ok(())
    })
    .unwrap();
    invoices::save(&db, Some(id), &edit).unwrap();
    assert_eq!(backup::check_integrity(&db).unwrap().drafts, 1);
}

#[test]
fn damaged_or_empty_database_is_preserved_and_archive_can_move_to_another_pc() {
    let (temp, db) = setup();
    let draft = Draft {
        notes: "Test przeniesienia".into(),
        ..Default::default()
    };
    let id = invoices::save(&db, None, &draft).unwrap();
    let zip = backup::create_backup(&db, temp.path().join("export.zip")).unwrap();
    assert_eq!(zip.contents.drafts, 1);
    assert_eq!(zip.contents.invoices, 0);
    let path = db.data_dir().join("app.sqlite");
    let profile = db.profile_dir().to_owned();
    drop(db);
    for bytes in [b"invalid sqlite header".as_slice(), b""] {
        fs::write(&path, bytes).unwrap();
        assert!(DatabaseState::open_single_instance(profile.clone()).is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }
    fs::remove_file(&path).unwrap();
    assert!(DatabaseState::open_single_instance(profile).is_err());
    assert!(!path.exists());
    let other = DatabaseState::open_single_instance(temp.path().join("other")).unwrap();
    let policy = Policy {
        frequency: Frequency::Off,
        keep: 14,
        ..Default::default()
    };
    schedule::configure(&other, policy.clone()).unwrap();
    let info = backup::inspect_local(&other, &zip.path).unwrap();
    let result = backup::restore_backup(&other, zip.path, true, &info.fingerprint).unwrap();
    let log = schedule::status(&other).unwrap().journal;
    assert_eq!(log.policy, policy);
    assert_eq!(log.history.len(), 1);
    assert_eq!(log.history[0].kind, Kind::BeforeRestore);
    assert_eq!(log.history[0].summary.path, result.recovery_backup_path);
    assert_eq!(invoices::draft(&other, id).unwrap(), draft);
    assert_eq!(backup::check_integrity(&other).unwrap().drafts, 1);
}

#[test]
fn index_damage_and_document_mismatch_prevent_publication() {
    let (dir, db) = setup();
    let id = invoices::save(&db, None, &Draft::default()).unwrap();
    db.with_connection(|c| {
        c.execute("UPDATE invoices SET customer='changed' WHERE id=?1", [id])?;
        Ok(())
    })
    .unwrap();
    assert!(backup::check_integrity(&db).is_err());
    let dest = dir.path().join("failed.zip");
    assert!(backup::create_backup(&db, dest.clone()).is_err());
    assert!(!dest.exists());
    assert!(schedule::status(&db).unwrap().journal.history.is_empty());
    assert_eq!(
        fs::read_dir(db.profile_dir().join("work")).unwrap().count(),
        0
    );
    invoices::save(&db, Some(id), &Draft::default()).unwrap();
    assert!(backup::check_integrity(&db).is_ok());
    db.with_connection(|c| {
        c.execute_batch("DROP INDEX invoices_date")?;
        Ok(())
    })
    .unwrap();
    assert!(backup::check_integrity(&db).is_err());
    assert!(backup::create_backup(&db, dest.clone()).is_err());
    assert!(!dest.exists());
    assert!(
        !fs::read_dir(dir.path()).unwrap().any(|e| e
            .unwrap()
            .path()
            .extension()
            .is_some_and(|s| s == "part"))
    );
}

#[test]
fn upgrade_requires_verified_pre_migration_copy_and_runs_only_once() {
    let (temp, db) = setup();
    let id = invoices::save(&db, None, &Draft::default()).unwrap();
    let profile = db.profile_dir().to_owned();
    db.with_connection(|c| {
        c.execute_batch(
            "DROP TABLE draft_recovery; DROP TABLE period_counters; PRAGMA user_version=5;",
        )?;
        Ok(())
    })
    .unwrap();
    drop(db);
    let blocked = profile.join("work");
    fs::write(&blocked, b"not a directory").unwrap();
    assert!(DatabaseState::open(profile.clone()).is_err());
    let connection = rusqlite::Connection::open(profile.join("data/app.sqlite")).unwrap();
    let version: i64 = connection
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 5);
    drop(connection);
    fs::remove_file(&blocked).unwrap();
    let migrated = DatabaseState::open(profile.clone()).unwrap();
    assert_eq!(invoices::draft(&migrated, id).unwrap(), Draft::default());
    let log = schedule::status(&migrated).unwrap().journal;
    assert_eq!(log.history.len(), 1);
    assert_eq!(log.history[0].kind, Kind::BeforeMigration);
    let zip = &log.history[0].summary;
    assert_eq!(zip.schema_version, 5);
    assert_eq!(
        backup::inspect_backup(&zip.path).unwrap().contents.drafts,
        1
    );
    drop(migrated);
    let reopened = DatabaseState::open(profile).unwrap();
    assert_eq!(
        schedule::status(&reopened).unwrap().journal.history.len(),
        1
    );
    let new = DatabaseState::open(temp.path().join("import")).unwrap();
    backup::restore_backup(&new, zip.path.clone(), true, &zip.fingerprint).unwrap();
    assert_eq!(invoices::draft(&new, id).unwrap(), Draft::default());
}

#[test]
fn killed_writer_rolls_back_sql_and_recovers_checkpoint_once() {
    const KEY: &str = "DZ_FAULT_TEST_ROOT";
    if let Some(dir) = std::env::var_os(KEY) {
        let root = PathBuf::from(dir);
        let db = DatabaseState::open_single_instance(root.clone()).unwrap();
        let data = Draft {
            notes: "saved".into(),
            ..Default::default()
        };
        let id = invoices::save(&db, None, &data).unwrap();
        let checkpoint = Draft {
            notes: "pending".into(),
            ..Default::default()
        };
        recovery::Session::default()
            .checkpoint()
            .store(&db, Some(id), Some(&checkpoint))
            .unwrap();
        let work = db.temporary_directory().unwrap();
        fs::write(work.path().join("00000000.png"), b"temporary print").unwrap();
        db.with_connection(|c| {
            c.execute_batch(
                "PRAGMA cache_size=2;BEGIN IMMEDIATE;
                UPDATE invoices SET customer='uncommitted';
                INSERT INTO settings VALUES('test',hex(zeroblob(1048576)));",
            )?;
            fs::write(root.join("ready"), b"ready")?;
            std::thread::sleep(Duration::from_secs(30));
            Ok(())
        })
        .unwrap();
        panic!("parent did not interrupt the test process");
    }
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("crash");
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "killed_writer_rolls_back_sql_and_recovers_checkpoint_once",
            "--nocapture",
        ])
        .env(KEY, &root)
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !root.join("ready").exists() && start.elapsed() < Duration::from_secs(15) {
        assert!(child.try_wait().unwrap().is_none(), "writer ended early");
        std::thread::sleep(Duration::from_millis(40));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(root.join("ready").exists());
    let work = root.join("work");
    fs::create_dir(work.join("unrelated")).unwrap();
    let reopened = DatabaseState::open_single_instance(root).unwrap();
    assert_eq!(fs::read_dir(work).unwrap().count(), 1);
    assert_eq!(invoices::draft(&reopened, 1).unwrap().notes, "saved");
    let recovered = recovery::recover(&reopened).unwrap().unwrap();
    assert_eq!(
        invoices::draft(&reopened, recovered).unwrap().notes,
        "pending"
    );
    assert!(recovery::recover(&reopened).unwrap().is_none());
    assert_eq!(backup::check_integrity(&reopened).unwrap().drafts, 2);
}

// Deny creation of files only in a disposable, empty test folder. Restore its
// ACL before performing assertions, including when a backup returns an error.
#[cfg(windows)]
#[test]
fn loss_of_directory_write_permission_keeps_previous_copy_and_retries() {
    use std::os::windows::process::CommandExt;
    let (dir, db) = setup();
    let dest = dir.path().join("offline");
    fs::create_dir(&dest).unwrap();
    let original = backup::create_backup(&db, dir.path().join("original.zip")).unwrap();
    schedule::configure(
        &db,
        Policy {
            directory: Some(dest.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
    let tool = system.join("icacls.exe");
    let who = Command::new(system.join("whoami.exe"))
        .args(["/user", "/fo", "csv", "/nh"])
        .creation_flags(0x08000000)
        .output()
        .unwrap();
    assert!(who.status.success());
    let text = String::from_utf8_lossy(&who.stdout);
    let id = text.trim().rsplit(',').next().unwrap().trim_matches('"');
    assert!(id.starts_with("S-1-"));
    let acl = |flag: &str, sid: &str| {
        Command::new(&tool)
            .arg(&dest)
            .args([flag, sid])
            .creation_flags(0x08000000)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(acl("/deny", &format!("*{id}:(WD)")));
    let attempt = schedule::run_due(&db);
    assert!(acl("/remove:d", &format!("*{id}")));
    assert_eq!(attempt.unwrap_err().code, "filesystem_error");
    assert_eq!(fs::read_dir(&dest).unwrap().count(), 0);
    assert_eq!(schedule::status(&db).unwrap().journal.history.len(), 1);
    assert_eq!(
        backup::inspect_backup(&original.path).unwrap().fingerprint,
        original.fingerprint
    );
    assert!(schedule::run_due(&db).unwrap());
    assert_eq!(schedule::status(&db).unwrap().journal.history.len(), 2);
}

#[test]
fn damaged_replacement_does_not_discard_the_rollback_directory() {
    let (_temp, db) = setup();
    let profile = db.profile_dir().to_owned();
    drop(db);
    let rollback = profile.join("data-rollback");
    fs::rename(profile.join("data"), &rollback).unwrap();
    fs::write(rollback.join("restore-committed"), b"").unwrap();
    fs::create_dir(profile.join("data")).unwrap();
    fs::write(profile.join("data/app.sqlite"), b"invalid database").unwrap();
    assert!(DatabaseState::open_single_instance(profile).is_err());
    assert!(rollback.join("app.sqlite").is_file());
}

#[test]
fn inconsistent_checkpoint_is_detected_before_manual_export() {
    let (temp, db) = setup();
    db.with_connection(|c| {
        c.execute(
            "INSERT INTO draft_recovery(slot,snapshot) VALUES(1,'[]')",
            [],
        )?;
        Ok(())
    })
    .unwrap();
    assert!(backup::check_integrity(&db).is_err());
    let path = temp.path().join("bad.zip");
    assert!(backup::create_backup(&db, path.clone()).is_err());
    assert!(!path.exists());
}
