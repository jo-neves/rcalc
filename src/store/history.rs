use redb::{ReadableDatabase, ReadableTable, ReadableTableMetadata, TableDefinition};

use super::{Store, StoreError};

const HISTORY: TableDefinition<u64, &[u8]> = TableDefinition::new("history");
/// Holds the next entry id. It outlives `clear_history`, so ids are never reused.
const HISTORY_META: TableDefinition<&str, u64> = TableDefinition::new("history_meta");
const NEXT_ID_KEY: &str = "next_id";

/// Oldest entries are dropped past this many, to bound disk and memory use.
pub const MAX_ENTRIES: u64 = 1000;

/// One finished calculation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Increases with each appended entry.
    pub id: u64,
    /// UTC, milliseconds since the Unix epoch.
    pub timestamp_ms: i64,
    pub expression: String,
    pub result: String,
}

/// Layout: timestamp (i64 LE) | expression length (u32 LE) | expression | result.
fn encode(timestamp_ms: i64, expression: &str, result: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(12 + expression.len() + result.len());
    bytes.extend_from_slice(&timestamp_ms.to_le_bytes());
    // Expressions are at most a few hundred bytes; saturate rather than wrap if not.
    let expression_len = u32::try_from(expression.len()).unwrap_or(u32::MAX);
    bytes.extend_from_slice(&expression_len.to_le_bytes());
    bytes.extend_from_slice(expression.as_bytes());
    bytes.extend_from_slice(result.as_bytes());
    bytes
}

fn decode(id: u64, bytes: &[u8]) -> Result<Entry, StoreError> {
    let timestamp = bytes.get(..8).ok_or(StoreError::CorruptEntry)?;
    let length = bytes.get(8..12).ok_or(StoreError::CorruptEntry)?;
    let timestamp_ms =
        i64::from_le_bytes(timestamp.try_into().map_err(|_| StoreError::CorruptEntry)?);
    let expression_len =
        u32::from_le_bytes(length.try_into().map_err(|_| StoreError::CorruptEntry)?);
    let split = 12 + usize::try_from(expression_len).map_err(|_| StoreError::CorruptEntry)?;
    let expression = bytes.get(12..split).ok_or(StoreError::CorruptEntry)?;
    let result = bytes.get(split..).ok_or(StoreError::CorruptEntry)?;
    Ok(Entry {
        id,
        timestamp_ms,
        expression: String::from_utf8(expression.to_vec()).map_err(|_| StoreError::CorruptEntry)?,
        result: String::from_utf8(result.to_vec()).map_err(|_| StoreError::CorruptEntry)?,
    })
}

impl Store {
    /// Appends a calculation, dropping the oldest entries beyond [`MAX_ENTRIES`].
    ///
    /// # Errors
    /// Returns [`StoreError`] if the write fails.
    pub fn append(
        &self,
        timestamp_ms: i64,
        expression: &str,
        result: &str,
    ) -> Result<Entry, StoreError> {
        let write = self.db.begin_write()?;
        let id;
        {
            let mut table = write.open_table(HISTORY)?;
            let mut meta = write.open_table(HISTORY_META)?;
            // Databases written before the counter existed fall back to the last entry.
            let stored = meta.get(NEXT_ID_KEY)?.map(|value| value.value());
            let after_last = match table.last()? {
                Some((key, _)) => key.value() + 1,
                None => 0,
            };
            id = stored.unwrap_or(0).max(after_last);
            meta.insert(NEXT_ID_KEY, id + 1)?;
            table.insert(id, encode(timestamp_ms, expression, result).as_slice())?;
            while table.len()? > MAX_ENTRIES {
                if table.pop_first()?.is_none() {
                    break;
                }
            }
        }
        write.commit()?;
        Ok(Entry {
            id,
            timestamp_ms,
            expression: expression.to_owned(),
            result: result.to_owned(),
        })
    }

    /// Returns up to `limit` entries, newest first. Unreadable entries are skipped and logged.
    ///
    /// # Errors
    /// Returns [`StoreError`] if reading fails.
    pub fn recent(&self, limit: usize) -> Result<Vec<Entry>, StoreError> {
        let read = self.db.begin_read()?;
        let table = match read.open_table(HISTORY) {
            Ok(table) => table,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let mut entries = Vec::with_capacity(limit.min(usize::try_from(MAX_ENTRIES).unwrap_or(0)));
        for item in table.iter()?.rev() {
            if entries.len() >= limit {
                break;
            }
            let (key, value) = item?;
            // One bad row must not hide the rest of the history.
            match decode(key.value(), value.value()) {
                Ok(entry) => entries.push(entry),
                Err(error) => tracing::warn!("skipping history entry {}: {error}", key.value()),
            }
        }
        Ok(entries)
    }

    /// Deletes all history and returns how many entries were removed.
    ///
    /// # Errors
    /// Returns [`StoreError`] if the write fails.
    pub fn clear_history(&self) -> Result<u64, StoreError> {
        let write = self.db.begin_write()?;
        let removed = {
            let table = write.open_table(HISTORY)?;
            let mut meta = write.open_table(HISTORY_META)?;
            // Pin the counter first: databases from before it existed derive it from the rows.
            if let Some((key, _)) = table.last()? {
                let next = key.value() + 1;
                let stored = meta.get(NEXT_ID_KEY)?.map(|value| value.value());
                meta.insert(NEXT_ID_KEY, stored.unwrap_or(0).max(next))?;
            }
            table.len()?
        };
        write.delete_table(HISTORY)?;
        write.commit()?;
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::MAX_ENTRIES;
    use crate::store::{Entry, Store};

    fn open_store(dir: &tempfile::TempDir) -> Store {
        Store::open(&dir.path().join("rcalc.redb")).unwrap()
    }

    #[test]
    fn empty_store_has_no_history() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(open_store(&dir).recent(10).unwrap(), Vec::new());
    }

    #[test]
    fn recent_returns_newest_first_and_respects_limit() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        store.append(1_000, "1 + 1", "2").unwrap();
        store.append(2_000, "2 × 3", "6").unwrap();
        store.append(3_000, "9 ÷ 3", "3").unwrap();

        let entries = store.recent(2).unwrap();
        assert_eq!(
            entries,
            vec![
                Entry {
                    id: 2,
                    timestamp_ms: 3_000,
                    expression: "9 ÷ 3".into(),
                    result: "3".into()
                },
                Entry {
                    id: 1,
                    timestamp_ms: 2_000,
                    expression: "2 × 3".into(),
                    result: "6".into()
                },
            ]
        );
    }

    #[test]
    fn entries_survive_reopening() {
        let dir = tempfile::tempdir().unwrap();
        open_store(&dir).append(5, "√(16)", "4").unwrap();
        let entries = open_store(&dir).recent(10).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].expression, "√(16)");
        assert_eq!(entries[0].timestamp_ms, 5);
    }

    #[test]
    fn clear_removes_everything_and_reports_the_count() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        store.append(1, "1 + 1", "2").unwrap();
        store.append(2, "2 + 2", "4").unwrap();
        assert_eq!(store.clear_history().unwrap(), 2);
        assert_eq!(store.recent(10).unwrap(), Vec::new());
        assert_eq!(store.clear_history().unwrap(), 0);
    }

    #[test]
    fn ids_are_not_reused_after_clear() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        let before = store.append(1, "1 + 1", "2").unwrap();
        store.clear_history().unwrap();
        let after = store.append(2, "2 + 2", "4").unwrap();
        assert!(after.id > before.id);
    }

    #[test]
    fn corrupt_entries_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        store.append(1, "1 + 1", "2").unwrap();
        let write = store.db.begin_write().unwrap();
        {
            let mut table = write.open_table(super::HISTORY).unwrap();
            table.insert(99, [1_u8, 2, 3].as_slice()).unwrap();
        }
        write.commit().unwrap();
        let rows = store.recent(10).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].result, "2");
    }

    #[test]
    fn appending_after_clear_works() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        store.append(1, "1 + 1", "2").unwrap();
        store.clear_history().unwrap();
        let entry = store.append(2, "3 + 3", "6").unwrap();
        assert_eq!(store.recent(10).unwrap(), vec![entry]);
    }

    #[test]
    fn history_is_capped_and_drops_the_oldest() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        for i in 0..=MAX_ENTRIES {
            store
                .append(0, &format!("{i} + 0"), &i.to_string())
                .unwrap();
        }
        let entries = store.recent(usize::MAX).unwrap();
        assert_eq!(entries.len(), usize::try_from(MAX_ENTRIES).unwrap());
        assert_eq!(entries.last().map(|e| e.result.as_str()), Some("1"));
        assert_eq!(entries[0].result, MAX_ENTRIES.to_string());
    }

    #[test]
    fn unicode_and_empty_fields_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        store.append(-1, "", "").unwrap();
        store.append(i64::MAX, "(3)² − 1/(4)", "8").unwrap();
        let entries = store.recent(10).unwrap();
        assert_eq!(entries[0].expression, "(3)² − 1/(4)");
        assert_eq!(entries[0].timestamp_ms, i64::MAX);
        assert_eq!(
            (entries[1].expression.as_str(), entries[1].timestamp_ms),
            ("", -1)
        );
    }
}
