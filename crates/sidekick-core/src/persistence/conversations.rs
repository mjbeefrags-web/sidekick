use rusqlite::{OptionalExtension, Row, params};
use serde::Serialize;

use super::{Store, activity::ActivityEntry, like};
use crate::{CoreError, Result, context::ContextKind, new_id, now_ms, permissions::Mode};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationSummary {
    pub id: String,
    pub title: String,
    pub mode: Mode,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    #[serde(flatten)]
    pub summary: ConversationSummary,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Streaming,
    Complete,
    Stopped,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub mode: Mode,
    pub status: Status,
    pub error_code: Option<String>,
    pub error: Option<String>,
    pub model: Option<String>,
    /// "local", "network" or "cloud": where this message was processed.
    pub destination: Option<String>,
    pub created_at: i64,
    pub context: Vec<SentContext>,
    pub steps: Vec<ActivityEntry>,
    /// Whether saved memories go along with this question.
    pub include_memory: bool,
    /// Who received the conversation up to here, for a reply. See `Engine::unshared`.
    #[serde(skip)]
    pub sent_to: Option<String>,
    /// Names of outside content a reply read.
    #[serde(skip)]
    pub sources: Vec<String>,
}

/// Context as it was sent. Images are not kept, only the fact that there was one.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentContext {
    pub id: String,
    pub kind: ContextKind,
    pub label: String,
    pub detail: String,
    pub text: String,
    pub had_image: bool,
}

pub(crate) fn to_text<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        _ => String::new(),
    }
}

pub(crate) fn from_text<T: serde::de::DeserializeOwned + Default>(text: String) -> T {
    serde_json::from_value(serde_json::Value::String(text)).unwrap_or_default()
}

fn summary(r: &Row) -> rusqlite::Result<ConversationSummary> {
    Ok(ConversationSummary { id: r.get(0)?, title: r.get(1)?, mode: from_text(r.get(2)?), updated_at: r.get(3)? })
}

fn status(text: &str) -> Status {
    match text {
        "streaming" => Status::Streaming,
        "complete" => Status::Complete,
        "stopped" => Status::Stopped,
        "interrupted" => Status::Interrupted,
        _ => Status::Failed,
    }
}

const MESSAGE_COLUMNS: &str = "id, conversation_id, role, content, mode, status, error_code, error, model, destination, created_at, include_memory, sent_to, sources";

fn message(r: &Row) -> rusqlite::Result<Message> {
    Ok(Message {
        id: r.get(0)?,
        conversation_id: r.get(1)?,
        role: r.get(2)?,
        content: r.get(3)?,
        mode: from_text(r.get(4)?),
        status: status(&r.get::<_, String>(5)?),
        error_code: r.get(6)?,
        error: r.get(7)?,
        model: r.get(8)?,
        destination: r.get(9)?,
        created_at: r.get(10)?,
        context: vec![],
        steps: vec![],
        include_memory: r.get(11)?,
        sent_to: r.get(12)?,
        sources: serde_json::from_str(&r.get::<_, String>(13)?).unwrap_or_default(),
    })
}

pub fn title_from(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.is_empty() {
        return "Untitled".into();
    }
    if line.chars().count() <= 60 {
        return line;
    }
    let cut: String = line.chars().take(58).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(head, _)| head);
    format!("{cut}…")
}

impl Store {
    pub fn conversations(&self, query: &str, limit: u32) -> Result<Vec<ConversationSummary>> {
        let conn = self.conn();
        let query = query.trim();
        let mut stmt = conn.prepare_cached(
            "SELECT id, title, mode, updated_at FROM conversations c
             WHERE ?1 = '' OR title LIKE ?2 ESCAPE '\\'
                OR EXISTS(SELECT 1 FROM messages m WHERE m.conversation_id = c.id AND m.content LIKE ?2 ESCAPE '\\')
             ORDER BY updated_at DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![query, like(query), limit.min(500)], summary)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn conversation(&self, id: &str) -> Result<Conversation> {
        let mut messages = {
            let conn = self.conn();
            let mut stmt =
                conn.prepare_cached(&format!("SELECT {MESSAGE_COLUMNS} FROM messages WHERE conversation_id = ?1 ORDER BY id"))?;
            stmt.query_map([id], message)?.collect::<rusqlite::Result<Vec<_>>>()?
        };
        for m in &mut messages {
            if m.role == "user" {
                m.context = self.message_context(&m.id)?;
            } else {
                m.steps = self.activity_for_message(&m.id)?;
            }
        }
        let summary = self
            .conn()
            .query_row("SELECT id, title, mode, updated_at FROM conversations WHERE id = ?1", [id], summary)
            .optional()?
            .ok_or_else(|| CoreError::not_found("That conversation"))?;
        Ok(Conversation { summary, messages })
    }

    pub fn message(&self, id: &str) -> Result<Message> {
        let mut m = self
            .conn()
            .query_row(&format!("SELECT {MESSAGE_COLUMNS} FROM messages WHERE id = ?1"), [id], message)
            .optional()?
            .ok_or_else(|| CoreError::not_found("That message"))?;
        m.context = self.message_context(id)?;
        m.steps = self.activity_for_message(id)?;
        Ok(m)
    }

    fn message_context(&self, message_id: &str) -> Result<Vec<SentContext>> {
        let conn = self.conn();
        let mut stmt = conn.prepare_cached(
            "SELECT id, kind, label, detail, text, had_image FROM message_context WHERE message_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map([message_id], |r| {
            Ok(SentContext {
                id: r.get(0)?,
                kind: from_text(r.get(1)?),
                label: r.get(2)?,
                detail: r.get(3)?,
                text: r.get(4)?,
                had_image: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create_conversation(&self, first_message: &str, mode: Mode) -> Result<ConversationSummary> {
        let now = now_ms();
        let c = ConversationSummary { id: new_id(), title: title_from(first_message), mode, updated_at: now };
        self.conn().execute(
            "INSERT INTO conversations(id, title, mode, created_at, updated_at) VALUES(?1, ?2, ?3, ?4, ?4)",
            params![c.id, c.title, to_text(&mode), now],
        )?;
        Ok(c)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<()> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(CoreError::invalid("Use a title between 1 and 200 characters."));
        }
        match self.conn().execute("UPDATE conversations SET title = ?2 WHERE id = ?1", params![id, title])? {
            0 => Err(CoreError::not_found("That conversation")),
            _ => Ok(()),
        }
    }

    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            // Activity titles can quote what was read or opened, so they go with the conversation.
            tx.execute("DELETE FROM activity WHERE conversation_id = ?1", [id])?;
            tx.execute("DELETE FROM conversations WHERE id = ?1", [id])?;
            tx.commit()?;
        }
        self.finish_deletion()
    }

    pub fn delete_all_conversations(&self) -> Result<()> {
        {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            tx.execute("DELETE FROM activity WHERE conversation_id IS NOT NULL", [])?;
            tx.execute("DELETE FROM conversations", [])?;
            tx.commit()?;
        }
        self.finish_deletion()
    }

    pub fn add_user_message(
        &self,
        conversation_id: &str,
        content: &str,
        mode: Mode,
        include_memory: bool,
        context: &[SentContext],
    ) -> Result<Message> {
        let (id, now) = (new_id(), now_ms());
        {
            let mut conn = self.conn();
            let tx = conn.transaction()?;
            tx.execute(
                "INSERT INTO messages(id, conversation_id, role, content, mode, status, created_at, include_memory)
                 VALUES(?1, ?2, 'user', ?3, ?4, 'complete', ?5, ?6)",
                params![id, conversation_id, content, to_text(&mode), now, include_memory],
            )?;
            for (i, c) in context.iter().enumerate() {
                tx.execute(
                    "INSERT INTO message_context(id, message_id, position, kind, label, detail, text, had_image)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![new_id(), id, i as i64, to_text(&c.kind), c.label, c.detail, c.text, c.had_image],
                )?;
            }
            tx.execute(
                "UPDATE conversations SET updated_at = ?2, mode = ?3 WHERE id = ?1",
                params![conversation_id, now, to_text(&mode)],
            )?;
            tx.commit()?;
        }
        self.message(&id)
    }

    pub fn start_assistant_message(
        &self,
        conversation_id: &str,
        mode: Mode,
        model: &str,
        destination: &str,
        sent_to: &str,
    ) -> Result<Message> {
        let id = new_id();
        self.conn().execute(
            "INSERT INTO messages(id, conversation_id, role, content, mode, status, model, destination, created_at, sent_to)
             VALUES(?1, ?2, 'assistant', '', ?3, 'streaming', ?4, ?5, ?6, ?7)",
            params![id, conversation_id, to_text(&mode), model, destination, now_ms(), sent_to],
        )?;
        self.message(&id)
    }

    pub fn add_source(&self, id: &str, label: &str) -> Result<()> {
        self.conn()
            .execute("UPDATE messages SET sources = json_insert(sources, '$[#]', ?2) WHERE id = ?1", params![id, label])?;
        Ok(())
    }

    pub fn save_partial(&self, id: &str, content: &str) -> Result<()> {
        self.conn().execute("UPDATE messages SET content = ?2 WHERE id = ?1", params![id, content])?;
        Ok(())
    }

    pub fn finish_message(&self, id: &str, content: &str, status: Status, error: Option<(&str, &str)>) -> Result<Message> {
        self.conn().execute(
            "UPDATE messages SET content = ?2, status = ?3, error_code = ?4, error = ?5 WHERE id = ?1",
            params![id, content, to_text(&status), error.map(|e| e.0), error.map(|e| e.1)],
        )?;
        let m = self.message(id)?;
        self.conn().execute("UPDATE conversations SET updated_at = ?2 WHERE id = ?1", params![m.conversation_id, now_ms()])?;
        Ok(m)
    }

    pub fn delete_message(&self, id: &str) -> Result<()> {
        self.conn().execute("DELETE FROM messages WHERE id = ?1", [id])?;
        Ok(())
    }

    /// Removes the replies after the last user message, for retry and regenerate.
    pub fn drop_replies_after_last_question(&self, conversation_id: &str) -> Result<Message> {
        let last: Option<String> = self
            .conn()
            .query_row(
                "SELECT id FROM messages WHERE conversation_id = ?1 AND role = 'user' ORDER BY id DESC LIMIT 1",
                [conversation_id],
                |r| r.get(0),
            )
            .optional()?;
        let last = last.ok_or_else(|| CoreError::invalid("There is nothing to answer yet."))?;
        self.conn().execute("DELETE FROM messages WHERE conversation_id = ?1 AND id > ?2", params![conversation_id, last])?;
        self.message(&last)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_are_short_and_single_line() {
        assert_eq!(title_from("  why is\nmy game stuttering? "), "why is my game stuttering?");
        assert!(title_from(&"word ".repeat(40)).chars().count() <= 60);
        assert_eq!(title_from("  "), "Untitled");
    }

    #[test]
    fn search_matches_message_text_and_treats_wildcards_literally() {
        let s = Store::in_memory().unwrap();
        let a = s.create_conversation("Budget", Mode::Ask).unwrap();
        s.add_user_message(&a.id, "growth was 50% last year", Mode::Ask, true, &[]).unwrap();
        let b = s.create_conversation("Other", Mode::Ask).unwrap();
        s.add_user_message(&b.id, "growth was 500 last year", Mode::Ask, true, &[]).unwrap();
        let hits = s.conversations("50%", 10).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, a.id);
    }

    #[test]
    fn regenerate_keeps_the_question_and_drops_the_answer() {
        let s = Store::in_memory().unwrap();
        let c = s.create_conversation("Q", Mode::Ask).unwrap();
        s.add_user_message(&c.id, "Q", Mode::Ask, true, &[]).unwrap();
        let a = s.start_assistant_message(&c.id, Mode::Ask, "m", "local", "local").unwrap();
        s.finish_message(&a.id, "A", Status::Complete, None).unwrap();
        assert_eq!(s.drop_replies_after_last_question(&c.id).unwrap().content, "Q");
        assert_eq!(s.conversation(&c.id).unwrap().messages.len(), 1);
    }
}
