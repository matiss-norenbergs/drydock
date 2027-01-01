//! Looking for a newer release on GitHub and installing it. The updater plugin
//! is used from here only; the window has no updater permissions.

use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::error::{AppError, Result};
use crate::jobs::Locks;
use crate::model::UpdateProgress;
use crate::window;

const CHECK_TIMEOUT: Duration = Duration::from_secs(20);
/// So a stalled download cannot block jobs for good.
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(10 * 60);

/// The update the window was told about, so that is the one installed.
#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

impl Pending {
    pub fn set(&self, update: Option<Update>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = update;
    }

    pub fn get(&self) -> Option<Update> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

pub async fn check(app: &AppHandle) -> Result<Option<Update>> {
    let failed = |error: tauri_plugin_updater::Error| {
        AppError::with_hint(
            error.to_string(),
            "Could not check for updates. Check the network connection and try again.",
        )
    };
    let handle = app.clone();
    let updater = app
        .updater_builder()
        .timeout(CHECK_TIMEOUT)
        // Windows ends the process to install, without the exit event.
        .on_before_exit(move || {
            window::save_state(&handle);
            handle.cleanup_before_exit();
        })
        .build()
        .map_err(failed)?;
    let mut update = updater.check().await.map_err(failed)?;
    if let Some(update) = &mut update {
        update.timeout = Some(DOWNLOAD_TIMEOUT);
    }
    Ok(update)
}

/// Returns only on failure. Windows closes the app while installing; elsewhere
/// the app restarts itself.
pub async fn install(app: AppHandle, update: Update, locks: &Locks) -> Result<()> {
    // Held until the app is gone, or released again if installing fails.
    let _freeze = locks.freeze()?;

    let mut downloaded = 0;
    let mut reported = None;
    let progress = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                // One event per percent, or per MiB when the size is unknown.
                let step = match total {
                    Some(total) if total > 0 => downloaded * 100 / total,
                    _ => downloaded >> 20,
                };
                if reported.replace(step) != Some(step) {
                    let payload = UpdateProgress { downloaded, total };
                    if let Err(error) = progress.emit("update-progress", payload) {
                        tracing::warn!(%error, "could not report download progress");
                    }
                }
            },
            || {},
        )
        .await
        .map_err(|error| {
            AppError::with_hint(
                error.to_string(),
                "The update was not installed. Drydock is unchanged.",
            )
        })?;
    app.restart()
}
