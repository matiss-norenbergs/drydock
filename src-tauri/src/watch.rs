//! Background work for one engine connection: Docker events and live stats.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use bollard::query_parameters::{EventsOptionsBuilder, StatsOptionsBuilder};
use futures_util::StreamExt;
use futures_util::future::join_all;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;

use crate::docker::{CpuSample, Engine, cpu_percent, cpu_sample, memory_in_use};
use crate::model::ContainerStats;

const STATS_INTERVAL: Duration = Duration::from_secs(2);
/// Events arrive in bursts; this long after the first one, the UI is told once.
const SETTLE: Duration = Duration::from_millis(250);

pub struct Watcher {
    visible: watch::Sender<HashSet<String>>,
    tasks: [JoinHandle<()>; 2],
}

impl Watcher {
    pub fn watch_stats(&self, ids: Vec<String>) {
        self.visible.send_replace(ids.into_iter().collect());
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.tasks.iter().for_each(JoinHandle::abort);
    }
}

pub fn start(app: AppHandle, engine: Engine) -> Watcher {
    let (visible, receiver) = watch::channel(HashSet::new());
    let tasks = [
        tauri::async_runtime::spawn(events(app.clone(), engine.clone())),
        tauri::async_runtime::spawn(stats(app, engine, receiver)),
    ];
    Watcher { visible, tasks }
}

fn changed(app: &AppHandle) {
    if let Err(error) = app.emit("containers-changed", ()) {
        tracing::warn!(%error, "could not notify the window");
    }
}

/// Health checks run through `exec`, which changes nothing the list shows.
fn is_relevant(action: &str) -> bool {
    !action.starts_with("exec_")
}

async fn events(app: AppHandle, engine: Engine) {
    loop {
        let filters = HashMap::from([("type", vec!["container"])]);
        let options = EventsOptionsBuilder::default().filters(&filters).build();
        let mut stream = engine.client.events(Some(options));
        while let Some(Ok(event)) = stream.next().await {
            if !is_relevant(event.action.as_deref().unwrap_or_default()) {
                continue;
            }
            let settle = tokio::time::sleep(SETTLE);
            tokio::pin!(settle);
            loop {
                tokio::select! {
                    () = &mut settle => break,
                    next = stream.next() => if !matches!(next, Some(Ok(_))) { break },
                }
            }
            changed(&app);
        }
        // The stream ended: the engine stopped or restarted. The UI finds out
        // by listing again.
        changed(&app);
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

async fn stats(app: AppHandle, engine: Engine, visible: watch::Receiver<HashSet<String>>) {
    let mut previous: HashMap<String, CpuSample> = HashMap::new();
    let mut tick = tokio::time::interval(STATS_INTERVAL);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        let ids: Vec<String> = visible.borrow().iter().cloned().collect();
        previous.retain(|id, _| ids.contains(id));
        if ids.is_empty() {
            continue;
        }
        let samples = join_all(ids.into_iter().map(|id| {
            let client = engine.client.clone();
            async move {
                // One immediate reading; CPU is worked out against the last one.
                let options = StatsOptionsBuilder::default()
                    .stream(false)
                    .one_shot(true)
                    .build();
                let reading = client.stats(&id, Some(options)).next().await;
                (id, reading)
            }
        }))
        .await;

        let batch: Vec<ContainerStats> = samples
            .into_iter()
            .filter_map(|(id, reading)| {
                let reading = reading?.ok()?;
                let current = cpu_sample(&reading);
                let cpus = reading
                    .cpu_stats
                    .as_ref()
                    .and_then(|c| c.online_cpus)
                    .unwrap_or(1);
                let percent = current
                    .zip(previous.get(&id).copied())
                    .and_then(|(now, before)| cpu_percent(before, now, cpus));
                if let Some(current) = current {
                    previous.insert(id.clone(), current);
                }
                Some(ContainerStats {
                    cpu_percent: percent,
                    memory_bytes: memory_in_use(&reading),
                    memory_limit: reading.memory_stats.as_ref().and_then(|m| m.limit),
                    id,
                })
            })
            .collect();
        if let Err(error) = app.emit("stats", &batch) {
            tracing::warn!(%error, "could not send stats to the window");
        }
    }
}
