//! bitsearch.eu's JSON API. No key on the free tier, 200 requests a day.

use serde::Deserialize;

use super::{Provider, SearchResult, SourceSet};

const SEARCH_URL: &str = "https://bitsearch.eu/api/v1/search";
/// Its pornography category.
const ADULT_CATEGORY: u64 = 10;
/// Some entries report counts like 4294967324, an underflowed number.
const MAX_PEERS: u64 = 1_000_000;

pub fn search_url(query: &str) -> String {
    format!("{SEARCH_URL}?q={}&sort=seeders", super::encode_query(query))
}

#[derive(Deserialize)]
struct Response {
    results: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    infohash: String,
    #[serde(default)]
    title: String,
    size: Option<u64>,
    #[serde(default)]
    seeders: u64,
    #[serde(default)]
    leechers: u64,
    #[serde(default)]
    category: u64,
}

fn sane(count: u64) -> u64 {
    if count > MAX_PEERS {
        0
    } else {
        count
    }
}

pub fn parse_response(body: &[u8]) -> Result<Vec<SearchResult>, String> {
    let resp: Response =
        serde_json::from_slice(body).map_err(|_| "invalid response".to_string())?;
    Ok(resp
        .results
        .into_iter()
        .filter_map(|value| {
            let entry: Entry = serde_json::from_value(value).ok()?;
            let info_hash = super::normalize_info_hash(&entry.infohash)?;
            let title = super::clean_title(&entry.title);
            Some(SearchResult {
                adult: entry.category == ADULT_CATEGORY || super::adult::adult_title(&title),
                title,
                info_hash,
                size_bytes: entry.size,
                seeders: sane(entry.seeders),
                leechers: sane(entry.leechers),
                added: None,
                source: SourceSet::of(Provider::Bitsearch),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_results_and_drops_impossible_counts() {
        let body = br#"{"results":[{"infohash":"5B1E0D988FC7A0C9E99BD852071681A59974B39F",
            "title":"a","size":10,"seeders":4294967324,"leechers":2,"category":10}]}"#;
        let results = parse_response(body).unwrap();
        assert_eq!((results[0].seeders, results[0].leechers), (0, 2));
        assert!(results[0].adult);
    }
}
