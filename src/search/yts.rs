//! The YTS movie API. One movie carries several torrents, one per quality.

use serde::Deserialize;

use super::{Provider, SearchResult, SourceSet};

const SEARCH_URL: &str = "https://movies-api.accel.li/api/v2/list_movies.json";

pub fn search_url(query: &str) -> String {
    format!("{SEARCH_URL}?query_term={}", super::encode_query(query))
}

#[derive(Deserialize)]
struct Response {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    /// Absent when nothing matched.
    #[serde(default)]
    movies: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Movie {
    #[serde(default)]
    title_long: String,
    #[serde(default)]
    torrents: Vec<Torrent>,
}

#[derive(Deserialize)]
struct Torrent {
    #[serde(default)]
    hash: String,
    #[serde(default)]
    quality: String,
    #[serde(default, rename = "type")]
    kind: String,
    size_bytes: Option<u64>,
    #[serde(default)]
    seeds: u64,
    #[serde(default)]
    peers: u64,
    date_uploaded_unix: Option<u64>,
}

pub fn parse_response(body: &[u8]) -> Result<Vec<SearchResult>, String> {
    let resp: Response =
        serde_json::from_slice(body).map_err(|_| "invalid response".to_string())?;
    let mut out = Vec::new();
    for value in resp.data.movies {
        let Ok(movie) = serde_json::from_value::<Movie>(value) else {
            continue;
        };
        for torrent in movie.torrents {
            let Some(info_hash) = super::normalize_info_hash(&torrent.hash) else {
                continue;
            };
            let title = super::clean_title(&format!(
                "{} {} {} [YTS]",
                movie.title_long, torrent.quality, torrent.kind
            ));
            out.push(SearchResult {
                adult: super::adult::adult_title(&title),
                title,
                info_hash,
                size_bytes: torrent.size_bytes,
                seeders: torrent.seeds,
                leechers: torrent.peers,
                added: super::listing_time(torrent.date_uploaded_unix),
                source: SourceSet::of(Provider::Yts),
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_row_per_quality_and_no_movies_is_empty() {
        let body = br#"{"data":{"movies":[{"title_long":"Film (2024)","torrents":[
            {"hash":"937C8886937C8886937C8886937C8886937C8886","quality":"720p","type":"web","seeds":5},
            {"hash":"47C3A66A47C3A66A47C3A66A47C3A66A47C3A66A","quality":"1080p","type":"web","seeds":11}]}]}}"#;
        let results = parse_response(body).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[1].title, "Film (2024) 1080p web [YTS]");
        assert!(parse_response(br#"{"data":{"movie_count":0}}"#)
            .unwrap()
            .is_empty());
    }
}
