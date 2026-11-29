# torflix

Stream movies and shows in your terminal — search torrents, pick a file, and start watching in seconds.

Powered by [rqbit](https://github.com/ikatson/rqbit) (embedded BitTorrent engine) + mpv/vlc. No separate daemon required.

```
cargo install torflix
```

## Demo

No boxes, no pictures, no background of its own: torflix draws in your terminal's colours, so a transparent terminal stays transparent. Section names sit in the gutter, and the rule beside them lights up next to the row under the cursor.

```
 torflix                                                         ↓ 3.9 MiB/s

      search │  press any letter to search                          catalog
             │
      browse │  popular movies                                    50 titles
             │  The Odyssey  2026                                       4.3
             ┃  The End of Oak Street  2026                             3.0
             │  Heart of the Beast  2026                                3.3
             │  Project Hail Mary  2026                                 4.3

               enter open   tab next list   d download   f star   ? keys
```

A series opens as one page: what it is, what it's about, then every season in one list.

```
      series │  From
             │  2022 · 5 seasons · 51 min · Drama, Fantasy, Horror
             │  with Harold Perrineau, Catalina Sandino Moreno, David Alpay
             │
             │  A town with a hidden secret experiences strange occurrences
             │  that intensify at night. …
             │
    season 1 │    1  Long Day's Journey Into Night
             ┃    2  The Way Things Are Now
             │    3  Choosing Day
```

Downloads are grouped by where they are, and the one under the cursor opens up to show where it's going and how far each file has got.

```
 downloading ┃  Big Buck Bunny            ━━━━━━━━━━──────     64%      2m left
             │    ~/Downloads/torflix/Big Buck Bunny
             │    168.5/263.6 MiB downloaded · 3.9 MiB/s · 41 peers
             │    Big Buck Bunny.mp4      ━━━━━━━━━━──────     64%    263.3 MiB
             │    poster.jpg              ━━━━━━━━━━━━━━━━    100%    303.1 KiB
             │
        done │  The Night House (2020) [1080p] [BluRay]                 2.0 GiB
```

## How it works

torflix embeds [rqbit](https://github.com/ikatson/rqbit) directly — no daemon to install or manage. On startup it spins up a local BitTorrent engine that streams pieces on demand and exposes every file over HTTP with Range support. mpv or vlc connect to that URL and start playing within a few seconds of buffering. When the player exits, temp files are wiped automatically.

## Requirements

| Tool | Role | Required? |
|------|------|-----------|
| **mpv** | Media player | Recommended |
| **vlc** | Media player | Alternative to mpv |
| **Prowlarr** or **Jackett** | More torrent indexers | Optional — built-in search works without them |

Without a player, torrents are downloaded permanently to disk instead.

On **Windows**, VLC and mpv are often not in `PATH`. torflix checks the default install locations automatically (`%PROGRAMFILES%\VideoLAN\VLC\vlc.exe` etc). If detection still fails, set `TORFLIX_PLAYER` to the full path:

```powershell
$env:TORFLIX_PLAYER = "C:\Program Files\VideoLAN\VLC\vlc.exe"
```

## Quick start

```bash
torflix
```

Type your search query and press **Enter**. Results stream in as each indexer responds. Press **Enter** on a result to stream it, **d** to download permanently, **D** to download into a folder you pick, or **f** to preview the file list first.

Every download gets its own folder under the download directory, named after the title, so a season pack or a game with a dozen parts stays together instead of spilling loose.

Pass a magnet link, `.torrent` path, or torrent URL directly:

```bash
torflix "magnet:?xt=urn:btih:..."
torflix ~/Downloads/movie.torrent
```

Override the download directory for this session with `-d`:

```bash
torflix -d ~/Videos/torrents
torflix -d /mnt/nas/movies "magnet:?xt=urn:btih:..."
```

## Key bindings

### Home screen

| Key | Action |
|-----|--------|
| type | build search query |
| `Enter` | search |
| `Esc` | clear query |
| `Ctrl+U` | clear query |
| `Tab` | go to downloads view |
| `Ctrl+P` | switch what the box searches: torrents ↔ catalog |
| `↓` | move into the list below the search box |
| `Ctrl+J` | downloads (from any screen) |
| `Ctrl+H` | history (from any screen) |
| `/` | slash commands (`/browse`, `/favorites`, `/tv`, …) |
| `?` | toggle help |

### Search results

| Key | Action |
|-----|--------|
| `j` / `k` / `↑` / `↓` | navigate |
| `Enter` / `l` | stream selected result (temp dir, auto-deleted after playback) |
| `d` | download permanently to `~/Downloads/torflix/<title>/` |
| `D` | pick the folder to download into |
| `f` | preview file list before committing |
| `/` | open filter bar — type to narrow results by title substring |
| `o` | cycle sort: seeders → name → size |
| `s` | new search (back to home) |
| `Esc` / `h` | back to home |

### Filter bar (press `/` in search results)

| Key | Action |
|-----|--------|
| type | narrow results live |
| `Backspace` / `Ctrl+U` | edit / clear filter |
| `Enter` or `/` | close bar, keep filter applied |
| `Esc` | clear filter and close bar |

### File preview panel (press `f` in search results)

Fetches the torrent's file list from peers before you commit to streaming.

| Key | Action |
|-----|--------|
| `j` / `k` | navigate files |
| `Enter` / `l` | stream selected file |
| `d` | download whole torrent to disk |
| `D` | pick the folder to download it into |
| `o` | sort files: name → size |
| `f` / `Esc` | close preview |

### Downloads view (press `Tab` from home)

| Key | Action |
|-----|--------|
| `a` | add magnet link, URL, or `.torrent` path |
| `j` / `k` | navigate |
| `Enter` / `l` | open file list |
| `Space` | pause / resume |
| `d` | remove — asks whether to delete the files too |
| `D` | remove, with deleting the files already chosen |
| `s` / `Esc` | back to home / search |
| `Tab` / `H` | go to history |
| `q` | quit (asks whether to keep downloads going in the background) |
| `Q` | quit and stop background downloads |

### Files view

| Key | Action |
|-----|--------|
| `j` / `k` | navigate |
| `Enter` / `l` | stream selected file |
| `p` | play all files as playlist |
| `Esc` / `h` | back |

### History view (press `Tab` from downloads)

Everything you stream or download is remembered, newest first.

| Key | Action |
|-----|--------|
| `j` / `k` | navigate |
| `Enter` / `l` | stream it again |
| `d` | download permanently |
| `D` | pick the folder to download into |
| `x` | remove from history |
| `Tab` / `Esc` | back to home |

History is stored in `~/.local/share/torflix/history.json` (`%LOCALAPPDATA%\torflix` on Windows).

## Search backends

torflix picks the first available backend automatically:

1. **Prowlarr** — if `TORFLIX_PROWLARR_URL` is set (aggregates dozens of indexers)
2. **Jackett** — if `TORFLIX_JACKETT_URL` is set
3. **Built-in scraper** (default) — searches Knaben, apibay, TorrentsCSV, Nyaa, TorrentGalaxy, and 1337x in parallel. No config required.

All 6 built-in sources run concurrently and results appear as each one finishes.

## Prowlarr setup (optional but recommended)

Prowlarr aggregates dozens of indexers. Once running, torflix uses it automatically.

```bash
# Install (Linux — follow https://wiki.servarr.com/prowlarr/installation for other platforms)
bash <(curl -fsSL https://raw.githubusercontent.com/Servarr/Wiki/master/servarr/servarr-install-script.sh)
```

1. Open `http://127.0.0.1:9696` → **Indexers → Add Indexer**, add what you want
2. Go to **Settings → General**, copy your **API Key**
3. Set env vars:

```bash
# bash/zsh — add to ~/.bashrc or ~/.zshrc
export TORFLIX_PROWLARR_URL="http://127.0.0.1:9696"
export TORFLIX_PROWLARR_APIKEY="your_api_key_here"
```

```fish
# fish — add to ~/.config/fish/config.fish
set -gx TORFLIX_PROWLARR_URL "http://127.0.0.1:9696"
set -gx TORFLIX_PROWLARR_APIKEY "your_api_key_here"
```

## Environment variables

| Variable | Default | Description |
|----------|---------|-------------|
| `TORFLIX_PROWLARR_URL` | — | Prowlarr base URL |
| `TORFLIX_PROWLARR_APIKEY` | — | Prowlarr API key |
| `TORFLIX_JACKETT_URL` | — | Jackett base URL |
| `TORFLIX_JACKETT_APIKEY` | — | Jackett API key |
| `TORFLIX_OMDB_KEY` | — | [OMDb API key](https://www.omdbapi.com/apikey.aspx) for IMDb + RT ratings |
| `TORFLIX_PLAYER` | auto | Player override (e.g. `mpv --fullscreen`) |
| `TORFLIX_DOWNLOAD_DIR` | `~/Downloads/torflix` | Permanent download directory (also settable per-session with `-d <path>`, or in `/settings`) |
| `TORFLIX_RQBIT_URL` | `http://127.0.0.1:3030` | rqbit API URL (if running externally) |

## Ratings (optional)

Set `TORFLIX_OMDB_KEY` to show IMDb and Rotten Tomatoes scores for your search queries.

1. Go to https://www.omdbapi.com/apikey.aspx — choose the **Free** tier
2. Activate the key from your email
3. Set `TORFLIX_OMDB_KEY=your_key_here` in your shell config

## Streaming vs downloading

Each download gets its own folder named after the title — `~/Downloads/torflix/Inception (2010)/…` — so multi-file torrents don't spill into the download directory.

**With a player (mpv or vlc):**
- Files land in a temp dir under `/tmp/torflix-*`
- Playback starts after a few seconds of buffering
- Temp files are deleted when the player exits

**Without a player:**
- Torrent downloads permanently to `TORFLIX_DOWNLOAD_DIR`
- Track progress in the downloads view (`Tab`)

When streaming from a multi-file torrent (a season pack, say), torflix fetches only the episode you're watching, so the rest of the pack doesn't compete with it for peers and bandwidth.

**Loading progress**: from the moment you press Enter until the movie is on screen, the status bar shows how far along it is — `⧗ loading 37% · finding peers · 12 peers, 1.2 MiB/s — Inception (2010)` — and once the first frame is up it shows where you are, `▶ 12:34 / 2:28:00`, at the right (or `❚❚` paused, `⧗ buffering` when it's waiting on data). Finding peers can't be measured, so the number creeps along through it; it only reaches 100% when mpv is actually playing. VLC doesn't report back, so with VLC it shows playing as soon as the player opens.

## Catalog mode, subtitles & resume

Press `Ctrl+P` on the home screen to search the **catalog** instead of torrent indexers. It uses [Stremio addons](https://github.com/Stremio/stremio-addon-sdk): titles, summaries and ratings come from Cinemeta, and a series opens with its summary and every season's episodes in one list.

**A whole season at once**: on a series, put the cursor on any episode of the season you want and press `S`. torflix lists the torrents that hold that whole season (`S02`, `Season 2`, `S01-S05`, `Complete Series`), from your stream addons and the torrent sites both. `d` downloads every episode into one folder, `Breaking Bad S02`, and `D` lets you pick where. `Enter` streams the pack from its first episode, and `t` searches the torrent sites for `<show> S02` if nothing turns up.

**Top rated movies** are ranked by their Letterboxd score, the number shown beside each one, not by Cinemeta's IMDb order. The list appears straight away and reorders a few seconds later, once every score is in. Scores are cached for a week, so after that it opens already sorted. Top rated *series* keep Cinemeta's order, since Letterboxd rates films and most shows have no score there.

### Your Letterboxd watchlist

```
/letterboxd <username>
```

Adds your watchlist as a list on the home row, after Cinemeta's own — `Tab` cycles to it. `/sync` fetches it again; otherwise it's kept for six hours.

Letterboxd's write API is invite-only, but a public watchlist is ordinary HTML: `letterboxd.com/<user>/watchlist/page/<n>/` lists 28 films a page, each carrying its name, year and slug in the markup. That's enough to find the film in Cinemeta afterwards, so a watchlist of 650 films costs 23 gzipped pages (~23 KB each) and no per-film request. Each film is then matched to a real title in the background, but only for the films near the cursor, so the rest of the list costs nothing until you scroll to it. The year settles which *Carrie* you meant.

Once matched, a watchlist film behaves like any other title: Letterboxd rating, `Enter` for streams, `d` / `D` to download. It's read-only — torflix can't tick films off your list — and the watchlist has to be public, or Letterboxd returns a 404 and torflix says so.

### Choosing where a download goes

`D` opens a folder picker rather than a prompt to type a path: the folders inside the download folder, one per line, with the folder you're standing in as the first row. `↑↓` moves, `Enter` or `→` goes into a folder, `←` goes back up, `u` takes the folder on screen whatever is highlighted, and the five folders used most recently are offered at the top until you walk somewhere. `t` still gives you the text prompt if you would rather type, and `Esc` cancels. The download gets its own folder inside whichever one you choose, and that folder becomes the download folder: a plain `d` downloads there from then on, until `D` picks another (or `/settings` changes it).

Each title in a list carries its **Letterboxd** rating out of five, in green, and so does a title's page. Letterboxd has no public API, so torflix does what [digital-drop-movies](https://digital-drop-movies.netlify.app/) does: `letterboxd.com/imdb/<id>/` redirects to the film's page, which embeds its `ratingValue` and `ratingCount` as JSON-LD. The page is ~310 KB, but gzipped it's about 43 KB — so it is asked for compressed, fetched only for titles near the cursor (at most six at a time), and cached for a week under `~/.cache/torflix/letterboxd`.

| Key (details view) | Action |
|-----|--------|
| `↑` `↓` | move through the episodes, season after season |
| `Enter` | find sources for the episode → play a source |
| `Esc` | back from the sources to the episodes, then out |
| `f` | star / unstar |
| `d` | download the selected stream |
| `D` | pick the folder to download it into |
| `t` | search the torrent indexers for this title instead |

On the catalog list itself, `d` downloads a movie's best stream without opening it first, and `D` does the same after asking where to put it. A series has no single thing to download, so open it and pick an episode.

**Streams** come from stream addons you install yourself: `/addons`, then `a` and paste the addon's manifest URL. Torrent streams play through the built-in engine, fetching only the file you picked; direct HTTP streams go straight to the player with any headers the addon requires. torflix doesn't ship with a stream addon.

**Subtitles** are fetched from OpenSubtitles (installed by default, plus any subtitle addons you add) in your chosen language, while the video is still loading. A subtitle is only in sync with the release it was timed to, so torflix ranks them: same release group first, then the same kind of source (BluRay rips together, WEB-DL and WEBRip together), then the 23.976 fps that BluRay and WEB releases use. Subtitles made for cam/telesync copies go last. mpv gets the best few, with the top one selected:

| Key in mpv | |
|-----|--|
| `j` | next subtitle, if the current one is out of sync |
| `z` / `x` | shift subtitle timing earlier / later |

Sometimes no properly timed subtitle exists — early on, OpenSubtitles often only has cam-copy subtitles for a movie — and shifting with `z`/`x` is the only fix. VLC gets just the best match. Change the language or turn subtitles off in `/settings`.

**Resume**: when you watch in mpv, torflix remembers where you stopped and picks up from there next time — for catalog streams, torrent search results and files in the downloads view alike. VLC resumes from positions recorded in mpv but can't record them itself.

### Commands

Type these in the home search box:

| Command | |
|---------|--|
| `/browse` | popular and top-rated movies & series (`b` cycles lists) |
| `/favorites` | titles you've starred |
| `/history` | everything you've watched or downloaded |
| `/downloads` | torrents in progress |
| `/tidy` | move finished downloads that landed loose into a folder each |
| `/letterboxd <user>` | show that Letterboxd watchlist on the home row |
| `/sync` | fetch the watchlist again rather than using the saved copy |
| `/tv` | live TV from M3U playlists — `a` add a URL or file, `/` filter, `m` manage |
| `/addons` | install, enable or remove Stremio addons |
| `/settings` | player, subtitle language, download folder, default search |
| `/help`, `/quit` | |

Settings live in `~/.config/torflix/` (`config.json`, `addons.json`, `tv.json`); favorites, history and resume positions in `~/.local/share/torflix/`. Environment variables such as `TORFLIX_PLAYER` still take precedence.

### Why playback starts when it does

Pressing Enter on a stream does this: add the magnet to the engine, wait for its metadata (the file list) to come back from peers, pick the biggest video file, then start the player pointed at a local HTTP URL the engine serves. The engine fetches the pieces the player asks for, so playing starts long before the download finishes.

Almost all of the wait is **metadata resolution** — a magnet link carries no file list, so the swarm has to be found first. That is 1–10 seconds on a healthy torrent and can be much worse on a thin one; torflix gives up after 60. Everything else is small: the engine accepts the magnet in about 0.1s, the first megabyte usually arrives in under 2, and mpv shows a frame 0.3s after it starts. Seeking is cheap — a request for the end of a 545 MiB torrent was served in 0.1s, pulling 1 MiB, so skipping ahead doesn't mean downloading everything in between.

Two things torflix does to keep its own overhead out of the way: mpv is started with `--no-ytdl`, since it would otherwise spend a third of a second working out whether a local URL needs youtube-dl, and subtitles are no longer waited for — mpv starts at once with an IPC socket and the subtitle tracks are added over it whenever the lookup finishes. (VLC can only take subtitles at startup, so it still waits up to 4 seconds for them.)

## Background downloads

Downloads survive quitting. Press `q` with downloads still running and torflix asks:

- **`y`** — keep downloading in the background. A headless engine takes over, and stops itself once everything has finished.
- **`n`** — quit now. Unfinished downloads pause and resume where they left off the next time you open torflix.

If the engine torflix attached to goes away — the daemon finishing, or being killed — torflix notices and starts one of its own rather than sitting there saying OFFLINE.

**Closing the terminal counts as `y`.** A terminal window closing sends SIGHUP, and a logout or `kill` sends SIGTERM; torflix catches both, hands whatever is still downloading to the background engine and exits cleanly, rather than taking the engine down with it. Nothing is lost if you simply close the window on it.

Open torflix again while background downloads are running and it connects to them, so you can keep watching progress. To stop them:

```bash
torflix --stop
```

or press `Q` in the downloads view.

## Notes

- Only stream content you have the rights to — Blender open movies, Linux ISOs, public-domain films, and legitimately distributed content all work great.
- Well-seeded torrents buffer in a few seconds. Poorly-seeded ones may take longer.
- If your ISP blocks torrent sites (common in India, UK, and others), use a VPN or set up Prowlarr with private indexers.
