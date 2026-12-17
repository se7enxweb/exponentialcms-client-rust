# Changelog

## 0.0.3

- Updated: The client is generated from the kernel's extended contract `share/api/exponential-extended.openapi.json`
  (schema `50720e4973cc`, published by se7enxweb/exponential since `d867300022`), every kernel feature set, instead of the core document (schema
  `da5fb4df49c5`). The scripts take `CONTRACT=core|extended`; this client defaults to extended.
- Added: The operations of the editorial, media and access feature sets (drafts, versions, diff, locks, locations,
  translations, approval, scheduling, preview tokens, uploads, image aliases and focal points, access checks) and every
  other kernel feature set of the extended contract.
- Updated: `GET /resolve` takes `urlAlias`; `path` is deprecated and still accepted.
- Updated: `Content` is one object schema instead of an `allOf`, every cacheable GET takes `If-None-Match`, and eztags
  fields carry `<field>_tags`.
- Added: Every operation of the contract, not only the GET ones: POST, PUT, PATCH and DELETE request builders, with
  the JSON request body as a typed argument (`client.bookmarks_add(BookmarksAddRequest { node_id: 59, .. })`).
  `scripts/generate.py` also learned list query parameters (comma separated), maps of typed values, values of several
  types and schemas without a type (kept as `serde_json::Value`), and ignores the validation keywords the server
  checks.
- Added: `Client::resolve(alias)` sends the alias as `urlAlias` and as the deprecated `path`, so it reads the same
  content from kernels before the 6.0.15 contract and current ones. `resolve_path()` takes both as setters.
- Added: Tests of a POST with a JSON body, a refused DELETE (RFC 9457 problem), and `If-None-Match` with a 304 answer.

## 0.0.2

- Added: The default feature `client`, which holds the HTTP client on reqwest. With `default-features = false` the
  crate is the value types of the contract (`models`, `SCHEMA_HASH`, `ContentBase::field`) without reqwest, and
  builds for `wasm32-wasip2` and any other target, for a transport of your own (the WebAssembly component
  exponentialcms-client-wasm uses wasi-http). Nothing changes with the default features; `rustls`, `native-tls` and
  `blocking` turn `client` on.
- Added: CI builds the crate without default features for `wasm32-wasip2` and checks it with clippy.

## 0.0.1

- Added: The Rust client of the content REST API `/api/content/v1`, generated from the kernel's core contract
  (OpenAPI 3.1, schema da5fb4df49c5): serde types for every schema and a request builder for every operation.
- Added: An asynchronous client on reqwest and Tokio with a builder (base URL, language, image aliases, bearer token
  or API key, user agent, timeout), and a blocking client behind the `blocking` feature; rustls by default,
  `native-tls` as a feature.
- Added: Typed errors with the RFC 9457 problem details of the API, `Retry-After` and 304 for `If-None-Match`; the
  headers of an answer (ETag, schema hash, cache tags, request id) with `send_with_meta()`.
- Added: The example `children`, which lists the content below a location page by page.
- Added: CI validates the contract, checks that the generated client is current, runs rustfmt, clippy, the docs and
  the tests on Linux, Windows and macOS and checks Rust 1.85; the Contract workflow regenerates the client from the
  kernel's current contract and opens a pull request.
