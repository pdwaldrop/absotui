[![GitHub release](https://img.shields.io/github/v/release/pdwaldrop/absotui?label=Latest%20Release&color=green&cacheSeconds=3600)](https://github.com/pdwaldrop/absotui/releases/latest)
[![crates.io](https://img.shields.io/crates/v/absotui?logo=rust&color=orange)](https://crates.io/crates/absotui)
[![Release](https://github.com/pdwaldrop/absotui/actions/workflows/release.yml/badge.svg)](https://github.com/pdwaldrop/absotui/actions/workflows/release.yml)
[![CI](https://github.com/pdwaldrop/absotui/actions/workflows/ci.yml/badge.svg)](https://github.com/pdwaldrop/absotui/actions/workflows/ci.yml)
[![Security audit](https://github.com/pdwaldrop/absotui/actions/workflows/audit.yml/badge.svg)](https://github.com/pdwaldrop/absotui/actions/workflows/audit.yml)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-CE422B?style=flat&logo=rust&logoColor=white)](https://www.rust-lang.org/)
![Platform](https://img.shields.io/badge/platform-Linux%20%7C%20macOS%20(best--effort)-informational)
[![Awesome Ratatui](https://img.shields.io/badge/Awesome-Ratatui-e43716?style=flat&logo=rust&logoColor=white)](https://github.com/ratatui/awesome-ratatui)

<h1 align="center">
  <img src="https://raw.githubusercontent.com/pdwaldrop/absotui/HEAD/linux/absotui.svg" width="75" valign="middle" alt="Absotui icon"> Absotui
</h1>
<p align="center">
    <strong>"ABS" (Audiobookshelf) + "TUI" (terminal user interface)</strong><em> — read it like "absolutely."</em>
</p>

<p align="center">
    <img src="https://raw.githubusercontent.com/pdwaldrop/absotui/HEAD/assets/demo.gif" alt="📖 Demo">
</p>

<p align="center">
    A fast, keyboard-driven terminal client for your self-hosted <a href="https://www.audiobookshelf.org/">Audiobookshelf</a> server.
    Browse by library, series, or collection, and navigate chapters.
</p>

<p align="center">
  <a href="#-features">Features</a> •
  <a href="#-installation">Installation</a> •
  <a href="#%EF%B8%8F-roadmap">Roadmap</a> •
  <a href="#-notes">More info</a>
</p>

---

## ✨ Features

Absotui is a minimalist TUI built in Rust, for both audiobooks and podcasts. It opens fast, barely touches your CPU while it's just sitting there, and stays quick even with a huge library.

- **Podcast home:** one "New & Unfinished" list across all your shows, instant mark-as-finished (<kbd>F</kbd>), and auto-play straight into the next unfinished episode
- **Manage podcast subscriptions:** add a show by name or a direct RSS URL (<kbd>A</kbd>), with cover art and a description shown as you browse the results, or remove one (<kbd>C</kbd>) and choose whether to keep or delete its downloaded files. It's all done from Library, with no separate screen
- **Browse libraries:** flip through your Library, or jump to Collections and series (grouped, in sequence order) with <kbd>Tab</kbd>/<kbd>S</kbd>
- **Listening stats:** a Stats page with streaks, a day-of-week chart, a year-long activity heat-map, recent sessions, and top lists for what and who you listen to most
- **Stream or listen offline:** download (<kbd>d</kbd>) any book or episode for offline listening. A downloaded copy is used automatically when you have one, and Auto Download can keep your current listens downloaded for you. Settings > Downloads lists everything you've downloaded, with sizes, and removes what you no longer need
- **Cover art in your terminal:** book and episode artwork shown inline (Kitty/Ghostty/Sixel/iTerm2 terminals)
- **Chapter navigation:** browse a book's chapter list inline in Continue Listening, with progress for each chapter
- **Control it from outside:** media keys, headset buttons and status bars work through MPRIS on Linux, and `absotui ctl` drives playback from keybinds and scripts. See [Controlling playback from outside Absotui](#%EF%B8%8F-controlling-playback-from-outside-absotui)
- **Desktop integration:** a custom app icon, a taskbar/dock icon on supported terminals, and a window title showing what's playing
- **Uses your terminal's colors:** follows your terminal color scheme/theme
- **In-app updates:** Settings > Update / Uninstall runs the install flow without leaving the app
- **Pick your player:** VLC or mpv, whichever you like better. The installer asks, and you can switch any time in Settings > Player
- **Per-item playback speed:** optionally (Settings > Per-Item Speed) save a separate speed for each book or podcast instead of sharing one across everything
- **Progress sync:** keeps audiobook and podcast episode progress in sync with your server
- **SSO sign-in:** log in with a username and password, or through your server's identity provider (OpenID Connect). See [Signing in with SSO](#-signing-in-with-sso)

---

## 📌 Project status
Actively developed, single-maintainer project. Absotui reads your library and syncs playback progress, and the only other thing it changes on your server is podcast subscriptions: <kbd>A</kbd> adds a show (and downloads the episodes you pick) and <kbd>C</kbd> removes one. A "hard" remove also deletes that show's downloaded files, and it always asks first. Both need an Audiobookshelf account with permission to do that. Check [known bugs](known_bugs.md) or [open an issue](https://github.com/pdwaldrop/absotui/issues) if something looks off.

---

## 🚀 Installation

Absotui runs on Linux and macOS. Linux is the main platform; macOS support is best-effort, since it's built and unit-tested on every change but never tried on real Mac hardware before a release. Reports from Mac users are very welcome. On Windows, install it inside [WSL 2](https://learn.microsoft.com/windows/wsl/install) with any of the Linux methods below; WSL 2 plays audio through WSLg.

### ⚡ Easy installation (install script)

**Run the following in your terminal, then follow the on-screen instructions:**

```bash
bash -c 'tmpfile=$(mktemp) && curl -LsSf https://raw.githubusercontent.com/pdwaldrop/absotui/stable/hello_absotui.sh -o "$tmpfile" && bash "$tmpfile" install && rm -f "$tmpfile"'
```

The installer asks which player to use, VLC (the default) or mpv, and installs that one. You can switch later in **Settings > Player** (the other player has to be installed). To skip the question, set `ABSOTUI_PLAYER=vlc` or `ABSOTUI_PLAYER=mpv` before running it.

#### Update
Run `absotui --update`, or quit the app and run the following in your terminal:

```bash
bash -c 'tmpfile=$(mktemp) && curl -LsSf https://raw.githubusercontent.com/pdwaldrop/absotui/stable/hello_absotui.sh -o "$tmpfile" && bash "$tmpfile" update && rm -f "$tmpfile"'
```

#### Uninstall
Run `absotui --uninstall`, or quit the app and run the following in your terminal:

```bash
bash -c 'tmpfile=$(mktemp) && curl -LsSf https://raw.githubusercontent.com/pdwaldrop/absotui/stable/hello_absotui.sh -o "$tmpfile" && bash "$tmpfile" uninstall && rm -f "$tmpfile"'
```

#### Files installed
In `/usr/local/bin` (option 1, from install script) or `~/.cargo/bin` (option 2, from install script):
- `absotui` — the binary file

In `~/.config/absotui` (Linux) or `~/Library/Preferences/absotui` (macOS), or `$XDG_CONFIG_HOME/absotui` when that is set:
- `.env` — contains the secret key that encrypts your saved login (kept readable only by you)
- `config.toml` — configuration file
- `absotui.log` — log file (it starts over at 5 MB, and the last one is kept as `absotui.log.old`)
- `db.sqlite3` — SQLite database file (settings, progress, and your saved login, which is encrypted with AES-256-GCM under a key derived from the secret; kept readable only by you)
- `instance.lock` — lets copies of Absotui running at the same time leave each other's playback alone

In `~/.local/share/absotui` (Linux) or `~/Library/Application Support/absotui` (macOS), or `$XDG_DATA_HOME/absotui`:
- `downloads/` — books and podcast episodes downloaded for offline playback (only appears once you download something)

In `~/.cache/absotui` (Linux) or `~/Library/Caches/absotui` (macOS), or `$XDG_CACHE_HOME/absotui`:
- `covers/` — cover art, fetched as you browse and kept under 200 MB; safe to delete

Absotui creates `config.toml` and the secret key itself if they're missing. Before 0.14 the downloads and covers lived in the config folder; the first start of 0.14 moves them.

In `~/.local/share/applications` (Linux):
- `absotui.desktop` — lets you launch Absotui from a launcher app

### 📦 AppImage (Linux)

Download it, make it executable, and run it:

```bash
curl -LO https://github.com/pdwaldrop/absotui/releases/latest/download/absotui-x86_64.AppImage
chmod +x absotui-x86_64.AppImage
./absotui-x86_64.AppImage
```

Playback needs VLC (`cvlc`) or mpv installed on your system. The AppImage doesn't bundle either (the install script above installs the one you pick).  
VLC is used by default. To use `mpv` instead, switch it in **Settings > Player** (or set `backend = "mpv"` under `[player]` in `config.toml`).

On aarch64, use `absotui-aarch64.AppImage` instead. The AppImage includes update information, so AppImageUpdate and AppImageLauncher can find new releases on their own. It's separate from the install script above, so use whichever you prefer.

### 🦀 Install with Cargo

```bash
cargo install absotui
```

Then run `absotui`. The first run creates the config file and a random key that encrypts your saved login.

Playback needs VLC (the default) or mpv installed; switch in **Settings > Player**. Update with `cargo install absotui` again (or `cargo binstall absotui` for a prebuilt binary); `absotui --update` and Settings > Update tell you to, since they only manage copies the install script put there.

<details>
<summary><h3>🔧 Install from source</h3></summary>

**Requirements:** `Rust`, `VLC` (default) or `mpv` (switch in **Settings > Player**, or set `backend = "mpv"` under `[player]` in `config.toml`)

<sub>Optional (VLC only): the `cvlc_term` config setting (off by default) opens a terminal to control `cvlc` directly, which additionally needs the `kitty` terminal installed.</sub>

Note: `main` might be unstable — prefer `git clone --branch stable --single-branch https://github.com/pdwaldrop/absotui` if you want the last stable release.

```bash
git clone https://github.com/pdwaldrop/absotui
cd absotui/
cargo run --release
```

The first run creates `config.toml` and the secret key that encrypts your saved login.

#### Update
When a new release is available:
```bash
git pull https://github.com/pdwaldrop/absotui
cargo run --release
```

#### Notes
Run the binary directly:
```bash
cd target/release
./absotui
```

Files installed — same as above.

</details>

### 🔑 Signing in with SSO

If your Audiobookshelf server signs people in through an identity provider (authentik, Keycloak, ...), Absotui can too. Enter your server address as usual. If the server offers SSO next to passwords, leave the username empty; if it only offers SSO, Absotui goes straight to it. Your browser opens to your identity provider and you're signed in when you come back.

**One-time setup for the server admin:** Absotui receives the sign-in on your own machine, at `http://127.0.0.1/callback`. Audiobookshelf only accepts addresses it's been told about, so add exactly that one under **Settings > Authentication > Allowed Mobile Redirect URIs**. If the Audiobookshelf mobile app already signs in with SSO on your server, nothing needs to change on the identity provider's side. Absotui tells you the exact address if the server turns it down.

Don't use `*` (allow any address) for this. It works, but it lets any address receive a sign-in, so a crafted link could hand someone's login to a stranger. Older Absotui versions used an address with a port number, which Audiobookshelf refuses to save; if you set `*` for that reason, replace it with the address above.

**On Linux,** Absotui usually can't listen on that address (it uses port 80, which needs extra permission), so after you sign in your browser shows a "can't connect" page. That's expected: copy the whole address from the browser's address bar and paste it into the box on the Absotui screen. Where Absotui can listen there, it picks the sign-in up by itself.

Running over SSH, or on a machine without a browser? Same idea: Absotui shows the sign-in link. Open it in any browser, then paste the address the browser ends up on.

This uses the same OpenID support as the Audiobookshelf mobile app, so it needs a reasonably recent server.

### 🎛️ Controlling playback from outside Absotui

While Absotui is playing something, you don't have to switch to its window to control it.

**Media keys and status bars (Linux):** Absotui shows up as an MPRIS player while it's playing, so media keys, Bluetooth headset buttons, `playerctl` and the media widgets in desktop shells and bars (Waybar's `mpris` module, for example) can pause, resume, seek and skip chapters. Next and previous jump between chapters.

**From the command line:** `absotui ctl` sends a command to the running app:

```bash
absotui ctl play-pause      # also: play, pause, stop
absotui ctl seek 30         # forward 30 s; seek -10 goes back
absotui ctl next-chapter    # also: prev-chapter
absotui ctl speed-up        # also: speed-down, volume-up, volume-down
absotui ctl status          # what's playing; --format json or --format waybar
```

It works with either player. For example, a Waybar module:

```json
"custom/absotui": {
    "exec": "absotui ctl status --format waybar",
    "return-type": "json",
    "interval": 2,
    "on-click": "absotui ctl play-pause"
}
```

The module hides itself when nothing is playing, and its `class` is `playing` or `paused` for styling.

---

## 🧱 What stays stable

From 1.0 on, these only change in a new major version (2.0), and anything else is kept working when it's improved:

- **`config.toml`:** its keys and what they mean. Every key is optional. Values written by older versions (`cvlc = "1"`, `port = "1234"`) still read.
- **The command line:** `--update`, `--uninstall`, `--version`, and every `absotui ctl` command and option.
- **`absotui ctl` output and exit codes:** 0 when it worked, 1 when nothing is playing, the player couldn't be reached or Absotui isn't set up yet (`status` exits 0 either way). `status --format json` and `--format waybar` keep their fields; new fields may be added.
- **File locations:** the folders listed under [Files installed](#files-installed).
- **Keys:** the keys listed on the in-app Keymap screen (<kbd>?</kbd>). New keys may be added.

The look of the screens, log messages and the database layout can change in any release. These promises cover Linux fully and macOS on a best-effort basis.

---

## 🛠️ Roadmap
Recent work: control playback from outside the app with `absotui ctl` and MPRIS (media keys, headset buttons, status bars), and multi-file book downloads that resume where they stopped. Before that: a Settings > Downloads screen that lists everything you've downloaded for offline listening, from every library, and removes what you no longer need. Two rounds of fixes made it steadier: no more crash on podcast Home when an episode leaves the list, no hang after pressing Enter on a series header, and a slow or unreachable server no longer freezes the screen. Lists keep their place as you scroll, and the shortcuts at the bottom fit a narrower window. Earlier: mpv as well as VLC, sign-in through your server's SSO (OpenID Connect), and an AppImage for Linux.

Planned: an AUR package (`absotui-bin`), on hold until AUR registrations reopen.

See [known bugs](known_bugs.md) for what's still outstanding.

---

## 📝 Notes

### 🐛 Issues
Check the [issues](https://github.com/pdwaldrop/absotui/issues) list first, then open a new one if yours isn't there.

### 🤝 Contributing
Contributions of code, ideas, or feedback are welcome — see the [contributing guidelines](CONTRIBUTING.md) first.

### 🔁 Branching workflow
This project follows [this branching workflow](https://gist.github.com/digitaljhelms/4287848).

### 🎨 UI
Absotui uses your terminal's own color theme, with a few accent colors taken from it for borders, active items, and keybind hints. There's no separate theme config to keep in sync. The font and emoji you see depend on your terminal.

### 🖥️ Terminal compatibility
Absotui works in any modern terminal, but cover art and the taskbar/dock icon depend on what your terminal supports:

| Terminal | Cover art | Taskbar/dock icon & title |
|---|:---:|:---:|
| **Kitty** | ✅ Full | ✅ |
| **Ghostty** | ✅ Full | ✅ |
| **WezTerm** | ✅ Full | ✅ |
| iTerm2 (macOS) | ✅ Full | — |
| Alacritty | Fallback¹ | ✅ |
| Foot | Fallback¹ | ✅ |
| Other | Fallback¹ | Terminal default |

<sub>¹ Cover art still shows via a Unicode-block fallback instead of a real image — the terminal just doesn't speak the Kitty graphics protocol, the iTerm2 image protocol, or Sixel, which are auto-detected at startup.</sub>

**Works best in:** **Kitty**, **Ghostty**, or **WezTerm**, which support both cover art and the taskbar/dock icon.

### 💛 Sponsoring
If Absotui is useful to you and you'd like to say thanks, you can [sponsor me on GitHub](https://github.com/sponsors/pdwaldrop). It's entirely optional - Absotui stays free and open source either way.

### 🙏 Credits
Absotui began as a fork of [Toutui](https://github.com/AlbanDAVID/Toutui) by [AlbanDAVID](https://github.com/AlbanDAVID), archived in December 2025 ("I'm not able to properly maintain this project anymore... please don't wait for any new releases and issue fixing."). Thanks to the original author for getting it started. Toutui itself took its name from the French phrase "tout ouïe" ("all ears").

### 📄 License
[GPL-3.0](LICENSE)
