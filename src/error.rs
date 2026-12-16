use std::time::Duration;

use reqwest::StatusCode;

use crate::models::{Problem, ProblemCode};
use crate::ResponseMeta;

/// The result of an operation.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// What can go wrong with a request.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The installation answered with an error, described as RFC 9457 problem details
    /// (`application/problem+json`).
    #[error("{status}: {} ({})", .problem.title, .problem.code)]
    Api {
        /// The HTTP status.
        status: StatusCode,
        /// The problem details: `code`, `title`, `detail`, `requestId`.
        problem: Box<Problem>,
        /// `Retry-After` of a 429 answer: how long to wait before the next request.
        retry_after: Option<Duration>,
        /// The headers of the answer.
        meta: Box<ResponseMeta>,
    },
    /// The installation, or a server in front of it, answered with an error that is not problem details.
    #[error("{status}: the answer is not problem details")]
    Status {
        /// The HTTP status.
        status: StatusCode,
        /// The body of the answer.
        body: String,
        /// `Retry-After`, when the answer has one.
        retry_after: Option<Duration>,
        /// The headers of the answer.
        meta: Box<ResponseMeta>,
    },
    /// 304: the ETag sent with `if_none_match()` is current; the copy the caller has is the answer.
    #[error("not modified: the ETag sent with If-None-Match is current")]
    NotModified {
        /// The headers of the answer.
        meta: Box<ResponseMeta>,
    },
    /// The request could not be sent or its answer not be read (connection, TLS, timeout).
    #[error("the request failed")]
    Transport(#[from] reqwest::Error),
    /// A 2xx answer that is not what the contract describes.
    #[error("the answer of {operation} is not what the contract describes")]
    Decode {
        /// The operation (its `operationId`).
        operation: &'static str,
        /// Why the answer could not be read.
        source: serde_json::Error,
        /// The body of the answer.
        body: String,
    },
    /// The base URL of the client is not an http or https address.
    #[error("the base URL is not valid: {0}")]
    InvalidBaseUrl(String),
    /// A header value is not valid in HTTP (the token, the user agent or a parameter sent as a header).
    #[error("the value of the header {0} is not valid")]
    InvalidHeader(String),
}

impl Error {
    /// The HTTP status of an error answer (and of 304).
    pub fn status(&self) -> Option<StatusCode> {
        match self {
            Self::Api { status, .. } | Self::Status { status, .. } => Some(*status),
            Self::NotModified { meta } => Some(meta.status),
            Self::Transport(error) => error.status(),
            _ => None,
        }
    }

    /// The problem details of an error answer.
    pub fn problem(&self) -> Option<&Problem> {
        match self {
            Self::Api { problem, .. } => Some(problem),
            _ => None,
        }
    }

    /// The `code` of the problem details (`not_found`, `rate_limited` ...).
    pub fn code(&self) -> Option<ProblemCode> {
        self.problem().map(|problem| problem.code)
    }

    /// The headers of the answer, when there was one.
    pub fn meta(&self) -> Option<&ResponseMeta> {
        match self {
            Self::Api { meta, .. } | Self::Status { meta, .. } | Self::NotModified { meta } => {
                Some(meta)
            }
            _ => None,
        }
    }

    /// `Retry-After` of the answer: how long to wait before the next request.
    pub fn retry_after(&self) -> Option<Duration> {
        match self {
            Self::Api { retry_after, .. } | Self::Status { retry_after, .. } => *retry_after,
            _ => None,
        }
    }

    /// 404: not there, not readable by this user, or the API is switched off.
    pub fn is_not_found(&self) -> bool {
        self.status() == Some(StatusCode::NOT_FOUND)
    }

    /// 304: the ETag sent with `if_none_match()` is current.
    pub fn is_not_modified(&self) -> bool {
        matches!(self, Self::NotModified { .. })
    }

    /// 401 or 403: the key or token is not valid, or this user may not do it.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self.status().map(|status| status.as_u16()), Some(401 | 403))
    }

    /// 429: over the rate limit; wait [`Error::retry_after`].
    pub fn is_rate_limited(&self) -> bool {
        self.status() == Some(StatusCode::TOO_MANY_REQUESTS)
    }
}
