//! Running jobs. One operation per project at a time: jobs and simple actions
//! share the lock.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::{mpsc, watch};

use crate::compose::{Step, Tool};
use crate::error::{AppError, Result};
use crate::model::{ContainerInfo, JobFinished, JobOutput, Outcome};
use crate::output::Lines;
use crate::{git, process};

#[derive(Default, Clone)]
pub struct Locks(Arc<Mutex<Held>>);

#[derive(Default)]
struct Held {
    keys: HashSet<String>,
    /// An app update is being installed, so nothing new may start.
    installing: bool,
}

/// Held for the length of an operation; dropping it releases the project.
pub struct LockGuard {
    locks: Locks,
    key: String,
}

impl Locks {
    pub fn acquire(&self, key: String) -> Result<LockGuard> {
        let mut held = self.held();
        if held.installing {
            return Err(AppError::with_hint(
                "Drydock is installing an update",
                "Wait for it to finish.",
            ));
        }
        if !held.keys.insert(key.clone()) {
            return Err(AppError::with_hint(
                "another operation is still running here",
                "Wait for it to finish, or cancel it.",
            ));
        }
        Ok(LockGuard {
            locks: self.clone(),
            key,
        })
    }

    /// Blocks every new operation, unless one is running already.
    pub fn freeze(&self) -> Result<FreezeGuard> {
        let mut held = self.held();
        if held.installing {
            return Err(AppError::new("an update is already being installed"));
        }
        if !held.keys.is_empty() {
            return Err(AppError::with_hint(
                "a job or container action is still running",
                "Wait for it to finish, or cancel it, then install the update.",
            ));
        }
        held.installing = true;
        Ok(FreezeGuard(self.clone()))
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct FreezeGuard(Locks);

impl Drop for FreezeGuard {
    fn drop(&mut self) {
        self.0.held().installing = false;
    }
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        self.locks.held().keys.remove(&self.key);
    }
}

pub fn project_key(project: &str) -> String {
    format!("project:{project}")
}

/// Standalone containers only lock themselves.
pub fn lock_key(container: &ContainerInfo) -> String {
    match &container.compose {
        Some(compose) => project_key(&compose.project),
        None => format!("container:{}", container.id),
    }
}

/// Where the programs are and which engine they must talk to.
#[derive(Clone)]
pub struct Programs {
    pub docker: PathBuf,
    pub git: Option<PathBuf>,
    pub docker_host: String,
}

impl Programs {
    /// The CLI is pinned to the same engine the API client uses.
    pub fn docker(&self, args: &[String]) -> tokio::process::Command {
        let mut command = process::command(&self.docker, args);
        command
            .env("DOCKER_HOST", &self.docker_host)
            .env_remove("DOCKER_CONTEXT")
            .env("GIT_TERMINAL_PROMPT", "0");
        command
    }

    fn step(&self, step: &Step, directory: &Path) -> Result<tokio::process::Command> {
        let mut command = match step.tool {
            Tool::Docker => self.docker(&step.args),
            Tool::Git => {
                let git = self
                    .git
                    .as_deref()
                    .ok_or_else(|| AppError::new("Git is not installed"))?;
                // The step already carries `-C <directory>`.
                let args: Vec<&str> = step.args.iter().skip(2).map(String::as_str).collect();
                git::command(git, directory, &args)
            }
        };
        command.current_dir(directory);
        Ok(command)
    }
}

struct Running {
    cancel: watch::Sender<bool>,
}

#[derive(Default, Clone)]
pub struct Jobs {
    next: Arc<AtomicU32>,
    running: Arc<Mutex<HashMap<u32, Running>>>,
}

impl Jobs {
    fn running(&self) -> std::sync::MutexGuard<'_, HashMap<u32, Running>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs the steps in order and stops at the first that fails.
    pub fn start(
        &self,
        app: AppHandle,
        programs: Programs,
        directory: PathBuf,
        steps: Vec<Step>,
        lock: LockGuard,
    ) -> u32 {
        // Starting from the clock keeps ids unique across app restarts.
        let _ = self.next.compare_exchange(
            0,
            std::time::UNIX_EPOCH
                .elapsed()
                .map_or(1, |d| d.as_secs() as u32),
            Ordering::Relaxed,
            Ordering::Relaxed,
        );
        let job_id = self.next.fetch_add(1, Ordering::Relaxed);
        let (cancel, cancelled) = watch::channel(false);
        self.running().insert(job_id, Running { cancel });

        let jobs = self.clone();
        tauri::async_runtime::spawn(async move {
            let (sender, receiver) = mpsc::channel(256);
            let emitter = tauri::async_runtime::spawn(emit_output(app.clone(), job_id, receiver));
            let (outcome, error) =
                run_steps(&programs, &directory, &steps, cancelled, sender).await;
            // All output is delivered before the job is reported finished.
            let _ = emitter.await;
            jobs.running().remove(&job_id);
            drop(lock);
            let finished = JobFinished {
                job_id,
                outcome,
                error,
            };
            if let Err(error) = app.emit("job-finished", &finished) {
                tracing::warn!(%error, "could not report the end of a job");
            }
        });
        job_id
    }

    pub fn cancel(&self, job_id: u32) {
        if let Some(job) = self.running().get(&job_id) {
            job.cancel.send_replace(true);
        }
    }

    /// Cancels everything and waits briefly, so no build outlives the app.
    pub fn cancel_all(&self) {
        for job in self.running().values() {
            job.cancel.send_replace(true);
        }
        for _ in 0..50 {
            if self.running().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

async fn emit_output(app: AppHandle, job_id: u32, mut receiver: mpsc::Receiver<String>) {
    let mut batch = Vec::new();
    while let Some(line) = receiver.recv().await {
        batch.push(line);
        tokio::time::sleep(Duration::from_millis(100)).await;
        while let Ok(line) = receiver.try_recv() {
            batch.push(line);
        }
        let output = JobOutput {
            job_id,
            lines: std::mem::take(&mut batch),
        };
        if let Err(error) = app.emit("job-output", &output) {
            tracing::warn!(%error, "could not send job output to the window");
        }
    }
}

pub(crate) async fn run_steps(
    programs: &Programs,
    directory: &Path,
    steps: &[Step],
    mut cancelled: watch::Receiver<bool>,
    output: mpsc::Sender<String>,
) -> (Outcome, Option<AppError>) {
    for step in steps {
        if *cancelled.borrow() {
            return (Outcome::Cancelled, None);
        }
        let _ = output.send(format!("$ {}", step.display())).await;
        let unchanged = if step.before_containers_change {
            " The containers were not changed."
        } else if step.args.iter().any(|arg| arg == "--build") {
            " If it was the build that failed, the running container was not changed."
        } else {
            ""
        };
        match run_step(programs, directory, step, &mut cancelled, &output).await {
            Ok(None) => {
                let _ = output.send("Cancelled.".into()).await;
                return (Outcome::Cancelled, None);
            }
            Ok(Some(tail)) if tail.success => {}
            Ok(Some(tail)) => {
                let message = summarize(tail.lines.into());
                let hint = format!("A step failed, so the job stopped.{unchanged}");
                return (Outcome::Failed, Some(AppError::with_hint(message, hint)));
            }
            Err(error) => return (Outcome::Failed, Some(error)),
        }
    }
    (Outcome::Succeeded, None)
}

const TAIL_LINES: usize = 30;

/// The lines that name the problem, out of the end of a long build log.
fn summarize(tail: Vec<String>) -> String {
    let telling = |line: &&String| {
        let lower = line.to_lowercase();
        ["error", "failed", "denied", "fatal"]
            .iter()
            .any(|word| lower.contains(word))
    };
    let mut chosen: Vec<&String> = tail.iter().rev().filter(telling).take(3).collect();
    if chosen.is_empty() {
        chosen = tail.iter().rev().take(3).collect();
    }
    if chosen.is_empty() {
        return "the command failed without any output".into();
    }
    chosen.reverse();
    chosen
        .into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

struct Finished {
    success: bool,
    /// The last few lines, which carry the real error.
    lines: VecDeque<String>,
}

/// Resolves once cancel is pressed. A sender that is gone never cancels.
async fn until_cancelled(cancelled: &mut watch::Receiver<bool>) {
    if cancelled.wait_for(|c| *c).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// `None` means the step was cancelled.
async fn run_step(
    programs: &Programs,
    directory: &Path,
    step: &Step,
    cancelled: &mut watch::Receiver<bool>,
    output: &mpsc::Sender<String>,
) -> Result<Option<Finished>> {
    let mut command = programs.step(step, directory)?;
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    // Its own process group, so the children can be stopped with it.
    #[cfg(unix)]
    command.process_group(0);
    let mut child = command.spawn()?;

    let (sender, mut lines) = mpsc::channel::<String>(256);
    let readers = [
        child
            .stdout
            .take()
            .map(|pipe| tokio::spawn(read(pipe, sender.clone()))),
        child
            .stderr
            .take()
            .map(|pipe| tokio::spawn(read(pipe, sender.clone()))),
    ];
    drop(sender);

    let mut tail = VecDeque::new();
    loop {
        tokio::select! {
            line = lines.recv() => {
                let Some(line) = line else { break };
                if !line.trim().is_empty() {
                    tail.push_back(line.clone());
                    if tail.len() > TAIL_LINES {
                        tail.pop_front();
                    }
                }
                let _ = output.send(line).await;
            }
            () = until_cancelled(cancelled) => {
                kill_tree(&mut child).await;
                readers.into_iter().flatten().for_each(|reader| reader.abort());
                return Ok(None);
            }
        }
    }
    let status = tokio::select! {
        status = child.wait() => status?,
        () = until_cancelled(cancelled) => {
            kill_tree(&mut child).await;
            return Ok(None);
        }
    };
    Ok(Some(Finished {
        success: status.success(),
        lines: tail,
    }))
}

async fn read(mut pipe: impl AsyncRead + Unpin, lines: mpsc::Sender<String>) {
    let mut split = Lines::default();
    let mut buffer = [0; 4096];
    loop {
        match pipe.read(&mut buffer).await {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                for line in split.push(&buffer[..read]) {
                    if lines.send(line).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
    if let Some(line) = split.finish() {
        let _ = lines.send(line).await;
    }
}

/// Killing only `docker` would leave its Compose and build plugins running.
async fn kill_tree(child: &mut tokio::process::Child) {
    if let Some(pid) = child.id() {
        let pid = pid.to_string();
        #[cfg(windows)]
        let killer = {
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
            let taskkill = PathBuf::from(root).join(r"System32\taskkill.exe");
            process::command(&taskkill, ["/T", "/F", "/PID", &pid])
        };
        #[cfg(unix)]
        let killer = process::command(Path::new("/bin/kill"), ["-KILL", "--", &format!("-{pid}")]);
        if let Err(error) = process::capture(killer).await {
            tracing::warn!(%error, "could not stop the whole process tree");
        }
    }
    let _ = child.kill().await;
}

#[cfg(test)]
mod tests {
    #[test]
    fn installing_an_update_and_operations_exclude_each_other() {
        let locks = super::Locks::default();
        let job = locks.acquire("project:a".into()).unwrap();
        assert!(locks.freeze().is_err());
        drop(job);

        let freeze = locks.freeze().unwrap();
        assert!(locks.acquire("project:a".into()).is_err());
        assert!(locks.freeze().is_err());
        drop(freeze);
        assert!(locks.acquire("project:a".into()).is_ok());
    }

    use super::*;

    #[test]
    fn summarizes_the_lines_that_name_the_problem() {
        let lines = |text: &str| text.lines().map(String::from).collect::<Vec<_>>();
        assert_eq!(
            summarize(lines(
                "step 1\nERROR: nope\nhint\nfailed to solve\nView build details"
            )),
            "ERROR: nope\nfailed to solve"
        );
        assert_eq!(summarize(lines("a\nb\nc\nd")), "b\nc\nd");
        assert!(summarize(Vec::new()).contains("without any output"));
    }

    #[test]
    fn allows_one_operation_per_project() {
        let locks = Locks::default();
        let first = locks.acquire(project_key("shop")).expect("free");
        assert!(locks.acquire(project_key("shop")).is_err());
        assert!(locks.acquire(project_key("blog")).is_ok());
        drop(first);
        assert!(locks.acquire(project_key("shop")).is_ok());
    }
}
