mod commands;
mod council;
mod db;
mod error;
mod gemini;
mod secrets;
mod models;
mod persona;
mod seed;
#[cfg(debug_assertions)]
mod selftest;
mod state;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let state = state::AppState::new(app.handle())?;
            app.manage(state);
            #[cfg(debug_assertions)]
            if std::env::var("COUNCILS_SELFTEST").ok().as_deref() == Some("1") {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    selftest::run(handle).await;
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::bootstrap,
            commands::save_profile,
            commands::save_api_key,
            commands::test_api_key,
            commands::list_gemini_models,
            commands::clear_api_key,
            commands::create_session,
            commands::create_turn,
            commands::run_turn,
            commands::cancel_turn,
            commands::get_session,
            commands::list_sessions,
            commands::get_personas,
            commands::get_settings,
            commands::save_model,
            commands::open_data_folder,
            commands::open_external,
            commands::ipc_probe,
            commands::quit,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Councils")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                if let Some(state) = app.try_state::<state::AppState>() {
                    if let Ok(mut running) = state.running.lock() {
                        for (_, handle) in running.drain() {
                            handle.abort();
                        }
                    }
                }
            }
        });
}
