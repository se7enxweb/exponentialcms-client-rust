//! The asynchronous client against a mock installation (wiremock).

use exponentialcms_client::models::{BookmarksAddRequest, Image, Order, ProblemCode, Sort};
use exponentialcms_client::{Client, Error, SCHEMA_HASH};
use wiremock::matchers::{
    body_json, header, header_exists, method, path, query_param, query_param_is_missing,
};
use wiremock::{Mock, MockServer, ResponseTemplate};

const VERSION: &str = include_str!("fixtures/version.json");
const CONTENT: &str = include_str!("fixtures/content.json");
const PAGE: &str = include_str!("fixtures/page.json");

fn json(body: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body, "application/json")
}

fn problem(status: u16, code: &str, title: &str) -> ResponseTemplate {
    let body = format!(
        r#"{{"type":"urn:exponential:problem:{code}","title":"{title}","status":{status},"detail":null,"code":"{code}","requestId":"req-1"}}"#
    );
    ResponseTemplate::new(status).set_body_raw(body, "application/problem+json")
}

fn client(server: &MockServer) -> Client {
    Client::new(format!("{}/api/content/v1", server.uri())).unwrap()
}

#[tokio::test]
async fn reads_the_version_and_the_headers_of_the_answer() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/version"))
        .and(query_param_is_missing("lang"))
        .respond_with(
            json(VERSION)
                .insert_header("ETag", "\"v1\"")
                .insert_header("X-Exponential-Schema", "89e87004e090")
                .insert_header("X-Exponential-Cache-Tags", "exp-schema, c57 l59")
                .insert_header("X-Request-Id", "req-7")
                .insert_header("X-RateLimit-Remaining", "99"),
        )
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder(format!("{}/api/content/v1", server.uri()))
        .language("eng-GB")
        .build()
        .unwrap();
    let answer = client.get_version().send_with_meta().await.unwrap();

    assert_eq!(answer.value.api, 1);
    assert_eq!(answer.value.schema_hash, "89e87004e090");
    assert!(answer.value.graphql.enabled);
    assert_eq!(answer.meta.status.as_u16(), 200);
    assert_eq!(answer.meta.etag.as_deref(), Some("\"v1\""));
    assert_eq!(answer.meta.schema_hash.as_deref(), Some("89e87004e090"));
    assert_eq!(answer.meta.cache_tags, ["exp-schema", "c57", "l59"]);
    assert_eq!(answer.meta.request_id.as_deref(), Some("req-7"));
    assert_eq!(answer.meta.rate_limit_remaining, Some(99));
    assert_eq!(answer.meta.schema_matches(), Some(false));
    assert_eq!(SCHEMA_HASH.len(), 12);
}

#[tokio::test]
async fn lists_children_with_the_parameters_and_the_client_defaults() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/locations/2/children"))
        .and(query_param("lang", "ger-DE"))
        .and(query_param("imageAliases", "original,large"))
        .and(query_param("limit", "2"))
        .and(query_param("sort", "NAME"))
        .and(query_param("order", "DESC"))
        .and(query_param("class", "article,folder"))
        .and(query_param("depth", "2"))
        .and(query_param_is_missing("offset"))
        .and(header("authorization", "Bearer expk_test"))
        .respond_with(json(PAGE))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder(format!("{}/api/content/v1/", server.uri()))
        .language("ger-DE")
        .image_aliases("original,large")
        .api_key("expk_test")
        .build()
        .unwrap();
    let page = client
        .list_children(2)
        .limit(2)
        .sort(Sort::Name)
        .order(Order::Desc)
        .class("article,folder")
        .depth(2)
        .await
        .unwrap();

    assert_eq!(page.total, 42);
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.next_cursor.as_deref(), Some("ZXhwOjk="));
    assert!(page.links.prev.is_none());
    let first = &page.items[0];
    assert_eq!(first.class_identifier, "article");
    assert_eq!(
        first.published.as_deref(),
        Some("2026-12-04T10:00:00+00:00")
    );
    assert_eq!(
        first.location.as_ref().map(|location| location.id),
        Some(59)
    );
    let image: Image = first.field("image").unwrap().unwrap();
    assert_eq!(image.width, Some(800));
    assert_eq!(image.variations[0].alias, "large");
    assert_eq!(
        image.focal_point.map(|point| (point.x, point.y)),
        Some((50, 40))
    );
    assert!(first.field::<Image>("empty").unwrap().is_none());
    assert!(first.field::<Image>("title").is_err());
}

#[tokio::test]
async fn a_request_language_replaces_the_client_language() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/content/57"))
        .and(query_param("lang", "eng-GB"))
        .respond_with(json(CONTENT))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder(format!("{}/api/content/v1", server.uri()))
        .language("ger-DE")
        .build()
        .unwrap();
    let content = client.get_content(57).lang("eng-GB").await.unwrap();
    assert_eq!(content.name, "Hello");

    let requests = server.received_requests().await.unwrap();
    let languages = requests[0]
        .url
        .query_pairs()
        .filter(|(name, _)| name == "lang")
        .count();
    assert_eq!(languages, 1);
}

#[tokio::test]
async fn path_parameters_are_percent_encoded() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(json(CONTENT))
        .mount(&server)
        .await;

    let client = client(&server);
    client.get_content_by_remote_id("a b/c").await.unwrap();
    let _ = client.get_class("article").await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        requests[0].url.path(),
        "/api/content/v1/content/remote/a%20b%2Fc"
    );
    assert_eq!(requests[1].url.path(), "/api/content/v1/classes/article");
}

#[tokio::test]
async fn resolves_a_path_and_searches() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/resolve"))
        .and(query_param("urlAlias", "/about/company"))
        .and(query_param("path", "/about/company"))
        .respond_with(json(CONTENT))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/search"))
        .and(query_param("q", "hello world"))
        .and(query_param("parentLocationId", "2"))
        .and(query_param("cursor", "ZXhwOjk="))
        .respond_with(json(PAGE))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server);
    let content = client.resolve("/about/company").await.unwrap();
    assert_eq!(content.id, 57);
    let page = client
        .search("hello world")
        .parent_location_id(2)
        .cursor("ZXhwOjk=")
        .await
        .unwrap();
    assert_eq!(page.items[1].name, "Second");
}

#[tokio::test]
async fn reads_the_contract_document() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/openapi.json"))
        .respond_with(json(r#"{"openapi":"3.1.0","paths":{}}"#))
        .mount(&server)
        .await;

    let document = client(&server).get_open_api_document().await.unwrap();
    assert_eq!(document["openapi"], "3.1.0");
}

#[tokio::test]
async fn an_error_answer_gives_its_problem_details() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/content/999"))
        .respond_with(problem(404, "not_found", "Not found"))
        .mount(&server)
        .await;

    let error = client(&server).get_content(999).await.unwrap_err();
    assert!(error.is_not_found());
    assert_eq!(error.code(), Some(ProblemCode::NotFound));
    assert_eq!(
        error.problem().unwrap().request_id.as_deref(),
        Some("req-1")
    );
    assert_eq!(error.to_string(), "404 Not Found: Not found (not_found)");
    match error {
        Error::Api { status, .. } => assert_eq!(status.as_u16(), 404),
        other => panic!("not an API error: {other:?}"),
    }
}

#[tokio::test]
async fn a_rate_limited_answer_says_when_to_retry() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            problem(429, "rate_limited", "Too many requests").insert_header("Retry-After", "30"),
        )
        .mount(&server)
        .await;

    let error = client(&server).list_classes().await.unwrap_err();
    assert!(error.is_rate_limited());
    assert_eq!(error.code(), Some(ProblemCode::RateLimited));
    assert_eq!(
        error.retry_after(),
        Some(std::time::Duration::from_secs(30))
    );
}

#[tokio::test]
async fn an_unknown_problem_code_is_read() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(problem(400, "something_new", "Bad"))
        .mount(&server)
        .await;

    let error = client(&server).get_version().await.unwrap_err();
    assert_eq!(error.code(), Some(ProblemCode::Unknown));
}

#[tokio::test]
async fn an_error_that_is_not_problem_details_keeps_its_body() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(502).set_body_raw("<h1>Bad gateway</h1>", "text/html"))
        .mount(&server)
        .await;

    let error = client(&server).get_version().await.unwrap_err();
    assert_eq!(error.status().map(|status| status.as_u16()), Some(502));
    match error {
        Error::Status { body, .. } => assert!(body.contains("Bad gateway")),
        other => panic!("not a status error: {other:?}"),
    }
}

#[tokio::test]
async fn a_current_etag_is_not_modified() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/content/57"))
        .and(header("if-none-match", "\"v1\""))
        .respond_with(ResponseTemplate::new(304).insert_header("ETag", "\"v1\""))
        .expect(1)
        .mount(&server)
        .await;

    let error = client(&server)
        .get_content(57)
        .if_none_match("\"v1\"")
        .await
        .unwrap_err();
    assert!(error.is_not_modified());
    assert_eq!(
        error.meta().and_then(|meta| meta.etag.as_deref()),
        Some("\"v1\"")
    );
}

#[tokio::test]
async fn an_answer_that_does_not_follow_the_contract_is_a_decode_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(json(r#"{"api":"one"}"#))
        .mount(&server)
        .await;

    match client(&server).get_version().await {
        Err(Error::Decode {
            operation, body, ..
        }) => {
            assert_eq!(operation, "getVersion");
            assert!(body.contains("one"));
        }
        other => panic!("not a decode error: {other:?}"),
    }
}

#[test]
fn the_base_url_must_be_an_http_address() {
    for url in [
        "not a url",
        "ftp://www.example.com/api",
        "mailto:info@example.com",
    ] {
        assert!(
            matches!(Client::new(url), Err(Error::InvalidBaseUrl(_))),
            "{url}"
        );
    }
}

#[test]
fn debug_output_hides_the_token() {
    let builder = Client::builder("https://www.example.com/api/content/v1").api_key("expk_secret");
    assert!(!format!("{builder:?}").contains("expk_secret"));
    let client = builder.build().unwrap();
    assert!(!format!("{client:?}").contains("expk_secret"));
}

#[tokio::test]
async fn posts_a_json_body() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/content/v1/bookmarks/bookmarks"))
        .and(header("Content-Type", "application/json"))
        .and(body_json(serde_json::json!({"nodeId": 59})))
        .respond_with(json(
            r#"{"id":5,"kind":"node","nodeId":59,"name":"About us","folderId":0,"readable":true,"url":"/About-us"}"#,
        ))
        .expect(1)
        .mount(&server)
        .await;

    let body = BookmarksAddRequest {
        node_id: 59,
        ..Default::default()
    };
    let bookmark = client(&server).bookmarks_add(body).await.unwrap();
    assert_eq!(bookmark.id, 5);
    assert_eq!(bookmark.node_id, Some(59));
}

#[tokio::test]
async fn a_refused_delete_is_a_problem() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/api/content/v1/account/api-keys/7"))
        .respond_with(problem(403, "forbidden", "Forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    match client(&server).account_api_keys_revoke(7).await {
        Err(Error::Api {
            status, problem, ..
        }) => {
            assert_eq!(status.as_u16(), 403);
            assert_eq!(problem.request_id.as_deref(), Some("req-1"));
        }
        other => panic!("not an API error: {other:?}"),
    }
}

#[tokio::test]
async fn sends_if_none_match_and_reads_not_modified() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/content/v1/content/57"))
        .and(header_exists("If-None-Match"))
        .respond_with(ResponseTemplate::new(304).insert_header("ETag", "\"c57\""))
        .expect(1)
        .mount(&server)
        .await;

    match client(&server)
        .get_content(57)
        .if_none_match("\"c57\"")
        .await
    {
        Err(Error::NotModified { meta }) => assert_eq!(meta.etag.as_deref(), Some("\"c57\"")),
        other => panic!("not 304: {other:?}"),
    }
}
