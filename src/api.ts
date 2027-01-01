// Typed wrappers around the Rust commands. Keep in step with model.rs.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

export interface AppError {
  message: string;
  hint: string | null;
}

export interface ToolStatus {
  ok: boolean;
  version: string | null;
  path: string | null;
  problem: AppError | null;
}

export interface Environment {
  endpoint: string | null;
  engine: ToolStatus;
  cli: ToolStatus;
  compose: ToolStatus;
  git: ToolStatus;
}

export function toAppError(error: unknown): AppError {
  if (typeof error === "object" && error !== null && "message" in error) {
    const { message, hint } = error as Partial<AppError>;
    return { message: String(message), hint: hint ?? null };
  }
  return { message: String(error), hint: null };
}

export const checkEnvironment = () => invoke<Environment>("check_environment");

export interface ComposeInfo {
  project: string;
  service: string;
  working_dir: string;
  config_files: string[];
  environment_files: string[];
  oneoff: boolean;
}

export interface ContainerInfo {
  id: string;
  name: string;
  image: string;
  state: string;
  status: string;
  health: string | null;
  ports: string[];
  compose: ComposeInfo | null;
}

export interface ContainerStats {
  id: string;
  cpu_percent: number | null;
  memory_bytes: number | null;
  memory_limit: number | null;
}

export const listContainers = () => invoke<ContainerInfo[]>("list_containers");
export const watchStats = (ids: string[]) => invoke<void>("watch_stats", { ids });

export const onContainersChanged = (handler: () => void) =>
  listen("containers-changed", handler);
export const onStats = (handler: (stats: ContainerStats[]) => void) =>
  listen<ContainerStats[]>("stats", (event) => handler(event.payload));

export type Action = "start" | "stop" | "restart";

export interface LogLine {
  error: boolean;
  text: string;
}

export interface LogBatch {
  stream_id: number;
  lines: LogLine[];
  ended: boolean;
  error: AppError | null;
}

export const containerAction = (id: string, action: Action) =>
  invoke<void>("container_action", { id, action });
export const startLogs = (id: string, streamId: number) =>
  invoke<void>("start_logs", { id, streamId });
export const stopLogs = (streamId: number) => invoke<void>("stop_logs", { streamId });
export const onLogLine = (handler: (batch: LogBatch) => void) =>
  listen<LogBatch>("log-line", (event) => handler(event.payload));

export type JobKind = "rebuild" | "rebuild_clean" | "update";

export interface ServiceCapability {
  project: string;
  service: string;
  has_build: boolean;
  disabled_reason: string | null;
}

export interface JobPreview {
  commands: string[];
  warnings: string[];
  project_dir: string;
  config_files: string[];
  git: { available: boolean; reason: string | null } | null;
}

export interface JobRequest {
  project: string;
  service: string;
  kind: JobKind;
}

export type Outcome = "succeeded" | "failed" | "cancelled";

export interface JobFinished {
  job_id: number;
  outcome: Outcome;
  error: AppError | null;
}

export const serviceCapabilities = () => invoke<ServiceCapability[]>("service_capabilities");
export const previewJob = (job: JobRequest, gitPull: boolean) =>
  invoke<JobPreview>("preview_job", { ...job, gitPull });
export const runJob = (job: JobRequest, gitPull: boolean, confirmed: string[]) =>
  invoke<number>("run_job", { ...job, gitPull, confirmed });
export const cancelJob = (jobId: number) => invoke<void>("cancel_job", { jobId });
export const onJobOutput = (handler: (output: { job_id: number; lines: string[] }) => void) =>
  listen<{ job_id: number; lines: string[] }>("job-output", (event) => handler(event.payload));
export const onJobFinished = (handler: (finished: JobFinished) => void) =>
  listen<JobFinished>("job-finished", (event) => handler(event.payload));

export type UpdateCheck =
  | { status: "disabled" | "up_to_date" }
  | { status: "available"; version: string; notes: string | null };

export interface UpdateProgress {
  downloaded: number;
  total: number | null;
}

export const checkUpdate = () => invoke<UpdateCheck>("check_update");
export const installUpdate = (version: string) => invoke<void>("install_update", { version });
export const onUpdateProgress = (handler: (progress: UpdateProgress) => void) =>
  listen<UpdateProgress>("update-progress", (event) => handler(event.payload));

// The window has no native title bar; these back the buttons in ours.
export const minimizeWindow = () => getCurrentWindow().minimize();
export const toggleMaximizeWindow = () => getCurrentWindow().toggleMaximize();
export const closeWindow = () => getCurrentWindow().close();
export const isWindowMaximized = () => getCurrentWindow().isMaximized();
/** Fires on every size change, whatever caused it. */
export const onWindowResized = (handler: () => void) => getCurrentWindow().onResized(handler);
