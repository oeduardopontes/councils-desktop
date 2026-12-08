use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, RwLock};

use rusqlite::Connection;
use tauri::{AppHandle, Manager};
use tokio::task::AbortHandle;

use crate::error::{AppResult, AppError};
use crate::{db, gemini, secrets};

pub struct AppState {
    pub db: Mutex<Connection>,
    pub api_key: RwLock<Option<String>>,
    pub running: Mutex<HashMap<String, AbortHandle>>,
    pub data_dir: PathBuf,
    pub mock: bool,
}

impl AppState {
    pub fn new(app: &AppHandle) -> AppResult<Self> {
        let data_dir = match std::env::var("COUNCILS_DATA_DIR") {
            Ok(custom) if !custom.trim().is_empty() => PathBuf::from(custom),
            _ => app
                .path()
                .app_data_dir()
                .map_err(|error| AppError::Message(format!("Could not locate app data: {error}")))?,
        };
        std::fs::create_dir_all(&data_dir)?;
        let connection = db::open(&data_dir.join("councils.db"))?;

        let mut api_key = secrets::get(&data_dir);
        if api_key.is_none() && cfg!(debug_assertions) {
            api_key = std::env::var("GEMINI_API_KEY")
                .ok()
                .filter(|key| !key.trim().is_empty());
        }

        Ok(Self {
            db: Mutex::new(connection),
            api_key: RwLock::new(api_key),
            running: Mutex::new(HashMap::new()),
            data_dir,
            mock: gemini::mock_enabled(),
        })
    }
}
