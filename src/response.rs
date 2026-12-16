use reqwest::header::HeaderMap;
use reqwest::StatusCode;

/// The value of an answer with its headers: what `send_with_meta()` gives.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct Response<T> {
    /// The value of the answer.
    pub value: T,
    /// The status and the headers of the answer.
    pub meta: ResponseMeta,
}

impl<T> Response<T> {
    /// The value of the answer.
    pub fn into_value(self) -> T {
        self.value
    }
}

/// The status and the headers of an answer that a client acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ResponseMeta {
    /// The HTTP status.
    pub status: StatusCode,
    /// `ETag`: the version of this answer; send it back with `if_none_match()` to get [`crate::Error::NotModified`]
    /// while it is current.
    pub etag: Option<String>,
    /// `X-Exponential-Schema`: the schema hash of the contract the installation answered with.
    pub schema_hash: Option<String>,
    /// `X-Exponential-Cache-Tags`: the cache tags of the answer, for purging.
    pub cache_tags: Vec<String>,
    /// `X-Request-Id`: the id of the request in the installation's logs.
    pub request_id: Option<String>,
    /// `X-RateLimit-Remaining`: the requests left in the current window.
    pub rate_limit_remaining: Option<u64>,
}

impl ResponseMeta {
    pub(crate) fn from_headers(status: StatusCode, headers: &HeaderMap) -> Self {
        let text = |name: &str| {
            headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
        };
        Self {
            status,
            etag: text("etag"),
            schema_hash: text("x-exponential-schema"),
            cache_tags: text("x-exponential-cache-tags")
                .map(|tags| {
                    tags.split([',', ' '])
                        .filter(|tag| !tag.is_empty())
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default(),
            request_id: text("x-request-id"),
            rate_limit_remaining: text("x-ratelimit-remaining")
                .and_then(|value| value.parse().ok()),
        }
    }

    /// Whether the installation answered with the contract this client was generated from
    /// ([`crate::SCHEMA_HASH`]); `None` when the answer names no schema hash.
    ///
    /// A different hash is not an error: the client still reads every answer of the core contract. It says that
    /// the installation's classes or the kernel changed, and a client generated from its contract would know more.
    pub fn schema_matches(&self) -> Option<bool> {
        self.schema_hash
            .as_deref()
            .map(|hash| hash == crate::SCHEMA_HASH)
    }
}
