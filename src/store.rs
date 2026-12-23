use std::path::Path;
use std::time::Duration;

use rusqlite::{params, Connection, OpenFlags};

use crate::event::Event;
use crate::Result;

/// Forward-only migrations. Index i takes the database from version i to i+1.
const MIGRATIONS: &[&str] = &[
    "
    CREATE TABLE events (
        id          INTEGER PRIMARY KEY,
        session_id  TEXT NOT NULL,
        event       TEXT NOT NULL,
        tool_name   TEXT,
        tool_use_id TEXT,
        ts_ms       INTEGER NOT NULL,
        cwd         TEXT,
        payload     TEXT NOT NULL
    );
    CREATE INDEX events_session ON events (session_id, ts_ms, id);
    CREATE INDEX events_tool_use ON events (tool_use_id) WHERE tool_use_id IS NOT NULL;
",
    "
    ALTER TABLE events ADD COLUMN duration_ms INTEGER;
",
    "
    ALTER TABLE events ADD COLUMN agent_id TEXT;
    ALTER TABLE events ADD COLUMN prompt_id TEXT;
",
];

const SELECT_EVENT: &str =
    "SELECT session_id, event, tool_name, tool_use_id, ts_ms, cwd, duration_ms,
     agent_id, prompt_id, payload FROM events";

#[derive(Debug, Clone, PartialEq)]
pub struct SessionSummary {
    pub id: String,
    pub first_ms: i64,
    pub last_ms: i64,
    pub events: i64,
    pub tool_calls: i64,
}

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Open (creating if needed) the database and bring its schema up to date.
    pub fn open(path: &Path) -> Result<Store> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let conn = Connection::open(path)?;
        // Hooks run concurrently; wait briefly instead of failing on a lock.
        conn.busy_timeout(Duration::from_millis(2000))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrate(&conn, MIGRATIONS.len())?;
        Ok(Store { conn })
    }

    /// Open an existing database without any ability to write to it.
    pub fn open_read_only(path: &Path) -> Result<Store> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(Duration::from_millis(2000))?;
        let found = user_version(&conn)?;
        if found != MIGRATIONS.len() {
            return Err(format!(
                "database schema is v{found}, expected v{}; run any other wid command to migrate it",
                MIGRATIONS.len()
            )
            .into());
        }
        Ok(Store { conn })
    }

    pub fn insert(&self, e: &Event) -> Result<()> {
        self.conn
            .prepare_cached(
                "INSERT INTO events (session_id, event, tool_name, tool_use_id, ts_ms, cwd, duration_ms, agent_id, prompt_id, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?
            .execute(params![
                e.session_id,
                e.name,
                e.tool_name,
                e.tool_use_id,
                e.ts_ms,
                e.cwd,
                e.duration_ms,
                e.agent_id,
                e.prompt_id,
                e.payload
            ])?;
        Ok(())
    }

    pub fn count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM events", [], |r| r.get(0))?)
    }

    /// Events of one session in recording order.
    pub fn session_events(&self, session_id: &str) -> Result<Vec<Event>> {
        self.events(Some(session_id))
    }

    /// Events of one session, or of every session, in recording order.
    pub fn events(&self, session_id: Option<&str>) -> Result<Vec<Event>> {
        self.query_events(
            &format!("{SELECT_EVENT} WHERE ?1 IS NULL OR session_id = ?1 ORDER BY ts_ms, id"),
            params![session_id],
        )
    }

    /// One page of a session's events plus the session's total event count.
    pub fn session_events_page(
        &self,
        session_id: &str,
        offset: i64,
        limit: i64,
    ) -> Result<(i64, Vec<Event>)> {
        let total = self.conn.query_row(
            "SELECT COUNT(*) FROM events WHERE session_id = ?1",
            [session_id],
            |r| r.get(0),
        )?;
        let page = self.query_events(
            &format!("{SELECT_EVENT} WHERE session_id = ?1 ORDER BY ts_ms, id LIMIT ?2 OFFSET ?3"),
            params![session_id, limit, offset],
        )?;
        Ok((total, page))
    }

    /// Every event that shares one tool use id within a session.
    pub fn tool_use_events(&self, session_id: &str, tool_use_id: &str) -> Result<Vec<Event>> {
        self.query_events(
            &format!(
                "{SELECT_EVENT} WHERE session_id = ?1 AND tool_use_id = ?2 ORDER BY ts_ms, id"
            ),
            params![session_id, tool_use_id],
        )
    }

    fn query_events(&self, sql: &str, args: impl rusqlite::Params) -> Result<Vec<Event>> {
        let mut stmt = self.conn.prepare_cached(sql)?;
        let rows = stmt.query_map(args, |r| {
            Ok(Event {
                session_id: r.get(0)?,
                name: r.get(1)?,
                tool_name: r.get(2)?,
                tool_use_id: r.get(3)?,
                ts_ms: r.get(4)?,
                cwd: r.get(5)?,
                duration_ms: r.get(6)?,
                agent_id: r.get(7)?,
                prompt_id: r.get(8)?,
                payload: r.get(9)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// All sessions, oldest first.
    pub fn sessions(&self) -> Result<Vec<SessionSummary>> {
        let mut stmt = self.conn.prepare(
            "SELECT session_id, MIN(ts_ms), MAX(ts_ms), COUNT(*),
                    COALESCE(SUM(event = 'PreToolUse'), 0)
             FROM events GROUP BY session_id ORDER BY MIN(ts_ms), MIN(id)",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(SessionSummary {
                id: r.get(0)?,
                first_ms: r.get(1)?,
                last_ms: r.get(2)?,
                events: r.get(3)?,
                tool_calls: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Resolve a full session id or a unique prefix of one.
    pub fn resolve_session(&self, key: &str) -> Result<String> {
        let ids: Vec<String> = self.sessions()?.into_iter().map(|s| s.id).collect();
        if ids.iter().any(|id| id == key) {
            return Ok(key.to_owned());
        }
        let hits: Vec<&String> = ids.iter().filter(|id| id.starts_with(key)).collect();
        match hits.as_slice() {
            [one] => Ok((*one).clone()),
            [] => Err(format!("no session matches \"{key}\"").into()),
            many => Err(format!("\"{key}\" is ambiguous ({} sessions match)", many.len()).into()),
        }
    }

    pub fn schema_version(&self) -> Result<usize> {
        Ok(user_version(&self.conn)?)
    }
}

fn user_version(conn: &Connection) -> rusqlite::Result<usize> {
    conn.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
        .map(|v| v as usize)
}

/// Apply migrations up to `target`. Refuses a database written by a newer build.
fn migrate(conn: &Connection, target: usize) -> Result<()> {
    let current = user_version(conn)?;
    if current > MIGRATIONS.len() {
        return Err(format!(
            "database schema v{current} is newer than this build (v{})",
            MIGRATIONS.len()
        )
        .into());
    }
    for (i, sql) in MIGRATIONS.iter().enumerate().take(target).skip(current) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(session: &str, name: &str, ts: i64) -> Event {
        Event {
            session_id: session.into(),
            name: name.into(),
            tool_name: None,
            tool_use_id: None,
            ts_ms: ts,
            cwd: Some("/work".into()),
            duration_ms: None,
            agent_id: None,
            prompt_id: None,
            payload: format!(r#"{{"hook_event_name":"{name}"}}"#),
        }
    }

    #[test]
    fn open_creates_schema_at_latest_version() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("nested/events.db")).unwrap();
        assert_eq!(store.schema_version().unwrap(), MIGRATIONS.len());
        assert_eq!(store.count().unwrap(), 0);
    }

    #[test]
    fn wal_mode_is_enabled() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("e.db");
        let _store = Store::open(&path).unwrap();
        let conn = Connection::open(&path).unwrap();
        let mode: String = conn
            .query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn inserted_events_round_trip_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("e.db")).unwrap();
        store.insert(&event("a", "SessionStart", 10)).unwrap();
        store.insert(&event("b", "SessionStart", 11)).unwrap();
        store.insert(&event("a", "Stop", 20)).unwrap();
        let got = store.session_events("a").unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], event("a", "SessionStart", 10));
        assert_eq!(got[1].name, "Stop");
        assert_eq!(store.count().unwrap(), 3);
    }

    #[test]
    fn sessions_are_summarised_oldest_first() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("e.db")).unwrap();
        store.insert(&event("late", "SessionStart", 50)).unwrap();
        store.insert(&event("early", "SessionStart", 10)).unwrap();
        store.insert(&event("early", "PreToolUse", 15)).unwrap();
        store.insert(&event("early", "Stop", 30)).unwrap();
        let got = store.sessions().unwrap();
        assert_eq!(got[0].id, "early");
        assert_eq!((got[0].first_ms, got[0].last_ms), (10, 30));
        assert_eq!((got[0].events, got[0].tool_calls), (3, 1));
        assert_eq!(got[1].id, "late");
    }

    #[test]
    fn session_keys_resolve_by_unique_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("e.db")).unwrap();
        for id in ["abc-1", "abc-2", "xyz-1"] {
            store.insert(&event(id, "Stop", 1)).unwrap();
        }
        assert_eq!(store.resolve_session("xyz").unwrap(), "xyz-1");
        assert_eq!(store.resolve_session("abc-2").unwrap(), "abc-2");
        assert!(store
            .resolve_session("abc")
            .unwrap_err()
            .to_string()
            .contains("ambiguous"));
        assert!(store.resolve_session("nope").is_err());
    }

    #[test]
    fn read_only_store_reads_but_cannot_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("e.db");
        Store::open(&path)
            .unwrap()
            .insert(&event("a", "Stop", 1))
            .unwrap();
        let ro = Store::open_read_only(&path).unwrap();
        assert_eq!(ro.count().unwrap(), 1);
        assert!(ro.insert(&event("a", "Stop", 2)).is_err());
        assert!(Store::open_read_only(&dir.path().join("missing.db")).is_err());
    }

    #[test]
    fn events_without_a_filter_span_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("e.db")).unwrap();
        store.insert(&event("a", "Stop", 2)).unwrap();
        store.insert(&event("b", "Stop", 1)).unwrap();
        let all = store.events(None).unwrap();
        assert_eq!(all.iter().map(|e| e.ts_ms).collect::<Vec<_>>(), [1, 2]);
        assert_eq!(store.events(Some("a")).unwrap().len(), 1);
    }

    #[test]
    fn pages_and_tool_use_lookups() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&dir.path().join("e.db")).unwrap();
        for ts in 1..=5 {
            let mut e = event("a", "PreToolUse", ts);
            e.tool_use_id = Some(format!("t{}", ts % 2));
            store.insert(&e).unwrap();
        }
        store.insert(&event("b", "Stop", 9)).unwrap();
        let (total, page) = store.session_events_page("a", 1, 2).unwrap();
        assert_eq!(
            (total, page.iter().map(|e| e.ts_ms).collect::<Vec<_>>()),
            (5, vec![2, 3])
        );
        assert!(store.session_events_page("a", 10, 2).unwrap().1.is_empty());
        assert_eq!(store.tool_use_events("a", "t1").unwrap().len(), 3);
        assert!(store.tool_use_events("b", "t1").unwrap().is_empty());
    }

    #[test]
    fn reopening_is_idempotent_and_keeps_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("e.db");
        Store::open(&path)
            .unwrap()
            .insert(&event("a", "Stop", 1))
            .unwrap();
        let again = Store::open(&path).unwrap();
        assert_eq!(again.count().unwrap(), 1);
    }

    #[test]
    fn migrate_upgrades_an_older_database() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 0).unwrap();
        assert_eq!(user_version(&conn).unwrap(), 0);
        migrate(&conn, MIGRATIONS.len()).unwrap();
        assert_eq!(user_version(&conn).unwrap(), MIGRATIONS.len());
    }

    #[test]
    fn a_v1_database_gains_the_duration_column() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 1).unwrap();
        migrate(&conn, MIGRATIONS.len()).unwrap();
        conn.prepare("SELECT duration_ms FROM events").unwrap();
    }

    #[test]
    fn a_v2_database_gains_agent_and_prompt_columns() {
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn, 2).unwrap();
        migrate(&conn, MIGRATIONS.len()).unwrap();
        conn.prepare("SELECT agent_id, prompt_id FROM events")
            .unwrap();
    }

    #[test]
    fn a_newer_schema_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("e.db");
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", MIGRATIONS.len() as i64 + 1)
            .unwrap();
        drop(conn);
        let err = Store::open(&path).err().unwrap().to_string();
        assert!(err.contains("newer"), "{err}");
    }
}
