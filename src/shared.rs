//! What the asynchronous and the blocking client share: the settings, the address and headers of a request, and
//! the reading of an answer.

use std::borrow::Cow;
use std::fmt;
use std::time::Duration;

use reqwest::header::{
    HeaderMap, HeaderName, HeaderValue, ACCEPT, AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER,
    USER_AGENT,
};
use reqwest::{StatusCode, Url};
use serde::de::DeserializeOwned;

use crate::models::Problem;
use crate::{Error, Response, ResponseMeta, Result};

/// The JSON text of a request body. The types of the contract always serialize; `null` stands in should one not.
pub(crate) fn json_body<T: serde::Serialize>(value: &T) -> Vec<u8> {
    serde_json::to_vec(value).unwrap_or_else(|_| b"null".to_vec())
}

/// The HTTP method of a request.
pub(crate) fn method(spec: &RequestSpec) -> reqwest::Method {
    reqwest::Method::from_bytes(spec.method.as_bytes()).unwrap_or(reqwest::Method::GET)
}

/// The timeout of a request when the builder is given none.
pub(crate) const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// One request of an operation, as a generated request builder describes it.
pub(crate) struct RequestSpec {
    pub(crate) operation: &'static str,
    /// The HTTP method: GET, POST, PUT, PATCH or DELETE.
    pub(crate) method: &'static str,
    /// The JSON body of a POST, PUT or PATCH request.
    pub(crate) body: Option<Vec<u8>>,
    pub(crate) path: Vec<Cow<'static, str>>,
    pub(crate) query: Vec<(&'static str, String)>,
    pub(crate) headers: Vec<(&'static str, String)>,
    pub(crate) accepts_language: bool,
    pub(crate) accepts_image_aliases: bool,
}

/// What a client builder collects.
#[derive(Clone)]
pub(crate) struct Settings {
    pub(crate) base_url: String,
    pub(crate) language: Option<String>,
    pub(crate) image_aliases: Option<String>,
    pub(crate) token: Option<String>,
    pub(crate) user_agent: Option<String>,
    pub(crate) timeout: Duration,
}

impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("base_url", &self.base_url)
            .field("language", &self.language)
            .field("image_aliases", &self.image_aliases)
            .field("token", &self.token.as_ref().map(|_| "<hidden>"))
            .field("user_agent", &self.user_agent)
            .field("timeout", &self.timeout)
            .finish()
    }
}

impl Settings {
    pub(crate) fn new(base_url: String) -> Self {
        Self {
            base_url,
            language: None,
            image_aliases: None,
            token: None,
            user_agent: None,
            timeout: DEFAULT_TIMEOUT,
        }
    }

    pub(crate) fn config(&self) -> Result<Config> {
        let base_url = Url::parse(self.base_url.trim())
            .map_err(|error| Error::InvalidBaseUrl(format!("{}: {error}", self.base_url)))?;
        if !matches!(base_url.scheme(), "http" | "https") || base_url.cannot_be_a_base() {
            return Err(Error::InvalidBaseUrl(format!(
                "{}: not an http or https address",
                self.base_url
            )));
        }
        let authorization = match &self.token {
            Some(token) => {
                let mut value = HeaderValue::from_str(&format!("Bearer {}", token.trim()))
                    .map_err(|_| Error::InvalidHeader("Authorization".to_owned()))?;
                value.set_sensitive(true);
                Some(value)
            }
            None => None,
        };
        let agent = self.user_agent.as_deref().unwrap_or(crate::USER_AGENT);
        let user_agent = HeaderValue::from_str(agent)
            .map_err(|_| Error::InvalidHeader("User-Agent".to_owned()))?;
        Ok(Config {
            base_url,
            language: self.language.clone(),
            image_aliases: self.image_aliases.clone(),
            authorization,
            user_agent,
        })
    }
}

/// The settings of a built client.
#[derive(Debug)]
pub(crate) struct Config {
    base_url: Url,
    language: Option<String>,
    image_aliases: Option<String>,
    authorization: Option<HeaderValue>,
    user_agent: HeaderValue,
}

impl Config {
    /// The address of a request: the base URL, the path segments (each percent-encoded) and the query, with the
    /// client's language and image aliases when the operation takes them and the request sets none.
    pub(crate) fn url(&self, spec: &RequestSpec) -> Result<Url> {
        let mut url = self.base_url.clone();
        url.path_segments_mut()
            .map_err(|()| Error::InvalidBaseUrl(self.base_url.to_string()))?
            .pop_if_empty()
            .extend(&spec.path);
        let mut pairs: Vec<(&str, &str)> = spec
            .query
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let defaults = [
            (spec.accepts_language, "lang", &self.language),
            (
                spec.accepts_image_aliases,
                "imageAliases",
                &self.image_aliases,
            ),
        ];
        for (accepts, name, value) in defaults {
            if accepts && !pairs.iter().any(|(set, _)| *set == name) {
                if let Some(value) = value {
                    pairs.push((name, value.as_str()));
                }
            }
        }
        if !pairs.is_empty() {
            url.query_pairs_mut().extend_pairs(pairs);
        }
        Ok(url)
    }

    /// The headers of a request.
    pub(crate) fn headers(&self, spec: &RequestSpec) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/json, application/problem+json"),
        );
        headers.insert(USER_AGENT, self.user_agent.clone());
        if let Some(authorization) = &self.authorization {
            headers.insert(AUTHORIZATION, authorization.clone());
        }
        if spec.body.is_some() {
            headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        }
        for (name, value) in &spec.headers {
            let header = HeaderName::from_bytes(name.as_bytes())
                .map_err(|_| Error::InvalidHeader((*name).to_owned()))?;
            let value = HeaderValue::from_str(value)
                .map_err(|_| Error::InvalidHeader((*name).to_owned()))?;
            headers.insert(header, value);
        }
        Ok(headers)
    }
}

/// Reads an answer: the value of a 2xx answer, [`Error::NotModified`] for 304, [`Error::Api`] for problem details
/// and [`Error::Status`] for any other error answer.
pub(crate) fn decode<T: DeserializeOwned>(
    operation: &'static str,
    status: StatusCode,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Response<T>> {
    let meta = ResponseMeta::from_headers(status, headers);
    if status == StatusCode::NOT_MODIFIED {
        return Err(Error::NotModified {
            meta: Box::new(meta),
        });
    }
    if status.is_success() {
        return match serde_json::from_slice(body) {
            Ok(value) => Ok(Response { value, meta }),
            Err(source) => Err(Error::Decode {
                operation,
                source,
                body: String::from_utf8_lossy(body).into_owned(),
            }),
        };
    }
    let retry_after = headers
        .get(RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .map(Duration::from_secs);
    match serde_json::from_slice::<Problem>(body) {
        Ok(problem) => Err(Error::Api {
            status,
            problem: Box::new(problem),
            retry_after,
            meta: Box::new(meta),
        }),
        Err(_) => Err(Error::Status {
            status,
            body: String::from_utf8_lossy(body).into_owned(),
            retry_after,
            meta: Box::new(meta),
        }),
    }
}
