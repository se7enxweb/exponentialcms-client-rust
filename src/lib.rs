//! The Rust client of the [Exponential](https://github.com/se7enxweb/exponential) content REST API
//! (`/api/content/v1`), generated from the kernel's headless contract (OpenAPI 3.1).
//!
//! The types in [`models`] and the request builders in [`requests`] are generated from the contract; the client
//! around them is asynchronous, on [reqwest](https://docs.rs/reqwest) and any Tokio runtime. With the `blocking`
//! feature, [`blocking::Client`] offers the same operations without a runtime.
//!
//! # Example
//!
//! ```no_run
//! use exponentialcms_client::Client;
//! use exponentialcms_client::models::Image;
//!
//! # async fn run() -> Result<(), exponentialcms_client::Error> {
//! let client = Client::builder("https://www.example.com/api/content/v1")
//!     .language("eng-GB")
//!     .api_key("expk_...")
//!     .build()?;
//!
//! let page = client.list_children(2).limit(10).await?;
//! for item in &page.items {
//!     println!("{} {} ({})", item.id, item.name, item.class_identifier);
//!     if let Ok(Some(image)) = item.field::<Image>("image") {
//!         println!("  image {:?}", image.url);
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! # Errors
//!
//! Every operation gives a [`Result`]. An error answer of the installation is [`Error::Api`] with its RFC 9457
//! problem details ([`models::Problem`]: `code`, `title`, `detail`, `requestId`) and `Retry-After`; an answer to
//! `If-None-Match` whose ETag is current is [`Error::NotModified`].
//!
//! ```no_run
//! # async fn run(client: exponentialcms_client::Client) {
//! match client.get_content(57).await {
//!     Ok(content) => println!("{}", content.name),
//!     Err(error) if error.is_not_found() => println!("not there, or not readable"),
//!     Err(error) => eprintln!("{error}"),
//! }
//! # }
//! ```
//!
//! # The contract
//!
//! Every answer carries the schema hash of the installation (`X-Exponential-Schema`, in
//! [`ResponseMeta::schema_hash`] of `send_with_meta()`); [`SCHEMA_HASH`] is the one this client was generated from.
//! The client covers the core contract every installation has; the content of a class comes as [`models::Content`]
//! and its fields as JSON values, read with [`models::ContentBase::field`].
//!
//! # Features
//!
//! - `rustls` (default): TLS with rustls.
//! - `native-tls`: TLS with the platform's library (OpenSSL, Secure Transport, SChannel).
//! - `blocking`: [`blocking::Client`].
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod client;
mod content;
mod error;
mod response;
mod shared;

#[cfg(feature = "blocking")]
#[cfg_attr(docsrs, doc(cfg(feature = "blocking")))]
pub mod blocking;

#[rustfmt::skip]
pub mod models;
#[rustfmt::skip]
pub mod requests;

pub use client::{Client, ClientBuilder};
pub use error::{Error, Result};
pub use models::SCHEMA_HASH;
pub use response::{Response, ResponseMeta};

/// The user agent the client sends unless it is given another.
pub const USER_AGENT: &str = concat!("exponentialcms-client-rust/", env!("CARGO_PKG_VERSION"));
