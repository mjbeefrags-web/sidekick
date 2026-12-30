use rusqlite::Connection;

use crate::Result;

/// Applied in order. Never edit a released entry; add a new one.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE settings(key TEXT PRIMARY KEY, value TEXT NOT NULL) STRICT;

    CREATE TABLE folders(
        id TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE, label TEXT NOT NULL UNIQUE, added_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE conversations(
        id TEXT PRIMARY KEY, title TEXT NOT NULL, mode TEXT NOT NULL,
        created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX conversations_recent ON conversations(updated_at DESC);

    CREATE TABLE messages(
        id TEXT PRIMARY KEY,
        conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
        role TEXT NOT NULL CHECK(role IN ('user','assistant')),
        content TEXT NOT NULL,
        mode TEXT NOT NULL,
        status TEXT NOT NULL CHECK(status IN ('streaming','complete','stopped','failed','interrupted')),
        error_code TEXT, error TEXT,
        model TEXT, destination TEXT,
        created_at INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX messages_by_conversation ON messages(conversation_id, id);

    CREATE TABLE message_context(
        id TEXT PRIMARY KEY,
        message_id TEXT NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        kind TEXT NOT NULL, label TEXT NOT NULL, detail TEXT NOT NULL,
        text TEXT NOT NULL, had_image INTEGER NOT NULL
    ) STRICT;
    CREATE INDEX context_by_message ON message_context(message_id, position);

    CREATE TABLE activity(
        id TEXT PRIMARY KEY,
        conversation_id TEXT REFERENCES conversations(id) ON DELETE SET NULL,
        message_id TEXT,
        tool TEXT NOT NULL, risk TEXT NOT NULL,
        title TEXT NOT NULL, resource TEXT NOT NULL,
        decision TEXT NOT NULL, outcome TEXT NOT NULL, detail TEXT NOT NULL,
        started_at INTEGER NOT NULL, finished_at INTEGER
    ) STRICT;
    CREATE INDEX activity_recent ON activity(started_at DESC);
    CREATE INDEX activity_by_message ON activity(message_id);

    CREATE TABLE memories(
        id TEXT PRIMARY KEY, content TEXT NOT NULL,
        conversation_id TEXT REFERENCES conversations(id) ON DELETE SET NULL,
        created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
    ) STRICT;

    CREATE TABLE notes(
        id TEXT PRIMARY KEY, title TEXT NOT NULL, body TEXT NOT NULL, created_at INTEGER NOT NULL
    ) STRICT;",
    // What a question went out with, and who got it, so that asking again can't share more.
    "ALTER TABLE messages ADD COLUMN include_memory INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE messages ADD COLUMN sent_to TEXT;",
    // Names of what a reply read, for the warning on later approvals.
    "ALTER TABLE messages ADD COLUMN sources TEXT NOT NULL DEFAULT '[]';",
];

pub const LATEST: i64 = MIGRATIONS.len() as i64;

pub fn version(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub fn pending(conn: &Connection) -> Result<bool> {
    Ok(version(conn)? < LATEST)
}

pub fn run(conn: &mut Connection) -> Result<()> {
    let from = version(conn)?;
    for (i, sql) in MIGRATIONS.iter().enumerate().skip(from as usize) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", i as i64 + 1)?;
        tx.commit()?;
        tracing::info!(version = i + 1, "database migrated");
    }
    Ok(())
}
