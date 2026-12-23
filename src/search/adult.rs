//! Spotting adult results, for `[search] nsfw = false`. apibay files them
//! under its 5xx categories; torrents-csv sends no category, so titles are
//! also checked for words that rarely mean anything else. Best effort: an
//! innocently named upload from torrents-csv gets through.

const WORDS: &[&str] = &[
    "anal",
    "analsex",
    "assfuck",
    "asslick",
    "bangbros",
    "bdsm",
    "bigtits",
    "blacked",
    "blowbang",
    "blowjob",
    "blowjobs",
    "bondage",
    "boobies",
    "boobs",
    "brazzers",
    "bukkake",
    "busty",
    "butthole",
    "buttplug",
    "camgirl",
    "camgirls",
    "camshow",
    "camwhore",
    "clit",
    "creampie",
    "creampies",
    "cuckold",
    "cuckolding",
    "cumshot",
    "cumshots",
    "cumslut",
    "deepthroat",
    "digitalplayground",
    "dildo",
    "dildos",
    "doggystyle",
    "evilangel",
    "facesitting",
    "fakehub",
    "faketaxi",
    "felatio",
    "fellatio",
    "femdom",
    "fingering",
    "fisting",
    "footjob",
    "footjobs",
    "fucked",
    "fucker",
    "fuckers",
    "fuckfest",
    "fucking",
    "fucks",
    "futanari",
    "gangbang",
    "gangbanged",
    "gangbangs",
    "gilf",
    "gloryhole",
    "handjob",
    "handjobs",
    "hardsex",
    "horny",
    "hotwife",
    "incest",
    "jav",
    "javhd",
    "jizz",
    "lesbians",
    "masturbate",
    "masturbates",
    "masturbating",
    "masturbation",
    "milf",
    "milfs",
    "mofos",
    "naughtyamerica",
    "newsensations",
    "nsfw",
    "nubiles",
    "nudes",
    "nympho",
    "nymphomaniacs",
    "onlyfans",
    "orgasm",
    "orgasms",
    "orgies",
    "orgy",
    "paizuri",
    "pawg",
    "pegging",
    "povd",
    "pussies",
    "pussy",
    "realitykings",
    "redtube",
    "rimjob",
    "rimming",
    "slut",
    "sluts",
    "slutty",
    "spankbang",
    "squirt",
    "squirting",
    "squirts",
    "stepsis",
    "strapon",
    "strapons",
    "swingers",
    "teamskeet",
    "threesome",
    "threesomes",
    "titfuck",
    "titjob",
    "tits",
    "titties",
    "topless",
    "twink",
    "twinks",
    "upskirt",
    "voyeur",
    "wankz",
    "whore",
    "whores",
    "xhamster",
    "xnxx",
    "xvideos",
    "youporn",
];

/// Beginnings that stay adult whatever follows ("pornstar", "xxx1080p").
const PREFIXES: &[&str] = &["porn", "xxx", "hentai", "brazzers", "onlyfans", "creampie"];

/// Adult only when the words sit next to each other.
const PHRASES: &[&str] = &[
    "adult only",
    "ass fuck",
    "big ass",
    "big cock",
    "big dick",
    "blow job",
    "cum shot",
    "deep throat",
    "gang bang",
    "hand job",
    "one night stand sex",
    "sex with",
    "step sister sex",
];

/// apibay's adult categories are 500-599.
pub fn adult_category(category: &str) -> bool {
    category.len() == 3 && category.starts_with('5')
}

/// Digits and symbols standing in for letters, as in "p0rn".
fn unleet(word: &str) -> String {
    word.chars()
        .map(|c| match c {
            '0' => 'o',
            '1' => 'i',
            '3' => 'e',
            '4' | '@' => 'a',
            '5' | '$' => 's',
            other => other,
        })
        .collect()
}

fn adult_word(word: &str) -> bool {
    WORDS.contains(&word) || PREFIXES.iter().any(|p| word.starts_with(p))
}

/// Matches whole words, so "Analysis" or "Essex" are not caught. Used on
/// result titles and on the query itself.
pub fn adult_title(title: &str) -> bool {
    let lower = title.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '@' && c != '$')
        .filter(|w| !w.is_empty())
        .collect();
    if words
        .iter()
        .any(|w| adult_word(w) || adult_word(&unleet(w)))
    {
        return true;
    }
    let joined = format!(" {} ", words.join(" "));
    PHRASES.iter().any(|p| joined.contains(&format!(" {p} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_adult_titles_and_categories_only() {
        assert!(adult_title("Some.Show.XXX.1080p"));
        assert!(adult_title("[JAV] 326EVA-078"));
        assert!(!adult_title("Data Analysis in Essex"));
        assert!(!adult_title("Sex Education S01"));
        assert!(!adult_title("The.Sopranos.S01.1080p"));
        assert!(adult_title("p0rn comp"));
        assert!(adult_title("Pornstar.Weekend"));
        assert!(adult_title("big ass collection"));
        assert!(!adult_title("The Big Assignment"));
        assert!(!adult_title("Moby Dick"));
        assert!(!adult_title("The Naked Gun 1080p"));
        assert!(adult_category("505"));
        assert!(!adult_category("205"));
        assert!(!adult_category(""));
    }
}
