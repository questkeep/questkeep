use uuid::Uuid;

/// Errors surfaced by the core. The `Display` text is shown to users, so keep it readable.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("File system error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Game not found ({0})")]
    GameNotFound(Uuid),
    #[error("Unknown library provider '{0}'")]
    UnknownProvider(String),
    #[error("{provider} scan failed: {message}")]
    Provider { provider: String, message: String },
    #[error("Could not launch game: {0}")]
    Launch(String),
    #[error("Network error: {0}")]
    Network(String),
    /// The library was last opened by a newer Questkeep (a newer database schema).
    #[error(
        "This library was created by a newer version of Questkeep (schema {found}, this version supports {supported}). Please update Questkeep."
    )]
    NewerLibrary { found: u32, supported: u32 },
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

impl From<crate::auth::AuthError> for CoreError {
    fn from(err: crate::auth::AuthError) -> Self {
        match err {
            crate::auth::AuthError::Network(m) => CoreError::Network(m),
            other => CoreError::Invalid(other.to_string()),
        }
    }
}
