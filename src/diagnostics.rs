//! Only fixed event identifiers cross the boundary into the local log.
use dualzone_garage_lib::errors::AppError;
use std::{fs, io::Write, path::Path, time::SystemTime};

pub fn category(error: &AppError) -> &'static str {
    match error.code.as_str() {
        "filesystem_error" => "file",
        "database_error" | "database_closed" | "database_lock_error" => "database",
        "unsupported_schema_version" => "schema",
        "settings_error" | "serialization_error" => "settings",
        "invalid_backup" => "backup",
        "invoice" => "invoice",
        "validation_error" | "directory_error" => "form",
        "logo" => "logo",
        "pdf" => "pdf",
        _ => "application",
    }
}

pub fn record(root: &Path, event: &'static str) {
    // Logging is best effort, including when the profile is read-only or full.
    let path = root.join("errors.log");
    if fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file() || m.len() >= 512 * 1024) {
        return;
    }
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let seconds = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let line = format!("{seconds} {} {event}\n", env!("CARGO_PKG_VERSION"));
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logs_only_known_categories_and_never_error_contents() {
        let temp = tempfile::tempdir().unwrap();
        for code in ["database_error", "sensitive-name\nfilename"] {
            let error = AppError::new(code, "sensitive-info")
                .with_field_errors(serde_json::json!({"tax_id":"secret"}));
            record(temp.path(), category(&error));
        }
        let path = temp.path().join("errors.log");
        let text = fs::read_to_string(&path).unwrap();
        let lines: Vec<_> = text
            .lines()
            .map(|line| line.split_whitespace().collect::<Vec<_>>())
            .collect();
        assert_eq!(lines.len(), 2);
        for (fields, event) in lines.iter().zip(["database", "application"]) {
            assert_eq!(fields.len(), 3);
            assert!(fields[0].parse::<u64>().is_ok());
            assert_eq!(fields[1], env!("CARGO_PKG_VERSION"));
            assert_eq!(fields[2], event);
        }
        fs::File::create(&path)
            .unwrap()
            .set_len(512 * 1024)
            .unwrap();
        record(temp.path(), "panic");
        assert_eq!(fs::metadata(path).unwrap().len(), 512 * 1024);
    }
}
