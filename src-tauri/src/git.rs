//! Whether `git pull --ff-only` can be offered before an update.

use std::path::Path;

use tokio::process::Command;

use crate::model::GitOption;
use crate::process;

/// The directory comes from a container label, so settings in that repository
/// that run programs during a plain status check are switched off.
const SAFE: [&str; 2] = ["-c", "core.fsmonitor=false"];

pub fn command(git: &Path, directory: &Path, args: &[&str]) -> Command {
    let mut command = process::command(git, SAFE);
    command.arg("-C").arg(directory).args(args);
    // Fail with a message instead of waiting for a password nobody can type.
    command.env("GCM_INTERACTIVE", "never");
    if std::env::var_os("GIT_SSH_COMMAND").is_none() {
        command.env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes");
    }
    command
}

pub async fn pull_option(git: Option<&Path>, directory: &Path) -> GitOption {
    let unavailable = |reason: String| GitOption {
        available: false,
        reason: Some(reason),
    };
    let Some(git) = git else {
        return unavailable("Git is not installed".into());
    };
    let run = |args: &'static [&'static str]| process::capture(command(git, directory, args));

    match run(&["rev-parse", "--is-inside-work-tree"]).await {
        Ok(answer) if answer.trim() == "true" => {}
        Ok(_) => return unavailable("The project folder is not a Git work tree".into()),
        Err(error) if error.message.contains("not a git repository") => {
            return unavailable("The project folder is not a Git repository".into());
        }
        Err(error) => return unavailable(error.message),
    }
    match run(&["status", "--porcelain"]).await {
        Ok(changes) if changes.trim().is_empty() => {}
        Ok(_) => return unavailable("The repository has uncommitted changes".into()),
        Err(error) => return unavailable(error.message),
    }
    if run(&[
        "rev-parse",
        "--abbrev-ref",
        "--symbolic-full-name",
        "@{upstream}",
    ])
    .await
    .is_err()
    {
        return unavailable("The current branch has no upstream to pull from".into());
    }
    GitOption {
        available: true,
        reason: None,
    }
}
