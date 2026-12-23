# Feature TODO

## New search providers

Checked on 2026-12-22.

- [ ] **Knaben** (top priority): aggregates several indexers and matches partial words (`ubunt`, `sopran`), so live search would work mid-word. Free JSON API, no key: <https://knaben.org/api/v1/>. It has its own adult filter (`hide_xxx`) to use alongside ours. No published rate limit found.
- [ ] **Nyaa**: anime. RSS feed at `https://nyaa.si/?page=rss&q=...`. Knaben already returns some Nyaa results, so check the overlap first.
- [ ] **Internet Archive**: public-domain and freely shared material. `advancedsearch.php` returns the torrent hash (`btih`).
- [ ] **Bitsearch**: second general index. The API answers, but the sample results showed 0 seeders.
- [ ] **YTS**: movies. Find the current address first (`yts.mx` did not respond, `yts.bz` redirects).

Each provider should get its own on/off setting under `[search]`, like `enable_apibay`, and go through the NSFW filter.
