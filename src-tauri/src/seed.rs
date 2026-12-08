use rusqlite::{params, Connection};

use crate::db::COUNCIL_ID;
use crate::error::AppResult;
use crate::models::Persona;

const SEED: &str = include_str!("personas.json");
const SEATED: [&str; 3] = ["p-marcus", "p-ada", "p-machiavelli"];

pub fn seed(conn: &Connection) -> AppResult<()> {
    let personas: Vec<Persona> = serde_json::from_str(SEED)?;
    let timestamp = chrono::Utc::now().to_rfc3339();

    for persona in &personas {
        conn.execute(
            "INSERT OR IGNORE INTO personas (
              id, name, headline, role, org, accent, summary, one_liner,
              domains_json, voice_json, worldview_json, positions_json, quotes_json,
              blind_spots_json, style, is_default, created_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                persona.id,
                persona.name,
                persona.headline,
                persona.role,
                persona.org,
                persona.accent,
                persona.summary,
                persona.one_liner,
                serde_json::to_string(&persona.domains)?,
                serde_json::to_string(&persona.voice)?,
                serde_json::to_string(&persona.worldview)?,
                serde_json::to_string(&persona.positions)?,
                serde_json::to_string(&persona.quotes)?,
                serde_json::to_string(&persona.blind_spots)?,
                persona.style,
                if persona.is_default { 1 } else { 0 },
                timestamp,
            ],
        )?;
    }

    conn.execute(
        "INSERT OR IGNORE INTO councils (id, name, description, created_at) VALUES (?, ?, ?, ?)",
        params![
            COUNCIL_ID,
            "The Long View",
            "Three older voices for decisions that keep you up at night.",
            timestamp,
        ],
    )?;

    for (position, persona_id) in SEATED.iter().enumerate() {
        conn.execute(
            "INSERT OR IGNORE INTO council_members (council_id, persona_id, position) VALUES (?, ?, ?)",
            params![COUNCIL_ID, persona_id, position as i64],
        )?;
    }

    Ok(())
}
