-- The 0.1.4 schema with one finished round, to test upgrades.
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
  headline TEXT NOT NULL DEFAULT '',
  role TEXT NOT NULL DEFAULT '',
  org TEXT NOT NULL DEFAULT '',
  accent TEXT NOT NULL DEFAULT 'cobalt',
  summary TEXT NOT NULL DEFAULT '',
  one_liner TEXT NOT NULL DEFAULT '',
  domains_json TEXT NOT NULL DEFAULT '[]',
  voice_json TEXT NOT NULL DEFAULT '{}',
  worldview_json TEXT NOT NULL DEFAULT '{}',
  positions_json TEXT NOT NULL DEFAULT '[]',
  quotes_json TEXT NOT NULL DEFAULT '[]',
  blind_spots_json TEXT NOT NULL DEFAULT '[]',
  style TEXT NOT NULL DEFAULT '',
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

INSERT INTO personas (id, name, worldview_json, is_default, created_at) VALUES
  ('p-marcus', 'Marcus Aurelius', '{"beliefs":["Old belief"]}', 1, '2026-12-01'),
  ('p-ada', 'Ada Lovelace', '{}', 1, '2026-12-01'),
  ('p-machiavelli', 'Niccolò Machiavelli', '{}', 1, '2026-12-01');
INSERT INTO councils (id, name, created_at) VALUES ('c-long-view', 'The Long View', '2026-12-01');
INSERT INTO council_members VALUES
  ('c-long-view', 'p-marcus', 0), ('c-long-view', 'p-ada', 1), ('c-long-view', 'p-machiavelli', 2);
INSERT INTO sessions VALUES ('s1', 'c-long-view', 'An old session', '2026-12-01', '2026-12-01');
INSERT INTO turns (id, session_id, index_no, question, created_at) VALUES ('t1', 's1', 0, 'An old question?', '2026-12-01');
INSERT INTO replies VALUES ('r1', 't1', 'p-marcus', 'An old answer.', '2026-12-01');
INSERT INTO rebuttals VALUES ('b1', 't1', 'p-marcus', 'An old response.', '2026-12-01');
