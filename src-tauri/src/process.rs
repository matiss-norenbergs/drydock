//! Locating and running the `docker` and `git` command line tools.
//! Arguments are always passed as a list; no shell is ever involved.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::Command;

use crate::error::{AppError, Result};

/// GUI apps may not inherit the terminal's PATH, so also look in the usual places.
pub fn find_program(name: &str) -> Option<PathBuf> {
    if let Ok(path) = which::which(name) {
        return Some(path);
    }
    fallback_dirs()
        .into_iter()
        .map(|dir| dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)))
        .find(|candidate| candidate.is_file())
}

fn fallback_dirs() -> Vec<PathBuf> {
    if cfg!(windows) {
        let program_files =
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".into());
        vec![
            Path::new(&program_files).join(r"Docker\Docker\resources\bin"),
            Path::new(&program_files).join(r"Git\cmd"),
        ]
    } else {
        ["/usr/local/bin", "/opt/homebrew/bin", "/usr/bin", "/bin"]
            .iter()
            .map(PathBuf::from)
            .collect()
    }
}

/// A command that never opens a console window and never waits for input.
pub fn command<S: AsRef<OsStr>>(program: &Path, args: impl IntoIterator<Item = S>) -> Command {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .env("GIT_TERMINAL_PROMPT", "0")
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Runs a short command and returns its standard output.
pub async fn capture(mut command: Command) -> Result<String> {
    let output = tokio::time::timeout(Duration::from_secs(30), command.output())
        .await
        .map_err(|_| AppError::new("the command did not finish within 30 seconds"))??;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(AppError::new(if stderr.is_empty() {
            format!("the command failed with {}", output.status)
        } else {
            stderr
        }))
    }
}
