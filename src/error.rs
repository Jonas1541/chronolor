use thiserror::Error;

use crate::shared::DomainError;

#[derive(Debug, Error)]
pub enum AppError {
    #[error(transparent)]
    Domain(#[from] DomainError),

    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("filesystem error: {0}")]
    Io(#[from] std::io::Error),

    #[error("task not found (id {0})")]
    TaskNotFound(i64),

    #[error("one-time task already completed (id {0})")]
    TaskAlreadyCompleted(i64),

    #[error("completion record not found (id {0})")]
    CompletionNotFound(i64),

    #[error("undo newer monthly completions before undoing an older cycle")]
    OutOfOrderUndo,

    #[error("inconsistent data stored in database: {0}")]
    InvalidStoredData(String),
}
