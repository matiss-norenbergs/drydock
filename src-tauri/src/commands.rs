//! Tauri commands only. The work happens in the other modules.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, State};
use tokio::sync::{Mutex, RwLock};

use crate::compose::{self, ConfigCache, ServiceConfig, Target};
use crate::docker::{self, Engine};
use crate::error::{AppError, Result};
use crate::git;
use crate::jobs::{self, Jobs, Locks, Programs};
use crate::logs;
use crate::model::{
    Action, ContainerInfo, Environment, JobKind, JobPreview, ServiceCapability, ToolStatus,
    UpdateCheck,
};
use crate::process;
use crate::update;
use crate::watch::{self, Watcher};

#[derive(Default)]
pub struct AppState {
    engine: RwLock<Option<Engine>>,
    watcher: Mutex<Option<Watcher>>,
    locks: Locks,
    pub jobs: Jobs,
    configs: Mutex<ConfigCache>,
    log_streams: Mutex<HashMap<u32, JoinHandle<()>>>,
    pending_update: update::Pending,
}

impl AppState {
    pub async fn engine(&self) -> Result<Engine> {
        self.engine.read().await.clone().ok_or_else(|| {
            AppError::with_hint(
                "not connected to Docker",
                "Docker does not appear to be running. Start Docker and try again.",
            )
        })
    }
}

#[tauri::command]
pub async fn check_environment(app: AppHandle, state: State<'_, AppState>) -> Result<Environment> {
    let cli_path = process::find_program("docker");
    let git_path = process::find_program("git");

    let host = docker::resolve_host(cli_path.as_deref()).await;
    let (engine, connected) = engine_status(&host).await;
    if let Some(engine) = &connected {
        tracing::debug!(host = %engine.host, "engine reachable");
    }
    *state.engine.write().await = connected.clone();
    // A new check may follow a repair, so read the projects again.
    state.configs.lock().await.clear();
    // Replacing the watcher stops the old one.
    *state.watcher.lock().await = connected.map(|engine| watch::start(app, engine));

    let (cli, compose, git) = tokio::join!(
        tool_status(cli_path.clone(), &["--version"], "Install Docker."),
        tool_status(
            cli_path,
            &["compose", "version", "--short"],
            "Install Docker Compose v2. Rebuild and Update need it.",
        ),
        tool_status(
            git_path,
            &["--version"],
            "Install Git to pull before an update."
        ),
    );

    Ok(Environment {
        endpoint: Some(host),
        engine,
        cli,
        compose,
        git,
    })
}

#[tauri::command]
pub async fn list_containers(state: State<'_, AppState>) -> Result<Vec<ContainerInfo>> {
    state.engine().await?.list_containers().await
}

/// The containers whose CPU and memory are on screen.
#[tauri::command]
pub async fn watch_stats(state: State<'_, AppState>, ids: Vec<String>) -> Result<()> {
    if let Some(watcher) = state.watcher.lock().await.as_ref() {
        watcher.watch_stats(ids);
    }
    Ok(())
}

#[tauri::command]
pub async fn container_action(
    state: State<'_, AppState>,
    id: String,
    action: Action,
) -> Result<()> {
    let engine = state.engine().await?;
    let container = engine.find_container(&id).await?;
    let _lock = state.locks.acquire(jobs::lock_key(&container))?;
    engine.container_action(&container.id, action).await
}

/// The window chooses `stream_id`, so it can listen before the first line arrives.
#[tauri::command]
pub async fn start_logs(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    stream_id: u32,
) -> Result<()> {
    let engine = state.engine().await?;
    let container = engine.find_container(&id).await?;
    let task = tauri::async_runtime::spawn(logs::follow(app, engine, container.id, stream_id));
    if let Some(old) = state.log_streams.lock().await.insert(stream_id, task) {
        old.abort();
    }
    Ok(())
}

#[tauri::command]
pub async fn stop_logs(state: State<'_, AppState>, stream_id: u32) -> Result<()> {
    if let Some(task) = state.log_streams.lock().await.remove(&stream_id) {
        task.abort();
    }
    Ok(())
}

async fn programs(engine: &Engine) -> Result<Programs> {
    Ok(Programs {
        docker: process::find_program("docker").ok_or_else(|| {
            AppError::with_hint("docker: program not found", "Install the Docker CLI.")
        })?,
        git: process::find_program("git"),
        docker_host: engine.host.clone(),
    })
}

/// Which jobs each Compose service on screen supports.
#[tauri::command]
pub async fn service_capabilities(state: State<'_, AppState>) -> Result<Vec<ServiceCapability>> {
    let engine = state.engine().await?;
    let containers = engine.list_containers().await?;
    let programs = programs(&engine).await;
    let mut services: Vec<(&str, &str)> = containers
        .iter()
        .filter_map(|c| c.compose.as_ref())
        .filter(|c| !c.oneoff)
        .map(|c| (c.project.as_str(), c.service.as_str()))
        .collect();
    services.sort_unstable();
    services.dedup();

    let mut cache = state.configs.lock().await;
    let mut capabilities = Vec::new();
    for (project, service) in services {
        let found = async {
            let target = compose::target(&containers, project, service)?;
            let programs = programs.as_ref().map_err(Clone::clone)?;
            cache.service(programs, &target).await
        }
        .await;
        capabilities.push(ServiceCapability {
            project: project.to_string(),
            service: service.to_string(),
            has_build: found.as_ref().is_ok_and(|config| config.has_build),
            disabled_reason: found.err().map(|error| error.message),
        });
    }
    Ok(capabilities)
}

struct Prepared {
    programs: Programs,
    target: Target,
    steps: Vec<compose::Step>,
    config: ServiceConfig,
}

/// Everything is looked up again here; the window only names the service.
async fn prepare(
    state: &AppState,
    project: &str,
    service: &str,
    kind: JobKind,
    git_pull: bool,
) -> Result<Prepared> {
    let engine = state.engine().await?;
    let containers = engine.list_containers().await?;
    let target = compose::target(&containers, project, service)?;
    let programs = programs(&engine).await?;
    let configs = compose::read_config(&programs, &target).await?;
    let config = compose::service_config(&configs, service)?;
    let steps = compose::plan(&target, config, kind, git_pull)?;
    Ok(Prepared {
        programs,
        target,
        steps,
        config,
    })
}

#[tauri::command]
pub async fn preview_job(
    state: State<'_, AppState>,
    project: String,
    service: String,
    kind: JobKind,
    git_pull: bool,
) -> Result<JobPreview> {
    let prepared = prepare(&state, &project, &service, kind, git_pull).await?;
    let target = &prepared.target;
    let git = if kind == JobKind::Update && prepared.config.has_build {
        Some(git::pull_option(prepared.programs.git.as_deref(), &target.directory).await)
    } else {
        None
    };
    Ok(JobPreview {
        commands: prepared.steps.iter().map(compose::Step::display).collect(),
        warnings: compose::warnings(target, kind, git_pull),
        project_dir: target.directory.display().to_string(),
        config_files: target
            .config_files
            .iter()
            .map(|p| p.display().to_string())
            .collect(),
        git,
    })
}

/// `confirmed` is the list of commands the user saw. If the project has changed
/// since, nothing runs.
#[tauri::command]
pub async fn run_job(
    app: AppHandle,
    state: State<'_, AppState>,
    project: String,
    service: String,
    kind: JobKind,
    git_pull: bool,
    confirmed: Vec<String>,
) -> Result<u32> {
    let lock = state.locks.acquire(jobs::project_key(&project))?;
    let prepared = prepare(&state, &project, &service, kind, git_pull).await?;
    if !prepared
        .steps
        .iter()
        .map(compose::Step::display)
        .eq(confirmed)
    {
        return Err(AppError::with_hint(
            "the project changed after the commands were shown",
            "Open the dialog again to review the new commands.",
        ));
    }
    if git_pull {
        let option =
            git::pull_option(prepared.programs.git.as_deref(), &prepared.target.directory).await;
        if let Some(reason) = option.reason {
            return Err(AppError::new(reason));
        }
    }
    Ok(state.jobs.start(
        app,
        prepared.programs,
        prepared.target.directory,
        prepared.steps,
        lock,
    ))
}

#[tauri::command]
pub async fn cancel_job(state: State<'_, AppState>, job_id: u32) -> Result<()> {
    state.jobs.cancel(job_id);
    Ok(())
}

#[tauri::command]
pub async fn check_update(app: AppHandle, state: State<'_, AppState>) -> Result<UpdateCheck> {
    if cfg!(debug_assertions) {
        return Ok(UpdateCheck::Disabled);
    }
    let found = update::check(&app).await?;
    state.pending_update.set(found.clone());
    Ok(match found {
        Some(update) => UpdateCheck::Available {
            version: update.version,
            notes: update.body,
        },
        None => UpdateCheck::UpToDate,
    })
}

/// `version` is the one the user agreed to install.
#[tauri::command]
pub async fn install_update(
    app: AppHandle,
    state: State<'_, AppState>,
    version: String,
) -> Result<()> {
    let update = state
        .pending_update
        .get()
        .filter(|update| update.version == version)
        .ok_or_else(|| {
            AppError::with_hint(
                "that update is no longer on offer",
                "Check for updates again.",
            )
        })?;
    update::install(app, update, &state.locks).await
}

async fn engine_status(host: &str) -> (ToolStatus, Option<Engine>) {
    let attempt = async {
        let engine = Engine::connect(host.to_string())?;
        let version = tokio::time::timeout(Duration::from_secs(10), engine.client.version())
            .await
            .map_err(|_| AppError::new("Docker did not answer within 10 seconds"))??;
        Ok::<_, AppError>((engine, version.version))
    };
    match attempt.await {
        Ok((engine, version)) => (
            ToolStatus {
                ok: true,
                version,
                path: None,
                problem: None,
            },
            Some(engine),
        ),
        Err(problem) => (
            ToolStatus {
                ok: false,
                version: None,
                path: None,
                problem: Some(problem),
            },
            None,
        ),
    }
}

async fn tool_status(path: Option<PathBuf>, args: &[&str], advice: &str) -> ToolStatus {
    let Some(path) = path else {
        return ToolStatus {
            ok: false,
            version: None,
            path: None,
            problem: Some(AppError::with_hint("program not found", advice)),
        };
    };
    let display = Some(path.display().to_string());
    match process::capture(process::command(&path, args)).await {
        Ok(output) => ToolStatus {
            ok: true,
            version: output.lines().next().map(|line| line.trim().to_string()),
            path: display,
            problem: None,
        },
        Err(error) => ToolStatus {
            ok: false,
            version: None,
            path: display,
            problem: Some(AppError::with_hint(error.message, advice)),
        },
    }
}
