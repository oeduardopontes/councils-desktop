use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

use crate::error::{message, AppResult};
use crate::models::*;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS profile (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  name TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS settings (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS personas (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  source TEXT NOT NULL DEFAULT '',
  is_default INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS councils (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS council_members (
  council_id TEXT NOT NULL REFERENCES councils(id) ON DELETE CASCADE,
  persona_id TEXT NOT NULL REFERENCES personas(id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  PRIMARY KEY (council_id, persona_id)
);

CREATE TABLE IF NOT EXISTS sessions (
  id TEXT PRIMARY KEY,
  council_id TEXT NOT NULL REFERENCES councils(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS turns (
  id TEXT PRIMARY KEY,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  index_no INTEGER NOT NULL,
  question TEXT NOT NULL,
  context TEXT NOT NULL DEFAULT '',
  synthesis_json TEXT,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS replies (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
  persona_id TEXT NOT NULL REFERENCES personas(id) ON DELETE CASCADE,
  content TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS rebuttals (
  id TEXT PRIMARY KEY,
  turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
  persona_id TEXT NOT NULL REFERENCES personas(id) ON DELETE CASCADE,
  content TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sessions_updated ON sessions(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_turns_session ON turns(session_id, index_no);
CREATE INDEX IF NOT EXISTS idx_replies_turn ON replies(turn_id);
CREATE INDEX IF NOT EXISTS idx_rebuttals_turn ON rebuttals(turn_id);
"#;

pub const DEFAULT_MODEL: &str = "gemini-3.8-flash";
pub const COUNCIL_ID: &str = "c-long-view";

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

pub fn open(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.execute_batch(SCHEMA)?;
    // Up to 0.1.4, councillors were stored in separate columns. Those stay, unused.
    let has_source = conn
        .prepare("SELECT 1 FROM pragma_table_info('personas') WHERE name = 'source'")?
        .exists([])?;
    if !has_source {
        conn.execute_batch("ALTER TABLE personas ADD COLUMN source TEXT NOT NULL DEFAULT ''")?;
    }
    conn.pragma_update(None, "user_version", 2)?;
    crate::seed::seed(&conn)?;
    Ok(conn)
}

/// Reads councillors from their saved files, leaving out any that can't be read.
fn read_personas(
    stmt: &mut rusqlite::Statement<'_>,
    params: impl rusqlite::Params,
) -> AppResult<Vec<Persona>> {
    let sources = stmt
        .query_map(params, |row| row.get::<_, String>("source"))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(sources
        .iter()
        .filter_map(|source| Persona::parse(source).ok())
        .collect())
}

pub fn get_personas(conn: &Connection) -> AppResult<Vec<Persona>> {
    let mut stmt =
        conn.prepare("SELECT source FROM personas ORDER BY is_default DESC, name ASC")?;
    read_personas(&mut stmt, [])
}

pub fn get_council(conn: &Connection) -> AppResult<Option<Council>> {
    let council = conn
        .query_row(
            "SELECT id, name, description FROM councils WHERE id = ?",
            [COUNCIL_ID],
            |row| {
                Ok(Council {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    description: row.get(2)?,
                    personas: Vec::new(),
                })
            },
        )
        .optional()?;

    let Some(mut council) = council else {
        return Ok(None);
    };

    let mut stmt = conn.prepare(
        "SELECT p.source FROM council_members cm
         JOIN personas p ON p.id = cm.persona_id
         WHERE cm.council_id = ?
         ORDER BY cm.position ASC",
    )?;
    council.personas = read_personas(&mut stmt, [COUNCIL_ID])?;
    Ok(Some(council))
}

pub fn get_profile(conn: &Connection) -> AppResult<Option<Profile>> {
    let profile = conn
        .query_row("SELECT name FROM profile WHERE id = 1", [], |row| {
            Ok(Profile { name: row.get(0)? })
        })
        .optional()?;
    Ok(profile)
}

pub fn save_profile(conn: &Connection, name: &str) -> AppResult<Profile> {
    let clean = name.trim();
    if clean.is_empty() || clean.chars().count() > 80 {
        return message("Use a name between 1 and 80 characters.");
    }
    conn.execute(
        "INSERT INTO profile (id, name, created_at) VALUES (1, ?, ?)
         ON CONFLICT(id) DO UPDATE SET name = excluded.name",
        params![clean, now()],
    )?;
    Ok(Profile {
        name: clean.to_string(),
    })
}

pub fn get_setting(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    let value = conn
        .query_row("SELECT value FROM settings WHERE key = ?", [key], |row| row.get(0))
        .optional()?;
    Ok(value)
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?, ?)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn get_model(conn: &Connection) -> AppResult<String> {
    let model = get_setting(conn, "gemini_model")?.unwrap_or_else(|| DEFAULT_MODEL.to_string());
    // The original desktop build defaulted to a model Google has since retired.
    // Migrate it silently rather than making the first question fail with a 404.
    if matches!(
        model.as_str(),
        "gemini-2.5-flash" | "gemini-2.0-flash" | "gemini-1.5-flash"
    ) {
        return Ok(DEFAULT_MODEL.to_string());
    }
    Ok(model)
}

pub fn set_model(conn: &Connection, model: &str) -> AppResult<()> {
    let clean = model.trim();
    if clean.is_empty() || clean.chars().count() > 120 {
        return message("Enter a model id.");
    }
    set_setting(conn, "gemini_model", clean)
}

fn title_from_question(question: &str) -> String {
    let clean = question.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.chars().count() <= 78 {
        return clean;
    }
    if let Some(dot) = clean.char_indices().take(78).filter(|(_, c)| *c == '.').map(|(i, _)| i).last() {
        if dot > 24 {
            return clean[..=dot].to_string();
        }
    }
    let mut cut: String = clean.chars().take(75).collect();
    if let Some(last_space) = cut.rfind(' ') {
        cut.truncate(last_space);
    }
    format!("{cut}…")
}

pub fn create_session(conn: &Connection, question: &str, context: &str) -> AppResult<CreatedTurn> {
    let session_id = uuid::Uuid::new_v4().to_string();
    let turn_id = uuid::Uuid::new_v4().to_string();
    let timestamp = now();
    conn.execute(
        "INSERT INTO sessions (id, council_id, title, created_at, updated_at) VALUES (?, ?, ?, ?, ?)",
        params![session_id, COUNCIL_ID, title_from_question(question), timestamp, timestamp],
    )?;
    conn.execute(
        "INSERT INTO turns (id, session_id, index_no, question, context, created_at) VALUES (?, ?, 0, ?, ?, ?)",
        params![turn_id, session_id, question.trim(), context.trim(), timestamp],
    )?;
    Ok(CreatedTurn {
        session_id,
        turn_id,
    })
}

pub fn create_turn(conn: &Connection, session_id: &str, question: &str, context: &str) -> AppResult<String> {
    let exists: Option<String> = conn
        .query_row("SELECT id FROM sessions WHERE id = ?", [session_id], |row| row.get(0))
        .optional()?;
    if exists.is_none() {
        return message("That session no longer exists.");
    }
    let index: i64 = conn.query_row(
        "SELECT COALESCE(MAX(index_no), -1) + 1 FROM turns WHERE session_id = ?",
        [session_id],
        |row| row.get(0),
    )?;
    let turn_id = uuid::Uuid::new_v4().to_string();
    let timestamp = now();
    conn.execute(
        "INSERT INTO turns (id, session_id, index_no, question, context, created_at) VALUES (?, ?, ?, ?, ?, ?)",
        params![turn_id, session_id, index, question.trim(), context.trim(), timestamp],
    )?;
    conn.execute("UPDATE sessions SET updated_at = ? WHERE id = ?", params![timestamp, session_id])?;
    Ok(turn_id)
}

pub fn list_sessions(conn: &Connection, limit: u32) -> AppResult<Vec<SessionSummary>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.title, s.created_at, s.updated_at,
                (SELECT COUNT(*) FROM turns t WHERE t.session_id = s.id) AS turns
         FROM sessions s
         ORDER BY s.updated_at DESC
         LIMIT ?",
    )?;
    let rows = stmt.query_map([limit as i64], |row| {
        Ok(SessionSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            created_at: row.get(2)?,
            updated_at: row.get(3)?,
            turns: row.get(4)?,
        })
    })?;
    let mut sessions = Vec::new();
    for row in rows {
        sessions.push(row?);
    }
    Ok(sessions)
}

fn load_turn(row: &rusqlite::Row<'_>) -> rusqlite::Result<Turn> {
    let synthesis_json: Option<String> = row.get("synthesis_json")?;
    Ok(Turn {
        id: row.get("id")?,
        index_no: row.get("index_no")?,
        question: row.get("question")?,
        context: row.get("context")?,
        synthesis: synthesis_json.and_then(|value| serde_json::from_str(&value).ok()),
        replies: Vec::new(),
        rebuttals: Vec::new(),
        created_at: row.get("created_at")?,
    })
}

pub fn get_session(conn: &Connection, session_id: &str) -> AppResult<Option<SessionDetail>> {
    let session = conn
        .query_row(
            "SELECT id, title, created_at, updated_at FROM sessions WHERE id = ?",
            [session_id],
            |row| {
                Ok(SessionDetail {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    created_at: row.get(2)?,
                    updated_at: row.get(3)?,
                    turns: Vec::new(),
                })
            },
        )
        .optional()?;

    let Some(mut session) = session else {
        return Ok(None);
    };

    let mut stmt = conn.prepare("SELECT * FROM turns WHERE session_id = ? ORDER BY index_no ASC")?;
    let rows = stmt.query_map([session_id], load_turn)?;
    for row in rows {
        session.turns.push(row?);
    }

    for turn in &mut session.turns {
        let mut reply_stmt = conn.prepare(
            "SELECT persona_id, content FROM replies WHERE turn_id = ? ORDER BY created_at ASC",
        )?;
        let replies = reply_stmt.query_map([&turn.id], |row| {
            Ok(Reply {
                persona_id: row.get(0)?,
                content: row.get(1)?,
            })
        })?;
        for reply in replies {
            turn.replies.push(reply?);
        }

        let mut rebuttal_stmt = conn.prepare(
            "SELECT persona_id, content FROM rebuttals WHERE turn_id = ? ORDER BY created_at ASC",
        )?;
        let rebuttals = rebuttal_stmt.query_map([&turn.id], |row| {
            Ok(Reply {
                persona_id: row.get(0)?,
                content: row.get(1)?,
            })
        })?;
        for rebuttal in rebuttals {
            turn.rebuttals.push(rebuttal?);
        }
    }

    Ok(Some(session))
}

pub fn save_reply(conn: &Connection, turn_id: &str, persona_id: &str, content: &str) -> AppResult<()> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM replies WHERE turn_id = ? AND persona_id = ?",
            params![turn_id, persona_id],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => {
            conn.execute("UPDATE replies SET content = ? WHERE id = ?", params![content, id])?;
        }
        None => {
            conn.execute(
                "INSERT INTO replies (id, turn_id, persona_id, content, created_at) VALUES (?, ?, ?, ?, ?)",
                params![uuid::Uuid::new_v4().to_string(), turn_id, persona_id, content, now()],
            )?;
        }
    }
    Ok(())
}

pub fn save_rebuttal(conn: &Connection, turn_id: &str, persona_id: &str, content: &str) -> AppResult<()> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM rebuttals WHERE turn_id = ? AND persona_id = ?",
            params![turn_id, persona_id],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => {
            conn.execute("UPDATE rebuttals SET content = ? WHERE id = ?", params![content, id])?;
        }
        None => {
            conn.execute(
                "INSERT INTO rebuttals (id, turn_id, persona_id, content, created_at) VALUES (?, ?, ?, ?, ?)",
                params![uuid::Uuid::new_v4().to_string(), turn_id, persona_id, content, now()],
            )?;
        }
    }
    Ok(())
}

pub fn save_synthesis(conn: &Connection, turn_id: &str, synthesis: &Synthesis) -> AppResult<()> {
    let json = serde_json::to_string(synthesis)?;
    conn.execute("UPDATE turns SET synthesis_json = ? WHERE id = ?", params![json, turn_id])?;
    Ok(())
}

pub fn get_turn_context(conn: &Connection, turn_id: &str) -> AppResult<TurnContext> {
    let session_id: Option<String> = conn
        .query_row("SELECT session_id FROM turns WHERE id = ?", [turn_id], |row| row.get(0))
        .optional()?;
    let Some(session_id) = session_id else {
        return message("That round no longer exists.");
    };
    let session = get_session(conn, &session_id)?
        .ok_or_else(|| crate::error::AppError::Message("That session no longer exists.".into()))?;
    let council = get_council(conn)?
        .ok_or_else(|| crate::error::AppError::Message("The default council is missing.".into()))?;
    let turn = session
        .turns
        .iter()
        .find(|turn| turn.id == turn_id)
        .cloned()
        .ok_or_else(|| crate::error::AppError::Message("That round no longer exists.".into()))?;
    let history = session
        .turns
        .iter()
        .filter(|item| item.index_no < turn.index_no)
        .cloned()
        .collect();

    Ok(TurnContext {
        question: turn.question.clone(),
        context: turn.context.clone(),
        history,
        council,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Synthesis;

    fn temp_db() -> (std::path::PathBuf, Connection) {
        let path = std::env::temp_dir().join(format!("councils-test-{}.db", uuid::Uuid::new_v4()));
        let conn = open(&path).expect("open test database");
        (path, conn)
    }

    #[test]
    fn an_existing_install_gets_new_councillors_and_keeps_its_sessions() {
        let path = std::env::temp_dir().join(format!("councils-old-{}.db", uuid::Uuid::new_v4()));
        let old = Connection::open(&path).expect("old db");
        old.execute_batch(include_str!("../tests/fixtures/db-0.1.4.sql")).expect("0.1.4 data");
        drop(old);

        let conn = open(&path).expect("upgrade");
        let council = get_council(&conn).expect("council").expect("council");
        let names: Vec<&str> = council.personas.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Marcus Aurelius", "Ada Lovelace", "Niccolò Machiavelli"]);
        assert!(!council.personas[0].thinks.contains("Old belief"));

        let session = get_session(&conn, "s1").expect("session").expect("session");
        assert_eq!(session.turns[0].question, "An old question?");
        assert_eq!(session.turns[0].replies[0].content, "An old answer.");
        assert_eq!(session.turns[0].rebuttals[0].content, "An old response.");

        // Later updates arrive too, and opening twice changes nothing.
        drop(conn);
        let conn = open(&path).expect("open again");
        let marcus = include_str!("../personas/marcus-aurelius.md");
        let edited = marcus.replace("## Thinks\n", "## Thinks\nA new belief.\n");
        crate::seed::seed_from(&conn, &[("marcus-aurelius.md", &edited)]).expect("update");
        let council = get_council(&conn).expect("council").expect("council");
        assert!(council.personas[0].thinks.starts_with("A new belief."));
        assert_eq!(council.personas.len(), 3);
        drop(conn);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_broken_file_leaves_the_rest_working() {
        let marcus = ("marcus.md", include_str!("../personas/marcus-aurelius.md"));
        let ada = include_str!("../personas/ada-lovelace.md");
        let broken = ada.replace("accent: cobalt", "accent: pink");

        // On a new install the councillor is absent.
        let conn = Connection::open_in_memory().expect("db");
        conn.pragma_update(None, "foreign_keys", "ON").expect("pragma");
        conn.execute_batch(SCHEMA).expect("schema");
        crate::seed::seed_from(&conn, &[marcus, ("ada.md", &broken)]).expect("seed");
        assert_eq!(get_council(&conn).unwrap().unwrap().personas.len(), 1);

        // On an existing one, the last version that worked stays.
        crate::seed::seed_from(&conn, &[marcus, ("ada.md", ada)]).expect("seed");
        crate::seed::seed_from(&conn, &[marcus, ("ada.md", &broken)]).expect("seed");
        let council = get_council(&conn).unwrap().unwrap();
        assert_eq!(council.personas[1].accent, "cobalt");
    }

    #[test]
    fn seeds_the_default_council_and_personas() {
        let (path, conn) = temp_db();
        let council = get_council(&conn).expect("council").expect("seeded council");
        assert_eq!(council.name, "The Long View");
        assert_eq!(council.personas.len(), 3);
        assert!(council.personas.iter().any(|persona| persona.name == "Ada Lovelace"));
        assert_eq!(get_personas(&conn).expect("personas").len(), 3);
        drop(conn);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn migrates_the_retired_desktop_default_model() {
        let (path, conn) = temp_db();
        set_setting(&conn, "gemini_model", "gemini-2.5-flash").expect("setting");
        assert_eq!(get_model(&conn).expect("model"), DEFAULT_MODEL);
        drop(conn);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn round_trips_a_session_with_replies_rebuttals_and_synthesis() {
        let (path, conn) = temp_db();
        let profile = save_profile(&conn, "Eduardo").expect("profile");
        assert_eq!(profile.name, "Eduardo");

        let created = create_session(&conn, "Should I take the job or build the studio?", "")
            .expect("session");
        save_reply(&conn, &created.turn_id, "p-marcus", "Take the studio seriously.")
            .expect("reply");
        save_rebuttal(&conn, &created.turn_id, "p-ada", "Model it first.").expect("rebuttal");
        let synthesis = Synthesis {
            consensus: vec!["Test it.".into()],
            disagreements: vec![],
            movements: vec!["Marcus moved.".into()],
            sharpest_objection: "The clock.".into(),
            recommendation: "Run a ninety-day test.".into(),
            next_actions: vec!["Set a date.".into()],
            open_questions: vec![],
            confidence: "medium".into(),
        };
        save_synthesis(&conn, &created.turn_id, &synthesis).expect("synthesis");

        let detail = get_session(&conn, &created.session_id)
            .expect("detail")
            .expect("session");
        assert_eq!(detail.turns.len(), 1);
        assert_eq!(detail.turns[0].replies.len(), 1);
        assert_eq!(detail.turns[0].rebuttals.len(), 1);
        assert_eq!(
            detail.turns[0].synthesis.as_ref().expect("synthesis").movements,
            vec!["Marcus moved."]
        );

        let follow_up = create_turn(&conn, &created.session_id, "What if I fail?", "")
            .expect("follow-up");
        assert_ne!(follow_up, created.turn_id);
        assert_eq!(get_turn_context(&conn, &follow_up).expect("context").history.len(), 1);

        drop(conn);
        let _ = std::fs::remove_file(path);
    }
}
