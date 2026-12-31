//! Live container logs, sent to the window in batches.

use std::time::Duration;

use bollard::container::LogOutput;
use bollard::query_parameters::LogsOptionsBuilder;
use futures_util::StreamExt;
use tauri::{AppHandle, Emitter};

use crate::docker::Engine;
use crate::error::AppError;
use crate::model::{LogBatch, LogLine};
use crate::output::Lines;

const BATCH: Duration = Duration::from_millis(100);
const TAIL: &str = "500";
/// Send early rather than hold more than this.
const BATCH_LINES: usize = 1000;

pub async fn follow(app: AppHandle, engine: Engine, container_id: String, stream_id: u32) {
    let options = LogsOptionsBuilder::default()
        .follow(true)
        .stdout(true)
        .stderr(true)
        .tail(TAIL)
        .build();
    let mut stream = engine.client.logs(&container_id, Some(options));
    let mut stdout = Lines::default();
    let mut stderr = Lines::default();
    let mut pending: Vec<LogLine> = Vec::new();
    let mut tick = tokio::time::interval(BATCH);
    let mut failure = None;

    let send = |lines: Vec<LogLine>, ended: bool, error: Option<AppError>| {
        let batch = LogBatch {
            stream_id,
            lines,
            ended,
            error,
        };
        if let Err(error) = app.emit("log-line", &batch) {
            tracing::warn!(%error, "could not send logs to the window");
        }
    };

    loop {
        tokio::select! {
            next = stream.next() => match next {
                Some(Ok(output)) => {
                    let (is_error, buffer, message) = match output {
                        LogOutput::StdErr { message } => (true, &mut stderr, message),
                        LogOutput::StdOut { message }
                        | LogOutput::Console { message }
                        | LogOutput::StdIn { message } => (false, &mut stdout, message),
                    };
                    pending.extend(
                        buffer.push(&message).into_iter().map(|text| LogLine { error: is_error, text }),
                    );
                    if pending.len() >= BATCH_LINES {
                        send(std::mem::take(&mut pending), false, None);
                    }
                }
                Some(Err(error)) => {
                    failure = Some(AppError::from(error));
                    break;
                }
                None => break,
            },
            _ = tick.tick() => if !pending.is_empty() {
                send(std::mem::take(&mut pending), false, None);
            },
        }
    }
    pending.extend(stdout.finish().map(|text| LogLine { error: false, text }));
    pending.extend(stderr.finish().map(|text| LogLine { error: true, text }));
    send(pending, true, failure);
}
