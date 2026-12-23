//! Search-as-you-type: fuzzy matching of result titles against the query
//! buffer, and the shorter query to try when a half-typed word finds nothing.

use std::time::Duration;

/// Typing pause before the indexers are queried.
pub const DEBOUNCE: Duration = Duration::from_millis(300);

/// Shortest query sent to the indexers while typing; `Enter` sends any length.
pub const MIN_LIVE_CHARS: usize = 3;

/// Most results remembered for local filtering.
pub const MAX_POOL: usize = 2000;

/// Letters a fuzzy match may skip inside a title.
const MAX_GAP: usize = 2;

/// Whether `word` is in `title` with a few letters skipped, starting at the
/// start of a title word. Any looser and a long title matches almost anything.
fn near_match(word: &str, title: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    let title: Vec<char> = title.chars().collect();
    word.len() >= MIN_LIVE_CHARS
        && (0..title.len())
            .filter(|&i| title[i] == word[0] && (i == 0 || !title[i - 1].is_alphanumeric()))
            .any(|start| {
                let end = title.len().min(start + word.len() + MAX_GAP);
                let mut wanted = word.iter().peekable();
                for c in &title[start..end] {
                    wanted.next_if_eq(&c);
                }
                wanted.peek().is_none()
            })
}

/// How well `title` matches `query`, lower being better: 0 when every word of
/// the query appears verbatim, 1 when every word is at least a near match,
/// `None` otherwise. Word order is free.
pub fn match_tier(query: &str, title: &str) -> Option<u8> {
    let lower = title.to_lowercase();
    let mut tier = 0;
    for word in query.to_lowercase().split_whitespace() {
        if !lower.contains(word) {
            if !near_match(word, &lower) {
                return None;
            }
            tier = 1;
        }
    }
    Some(tier)
}

/// The indexers match whole words, so a half-typed last word can return
/// nothing. This is what to ask for instead: the words before it.
pub fn broader_query(query: &str) -> Option<String> {
    let words: Vec<&str> = query.split_whitespace().collect();
    let broader = words.split_last()?.1.join(" ");
    (broader.chars().count() >= MIN_LIVE_CHARS).then_some(broader)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_match_in_any_order_across_separators() {
        assert_eq!(match_tier("linux arch", "Arch.Linux.2026"), Some(0));
        assert_eq!(match_tier("ubnt", "Ubuntu 26.04"), Some(1));
        assert_eq!(match_tier("ubuntu server", "Ubuntu desktop"), None);
        // Letters scattered across a title are not a match.
        assert_eq!(match_tier("ubunt", "Ubu Girls Returning From Club"), None);
    }

    #[test]
    fn broader_query_drops_the_unfinished_part() {
        assert_eq!(broader_query("ubunt"), None);
        assert_eq!(broader_query("arch lin").as_deref(), Some("arch"));
        assert_eq!(broader_query("a lin"), None);
    }
}
