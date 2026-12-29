//! Torrent-indexer search against public no-auth JSON APIs.
//!
//! Runs entirely in a detached tokio task — never inside the engine loop,
//! where a slow HTTP call would stall the 100 ms state ticks, and never on
//! the render path. `spawn_search` fires the enabled providers concurrently
//! and sends one aggregated [`SearchOutcome`] back to `run_app` over its own
//! mpsc channel, like the disk-space probe. Staleness is handled by the
//! generation number the outcome carries: the UI drops anything that doesn't
//! match its current generation, so a superseded query can never clobber a
//! newer one no matter when its response lands.
//!
//! Everything in this module and its providers is panic-free by requirement,
//! not style: the release profile sets `panic = "abort"`, so an unwrap in the
//! spawned task would take the whole app down. Parsing is per-entry tolerant —
//! a malformed element is skipped, a failed provider becomes a short error
//! label, and the other provider's results still render.

pub mod adult;
pub mod apibay;
pub mod bitsearch;
pub mod complete;
pub mod knaben;
pub mod lime;
pub mod live;
pub mod nyaa;
mod rss;
pub mod spelling;
pub mod tgx;
pub mod torrents_csv;
pub mod yts;

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::fmt::Write as _;

use crate::config::{Category, SearchConfig};
use tokio::sync::mpsc;

/// Per-provider response body cap. Real responses are well under 100 KB; a
/// misbehaving or hostile endpoint must not be able to balloon memory. Same
/// spirit as the engine's `MAX_TORRENT_FILE_SIZE`.
pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

/// Cap on the search-input buffer, enforced for typing and paste alike.
pub const MAX_QUERY_CHARS: usize = 200;

/// Titles are attacker-controlled; cap them after sanitizing so one absurd
/// entry can't bloat the results table.
const MAX_TITLE_CHARS: usize = 300;

/// Open trackers appended as `tr=` params to locally built magnet links.
/// Best-effort peer discovery hints — DHT (on by default) does the real work
/// if these rot. The `https://` entries matter beyond redundancy: in proxy
/// mode the engine strips `udp://` trackers (a SOCKS5 proxy cannot carry
/// them) and disables DHT, so they are the discovery path that remains —
/// each verified live (bencoded announce response) on 2026-08-30.
const TRACKERS: &[&str] = &[
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.tracker.cl:1337/announce",
    "udp://exodus.desync.com:6969/announce",
    "https://tracker.gcrenwp.top:443/announce",
    "https://tr.nyacat.pw:443/announce",
    "https://t.213891.xyz:443/announce",
];

/// An indexer. Each one here has been seen to return hashes whose torrent
/// files could actually be fetched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Apibay,
    TorrentsCsv,
    Knaben,
    Nyaa,
    Bitsearch,
    Yts,
    TorrentGalaxy,
    Lime,
}

impl Provider {
    pub const ALL: [Provider; 8] = [
        Provider::Apibay,
        Provider::TorrentsCsv,
        Provider::Knaben,
        Provider::Nyaa,
        Provider::Bitsearch,
        Provider::Yts,
        Provider::TorrentGalaxy,
        Provider::Lime,
    ];

    /// Name used in failure notes.
    fn name(self) -> &'static str {
        match self {
            Provider::Apibay => "apibay",
            Provider::TorrentsCsv => "torrents-csv",
            Provider::Knaben => "knaben",
            Provider::Nyaa => "nyaa",
            Provider::Bitsearch => "bitsearch",
            Provider::Yts => "yts",
            Provider::TorrentGalaxy => "torrentgalaxy",
            Provider::Lime => "limetorrents",
        }
    }

    /// Name in the results table's source column.
    fn short(self) -> &'static str {
        match self {
            Provider::Apibay => "TPB",
            Provider::TorrentsCsv => "tcsv",
            Provider::Knaben => "knab",
            Provider::Nyaa => "nyaa",
            Provider::Bitsearch => "bits",
            Provider::Yts => "YTS",
            Provider::TorrentGalaxy => "TGx",
            Provider::Lime => "lime",
        }
    }

    /// Whether it is switched on and able to answer the current category.
    pub fn enabled(self, config: &SearchConfig) -> bool {
        let all = config.category == Category::All;
        match self {
            Provider::Apibay => config.enable_apibay,
            Provider::Knaben => config.enable_knaben,
            // Nyaa has a literature category but none for audiobooks.
            Provider::Nyaa => config.enable_nyaa && config.category != Category::Audiobooks,
            // The rest have no usable book categories.
            Provider::TorrentsCsv => config.enable_torrents_csv && all,
            Provider::Bitsearch => config.enable_bitsearch && all,
            Provider::Yts => config.enable_yts && all,
            Provider::TorrentGalaxy => config.enable_torrentgalaxy && all,
            Provider::Lime => config.enable_limetorrents && all,
        }
    }

    fn request(
        self,
        client: &reqwest::Client,
        config: &SearchConfig,
        query: &str,
    ) -> reqwest::RequestBuilder {
        let category = config.category;
        let request = match self {
            Provider::Apibay => client.get(apibay::search_url(query, category)),
            Provider::TorrentsCsv => client.get(torrents_csv::search_url(query)),
            Provider::Knaben => client.post(knaben::SEARCH_URL).json(&knaben::request_body(
                query,
                category,
                config.nsfw,
            )),
            Provider::Nyaa => client.get(nyaa::search_url(query, category)),
            Provider::Bitsearch => client.get(bitsearch::search_url(query)),
            Provider::Yts => client.get(yts::search_url(query)),
            Provider::TorrentGalaxy => client.get(tgx::search_url(query)),
            Provider::Lime => client.get(lime::search_url(query)),
        };
        // Some indexers turn away requests with no User-Agent.
        request.header(reqwest::header::USER_AGENT, "torrenttui")
    }

    fn parse(self, body: &[u8]) -> Result<Vec<SearchResult>, String> {
        match self {
            Provider::Apibay => apibay::parse_response(body),
            Provider::TorrentsCsv => torrents_csv::parse_response(body),
            Provider::Knaben => knaben::parse_response(body),
            Provider::Nyaa => nyaa::parse_response(body),
            Provider::Bitsearch => bitsearch::parse_response(body),
            Provider::Yts => yts::parse_response(body),
            Provider::TorrentGalaxy => tgx::parse_response(body),
            Provider::Lime => lime::parse_response(body),
        }
    }
}

/// Which indexers produced a result, so a row deduped across several can say
/// so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SourceSet(u16);

impl SourceSet {
    pub fn of(provider: Provider) -> Self {
        SourceSet(1 << provider as u16)
    }

    pub fn contains(self, provider: Provider) -> bool {
        self.0 & Self::of(provider).0 != 0
    }

    pub fn label(self) -> &'static str {
        match self.0.count_ones() {
            0 => "?",
            1 => Provider::ALL
                .into_iter()
                .find(|&p| self.contains(p))
                .map_or("?", Provider::short),
            _ => "multi",
        }
    }

    fn merge(&mut self, other: SourceSet) {
        self.0 |= other.0;
    }
}

/// One indexer hit. Titles are already `sanitize_display`-ed and info hashes
/// validated to exactly 40 lowercase hex chars at parse time, so downstream
/// code (the results table, `build_magnet`) can trust both.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub title: String,
    pub info_hash: String,
    /// `None` when the provider sent an unparseable size; rendered as "?".
    pub size_bytes: Option<u64>,
    pub seeders: u64,
    pub leechers: u64,
    /// When the indexer first listed it, in Unix seconds — apibay's `added`,
    /// torrents-csv's `created_unix`. `None` when the provider sent nothing
    /// usable; rendered as "?".
    pub added: Option<u64>,
    pub source: SourceSet,
    /// Pornography, as far as [`adult`] can tell.
    pub adult: bool,
}

/// An indexer's listing time as `Some(unix seconds)`. Zero is how both
/// providers say "unknown" (apibay's no-results sentinel carries it), so it
/// is `None` like a missing or malformed value.
fn listing_time(secs: Option<u64>) -> Option<u64> {
    secs.filter(|&s| s > 0)
}

/// The one message type on the UI-bound search channel.
#[derive(Debug)]
pub struct SearchOutcome {
    /// Copied from the App's search generation at fire time; the UI drops any
    /// outcome whose generation is no longer current.
    pub generation: u64,
    /// Merged, deduped by info hash, sorted seeders-desc, capped.
    pub results: Vec<SearchResult>,
    /// Short per-provider failure notes ("apibay: timed out"). Empty iff every
    /// enabled provider succeeded. Never contains the query or a URL — reqwest
    /// error strings embed the full request URL, and search terms stay out of
    /// the status bar and the warn-level log by design.
    pub provider_errors: Vec<String>,
    /// The query itself found nothing, so these are for a shorter one and
    /// still need filtering against what was typed.
    pub broadened: bool,
}

/// Fire-and-forget: spawns the provider fan-out and sends one outcome. A
/// dropped receiver (the app is quitting) just discards the send.
pub fn spawn_search(
    query: String,
    generation: u64,
    client: reqwest::Client,
    config: SearchConfig,
    tx: mpsc::Sender<SearchOutcome>,
) {
    tokio::spawn(async move {
        let mut outcome = run_search(&client, &config, &query, generation).await;
        if config.live && outcome.results.is_empty() && outcome.provider_errors.is_empty() {
            if let Some(broader) = live::broader_query(&query) {
                outcome = run_search(&client, &config, &broader, generation).await;
                outcome.broadened = true;
            }
        }
        let _ = tx.send(outcome).await;
    });
}

async fn run_search(
    client: &reqwest::Client,
    config: &SearchConfig,
    query: &str,
    generation: u64,
) -> SearchOutcome {
    // One aggregated send rather than per-provider streaming: progressive
    // arrival would re-sort the table under the user's cursor, and total
    // latency is already bounded by the client timeout.
    let requests =
        Provider::ALL
            .into_iter()
            .filter(|p| p.enabled(config))
            .map(|provider| async move {
                fetch_capped(provider.request(client, config, query))
                    .await
                    .and_then(|body| provider.parse(&body))
                    .map_err(|e| format!("{}: {e}", provider.name()))
            });

    let mut lists = Vec::new();
    let mut provider_errors = Vec::new();
    for res in futures::future::join_all(requests).await {
        match res {
            Ok(list) => lists.push(list),
            Err(label) => {
                tracing::debug!("search provider failed: {label}");
                provider_errors.push(label);
            }
        }
    }

    SearchOutcome {
        generation,
        // `max_results` is applied to what is shown, after adult results are
        // taken out, so hidden rows don't eat into it.
        results: merge_and_rank(lists, 500),
        provider_errors,
        broadened: false,
    }
}

/// Send `request` and read the body through a size cap. The cap has to precede
/// buffering — `content_length` is absent under chunked encoding, so
/// `bytes()`/`json()` would buffer unboundedly first. Errors are short labels
/// safe for the status bar; reqwest's own Display embeds the full URL
/// including the query, which must not reach the UI or the warn-level log.
async fn fetch_capped(request: reqwest::RequestBuilder) -> Result<Vec<u8>, String> {
    let mut resp = request.send().await.map_err(|e| {
        if e.is_timeout() {
            "timed out".to_string()
        } else if e.is_connect() {
            "connection failed".to_string()
        } else {
            "request failed".to_string()
        }
    })?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!("HTTP {}", status.as_u16()));
    }
    let mut body: Vec<u8> = Vec::new();
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                if body.len() + chunk.len() > MAX_RESPONSE_BYTES {
                    return Err("response too large".to_string());
                }
                body.extend_from_slice(&chunk);
            }
            Ok(None) => break,
            Err(e) => {
                return Err(if e.is_timeout() {
                    "timed out".to_string()
                } else {
                    "read failed".to_string()
                });
            }
        }
    }
    Ok(body)
}

/// Dedup by info hash (already lowercased at parse) keeping the best numbers
/// from each side, sort by seeders descending with title as the tiebreak for a
/// deterministic order, and cap the merged list.
pub fn merge_and_rank(lists: Vec<Vec<SearchResult>>, cap: usize) -> Vec<SearchResult> {
    let mut by_hash: HashMap<String, SearchResult> = HashMap::new();
    for result in lists.into_iter().flatten() {
        match by_hash.entry(result.info_hash.clone()) {
            Entry::Occupied(mut e) => {
                let existing = e.get_mut();
                existing.seeders = existing.seeders.max(result.seeders);
                existing.leechers = existing.leechers.max(result.leechers);
                if existing.size_bytes.is_none() {
                    existing.size_bytes = result.size_bytes;
                }
                // The earlier listing is the torrent's real age; the other
                // indexer just picked it up later.
                existing.added = match (existing.added, result.added) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                existing.source.merge(result.source);
                existing.adult |= result.adult;
            }
            Entry::Vacant(v) => {
                v.insert(result);
            }
        }
    }
    let mut merged: Vec<SearchResult> = by_hash.into_values().collect();
    merged.sort_by(|a, b| {
        b.seeders
            .cmp(&a.seeders)
            .then_with(|| a.title.cmp(&b.title))
    });
    merged.truncate(cap);
    merged
}

/// `magnet:?xt=urn:btih:<hash>&dn=<title>&tr=<tracker>...`. The display name
/// and trackers are percent-encoded with `NON_ALPHANUMERIC`: over-encoding is
/// harmless, while an unencoded `&` or `#` in a title would corrupt the
/// magnet's parameter structure.
pub fn build_magnet(info_hash: &str, title: &str) -> String {
    use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
    let mut magnet = format!(
        "magnet:?xt=urn:btih:{}&dn={}",
        info_hash,
        utf8_percent_encode(title, NON_ALPHANUMERIC)
    );
    for tracker in TRACKERS {
        let _ = write!(
            magnet,
            "&tr={}",
            utf8_percent_encode(tracker, NON_ALPHANUMERIC)
        );
    }
    magnet
}

/// Percent-encode a user query for a `?q=` parameter.
fn encode_query(query: &str) -> String {
    percent_encoding::utf8_percent_encode(query, percent_encoding::NON_ALPHANUMERIC).to_string()
}

/// Validate and normalize an indexer-supplied info hash. This string is
/// concatenated into a magnet link, so unlike every other field it has no
/// tolerant fallback: anything that isn't exactly 40 ASCII hex chars rejects
/// the entry.
fn normalize_info_hash(hash: &str) -> Option<String> {
    let hash = hash.trim();
    if hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        Some(hash.to_ascii_lowercase())
    } else {
        None
    }
}

/// Sanitize and cap an indexer-supplied title. Indexer names are the same
/// attacker-controlled-display-string class as torrent metadata names.
fn clean_title(raw: &str) -> String {
    let cleaned = crate::ui::util::sanitize_display(raw);
    let capped: String = cleaned.chars().take(MAX_TITLE_CHARS).collect();
    if capped.trim().is_empty() {
        "(unnamed)".to_string()
    } else {
        capped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(hash: &str, seeders: u64, source: SourceSet) -> SearchResult {
        SearchResult {
            title: format!("t-{hash}"),
            info_hash: hash.to_string(),
            size_bytes: None,
            seeders,
            leechers: 0,
            added: None,
            source,
            adult: false,
        }
    }

    const HASH_A: &str = "88066b90278f2de655ee2dd44e784c340b54e45c";
    const HASH_B: &str = "22b8f63218f1e726ec2f1fb9b38239f95fc6a629";

    #[test]
    fn build_magnet_passes_the_manual_flow_gate() {
        // Pins the built magnet to the same validator the `a` add flow uses.
        let magnet = build_magnet(HASH_A, "Arch Linux 2026.08 iso");
        assert!(magnet.starts_with(&format!("magnet:?xt=urn:btih:{HASH_A}&dn=")));
        assert!(crate::ui::input::validate_magnet(&magnet).is_ok());
    }

    #[test]
    fn build_magnet_encodes_hostile_title_chars() {
        let magnet = build_magnet(HASH_A, "a b&c#d?e=f");
        // The dn= value must not introduce raw parameter separators.
        let dn = magnet
            .split("&dn=")
            .nth(1)
            .and_then(|rest| rest.split("&tr=").next())
            .expect("dn param present");
        assert_eq!(dn, "a%20b%26c%23d%3Fe%3Df");
        assert!(crate::ui::input::validate_magnet(&magnet).is_ok());
    }

    #[test]
    fn build_magnet_appends_encoded_trackers() {
        let magnet = build_magnet(HASH_A, "x");
        assert_eq!(magnet.matches("&tr=").count(), TRACKERS.len());
        // `://` must be encoded inside the tr= values.
        assert!(magnet.contains("udp%3A%2F%2F"));
    }

    #[test]
    fn encode_query_handles_unicode_and_separators() {
        assert_eq!(encode_query("arch linux"), "arch%20linux");
        assert_eq!(encode_query("a&b#c"), "a%26b%23c");
        assert_eq!(encode_query("日本"), "%E6%97%A5%E6%9C%AC");
    }

    #[test]
    fn normalize_info_hash_accepts_only_40_hex() {
        assert_eq!(
            normalize_info_hash(&HASH_A.to_uppercase()).as_deref(),
            Some(HASH_A)
        );
        assert!(normalize_info_hash(&HASH_A[..39]).is_none());
        assert!(normalize_info_hash(&format!("{HASH_A}0")).is_none());
        let non_hex = format!("{}g", &HASH_A[..39]);
        assert!(normalize_info_hash(&non_hex).is_none());
        assert!(normalize_info_hash("").is_none());
    }

    #[test]
    fn clean_title_sanitizes_caps_and_defaults() {
        assert_eq!(clean_title("ok name"), "ok name");
        assert_eq!(clean_title("a\u{1b}b\u{202E}c"), "abc");
        assert_eq!(clean_title("  \u{7} "), "(unnamed)");
        let long = "x".repeat(MAX_TITLE_CHARS + 50);
        assert_eq!(clean_title(&long).chars().count(), MAX_TITLE_CHARS);
    }

    #[test]
    fn merge_dedups_across_providers_keeping_best_numbers() {
        let apibay = SourceSet::of(Provider::Apibay);
        let tcsv = SourceSet::of(Provider::TorrentsCsv);
        let mut a = result(HASH_A, 5, apibay);
        a.size_bytes = None;
        let mut b = result(HASH_A, 9, tcsv);
        b.size_bytes = Some(700);
        b.leechers = 3;
        let merged = merge_and_rank(vec![vec![a], vec![b]], 50);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].seeders, 9);
        assert_eq!(merged[0].leechers, 3);
        assert_eq!(merged[0].size_bytes, Some(700));
        assert_eq!(merged[0].source.label(), "multi");
    }

    #[test]
    fn merge_keeps_the_earliest_listing_time() {
        let mut a = result(HASH_A, 1, SourceSet::default());
        a.added = Some(2_000);
        let mut b = result(HASH_A, 1, SourceSet::default());
        b.added = Some(1_000);
        let mut c = result(HASH_A, 1, SourceSet::default());
        c.added = None;
        let merged = merge_and_rank(vec![vec![a.clone(), b], vec![c.clone()]], 50);
        assert_eq!(merged[0].added, Some(1_000));
        // A known time beats an unknown one, in either order.
        let merged = merge_and_rank(vec![vec![c], vec![a]], 50);
        assert_eq!(merged[0].added, Some(2_000));
    }

    #[test]
    fn a_zero_listing_time_means_unknown() {
        assert_eq!(listing_time(Some(0)), None);
        assert_eq!(listing_time(None), None);
        assert_eq!(listing_time(Some(1_455_746_145)), Some(1_455_746_145));
    }

    #[test]
    fn merge_sorts_by_seeders_desc_and_caps() {
        let src = SourceSet::of(Provider::Apibay);
        let list = vec![result(HASH_A, 1, src), result(HASH_B, 10, src)];
        let merged = merge_and_rank(vec![list.clone()], 50);
        assert_eq!(merged[0].info_hash, HASH_B);
        assert_eq!(merged[1].info_hash, HASH_A);
        assert_eq!(merge_and_rank(vec![list], 1).len(), 1);
    }

    #[test]
    fn merge_of_nothing_is_empty() {
        assert!(merge_and_rank(Vec::new(), 50).is_empty());
    }

    #[test]
    fn source_set_labels() {
        let mut set = SourceSet::default();
        assert_eq!(set.label(), "?");
        set.merge(SourceSet::of(Provider::Lime));
        assert_eq!(set.label(), "lime");
        set.merge(SourceSet::of(Provider::Yts));
        assert_eq!(set.label(), "multi");
    }

    #[test]
    fn book_categories_only_ask_providers_that_have_them() {
        let mut config = SearchConfig {
            enable_bitsearch: true,
            ..SearchConfig::default()
        };
        let asked = |c: &SearchConfig| -> Vec<Provider> {
            Provider::ALL.into_iter().filter(|p| p.enabled(c)).collect()
        };
        assert_eq!(asked(&config), Provider::ALL);
        config.category = Category::Ebooks;
        assert_eq!(
            asked(&config),
            [Provider::Apibay, Provider::Knaben, Provider::Nyaa]
        );
        config.category = Category::Audiobooks;
        assert_eq!(asked(&config), [Provider::Apibay, Provider::Knaben]);
    }
}
