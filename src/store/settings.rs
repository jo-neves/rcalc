use redb::{ReadableDatabase, ReadableTable, TableDefinition};

use super::{Store, StoreError};

const SETTINGS: TableDefinition<&str, &str> = TableDefinition::new("settings");
const THEME_KEY: &str = "theme";

/// Which theme the user picked. `System` follows the OS appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreference {
    System,
    Light,
    Dark,
}

impl ThemePreference {
    fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }
}

impl Store {
    /// Returns the saved theme preference, or `System` if none is saved or it is unreadable.
    ///
    /// # Errors
    /// Returns [`StoreError`] if the database cannot be read.
    pub fn theme(&self) -> Result<ThemePreference, StoreError> {
        let read = self.db.begin_read()?;
        let table = match read.open_table(SETTINGS) {
            Ok(table) => table,
            Err(redb::TableError::TableDoesNotExist(_)) => return Ok(ThemePreference::System),
            Err(error) => return Err(error.into()),
        };
        let saved = table.get(THEME_KEY)?;
        Ok(saved
            .and_then(|value| ThemePreference::parse(value.value()))
            .unwrap_or(ThemePreference::System))
    }

    /// Saves the theme preference.
    ///
    /// # Errors
    /// Returns [`StoreError`] if the write fails.
    pub fn set_theme(&self, theme: ThemePreference) -> Result<(), StoreError> {
        let write = self.db.begin_write()?;
        {
            let mut table = write.open_table(SETTINGS)?;
            table.insert(THEME_KEY, theme.as_str())?;
        }
        write.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::ThemePreference;
    use crate::store::Store;

    #[test]
    fn defaults_to_system() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("rcalc.redb")).unwrap();
        assert_eq!(store.theme().unwrap(), ThemePreference::System);
    }

    #[test]
    fn saved_theme_persists_across_reopening() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rcalc.redb");
        for theme in [
            ThemePreference::Dark,
            ThemePreference::Light,
            ThemePreference::System,
        ] {
            Store::open(&path).unwrap().set_theme(theme).unwrap();
            assert_eq!(Store::open(&path).unwrap().theme().unwrap(), theme);
        }
    }

    #[test]
    fn unknown_saved_value_falls_back_to_system() {
        assert_eq!(ThemePreference::parse("sepia"), None);
        assert_eq!(ThemePreference::parse("dark"), Some(ThemePreference::Dark));
    }
}
