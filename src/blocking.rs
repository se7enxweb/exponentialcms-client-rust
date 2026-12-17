//! The blocking client: the same operations without an async runtime (the `blocking` feature).
//!
//! It must not be used inside an async runtime (reqwest's blocking client panics there); use
//! [`crate::Client`] in async code.
//!
//! ```no_run
//! # fn run() -> exponentialcms_client::Result<()> {
//! let client = exponentialcms_client::blocking::Client::builder("https://www.example.com/api/content/v1")
//!     .language("eng-GB")
//!     .build()?;
//! let page = client.list_children(2).limit(10).send()?;
//! println!("{} items", page.total);
//! # Ok(())
//! # }
//! ```

use std::sync::Arc;
use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::shared::{decode, method, Config, RequestSpec, Settings};
use crate::{Response, Result};

/// The blocking client of an installation's content REST API. Cheap to clone.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::blocking::Client,
    config: Arc<Config>,
}

impl Client {
    /// A client of the API at `base_url` (`https://www.example.com/api/content/v1`) with the defaults.
    pub fn new(base_url: impl Into<String>) -> Result<Self> {
        Self::builder(base_url).build()
    }

    /// A builder for a client of the API at `base_url`.
    pub fn builder(base_url: impl Into<String>) -> ClientBuilder {
        ClientBuilder {
            settings: Settings::new(base_url.into()),
            http: None,
        }
    }

    pub(crate) fn execute<T: DeserializeOwned>(&self, spec: RequestSpec) -> Result<Response<T>> {
        let url = self.config.url(&spec)?;
        let headers = self.config.headers(&spec)?;
        let mut request = self.http.request(method(&spec), url).headers(headers);
        if let Some(body) = spec.body {
            request = request.body(body);
        }
        let answer = request.send()?;
        let status = answer.status();
        let answer_headers = answer.headers().clone();
        let body = answer.bytes()?;
        decode(spec.operation, status, &answer_headers, &body)
    }

    /// The content at a URL alias of the site (`GET /resolve`), e.g. `/About-us`. The alias is sent as
    /// `urlAlias` and as the deprecated `path`: a kernel before the 6.0.15 contract knows only `path`, a
    /// current one takes `urlAlias` when both are sent. The builder takes the other parameters of
    /// [`ResolvePath`](crate::requests::ResolvePath).
    pub fn resolve(&self, url_alias: impl Into<String>) -> crate::requests::ResolvePath<'_, Self> {
        let url_alias = url_alias.into();
        self.resolve_path()
            .url_alias(url_alias.clone())
            .path(url_alias)
    }
}

/// Builds a blocking [`Client`]; the same settings as [`crate::ClientBuilder`].
#[derive(Debug, Clone)]
#[must_use = "a builder does nothing until build() is called"]
pub struct ClientBuilder {
    settings: Settings,
    http: Option<reqwest::blocking::Client>,
}

impl ClientBuilder {
    /// The translation every content operation reads (`lang`) unless a request sets its own.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.settings.language = Some(language.into());
        self
    }

    /// The image aliases every image field lists (`imageAliases`) unless a request sets its own.
    pub fn image_aliases(mut self, aliases: impl Into<String>) -> Self {
        self.settings.image_aliases = Some(aliases.into());
        self
    }

    /// A bearer token: an OAuth2 access token or a personal API key. An empty token sends none.
    pub fn bearer_token(mut self, token: impl Into<String>) -> Self {
        let token = token.into();
        self.settings.token = Some(token).filter(|token| !token.trim().is_empty());
        self
    }

    /// A personal API key (`expk_...`): the same as [`ClientBuilder::bearer_token`].
    pub fn api_key(self, key: impl Into<String>) -> Self {
        self.bearer_token(key)
    }

    /// The `User-Agent` of every request (default [`crate::USER_AGENT`]).
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.settings.user_agent = Some(user_agent.into());
        self
    }

    /// The timeout of a request (default 30 seconds); not used with [`ClientBuilder::http_client`].
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.settings.timeout = timeout;
        self
    }

    /// The reqwest blocking client to send the requests with.
    pub fn http_client(mut self, http: reqwest::blocking::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// The client; an error when the base URL is not an http or https address or a header value is not valid.
    pub fn build(self) -> Result<Client> {
        let config = self.settings.config()?;
        let http = match self.http {
            Some(http) => http,
            None => reqwest::blocking::Client::builder()
                .timeout(self.settings.timeout)
                .build()?,
        };
        Ok(Client {
            http,
            config: Arc::new(config),
        })
    }
}
