//! The blocking client against a one-request stand-in installation on a plain TCP socket.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use exponentialcms_client::blocking::Client;
use exponentialcms_client::models::ProblemCode;

const PAGE: &str = include_str!("fixtures/page.json");

/// Answers one request with `status` and `body`; gives the base URL and the request's lines.
fn serve(
    status: &'static str,
    content_type: &'static str,
    body: &'static str,
) -> (String, mpsc::Receiver<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 {
                break;
            }
            let line = line.trim_end().to_owned();
            if line.is_empty() {
                break;
            }
            lines.push(line);
        }
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nX-Exponential-Schema: {}\r\nConnection: close\r\n\r\n{body}",
            body.len(),
            exponentialcms_client::SCHEMA_HASH
        )
        .unwrap();
        stream.flush().unwrap();
        sender.send(lines).unwrap();
    });
    (format!("http://{address}/api/content/v1"), receiver)
}

#[test]
fn lists_children_without_a_runtime() {
    let (base, request) = serve("200 OK", "application/json", PAGE);
    let client = Client::builder(base)
        .language("eng-GB")
        .bearer_token("expk_test")
        .build()
        .unwrap();

    let answer = client.list_children(2).limit(5).send_with_meta().unwrap();
    assert_eq!(answer.value.total, 42);
    assert_eq!(answer.meta.schema_matches(), Some(true));

    let lines = request.recv().unwrap();
    assert_eq!(
        lines[0],
        "GET /api/content/v1/locations/2/children?limit=5&lang=eng-GB HTTP/1.1"
    );
    assert!(lines
        .iter()
        .any(|line| line.eq_ignore_ascii_case("authorization: Bearer expk_test")));
}

#[test]
fn an_error_answer_gives_its_problem_details() {
    let (base, _request) = serve(
        "404 Not Found",
        "application/problem+json",
        r#"{"type":"urn:exponential:problem:disabled","title":"Disabled","status":404,"code":"disabled"}"#,
    );
    let error = Client::new(base)
        .unwrap()
        .get_content(1)
        .send()
        .unwrap_err();
    assert!(error.is_not_found());
    assert_eq!(error.code(), Some(ProblemCode::Disabled));
}
