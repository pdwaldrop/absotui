# Developing Absotui

Commands, release steps and architecture notes for working on this repository.

## Code comments

Do not litter code with comments. Comment only when it explains something that is not immediately apparent from the code, and keep every comment short and concise.

## What this is

Absotui is a TUI (terminal UI) client for Audiobookshelf, written in Rust with `ratatui`, currently in beta, maintained solo. See `README.md` for the feature list and `known_bugs.md` for known issues.

## Commands

```bash
cargo build              # debug build
cargo run                # run against the local dev config (see "Runtime config" below)
cargo run --release      # release build/run - what real installs use
cargo test                # unit tests (a handful exist, e.g. src/utils/convert_seconds.rs, src/utils/encrypt_token.rs, src/api/me/get_media_progress.rs)
cargo test <name>         # run a single test by name
cargo clippy --all-targets
cargo audit               # checks Cargo.lock against the RustSec advisory database (cargo install cargo-audit)
```

`.github/workflows/ci.yml` runs `cargo build`, `cargo test` and `cargo clippy --all-targets -- -D warnings -A clippy::too_many_arguments` (all `--locked`) on Linux and macOS for every push to `main` and every pull request - it's the only thing that runs the tests, since `release.yml` just builds. Run the same three commands yourself before pushing so `main` doesn't go red. (Pushes made with `GITHUB_TOKEN`, like `cut-release`'s version bump, don't trigger it.)

`.github/workflows/audit.yml` runs `cargo audit` every Monday and whenever `Cargo.lock` changes; a known vulnerability fails it, a warning (unmaintained or yanked crate) is only printed. Cover decoding is limited to JPEG, PNG, WebP, GIF and BMP (the `image` features in `Cargo.toml`) - that keeps the AVIF/EXR decoders, and the unmaintained `paste` crate behind them, out of the build; a test in `src/utils/cover_cache.rs` fails if one of those formats stops decoding.

### Actually exercising the app

`cargo build`/`clippy`/`test` verify compilation, not behavior. This app talks to a real Audiobookshelf server and shells out to a real `vlc`/`cvlc` (or `mpv`) binary - there's no mock server or fixture data. To manually verify a change, run `cargo run` in a `tmux` session (so you can send keys and capture panes non-interactively) against a real configured server; see git log for prior sessions doing this. Needs a server to sign in to - there's no way to run the app meaningfully without one.

### Cutting a release

1. Add a new entry to `src/utils/changelog.rs` (in-app changelog, shown in Settings). The *current* entry uses `format!(... v{VERSION} ...)` with `CARGO_PKG_VERSION` baked in dynamically - freeze that one to a plain string and add a new dynamic entry for the version being released. Commit and push to `main`. This part is still manual on purpose - it's real user-facing prose, not something to generate.
2. Run the `Cut Release` workflow (`.github/workflows/cut-release.yml`, `workflow_dispatch`) with a `bump` choice (patch/minor/major) and a one-line `summary`: `gh workflow run cut-release.yml -f bump=patch -f summary="..."`, or via the Actions tab. It computes the next version from `Cargo.toml` (dropping any `-beta`-style suffix - versions are plain `X.Y.Z` now), bumps `Cargo.toml`/`Cargo.lock`, commits, tags, pushes to `main`, fast-forwards `stable` to match (`hello_absotui.sh` installs from `stable`, not `main`), and creates the GitHub release.
3. Creating the release fires the existing `release.yml`, which builds Linux (aarch64/x86_64) and macOS (universal) binaries and attaches them along with a `SHA256SUMS.txt` generated from the actual uploaded assets (so the install script never has stale hardcoded checksums). It fires twice per release (both the `created` and `published` events match its trigger) - expected, not a bug. Each Linux target also gets packaged as an `absotui-<arch>.AppImage` with embedded update info, using a downloaded `appimagetool` - see its "Build AppImage" step for why cross-packaging aarch64 from an x86_64 runner doesn't need a native aarch64 runner (only the *runtime stub* has to match the target arch, not the tool doing the packaging).

`hello_absotui.sh`, `config.example.toml`, and `linux/absotui.{desktop,svg}` are served live from `stable` but verified against the latest release's frozen `SHA256SUMS.txt`, so a push to `stable` that touches any of them between releases would break every install/update ("Incorrect shasum"). `.github/workflows/sync-stable-assets.yml` prevents that by re-uploading the changed file and rewriting its manifest line whenever `stable` changes one of them - don't bypass it by editing release assets by hand.
4. `gh run watch <id> --exit-status` on the resulting run(s) to confirm the binaries actually landed (`gh release view vX.Y.Z --json assets`).
5. Bump the AUR draft in `packaging/aur-bin/` (Paul wants this on every release, no need to ask): set `pkgver`, take the checksums of any changed source (always the two tarballs; `config.example.toml`, the desktop file or the icon only when they changed) from the release's `SHA256SUMS.txt`, regenerate `.SRCINFO` with `makepkg --printsrcinfo`, build with `makepkg -f --nodeps` in a scratch copy to validate the checksums, then commit and push.
6. Publish the release to crates.io (Paul wants this on every release, no need to ask): after `git pull` puts `main` on the bump commit, `cargo publish --locked` from a clean tree. It needs Paul's crates.io token, already stored by his own `cargo login` (agents never handle the token); if `cargo publish` says there's no token, ask him to run `cargo login`. A published version can't be deleted, only yanked, so run `cargo publish --dry-run --locked` first. The package contents come from `include` in `Cargo.toml`.

## Architecture

### Entry point and main loop (`src/main.rs`)

Reads `.env` (for `ABSOTUI_SECRET_KEY`, used to encrypt the stored auth token with AES-256-GCM under an Argon2id-derived key - see `utils/encrypt_token.rs`, which also still reads the older `magic-crypt` format and upgrades it at startup) from the platform config dir, opens the sqlite DB, and loops running the `AppLogin` TUI until a default user exists. Once logged in, builds the main `App` (this does the initial round of API calls) and enters a manual render loop: `terminal.draw` every iteration, then wait (`tokio::select!`) for a terminal event from crossterm's `EventStream` (dispatched to `App::handle_key`), a wake-up, or a 250ms tick, and periodically call `refresh_podcast_home_if_stale()`. Wake-ups come from `utils::wake::wake_main_loop()`: every write through `open_db` fires it (sqlite `update_hook`), and code that hands a result to the UI some other way (a channel send, a cache file written) should call it too, otherwise the result waits for the next tick. While the `EventStream` exists, anything else that reads the terminal (`event::read`/`poll`, `cursor::position`, `Terminal::clear`) blocks on crossterm's reader lock - drop the stream first, as the `R` reload path does around the recovery screen, and use `clear_screen` instead of `Terminal::clear`. Status messages go through `utils::pop_up_message` (`pop_message` for a few seconds, `pop_progress` until `clear_message`), which only stores them; each render loop draws them (`render_status`), so nothing writes to the terminal behind ratatui's back. Pressing `R`, or switching libraries in Settings, fully reconstructs `App` via `App::new()` rather than mutating it in place - that's the only way most cross-cutting state gets refreshed.

If `is_vlc_running` (an sqlite flag, not part of `App`) is set, the loop renders `render_player` (`src/ui/player_tui.rs`) instead of the normal `App` widget - the player overlay and the main app are two independent render paths gated on that flag, not a variant of the same view.

### `App` (`src/app.rs`) - one large struct of parallel arrays

`App` is a single flat struct holding essentially all UI state - Continue Listening, Library, podcast episode list, search, settings, etc. Books and podcasts each get their own **parallel arrays** rather than a `Vec<Book>`/`Vec<Episode>`: e.g. for the podcast Home ("New & Unfinished") list, `_ids_cnt_list[i]`, `ids_ep_cnt_list[i]`, `subtitles_pod_cnt_list[i]`, `podcast_published_at_cnt_list[i]`, etc. all describe the same row `i`.

This is the most important thing to know before touching Home/Library list code: whenever the list is fetched, sorted, or reordered (see `reorder_podcast_lists`, `fetch_podcast_home_data`, `refresh_podcast_home_if_stale`), *every one* of these arrays must be permuted/populated together or they silently desync - symptoms range from wrong titles next to wrong progress bars to the selection cursor appearing to jump to a different row on its own (this happened for real - periodic refresh replaced the arrays without re-finding the selected row's new index). If you add a new per-row field, thread it through: the struct field, `PodcastHomeData`, `fetch_podcast_home_data`'s collection + sort, the initial-load site in `App::new`, `refresh_podcast_home_if_stale`, and `reorder_podcast_lists`.

Rendering is `impl Widget for &mut App` in `src/ui/tui.rs`, dispatching on the `AppView` enum to one `render_*` method per screen.

### `src/api/` - typed REST client

Thin `reqwest` + `serde` wrappers around the Audiobookshelf API, one file per endpoint, grouped by resource (`libraries/`, `library_items/`, `me/`, `sessions/`, `server/`). Each endpoint defines its **own** response structs (`Root`, `Episode`, `AudioFile`, etc.) matching that specific endpoint's JSON shape, even when another endpoint returns conceptually the same entity - e.g. `get_pod_ep.rs` and `get_library_perso_view_pod.rs` each have a separate `Episode`/`AudioFile` definition, because the two endpoints' JSON shapes differ. Don't assume structs are shared across endpoint files.

`src/api/utils/collect_*.rs` are the adapters between raw API responses (`Vec<Root>`) and the parallel-array shape `App` wants - most new per-row data starts as a new `collect_*` function here.

### `src/db/` - sqlite as settings/state store, not a relational model

`rusqlite` (bundled), used for durable per-user settings (one row per user, columns like `is_podcast_autoplay`, `speed_rate`) and the single current `listening_session` row - not a general data model. Every function in `crud.rs` goes through `open_db`, which reuses one connection per thread (and its cached prepared statements) rather than opening a fresh one per call - the render loop makes dozens of these a second, so opening each time was most of the idle CPU. They run synchronously (blocking) even though they're called from async code; there's no `spawn_blocking` wrapping it. Since the playback task and the UI share state only through this database, keep per-frame reads cheap.

### `src/player/` - VLC or mpv behind one `Player` enum, no library binding

`player/backend.rs` has `Player` (`Vlc` / `Mpv`), built from `[player] backend` in `config.toml` (default VLC; `Settings > Player` rewrites that line via `config::set_backend`, and the installer sets it on a fresh install). Everything that talks to the player goes through it - `launch`/`quit`/`poll`/`toggle_pause`/`seek_*`/`set_speed`/`change_volume` - so callers never branch on the backend themselves. `Player::quit` is the full stop (VLC also gets the macOS-only `pkill VLC` fallback); `Player::quit_gracefully` skips that fallback and is the one to use anywhere that isn't mid-playback cleanup, because `pkill VLC` would also kill a VLC the user has open on their own.

- **VLC** (`player/vlc/`): launches `cvlc`/`vlc` with `--extraintf rc --rc-host <addr>:<port>` and talks to it over the raw line-based TCP "remote control" protocol - not JSON, not the `vlc-rc` crate's own transport. A seek is `pause; seek N; play`, sent as one write (a paused VLC drops seeks sent in pieces); it always leaves VLC playing, so callers mark playback resumed (`Player::seek_resumes_playback`). Seeking a paused VLC any other way was tried and lost seeks or froze playback.
- **mpv** (`player/mpv.rs`): launches `mpv --no-video --keep-open=yes --input-ipc-server=<socket>` and talks JSON over a Unix socket in `$XDG_RUNTIME_DIR` (`0600`; the path must stay under 108 bytes). End of track is the `eof-reached` property, since `--keep-open` leaves the process alive.

`player/session.rs` (`PlayerSession`) wraps launch, track switching and polling with readiness waits instead of fixed sleeps, and reports `Playing(position)` / `Waiting` / `Finished` / `Closed` - the playback tasks drive that. `Waiting` means no position yet (still opening, or paused within a track's first second) and comes about once a second, so a task loop keeps handling chapter jumps, token refresh and Mark Finished meanwhile; a task's final `Finished` closes the player (`quit_gracefully`). `player/integrated/` builds higher-level playback state (position, current chapter, speed) on top of it.

Playback itself is **not** driven by the main render loop: `src/logic/handle_input/handle_l_*.rs` (book, podcast episode, podcast home) spawn a detached task that picks what to play and handles autoplay, and all of them play it through the one loop in `src/logic/playback/`. That task never touches the live `App` struct - it communicates purely through sqlite and the log file, which is why a full `App::new()` reinit (via `R` or the periodic podcast refresh) is how the UI picks up what it has been doing.

- `playback/run.rs` owns the player for one item: files of a split book, jumps, pauses, a broken stream (reopened; a stream that stops early is never "finished"). Every jump is a `request_seek` (`db/crud.rs`) that this loop carries out; nothing else may seek the player, because only the loop knows which file is open and that the player's next reports may still show the old position.
- `playback/progress.rs` owns the position: `ProgressTracker` syncs every 10 s, and 2 s after a pause or jump, in the background. Rule: the device listened to last wins. Never send a position the server already had from us, and check `has_moved_elsewhere` before sending an old one. While paused it looks for progress from other devices every 30 s (at once on `R`) and the bar follows; the player itself only goes there on resuming (`Held` in `run.rs`), because VLC can't seek without starting to play. After a pause or the computer's sleep nothing is synced until that check is answered (`before_break`). What can't be delivered goes in the `saved_progress` table and is sent at the next start or play.

### Runtime config and data

All paths come from `utils::paths`. Config dir: `~/.config/absotui/` (Linux) or `~/Library/Preferences/absotui/` (macOS), overridable via `XDG_CONFIG_HOME`. Contains `config.toml` (every key optional; created from the embedded `config.example.toml` by `utils::first_run` when missing - player/VLC connection and download settings; the UI always renders using the terminal's own color theme rather than any configurable palette), `.env` (`ABSOTUI_SECRET_KEY`, also generated when missing), `db.sqlite3` (both kept owner-only, `0600`, by `utils::private_files` at startup and when the database is created), `absotui.log` and `instance.lock`. Downloads are in the data dir (`~/.local/share/absotui/downloads`, macOS `~/Library/Application Support/absotui/downloads`, `XDG_DATA_HOME`) and covers in the cache dir (`~/.cache/absotui/covers`, macOS `~/Library/Caches/absotui/covers`, `XDG_CACHE_HOME`); `utils::migrate_dirs` moves both out of the config dir on startup for installs from before 0.14 and rewrites the download paths in the database. Scratch test setups have to override all three XDG variables, not only `XDG_CONFIG_HOME`. README's "What stays stable" section lists what 1.0 promises not to break (config keys, CLI and `ctl` surface and output, file locations, keys).
