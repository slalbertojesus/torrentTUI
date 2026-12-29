//! "Did you mean": a corrected query from Wikipedia's search, asked for when a
//! search finds little. Indexers cannot help here, as a misspelled word
//! usually returns nothing to learn from.

use serde::Deserialize;
use tokio::sync::mpsc;

/// Fewer rows than this and a correction is worth asking for.
pub const FEW_RESULTS: usize = 3;

/// The answer for one query; `suggestion` is `None` when there is none, or the
/// request failed.
#[derive(Debug)]
pub struct Spelling {
    pub query: String,
    pub suggestion: Option<String>,
}

fn url(query: &str) -> String {
    format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&srinfo=suggestion\
         &srprop=&srlimit=1&format=json&srsearch={}",
        super::encode_query(query)
    )
}

#[derive(Deserialize)]
struct Response {
    query: Query,
}

#[derive(Deserialize)]
struct Query {
    searchinfo: Option<SearchInfo>,
}

#[derive(Deserialize)]
struct SearchInfo {
    suggestion: Option<String>,
}

/// The suggestion in `body`, made safe to show and to search for, unless it is
/// only `query` again.
fn parse(body: &[u8], query: &str) -> Option<String> {
    let response: Response = serde_json::from_slice(body).ok()?;
    let raw = response.query.searchinfo?.suggestion?;
    let clean: String = crate::ui::util::sanitize_display(&raw)
        .chars()
        .take(super::MAX_QUERY_CHARS)
        .collect();
    let clean = clean.trim();
    (!clean.is_empty() && clean.to_lowercase() != query.to_lowercase()).then(|| clean.to_string())
}

/// Fire-and-forget, like [`super::spawn_search`].
pub fn spawn(query: String, client: reqwest::Client, tx: mpsc::Sender<Spelling>) {
    tokio::spawn(async move {
        let request = client
            .get(url(&query))
            .header(reqwest::header::USER_AGENT, "torrenttui");
        let suggestion = super::fetch_capped(request)
            .await
            .ok()
            .and_then(|body| parse(&body, &query));
        let _ = tx.send(Spelling { query, suggestion }).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_query_is_encoded() {
        assert!(url("a b&c").ends_with("srsearch=a%20b%26c"));
    }

    #[test]
    fn reads_the_suggestion() {
        let body = br#"{"query":{"searchinfo":{"suggestion":"interstellar"},"search":[]}}"#;
        assert_eq!(parse(body, "interstelar").as_deref(), Some("interstellar"));
        assert_eq!(parse(body, "Interstellar"), None, "the same query");
    }

    #[test]
    fn no_suggestion_or_junk_is_none() {
        assert_eq!(parse(br#"{"query":{"search":[]}}"#, "x"), None);
        assert_eq!(parse(br#"{"query":{"searchinfo":{}}}"#, "x"), None);
        assert_eq!(parse(b"<html>", "x"), None);
    }
}
