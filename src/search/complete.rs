//! Autocomplete for the search bar: the rest of an earlier search, or of a
//! title already seen. Local only — nothing is sent anywhere.

use super::adult::adult_title;

/// Words that mark where a release name stops being the title.
const RELEASE_WORDS: &[&str] = &[
    "480p", "720p", "1080p", "2160p", "4k", "bluray", "brrip", "bdrip", "webrip", "web", "hdtv",
    "dvdrip", "hdrip", "x264", "x265", "h264", "h265", "hevc", "xvid", "repack", "proper",
];

fn is_year(word: &str) -> bool {
    word.len() == 4
        && (word.starts_with("19") || word.starts_with("20"))
        && word.bytes().all(|b| b.is_ascii_digit())
}

/// `s01` or `s01e02`.
fn is_episode(word: &str) -> bool {
    let Some(rest) = word.strip_prefix('s') else {
        return false;
    };
    let (season, episode) = rest.split_once('e').unwrap_or((rest, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(season) && digits(episode)
}

/// The words a release name opens with, as someone would type them:
/// `The.Example.Show.S01E02.1080p` gives `the example show`.
fn plain_title(title: &str) -> String {
    title
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || "._[](){}+".contains(c))
        .filter(|w| !w.is_empty() && *w != "-")
        .enumerate()
        // A title may itself be a year or start with one, so the first word
        // is always kept.
        .take_while(|&(i, w)| {
            i == 0 || !(is_year(w) || is_episode(w) || RELEASE_WORDS.contains(&w))
        })
        .map(|(_, w)| w)
        .collect::<Vec<_>>()
        .join(" ")
}

/// What would follow `typed` in `candidate`, ignoring case.
fn rest_of(typed: &str, candidate: &str) -> Option<String> {
    let mut chars = candidate.chars();
    for t in typed.chars() {
        if !chars.next()?.to_lowercase().eq(t.to_lowercase()) {
            return None;
        }
    }
    let rest: String = chars.collect();
    (!rest.is_empty()).then_some(rest)
}

/// The rest of the first history entry, else of the first title, that starts
/// with `typed`.
pub fn suggest<'a>(
    typed: &str,
    history: &[String],
    titles: impl Iterator<Item = &'a str>,
    nsfw: bool,
) -> Option<String> {
    if typed.trim().is_empty() {
        return None;
    }
    let allowed = |s: &str| nsfw || !adult_title(s);
    history
        .iter()
        .filter(|q| allowed(q))
        .find_map(|q| rest_of(typed, q))
        .or_else(|| {
            titles
                .filter(|t| allowed(t))
                .find_map(|t| rest_of(typed, &plain_title(t)))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(typed: &str, history: &[&str], titles: &[&str]) -> Option<String> {
        let history: Vec<String> = history.iter().map(|s| s.to_string()).collect();
        suggest(typed, &history, titles.iter().copied(), false)
    }

    #[test]
    fn history_wins_over_titles_and_case_is_ignored() {
        let titles = ["Example.Movie.2024.1080p"];
        assert_eq!(
            run("Exa", &["example show"], &titles).as_deref(),
            Some("mple show")
        );
        assert_eq!(run("example m", &[], &titles).as_deref(), Some("ovie"));
    }

    #[test]
    fn nothing_to_add_means_no_suggestion() {
        assert_eq!(run("", &["debian"], &[]), None);
        assert_eq!(run("  ", &["  debian"], &[]), None);
        assert_eq!(run("debian", &["debian"], &[]), None);
        assert_eq!(run("arch", &["debian"], &[]), None);
    }

    #[test]
    fn release_names_are_cut_down_to_the_title() {
        assert_eq!(
            plain_title("The.Example.Show.S01E02.1080p"),
            "the example show"
        );
        assert_eq!(
            plain_title("Example Movie (1999) [BluRay]"),
            "example movie"
        );
        assert_eq!(plain_title("1917.2019.720p"), "1917");
        assert_eq!(plain_title("ubuntu-26.04-desktop"), "ubuntu-26 04-desktop");
    }

    #[test]
    fn adult_entries_are_offered_only_with_nsfw_on() {
        let history = vec!["porn thing".to_string()];
        assert_eq!(suggest("po", &history, [].into_iter(), false), None);
        assert_eq!(
            suggest("po", &history, [].into_iter(), true).as_deref(),
            Some("rn thing")
        );
    }
}
