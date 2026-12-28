pub(crate) mod migrations;

use crate::errors::AppError;
use rusqlite::Connection;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct DatabaseState {
    assets_lock: Mutex<()>,
    connection: Mutex<Option<Connection>>,
    profile_dir: PathBuf,
    new_profile: bool,
    data_dir: PathBuf,
    assets_dir: PathBuf,
    recovery_dir: PathBuf,
    // Drop the process lock after closing SQLite and all other state resources.
    instance_lock: Option<fs::File>,
}

impl DatabaseState {
    pub fn open_single_instance(root: PathBuf) -> Result<Self, AppError> {
        fs::create_dir_all(&root)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(root.join("instance.lock"))?;
        lock.try_lock().map_err(|_| {
            AppError::new(
                "app_already_running",
                "Aplikacja korzystająca z tych danych jest już uruchomiona.",
            )
        })?;
        clean_work(&root)?;
        let mut state = Self::open(root)?;
        state.instance_lock = Some(lock);
        Ok(state)
    }
    pub fn open(data_dir: PathBuf) -> Result<Self, AppError> {
        let active_data_dir = data_dir.join("data");
        let assets_dir = active_data_dir.join("assets");
        let recovery_dir = data_dir.join("recovery");
        let rollback = data_dir.join("data-rollback");
        let committed = rollback.join("restore-committed").is_file();
        if rollback.try_exists()? {
            if committed {
                if !active_data_dir.join("app.sqlite").is_file() {
                    return Err(AppError::new(
                        "recovery_required",
                        "Brak zatwierdzonego katalogu danych. Zachowano katalog odzyskiwania.",
                    ));
                }
            } else {
                fs::create_dir_all(&recovery_dir)?;
                let interrupted = recovery_dir.join(format!(
                    "interrupted-{}",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                ));
                let had_active = active_data_dir.exists();
                if had_active {
                    fs::rename(&active_data_dir, &interrupted)?;
                }
                if let Err(error) = fs::rename(&rollback, &active_data_dir) {
                    if had_active {
                        fs::rename(&interrupted, &active_data_dir)?;
                    }
                    return Err(error.into());
                }
            }
        }
        let path = active_data_dir.join("app.sqlite");
        let new_profile = !path.try_exists()?;
        if (new_profile
            && (data_dir.join("backups.json").try_exists()? || assets_dir.try_exists()?))
            || (!new_profile && fs::metadata(&path)?.len() == 0)
        {
            return Err(AppError::new(
                "recovery_required",
                "Brak bazy profilu lub baza jest pusta. Zachowaj katalog profilu i odtwórz sprawdzoną kopię ZIP w nowym profilu.",
            ));
        }
        fs::create_dir_all(&assets_dir)?;
        fs::create_dir_all(&recovery_dir)?;

        let connection = Self::connect(&active_data_dir).map_err(|error| {
            if error.code == "database_error" {
                AppError::new("recovery_required", "Nie można otworzyć bazy. Sprawdź dostęp do profilu. W razie uszkodzenia zachowaj profil i odtwórz sprawdzoną kopię ZIP w nowym profilu.")
            } else {
                error
            }
        })?;

        let state = Self {
            instance_lock: None,
            assets_lock: Mutex::new(()),
            connection: Mutex::new(Some(connection)),
            profile_dir: data_dir,
            new_profile,
            data_dir: active_data_dir,
            assets_dir,
            recovery_dir,
        };
        state.with_connection(|c| {
            let version: u32 = c.query_row("PRAGMA user_version", [], |r| r.get(0))?;
            if version > 0 && version < migrations::LATEST_VERSION {
                crate::services::backup::before_migration(&state, c, version)?;
            }
            migrations::run(c)?;
            Ok(())
        })?;
        if committed {
            // Keep the rollback set until the replacement database has actually opened.
            fs::remove_dir_all(&rollback)?;
        }
        Ok(state)
    }

    pub fn with_connection<T>(
        &self,
        operation: impl FnOnce(&mut Connection) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        self.with_exclusive(|slot| {
            let connection = slot.as_mut().ok_or_else(|| {
                AppError::new("database_closed", "Połączenie z bazą jest zamknięte.")
            })?;
            operation(connection)
        })
    }

    pub(crate) fn is_new_profile(&self) -> bool {
        self.new_profile
    }

    pub fn profile_dir(&self) -> &Path {
        &self.profile_dir
    }

    pub(crate) fn with_assets<T>(
        &self,
        operation: impl FnOnce() -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let _guard = self.assets_lock.lock().map_err(|_| {
            AppError::new("assets_lock_error", "Nie można uzyskać dostępu do zasobów.")
        })?;
        operation()
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub(crate) fn with_exclusive<T>(
        &self,
        operation: impl FnOnce(&mut Option<Connection>) -> Result<T, AppError>,
    ) -> Result<T, AppError> {
        let mut guard = self.connection.lock().map_err(|_| {
            AppError::new(
                "database_lock_error",
                "Nie można uzyskać dostępu do danych.",
            )
        })?;
        operation(&mut guard)
    }

    pub(crate) fn reopen(&self) -> Result<Connection, AppError> {
        Self::connect(&self.data_dir)
    }

    fn connect(dir: &Path) -> Result<Connection, AppError> {
        let c = Connection::open(dir.join("app.sqlite"))?;
        c.pragma_update(None, "foreign_keys", true)?;
        c.busy_timeout(std::time::Duration::from_secs(5))?;
        let health: String = c.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if health != "ok" {
            return Err(AppError::new(
                "recovery_required",
                "Baza jest uszkodzona. Zachowaj profil i odtwórz sprawdzoną kopię w nowym profilu.",
            ));
        }
        Ok(c)
    }

    pub fn temporary_directory(&self) -> Result<tempfile::TempDir, AppError> {
        let root = self.profile_dir.join("work");
        fs::create_dir_all(&root)?;
        if !fs::symlink_metadata(&root)?.is_dir()
            || root.canonicalize()?.parent() != Some(&self.profile_dir.canonicalize()?)
        {
            return Err(AppError::new(
                "filesystem_error",
                "Nieprawidłowy katalog roboczy.",
            ));
        }
        let dir = tempfile::Builder::new()
            .prefix("dzg-")
            .rand_bytes(16)
            .tempdir_in(root)?;
        fs::File::create_new(dir.path().join(".dzg-work"))?;
        Ok(dir)
    }

    pub fn assets_dir(&self) -> &Path {
        &self.assets_dir
    }

    pub fn recovery_dir(&self) -> &Path {
        &self.recovery_dir
    }
}

// Only the instance holding the profile lock can remove interrupted work.
fn clean_work(profile: &Path) -> Result<(), AppError> {
    let root = profile.join("work");
    if !root.try_exists()? {
        return Ok(());
    }
    let full = root.canonicalize()?;
    if !fs::symlink_metadata(&root)?.is_dir() || full.parent() != Some(&profile.canonicalize()?) {
        return Err(AppError::new(
            "filesystem_error",
            "Nieprawidłowy katalog roboczy.",
        ));
    }
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir()
            && entry
                .file_name()
                .to_str()
                .and_then(|n| n.strip_prefix("dzg-"))
                .is_some_and(|s| s.len() == 16 && s.bytes().all(|c| c.is_ascii_alphanumeric()))
            && path.canonicalize()?.parent() == Some(&full)
            && fs::symlink_metadata(path.join(".dzg-work"))
                .is_ok_and(|m| m.is_file() && m.len() == 0)
        {
            fs::remove_dir_all(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_app_instance_can_own_a_profile_until_its_connection_closes() {
        let directory = tempfile::tempdir().unwrap();
        let state = DatabaseState::open_single_instance(directory.path().into()).unwrap();
        assert_eq!(
            DatabaseState::open_single_instance(directory.path().into())
                .err()
                .unwrap()
                .code,
            "app_already_running"
        );
        drop(state);
        let reopened = DatabaseState::open_single_instance(directory.path().into()).unwrap();
        reopened
            .with_connection(|connection| {
                connection.execute(
                    "INSERT INTO settings(key,value_json) VALUES ('probe','{}')",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
    }
}
