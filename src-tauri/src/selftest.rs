use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::commands;
use crate::council;
use crate::error::AppResult;
use crate::state::AppState;

pub async fn run(app: AppHandle) {
    let result = run_inner(app.clone()).await;
    let report = match result {
        Ok(value) => serde_json::json!({ "ok": true, "result": value }),
        Err(error) => serde_json::json!({ "ok": false, "error": error.to_string() }),
    };
    if let Some(state) = app.try_state::<AppState>() {
        let path = PathBuf::from(&state.data_dir).join("selftest.json");
        let _ = std::fs::write(path, serde_json::to_string_pretty(&report).unwrap_or_default());
    }
    app.exit(0);
}

async fn run_inner(app: AppHandle) -> AppResult<serde_json::Value> {
    let bootstrap = commands::bootstrap(app.clone())?;
    let profile = commands::save_profile(app.clone(), "Self Test".into())?;
    let created = commands::create_session(
        app.clone(),
        "Should I take the stable job or build the studio?".into(),
        "Two years of savings, one potential client.".into(),
    )?;

    council::run(app.clone(), created.turn_id.clone()).await;
    let detail = commands::get_session(app.clone(), created.session_id.clone())?;

    // Give the webview a moment to load, then prove the IPC bridge works from JS.
    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    let probe_path = app
        .try_state::<AppState>()
        .map(|state| std::path::PathBuf::from(&state.data_dir).join("ipc-probe.txt"));
    if let Some(path) = &probe_path {
        let _ = std::fs::remove_file(path);
    }
    if let Some(window) = app.get_webview_window("main") {
        let session_id = created.session_id.clone();
        let script = format!(
            "window.__TAURI_INTERNALS__.invoke('get_session', {{ sessionId: '{}' }}).then(function (s) {{ var root = document.getElementById('root'); var text = (document.body.innerText || '').slice(0, 32).replace(/\\s+/g, ' '); return window.__TAURI_INTERNALS__.invoke('ipc_probe', {{ value: 'ok:' + (s ? s.turns.length : 'null') + ':dom:' + (root ? root.children.length : 0) + ':' + text }}); }}).catch(function (e) {{ window.__TAURI_INTERNALS__.invoke('ipc_probe', {{ value: 'err:' + String(e) }}); }});",
            session_id.replace('\'', "")
        );
        let _ = window.eval(&script);
    }
    let mut ipc = String::from("no response");
    if let Some(path) = &probe_path {
        for _ in 0..40 {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            if let Ok(value) = std::fs::read_to_string(path) {
                ipc = value;
                break;
            }
        }
    }
    let turn = detail
        .as_ref()
        .and_then(|session| session.turns.first())
        .ok_or_else(|| crate::error::AppError::Message("Self-test session missing.".into()))?;

    Ok(serde_json::json!({
        "profile": profile,
        "personas": bootstrap.personas.len(),
        "council": bootstrap.council.map(|council| council.name),
        "has_key": bootstrap.has_key,
        "mock": bootstrap.mock,
        "replies": turn.replies.len(),
        "rebuttals": turn.rebuttals.len(),
        "synthesis": turn.synthesis,
        "ipc": ipc,
    }))
}
