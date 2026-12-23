//! torrentgalaxy.one, a mirror of the original TorrentGalaxy. JSON, no auth.

use serde::Deserialize;

use super::{Provider, SearchResult, SourceSet};

const SEARCH_URL: &str = "https://torrentgalaxy.one/get-posts";

pub fn search_url(query: &str) -> String {
    format!(
        "{SEARCH_URL}/keywords:{}:format:json/",
        super::encode_query(query)
    )
}

#[derive(Deserialize)]
struct Response {
    results: Vec<serde_json::Value>,
}

/// Title, hash, size, seeders, leechers, added and category.
#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    n: String,
    #[serde(default)]
    h: String,
    s: Option<u64>,
    #[serde(default)]
    se: u64,
    #[serde(default)]
    le: u64,
    a: Option<u64>,
    #[serde(default)]
    c: String,
}

pub fn parse_response(body: &[u8]) -> Result<Vec<SearchResult>, String> {
    let resp: Response =
        serde_json::from_slice(body).map_err(|_| "invalid response".to_string())?;
    Ok(resp
        .results
        .into_iter()
        .filter_map(|value| {
            let entry: Entry = serde_json::from_value(value).ok()?;
            let info_hash = super::normalize_info_hash(&entry.h)?;
            let title = super::clean_title(&entry.n);
            Some(SearchResult {
                adult: entry.c == "XXX" || super::adult::adult_title(&title),
                title,
                info_hash,
                size_bytes: entry.s,
                seeders: entry.se,
                leechers: entry.le,
                added: super::listing_time(entry.a),
                source: SourceSet::of(Provider::TorrentGalaxy),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_results_and_marks_the_adult_category() {
        let body = br#"{"results":[{"n":"a","h":"5B1E0D988FC7A0C9E99BD852071681A59974B39F",
            "s":10,"se":3,"le":1,"a":1797417895,"c":"XXX"},{"n":"no hash"}]}"#;
        let results = parse_response(body).unwrap();
        assert_eq!(results.len(), 1);
        assert!(results[0].adult);
        assert_eq!(results[0].seeders, 3);
    }
}
