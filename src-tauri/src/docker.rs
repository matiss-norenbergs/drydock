//! Finding the engine and connecting to it. The CLI is given the same endpoint,
//! so the API client and `docker compose` always talk to the same engine.

use std::path::Path;

use bollard::Docker;
use bollard::models::{ContainerStatsResponse, ContainerSummary, PortSummary};
use bollard::query_parameters::ListContainersOptionsBuilder;

use crate::compose;
use crate::error::{AppError, Result};
use crate::model::{Action, ContainerInfo};
use crate::process;

#[derive(Clone)]
pub struct Engine {
    pub host: String,
    pub client: Docker,
}

impl Engine {
    pub fn connect(host: String) -> Result<Self> {
        if !is_local(&host) {
            return Err(AppError::with_hint(
                format!("the Docker endpoint {host} is not local"),
                "This version only manages Docker on this computer. Switch the Docker context \
                 or unset DOCKER_HOST.",
            ));
        }
        let client = Docker::connect_with_host(&host)?;
        Ok(Self { host, client })
    }
}

impl Engine {
    pub async fn list_containers(&self) -> Result<Vec<ContainerInfo>> {
        let options = ListContainersOptionsBuilder::default().all(true).build();
        let mut containers: Vec<ContainerInfo> = self
            .client
            .list_containers(Some(options))
            .await?
            .into_iter()
            .filter_map(container_info)
            .collect();
        containers.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(containers)
    }

    /// Looks an id from the window up in the current list before it is used.
    pub async fn find_container(&self, id: &str) -> Result<ContainerInfo> {
        self.list_containers()
            .await?
            .into_iter()
            .find(|container| container.id == id)
            .ok_or_else(|| AppError::new("that container no longer exists"))
    }

    pub async fn container_action(&self, id: &str, action: Action) -> Result<()> {
        match action {
            Action::Start => {
                self.client.start_container(id, None).await?;
            }
            Action::Stop => {
                self.client.stop_container(id, None).await?;
            }
            Action::Restart => self.client.restart_container(id, None).await?,
        }
        Ok(())
    }
}

fn container_info(summary: ContainerSummary) -> Option<ContainerInfo> {
    let id = summary.id?;
    let name = summary
        .names
        .unwrap_or_default()
        .first()
        .map(|n| n.trim_start_matches('/').to_string())
        .unwrap_or_else(|| id.chars().take(12).collect());
    let status = summary.status.unwrap_or_default();
    let health = summary
        .health
        .and_then(|h| h.status)
        .map(|h| h.to_string())
        .filter(|h| !h.is_empty() && h != "none")
        .or_else(|| health_from_status(&status));
    Some(ContainerInfo {
        name,
        image: summary.image.unwrap_or_default(),
        state: summary.state.map(|s| s.to_string()).unwrap_or_default(),
        health,
        status,
        ports: format_ports(summary.ports.unwrap_or_default()),
        compose: summary.labels.as_ref().and_then(compose::from_labels),
        id,
    })
}

/// Engines older than API 1.52 only report health inside the status text.
fn health_from_status(status: &str) -> Option<String> {
    [
        ("(healthy)", "healthy"),
        ("(unhealthy)", "unhealthy"),
        ("(health: starting)", "starting"),
    ]
    .iter()
    .find(|(marker, _)| status.contains(marker))
    .map(|(_, health)| health.to_string())
}

/// `8080->80/tcp`, keeping the host address only when it is not "every address".
fn format_ports(ports: Vec<PortSummary>) -> Vec<String> {
    let mut formatted: Vec<String> = ports
        .into_iter()
        .map(|port| {
            let protocol = port
                .typ
                .map(|t| t.to_string())
                .filter(|t| !t.is_empty())
                .unwrap_or_else(|| "tcp".into());
            let private = port.private_port;
            match port.public_port {
                None => format!("{private}/{protocol}"),
                Some(public) => match port.ip.as_deref() {
                    None | Some("" | "0.0.0.0" | "::") => {
                        format!("{public}->{private}/{protocol}")
                    }
                    Some(ip) => format!("{ip}:{public}->{private}/{protocol}"),
                },
            }
        })
        .collect();
    // IPv4 and IPv6 bindings of the same port read the same.
    formatted.sort();
    formatted.dedup();
    formatted
}

/// CPU time used by a container and by the whole machine, at one moment.
#[derive(Debug, Clone, Copy)]
pub struct CpuSample {
    container: u64,
    system: u64,
}

pub fn cpu_sample(stats: &ContainerStatsResponse) -> Option<CpuSample> {
    let cpu = stats.cpu_stats.as_ref()?;
    Some(CpuSample {
        container: cpu.cpu_usage.as_ref()?.total_usage?,
        system: cpu.system_cpu_usage?,
    })
}

/// The same figure `docker stats` shows: 100% is one full core.
pub fn cpu_percent(previous: CpuSample, current: CpuSample, cpus: u32) -> Option<f64> {
    let used = current.container.checked_sub(previous.container)?;
    let total = current.system.checked_sub(previous.system)?;
    (total > 0).then(|| used as f64 / total as f64 * f64::from(cpus.max(1)) * 100.0)
}

/// Memory in use without the reclaimable page cache, as `docker stats` does.
pub fn memory_in_use(stats: &ContainerStatsResponse) -> Option<u64> {
    let memory = stats.memory_stats.as_ref()?;
    let cache = memory
        .stats
        .as_ref()
        .and_then(|s| {
            s.get("inactive_file")
                .or_else(|| s.get("total_inactive_file"))
        })
        .copied()
        .unwrap_or(0);
    Some(memory.usage?.saturating_sub(cache))
}

/// `DOCKER_HOST`, then the active Docker context, then the platform default.
pub async fn resolve_host(cli: Option<&Path>) -> String {
    if let Some(host) = std::env::var("DOCKER_HOST").ok().filter(|h| !h.is_empty()) {
        return host;
    }
    if let Some(cli) = cli
        && let Ok(json) = process::capture(process::command(cli, ["context", "inspect"])).await
        && let Some(host) = host_from_context(&json)
    {
        return host;
    }
    if cfg!(windows) {
        "npipe:////./pipe/docker_engine".into()
    } else {
        "unix:///var/run/docker.sock".into()
    }
}

fn host_from_context(json: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(json).ok()?;
    let host = value.get(0)?.pointer("/Endpoints/docker/Host")?.as_str()?;
    (!host.is_empty()).then(|| host.to_string())
}

pub fn is_local(host: &str) -> bool {
    if host.starts_with("unix://") {
        return true;
    }
    if let Some(pipe) = host.strip_prefix("npipe://") {
        // `//server/pipe/name` would be another machine; `.` is this one.
        return pipe.replace('\\', "/").starts_with("//./pipe/");
    }
    let Some(rest) = host
        .strip_prefix("tcp://")
        .or_else(|| host.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or_default();
    let name = match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => authority.split(':').next().unwrap_or_default(),
    };
    matches!(name, "localhost" | "127.0.0.1" | "::1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_local_endpoints() {
        for host in [
            "unix:///var/run/docker.sock",
            "npipe:////./pipe/docker_engine",
            "tcp://127.0.0.1:2375",
            "tcp://localhost:2375",
            "tcp://[::1]:2375",
        ] {
            assert!(is_local(host), "{host}");
        }
        for host in [
            "ssh://user@server",
            "tcp://10.0.0.5:2375",
            "tcp://localhost.example.com:2375",
            "tcp://127.0.0.1@example.com:2375",
            "npipe:////server/pipe/docker_engine",
            "https://example.com",
        ] {
            assert!(!is_local(host), "{host}");
        }
    }

    #[test]
    fn computes_cpu_like_docker_stats() {
        let before = CpuSample {
            container: 100,
            system: 1_000,
        };
        let after = CpuSample {
            container: 200,
            system: 2_000,
        };
        assert_eq!(cpu_percent(before, after, 4), Some(40.0));
        assert_eq!(cpu_percent(after, before, 4), None);
        assert_eq!(cpu_percent(before, before, 4), None);
    }

    #[test]
    fn formats_ports_once() {
        let port = |ip: &str, public| PortSummary {
            ip: Some(ip.into()),
            private_port: 80,
            public_port: public,
            typ: None,
        };
        assert_eq!(
            format_ports(vec![port("0.0.0.0", Some(8080)), port("::", Some(8080))]),
            vec!["8080->80/tcp"]
        );
        assert_eq!(
            format_ports(vec![port("127.0.0.1", Some(8080))]),
            vec!["127.0.0.1:8080->80/tcp"]
        );
    }

    #[test]
    fn reads_the_context_endpoint() {
        let json =
            r#"[{"Name":"desktop-linux","Endpoints":{"docker":{"Host":"npipe:////./pipe/x"}}}]"#;
        assert_eq!(
            host_from_context(json).as_deref(),
            Some("npipe:////./pipe/x")
        );
        assert_eq!(host_from_context("[]"), None);
        assert_eq!(host_from_context("not json"), None);
    }
}
