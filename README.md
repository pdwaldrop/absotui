<h1 align="center">
  <img src="https://raw.githubusercontent.com/pdwaldrop/absotui/HEAD/linux/absotui.svg" width="75" valign="middle" alt="Absotui icon"> Absotui
</h1>

<p align="center">
  <strong>A fast, keyboard-driven terminal client for <a href="https://www.audiobookshelf.org/">Audiobookshelf</a>.</strong><br>
  Audiobooks and podcasts from your own server, right in your terminal.
</p>

<p align="center">
  <a href="https://github.com/pdwaldrop/absotui/releases/latest"><img src="https://img.shields.io/github/v/release/pdwaldrop/absotui?label=release&color=green&cacheSeconds=3600" alt="Latest release"></a>
  <a href="https://crates.io/crates/absotui"><img src="https://img.shields.io/crates/v/absotui?logo=rust&color=orange" alt="crates.io"></a>
  <a href="https://github.com/pdwaldrop/absotui/actions/workflows/ci.yml"><img src="https://github.com/pdwaldrop/absotui/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/pdwaldrop/absotui/actions/workflows/audit.yml"><img src="https://github.com/pdwaldrop/absotui/actions/workflows/audit.yml/badge.svg" alt="Security audit"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPLv3-blue.svg" alt="License: GPL v3"></a>
  <img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20(best--effort)-informational" alt="Platform: Linux, macOS (best-effort)">
  <a href="https://github.com/ratatui/awesome-ratatui"><img src="https://img.shields.io/badge/Awesome-Ratatui-e43716?style=flat&logo=rust&logoColor=white" alt="Awesome Ratatui"></a>
</p>

<p align="center">
  <a href="#features">Features</a> ·
  <a href="#installation">Installation</a> ·
  <a href="#getting-started">Getting started</a> ·
  <a href="#controlling-playback-from-outside-absotui">Playback control</a> ·
  <a href="#files-and-configuration">Configuration</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/pdwaldrop/absotui/HEAD/assets/demo.gif" alt="Absotui demo: browsing a library, chapters, stats and playback">
</p>

The name is "ABS" (Audiobookshelf) plus "TUI" (terminal user interface). Read it like "absolutely."

Absotui is written in Rust with [ratatui](https://ratatui.rs). It opens fast, uses next to no CPU while idle, stays quick with libraries of thousands of items, and plays audio through VLC or mpv.

## Features

**Listening**

- **Continue where you left off:** progress for books and podcast episodes stays in sync with your server, so you can switch between Absotui and the Audiobookshelf apps.
- **Chapters:** see a book's chapters inline under Continue Listening, with progress for each, and jump between them while playing.
- **Offline listening:** download any book or episode (<kbd>d</kbd>). A downloaded copy is used automatically, Auto Download can keep your current listens downloaded, and **Settings > Downloads** shows everything with its size so you can remove what you no longer need.
- **Per-item speed:** optionally keep a separate playback speed for each book or podcast (**Settings > Per-Item Speed**).
- **Your choice of player:** VLC or mpv. The installer asks, and you can switch any time in **Settings > Player**.

**Library and podcasts**

- **Podcast home:** one "New & Unfinished" list across all your shows, mark an episode finished with <kbd>F</kbd>, and autoplay into the next unfinished episode.
- **Manage subscriptions:** add a show by name or RSS URL (<kbd>A</kbd>) with cover art and a description as you browse results, or remove one (<kbd>C</kbd>) and choose whether to keep its downloaded files.
- **Browse your way:** Library, Collections, and series grouped in reading order (<kbd>S</kbd>), with search (<kbd>/</kbd>) everywhere, including within a show's episodes.
- **Listening stats:** streaks, a day-of-week chart, a year-long activity heat map, recent sessions, and your most-listened titles and authors.
- **Cover art in the terminal:** real images in Kitty, Ghostty, WezTerm and iTerm2, and a block-character fallback everywhere else.

**Integration**

- **Media keys and status bars:** Absotui is an MPRIS player on Linux, so headset buttons, `playerctl` and desktop media widgets work.
- **Scriptable:** `absotui ctl` controls playback from keybinds, scripts and status bars like Waybar.
- **SSO sign-in:** log in with a password or through your server's identity provider (OpenID Connect).
- **Fits your desktop:** uses your terminal's own color theme, shows what's playing in the window title, and has an app icon and launcher entry.
- **Built-in updates:** update or uninstall from **Settings > Update / Uninstall** or with `absotui --update`.

## Requirements

- An [Audiobookshelf](https://www.audiobookshelf.org/) server and an account on it
- Linux, or macOS on a best-effort basis (see [Platform support](#platform-support))
- [VLC](https://www.videolan.org/vlc/) (the default) or [mpv](https://mpv.io/) for playback
- A terminal with Unicode support. Kitty, Ghostty or WezTerm give the best results (see [Terminal compatibility](#terminal-compatibility))

## Installation

| Method | Best for | Updates |
|---|---|---|
| [Install script](#install-script-recommended) | Most people; also installs VLC or mpv and a launcher entry | `absotui --update` or in the app |
| [AppImage](#appimage-linux) | A single file you can run anywhere on Linux | AppImageUpdate / AppImageLauncher |
| [Cargo](#cargo) | Rust users | `cargo install absotui` |
| [From source](#from-source) | Development | `git pull` |

### Install script (recommended)

```bash
bash -c 'tmpfile=$(mktemp) && curl -LsSf https://raw.githubusercontent.com/pdwaldrop/absotui/stable/hello_absotui.sh -o "$tmpfile" && bash "$tmpfile" install && rm -f "$tmpfile"'
```

The script offers a prebuilt binary (recommended, installed to `/usr/local/bin`) or a build from source (installed to `~/.cargo/bin`). It asks which player to use, VLC (the default) or mpv, and installs it. To skip that question, set `ABSOTUI_PLAYER=vlc` or `ABSOTUI_PLAYER=mpv` before running it.

<details>
<summary>Update and uninstall</summary>

Update with `absotui --update`, from **Settings > Update / Uninstall**, or by quitting the app and running:

```bash
bash -c 'tmpfile=$(mktemp) && curl -LsSf https://raw.githubusercontent.com/pdwaldrop/absotui/stable/hello_absotui.sh -o "$tmpfile" && bash "$tmpfile" update && rm -f "$tmpfile"'
```

Uninstall with `absotui --uninstall`, or by quitting the app and running:

```bash
bash -c 'tmpfile=$(mktemp) && curl -LsSf https://raw.githubusercontent.com/pdwaldrop/absotui/stable/hello_absotui.sh -o "$tmpfile" && bash "$tmpfile" uninstall && rm -f "$tmpfile"'
```

</details>

### AppImage (Linux)

```bash
curl -LO https://github.com/pdwaldrop/absotui/releases/latest/download/absotui-x86_64.AppImage
chmod +x absotui-x86_64.AppImage
./absotui-x86_64.AppImage
```

On aarch64, use `absotui-aarch64.AppImage`. The AppImage doesn't bundle a player, so install VLC (`cvlc`) or mpv yourself; VLC is used by default, and you can switch in **Settings > Player**. It carries update information, so AppImageUpdate and AppImageLauncher find new releases on their own.

### Cargo

```bash
cargo install absotui            # build from crates.io
cargo binstall absotui           # or download the prebuilt binary
```

Install VLC or mpv for playback. Update by running the same command again; `absotui --update` only manages copies installed by the script and will tell you so.

### From source

```bash
git clone --branch stable --single-branch https://github.com/pdwaldrop/absotui
cd absotui
cargo run --release
```

Requires a recent stable Rust toolchain (edition 2024) and VLC or mpv. The `stable` branch is the latest release; `main` is where development happens and may be less stable. Update with `git pull` and run it again. The binary ends up in `target/release/absotui`.

On Windows, use any of the Linux methods inside [WSL 2](https://learn.microsoft.com/windows/wsl/install), which plays audio through WSLg.

## Getting started

Run `absotui`. The first run creates the config file and a random secret key that encrypts your saved login, then asks for your server address and account. Press <kbd>?</kbd> on any screen for the full list of keys.

| Key | Action |
|---|---|
| <kbd>j</kbd> <kbd>k</kbd> / arrows | Move up and down |
| <kbd>l</kbd> / <kbd>Enter</kbd> | Play, or open the selected item |
| <kbd>h</kbd> | Back |
| <kbd>Tab</kbd> | Next screen (Home, Library, Collections, Stats) |
| <kbd>/</kbd> | Search |
| <kbd>Space</kbd> | Pause / resume |
| <kbd>p</kbd> <kbd>u</kbd> | Forward / back 10 seconds |
| <kbd>P</kbd> <kbd>U</kbd> | Next / previous chapter |
| <kbd>O</kbd> <kbd>I</kbd> · <kbd>o</kbd> <kbd>i</kbd> | Speed up / down · volume up / down |
| <kbd>X</kbd> | Stop |
| <kbd>d</kbd> | Download, or remove a download |
| <kbd>R</kbd> | Refresh from the server |
| <kbd>s</kbd> | Settings |
| <kbd>?</kbd> | Keymap |
| <kbd>Q</kbd> / <kbd>Esc</kbd> | Quit |

### Signing in with SSO

If your Audiobookshelf server signs people in through an identity provider (authentik, Keycloak, and so on), Absotui can too. Enter your server address as usual. If the server offers SSO alongside passwords, leave the username empty; if it only offers SSO, Absotui goes straight to it. Your browser opens to your identity provider, and you're signed in when you come back.

**One-time setup for the server admin:** Absotui receives the sign-in on your own machine at `http://127.0.0.1/callback`. Add exactly that address under **Settings > Authentication > Allowed Mobile Redirect URIs** in Audiobookshelf. If the Audiobookshelf mobile app already signs in with SSO on your server, nothing else needs to change. Absotui shows the exact address if the server turns it down.

> [!WARNING]
> Don't use `*` (allow any address) in that list. It works, but it lets any address receive a sign-in, so a crafted link could hand someone's login to a stranger. Older Absotui versions used an address with a port number, which Audiobookshelf refuses to save; if you set `*` for that reason, replace it with the address above.

**On Linux,** Absotui usually can't listen on that address (port 80 needs extra permission), so after you sign in your browser shows a "can't connect" page. That's expected: copy the whole address from the browser's address bar and paste it into the box on the Absotui screen. Where Absotui can listen on port 80, it picks the sign-in up by itself. Over SSH, or on a machine without a browser, it works the same way: open the sign-in link Absotui shows in any browser, then paste the address the browser ends up on.

SSO uses the same OpenID support as the Audiobookshelf mobile app, so it needs a reasonably recent server.

## Controlling playback from outside Absotui

While Absotui is playing, you don't have to switch to its window to control it.

**Media keys and status bars (Linux):** Absotui registers as an MPRIS player while it plays, so media keys, Bluetooth headset buttons, `playerctl`, and the media widgets in desktop shells and bars (such as Waybar's `mpris` module) can pause, resume, seek and skip. Next and previous jump between chapters.

**From the command line:** `absotui ctl` sends a command to the running app, with either player:

```bash
absotui ctl play-pause      # also: play, pause, stop
absotui ctl seek 30         # forward 30 s; seek -10 goes back
absotui ctl next-chapter    # also: prev-chapter
absotui ctl speed-up        # also: speed-down, volume-up, volume-down
absotui ctl status          # what's playing; --format json or --format waybar
```

For example, a Waybar module:

```json
"custom/absotui": {
    "exec": "absotui ctl status --format waybar",
    "return-type": "json",
    "interval": 2,
    "on-click": "absotui ctl play-pause"
}
```

The module hides itself when nothing is playing, and its `class` is `playing` or `paused` for styling.

## Files and configuration

Absotui creates its config file and secret key itself if they're missing. All settings are optional; see [`config.example.toml`](config.example.toml) for what's available. Most settings, including the player, can be changed in the app under **Settings**.

| What | Linux | macOS |
|---|---|---|
| Config, login and log | `~/.config/absotui/` | `~/Library/Preferences/absotui/` |
| Downloads | `~/.local/share/absotui/downloads/` | `~/Library/Application Support/absotui/downloads/` |
| Cover cache | `~/.cache/absotui/covers/` | `~/Library/Caches/absotui/covers/` |

`XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_CACHE_HOME` are respected when set. The config folder holds:

- `config.toml`: configuration
- `.env`: the secret key that encrypts your saved login (readable only by you)
- `db.sqlite3`: settings, playback state and your saved login, encrypted with AES-256-GCM under a key derived from the secret (readable only by you)
- `absotui.log`: the log; it starts over at 5 MB and keeps the previous one as `absotui.log.old`
- `instance.lock`: lets copies of Absotui running at the same time leave each other's playback alone

The cover cache is kept under 200 MB and is safe to delete. The install script also adds `absotui.desktop` to `~/.local/share/applications` on Linux so you can start Absotui from your app launcher. Before 0.14, downloads and covers lived in the config folder; 0.14 moves them on its first start.

**On a computer you share with other people,** use mpv (**Settings > Player**). Absotui controls mpv through a socket only your user account can open. VLC is controlled through a network port on `localhost` instead, which has no password, so other people logged in to the same computer could pause or skip your playback. Absotui refuses a VLC `address` that other machines could reach unless you also set `allow_remote_control = true` under `[player]`.

## Terminal compatibility

Absotui works in any modern terminal. Cover art and the taskbar/dock icon depend on what your terminal supports:

| Terminal | Cover art | Taskbar/dock icon and title |
|---|:---:|:---:|
| **Kitty** | ✅ Full | ✅ |
| **Ghostty** | ✅ Full | ✅ |
| **WezTerm** | ✅ Full | ✅ |
| iTerm2 (macOS) | ✅ Full | — |
| Alacritty | Fallback¹ | ✅ |
| Foot | Fallback¹ | ✅ |
| Other | Fallback¹ | Terminal default |

<sub>¹ Cover art is drawn with Unicode block characters instead of a real image when the terminal doesn't support the Kitty graphics protocol, the iTerm2 image protocol or Sixel. Support is detected at startup.</sub>

Absotui uses your terminal's color theme, with accent colors taken from it for borders, the selection and key hints, so there's no separate theme to keep in sync.

## Platform support

Linux is the main platform. macOS is supported on a best-effort basis: it's built and unit-tested on every change, but not tried on real Mac hardware before a release, so reports from Mac users are very welcome. Windows is supported through WSL 2.

## What Absotui changes on your server

Absotui reads your library and syncs playback progress. The only other thing it changes on your server is podcast subscriptions: <kbd>A</kbd> adds a show (and downloads the episodes you pick), and <kbd>C</kbd> removes one. A "hard" remove also deletes the show's downloaded files, and it always asks first. Both need an Audiobookshelf account with permission to manage podcasts.

## Stability promises

From 1.0 on, these only change in a new major version (2.0); anything else is kept working when it's improved:

- **`config.toml`:** its keys and what they mean. Every key is optional. Values written by older versions (`cvlc = "1"`, `port = "1234"`) still read.
- **The command line:** `--update`, `--uninstall`, `--version`, and every `absotui ctl` command and option.
- **`absotui ctl` output and exit codes:** 0 when it worked, 1 when nothing is playing, the player couldn't be reached, or Absotui isn't set up yet (`status` exits 0 either way). `status --format json` and `--format waybar` keep their fields; new fields may be added.
- **File locations:** the folders listed under [Files and configuration](#files-and-configuration).
- **Keys:** the keys listed on the in-app Keymap screen (<kbd>?</kbd>). New keys may be added.

The look of the screens, log messages and the database layout can change in any release. These promises cover Linux fully and macOS on a best-effort basis.

## Roadmap

Absotui is actively developed by a single maintainer. See the [releases](https://github.com/pdwaldrop/absotui/releases) for what's new; the in-app changelog under **Settings** has the details.

Planned:

- An AUR package (`absotui-bin`), on hold until AUR registrations reopen
- A stable 1.0 release

## Contributing

Bug reports, ideas and code are all welcome. Check the [open issues](https://github.com/pdwaldrop/absotui/issues) and [known bugs](known_bugs.md) first, then read the [contributing guidelines](CONTRIBUTING.md). For security problems, see [SECURITY.md](SECURITY.md).

## Support the project

If Absotui is useful to you, you can [sponsor its development on GitHub](https://github.com/sponsors/pdwaldrop). It's entirely optional: Absotui stays free and open source either way.

## Credits

Absotui began as a fork of [Toutui](https://github.com/AlbanDAVID/Toutui) by [AlbanDAVID](https://github.com/AlbanDAVID), which was archived in December 2025. Thanks to the original author for getting it started. Toutui took its name from the French phrase "tout ouïe" ("all ears").

## License

Absotui is licensed under the [GNU General Public License v3.0](LICENSE).
