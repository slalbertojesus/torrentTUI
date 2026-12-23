# Feature TODO

## New search providers

Checked on 2026-12-22.

- [ ] **Knaben** (top priority): aggregates several indexers and matches partial words (`ubunt`, `sopran`), so live search would work mid-word. Free JSON API, no key: <https://knaben.org/api/v1/>. It has its own adult filter (`hide_xxx`) to use alongside ours. No published rate limit found.
- [ ] **Nyaa**: anime. RSS feed at `https://nyaa.si/?page=rss&q=...`. Knaben already returns some Nyaa results, so check the overlap first.
- [ ] **Internet Archive**: public-domain and freely shared material. `advancedsearch.php` returns the torrent hash (`btih`).
- [ ] **Bitsearch**: second general index. The API answers, but the sample results showed 0 seeders.
- [ ] **YTS**: movies. Find the current address first (`yts.mx` did not respond, `yts.bz` redirects).

Each provider should get its own on/off setting under `[search]`, like `enable_apibay`, and go through the NSFW filter.

## Ebooks and audiobooks

Checked on 2026-12-22.

- [ ] **Category switch in search** (All / Ebooks / Audiobooks), using categories the current and planned providers already have:

  | Provider | Audiobooks | Ebooks |
  |---|---|---|
  | apibay | `102` | `601` |
  | Knaben | `1003000` | `9001000` |

  torrents-csv sends no category, so leave it out of the book modes.
- [ ] **LibriVox via Internet Archive**: free public-domain audiobooks. `advancedsearch.php` with `collection:librivoxaudio` returns the torrent hash (`btih`).
- [ ] **Project Gutenberg**: public-domain ebooks. The third-party Gutendex API did not respond, and torrent availability is untested.

Lower priority, not verified against the sites' own documentation:

- **AudioBookBay**: no API found, so it would need scraping.
- **MyAnonamouse**: private and invite-only. Needs a membership; check its rules on automated access.
- **Anna's Archive**: no API details found.
