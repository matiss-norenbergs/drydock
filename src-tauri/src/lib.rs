mod commands;
mod compose;
mod docker;
mod error;
mod git;
#[cfg(test)]
mod integration_tests;
mod jobs;
mod logs;
mod model;
mod output;
mod process;
mod update;
mod watch;
mod window;

use commands::AppState;
use tauri::{Manager, RunEvent};

pub fn run() {
    tracing_subscriber::fmt().with_target(false).init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(window::state_plugin())
        .setup(|app| {
            window::maximize_if_new(app.handle());
            Ok(())
        })
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            commands::check_environment,
            commands::list_containers,
            commands::watch_stats,
            commands::container_action,
            commands::start_logs,
            commands::stop_logs,
            commands::service_capabilities,
            commands::preview_job,
            commands::run_job,
            commands::cancel_job,
            commands::check_update,
            commands::install_update,
        ])
        .build(tauri::generate_context!());

    match result {
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<AppState>().jobs.cancel_all();
            }
        }),
        Err(error) => {
            tracing::error!(%error, "the application failed to start");
            std::process::exit(1);
        }
    }
}
