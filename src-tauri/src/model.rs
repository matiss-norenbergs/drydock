//! Types shared with the UI. Keep in step with `src/api.ts`.

use serde::Serialize;

use crate::error::AppError;

#[derive(Debug, Clone, Serialize)]
pub struct ToolStatus {
    pub ok: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    pub problem: Option<AppError>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum UpdateCheck {
    /// Development builds do not look for updates.
    Disabled,
    UpToDate,
    Available {
        version: String,
        notes: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Environment {
    pub endpoint: Option<String>,
    pub engine: ToolStatus,
    pub cli: ToolStatus,
    pub compose: ToolStatus,
    pub git: ToolStatus,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ComposeInfo {
    pub project: String,
    pub service: String,
    pub working_dir: String,
    pub config_files: Vec<String>,
    pub environment_files: Vec<String>,
    /// Created by `docker compose run`, so not a replica of the service.
    pub oneoff: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    /// `running`, `exited`, `paused`, ...
    pub state: String,
    /// Docker's own summary, including uptime: `Up 3 hours (healthy)`.
    pub status: String,
    /// `healthy`, `unhealthy` or `starting`; absent without a health check.
    pub health: Option<String>,
    pub ports: Vec<String>,
    pub compose: Option<ComposeInfo>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContainerStats {
    pub id: String,
    pub cpu_percent: Option<f64>,
    pub memory_bytes: Option<u64>,
    pub memory_limit: Option<u64>,
}

#[derive(Debug, Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Start,
    Stop,
    Restart,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogLine {
    /// Written to standard error.
    pub error: bool,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogBatch {
    pub stream_id: u32,
    pub lines: Vec<LogLine>,
    pub ended: bool,
    pub error: Option<AppError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Rebuild,
    RebuildClean,
    Update,
}

/// What the window may offer for one Compose service.
#[derive(Debug, Clone, Serialize)]
pub struct ServiceCapability {
    pub project: String,
    pub service: String,
    pub has_build: bool,
    /// Why Rebuild and Update are unavailable, if they are.
    pub disabled_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct GitOption {
    pub available: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobPreview {
    pub commands: Vec<String>,
    pub warnings: Vec<String>,
    pub project_dir: String,
    pub config_files: Vec<String>,
    /// Absent when a pull before building does not apply to this job.
    pub git: Option<GitOption>,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobOutput {
    pub job_id: u32,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
pub struct JobFinished {
    pub job_id: u32,
    pub outcome: Outcome,
    pub error: Option<AppError>,
}
