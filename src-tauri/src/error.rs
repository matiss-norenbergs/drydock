use serde::Serialize;

pub type Result<T> = std::result::Result<T, AppError>;

/// An error shown to the user: what really happened, plus a plain explanation.
#[derive(Debug, Clone, Serialize, thiserror::Error)]
#[error("{message}")]
pub struct AppError {
    pub message: String,
    pub hint: Option<String>,
}

impl AppError {
    pub fn new(message: impl Into<String>) -> Self {
        let message = message.into();
        let hint = explain(&message).map(str::to_string);
        Self { message, hint }
    }

    pub fn with_hint(message: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            hint: Some(hint.into()),
        }
    }
}

impl From<bollard::errors::Error> for AppError {
    fn from(error: bollard::errors::Error) -> Self {
        Self::new(chain(&error))
    }
}

/// The error with its causes: the useful part is often the innermost one.
fn chain(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        let text = cause.to_string();
        if !message.contains(&text) {
            message = format!("{message}: {text}");
        }
        source = cause.source();
    }
    message
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::new(error.to_string())
    }
}

/// A short plain explanation for the failures users are likely to meet.
fn explain(message: &str) -> Option<&'static str> {
    let text = message.to_lowercase();
    if text.contains("permission denied") || text.contains("access is denied") {
        Some("Your user account is not allowed to talk to Docker.")
    } else if text.contains("cannot connect to the docker daemon")
        || text.contains("failed to connect to the docker api")
        || text.contains("error trying to connect")
        || text.contains("client error (connect)")
        || text.contains("the system cannot find the file specified")
        || text.contains("connection refused")
    {
        Some("Docker does not appear to be running. Start Docker and try again.")
    } else if text.contains("port is already allocated") || text.contains("address already in use")
    {
        Some("Another program or container is already using that port.")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_common_failures() {
        let stopped = AppError::new("error trying to connect: connection refused");
        assert!(stopped.hint.is_some_and(|h| h.contains("running")));
        let denied = AppError::new("permission denied while trying to connect");
        assert!(denied.hint.is_some_and(|h| h.contains("not allowed")));
        assert!(AppError::new("something unusual").hint.is_none());
        let hyper = AppError::new("Error in the hyper legacy client: client error (Connect)");
        assert!(hyper.hint.is_some_and(|h| h.contains("running")));
    }
}
