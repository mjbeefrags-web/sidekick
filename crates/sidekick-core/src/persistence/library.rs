//! Things the user chose to keep: memories, notes and approved folders.

use rusqlite::params;
use serde::Serialize;

use super::Store;
use crate::{CoreError, Result, new_id, now_ms};

pub const MAX_MEMORY_CHARS: usize = 2000;
pub const MAX_NOTE_CHARS: usize = 20_000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub content: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    pub title: String,
    pub body: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub id: String,
    pub path: String,
    /// The name the model sees instead of the full path, which would reveal the Windows user name.
    pub label: String,
    pub added_at: i64,
}

pub fn check_memory(content: &str) -> Result<&str> {
    let content = content.trim();
    if content.is_empty() {
        return Err(CoreError::invalid("Write what Sidekick should remember."));
    }
    if content.chars().count() > MAX_MEMORY_CHARS {
        return Err(CoreError::invalid(format!("Keep a memory under {MAX_MEMORY_CHARS} characters.")));
    }
    Ok(content)
}

impl Store {
    pub fn memories(&self) -> Result<Vec<Memory>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare_cached("SELECT id, content, created_at, updated_at FROM memories ORDER BY created_at DESC, id DESC")?;
        let rows = stmt
            .query_map([], |r| Ok(Memory { id: r.get(0)?, content: r.get(1)?, created_at: r.get(2)?, updated_at: r.get(3)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_memory(&self, content: &str, conversation_id: Option<&str>) -> Result<Memory> {
        let content = check_memory(content)?;
        let now = now_ms();
        let m = Memory { id: new_id(), content: content.into(), created_at: now, updated_at: now };
        self.conn().execute(
            "INSERT INTO memories(id, content, conversation_id, created_at, updated_at) VALUES(?1, ?2, ?3, ?4, ?4)",
            params![m.id, m.content, conversation_id, now],
        )?;
        Ok(m)
    }

    pub fn update_memory(&self, id: &str, content: &str) -> Result<()> {
        let content = check_memory(content)?;
        let n = self
            .conn()
            .execute("UPDATE memories SET content = ?2, updated_at = ?3 WHERE id = ?1", params![id, content, now_ms()])?;
        if n == 0 { Err(CoreError::not_found("That memory")) } else { self.finish_deletion() }
    }

    pub fn delete_memory(&self, id: &str) -> Result<()> {
        self.conn().execute("DELETE FROM memories WHERE id = ?1", [id])?;
        self.finish_deletion()
    }

    pub fn clear_memories(&self) -> Result<()> {
        self.conn().execute("DELETE FROM memories", [])?;
        self.finish_deletion()
    }

    pub fn notes(&self) -> Result<Vec<Note>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached("SELECT id, title, body, created_at FROM notes ORDER BY created_at DESC, id DESC")?;
        let rows =
            stmt.query_map([], |r| Ok(Note { id: r.get(0)?, title: r.get(1)?, body: r.get(2)?, created_at: r.get(3)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_note(&self, title: &str, body: &str) -> Result<Note> {
        let n = Note { id: new_id(), title: title.trim().into(), body: body.into(), created_at: now_ms() };
        self.conn().execute(
            "INSERT INTO notes(id, title, body, created_at) VALUES(?1, ?2, ?3, ?4)",
            params![n.id, n.title, n.body, n.created_at],
        )?;
        Ok(n)
    }

    pub fn delete_note(&self, id: &str) -> Result<()> {
        self.conn().execute("DELETE FROM notes WHERE id = ?1", [id])?;
        self.finish_deletion()
    }

    pub fn clear_notes(&self) -> Result<()> {
        self.conn().execute("DELETE FROM notes", [])?;
        self.finish_deletion()
    }

    pub fn folders(&self) -> Result<Vec<Folder>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached("SELECT id, path, label, added_at FROM folders ORDER BY added_at, id")?;
        let rows =
            stmt.query_map([], |r| Ok(Folder { id: r.get(0)?, path: r.get(1)?, label: r.get(2)?, added_at: r.get(3)? }))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `path` must already be canonical and vetted by [`crate::context::folders::vet_folder`].
    pub fn add_folder(&self, path: &str, name: &str) -> Result<Folder> {
        let existing = self.folders()?;
        if let Some(f) = existing.iter().find(|f| f.path.eq_ignore_ascii_case(path)) {
            return Ok(f.clone());
        }
        let taken = |label: &str| existing.iter().any(|f| f.label.eq_ignore_ascii_case(label));
        let mut label = name.to_owned();
        let mut n = 2;
        while taken(&label) {
            label = format!("{name} ({n})");
            n += 1;
        }
        let f = Folder { id: new_id(), path: path.into(), label, added_at: now_ms() };
        self.conn().execute(
            "INSERT INTO folders(id, path, label, added_at) VALUES(?1, ?2, ?3, ?4)",
            params![f.id, f.path, f.label, f.added_at],
        )?;
        Ok(f)
    }

    pub fn remove_folder(&self, id: &str) -> Result<()> {
        self.conn().execute("DELETE FROM folders WHERE id = ?1", [id])?;
        Ok(())
    }
}
