use serde::Serialize;
use std::fmt::{Display, Formatter};

#[derive(Debug, Serialize)]
pub struct AppError {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field_errors: Option<serde_json::Value>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            field_errors: None,
        }
    }

    pub fn user_message(&self) -> &str {
        match self.code.as_str() {
            "database_error" => {
                "Nie można wykonać operacji na bazie danych. Sprawdź dostęp do profilu i spróbuj ponownie."
            }
            "filesystem_error" => {
                "Nie można odczytać lub zapisać pliku. Sprawdź uprawnienia i wolne miejsce."
            }
            "unsupported_schema_version" => {
                "Baza pochodzi z nowszej wersji aplikacji. Zaktualizuj program."
            }
            _ => self
                .field_errors
                .as_ref()
                .and_then(|v| v.as_object())
                .and_then(|m| m.values().find_map(|s| s.as_str()))
                .unwrap_or(&self.message),
        }
    }

    pub fn with_field_errors(mut self, field_errors: serde_json::Value) -> Self {
        self.field_errors = Some(field_errors);
        self
    }
}

impl Display for AppError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

impl From<rusqlite::Error> for AppError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new("database_error", error.to_string())
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::new("filesystem_error", error.to_string())
    }
}
