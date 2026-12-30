use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Voice {
    #[serde(default)]
    pub tone: String,
    #[serde(default)]
    pub rhythm: String,
    #[serde(default)]
    pub vocabulary: Vec<String>,
    #[serde(default)]
    pub moves: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Worldview {
    #[serde(default)]
    pub beliefs: Vec<String>,
    #[serde(default)]
    pub heuristics: Vec<String>,
    #[serde(default)]
    pub avoids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Position {
    #[serde(default)]
    pub claim: String,
    #[serde(default)]
    pub stance: String,
    #[serde(default)]
    pub source_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Quote {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Persona {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub headline: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub org: String,
    #[serde(default)]
    pub accent: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub one_liner: String,
    #[serde(default)]
    pub domains: Vec<String>,
    #[serde(default)]
    pub voice: Voice,
    #[serde(default)]
    pub worldview: Worldview,
    #[serde(default)]
    pub positions: Vec<Position>,
    #[serde(default)]
    pub quotes: Vec<Quote>,
    #[serde(default)]
    pub blind_spots: Vec<String>,
    #[serde(default)]
    pub style: String,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonaRef {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Council {
    pub id: String,
    pub name: String,
    pub description: String,
    pub personas: Vec<Persona>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Profile {
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub turns: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Disagreement {
    #[serde(default)]
    pub issue: String,
    #[serde(default)]
    pub between: Vec<String>,
    #[serde(default)]
    pub positions: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Synthesis {
    #[serde(default)]
    pub consensus: Vec<String>,
    #[serde(default)]
    pub disagreements: Vec<Disagreement>,
    #[serde(default)]
    pub movements: Vec<String>,
    #[serde(default)]
    pub sharpest_objection: String,
    #[serde(default)]
    pub recommendation: String,
    #[serde(default)]
    pub next_actions: Vec<String>,
    #[serde(default)]
    pub open_questions: Vec<String>,
    #[serde(default)]
    pub confidence: String,
}

impl Synthesis {
    /// Other parts can be empty for good reasons, but there is no answer without this one.
    pub fn is_usable(&self) -> bool {
        !self.recommendation.trim().is_empty()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reply {
    pub persona_id: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Turn {
    pub id: String,
    pub index_no: i64,
    pub question: String,
    pub context: String,
    pub synthesis: Option<Synthesis>,
    pub replies: Vec<Reply>,
    pub rebuttals: Vec<Reply>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SessionDetail {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub turns: Vec<Turn>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bootstrap {
    pub profile: Option<Profile>,
    pub personas: Vec<Persona>,
    pub council: Option<Council>,
    pub sessions: Vec<SessionSummary>,
    pub has_key: bool,
    pub model: String,
    pub mock: bool,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingsView {
    pub model: String,
    pub data_dir: String,
    pub has_key: bool,
    pub mock: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedTurn {
    pub session_id: String,
    pub turn_id: String,
}

pub struct TurnContext {
    pub question: String,
    pub context: String,
    pub history: Vec<Turn>,
    pub council: Council,
}
