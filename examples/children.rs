//! Lists the content below a location, page by page.
//!
//! ```text
//! cargo run --example children -- https://www.example.com/api/content/v1 [location id, default 2] [language]
//! ```
//!
//! A key in `EXPONENTIAL_API_KEY` is sent as the bearer token; without one the requests run as the anonymous user.

use exponentialcms_client::Client;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let base = args
        .next()
        .ok_or("usage: children <base url> [location id] [language]")?;
    let location: i64 = args.next().as_deref().unwrap_or("2").parse()?;

    let mut builder = Client::builder(base);
    if let Some(language) = args.next() {
        builder = builder.language(language);
    }
    if let Ok(key) = std::env::var("EXPONENTIAL_API_KEY") {
        builder = builder.api_key(key);
    }
    let client = builder.build()?;

    let mut cursor: Option<String> = None;
    loop {
        let mut request = client.list_children(location).limit(50);
        if let Some(next) = cursor.take() {
            request = request.cursor(next);
        }
        let page = request.await?;
        for item in &page.items {
            println!("{}\t{}\t{}", item.id, item.class_identifier, item.name);
        }
        match page.next_cursor {
            Some(next) => cursor = Some(next),
            None => break,
        }
    }
    Ok(())
}
