use rusqlite::{params, Connection};

use crate::db::COUNCIL_ID;
use crate::error::AppResult;
use crate::persona::Persona;

/// The councillors that come with the app, in the order they are seated.
const FILES: [(&str, &str); 3] = [
    ("marcus-aurelius.md", include_str!("../personas/marcus-aurelius.md")),
    ("ada-lovelace.md", include_str!("../personas/ada-lovelace.md")),
    ("niccolo-machiavelli.md", include_str!("../personas/niccolo-machiavelli.md")),
];

/// The readable councillors with their file text, and a message for each file that isn't.
fn load<'a>(files: &[(&str, &'a str)]) -> (Vec<(Persona, &'a str)>, Vec<String>) {
    let mut personas: Vec<(Persona, &str)> = Vec::new();
    let mut problems = Vec::new();
    for (name, text) in files {
        match Persona::parse(text) {
            Ok(persona) if personas.iter().any(|(other, _)| other.id == persona.id) => {
                problems.push(format!("{name}: another file already uses the id \"{}\".", persona.id));
            }
            Ok(persona) => personas.push((persona, text)),
            Err(problem) => problems.push(format!("{name}: {problem}.")),
        }
    }
    (personas, problems)
}

pub fn problems() -> Vec<String> {
    load(&FILES).1
}

pub fn seed(conn: &Connection) -> AppResult<()> {
    seed_from(conn, &FILES)
}

pub fn seed_from(conn: &Connection, files: &[(&str, &str)]) -> AppResult<()> {
    let timestamp = chrono::Utc::now().to_rfc3339();

    conn.execute(
        "INSERT OR IGNORE INTO councils (id, name, description, created_at) VALUES (?, ?, ?, ?)",
        params![
            COUNCIL_ID,
            "The Long View",
            "Three older voices for decisions that keep you up at night.",
            timestamp,
        ],
    )?;

    // A broken file is skipped, so an existing install keeps the last version that worked.
    for (persona, text) in load(files).0 {
        conn.execute(
            "INSERT INTO personas (id, name, source, is_default, created_at) VALUES (?, ?, ?, 1, ?)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, source = excluded.source",
            params![persona.id, persona.name, text, timestamp],
        )?;
        let seat = files.iter().position(|(_, other)| *other == text).unwrap_or(0);
        conn.execute(
            "INSERT OR IGNORE INTO council_members (council_id, persona_id, position) VALUES (?, ?, ?)",
            params![COUNCIL_ID, persona.id, seat as i64],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_file_in_the_app_is_valid() {
        assert_eq!(problems(), Vec::<String>::new());
        let names: Vec<String> = load(&FILES).0.into_iter().map(|(p, _)| p.name).collect();
        assert_eq!(names, ["Marcus Aurelius", "Ada Lovelace", "Niccolò Machiavelli"]);
    }

    #[test]
    fn a_problem_names_its_file() {
        let broken = FILES[1].1.replace("headline:", "headlin:");
        let (personas, problems) = load(&[FILES[0], ("ada-lovelace.md", &broken), FILES[2], FILES[0]]);
        assert_eq!(personas.len(), 2);
        assert_eq!(problems[0], "ada-lovelace.md: the field \"headline\" is missing.");
        assert!(problems[1].contains("already uses the id"));
    }
}
