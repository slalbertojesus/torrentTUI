# Feature TODO

## Search providers

Checked on 2026-12-23. A source is added only if the engine could fetch the torrent file for its search hits (top 4, 75 s each).

| Source | Fetched | State |
|---|---|---|
| Knaben | 4/4 | added |
| Nyaa | 3/4 | added |
| YTS | 3/4 | added |
| Bitsearch | 3/4 | added, off by default (200 requests a day) |
| TorrentGalaxy mirror | 3/4 | added |
| LimeTorrents | 2/4 | added |
| apibay | 2/4 | existing |
| torrents-csv | 2/4 | existing |

A larger run the same day (3 queries, top 6 hits, a second long try for failures) fetched 118 of 127 across these eight: apibay 18/18, Knaben 18/18, YTS 6/6, torrents-csv 17/18, Nyaa 12/13, Bitsearch 16/18, TorrentGalaxy 16/18, LimeTorrents 15/18.

Rejected: TorrentDownloads (1/4), Internet Archive and LibriVox (0/4; they depend on web seeds).

- [ ] Recheck the LibriVox and Internet Archive sources if the engine gains web seed support.

## Search input

- [x] Autocomplete: grey ghost text from past searches, then from titles seen this session; Tab accepts. Local only. Needs search history saved to disk, with a way to clear it.
- [x] "Did you mean": when a search finds little or nothing, ask Wikipedia for a spelling suggestion and show it above the results; one key runs it. Use the search proxy, respect the NSFW filter, and allow switching it off.
