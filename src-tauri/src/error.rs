use crate::engine::EngineError;

/// Errors of the command layer. `Display` is a short German message for the user; commands
/// return it as their error string.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Store(#[from] mailbo_core::Error),

    #[error("{0}")]
    Engine(#[from] EngineError),

    /// The Keychain or the sync engine; `mailbo-sync` keeps passwords out of its messages.
    #[error("{0}")]
    Sync(#[from] mailbo_sync::Error),

    #[error("{0}")]
    Import(#[from] mailbo_import::ImportError),

    #[error("{0}")]
    Invalid(String),

    /// The OS message is English and may contain paths, so it stays in the log.
    #[error("Dateizugriff fehlgeschlagen.")]
    Io(#[from] std::io::Error),

    /// OpenRouter; `mailbo-ai` keeps keys and mail text out of its messages.
    #[error("{0}")]
    Ai(#[from] mailbo_ai::AiError),
}

impl AppError {
    pub fn invalid(msg: impl Into<String>) -> Self {
        AppError::Invalid(msg.into())
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// Shown when a background task died instead of returning.
pub const INTERNAL: &str = "Interner Fehler. Bitte versuche es nochmals.";
