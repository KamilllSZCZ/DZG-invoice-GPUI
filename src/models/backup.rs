use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Off,
    Hourly,
    #[default]
    Daily,
    Weekly,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Policy {
    pub frequency: Frequency,
    pub directory: Option<PathBuf>,
    pub keep: u8,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            frequency: Frequency::Daily,
            directory: None,
            keep: 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Manual,
    Automatic,
    BeforeMigration,
    BeforeRestore,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Contents {
    pub invoices: i64,
    pub drafts: i64,
    pub customers: i64,
    pub items: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupSummary {
    pub path: PathBuf,
    pub format_version: u16,
    pub schema_version: u32,
    pub app_version: String,
    pub created_at_utc: String,
    pub file_count: u32,
    pub size_bytes: u64,
    pub fingerprint: String,
    pub contents: Contents,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub kind: Kind,
    pub completed: i64,
    pub summary: BackupSummary,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Journal {
    pub policy: Policy,
    pub history: Vec<Entry>,
}

#[derive(Debug, Default, Clone)]
pub struct Status {
    pub journal: Journal,
    pub directory: PathBuf,
    pub last_verified: Option<String>,
    pub unavailable: usize,
}
