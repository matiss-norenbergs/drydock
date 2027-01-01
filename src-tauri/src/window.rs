//! Remembering the window's size, position and maximized state between runs.
//! The plugin is used from here only; the window has no permissions for it.

use std::path::Path;

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

const FLAGS: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

pub fn state_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_window_state::Builder::new()
        .with_state_flags(FLAGS)
        .build()
}

/// The first launch opens maximized. The config cannot say so: the plugin never
/// un-maximizes, so a remembered smaller window would be ignored.
pub fn maximize_if_new(app: &AppHandle) {
    let Ok(folder) = app.path().app_config_dir() else {
        return;
    };
    if !is_first_launch(&folder.join(app.filename())) {
        return;
    }
    if let Some(window) = app.get_webview_window("main")
        && let Err(error) = window.maximize()
    {
        tracing::warn!(%error, "could not maximize the window");
    }
}

/// Saves now, for an exit that does not reach the plugin.
pub fn save_state(app: &AppHandle) {
    if let Err(error) = app.save_window_state(FLAGS) {
        tracing::warn!(%error, "could not save the window state");
    }
}

fn is_first_launch(state_file: &Path) -> bool {
    !state_file.exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_launch_without_saved_state_is_the_first() {
        let file = std::env::temp_dir().join(format!("drydock-window-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&file);
        assert!(is_first_launch(&file));

        std::fs::write(&file, "{}").unwrap();
        assert!(!is_first_launch(&file));
        std::fs::remove_file(&file).unwrap();
    }
}
