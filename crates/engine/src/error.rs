use std::time::Duration;

#[derive(Debug, thiserror::Error)]
pub enum EngineError {
    #[error("network: {0}")]
    Http(#[from] reqwest::Error),
    #[error("disk: {0}")]
    Io(#[from] std::io::Error),
    #[error("journal: {0}")]
    Journal(#[from] serde_json::Error),
    #[error("server answered {status}")]
    Status {
        status: u16,
        retry_after: Option<Duration>,
    },
    #[error("remote file changed while downloading")]
    RemoteChanged,
    #[error("server sent a range we did not ask for")]
    BadRange,
    #[error("connection closed before the segment finished")]
    Truncated,
    #[error("checksum mismatch: expected {expected}, got {actual}")]
    Checksum { expected: String, actual: String },
    #[error("invalid url: {0}")]
    Url(String),
    #[error("download stalled, server keeps refusing connections")]
    Stalled,
    #[error("cancelled")]
    Cancelled,
}

impl EngineError {
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Http(e) => !e.is_builder() && !e.is_redirect(),
            Self::Status { status, .. } => {
                matches!(status, 408 | 425 | 429 | 500 | 502 | 503 | 504)
            }
            Self::Truncated => true,
            _ => false,
        }
    }

    pub fn is_throttle(&self) -> bool {
        match self {
            Self::Status {
                status: 429 | 503, ..
            } => true,
            Self::Http(e) => e.is_connect() || e.is_timeout(),
            _ => false,
        }
    }

    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Status { retry_after, .. } => *retry_after,
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, EngineError>;
