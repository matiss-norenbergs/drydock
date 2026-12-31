//! Compose project discovery, and the commands each job runs.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde::Deserialize;

use crate::error::{AppError, Result};
use crate::jobs::Programs;
use crate::model::{ComposeInfo, ContainerInfo, JobKind};
use crate::process;

const PROJECT: &str = "com.docker.compose.project";
const SERVICE: &str = "com.docker.compose.service";
const WORKING_DIR: &str = "com.docker.compose.project.working_dir";
const CONFIG_FILES: &str = "com.docker.compose.project.config_files";
const ENVIRONMENT_FILE: &str = "com.docker.compose.project.environment_file";
const ONEOFF: &str = "com.docker.compose.oneoff";

/// Reads the labels Compose puts on its containers. `None` for other containers.
pub fn from_labels(labels: &HashMap<String, String>) -> Option<ComposeInfo> {
    let get = |key: &str| {
        labels
            .get(key)
            .map(String::as_str)
            .filter(|v| !v.is_empty())
    };
    let list = |key: &str| {
        get(key)
            .unwrap_or_default()
            .split(',')
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect()
    };
    Some(ComposeInfo {
        project: get(PROJECT)?.to_string(),
        service: get(SERVICE)?.to_string(),
        working_dir: get(WORKING_DIR).unwrap_or_default().to_string(),
        config_files: list(CONFIG_FILES),
        environment_files: list(ENVIRONMENT_FILE),
        oneoff: get(ONEOFF).is_some_and(|v| v.eq_ignore_ascii_case("true")),
    })
}

/// Everything needed to run Compose for one service. Built from container
/// labels, which anyone can set, so each part is checked first.
#[derive(Debug, Clone)]
pub struct Target {
    pub project: String,
    pub service: String,
    pub directory: PathBuf,
    pub config_files: Vec<PathBuf>,
    pub environment_files: Vec<PathBuf>,
    pub replicas: usize,
    /// No replica is running, so the job must leave the service stopped.
    pub stopped: bool,
}

/// Names become command line arguments; none may look like an option.
fn valid_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

pub fn target(containers: &[ContainerInfo], project: &str, service: &str) -> Result<Target> {
    let members: Vec<(&ContainerInfo, &ComposeInfo)> = containers
        .iter()
        .filter_map(|c| c.compose.as_ref().map(|info| (c, info)))
        .filter(|(_, info)| info.project == project && info.service == service && !info.oneoff)
        .collect();
    let Some((_, info)) = members.first() else {
        return Err(AppError::new("that service no longer has a container"));
    };
    if !valid_name(project) || !valid_name(service) {
        return Err(AppError::new("the project or service name is not valid"));
    }
    let (directory, config_files, environment_files) = check_paths(info)?;
    Ok(Target {
        project: project.to_string(),
        service: service.to_string(),
        directory,
        config_files,
        environment_files,
        replicas: members.len(),
        stopped: !members
            .iter()
            .any(|(c, _)| matches!(c.state.as_str(), "running" | "restarting" | "paused")),
    })
}

/// A path written by Compose inside WSL, which Windows cannot use as it is.
fn is_wsl_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    path.starts_with('/') || lower.starts_with(r"\\wsl")
}

type Paths = (PathBuf, Vec<PathBuf>, Vec<PathBuf>);

fn check_paths(info: &ComposeInfo) -> Result<Paths> {
    if cfg!(windows) && is_wsl_path(&info.working_dir) {
        return Err(AppError::new(
            "This project was started from inside WSL. Its Linux paths cannot be used from Windows.",
        ));
    }
    let directory = PathBuf::from(&info.working_dir);
    if !directory.is_absolute() || !directory.is_dir() {
        return Err(AppError::new(format!(
            "The project folder is missing: {}",
            info.working_dir
        )));
    }
    if info.config_files.is_empty() {
        return Err(AppError::new(
            "The container does not say which Compose files it came from",
        ));
    }
    let readable = |path: PathBuf, what: &str| {
        if path.is_file() && File::open(&path).is_ok() {
            Ok(path)
        } else {
            Err(AppError::new(format!(
                "The {what} is missing or unreadable: {}",
                path.display()
            )))
        }
    };
    let config_files = info
        .config_files
        .iter()
        .map(|file| {
            let path = PathBuf::from(file);
            if !path.is_absolute() {
                return Err(AppError::new(format!(
                    "The Compose file path is not absolute: {file}"
                )));
            }
            readable(path, "Compose file")
        })
        .collect::<Result<_>>()?;
    let environment_files = info
        .environment_files
        .iter()
        .map(|file| readable(directory.join(file), "environment file"))
        .collect::<Result<_>>()?;
    Ok((directory, config_files, environment_files))
}

impl Target {
    /// The part every Compose call shares.
    pub fn base_args(&self) -> Vec<String> {
        let text = |path: &Path| path.display().to_string();
        let mut args: Vec<String> = ["compose", "--ansi", "never", "--progress", "plain", "-p"]
            .map(String::from)
            .to_vec();
        args.push(self.project.clone());
        args.extend(["--project-directory".into(), text(&self.directory)]);
        for file in &self.config_files {
            args.extend(["-f".into(), text(file)]);
        }
        for file in &self.environment_files {
            args.extend(["--env-file".into(), text(file)]);
        }
        args
    }
}

/// What `compose config` says about one service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceConfig {
    pub has_build: bool,
    pub replicas: usize,
}

/// The input holds resolved environment values. Only these fields are kept,
/// and neither the input nor a parse error is ever logged or shown.
pub fn parse_config(json: &str) -> Result<HashMap<String, ServiceConfig>> {
    #[derive(Deserialize)]
    struct Deploy {
        replicas: Option<usize>,
    }
    #[derive(Deserialize)]
    struct Service {
        build: Option<serde::de::IgnoredAny>,
        deploy: Option<Deploy>,
        scale: Option<usize>,
    }
    #[derive(Deserialize)]
    struct Config {
        services: HashMap<String, Service>,
    }

    let config: Config = serde_json::from_str(json)
        .map_err(|_| AppError::new("Compose returned a configuration that could not be read"))?;
    Ok(config
        .services
        .into_iter()
        .map(|(name, service)| {
            let replicas = service
                .deploy
                .and_then(|d| d.replicas)
                .or(service.scale)
                .unwrap_or(1);
            let has_build = service.build.is_some();
            (
                name,
                ServiceConfig {
                    has_build,
                    replicas,
                },
            )
        })
        .collect())
}

/// The output holds resolved environment values: it is parsed and dropped.
pub async fn read_config(
    programs: &Programs,
    target: &Target,
) -> Result<HashMap<String, ServiceConfig>> {
    let mut args = target.base_args();
    args.extend(["--profile", "*", "config", "--format", "json"].map(String::from));
    let mut command = programs.docker(&args);
    command.current_dir(&target.directory);
    parse_config(&process::capture(command).await?)
}

pub fn service_config(
    configs: &HashMap<String, ServiceConfig>,
    service: &str,
) -> Result<ServiceConfig> {
    configs.get(service).copied().ok_or_else(|| {
        AppError::new(format!(
            "The Compose files no longer define the service {service}"
        ))
    })
}

/// A project's files and when each last changed.
type ConfigKey = (String, Vec<(PathBuf, Option<SystemTime>)>);

/// A failed read may pass by itself, such as after a timeout, so it is only
/// remembered this long.
const RETRY_FAILED_AFTER: Duration = Duration::from_secs(5);

type Services = Result<HashMap<String, ServiceConfig>>;

/// Remembers each project's services until one of its files changes. Failures
/// are tried again after a short delay.
#[derive(Default)]
pub struct ConfigCache(HashMap<ConfigKey, (Services, Instant)>);

impl ConfigCache {
    pub async fn service(&mut self, programs: &Programs, target: &Target) -> Result<ServiceConfig> {
        let files = std::iter::once(target.directory.join(".env"))
            .chain(target.config_files.iter().cloned())
            .chain(target.environment_files.iter().cloned())
            .map(|path| {
                let modified = path.metadata().and_then(|m| m.modified()).ok();
                (path, modified)
            })
            .collect();
        let key = (target.project.clone(), files);
        let services = match self.fresh(&key, Instant::now()) {
            Some(remembered) => remembered.clone(),
            None => {
                let read = read_config(programs, target).await;
                self.store(key, read.clone(), Instant::now());
                read
            }
        };
        service_config(&services?, &target.service)
    }

    /// What is remembered for `key`, unless it is a failure due for a retry.
    fn fresh(&self, key: &ConfigKey, now: Instant) -> Option<&Services> {
        let (services, read_at) = self.0.get(key)?;
        let expired =
            services.is_err() && now.saturating_duration_since(*read_at) >= RETRY_FAILED_AFTER;
        (!expired).then_some(services)
    }

    fn store(&mut self, key: ConfigKey, services: Services, now: Instant) {
        self.0.insert(key, (services, now));
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Docker,
    Git,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub tool: Tool,
    pub args: Vec<String>,
    /// A failure here leaves the existing containers exactly as they were.
    pub before_containers_change: bool,
}

impl Step {
    /// The command as shown to the user. It is never run through a shell.
    pub fn display(&self) -> String {
        let program = match self.tool {
            Tool::Docker => "docker",
            Tool::Git => "git",
        };
        std::iter::once(program.to_string())
            .chain(self.args.iter().map(|arg| {
                if arg.is_empty() || arg.contains([' ', '"', '&', '(', ')']) {
                    format!("\"{}\"", arg.replace('"', "\\\""))
                } else {
                    arg.clone()
                }
            }))
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The commands for one job, in order.
pub fn plan(
    target: &Target,
    config: ServiceConfig,
    kind: JobKind,
    git_pull: bool,
) -> Result<Vec<Step>> {
    if !config.has_build && kind != JobKind::Update {
        return Err(AppError::new(
            "This service has no build section, so there is nothing to rebuild",
        ));
    }
    if git_pull && !(config.has_build && kind == JobKind::Update) {
        return Err(AppError::new(
            "A Git pull only applies when updating a service that is built",
        ));
    }

    let service = target.service.as_str();
    let compose = |command: &[&str], changes_containers: bool| {
        let mut args = target.base_args();
        args.extend(command.iter().map(|a| a.to_string()));
        args.push(service.to_string());
        Step {
            tool: Tool::Docker,
            args,
            before_containers_change: !changes_containers,
        }
    };
    // `up` would otherwise return a service scaled by hand to its configured size.
    let scale = format!("{service}={}", target.replicas);
    let up = |build: bool| {
        let mut command = vec!["up", if target.stopped { "--no-start" } else { "-d" }];
        if build {
            command.push("--build");
        }
        command.push("--no-deps");
        if target.replicas > 1 && target.replicas != config.replicas {
            command.extend(["--scale", scale.as_str()]);
        }
        compose(&command, true)
    };

    let mut steps = Vec::new();
    if git_pull {
        steps.push(Step {
            tool: Tool::Git,
            args: [
                "-C",
                &target.directory.display().to_string(),
                "pull",
                "--ff-only",
            ]
            .map(String::from)
            .to_vec(),
            before_containers_change: true,
        });
    }
    match kind {
        // `up --no-start --build` is avoided: build first, then create.
        JobKind::Rebuild if target.stopped => {
            steps.extend([compose(&["build"], false), up(false)]);
        }
        JobKind::Rebuild => steps.push(up(true)),
        JobKind::RebuildClean => {
            steps.extend([compose(&["build", "--no-cache"], false), up(false)]);
        }
        JobKind::Update if config.has_build => {
            steps.extend([compose(&["build", "--pull"], false), up(false)]);
        }
        JobKind::Update => steps.extend([compose(&["pull"], false), up(false)]),
    }
    Ok(steps)
}

/// Shown before a job runs.
pub fn warnings(target: &Target, kind: JobKind, git_pull: bool) -> Vec<String> {
    let mut warnings = vec![
        "Data written inside the container, outside volumes and bind mounts, will be lost.".into(),
        "Changes made to the Compose files since the container was created will be applied.".into(),
        "Variables that came from the terminal that started the project are not available here \
         and may resolve differently."
            .into(),
    ];
    if kind == JobKind::Update {
        warnings.push(
            "A pinned tag such as postgres:16 only gets newer images published under that tag."
                .into(),
        );
    }
    if git_pull {
        warnings
            .push("git pull updates the whole repository, which may affect other services.".into());
    }
    if target.replicas > 1 {
        warnings.push(format!(
            "This applies to all {} replicas of the service.",
            target.replicas
        ));
    }
    if target.stopped {
        warnings.push("The service is stopped and will stay stopped.".into());
    }
    warnings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn parses_compose_labels() {
        let info = from_labels(&labels(&[
            (PROJECT, "shop"),
            (SERVICE, "web"),
            (WORKING_DIR, r"C:\code\shop"),
            (
                CONFIG_FILES,
                r"C:\code\shop\compose.yaml,C:\code\shop\compose.dev.yaml",
            ),
            (ONEOFF, "False"),
        ]))
        .expect("a Compose container");
        assert_eq!(info.project, "shop");
        assert_eq!(info.service, "web");
        assert_eq!(info.config_files.len(), 2);
        assert!(info.environment_files.is_empty());
        assert!(!info.oneoff);
    }

    #[test]
    fn ignores_containers_without_project_and_service() {
        assert_eq!(from_labels(&labels(&[])), None);
        assert_eq!(from_labels(&labels(&[(PROJECT, "shop")])), None);
        assert_eq!(
            from_labels(&labels(&[(PROJECT, ""), (SERVICE, "web")])),
            None
        );
    }

    fn target_for(stopped: bool, replicas: usize) -> Target {
        Target {
            project: "shop".into(),
            service: "web".into(),
            directory: PathBuf::from("/code/my shop"),
            config_files: vec!["/code/my shop/a.yaml".into(), "/code/my shop/b.yaml".into()],
            environment_files: vec!["/code/my shop/.env.prod".into()],
            replicas,
            stopped,
        }
    }

    const BUILT: ServiceConfig = ServiceConfig {
        has_build: true,
        replicas: 1,
    };
    const IMAGE: ServiceConfig = ServiceConfig {
        has_build: false,
        replicas: 1,
    };

    /// The part of each command after the shared prefix.
    fn tails(target: &Target, config: ServiceConfig, kind: JobKind, git: bool) -> Vec<String> {
        let prefix = target.base_args().len();
        plan(target, config, kind, git)
            .expect("a plan")
            .iter()
            .map(|step| match step.tool {
                Tool::Docker => {
                    assert_eq!(step.args[..prefix], target.base_args()[..]);
                    step.args[prefix..].join(" ")
                }
                Tool::Git => "git pull".into(),
            })
            .collect()
    }

    #[test]
    fn every_call_shares_the_project_prefix() {
        let args = target_for(false, 1).base_args();
        assert_eq!(
            args,
            [
                "compose",
                "--ansi",
                "never",
                "--progress",
                "plain",
                "-p",
                "shop",
                "--project-directory",
                "/code/my shop",
                "-f",
                "/code/my shop/a.yaml",
                "-f",
                "/code/my shop/b.yaml",
                "--env-file",
                "/code/my shop/.env.prod",
            ]
        );
    }

    #[test]
    fn builds_commands_for_every_kind_and_state() {
        use JobKind::{Rebuild, RebuildClean, Update};
        let up = target_for(false, 1);
        let down = target_for(true, 1);
        let cases: [(&Target, ServiceConfig, JobKind, &[&str]); 8] = [
            (&up, BUILT, Rebuild, &["up -d --build --no-deps web"]),
            (
                &down,
                BUILT,
                Rebuild,
                &["build web", "up --no-start --no-deps web"],
            ),
            (
                &up,
                BUILT,
                RebuildClean,
                &["build --no-cache web", "up -d --no-deps web"],
            ),
            (
                &down,
                BUILT,
                RebuildClean,
                &["build --no-cache web", "up --no-start --no-deps web"],
            ),
            (
                &up,
                BUILT,
                Update,
                &["build --pull web", "up -d --no-deps web"],
            ),
            (
                &down,
                BUILT,
                Update,
                &["build --pull web", "up --no-start --no-deps web"],
            ),
            (&up, IMAGE, Update, &["pull web", "up -d --no-deps web"]),
            (
                &down,
                IMAGE,
                Update,
                &["pull web", "up --no-start --no-deps web"],
            ),
        ];
        for (target, config, kind, expected) in cases {
            assert_eq!(
                tails(target, config, kind, false),
                expected,
                "{kind:?} {config:?}"
            );
        }
        assert_eq!(
            tails(&up, BUILT, Update, true),
            ["git pull", "build --pull web", "up -d --no-deps web"]
        );
    }

    #[test]
    fn refuses_jobs_that_do_not_apply() {
        let target = target_for(false, 1);
        assert!(plan(&target, IMAGE, JobKind::Rebuild, false).is_err());
        assert!(plan(&target, IMAGE, JobKind::RebuildClean, false).is_err());
        assert!(plan(&target, IMAGE, JobKind::Update, true).is_err());
        assert!(plan(&target, BUILT, JobKind::Rebuild, true).is_err());
    }

    #[test]
    fn keeps_a_hand_scaled_service_at_its_size() {
        assert_eq!(
            tails(&target_for(false, 3), IMAGE, JobKind::Update, false)[1],
            "up -d --no-deps --scale web=3 web"
        );
        let configured = ServiceConfig {
            replicas: 3,
            ..IMAGE
        };
        assert_eq!(
            tails(&target_for(false, 3), configured, JobKind::Update, false)[1],
            "up -d --no-deps web"
        );
    }

    #[test]
    fn quotes_paths_for_display() {
        let steps = plan(&target_for(false, 1), BUILT, JobKind::Rebuild, false).expect("a plan");
        assert!(
            steps[0]
                .display()
                .contains("--project-directory \"/code/my shop\"")
        );
    }

    #[test]
    fn keeps_only_build_and_replicas_from_the_config() {
        let parsed = parse_config(
            r#"{"services":{"web":{"build":{"context":"."},"environment":{"KEY":"secret"}},
                "db":{"image":"postgres:16","deploy":{"replicas":2}}}}"#,
        )
        .expect("valid");
        assert_eq!(parsed["web"], BUILT);
        assert_eq!(
            parsed["db"],
            ServiceConfig {
                has_build: false,
                replicas: 2
            }
        );
        let error = parse_config("KEY=secret").expect_err("not JSON");
        assert!(!error.message.contains("secret"));
    }

    fn container(working_dir: &Path, config: &Path, state: &str) -> ContainerInfo {
        ContainerInfo {
            id: state.into(),
            name: "shop-web-1".into(),
            image: "web".into(),
            state: state.into(),
            status: String::new(),
            health: None,
            ports: Vec::new(),
            compose: Some(ComposeInfo {
                project: "shop".into(),
                service: "web".into(),
                working_dir: working_dir.display().to_string(),
                config_files: vec![config.display().to_string()],
                environment_files: Vec::new(),
                oneoff: false,
            }),
        }
    }

    #[test]
    fn validates_paths_and_names_from_labels() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"));
        let file = directory.join("Cargo.toml");
        let ok = target(&[container(directory, &file, "exited")], "shop", "web").expect("valid");
        assert!(ok.stopped);
        assert_eq!(ok.replicas, 1);

        let two = [
            container(directory, &file, "exited"),
            container(directory, &file, "running"),
        ];
        let scaled = target(&two, "shop", "web").expect("valid");
        assert!(!scaled.stopped);
        assert_eq!(scaled.replicas, 2);

        for (dir, config) in [
            (directory.join("nope"), file.clone()),
            (directory.to_path_buf(), directory.join("nope.yaml")),
            (directory.to_path_buf(), PathBuf::from("Cargo.toml")),
            (PathBuf::from("src"), file.clone()),
        ] {
            assert!(target(&[container(&dir, &config, "running")], "shop", "web").is_err());
        }

        let mut option = container(directory, &file, "running");
        option.compose.as_mut().expect("compose").service = "--build".into();
        assert!(target(&[option], "shop", "--build").is_err());
        assert!(target(&[], "shop", "web").is_err());
    }

    #[test]
    fn retries_failed_reads_but_keeps_successful_ones() {
        let key = |project: &str| (project.to_string(), Vec::new());
        let read_at = Instant::now();
        let mut cache = ConfigCache::default();
        cache.store(key("good"), Ok(HashMap::new()), read_at);
        cache.store(key("bad"), Err(AppError::new("timed out")), read_at);

        let soon = read_at + RETRY_FAILED_AFTER - Duration::from_millis(1);
        assert!(cache.fresh(&key("bad"), soon).is_some_and(Result::is_err));

        let due = read_at + RETRY_FAILED_AFTER;
        assert!(cache.fresh(&key("bad"), due).is_none());
        let much_later = read_at + Duration::from_secs(3600);
        assert!(cache.fresh(&key("good"), much_later).is_some());

        // A retry that works replaces the failure for good.
        cache.store(key("bad"), Ok(HashMap::new()), due);
        assert!(
            cache
                .fresh(&key("bad"), much_later)
                .is_some_and(Result::is_ok)
        );
    }

    #[test]
    fn recognises_wsl_paths() {
        assert!(is_wsl_path("/home/me/shop"));
        assert!(is_wsl_path(r"\\wsl.localhost\Ubuntu\home\me"));
        assert!(!is_wsl_path(r"C:\code\shop"));
    }
}
