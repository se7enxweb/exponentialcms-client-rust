# exponentialcms-client (Rust)

The Rust client of the [Exponential](https://github.com/se7enxweb/exponential) content REST API
(`/api/content/v1`), generated from the kernel's headless contract: the OpenAPI 3.1 document every installation serves
at `/api/openapi.json` and the kernel keeps as `share/api/exponential-core.openapi.json` (copied to `schema/`, with
its source commit and schema hash in `schema/SOURCE.json`).

Asynchronous on [reqwest](https://docs.rs/reqwest) and Tokio, with a blocking client behind a feature; serde types for
every schema; typed errors with the RFC 9457 problem details of the API; rustls by default.

Nothing in `src/models.rs` and `src/requests.rs` is written by hand: `scripts/generate.sh` generates them from the
contract, and CI fails when the committed code differs from what the contract generates. The Contract workflow takes
the kernel's current contract every day, validates it as OpenAPI 3.1, regenerates the client and opens a pull request.

## Install

```toml
[dependencies]
exponentialcms-client = "0.0.2"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
```

or `cargo add exponentialcms-client`. The crate needs Rust 1.85 or later.

| Feature | |
|---|---|
| `client` (default) | the HTTP client on reqwest; without it (`default-features = false`) the crate is the value types of the contract (`models`, `SCHEMA_HASH`, `field()`), for any target, `wasm32-wasip2` included |
| `rustls` (default) | TLS with rustls |
| `native-tls` | TLS with the platform's library (OpenSSL, Secure Transport, SChannel) |
| `blocking` | `blocking::Client`: the same operations without an async runtime |

## Use

```rust,no_run
use exponentialcms_client::models::{Image, Sort};
use exponentialcms_client::Client;

#[tokio::main]
async fn main() -> Result<(), exponentialcms_client::Error> {
    let client = Client::builder("https://www.example.com/api/content/v1")
        .language("eng-GB")
        .api_key(std::env::var("EXPONENTIAL_API_KEY").unwrap_or_default())
        .build()?;

    let page = client.list_children(2).limit(10).sort(Sort::Published).await?;
    for item in &page.items {
        println!("{} {} ({})", item.id, item.name, item.class_identifier);
        if let Ok(Some(image)) = item.field::<Image>("image") {
            println!("  image {:?}", image.url);
        }
    }

    match client.get_content(57).await {
        Ok(content) => println!("{}", content.name),
        Err(error) if error.is_not_found() => println!("not there, or not readable"),
        Err(error) => return Err(error),
    }
    Ok(())
}
```

- Every operation of the contract is a method of `Client` that gives a request builder: the optional parameters are
  chained calls (`limit`, `cursor`, `sort`, `lang`, `image_aliases`, `if_none_match` ...), and `.await` sends it.
  `send_with_meta()` gives the value with the headers: `ETag`, `X-Exponential-Schema`, `X-Exponential-Cache-Tags`,
  `X-Request-Id`, `X-RateLimit-Remaining`.
- The builder sets the base URL, the language and image aliases every request reads unless it sets its own, the
  bearer token (a personal API key `expk_...` or an OAuth2 access token; without one the requests run as the
  anonymous user), the user agent, the timeout (30 seconds) or a reqwest client of your own.
- An error answer is `Error::Api` with its problem details (`code`, `title`, `detail`, `requestId`) and
  `Retry-After`; 304 to `if_none_match()` is `Error::NotModified`. `is_not_found()`, `is_rate_limited()`,
  `retry_after()` answer the usual questions.
- The fields of a content are JSON values keyed by the attribute identifier; `field::<T>()` reads one as a value
  type of the contract (`Image`, `RichText`, `Price`, `Vec<ContentReference>` ...) or any serde type.
- With the `blocking` feature, `exponentialcms_client::blocking::Client` has the same builder and operations, sent
  with `send()`. It must not be used inside an async runtime.

The example lists the content below a location, page by page:

```sh
cargo run --example children -- https://www.example.com/api/content/v1 2 eng-GB
```

Every answer carries the server's schema hash (`X-Exponential-Schema`); `ResponseMeta::schema_matches()` compares it
with `SCHEMA_HASH`, the hash this client was generated from, to know when the client should be regenerated.

The documentation is on [docs.rs](https://docs.rs/exponentialcms-client).

## Your own classes

This client covers the kernel's core contract: the operations and value types every installation has. A class's
content comes as `Content` with its fields as JSON values. For typed structs of your site's own classes, point the
generator at its document: `scripts/generate.sh` with `schema/exponential-core.openapi.json` replaced by
`https://www.example.com/api/openapi.json`.

## Other clients

The same contract, generated for other platforms. The contract itself is described in the
[headless guides](https://github.com/se7enxweb/exponential/tree/main/doc/eng-us/headless) and on
[eZpedia](https://ezpedia.exponential.earth/en/exp/headless).

- **TypeScript**: typed client for browsers, Node.js and edge runtimes. `npm install @exponentialcms/client-typescript` from [npm](https://www.npmjs.com/package/@exponentialcms/client-typescript), source [exponentialcms-client-typescript](https://github.com/se7enxweb/exponentialcms-client-typescript).
- **Dart and Flutter**: client for Dart and Flutter apps on every Flutter platform. `dart pub add exponentialcms_client` from [pub.dev](https://pub.dev/packages/exponentialcms_client), source [exponentialcms-client-dart](https://github.com/se7enxweb/exponentialcms-client-dart).
- **PHP**: client for PHP applications. `composer require se7enxweb/exponentialcms-client-php` from [Packagist](https://packagist.org/packages/se7enxweb/exponentialcms-client-php), source [exponentialcms-client-php](https://github.com/se7enxweb/exponentialcms-client-php).
- **Python**: client for Python, also from PyQt and PyGObject applications. `pip install exponentialcms-client` from [PyPI](https://pypi.org/project/exponentialcms-client/), source [exponentialcms-client-python](https://github.com/se7enxweb/exponentialcms-client-python).
- **Swift and Objective-C**: Swift package for Linux and Apple platforms, with an Objective-C bridge and SwiftUI examples. `.package(url: "https://github.com/se7enxweb/exponentialcms-client-swift.git", from: "0.0.2")` from [Swift Package Index](https://swiftpackageindex.com/se7enxweb/exponentialcms-client-swift), source [exponentialcms-client-swift](https://github.com/se7enxweb/exponentialcms-client-swift).
- **.NET (C#)**: client for .NET 8 and .NET Standard 2.0 (.NET Framework 4.6.2+, Unity, MAUI). `dotnet add package ExponentialCMS.Client` from [NuGet](https://www.nuget.org/packages/ExponentialCMS.Client), source [exponentialcms-client-dotnet](https://github.com/se7enxweb/exponentialcms-client-dotnet).
- **PowerShell**: module on the .NET client for Windows PowerShell 5.1 and PowerShell 7. `Install-Module ExponentialCMS` from [PowerShell Gallery](https://www.powershellgallery.com/packages/ExponentialCMS), source [exponentialcms-powershell](https://github.com/se7enxweb/exponentialcms-powershell).
- **Rust** (this repo): async client on reqwest and Tokio, with an optional blocking feature ([docs.rs](https://docs.rs/exponentialcms-client/0.0.1/exponentialcms_client/)). `cargo add exponentialcms-client` from [crates.io](https://crates.io/crates/exponentialcms-client), source [exponentialcms-client-rust](https://github.com/se7enxweb/exponentialcms-client-rust).
- **Go**: client on the standard library's net/http. `go get github.com/se7enxweb/exponentialcms-client-go@v0.0.1` from [pkg.go.dev](https://pkg.go.dev/github.com/se7enxweb/exponentialcms-client-go), source [exponentialcms-client-go](https://github.com/se7enxweb/exponentialcms-client-go).
- **Kotlin and Java**: client for Android (API 24+) and the JVM (11+). `implementation("earth.exponential:exponentialcms-client:0.0.1")` from [Maven Central](https://central.sonatype.com/artifact/earth.exponential/exponentialcms-client), source [exponentialcms-client-kotlin](https://github.com/se7enxweb/exponentialcms-client-kotlin).
- **Ruby**: client for Ruby 3.1+ on Faraday 2. `gem install exponentialcms-client` from [RubyGems](https://rubygems.org/gems/exponentialcms-client), source [exponentialcms-client-ruby](https://github.com/se7enxweb/exponentialcms-client-ruby).
- **C++/Qt**: library for KDE and other Qt 5 and Qt 6 applications, built with CMake. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-qt/releases), source [exponentialcms-client-qt](https://github.com/se7enxweb/exponentialcms-client-qt).
- **Vala/GObject**: library for GNOME applications, built with Meson. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-vala/releases), source [exponentialcms-client-vala](https://github.com/se7enxweb/exponentialcms-client-vala).
- **Haiku**: native C++ on the Network Kit, with a HaikuPorts recipe. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-haiku/releases), source [exponentialcms-client-haiku](https://github.com/se7enxweb/exponentialcms-client-haiku).
- **Amiga**: C89 library for AmigaOS 3.x with HTTPS through AmiSSL, also AmigaOS 4.x and MorphOS, as LHA archives. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-amiga/releases), source [exponentialcms-client-amiga](https://github.com/se7enxweb/exponentialcms-client-amiga).
- **C++/WinRT**: header-only client for Windows 10 1809+ desktop and packaged apps, with a vcpkg port. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-cppwinrt/releases), source [exponentialcms-client-cppwinrt](https://github.com/se7enxweb/exponentialcms-client-cppwinrt).
- **C for Windows**: WinHTTP client from Windows 7 SP1 to 11, with a legacy build for Windows 2000 to Vista. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-win32/releases), source [exponentialcms-client-win32](https://github.com/se7enxweb/exponentialcms-client-win32).
- **C for DOS**: client for 32-bit DOS with DJGPP and Watt-32, TLS through Mbed TLS. From [GitHub releases](https://github.com/se7enxweb/exponentialcms-client-dos/releases), source [exponentialcms-client-dos](https://github.com/se7enxweb/exponentialcms-client-dos).
- **Flutter example**: a reader app built on the Dart client, source [exponentialcms-example-flutter](https://github.com/se7enxweb/exponentialcms-example-flutter).

## Versions

The first version is 0.0.1 (`version` in `Cargo.toml`). A version is a tag `v<version>` on `main`; a published
version is never changed or replaced. The supported Rust (`rust-version`, 1.85) only moves up in a new version.

## Licensing

MIT OR LGPL-2.1-or-later OR GPL-2.0-or-later, at your choice. See [LICENSING.md](LICENSING.md).
