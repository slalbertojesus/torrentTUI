//! The knaben.org API, an aggregator over several indexers. No auth, no keys.
//! Unlike the others it matches partial words and takes a JSON POST.

use serde::Deserialize;

use super::{Provider, SearchResult, SourceSet};
use crate::config::Category;

pub const SEARCH_URL: &str = "https://api.knaben.org/v1";

const AUDIOBOOKS: u64 = 1_003_000;
const EBOOKS: u64 = 9_001_000;

pub fn request_body(query: &str, category: Category, nsfw: bool) -> serde_json::Value {
    let mut body = serde_json::json!({
        "query": query,
        "search_field": "title",
        "search_type": "100%",
        "order_by": "seeders",
        "order_direction": "desc",
        "size": 100,
        "hide_unsafe": true,
        "hide_xxx": !nsfw,
    });
    match category {
        Category::All => {}
        Category::Ebooks => body["categories"] = serde_json::json!([EBOOKS]),
        Category::Audiobooks => body["categories"] = serde_json::json!([AUDIOBOOKS]),
    }
    body
}

#[derive(Deserialize)]
struct Response {
    hits: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    /// `null` for indexers that only offer a `.torrent` download.
    hash: Option<String>,
    #[serde(default)]
    title: String,
    bytes: Option<u64>,
    #[serde(default)]
    seeders: u64,
    /// Knaben's name for leechers.
    #[serde(default)]
    peers: u64,
    #[serde(default)]
    date: serde_json::Value,
    #[serde(default)]
    category_id: Vec<u64>,
}

pub fn parse_response(body: &[u8]) -> Result<Vec<SearchResult>, String> {
    let resp: Response =
        serde_json::from_slice(body).map_err(|_| "invalid response".to_string())?;
    let mut out = Vec::new();
    for value in resp.hits {
        let Ok(entry) = serde_json::from_value::<Entry>(value) else {
            continue;
        };
        let Some(info_hash) = entry.hash.as_deref().and_then(super::normalize_info_hash) else {
            continue;
        };
        let title = super::clean_title(&entry.title);
        let adult_category = entry
            .category_id
            .iter()
            .any(|id| (5_000_000..6_000_000).contains(id));
        out.push(SearchResult {
            adult: adult_category || super::adult::adult_title(&title),
            title,
            info_hash,
            size_bytes: entry.bytes,
            seeders: entry.seeders,
            leechers: entry.peers,
            added: super::listing_time(entry.date.as_str().and_then(unix_seconds)),
            source: SourceSet::of(Provider::Knaben),
        });
    }
    Ok(out)
}

/// `2026-04-25T15:35:00+00:00` to Unix seconds. The offset is ignored: the
/// table only shows age in coarse units.
pub(super) fn unix_seconds(date: &str) -> Option<u64> {
    let field = |range: std::ops::Range<usize>| date.get(range)?.parse::<u64>().ok();
    let (year, month, day) = (field(0..4)?, field(5..7)?, field(8..10)?);
    let (hour, minute, second) = (field(11..13)?, field(14..16)?, field(17..19)?);
    if year < 1970 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Days since the epoch, counting years from March so leap days come last.
    let y = if month <= 2 { year - 1 } else { year };
    let m = if month <= 2 { month + 9 } else { month - 3 };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1;
    Some((days - 719_468) * 86_400 + hour * 3600 + minute * 60 + second)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hits_and_skips_those_without_a_hash() {
        let body = r#"{"hits":[
            {"hash":"B06B8470FF02B031433C94D5434C6795B5FA092E","title":"Dune EPUB","bytes":971980,
             "seeders":197,"peers":9,"date":"2022-03-21T23:00:00+00:00","categoryId":[10000000,9001000]},
            {"hash":null,"title":"no hash","seeders":4},
            {"hash":"22b8f63218f1e726ec2f1fb9b38239f95fc6a629","title":"plain","categoryId":[5001000]}
        ]}"#;
        let results = parse_response(body.as_bytes()).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].leechers, 9);
        assert_eq!(results[0].added, Some(1_647_903_600));
        assert!(!results[0].adult);
        assert!(results[1].adult);
        assert_eq!(results[0].source.label(), "knab");
    }

    #[test]
    fn request_follows_category_and_nsfw() {
        let body = request_body("dune", Category::Audiobooks, false);
        assert_eq!(body["categories"][0], AUDIOBOOKS);
        assert_eq!(body["hide_xxx"], true);
        assert!(request_body("x", Category::All, true)
            .get("categories")
            .is_none());
    }

    #[test]
    fn dates_convert_and_junk_does_not() {
        assert_eq!(unix_seconds("1970-01-01T00:00:00"), Some(0));
        assert_eq!(unix_seconds("2024-02-29T00:00:00Z"), Some(1_709_164_800));
        assert_eq!(unix_seconds("soon"), None);
    }

    #[test]
    fn html_body_is_an_error() {
        assert!(parse_response(b"<html>").is_err());
    }
}
