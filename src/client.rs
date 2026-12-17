use std::sync::Arc;
use std::time::Duration;

use serde::de::DeserializeOwned;

use crate::shared::{decode, method, Config, RequestSpec, Settings};
use crate::{Response, Result};

/// The asynchronous client of an installation's content REST API.
///
/// Cheap to clone: the clones share the connection pool. Make one with [`Client::builder`] (or [`Client::new`])
/// and call the operations on it: each gives a request builder of [`crate::requests`] that is sent with `.await`.
///
/// ```no_run
/// # async fn run() -> exponentialcms_client::Result<()> {
/// let client = exponentialcms_client::Client::new("https://www.example.com/api/content/v1")?;
/// let version = client.get_version().await?;
/// println!("kernel {}, schema {}", version.kernel, version.schema_hash);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    config: Arc<Config>,
}

impl Client {
    /// A client of the API at `base_url` (`https://www.example.com/api/content/v1`) with the defaults: anonymous,
    /// the siteaccess languages, a timeout of 30 seconds.
    pub fn new(base_url: impl Into<String>) -> Result<Self> {
        Self::builder(base_url).build()
    }

    /// A builder for a client of the API at `base_url` (`https://www.example.com/api/content/v1`).
    pub fn builder(base_url: impl Into<String>) -> ClientBuilder {
        ClientBuilder {
            settings: Settings::new(base_url.into()),
            http: None,
        }
    }

    pub(crate) async fn execute<T: DeserializeOwned>(
        &self,
        spec: RequestSpec,
    ) -> Result<Response<T>> {
        let url = self.config.url(&spec)?;
        let headers = self.config.headers(&spec)?;
        let mut request = self.http.request(method(&spec), url).headers(headers);
        if let Some(body) = spec.body {
            request = request.body(body);
        }
        let answer = request.send().await?;
        let status = answer.status();
        let answer_headers = answer.headers().clone();
        let body = answer.bytes().await?;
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

/// Builds a [`Client`]: the base URL, the language, the credentials and the HTTP settings.
///
/// ```no_run
/// # fn run() -> exponentialcms_client::Result<()> {
/// let client = exponentialcms_client::Client::builder("https://www.example.com/api/content/v1")
///     .language("ger-DE")
///     .image_aliases("original,large")
///     .api_key(std::env::var("EXPONENTIAL_API_KEY").unwrap_or_default())
///     .timeout(std::time::Duration::from_secs(10))
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
#[must_use = "a builder does nothing until build() is called"]
pub struct ClientBuilder {
    settings: Settings,
    http: Option<reqwest::Client>,
}

impl ClientBuilder {
    /// The translation every content operation reads (`lang`, `eng-GB`) unless a request sets its own; default:
    /// the siteaccess languages in order.
    pub fn language(mut self, language: impl Into<String>) -> Self {
        self.settings.language = Some(language.into());
        self
    }

    /// The image aliases every image field lists (`imageAliases`, comma separated) unless a request sets its own.
    pub fn image_aliases(mut self, aliases: impl Into<String>) -> Self {
        self.settings.image_aliases = Some(aliases.into());
        self
    }

    /// A bearer token: an OAuth2 access token or a personal API key, sent as `Authorization: Bearer <token>`.
    /// Without one the requests run as the anonymous user. An empty token sends none.
    pub fn bearer_token(mut self, token: impl Into<String>) -> Self {
        let token = token.into();
        self.settings.token = Some(token).filter(|token| !token.trim().is_empty());
        self
    }

    /// A personal API key (`expk_...`) with the scope `read` or `graphql:read`: the same as
    /// [`ClientBuilder::bearer_token`].
    pub fn api_key(self, key: impl Into<String>) -> Self {
        self.bearer_token(key)
    }

    /// The `User-Agent` of every request (default [`crate::USER_AGENT`]).
    pub fn user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.settings.user_agent = Some(user_agent.into());
        self
    }

    /// The timeout of a request, from connecting to the end of the answer (default 30 seconds). Not used with
    /// [`ClientBuilder::http_client`], whose own settings apply.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.settings.timeout = timeout;
        self
    }

    /// The reqwest client to send the requests with, for proxies, certificates or middleware of your own.
    pub fn http_client(mut self, http: reqwest::Client) -> Self {
        self.http = Some(http);
        self
    }

    /// The client; an error when the base URL is not an http or https address or a header value is not valid.
    pub fn build(self) -> Result<Client> {
        let config = self.settings.config()?;
        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder()
                .timeout(self.settings.timeout)
                .build()?,
        };
        Ok(Client {
            http,
            config: Arc::new(config),
        })
    }
}
