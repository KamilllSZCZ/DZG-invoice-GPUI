use crate::errors::AppError;
use rusqlite::Connection;

pub(crate) const LATEST_VERSION: u32 = 4;
const MIGRATIONS: &[(i64, &str)] = &[
    (1, include_str!("../../migrations/0001_settings.sql")),
    (2, include_str!("../../migrations/0002_numbering.sql")),
    (3, include_str!("../../migrations/0003_directories.sql")),
    (4, include_str!("../../migrations/0004_invoices.sql")),
];

pub(crate) fn run(connection: &mut Connection) -> Result<(), AppError> {
    let current_version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let latest_version = MIGRATIONS.last().map(|(version, _)| *version).unwrap_or(0);
    if current_version > latest_version {
        return Err(AppError::new(
            "unsupported_schema_version",
            format!(
                "Database schema version {current_version} is newer than supported version {latest_version}"
            ),
        ));
    }

    for (version, sql) in MIGRATIONS {
        if *version <= current_version {
            continue;
        }
        let transaction = connection.transaction()?;
        transaction.execute_batch(sql)?;
        transaction.pragma_update(None, "user_version", version)?;
        transaction.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::db::DatabaseState;
    use crate::errors::AppError;

    #[test]
    fn rejects_database_version_newer_than_supported_migrations() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        connection
            .pragma_update(None, "user_version", super::LATEST_VERSION + 1)
            .unwrap();

        let error = super::run(&mut connection).unwrap_err();

        assert_eq!(error.code, "unsupported_schema_version");
    }

    #[test]
    fn fresh_database_migrates_to_latest() {
        let temp_dir = tempfile::tempdir().unwrap();
        let state = DatabaseState::open(temp_dir.path().to_path_buf()).unwrap();

        state
            .with_connection(|connection| {
                let version: i64 = connection
                    .query_row("PRAGMA user_version", [], |row| row.get(0))
                    .map_err(AppError::from)?;
                assert_eq!(version, super::LATEST_VERSION as i64);
                for table in ["settings", "numbering_series", "issued_numbers","customers","catalog_items","invoices"] {
                    let exists: bool = connection
                        .query_row(
                            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                            [table],
                            |row| row.get(0),
                        )
                        .map_err(AppError::from)?;
                    assert!(exists, "missing table {table}");
                }
                Ok(())
            })
            .unwrap();
    }

    #[test]
    fn upgrading_tauri_profile_preserves_company_series_and_issued_numbers() {
        let mut connection = rusqlite::Connection::open_in_memory().unwrap();
        for (_, sql) in &super::MIGRATIONS[..2] {
            connection.execute_batch(sql).unwrap();
        }
        connection.execute_batch(r#"PRAGMA user_version=2;
          INSERT INTO settings VALUES('company','{"name":"Test"}');
          INSERT INTO numbering_series(document_type,prefix,format,next_counter) VALUES('invoice','X','{counter}',43);
          INSERT INTO issued_numbers(document_type,formatted_number) VALUES('invoice','42');"#).unwrap();
        super::run(&mut connection).unwrap();
        let data:(String,i64,String)=connection.query_row("SELECT value_json,next_counter,formatted_number FROM settings,numbering_series,issued_numbers",[],|row|Ok((row.get(0)?,row.get(1)?,row.get(2)?))).unwrap();
        assert_eq!(data, (r#"{"name":"Test"}"#.into(), 43, "42".into()));
        for table in ["customers", "catalog_items"] {
            let count: i64 = connection
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(count, 0);
        }
    }

    #[test]
    fn reopen_does_not_rerun_migration() {
        let temp_dir = tempfile::tempdir().unwrap();
        let data_dir = temp_dir.path().to_path_buf();
        let state = DatabaseState::open(data_dir.clone()).unwrap();
        state
            .with_connection(|connection| {
                connection
                    .execute("CREATE TABLE migration_probe (value TEXT NOT NULL)", [])
                    .map_err(AppError::from)?;
                Ok(())
            })
            .unwrap();
        drop(state);

        let reopened = DatabaseState::open(data_dir).unwrap();
        reopened
            .with_connection(|connection| {
                let exists: bool = connection
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'migration_probe')",
                        [],
                        |row| row.get(0),
                    )
                    .map_err(AppError::from)?;
                assert!(exists);
                let version: i64 = connection
                    .query_row("PRAGMA user_version", [], |row| row.get(0))
                    .map_err(AppError::from)?;
                assert_eq!(version, super::LATEST_VERSION as i64);
                Ok(())
            })
            .unwrap();
    }
}
