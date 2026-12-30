use rusqlite::{Row, params};
use serde::Serialize;

use super::Store;
use crate::{Result, now_ms, permissions::Risk};

/// One proposed or executed tool call. Entries describe what happened; they don't hold the
/// contents that were read.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityEntry {
    pub id: String,
    pub conversation_id: Option<String>,
    pub message_id: Option<String>,
    pub tool: String,
    pub risk: String,
    pub title: String,
    pub resource: String,
    /// allowed (by your settings), approved, denied, expired or blocked
    pub decision: String,
    /// running, done, failed, not_run, stopped or interrupted
    pub outcome: String,
    pub detail: String,
    pub started_at: i64,
    pub finished_at: Option<i64>,
}

fn entry(r: &Row) -> rusqlite::Result<ActivityEntry> {
    Ok(ActivityEntry {
        id: r.get(0)?,
        conversation_id: r.get(1)?,
        message_id: r.get(2)?,
        tool: r.get(3)?,
        risk: r.get(4)?,
        title: r.get(5)?,
        resource: r.get(6)?,
        decision: r.get(7)?,
        outcome: r.get(8)?,
        detail: r.get(9)?,
        started_at: r.get(10)?,
        finished_at: r.get(11)?,
    })
}

const COLUMNS: &str =
    "id, conversation_id, message_id, tool, risk, title, resource, decision, outcome, detail, started_at, finished_at";

pub fn risk_text(risk: Risk) -> &'static str {
    match risk {
        Risk::None => "none",
        Risk::ReadOnly => "read_only",
        Risk::Reversible => "reversible",
        Risk::Sensitive => "sensitive",
    }
}

impl Store {
    pub fn record_activity(&self, e: &ActivityEntry) -> Result<()> {
        self.conn().execute(
            &format!(
                "INSERT INTO activity({COLUMNS}) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT(id) DO UPDATE SET decision = excluded.decision, outcome = excluded.outcome,
                     detail = excluded.detail, finished_at = excluded.finished_at"
            ),
            params![
                e.id,
                e.conversation_id,
                e.message_id,
                e.tool,
                e.risk,
                e.title,
                e.resource,
                e.decision,
                e.outcome,
                e.detail,
                e.started_at,
                e.finished_at
            ],
        )?;
        Ok(())
    }

    pub fn activity(&self, limit: u32) -> Result<Vec<ActivityEntry>> {
        let conn = self.conn();
        let mut stmt =
            conn.prepare_cached(&format!("SELECT {COLUMNS} FROM activity ORDER BY started_at DESC, id DESC LIMIT ?1"))?;
        Ok(stmt.query_map([limit.min(1000)], entry)?.collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn activity_for_message(&self, message_id: &str) -> Result<Vec<ActivityEntry>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(&format!("SELECT {COLUMNS} FROM activity WHERE message_id = ?1 ORDER BY id"))?;
        Ok(stmt.query_map([message_id], entry)?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn clear_activity(&self) -> Result<()> {
        self.conn().execute("DELETE FROM activity", [])?;
        self.finish_deletion()
    }

    /// Something the user did directly (saved a memory, approved a folder), for the same history.
    pub fn record_user_action(&self, tool: &str, title: &str, resource: &str) -> Result<()> {
        let now = now_ms();
        self.record_activity(&ActivityEntry {
            id: crate::new_id(),
            conversation_id: None,
            message_id: None,
            tool: tool.into(),
            risk: "none".into(),
            title: title.into(),
            resource: resource.into(),
            decision: "you".into(),
            outcome: "done".into(),
            detail: String::new(),
            started_at: now,
            finished_at: Some(now),
        })
    }
}
