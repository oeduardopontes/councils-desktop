use tauri::{AppHandle, Manager};

use crate::council;
use crate::db;
use crate::error::{message, AppError, AppResult};
use crate::gemini::GeminiClient;
use crate::secrets;
use crate::models::{
    Bootstrap, CreatedTurn, Persona, Profile, SessionDetail, SessionSummary, SettingsView,
};
use crate::state::AppState;

fn with_db<T>(
    app: &AppHandle,
    action: impl FnOnce(&rusqlite::Connection) -> AppResult<T>,
) -> AppResult<T> {
    let state = app.state::<AppState>();
    let db = state
        .db
        .lock()
        .map_err(|_| AppError::Message("Database lock failed.".into()))?;
    action(&db)
}

fn has_key(app: &AppHandle) -> bool {
    let state = app.state::<AppState>();
    if state.mock {
        return true;
    }
    state
        .api_key
        .read()
        .map(|key| {
            key.as_deref()
                .map(|value| !value.trim().is_empty())
                .unwrap_or(false)
        })
        .unwrap_or(false)
}

#[tauri::command]
pub fn bootstrap(app: AppHandle) -> AppResult<Bootstrap> {
    let state = app.state::<AppState>();
    let (profile, personas, council, sessions, model) = with_db(&app, |db| {
        Ok((
            db::get_profile(db)?,
            db::get_personas(db)?,
            db::get_council(db)?,
            db::list_sessions(db, 20)?,
            db::get_model(db)?,
        ))
    })?;
    Ok(Bootstrap {
        profile,
        personas,
        council,
        sessions,
        has_key: has_key(&app),
        model,
        mock: state.mock,
        version: env!("CARGO_PKG_VERSION").to_string(),
        persona_problems: crate::seed::problems(),
    })
}

#[tauri::command]
pub fn save_profile(app: AppHandle, name: String) -> AppResult<Profile> {
    with_db(&app, |db| db::save_profile(db, &name))
}

#[tauri::command]
pub async fn save_api_key(app: AppHandle, key: String) -> AppResult<()> {
    let clean = key.trim();
    if clean.is_empty() {
        return message("Paste a Gemini API key.");
    }
    if clean.chars().count() > 400 {
        return message("That does not look like a Gemini API key.");
    }
    let state = app.state::<AppState>();
    if !state.mock {
        GeminiClient::test_key(clean).await?;
    }
    secrets::save(&state.data_dir, clean)?;
    *state
        .api_key
        .write()
        .map_err(|_| AppError::Message("Key lock failed.".into()))? = Some(clean.to_string());
    Ok(())
}

#[tauri::command]
pub async fn list_gemini_models(app: AppHandle) -> AppResult<Vec<String>> {
    let state = app.state::<AppState>();
    if state.mock {
        return Ok(vec![crate::db::DEFAULT_MODEL.to_string()]);
    }
    let key = state
        .api_key
        .read()
        .map_err(|_| AppError::Message("Key lock failed.".into()))?
        .clone()
        .ok_or_else(|| AppError::Message("Add a Gemini API key first.".into()))?;
    GeminiClient::list_models(&key).await
}

#[tauri::command]
pub async fn test_api_key(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    if state.mock {
        return Ok(());
    }
    let key = state
        .api_key
        .read()
        .map_err(|_| AppError::Message("Key lock failed.".into()))?
        .clone()
        .ok_or_else(|| AppError::Message("Add a Gemini API key first.".into()))?;
    GeminiClient::test_key(&key).await
}

#[tauri::command]
pub fn clear_api_key(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    secrets::delete(&state.data_dir)?;
    *state
        .api_key
        .write()
        .map_err(|_| AppError::Message("Key lock failed.".into()))? = None;
    Ok(())
}

#[tauri::command]
pub fn create_session(
    app: AppHandle,
    question: String,
    context: String,
) -> AppResult<CreatedTurn> {
    validate_question(&question)?;
    with_db(&app, |db| db::create_session(db, &question, &context))
}

#[tauri::command]
pub fn create_turn(
    app: AppHandle,
    session_id: String,
    question: String,
    context: String,
) -> AppResult<String> {
    validate_question(&question)?;
    with_db(&app, |db| db::create_turn(db, &session_id, &question, &context))
}

fn validate_question(question: &str) -> AppResult<()> {
    let clean = question.trim();
    if clean.chars().count() < 8 {
        return message("Ask a real question — at least a sentence.");
    }
    if clean.chars().count() > 4000 {
        return message("That question is too long.");
    }
    Ok(())
}

#[tauri::command]
pub async fn run_turn(app: AppHandle, turn_id: String) -> AppResult<()> {
    {
        with_db(&app, |db| {
            db::get_turn_context(db, &turn_id)?;
            Ok(())
        })?;
    }
    if !has_key(&app) {
        return message("Add a Gemini API key in Settings before asking the council.");
    }
    let state = app.state::<AppState>();
    {
        let running = state
            .running
            .lock()
            .map_err(|_| AppError::Message("Task lock failed.".into()))?;
        if running.contains_key(&turn_id) {
            return message("This round is already running.");
        }
    }

    let task_app = app.clone();
    let task_turn = turn_id.clone();
    let handle = tokio::spawn(async move {
        council::run(task_app.clone(), task_turn.clone()).await;
        if let Some(state) = task_app.try_state::<AppState>() {
            if let Ok(mut running) = state.running.lock() {
                running.remove(&task_turn);
            }
        }
    });

    state
        .running
        .lock()
        .map_err(|_| AppError::Message("Task lock failed.".into()))?
        .insert(turn_id, handle.abort_handle());
    Ok(())
}

#[tauri::command]
pub fn cancel_turn(app: AppHandle, turn_id: String) -> AppResult<()> {
    let state = app.state::<AppState>();
    let mut running = state
        .running
        .lock()
        .map_err(|_| AppError::Message("Task lock failed.".into()))?;
    if let Some(handle) = running.remove(&turn_id) {
        handle.abort();
    }
    Ok(())
}

#[tauri::command]
pub fn get_session(app: AppHandle, session_id: String) -> AppResult<Option<SessionDetail>> {
    with_db(&app, |db| db::get_session(db, &session_id))
}

#[tauri::command]
pub fn list_sessions(app: AppHandle, limit: u32) -> AppResult<Vec<SessionSummary>> {
    with_db(&app, |db| db::list_sessions(db, limit))
}

#[tauri::command]
pub fn get_personas(app: AppHandle) -> AppResult<Vec<Persona>> {
    with_db(&app, |db| db::get_personas(db))
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> AppResult<SettingsView> {
    let state = app.state::<AppState>();
    let model = with_db(&app, |db| db::get_model(db))?;
    Ok(SettingsView {
        model,
        data_dir: state.data_dir.to_string_lossy().to_string(),
        has_key: has_key(&app),
        mock: state.mock,
    })
}

#[tauri::command]
pub fn save_model(app: AppHandle, model: String) -> AppResult<()> {
    with_db(&app, |db| db::set_model(db, &model))
}

#[tauri::command]
pub fn open_data_folder(app: AppHandle) -> AppResult<()> {
    let state = app.state::<AppState>();
    std::process::Command::new("open")
        .arg(&state.data_dir)
        .spawn()
        .map_err(|error| AppError::Message(format!("Could not open the data folder: {error}")))?;
    Ok(())
}

#[tauri::command]
pub fn ipc_probe(app: AppHandle, value: String) -> AppResult<()> {
    let state = app.state::<AppState>();
    std::fs::write(state.data_dir.join("ipc-probe.txt"), value)
        .map_err(|error| AppError::Message(format!("Could not write IPC probe: {error}")))?;
    Ok(())
}

#[tauri::command]
pub fn open_external(url: String) -> AppResult<()> {
    if !url.starts_with("https://") {
        return message("Only https links can be opened.");
    }
    std::process::Command::new("open")
        .arg(url)
        .spawn()
        .map_err(|error| AppError::Message(format!("Could not open the link: {error}")))?;
    Ok(())
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
