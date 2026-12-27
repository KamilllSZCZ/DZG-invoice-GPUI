//! Local presentation preferences. Never include these in a company backup.
use super::register::{Filter, Sort};
use crate::{db::DatabaseState, errors::AppError};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

const FILE: &str = "view.json";
const LIMIT: u64 = 64 * 1024;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Placement {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Column {
    #[default]
    Name,
    Unit,
    Price,
    Tax,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DirectoryView {
    pub query: String,
    pub kind: String,
    pub sort: Column,
    pub ascending: bool,
}

impl Default for DirectoryView {
    fn default() -> Self {
        Self {
            query: String::new(),
            kind: String::new(),
            sort: Column::Name,
            ascending: true,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub window: Option<Placement>,
    pub collapsed: bool,
    pub invoices: Filter,
    pub drafts: Filter,
    pub customers: DirectoryView,
    pub catalog: DirectoryView,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            window: None,
            collapsed: false,
            invoices: Filter::default(),
            drafts: Filter {
                sort: Sort::Recent,
                ..Default::default()
            },
            customers: DirectoryView::default(),
            catalog: DirectoryView::default(),
        }
    }
}

pub fn load(db: &DatabaseState) -> Preferences {
    let read = || {
        let file = std::fs::File::open(db.profile_dir().join(FILE)).ok()?;
        let mut bytes = vec![];
        file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > LIMIT {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    };
    read().unwrap_or_default()
}

pub fn save(db: &DatabaseState, view: &Preferences) -> Result<(), AppError> {
    let bytes = serde_json::to_vec(view)
        .map_err(|_| AppError::new("view", "Nie udało się przygotować ustawień widoku."))?;
    if bytes.len() as u64 > LIMIT {
        return Err(AppError::new(
            "view",
            "Skróć tekst filtrów, aby zapisać ustawienia widoku.",
        ));
    }
    let mut file = tempfile::NamedTempFile::new_in(db.profile_dir())?;
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist(db.profile_dir().join(FILE))
        .map_err(|e| e.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn view_is_local_atomic_and_does_not_restore_document_scope() {
        let tmp = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(tmp.path().into()).unwrap();
        let mut view = load(&db);
        assert!(view.drafts.sort == Sort::Recent && view.invoices.sort == Sort::Date);
        save(&db, &view).unwrap();
        view.invoices.query = "Żółć".into();
        view.invoices.customer_id = Some(27);
        view.invoices.issued = Some(true);
        view.catalog.sort = Column::Price;
        view.collapsed = true;
        save(&db, &view).unwrap();
        view.invoices.query = "x".repeat(LIMIT as usize);
        assert!(save(&db, &view).is_err());
        let saved = load(&db);
        assert_eq!(saved.invoices.query, "Żółć");
        assert!(
            saved.catalog.sort == Column::Price && saved.collapsed && saved.customers.ascending
        );
        assert_eq!(
            (saved.invoices.customer_id, saved.invoices.issued),
            (None, None)
        );
        std::fs::write(db.profile_dir().join(FILE), b"{").unwrap();
        assert!(!load(&db).collapsed);
    }
}
