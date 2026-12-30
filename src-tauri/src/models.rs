use serde::{Deserialize, Serialize};

pub use crate::persona::Persona;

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
    /// One message for each councillor file that could not be read.
    pub persona_problems: Vec<String>,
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
