//! Runs real jobs against a private copy of the demo stack, under its own
//! project name. Needs Docker; each test says so and passes without it.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, watch};

use crate::compose::{self, Target};
use crate::docker::{self, Engine};
use crate::git;
use crate::jobs::{self, Programs};
use crate::model::{ContainerInfo, JobKind, Outcome};
use crate::process;

struct Stack {
    project: String,
    directory: PathBuf,
    programs: Programs,
    engine: Engine,
}

/// Removes everything the test created, also when an assertion fails.
impl Drop for Stack {
    fn drop(&mut self) {
        let mut command = std::process::Command::new(&self.programs.docker);
        command
            .env("DOCKER_HOST", &self.programs.docker_host)
            .env_remove("DOCKER_CONTEXT")
            .args(["compose", "-p", &self.project]);
        for file in ["compose.yaml", "compose.broken.yaml"] {
            command.arg("-f").arg(self.directory.join(file));
        }
        command.args(["down", "--volumes", "--timeout", "1", "--rmi", "local"]);
        match command.output() {
            Ok(output) if output.status.success() => {}
            _ => eprintln!("could not remove the test project {}", self.project),
        }
        let _ = std::fs::remove_dir_all(&self.directory);
    }
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create folder");
    for entry in std::fs::read_dir(from).expect("read fixture") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

fn scratch(name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("drydock-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    directory
}

impl Stack {
    /// `None` when Docker is unavailable.
    async fn up(name: &str) -> Option<Self> {
        let skip = |why: &str| {
            eprintln!("SKIPPED: integration test needs Docker ({why})");
            None
        };
        let Some(cli) = process::find_program("docker") else {
            return skip("no docker program");
        };
        let host = docker::resolve_host(Some(&cli)).await;
        let Ok(engine) = Engine::connect(host.clone()) else {
            return skip("cannot connect");
        };
        match engine.client.version().await {
            // The demo images are Linux images.
            Ok(version) if version.os.as_deref() == Some("linux") => {}
            Ok(_) => return skip("the engine does not run Linux containers"),
            Err(_) => return skip("the engine does not answer"),
        }

        let directory = scratch(name);
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/demo-stack");
        copy(&fixture, &directory);
        // Without fixed image names each run builds its own, and the demo
        // stack's images are left alone.
        for file in ["compose.yaml", "compose.broken.yaml"] {
            let path = directory.join(file);
            let text = std::fs::read_to_string(&path).expect("read");
            let kept: Vec<&str> = text
                .lines()
                // Nor does it publish a port the demo stack may be holding.
                .filter(|line| {
                    let line = line.trim();
                    !line.starts_with("image: drydock-demo")
                        && line != "ports:"
                        && !line.starts_with("- \"127.0.0.1:")
                })
                .collect();
            std::fs::write(path, kept.join("\n")).expect("write");
        }
        let stack = Stack {
            project: format!("drydock-test-{name}-{}", std::process::id()),
            directory,
            programs: Programs {
                docker: cli,
                git: process::find_program("git"),
                docker_host: host,
            },
            engine,
        };
        Some(stack)
    }

    async fn compose(&self, broken_file: bool, args: &[&str]) {
        let mut all: Vec<String> = vec!["compose".into(), "-p".into(), self.project.clone()];
        for file in ["compose.yaml", "compose.broken.yaml"]
            .iter()
            .take(if broken_file { 2 } else { 1 })
        {
            all.extend(["-f".into(), self.directory.join(file).display().to_string()]);
        }
        all.extend(args.iter().map(|a| a.to_string()));
        let mut command = self.programs.docker(&all);
        command.env("BROKEN_FAIL", "0").current_dir(&self.directory);
        let output = command.output().await.expect("run compose");
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    async fn container(&self, service: &str) -> ContainerInfo {
        self.engine
            .list_containers()
            .await
            .expect("list")
            .into_iter()
            .find(|c| {
                c.compose
                    .as_ref()
                    .is_some_and(|i| i.project == self.project && i.service == service)
            })
            .unwrap_or_else(|| panic!("no container for {service}"))
    }

    async fn target(&self, service: &str) -> Target {
        let containers = self.engine.list_containers().await.expect("list");
        compose::target(&containers, &self.project, service).expect("target")
    }

    /// Exactly what the app does when a job is confirmed.
    async fn job(
        &self,
        service: &str,
        kind: JobKind,
        cancel_when: Option<&str>,
    ) -> (Outcome, String) {
        let target = self.target(service).await;
        let configs = compose::read_config(&self.programs, &target)
            .await
            .expect("config");
        let config = compose::service_config(&configs, service).expect("service");
        let steps = compose::plan(&target, config, kind, false).expect("plan");

        let (cancel, cancelled) = watch::channel(false);
        let (sender, mut receiver) = mpsc::channel::<String>(256);
        let marker = cancel_when.map(str::to_string);
        let collect = tokio::spawn(async move {
            let mut log = String::new();
            while let Some(line) = receiver.recv().await {
                if marker
                    .as_ref()
                    .is_some_and(|m| !line.starts_with('$') && line.contains(m))
                {
                    cancel.send_replace(true);
                }
                log.push_str(&line);
                log.push('\n');
            }
            // Dropping `cancel` here must not count as cancelling.
            log
        });
        let (outcome, error) =
            jobs::run_steps(&self.programs, &target.directory, &steps, cancelled, sender).await;
        let log = collect.await.expect("collector");
        let summary = error.map(|e| e.message).unwrap_or_default();
        (outcome, format!("{log}\n{summary}"))
    }

    async fn logs(&self, container: &ContainerInfo) -> String {
        let args = ["logs".to_string(), container.id.clone()];
        process::capture(self.programs.docker(&args))
            .await
            .expect("logs")
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn rebuild_shows_new_code_and_respects_stopped_services() {
    let Some(stack) = Stack::up("rebuild").await else {
        return;
    };
    stack.compose(false, &["up", "-d", "--build"]).await;
    let cache = stack.container("cache").await.id;
    let worker = stack.container("worker").await.id;

    std::fs::write(stack.directory.join("web/version.txt"), "2\n").expect("write");
    let (outcome, log) = stack.job("web", JobKind::Rebuild, None).await;
    assert_eq!(outcome, Outcome::Succeeded, "{log}");
    tokio::time::sleep(Duration::from_secs(1)).await;
    let web = stack.container("web").await;
    assert!(stack.logs(&web).await.contains("web version 2"));
    assert_eq!(stack.container("cache").await.id, cache);
    assert_eq!(stack.container("worker").await.id, worker);

    stack
        .engine
        .container_action(&web.id, crate::model::Action::Stop)
        .await
        .expect("stop");
    std::fs::write(stack.directory.join("web/version.txt"), "3\n").expect("write");
    for kind in [JobKind::Rebuild, JobKind::Update] {
        let (outcome, log) = stack.job("web", kind, None).await;
        assert_eq!(outcome, Outcome::Succeeded, "{log}");
        assert_ne!(stack.container("web").await.state, "running");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_build_leaves_the_old_container_running() {
    let Some(stack) = Stack::up("failing").await else {
        return;
    };
    stack
        .compose(true, &["up", "-d", "--build", "broken"])
        .await;
    let before = stack.container("broken").await.id;

    // The job does not see BROKEN_FAIL, so this build fails.
    let (outcome, log) = stack.job("broken", JobKind::Rebuild, None).await;
    assert_eq!(outcome, Outcome::Failed, "{log}");
    assert!(log.contains("this build is meant to fail"), "{log}");
    let after = stack.container("broken").await;
    assert_eq!(after.id, before);
    assert_eq!(after.state, "running");
}

#[tokio::test(flavor = "multi_thread")]
async fn cancel_stops_a_long_build() {
    let Some(stack) = Stack::up("cancel").await else {
        return;
    };
    stack.compose(true, &["up", "-d", "--build", "slow"]).await;
    let before = stack.container("slow").await.id;

    let started = Instant::now();
    let (outcome, log) = stack
        .job("slow", JobKind::RebuildClean, Some("sleep 30"))
        .await;
    assert_eq!(outcome, Outcome::Cancelled, "{log}");
    assert!(
        started.elapsed() < Duration::from_secs(25),
        "cancel was slow"
    );
    assert_eq!(stack.container("slow").await.id, before);
}

#[tokio::test]
async fn offers_git_pull_only_for_a_clean_tree_with_an_upstream() {
    let Some(git_program) = process::find_program("git") else {
        eprintln!("SKIPPED: Git is not installed");
        return;
    };
    let root = scratch("git");
    let (origin, clone) = (root.join("origin"), root.join("clone"));
    std::fs::create_dir_all(&origin).expect("create");

    let run = async |directory: &Path, args: &[&str]| {
        process::capture(git::command(&git_program, directory, args))
            .await
            .expect("git")
    };
    let option = async |directory: &Path| git::pull_option(Some(&git_program), directory).await;

    run(&origin, &["init", "-q"]).await;
    std::fs::write(origin.join("file"), "one").expect("write");
    run(&origin, &["add", "."]).await;
    let identity = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
    let commit = [&identity[..], &["commit", "-qm", "one"]].concat();
    run(&origin, &commit).await;
    assert!(!option(&origin).await.available, "no upstream");

    run(&root, &["clone", "-q", "origin", "clone"]).await;
    assert!(option(&clone).await.available);

    std::fs::write(clone.join("file"), "two").expect("write");
    let dirty = option(&clone).await;
    assert!(dirty.reason.is_some_and(|r| r.contains("uncommitted")));
    let _ = std::fs::remove_dir_all(&root);
}
