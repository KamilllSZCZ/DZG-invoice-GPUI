use base64::Engine;
use dualzone_garage_lib::{
    db::DatabaseState,
    errors::AppError,
    services::{backup, settings},
};
use gpui_kit::{Image, ImageFormat};
use rfd::{FileDialog, MessageButtons, MessageDialog, MessageDialogResult};
use std::sync::Arc;

pub fn confirm(question: &str) -> bool {
    MessageDialog::new()
        .set_title("Dual Zone Garage")
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(MessageButtons::YesNo)
        .set_description(question)
        .show()
        == MessageDialogResult::Yes
}

pub fn logo(db: &DatabaseState) -> Result<Option<Arc<Image>>, AppError> {
    let Some(url) = settings::get_company_logo_data_url(db)? else {
        return Ok(None);
    };
    let invalid = || AppError::new("logo", "Nie można odczytać logo.");
    let (mime, encoded) = url.split_once(',').ok_or_else(invalid)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| invalid())?;
    let format = if mime.contains("png") {
        ImageFormat::Png
    } else {
        ImageFormat::Jpeg
    };
    Ok(Some(Arc::new(Image::from_bytes(format, bytes))))
}

#[derive(Clone, Copy)]
pub enum FileAction {
    AddLogo,
    RemoveLogo,
    Export,
    Restore,
    OpenFolder,
}
impl FileAction {
    pub fn run(self, db: &DatabaseState) -> Result<Option<String>, AppError> {
        let zip = || FileDialog::new().add_filter("Kopia ZIP", &["zip"]);
        let message = match self {
            Self::AddLogo => {
                let Some(path) = FileDialog::new()
                    .add_filter("Logo firmy", &["png", "jpg", "jpeg"])
                    .pick_file()
                else {
                    return Ok(None);
                };
                settings::set_company_logo(db, path)?;
                "Zapisano logo.".into()
            }
            Self::RemoveLogo => {
                if !confirm("Usunąć logo firmy?") {
                    return Ok(None);
                }
                settings::remove_company_logo(db)?;
                "Usunięto logo.".into()
            }
            Self::Export => {
                let stamp = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                let Some(path) = zip()
                    .set_file_name(format!("dualzone-garage-backup-{stamp}.zip"))
                    .save_file()
                else {
                    return Ok(None);
                };
                let summary = backup::create_backup(db, path)?;
                format!("Zapisano kopię w {}", summary.path.display())
            }
            Self::Restore => {
                let Some(path) = zip().pick_file() else {
                    return Ok(None);
                };
                let summary = backup::inspect_backup(&path)?;
                if !confirm(&format!(
                    "Zastąpić bieżące dane zweryfikowaną kopią?\n\n{}\nUtworzono {}\nWersja aplikacji {} • Schemat {} • Pliki {}\n\nPrzed przywróceniem powstanie kopia bezpieczeństwa.",
                    path.display(),
                    summary.created_at_utc,
                    summary.app_version,
                    summary.schema_version,
                    summary.file_count
                )) {
                    return Ok(None);
                }
                let result = backup::restore_backup(db, path, true, &summary.fingerprint)?;
                format!(
                    "Przywrócono dane. Kopia bezpieczeństwa w {}",
                    result.recovery_backup_path.display()
                )
            }
            Self::OpenFolder => {
                std::process::Command::new("explorer.exe")
                    .arg(backup::get_data_location(db).app_data_dir)
                    .spawn()?;
                "Otwarto katalog danych.".into()
            }
        };
        Ok(Some(message))
    }
}
pub fn print_document(
    doc: &dualzone_garage_lib::services::document::Document,
    options: dualzone_garage_lib::services::document::PrintOptions,
) -> Result<bool, AppError> {
    use std::os::windows::process::CommandExt;
    let dir = tempfile::tempdir()?;
    for n in 0..doc.count() {
        std::fs::write(
            dir.path().join(format!("{n:08}.png")),
            doc.print_png(n, options)?,
        )?;
    }
    let system = std::path::PathBuf::from(
        std::env::var_os("SystemRoot")
            .ok_or_else(|| AppError::new("print", "Brak katalogu Windows."))?,
    );
    let status =
        std::process::Command::new(system.join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
            .creation_flags(0x08000000)
            .env("DZ_PRINT_FOLDER", dir.path())
            .args(["-NoProfile", "-STA", "-Command", include_str!("print.ps1")])
            .status()?;
    match status.code() {
        Some(0) => Ok(true),
        Some(2) => Ok(false),
        _ => Err(AppError::new(
            "print",
            "Nie udało się wydrukować faktury. Sprawdź drukarkę.",
        )),
    }
}
