//! nyaa.si through its RSS search. No auth, no keys.

use super::{rss, Provider, SearchResult, SourceSet};
use crate::config::Category;

const SEARCH_URL: &str = "https://nyaa.si/?page=rss";

pub fn search_url(query: &str, category: Category) -> String {
    let cat = match category {
        Category::Ebooks => "3_0",
        _ => "0_0",
    };
    format!(
        "{SEARCH_URL}&q={}&c={cat}&s=seeders&o=desc",
        super::encode_query(query)
    )
}

pub fn parse_response(body: &[u8]) -> Result<Vec<SearchResult>, String> {
    Ok(rss::items(body)?
        .iter()
        .filter_map(|item| {
            let info_hash = super::normalize_info_hash(&rss::tag(item, "nyaa:infoHash")?)?;
            let title = super::clean_title(&rss::tag(item, "title").unwrap_or_default());
            let number = |name| rss::tag(item, name).and_then(|v| v.parse().ok());
            Some(SearchResult {
                adult: super::adult::adult_title(&title),
                title,
                info_hash,
                size_bytes: rss::tag(item, "nyaa:size").and_then(|s| size_bytes(&s)),
                seeders: number("nyaa:seeders").unwrap_or(0),
                leechers: number("nyaa:leechers").unwrap_or(0),
                added: super::listing_time(
                    rss::tag(item, "pubDate").and_then(|d| rss::unix_seconds(&d)),
                ),
                source: SourceSet::of(Provider::Nyaa),
            })
        })
        .collect())
}

/// "70.2 GiB" to bytes.
fn size_bytes(size: &str) -> Option<u64> {
    let (number, unit) = size.split_once(' ')?;
    let power = ["Bytes", "KiB", "MiB", "GiB", "TiB"]
        .iter()
        .position(|&u| u == unit)?;
    let number: f64 = number.parse().ok()?;
    Some((number * 1024f64.powi(power as i32)) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_an_item() {
        let body = br#"<rss><channel><item><title>Show - 01</title>
            <pubDate>Tue, 01 Dec 2026 03:54:45 -0000</pubDate>
            <nyaa:seeders>7</nyaa:seeders><nyaa:leechers>4</nyaa:leechers>
            <nyaa:infoHash>26d677d7163e1441f8f60bf365e0ac8dbeedc237</nyaa:infoHash>
            <nyaa:size>1.5 KiB</nyaa:size></item></channel></rss>"#;
        let results = parse_response(body).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].seeders, 7);
        assert_eq!(results[0].leechers, 4);
        assert_eq!(results[0].size_bytes, Some(1536));
        assert!(results[0].added.is_some());
    }

    #[test]
    fn html_is_an_error_and_ebooks_use_the_literature_category() {
        assert!(parse_response(b"<html>").is_err());
        assert!(search_url("a b", Category::Ebooks).contains("q=a%20b&c=3_0"));
    }
}
