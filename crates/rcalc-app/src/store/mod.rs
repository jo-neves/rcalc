//! Persistent storage (history and settings) in a single redb file.

mod history;
mod settings;

use std::path::Path;
use std::sync::Arc;

use redb::Database;

pub use history::{Entry, MAX_ENTRIES};
pub use settings::ThemePreference;

/// Why a storage operation failed.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Database(#[from] redb::DatabaseError),
    #[error("transaction error: {0}")]
    Transaction(#[from] redb::TransactionError),
    #[error("table error: {0}")]
    Table(#[from] redb::TableError),
    #[error("storage error: {0}")]
    Storage(#[from] redb::StorageError),
    #[error("commit error: {0}")]
    Commit(#[from] redb::CommitError),
    #[error("a stored history entry is unreadable")]
    CorruptEntry,
}

/// Handle to the on-disk store. Cheap to clone; clones share one database.
#[derive(Clone)]
pub struct Store {
    db: Arc<Database>,
}

impl Store {
    /// Opens the store at `path`, creating it if missing.
    ///
    /// # Errors
    /// Returns [`StoreError`] if the file cannot be opened or created.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let db = Database::create(path)?;
        Ok(Self { db: Arc::new(db) })
    }
}
