//! Local storage: one SQLite file in WAL mode.
//!
//! Credentials are never stored here (see [`crate::platform`]). Screen captures aren't either:
//! only their label and the text the user chose to send are kept.

pub mod activity;
pub mod conversations;
pub mod library;
mod migrations;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use rusqlite::{Connection, OptionalExtension, params};

use crate::{CoreError, Result, settings::Settings};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub struct Store {
    conn: Mutex<Connection>,
    backup: Option<PathBuf>,
    recovered: bool,
}

impl Store {
    /// Opens the database in `dir`, migrating it if needed. A damaged database is set aside and
    /// replaced by the latest backup, or by an empty one if there is none.
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).map_err(|_| CoreError::new("storage", "Sidekick couldn't create its data folder."))?;
        let path = dir.join("sidekick.db");
        let backup = dir.join("sidekick.backup.db");
        let mut recovered = false;
        let mut conn = match Self::open_checked(&path) {
            Ok(conn) => conn,
            Err(reason) if reason.code == "storage_newer" => return Err(reason),
            Err(_) => {
                recovered = true;
                tracing::error!("database damaged; restoring from backup");
                set_aside(&path)?;
                if backup.exists() {
                    let _ = fs::copy(&backup, &path);
                }
                match Self::open_checked(&path) {
                    Ok(conn) => conn,
                    Err(_) => {
                        set_aside(&path)?;
                        Self::open_checked(&path)?
                    }
                }
            }
        };
        if migrations::pending(&conn)? {
            if migrations::version(&conn)? > 0 {
                write_backup(&conn, &backup)?;
            }
            migrations::run(&mut conn)?;
        }
        // Replies that were still arriving when the app last stopped can't be resumed.
        conn.execute("UPDATE messages SET status = 'interrupted' WHERE status = 'streaming'", [])?;
        conn.execute(
            "UPDATE activity SET outcome = 'interrupted', finished_at = ?1 WHERE outcome = 'running'",
            [crate::now_ms()],
        )?;
        let store = Self { conn: Mutex::new(conn), backup: Some(backup), recovered };
        store.backup_if_stale();
        Ok(store)
    }

    pub fn in_memory() -> Result<Self> {
        let mut conn = Connection::open_in_memory()?;
        configure(&conn)?;
        migrations::run(&mut conn)?;
        Ok(Self { conn: Mutex::new(conn), backup: None, recovered: false })
    }

    fn open_checked(path: &Path) -> Result<Connection> {
        let conn = Connection::open(path)?;
        configure(&conn)?;
        let ok: String = conn.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if ok != "ok" {
            return Err(CoreError::new("storage", "The database is damaged."));
        }
        if migrations::version(&conn)? > migrations::LATEST {
            return Err(CoreError::new(
                "storage_newer",
                "This data was created by a newer version of Sidekick. Install that version to open it.",
            ));
        }
        Ok(conn)
    }

    /// True when the previous database was damaged and had to be replaced on this start.
    pub fn was_recovered(&self) -> bool {
        self.recovered
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn backup_if_stale(&self) {
        let Some(path) = &self.backup else { return };
        let age = fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).unwrap_or(Duration::MAX);
        let due = age.as_millis() as i64 > DAY_MS || !path.exists();
        if due && write_backup(&self.conn(), path).is_err() {
            tracing::warn!("daily backup failed");
        }
    }

    /// Makes a deletion final: rewrites the backup without the deleted rows, truncates the
    /// write-ahead log and removes a damaged database that was set aside, so removed text doesn't
    /// linger on disk.
    pub(crate) fn finish_deletion(&self) -> Result<()> {
        {
            let conn = self.conn();
            conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))?;
            if let Some(path) = &self.backup {
                let _ = fs::remove_file(path);
                write_backup(&conn, path)?;
            }
        }
        if let Some(damaged) = self.backup.as_ref().map(|b| b.with_file_name("sidekick.damaged.db")).filter(|p| p.exists()) {
            fs::remove_file(damaged)
                .map_err(|_| CoreError::new("storage", "An old, damaged copy of the database couldn't be deleted. Try again."))?;
        }
        Ok(())
    }

    /// Empties every table and every copy of the database.
    pub fn erase(&self) -> Result<()> {
        {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            tx.execute_batch(
                "DELETE FROM activity; DELETE FROM memories; DELETE FROM notes; DELETE FROM folders;
                 DELETE FROM conversations; DELETE FROM settings;",
            )?;
            tx.commit()?;
        }
        self.finish_deletion()
    }

    pub fn settings(&self) -> Result<Settings> {
        let raw: Option<String> =
            self.conn().query_row("SELECT value FROM settings WHERE key = 'app'", [], |r| r.get(0)).optional()?;
        Ok(match raw {
            Some(raw) => serde_json::from_str(&raw).unwrap_or_else(|_| Settings::cautious()),
            None => Settings::default(),
        })
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.conn().execute(
            "INSERT INTO settings(key, value) VALUES('app', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![serde_json::to_string(settings)?],
        )?;
        Ok(())
    }
}

fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))?;
    conn.execute_batch(
        "PRAGMA synchronous = NORMAL; PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON; PRAGMA trusted_schema = OFF;",
    )?;
    Ok(())
}

fn write_backup(conn: &Connection, to: &Path) -> Result<()> {
    let tmp = to.with_extension("tmp");
    let _ = fs::remove_file(&tmp);
    conn.execute("VACUUM INTO ?1", [tmp.to_string_lossy()])?;
    fs::rename(&tmp, to).map_err(|_| CoreError::new("storage", "Sidekick couldn't write its backup."))
}

fn set_aside(path: &Path) -> Result<()> {
    for ext in ["db-wal", "db-shm"] {
        let _ = fs::remove_file(path.with_extension(ext));
    }
    if path.exists() {
        fs::rename(path, path.with_extension("damaged.db"))
            .map_err(|_| CoreError::new("storage", "The database is damaged and couldn't be replaced."))?;
    }
    Ok(())
}

/// Escapes text for a `LIKE ... ESCAPE '\'` pattern.
pub(crate) fn like(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('%');
    for c in text.chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permissions::Mode;

    #[test]
    fn settings_and_conversations_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let id = {
            let s = Store::open(dir.path()).unwrap();
            let settings = Settings { onboarded: true, ..Default::default() };
            s.save_settings(&settings).unwrap();
            let c = s.create_conversation("Hello there", Mode::Ask).unwrap();
            s.add_user_message(&c.id, "Hello there", Mode::Ask, true, &[]).unwrap();
            c.id
        };
        let s = Store::open(dir.path()).unwrap();
        assert!(s.settings().unwrap().onboarded);
        assert_eq!(s.conversation(&id).unwrap().messages[0].content, "Hello there");
    }

    #[test]
    fn a_damaged_database_is_replaced_by_the_backup() {
        let dir = tempfile::tempdir().unwrap();
        {
            let s = Store::open(dir.path()).unwrap();
            s.add_memory("kept", None).unwrap();
            write_backup(&s.conn(), &dir.path().join("sidekick.backup.db")).unwrap();
        }
        fs::write(dir.path().join("sidekick.db"), b"this is not a database, not even close to one").unwrap();
        let s = Store::open(dir.path()).unwrap();
        assert!(s.was_recovered());
        assert_eq!(s.memories().unwrap()[0].content, "kept");
        assert!(dir.path().join("sidekick.damaged.db").exists());
    }

    #[test]
    fn deleted_text_is_gone_from_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path()).unwrap();
        let m = s.add_memory("zanzibar-secret-phrase", None).unwrap();
        write_backup(&s.conn(), &dir.path().join("sidekick.backup.db")).unwrap();
        s.delete_memory(&m.id).unwrap();
        for entry in fs::read_dir(dir.path()).unwrap() {
            let path = entry.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            assert!(!bytes.windows(22).any(|w| w == b"zanzibar-secret-phrase"), "still in {path:?}");
        }
    }

    #[test]
    fn deleting_also_removes_a_damaged_copy() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("sidekick.db"), b"zanzibar, in a file that is no database").unwrap();
        let s = Store::open(dir.path()).unwrap();
        assert!(dir.path().join("sidekick.damaged.db").exists());
        s.delete_all_conversations().unwrap();
        assert!(!dir.path().join("sidekick.damaged.db").exists());
    }

    #[test]
    fn unreadable_settings_allow_nothing() {
        let s = Store::in_memory().unwrap();
        s.conn().execute("INSERT INTO settings(key, value) VALUES('app', '{broken')", []).unwrap();
        let settings = s.settings().unwrap();
        assert!(crate::tools::ToolName::ALL.into_iter().all(|t| settings.policy(t) != crate::permissions::Policy::Allow));
    }

    #[test]
    fn data_from_a_newer_version_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        Store::open(dir.path()).unwrap().conn().pragma_update(None, "user_version", 999).unwrap();
        assert_eq!(Store::open(dir.path()).err().unwrap().code, "storage_newer");
        assert!(dir.path().join("sidekick.db").exists());
    }

    #[test]
    fn like_patterns_are_escaped() {
        assert_eq!(like("50%_a\\"), "%50\\%\\_a\\\\%");
    }
}
