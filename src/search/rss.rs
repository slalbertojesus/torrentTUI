//! Just enough RSS reading for the indexers that only offer a feed. Not an XML
//! parser: it picks flat tags out of `<item>` blocks.

/// The inside of every `<item>`.
pub fn items(body: &[u8]) -> Result<Vec<String>, String> {
    let text = String::from_utf8_lossy(body);
    // A challenge or error page is HTML, not a feed.
    if !text.contains("<rss") {
        return Err("invalid response".to_string());
    }
    Ok(text
        .split("<item>")
        .skip(1)
        .filter_map(|chunk| chunk.split_once("</item>"))
        .map(|(item, _)| item.to_string())
        .collect())
}

/// The text of `<name>...</name>`, unwrapped from CDATA and entities.
pub fn tag(item: &str, name: &str) -> Option<String> {
    let (_, rest) = item.split_once(&format!("<{name}>"))?;
    let (value, _) = rest.split_once(&format!("</{name}>"))?;
    let value = value.trim();
    Some(
        match value
            .strip_prefix("<![CDATA[")
            .and_then(|v| v.strip_suffix("]]>"))
        {
            Some(raw) => raw.to_string(),
            // `&amp;` last, so "&amp;lt;" stays "&lt;".
            None => value
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&#34;", "\"")
                .replace("&#39;", "'")
                .replace("&apos;", "'")
                .replace("&amp;", "&"),
        },
    )
}

/// `Tue, 01 Dec 2026 03:54:45 -0000` (weekday optional) to Unix seconds. The
/// offset is ignored: the table only shows age in coarse units.
pub fn unix_seconds(date: &str) -> Option<u64> {
    let date = date.split_once(", ").map_or(date, |(_, rest)| rest);
    let mut parts = date.split_whitespace();
    let day: u64 = parts.next()?.parse().ok()?;
    let name = parts.next()?;
    let month = 1 + [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ]
    .iter()
    .position(|&m| m == name)?;
    let year: u64 = parts.next()?.parse().ok()?;
    let time = parts.next()?;
    super::knaben::unix_seconds(&format!("{year:04}-{month:02}-{day:02}T{time}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_items_tags_and_dates() {
        let body = b"<rss><channel><title>x</title><item><title>A &amp; B</title><c><![CDATA[<raw>]]></c></item></channel></rss>";
        let items = items(body).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(tag(&items[0], "title").as_deref(), Some("A & B"));
        assert_eq!(tag(&items[0], "c").as_deref(), Some("<raw>"));
        assert_eq!(tag(&items[0], "missing"), None);
        assert_eq!(unix_seconds("Thu, 01 Jan 1970 00:00:10 -0000"), Some(10));
        assert_eq!(unix_seconds("01 Jan 1970 00:01:00 +0200"), Some(60));
        assert_eq!(unix_seconds("yesterday"), None);
    }
}
