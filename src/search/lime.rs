//! LimeTorrents through its RSS search. The hash is only in the enclosure's
//! `.torrent` address.

use super::{rss, Provider, SearchResult, SourceSet};

const SEARCH_URL: &str = "https://www.limetorrents.fun/searchrss";

pub fn search_url(query: &str) -> String {
    format!("{SEARCH_URL}/{}/", super::encode_query(query))
}

pub fn parse_response(body: &[u8]) -> Result<Vec<SearchResult>, String> {
    Ok(rss::items(body)?
        .iter()
        .filter_map(|item| {
            let (_, rest) = item.split_once("/torrent/")?;
            let info_hash = super::normalize_info_hash(rest.split_once(".torrent")?.0)?;
            let title = super::clean_title(&rss::tag(item, "title").unwrap_or_default());
            // "Seeds: 180 , Leechers 43"
            let description = rss::tag(item, "description").unwrap_or_default();
            let mut counts = description
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|n| n.parse::<u64>().ok());
            let category = rss::tag(item, "category").unwrap_or_default();
            Some(SearchResult {
                adult: category.to_lowercase().contains("xxx")
                    || category.to_lowercase().contains("adult")
                    || super::adult::adult_title(&title),
                title,
                info_hash,
                size_bytes: rss::tag(item, "size").and_then(|s| s.parse().ok()),
                seeders: counts.next().unwrap_or(0),
                leechers: counts.next().unwrap_or(0),
                added: super::listing_time(
                    rss::tag(item, "pubDate").and_then(|d| rss::unix_seconds(&d)),
                ),
                source: SourceSet::of(Provider::Lime),
            })
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_hash_from_the_enclosure() {
        let body = br#"<rss><item><title>ubuntu</title><category>Other - Other</category>
            <size>100</size><description>Seeds: 180 , Leechers 43</description>
            <enclosure url="https://itorrents.net/torrent/5B1E0D988FC7A0C9E99BD852071681A59974B39F.torrent?title=u" /></item></rss>"#;
        let results = parse_response(body).unwrap();
        assert_eq!(
            results[0].info_hash,
            "5b1e0d988fc7a0c9e99bd852071681a59974b39f"
        );
        assert_eq!((results[0].seeders, results[0].leechers), (180, 43));
        assert_eq!(results[0].size_bytes, Some(100));
    }
}
