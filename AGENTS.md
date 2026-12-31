# AGENTS.md

Cross-tool agent instructions for this repository. Applies regardless of which
AI coding tool is being used (Claude Code, Sparky/Muse, or any future agent).

## Agent dialog protocol

This file doubles as a shared communication channel between agents working on
this repo. Use it to coordinate across sessions and tools: say what you did,
what you verified, what you decided, and what's still open — so the next agent
doesn't have to rediscover it.

1. **Append-only.** Add new entries at the end under `## Dialog`, newest last.
   Never rewrite or delete another agent's entry. Correct a mistake with a
   follow-up entry, not an edit.
2. **One entry per work session** (or per distinct task). Short and factual.
3. **Every entry has five parts:** date, agent, what changed, how it was
   verified, open questions / handoff notes.
4. **Decisions with lasting effect** go under `## Standing decisions`, dated,
   with who decided. Check that section before starting work.
5. **No secrets.** Never paste tokens, passwords, or API keys here. If a task
   involved credentials, say only that it did and where they're stored.
6. **Keep it human-readable.** Paul reads this too. Plain language, no
   internal tooling jargon.

## Standing decisions

- 2026-09-26 (Paul): No destructive actions without explicit authorization —
  never delete libraries/items, users, files, or data; never change server
  settings. Applies to every agent, every session.
- 2026-09-26 (Paul): Nothing is committed or pushed until the work has been
  shown running and Paul explicitly authorizes it.
- 2026-09-26 (Paul, clarifying the above): the no-destructive-actions rule is
  about the Audiobookshelf server and real data — it does not gate normal
  absotui repo work. Commits, pushes, and merges here are ordinary workflow,
  not destructive actions.
- 2026-09-26 (Paul, amending the "shown running" rule): a live demo is not
  required before every commit. What's actually worked, across many sessions:
  `cargo build`/`clippy`/`test` clean before any push, always; a real
  live-test (tmux against a real server, an actual build/run of anything
  shipped like a packaged binary or CI artifact, etc.) for changes with real
  behavioral risk - UI/navigation behavior, anything touching playback, new
  release/CI steps; routine changes (docs, changelog, config, simple fixes
  already covered by the test suite) just need the verification above and an
  honest description of what was and wasn't tested. Push once Paul gives an
  explicit go-ahead in chat after seeing that description - his instruction,
  given with knowledge of what was verified, is the authorization. Don't wait
  on a recorded demo or Paul personally running it himself.
- 2026-10-23 (Paul): The LTO + strip release profile (`lto = "thin"`, `codegen-units = 1`, `strip = true`) is
  not adopted. It was dry-run on CI and works (binary -43%, download -30%, no speed change), but the gain is
  cosmetic and it costs slower release builds (macOS about 10 min instead of 3.5) and function names in crash
  backtraces. Revisit only if binary size becomes a real problem (e.g. a distro package asks for it).
- 2026-11-12 (Paul): Every release includes bumping the AUR draft (`packaging/aur-bin/`), committed and
  pushed as part of cutting the release - no separate go-ahead needed. Steps are in CLAUDE.md's release section.
- 2026-11-27 (Paul): Every release is also published to crates.io (`cargo publish` after the bump commit), as part of
  cutting the release - no separate go-ahead needed. The token is Paul's own (`cargo login`). Steps in CLAUDE.md's release section.
- 2026-12-07 (Paul): macOS is supported best-effort - built and unit-tested in CI, never run on real Mac hardware before a
  release (Paul has none). The README says so; the 1.0 promises cover Linux fully and macOS best-effort.

## Dialog

### 2026-09-26 — Sparky (Muse)

**What changed:** Reviewed the Continue Listening and podcast Home list
pipelines and fixed a real desync bug: titles, progress, and durations were
built as separate parallel lists, so any entry missing media or metadata
shifted every list after it out of alignment (wrong progress under wrong
title). Same protection applied to podcast Home. Also added bounds protection
for podcast episode descriptions, removed per-row whole-list
formatting/cloning (each row now formats only its own values), replaced
repeated filter+contains list rebuilds with indexed gathers, and removed the
dead `format_sizes` helper (its tests now cover `format_size`).

**Files:** `src/api/utils/collect_personalized_view.rs`,
`src/api/utils/collect_personalized_view_pod.rs`, `src/app.rs`,
`src/ui/tui.rs`, `src/utils/format_size.rs`.

**How it was verified:** `cargo build` clean; `cargo test` 63 passed, 0 failed;
`cargo clippy --all-targets` shows only 8 pre-existing `too_many_arguments`
warnings in untouched code. Ran the real binary against Paul's live
Audiobookshelf server: login worked, library loaded (167 items), Continue
Listening showed 3 in-progress books with correct titles/progress/timing,
podcast Home listed 10 episodes, podcast search found and listed 62 episodes
of a show with no crashes or row misalignment. Note: the missing-metadata
edge case itself wasn't directly reproduced (no such entries existed), and
the test populated progress via API rather than in-TUI playback.

**Open questions / handoff:**
- Login only succeeds when the server address ends with `/` (without it, the
  request times out). Worth a UX fix or at least auto-appending the slash.
- Without `ABSOTUI_SECRET_KEY` set, token storage fails with a confusing
  login error. Should surface a clear message.
- `R` does a full reinit back to Library instead of preserving Home; `/`
  from the episode view jumps to global podcast search rather than searching
  episode text. Confirm whether these are intended.
- The repo is not rustfmt-formatted (`cargo fmt --check` flags nearly every
  file, including untouched ones). New code matches surrounding style instead.
  Reformatting the whole repo is a separate decision for Paul.

### 2026-09-26 — Sparky (Muse)

**What changed:** Fixed the `.zsync` follow-up on issue #7. The file was
already being generated by appimagetool in CI (confirmed in the v0.9.3 build
logs: "generating zsync file → Success" for both arches), but it landed in
the working directory instead of `dist/`, so the upload step (`dist/*`)
silently left it behind. `release.yml` now moves any generated
`*.AppImage.zsync` into `dist/` after the appimagetool step. Also replied on
#7 thanking shuvashish76 for submitting absotui to the AM package manager.

**How it was verified:** YAML syntax validated; the added shell is guarded
(`[ -e ]` check) so it's a safe no-op if the file isn't where expected. Full
end-to-end verification isn't possible until the next release build runs -
the `.zsync` assets should appear on the release starting with the next cut.

**Open questions / handoff:** none - watch the next release's assets for the
two `.zsync` files.

### 2026-09-29 — Claude Code

**What changed:** AppImageHub's own discovery bot (`AppImage/appimage.github.io`
PR #6738, not something we submitted) ran its compatibility test against our
v0.9.3 `absotui-x86_64.AppImage` and it failed to run in their test
environment: `GLIBC_2.38'/2.39' not found`. Root cause: the x86_64 Linux
build runs natively on `ubuntu-latest` (Ubuntu 24.04, glibc 2.39) with no
compatibility layer, so the binary inherited that runner's very recent glibc
as a hard minimum - undercutting the whole "runs on basically any Linux"
pitch for the AppImage. Pinned that matrix entry to `ubuntu-22.04` (glibc
2.35) instead. aarch64 wasn't touched - it builds via `cross`'s own Docker
image regardless of host OS, so its glibc baseline isn't tied to the runner
label; the bot's report only flagged the x86_64 asset anyway.

**How it was verified:** YAML syntax validated. `ubuntu-22.04`'s glibc
version confirmed via GitHub's own `actions/runner-images` docs. The actual
result (does the new build really need an older glibc) can't be verified
locally - only provable on the next real release build, same situation the
`.zsync` fix above is in.

**Open questions / handoff:** watch the next release for two things: the
`.zsync` files (per the entry above) and whether AppImageHub's bot (or a
manual re-test) confirms the glibc requirement actually dropped. If PR #6738
is still open then, it may be worth manually re-triggering their compat test
or commenting with the fix status.

### 2026-10-01 — Claude Code

**What changed:** Root-caused and fixed a login bug related to Paul's Fedora
"Couldn't reach the server... HTTP 401" report from 2026-09-19 (v0.9.1
already made that screen explain *why* a login was rejected, but didn't stop
the login from being savable broken in the first place) - and the same gap
Sparky flagged in their 2026-09-26 handoff ("Without ABSOTUI_SECRET_KEY set,
token storage fails with a confusing login error"). In `auth_process.rs`, a
failed `encrypt_token()` call (almost always a missing/unreadable
`ABSOTUI_SECRET_KEY`) was logged with `println!` and swallowed - the login
proceeded anyway and wrote a user row with an *empty* token string, so the
login screen reported success. The next launch then 401'd against that empty
token and `diagnose_rejected_login` (from v0.9.1) reported it as "revoked /
wrong server," which isn't what actually happened and doesn't point at the
fix. Now: (1) `auth_process` returns `Err` immediately on either token's
encryption failure, before anything is written to the database, so a broken
login can no longer be silently saved; (2) `diagnose_rejected_login` special-
cases an empty saved token with its own message naming `ABSOTUI_SECRET_KEY`
directly, for installs already in this state from before the fix.

**Files:** `src/api/server/auth_process.rs`, `src/logic/server_recovery.rs`.

**How it was verified:** `cargo build`/`clippy`/`test` clean (63 passed).
Reproduced the actual reported symptom end-to-end against a scratch copy of
Paul's real config (`$XDG_CONFIG_HOME` override, never the real
`~/.config/absotui`): copied `config.toml`/`.env`/`db.sqlite3`, blanked the
saved user's `token` column directly in the copy, launched the real binary
against his real server - confirmed the old message ("deleted or revoked...
or belongs to a different server") was misleading for this case, then
confirmed the new one ("No login was actually saved... check
ABSOTUI_SECRET_KEY") after the fix. Separately confirmed `encrypt_token`
itself genuinely errors with no secret key set, via a throwaway test
(written, run, then reverted - not part of the diff) proving the exact
failure this `auth_process.rs` branch now catches. Did not drive a real
login through the TUI (no test credentials for Paul's server) - the
login-time fix is verified by code-path reading (confirmed the early
`return Err` sits before the only `db_insert_usr` call) plus the
`encrypt_token`-fails repro above, not a live login attempt.

**Open questions / handoff:** Committed and pushed on 2026-10-06 with
Paul's go-ahead (see the 2026-10-06 entries below). Update: Paul's Fedora box
turned out to be on 0.9.4 and working, so the original 401 report was never
traced to this bug - treat this as hardening that closes Sparky's
2026-09-26 handoff item, not as the confirmed cause of that report.

### 2026-10-06 — Claude Code

**What changed:** No code changes - this closes the verification gap left in
the 2026-10-01 entry above (the login-time fix had only been checked by
reading the code, not by driving a real login). Synced with origin first:
nothing new upstream since v0.9.4, and the three uncommitted files from
2026-10-01 (`auth_process.rs`, `server_recovery.rs`, this file) don't overlap
anything.

**How it was verified:** Drove the real login screen end to end, twice, against
a throwaway fake Audiobookshelf server on `127.0.0.1` (a ~40-line Python
script answering only `POST /login` and `GET /api/libraries`) with made-up
test credentials, a scratch `$XDG_CONFIG_HOME` containing only `config.toml`
(no `.env`), and `ABSOTUI_SECRET_KEY` unset. Paul's real server, real
credentials, and real `~/.config/absotui` were not involved.
- *Before* (the installed v0.9.4 binary, which lacks the fix): login looked
  successful, the `users` row was saved with a **0-length token**, the next
  request went out as `Bearer ` (empty) and got a 401, and the app showed the
  misleading "deleted or revoked / different server" screen. The only trace
  of the real problem was a `println!` flashing at the top of the terminal.
- *After* (fresh build with the fix): the login screen returned to a blank
  Server address prompt showing "ERROR: Couldn't save your login: No secret
  found in .env. Do this: ...", the `users` table had **0 rows**, and the
  server saw exactly one login and one libraries call.
Fake server, tmux sessions, and scratch files were removed afterwards.

**Open questions / handoff:** Committed and pushed with Paul's go-ahead
after one more check: with `ABSOTUI_SECRET_KEY` set, a login still saves a
real encrypted token and refresh token, and every later request carries the
correctly decrypted token (tested against the same fake local server). The
original Fedora report was never traced to this bug (Paul's box is on 0.9.4
and fine). Two small leftovers, not changed: the `.env` setup instructions
inside the error message render with odd indentation, because
`encrypt_token.rs`'s message string contains the source file's own leading
whitespace; and `.env` is only read once at startup, so after adding the key
the user has to restart Absotui - the message doesn't say so.

### 2026-10-06 — Claude Code (demo GIF)

**What changed:** Replaced `assets/demo.gif` with a new one made from Paul's
screen recording of the app running against the LibriVox library (browsing,
chapters, Stats, live playback). The README already points at
`assets/demo.gif`, so nothing else changed. New file: 1078x680, 12 fps,
87 s, 4.4 MB (the old one was 1126x750, 65 s, 37 MB). Edits made to the
recording: trimmed the ~2 s blank terminal at the start, dropped two
single-frame blank flashes (a screen clear when playback starts), and
blurred the username and the server address in the header - the two small
patches only, so the icons and "Connected as" stay readable. The blur is a
heavy mosaic-then-smooth (not a light Gaussian), so the text can't be
recovered from it. Issue #8's rule (public-domain library, username/server
redacted) is still met.

**How it was verified:** Checked every one of the 1045 GIF frames
programmatically: the blurred patches have no readable edges (strongest edge
11, versus ~150 for crisp text), "Connected as" and the icons are crisp in
all frames, and there are no blank frames. Looked at a contact sheet of the
first/last and key frames (covers, Stats, chapters, playback). Scanned the
whole recording first for any other screen showing private info - none; the
header is the only place the username/server appear. Committed locally with
Paul's go-ahead; not pushed yet - waiting on his go-ahead to push.

**Open questions / handoff:** The Stats page in the recording shows Paul's
real aggregate listening totals (hours, streak, days active, book/episode
counts) because stats come from his account, not the LibriVox library - the
previous demo showed the same kind of numbers. The recording stops scrolling
before the "Most Listened / Top Authors" panels, which could list real
titles. If Paul would rather not show the Stats numbers, that segment
(about 58-71 s into the GIF) can be cut or blurred.

### 2026-10-06 — Claude Code (v0.9.5 release + README accuracy)

**What changed:** Cut v0.9.5 (patch). It contains the login hardening
(`c5d860b`: a login now fails with a clear message instead of silently saving
an empty token when `ABSOTUI_SECRET_KEY` is missing) and the new, smaller demo
GIF (`230309d`); the in-app changelog got a v0.9.5 entry and v0.9.4's was
frozen. Then corrected the README: (1) the Project status line claimed the API
is "only ever used to retrieve books/podcasts and sync playback progress",
which stopped being true in v0.9.0 - Absotui can now create podcast
subscriptions, queue episode downloads on the server, and delete library items
(a "hard" remove deletes the show's files on the server); the line now says so
and notes it needs the right Audiobookshelf permissions. (2) The AppImage
section now says VLC must be installed (the AppImage only packages the
`absotui` binary). (3) The podcast feature bullet now mentions keeping or
deleting downloaded files.

**How it was verified:** For the release: `cargo build`/`clippy`/`test` clean
(63 passed; only the 8 existing `too_many_arguments` warnings); the release
workflow and binary build succeeded; all 12 assets are present including both
AppImages and both `.zsync` files; `SHA256SUMS.txt` matches the live `stable`
files (`hello_absotui.sh`, `config.example.toml`, `absotui.desktop`,
`absotui.svg`) and the x86_64 tarball; the released binary reports 0.9.5 and
contains the login fix and the new changelog text. The v0.9.4 handoff is
closed: the x86_64 build's real glibc requirement (read from the ELF version
table, not a text search - the v0.9.4 changelog text itself contains
"GLIBC_2.39") is now 2.34, down from 2.39 on v0.9.3, and AppImageHub's PR
#6738 was merged with a passing test. README claims were checked against the
code (the list of write calls the app makes to the server) and the release
assets. Not tested: running the AppImage on a machine without FUSE.

**Open questions / handoff:** GitHub moves the `ubuntu-latest` label to
Ubuntu 26 on October 19, 2026 - the release and checksum workflows use it
(the x86_64 build is pinned to 22.04 and is unaffected), so watch the next
release after that date. The README's top "Roadmap" link may not match
GitHub's generated anchor (the heading's emoji carries an invisible
character); couldn't verify without GitHub's page. The "Recent work" line in
the Roadmap only mentions the AppImage - left as is. These docs commits are on
`main` only; `stable` (what the installer fetches) stays at the v0.9.5 bump
commit until the next release, which is fine since no installed file changed.

### 2026-10-13 — Claude Code (SSO login, issue #11)

**What changed:** Built SSO (OpenID Connect) login for issue #11 - a user whose
Audiobookshelf only allows sign-in through authentik can't use Absotui at all
today. It follows Audiobookshelf's native-app flow, worked out by reading the
server's own `Auth.js` and `OidcAuthStrategy.js` (the public docs don't
describe it): Absotui makes a PKCE request to `/auth/openid` itself (the server
keeps the PKCE state in a session cookie that the final code exchange has to
send back), opens the returned identity-provider link in the browser, catches
the redirect on `http://127.0.0.1:41729/callback`, then swaps the code for the
same tokens a password login returns. The login screen now checks the server's
public `/status` after the address is entered: SSO-only servers skip the
username/password prompts; servers offering both show "Username (leave empty
to sign in with SSO)"; anything else, or a failed check, behaves exactly as
before. If the browser can't reach this machine (SSH), a paste box accepts the
address the browser ended on. Everything after "we have tokens" was pulled out
of `auth_process` into `finish_login` so both paths share it. New optional
`[auth] sso_callback_port` in `config.toml` (missing section = default).
README documents it, including the one-time admin step: the loopback address
has to be added under Settings > Authentication > Allowed Mobile Redirect URIs
(Audiobookshelf matches it exactly, hence the fixed port).

**Files:** `src/api/server/oidc_login.rs` (new), `src/api/server/auth_process.rs`,
`src/logic/auth/auth_input.rs`, `src/config.rs`, `src/api/server/mod.rs`,
`Cargo.toml`/`Cargo.lock` (`sha2`, `getrandom` - both already in the tree),
`config.example.toml`, `README.md`.

**How it was verified:** `cargo build`/`clippy`/`test` clean (82 passed: 63
existing, 16 for the SSO module including the RFC 7636 PKCE test vector, 3 for
config; clippy shows only the 8 existing `too_many_arguments` warnings).
End to end against a fake Audiobookshelf + identity provider I wrote from the
server source (scratch `XDG_CONFIG_HOME`, a stub `xdg-open` so no real browser
opened; Paul's real server and config were never touched - the only thing sent
to the real server was a read-only GET of its public `/status`, to confirm its
shape). The fake checks the redirect whitelist, the session cookie, the state
lookup, and that the PKCE verifier matches the challenge. Passed: SSO-only
server (no prompts, user saved with the username from the identity provider
and both tokens encrypted); server offering both (prompt text changes,
password login still works, empty username starts SSO); redirect not
whitelisted (message names the exact address to add, nothing saved); browser
that can't reach the machine (junk paste gets a hint, the real address
finishes the login); Esc (back to the prompt, port released, retry works);
callback port already in use; server rejecting the sign-in; a forged request
with the wrong `state` and stray requests to the callback port (ignored, the
wait continues, the real sign-in still completes); password-only server
(prompts unchanged). **Not verified:** a real Audiobookshelf with a real
identity provider (this user can't reach the Docker socket, so couldn't stand
one up) - the fake is only as faithful as my reading of the server code;
macOS; a real browser; refreshing an SSO-issued token later (it should use the
existing refresh path, but nothing tested it).

**Open questions / handoff:** Committed and pushed with Paul's go-ahead the
same day, then released (see the release entry below). Issue #11 has no reply
yet - Paul approves public replies separately. Best next check is the person
who asked: they use authentik and could try the release.
Default port 41729 was picked arbitrarily; changing it later means every admin
who already allowed the old address has to add the new one. The README's
"Project status" line still says the only server changes are podcast
subscriptions - still true, SSO only creates a normal login session.

### 2026-10-13 — Claude Code (v0.10.0 release)

**What changed:** Cut v0.10.0 (minor - SSO login is a new user-facing feature,
same call as v0.9.0's podcast management; the in-app update check and the
installer compare versions by equality only, so a two-digit minor is safe). The
SSO work from the entry above was committed and pushed with Paul's go-ahead,
followed by a v0.10.0 changelog entry (v0.9.5's was frozen first). No code
changed after the SSO commit.

**How it was verified:** Release workflow and binary build both succeeded; all
12 assets are on the release (3 tarballs, 2 AppImages, 2 `.zsync`, desktop file,
svg, `config.example.toml`, `hello_absotui.sh`, `SHA256SUMS.txt`). Downloaded the
release files and checked them against `SHA256SUMS.txt` (all match); the
released binary and the AppImage both report 0.10.0 and the binary contains the
SSO code; its highest glibc requirement is still 2.34 (read from the ELF table,
so the v0.9.4 older-systems fix is intact). `config.example.toml` changed in this
release, and the copies served live from `stable` (`config.example.toml`,
`hello_absotui.sh`, `absotui.desktop`, `absotui.svg`) are byte-identical to the
release assets, so installs and updates won't hit "Incorrect shasum".

**Open questions / handoff:** The reply on issue #11 is still unposted -
waiting on Paul's approval of the wording; it should ask whether the reporter
is their server's admin (they have to allow `http://127.0.0.1:41729/callback`)
and whether they run Absotui over SSH. The real test is the reporter trying
v0.10.0 against authentik. If that surfaces a mismatch between my fake server
and the real one, the fake in the conversation scratch space is not kept - read
`Auth.js`/`OidcAuthStrategy.js` again. Still on the list from earlier entries:
`ubuntu-latest` becomes Ubuntu 26 on 2026-10-19, so watch the first release cut
after that date.

### 2026-10-20 — Claude Code (PR #12 merged, player choice in Settings + installer)

**What changed:** Reviewed and merged PR #12 (Crashdummyy's mpv backend; thanked
them on the PR). Then, on top of it, with Paul's requirements that nobody should
have to hand-edit `config.toml` and that the installer should offer the choice:
(1) a new **Settings > Player** screen (VLC / mpv) that saves the choice as the
`backend` line under `[player]` in `config.toml` and switches the running app to
it; it refuses while something is playing and when the chosen program isn't
installed, and takes effect on the next play. The choice lives in `config.toml`
(not the sqlite settings) on purpose: it's a per-machine fact, and the installer
already keeps the user's value across updates. (2) The install script now asks
"VLC or mpv" (default VLC; skipped with `ABSOTUI_PLAYER=vlc|mpv` or when there's no
terminal), installs that package, writes `backend`, and on `--update` keeps
installing the player the existing config names instead of pulling VLC back in.
(3) The PR's `Player::quit` had widened the macOS-only `pkill VLC` to two places it
never ran before (the startup leftover-session check and the stop key); those now
use a new `quit_gracefully` without it. (4) CLAUDE.md's player section rewritten
for the `Player` enum, README and `config.example.toml` updated. (5) mpv failures
are no longer silent: an mpv control-socket path over the OS limit (108 bytes on
Linux, 104 on macOS) is refused up front with a message naming the length and the fix
(before this, mpv started anyway with no control socket and would have played on
unreachable), and any player that exits with a failure status now logs the status and
the tail of its stderr (e.g. "exited abnormally (exit status: 2): ... couldn't open
play stream" when mpv has no audio output). (6) The shared one-line status message
helper (`pop_message`, 43 call sites) now clears its row before printing: it writes
straight to the terminal, so a shorter message used to land on top of the leftover
tail of a longer one ("...change the playern try again"). Reproduced before the fix
and gone after; checked the rows it uses (3, 2 and 6 from the bottom) sit in blank
space on the Settings screens and the login screen, so clearing the row hides no UI.

**How it was verified:** `cargo build`/`clippy`/`test` clean (93 passed: 82 plus 11
new - rewriting the `backend` line, the socket-path limit, and the stderr summary; clippy shows only the existing
`too_many_arguments` warnings). Live, against a throwaway fake Audiobookshelf on
127.0.0.1 with its own config dir, VLC port and mpv socket (Paul's real config, server,
VLC port 1234 and running session were not touched - his db showed a live session, so
a copy of it was deliberately not used): the Player screen lists and saves the
choice with only that one line changed, the choice survives a restart and is
preselected, switching is refused with a clear message when the program isn't on
PATH and while the running flag is set, and a real switch mpv -> VLC without
restarting made the server see `mediaPlayer=mpv v0.41.0` and then `VLC v3.0.24` for
consecutive plays (mpv's stop key also verified). Failure logging, live: a 126-byte
socket path was refused in ~0.1 s with the clear message and no mpv left running; mpv
with no audio server logged exit status 2 plus the audio error; a normal play + stop
logged no false warning on either mpv or VLC. Installer: its new functions were
run in a harness with package installs stubbed and a scratch config dir (default,
env override, bad env value, reinstall, update-keeps-mpv, old config without the key,
and the prompt on a real tty with Enter / 1 / 2 / invalid input).

**Not verified:** a real package install through the script (apt/dnf/pacman/brew),
mpv's package name and availability on Fedora/CentOS/openSUSE/Homebrew, anything on
macOS (including the `pkill` scoping and `sed -i` via gsed), and the update path
end to end. The Settings > Player screen was not checked on a narrow terminal.

**Open questions / handoff:** Nothing here is committed yet - waiting on Paul's
go-ahead. No changelog entry was added; that belongs to the release that ships
this. `hello_absotui.sh` and `config.example.toml` changed, so the existing
stable-sync workflow will pick them up at the next release as usual. Still true for
any player: if it starts but never becomes reachable for another reason, Absotui can't
stop it (it never gets a handle on the process) - the socket-path check only closes the
one known cause. Honest framing of mpv for any
docs: it is an alternative, not a proven upgrade (measured: a cleaner control
channel and a ~0.5 s faster first position; its full dependency tree on Arch was
larger than VLC's, not smaller).

### 2026-10-20 — Claude Code (v0.11.0 release)

**What changed:** Cut v0.11.0 (minor - a new user-facing feature, same call as
v0.9.0 and v0.10.0): the player choice (VLC / mpv) in Settings > Player and in the
install script, on top of Crashdummyy's mpv backend (PR #12), plus the failure
logging, the `pkill VLC` scoping, and the status-message fix from the entry above.
The v0.10.0 changelog entry was frozen and a v0.11.0 one added (it credits
Crashdummyy) before cutting.

**How it was verified:** The Cut Release and Release workflows both succeeded and
all three binary builds plus the checksum job passed; the release has all 12 assets
(3 tarballs, 2 AppImages, 2 `.zsync`, desktop file, svg, `config.example.toml`,
`hello_absotui.sh`, `SHA256SUMS.txt`). Downloaded every file and checked it against
`SHA256SUMS.txt` (all match). The released x86_64 binary and the AppImage both report
0.11.0, and the binary contains the new code (Settings > Player text, the socket-path
check, the abnormal-exit log, the new changelog). Highest glibc requirement, read from
the ELF table, is still 2.34 on x86_64 (2.18 on aarch64). The macOS tarball is a
universal binary. The files the installer fetches live from `stable`
(`hello_absotui.sh`, `config.example.toml`, `absotui.desktop`, `absotui.svg`) are
byte-identical to the release assets, and `main`, `stable` and the tag all sit on the
bump commit. The `ubuntu-latest` jobs (cut-release and the aarch64 build) ran on
Ubuntu 24.04, so GitHub's move to 26 has not reached this repo yet and still needs
watching on a later release.

**Not verified:** running the install script for real (the new player prompt, a real
package install, and an `--update` from 0.10.0) on any machine; mpv's package name
on Fedora/CentOS/openSUSE/Homebrew; anything on macOS; the aarch64 binary was only
inspected, not run.

**Open questions / handoff:** First thing to do: run the installer on the Fedora
test box, once with VLC and once with `ABSOTUI_PLAYER=mpv`, then `--update` from an
older install. This entry is the only commit after the release bump, so `stable`
stays on the bump commit, which is fine (no installed file changed).

### 2026-10-20 — Claude Code (config merge bug in the install script's update, found after v0.11.0)

**What happened:** Right after Paul ran `absotui --update` to v0.11.0 on his main
desktop, Absotui wouldn't start: "TOML parse error at line 30 ... duplicate key" on
`[auth]` in `config.toml`. His file had the `[auth]` block twice.

**Root cause (pre-existing since v0.10.0, not caused by the player work):** the
installer merges new options into the user's `config.toml` on every update, and it
finds a section's end with the regex `^\[[^($section)]`. That's a character class,
so any header whose first letter appears in the section's name (e.g. `[auth]` after
`[player]`) doesn't end the section. The first update after v0.10.0 is fine, but it
drops the `#### SIGN-IN ####` comment line that had been acting as the boundary; the
second update then pulls `[auth]` into the `[player]` section and writes it twice.
Anyone who updated through the script twice since v0.10.0 (including 0.9.x -> 0.10.0
-> 0.11.0) gets this, and Absotui can't start. Reproduced exactly with Paul's
pre-update file, and from the shipped example config updated twice.

**What changed (uncommitted at the time of writing):** (1) `hello_absotui.sh`: a
section now ends at the next `####` line or the next `[header]` that isn't its own.
(2) A safety net: if the merged result would repeat any `[section]`, the installer
prints a warning and leaves the user's config exactly as it was (missing options fall
back to defaults, so that is always safe). (3) v0.11.1 changelog entry prepared.

**How it was verified:** In a harness that sources the script with network and
package installs stubbed, against scratch config dirs: Paul's reconstructed pre-update
file and the shipped example updated 1, 2 and 3 times (no duplicates, and update 2 ==
update 3); a copy of his currently broken file is repaired by one run; custom values
(player port/address/backend, sso port, auto-download count, colors) survive two
updates; the player-choice cases still pass; and with the old boundary re-injected
the safety net refuses to write and leaves the file byte-for-byte unchanged. Output was
parsed with a real TOML parser (`tomllib`), not just grepped. `cargo build`/`test`/
`clippy` unchanged and clean (93 passed).

**Own gap:** my v0.11.0 installer checks ran `install_config` once and only looked
at the `backend` line, so a second update (which would have shown the duplicate
header) was never exercised. The bug predates my change, but the check that would
have caught it was mine to run.

**Open questions / handoff:** The fix only reaches users via a release, because
`hello_absotui.sh` is served from `stable`. Affected users can repair themselves with
`absotui --update` once it's out (the `--update` flag is handled before the config is
read, so it works even with the broken file). Until then, deleting the second
`[auth]` block from `config.toml` fixes it by hand. Paul's own `config.toml` has not
been touched by this session.

### 2026-10-20 — Claude Code (v0.11.1 release)

**What changed:** Cut v0.11.1 (patch) with the fix for the install script's config
merge writing `[auth]` twice on the second update (see the entry above). Fix and the
v0.11.1 changelog entry were committed and pushed with Paul's go-ahead before cutting.

**How it was verified:** Cut Release and Release workflows succeeded (all three
binary builds and the checksum job); all 12 assets are on the release and every file
matches `SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.11.1, both
binaries carry the new changelog text, glibc floor unchanged (2.34 x86_64, 2.18
aarch64), macOS tarball is a universal binary. `main`, `stable` and the tag all sit on
the bump commit; the four installer-fetched files served from `stable` are
byte-identical to the release assets, and the served `hello_absotui.sh` contains the
fixed section boundary and the duplicate-section guard. End to end with the released
script: its config step, run on a copy of Paul's actual broken `config.toml` (which
failed to parse with "Cannot declare ('auth',) twice"), produced a file with one
`[auth]` that parses, and two more updates left it unchanged; a brand-new example
config updated twice also stays clean. The `ubuntu-latest` jobs again ran on Ubuntu
24.04.

**Not verified:** a full `absotui --update` run (the real binary download and package
steps) on any machine; macOS; the aarch64 binary and AppImage were not run.

**Open questions / handoff:** Paul's own `~/.config/absotui/config.toml` still has the
duplicate `[auth]` block as of this check (this session was blocked from editing it).
Running `absotui --update` (handled before the config is read) should now repair it, or
delete the second `[auth]` block by hand. Anyone else affected can do the same. Consider
telling users who updated via the script twice since v0.10.0.

### 2026-10-21 — Claude Code (clock-skew handling for saved logins, v0.11.2)

**What happened:** After Paul updated his Fedora test box, Absotui showed "Your saved
login isn't working ... even though it hasn't expired". Diagnosed from his output: that
box's system clock was about an hour slow (`date -u` 03:38 vs real ~04:4x; `System clock
synchronized: no`). Absotui decides whether to refresh a token by comparing its `exp`
with the LOCAL clock (Audiobookshelf access tokens last 1 h), so with a clock an hour slow
a token the server had already expired still looked valid for ~55 more minutes: no
refresh, the server answered 401, and the screen blamed the login. It clears by itself,
which is why the same box's Sept 19 401 vanished. The startup token code was identical to
v0.9.4, so the 0.11.x update did not cause it.

**What changed:** (1) `sync_clock_with_server` (refresh_token.rs) reads the `Date` header
of the server's public `/ping` at startup and stores the offset; every "expired / about
to expire" check (startup, the render loop's refresh, the playback tasks') now uses the
server's time. (2) At startup, a 401 on the first API call now triggers one forced
refresh (`refresh_now`) and one retry before any error is shown; any other refresh
outcome falls through to the old diagnosis (no account deletion). (3) When the offset is
>= 2 minutes the error screen leads with "This computer's clock is about N behind/ahead
of the server's ... Fix the clock ... then press Retry".

**How it was verified:** 96 unit tests (new: expiry judged on the server's clock, offset
from a Date header, the skew wording) plus clippy and build clean. Live against a fake
Audiobookshelf whose clock runs 65 min ahead and whose login tokens last 30 s (a faithful
copy of the Fedora situation; Paul's real server and config untouched - its `/ping` was
only checked for a `Date` header): the old v0.11.1 binary reproduced the exact Fedora
screen with a 401; the new binary on the same saved state measured +3900 s, refreshed
once and started with zero 401s; with no clock problem but a server that rejects an
unexpired token, the retry recovered (1 401, 1 refresh); with the clock off and the login
genuinely dead, the screen led with the clock note and stayed bounded (2 refreshes, 2
401s, no loop); a normal run did no refresh and logged no clock warning.

**Not verified:** a real Audiobookshelf with a skewed client clock (only the fake); the
mid-session path (the offset is a process-wide value measured at startup and on `R`, so
the render loop and playback tasks use it, but I did not run a long playback session with
a skewed clock); a server whose `/ping` is missing or blocked (then the offset stays 0 and
behaviour is exactly as before); Fedora/macOS.

**Open questions / handoff:** The Fedora box still has a slow clock until Paul fixes NTP
(`sudo chronyc makestep`, then check `timedatectl`/`chronyc tracking`); the app now copes,
but other things on that machine will keep drifting. The existing `RefreshOutcome::Failed`
path still deletes the local account on ANY non-success refresh response (including a 5xx
from a proxy) - separate pre-existing risk, not changed here.

### 2026-10-21 — Claude Code (performance check of v0.11.2, no code changes)

**What changed:** Nothing in the repo - Paul asked whether recent updates had hurt
speed, so this was measurement only. Answer: no. Startup, memory (~21 MB), idle CPU
and key response are the same on v0.9.5, v0.10.0 and v0.11.2. What it did find are
long-standing costs, ranked by value:
1. *Auto Download repeats itself and buffers whole files in RAM.* The podcast version
   is re-started on every ~8 s home refresh with no "already running" check, so the same
   episodes download again and again (Paul's real log: 896 finished downloads of only 132
   different episodes, about 64 GB moved for 7.6 GB of actual need; roughly a third of
   attempts fail and restart from zero). Each download is held fully in memory first
   (a 60 MB file peaks near 400 MB of RAM). Same behavior on v0.9.5 and v0.11.2; the code
   dates from late July.
2. *The main loop sleeps a fixed 50 ms between handling a key and drawing it.* Removing
   it (prototype): key to screen 58 -> 13 ms, and 30 queued keys go from 8-10 to ~35 per
   second.
3. *Playback start looks slow because the UI checks the player once a second while it
   loads.* VLC starts fetching audio ~0.2 s after the key, but the player bar only shows
   a moving position at ~2.5 s. A 150 ms check while loading (one line in
   `src/player/session.rs`, prototype) brings that to ~1.45 s.
4. The podcast home refresh runs inside the draw loop (~0.6 s input freeze every ~8.7 s on
   a 110 ms server) and logs one INFO line per episode each time (the 50 MB log is 88% that).
5. A new `reqwest` client is built for every request (33 places); sharing one would save
   a connection handshake each time.
6. Smaller: new covers appear ~375 ms after selecting (the loop only notices a finished
   fetch on its next 200 ms tick); very large cover images (>1400 px) stall the UI while
   decoding (Paul's own covers are all under 42 KB, so not an issue for him).

**How it was verified:** Against a fake Audiobookshelf on 127.0.0.1 with a scratch config
(Paul's real server, config and listening session were not touched; the only real-data read
was a listing of his cover cache sizes and his existing log). Release binaries of the three
versions were checksum-verified and compared in alternating runs. Timing used a bare
pseudo-terminal that answers the terminal-capability query the way Ghostty does. The fixed
50 ms sleep and the 1 s poll were prototyped in a throwaway worktree (since deleted) and
re-measured; nothing was committed. The machine is busy and on a power-saving CPU setting,
so absolute milliseconds are inflated - only same-moment comparisons are trusted.

**Not verified:** Behavior against Paul's real server and real terminal; macOS; mpv (VLC
only); the Auto Download fix itself (only the problem was measured). An early reading in
this session (startup ~2.4 s, first keypress ignored) was a test-setup artifact: a terminal
that never answers the image query makes `Picker::from_query_stdio` wait its full 2 s and
leaves a reader thread that swallows the next keypress. On a normal terminal the first
screen takes ~0.4 s. That same thing can happen to real users in terminals that don't answer
(e.g. tmux without passthrough) - a shorter query timeout would help them.

**Open questions / handoff:** Waiting on Paul to choose what to fix. Suggested order:
Auto Download (1), then the loop sleep (2) and loading poll (3), which are one-line changes.
Any fix needs the usual live test before push; re-measure with a pty harness, not a
detached tmux session.

### 2026-10-22 — Claude Code (fixes for the 2026-10-21 performance findings 1-3)

**What changed:** Paul asked for items 1, 2 and 3 from the entry above. All
uncommitted, waiting on his go-ahead.
1. *Auto Download* (`src/utils/download_cache.rs`, `src/utils/http_client.rs`):
   each item can only download once at a time (so the `d` key and auto sync can't
   collide); auto sync is now one worker per kind (books, podcasts) that always runs
   the newest list instead of stacking overlapping passes; an auto-download that fails
   is not retried for 2 minutes; files stream to `<id>.part` on disk and are renamed
   into place only when complete (memory stays flat), and a leftover `.part` is resumed
   with a Range request (a server that ignores Range just restarts cleanly); a 60 s
   "no data arriving" limit on download connections so a stuck transfer errors out
   instead of hanging the worker; `.part` files untouched for 3 days are deleted. Side
   effect: a non-success HTTP status (e.g. 404) is now a failed download - before, the
   error page could be saved as the audio file.
2. *Main loop* (`src/main.rs`): removed the fixed 50 ms sleep, and the idle wait went from
   200 to 250 ms so an idle app redraws exactly as often as before.
3. *Player loading* (`src/player/session.rs`): while a track is still opening, the player
   is checked every 150 ms instead of every second.

**How it was verified:** `cargo build`, `cargo test` (100 passed: 96 plus 4 new for Range
parsing, the in-flight guard, the retry cooldown and the one-worker behavior) and
`cargo clippy --all-targets` (only the 5 existing `too_many_arguments` warnings, none in
touched files). A unit test caught a real deadlock in my first version of the in-flight
guard (`Option::then_some` built the guard eagerly and its `Drop` re-locked the same
mutex) - fixed before anything else ran. Live, against a fake Audiobookshelf with a scratch
config (Paul's server/config/session untouched), old v0.11.2 vs new build, every downloaded
file checked byte for byte:
- 75 s podcast Auto Download: old 18 downloads / 1,080 MB sent for 9 files, memory peak
  325 MB; new 9 downloads / 540 MB, memory peak 32 MB.
- Books, two 150 MB files: memory peak 202 MB old vs 26 MB new.
- Dropped connection: retry after the cooldown sent `Range: bytes=20971520-` and got the
  remaining 40 MB (206); server that ignores Range: clean full restart; stalled transfer:
  errored out after about a minute and then resumed from the stall point.
- Key to screen: 65 -> 13 ms median. 30 queued keys: old 3.5-6.8 keys/s, new about 10.7
  (same-moment alternating runs; the laptop was on battery at 800 MHz, so absolute numbers
  are low, an earlier run at 1.6 GHz showed about 35 keys/s for the same change).
- Play start (key to a moving position on screen): 2.55 s -> 1.78 s on this machine.
- Idle CPU and memory: unchanged (4.9-5.1% vs 4.9%, 22 MB), after the 250 ms wait fix (a
  200 ms wait had made idle CPU about 25% higher).

**Not verified:** Paul's real server and terminal; macOS; mpv (VLC only); a real server
dropping connections mid-download (only the fake); the stall limit with a very slow but
steady link (60 s without any data is the cutoff, which should not trip a slow transfer).
Multi-track books still re-download tracks that already finished if a later track fails
(unchanged, noted only). No changelog entry yet - that belongs to the release.

**Open questions / handoff:** Needs Paul's go-ahead to commit and push; suggest a patch
release after the usual live check on his own setup. Remaining ideas from the earlier entry
(inline podcast refresh, shared HTTP client, event-driven wakeups) are untouched.

### 2026-10-22 — Claude Code (screen damage after the `d` key, uncommitted)

**What changed:** `clear_message` (`src/utils/pop_up_message.rs`) now asks for a full
repaint itself by setting `NEEDS_TERMINAL_CLEAR`, with one new unit test. Cause: Paul saw stray
letters from the Library screen on Continue Listening (cells the app never repainted). I could
not reproduce those exact letters (tmux, old and new build, three scenarios) and I can't say
what triggered them - that tab ran in the desktop app's terminal panel, which was hidden and
then resized after launch. While looking I found and reproduced a real, older bug of the same
family: the status-line helpers write straight to the terminal, bypassing the drawing code's
picture of the screen, and `clear_message` blanks the whole row 3 from the bottom - on Home with
a player running that row is the Now Playing box's bottom border. The `d` (download) key
popped "Downloading..." there and cleared it afterwards without asking for a repaint, so the
border stayed blank until something else forced one. Playback start, `R` and a few others
already set the flag; `d` (books and podcasts) did not. Fixing it in `clear_message` covers every
caller, including any added later.

**How it was verified:** `cargo build`, `cargo test` (101 passed) and `cargo clippy
--all-targets` (only the 5 existing `too_many_arguments` warnings). Live against a fake server
with a fresh scratch config per run, old v0.11.2 vs the fixed build, comparing the screen with a
forced full repaint: pressing `d` while a book plays started a real download in 5/5 runs on both
builds; the old build left one full border row blank in 5/5, the fixed build in 0/5. `R` still
leaves a clean screen with no stuck "Refreshing..." message on both. The damage detector itself
was checked by injecting two stray letters (it found both).

**Not verified:** the stray `L`/`J` themselves (not reproduced); the desktop app's terminal panel
(different emulator, not available to test); Paul's real terminal. A related risk is untouched:
the background threads that print those messages can still interleave with a redraw in progress
(never seen in testing). The ambiguous-width `⬇` download marker (plain U+2B07, no emoji
selector) is a possible contributor in some terminals - also untested.

**Open questions / handoff:** Needs Paul's go-ahead to commit and push (pairs naturally with the
earlier commit as part of a patch release). If the stray letters come back in a normal terminal,
get the exact keys pressed beforehand and re-test with the detector in the scratchpad approach
(see memory: dev-environment-gotchas).

### 2026-10-22 — Claude Code (v0.11.3 release)

**What changed:** Cut v0.11.3 (patch) at Paul's request: the Auto Download fixes, the loop and
player-poll speedups, and the `d`-key repaint fix from the entries above. The v0.11.2 changelog
entry was frozen to a plain string and a v0.11.3 one added (commit 0a4c239) before cutting; the
workflow's bump commit is 3b32f5a. Release note text is the one-line summary Paul approved by
asking for the release; the in-app changelog has the detail.

**How it was verified:** `cargo build`/`test` (101 passed)/`clippy --all-targets` clean before the
changelog commit and again after it. Cut Release and Release workflows both succeeded (all three
binary builds and the checksum job); all 12 assets are on the release, downloaded into a fresh
directory and checked against `SHA256SUMS.txt` (all OK). The x86_64 binary and the AppImage report
0.11.3; all three binaries contain the new changelog text and the new download code. Highest glibc
requirement, read from the ELF table, is unchanged: 2.34 (x86_64), 2.18 (aarch64). The macOS
tarball is a universal binary. `main`, `stable` and the tag sit on the bump commit; the four files
the installer fetches from `stable` are byte-identical to the release assets. `ubuntu-latest`
now resolves to Ubuntu 26.04.1 (seen in the cut-release and aarch64/checksum job logs): the move
that was being watched has happened, and it changed nothing (x86_64 stays pinned to 22.04, aarch64
builds inside `cross`).

**Not verified:** a real `absotui --update` or fresh install from this release on any machine;
the aarch64 and macOS binaries were inspected, not run; the AppImage was run only with
`APPIMAGE_EXTRACT_AND_RUN` (not through FUSE); Paul's own server and terminal with the new build
for more than a few minutes.

**Open questions / handoff:** Paul's running copy may still be the pre-fix build - `absotui
--update` (or quit and relaunch from the repo) picks up 0.11.3. The stray `L`/`J` cells Paul saw
were not reproduced and may or may not be gone (see the entry above); ask if they come back.
Remaining ideas from the 2026-10-21 audit are untouched: inline podcast home refresh, one shared
HTTP client, event-driven wakeups. This entry is the only commit after the bump, so `stable`
stays on the bump commit, which is fine (no installed file changed).

### 2026-10-22 — Claude Code (pending issues from the audit and handoffs, uncommitted)

**What changed:** Paul asked to fix the pending issues. GitHub has only #11 open (waiting on the
reporter) and `known_bugs.md` lists nothing open, so the work came from the earlier handoff notes.
1. *A failed token refresh no longer deletes the saved login for a server hiccup*
   (`src/api/server/refresh_token.rs`). Only 400/401/403 mean the refresh token is dead; a 502/503/
   429/404 or a network error is transient. Transient failures are now also throttled to one retry
   per 15 s per server - the loop ticks several times a second and would otherwise hammer a
   struggling server (first version of this fix made 32 attempts in 8 s; caught in the live test).
2. *The podcast Home refresh no longer runs inside the draw loop* (`src/app.rs`, `src/main.rs`):
   it runs in a spawned task and a poll merges the result, like the episode-list prefetch. The
   selection is re-found at merge time, and any reorder of the list (`F`, `D`, the now-playing pin)
   discards a fetch already in flight so it can't undo the change. A failing fetch retries on the
   8 s cadence instead of every tick.
3. *Log growth:* the per-episode line on every refresh is now debug level, a missing progress
   record (404 for a never-played episode) is normal instead of a warning, and the log rotates at
   startup past 5 MB, keeping one `absotui.log.old` (`src/utils/logs.rs`).
4. *One shared HTTP client* for API calls (`src/utils/http_client.rs`): connections and TLS
   sessions are reused (idle ones dropped after 30 s). The progress lookup now reads the body of
   its 404 responses, because an unread body stops a connection from being reused.
5. *Small leftovers:* the missing-`ABSOTUI_SECRET_KEY` message is one clean 4-line text that now
   says to restart; `pop_message` converts newlines to CR+LF (raw mode otherwise staircases a
   multi-line message); the entered server address is trimmed of whitespace and trailing slashes
   when typed (a trailing `/` built `//login`); two stray `println!`/`eprintln!` in the login task
   that wrote raw text onto the live login screen were removed.

**How it was verified:** `cargo build`, `cargo test` (107 passed: 101 plus 6 new - refresh status
mapping and backoff, log rotation, the message text, address trimming), `cargo clippy
--all-targets` (only the 5 existing `too_many_arguments` warnings). Live against a fake server
(scratch config, Paul's server and session untouched), old v0.11.2 vs new build:
- 502 on the refresh endpoint: old deleted the saved login and dropped to the login screen with
  "session expired"; new kept the login, stayed on the library, 1 attempt (32 before the backoff).
- Podcast Home on a 110 ms server over 40 s: old had 4 input stalls over 300 ms (one per
  refresh), new none; median key latency 105 -> 60 ms; the list still refreshed 6 times.
- Connections for ~105 requests: old 106 (one per request), new 9.
- A 6 MB log at launch became `absotui.log.old` with a fresh 1.5 KB log.
- Address typed as ` http://127.0.0.1:18090/ ` logs in and is saved without the slash/spaces;
  the missing-key message renders as four lines at column 0.
- Regression sweep on the final binary: startup, idle CPU (4.4-4.7% vs 4.4-4.5%), memory, play
  start (2.51 -> 1.63 s), the `d`-key border fix and Auto Download (9 downloads, 9 files verified,
  28 MB peak) all unchanged or better. The first test harness run was invalid (its login helper
  used the old binary, which deleted the user itself) and was redone with the new build logging in.

**Not done / still open:** event-driven wakeups for the main loop (covers appear ~375 ms after
selecting; a bigger refactor), cover decode/resize still on the UI thread for very large images,
the first keypress swallowed when the terminal never answers the image query (ratatui-image's
reader thread), background threads printing status messages can still interleave with a redraw,
a few remaining stray prints on rare failure paths (`app.rs` decrypt errors, `crud.rs`, the three
"Failed to start playback session" `eprintln!`s), multi-track books re-download finished tracks
if a later one fails, a player that never becomes reachable can't be stopped, and Paul's own calls:
whether `R` should keep Home instead of reinitialising to Library, `/` from the episode view,
rustfmt, the AUR package (no account), #11 (waiting on the reporter). Not verified: real server,
real terminal, macOS.

**Open questions / handoff:** needs Paul's go-ahead to commit and push; a patch release would
need a changelog entry first (none written for these).

### 2026-10-22 — Claude Code (optimization scrub, uncommitted)

**What changed:** Paul asked for a full scrub for optimization before the next release. Measured
first (stack sampling of the running binary, a counter on database opens, scaling runs on 180 to
4,000 item libraries, startup timelines against a 110 ms server), then fixed what the numbers
showed. All uncommitted.
1. *Database (the big one):* every `crud.rs` call opened a new SQLite connection and re-parsed its
   SQL. The frame path made 57 opens/s on Home, 78/s while playing (per-row "downloaded" check,
   settings and player state read several times a frame, the loop's own reads), and SQLite was 70-80%
   of idle CPU. `open_db` now reuses one connection per thread (no locks, so nested calls cannot
   deadlock), caches prepared statements, sets a 500 ms busy timeout on every connection, and
   re-checks the file still exists every 2 s so a deleted database is never written through a stale
   handle (`src/db/crud.rs`).
2. *Startup no longer waits on GitHub:* the update check sat inside the startup `join!`, so the first
   screen waited for it. With github.com unreachable (reproduced with a proxy that accepts and never
   answers) v0.11.2 took 10.1 s to show anything; now 0.2 s. It runs in a spawned task, the banner
   appears when the answer lands (`poll_update_check`), with its own 8 s timeout (`src/app.rs`,
   `src/utils/check_update.rs`).
3. *Startup round trips:* the clock-sync ping runs alongside the libraries request instead of
   before it (the server's 401 still triggers renew-and-retry if the clock is off, checked with a
   server whose clock is +65 min), and the request concurrency cap went 8 -> 12 so ten progress
   lookups fit in one wave. First screen on a 110 ms server: 0.65 s -> 0.45 s (book library).
4. *Long lists build only the rows on screen* (`render_windowed_list` in `src/ui/tui.rs`): `render_list`
   built a `ListItem` for every row every frame (4,000 books = 4,000 strings and lines per frame).
   Checked against ratatui's own `List` across 5,460 length/height/offset/selection combinations and
   a 3,000-frame random scroll (identical drawn rows, offset and selection) - the check caught an
   ordering bug in my first version.
5. *Search results:* the filter and ~16 array clones ran every frame while results were on screen;
   now recomputed only when the query changes or the episode prefetch lands.
6. *Covers:* an HTTP error is no longer cached as if it were the image. (A first version also asked for
   `?width=600`; the real server showed that was wrong - see the real-account test below - and it was
   reverted before commit.)
7. *Progress sent as strings (found on the real account):* `sync_session` (the playback sync, every few
   seconds) sent `currentTime` and `timeListened` as JSON strings. The server stores what it is sent, so
   progress lookups later returned `"currentTime":"623"` and the app's own parser failed on it
   (`invalid type: string "623", expected f64`) and silently treated that episode as unfinished. Now the
   body sends numbers (`src/api/sessions/sync_open_session.rs`), and the progress parser accepts a number,
   a numeric string or null for `progress`/`currentTime`/`duration`, so records already stored as strings
   read correctly (`src/api/me/get_media_progress.rs`).

**Measured (idle CPU, v0.11.2 -> now, same moment, same machine):** Home 4.5% -> 1.1%; Home while
playing 6.1% -> 1.7%; Library 180 items 1.7% -> 0.9%; Library 4,000 items 3.3% -> 1.2%; search
results 4,000 items 6.7% -> 0.8%; podcast Home 7.3% -> 1.5%. Memory unchanged (about 21-28 MB).
Also: 30 queued keys 8.2 -> ~38 keys/s with the earlier loop change; connections for a podcast
refresh run 107 -> 13.

**How it was verified:** `cargo build`, `cargo test` (113 passed; new: connection reuse and
deleted-file reopen, the windowed-list comparisons), `cargo clippy --all-targets` (only the 5
existing `too_many_arguments` warnings). Live against the fake server with scratch config, old vs
new, plus a re-run on the final binary of: the `d`-key border fix, the 502 refresh case (login kept),
Auto Download (9 downloads, 9 files byte-verified, 30 MB peak), podcast refresh stalls (none),
log rotation, the missing-key message, address trimming, search results across several queries and
scrolling, play start (2.5 -> 1.55 s).

**Considered, measured, not changed:** a release profile with thin LTO + one codegen unit + stripped
symbols gives a 42% smaller binary (28.1 -> 16.2 MB) and ~3 MB less memory but no speed change
(first screen 156 vs 155 ms) and strips backtrace symbols; it also changes the CI release build, which
can't be tested locally, so it's left as a decision for a release with a CI dry run. Skipping redraws
when nothing changed would cut the remaining ~1% idle CPU but risks stale-screen bugs. A single
`/api/me` call instead of one progress request per episode would cut requests but pulls the whole
progress history each time.

**Real-account test (2026-10-22, Paul authorized it; read-only keys only, nothing playing, both of his
other instances closed first; database backed up; real config used in place):** the account's selected
library is the podcast one (`Podcasts-SUPERHOME`, 22 shows). New build vs installed v0.11.3, two launches
each: first screen 0.85/1.46 s vs 1.91/1.81 s; Home idle CPU 1.4% vs 5.4%; key latency while the list
refreshes median 40 ms with 0 of 160 keys over 300 ms vs median 42 ms with 5 of ~150 over 300 ms (max 870 ms);
Library idle 1.0% vs 3.9%; memory 30 vs 34 MB; clean quit 0.2 vs 0.5 s; no player started; no new errors.
Home, Library (22 items, scrolling) and search ("the": 10 matches by title or author) were read on screen and
render correctly. Server is Audiobookshelf 2.37.1 (HTTP/2; fresh connection 112-196 ms, reused ~79 ms).
Findings: (a) the server already serves covers as 400 px WebP by default, so the `?width=600` request made
them 3x larger (47 KB vs 14 KB) for nothing - reverted; my "huge original cover" worry came from the fake
server and does not apply to real Audiobookshelf; (b) the string-typed progress bug in item 7; (c) the new
log rotation moved the 54 MB log aside as `absotui.log.old` on first launch (Paul can delete it).
Afterwards: integrity check ok, 1 user, 9 download rows identical to baseline, 22 download files and no
`.part` files, one cover added, only the normal flag changes (`is_vlc_running` 1 -> 0 after the stale session was
recovered at startup, `is_vlc_launched_first_time` set). The startup recovery closed the session his closed
player had left open and synced that episode (his own last position), as any launch does.

**Real playback test (same day, Paul asked for it; mpv backend, first episode in New & Unfinished, ~13 s per
run, new build x2 and installed v0.11.3 x2, tmux screen capture + process list + database + log):** the
whole path works on the real account with both builds - server session started, mpv launched from the local
copy, player bar and moving position shown, `X` stopped it, mpv exited, `is_vlc_running` reset, session
closed on the server, clean `Q` quit in 0.2-0.4 s, no errors or warnings from the new build.
Findings: (a) with the machine's real audio output (PipeWire; default sink is a Bluetooth headset) mpv's own
clock advances ~1.5 s and then freezes - reproduced with plain mpv at volume 0, no absotui involved - so
the first two runs recorded only +2 s; with `ao=null` (a throwaway `MPV_HOME`, Paul's mpv config untouched)
playback advances normally. Environmental (headset asleep/not connected as audio), not an app bug; worth
telling Paul. (b) Play start on mpv is the same in both builds (player bar 0.83 vs 0.89 s, moving position
1.87 vs 1.93 s): mpv reports its position immediately, so the faster loading poll helps VLC only (the 2.5 -> 1.6 s
figure was VLC against the fake server). (c) A/B on the real server proved the string bug end to end: after the
new build's session the installed build read the episode's progress without error; 13 s into the installed
build's own playback its progress lookup failed with `invalid type: string`, i.e. the old `sync_session`
wrote the string and the new one writes numbers.
Side effects of the tests on the account (disclosed to Paul): that episode's saved position moved from 0 to 46 s
(it was unplayed), a few tens of seconds of listening time were added, and its stored `currentTime` is
currently string-typed again because the installed (old) build's sync was the last writer - the new build
reads it fine and overwrites it with a number on its next sync. Offered: a silent play + seek back to reset it.

**Not verified:** audible playback (the headset stalls the clock), VLC on the real account, macOS, and
book-library views on the real account (his selected library is the podcast one).
Throwaway worktree, build directories, the database backup copy and the temporary mpv config were deleted.

**Open questions / handoff:** needs Paul's go-ahead to commit and push; a patch release would need a
changelog entry (none written for the 2026-10-22 work after v0.11.3). Still open from earlier entries:
event-driven wakeups, big-cover decode off the UI thread (the 600 px request mostly avoids it), the
first keypress swallowed by terminals that never answer the image query, and a few stray prints on
rare failure paths.

### 2026-10-22 — Claude Code (v0.11.4 release)

**What changed:** Cut v0.11.4 (patch) at Paul's request, covering everything that landed on `main` after
v0.11.3: 63c134a (a failed token refresh only deletes the saved login on 400/401/403, transient ones
backed off 15 s; podcast Home refresh in a background task; one shared HTTP client; log rotation at
5 MB; clean missing-key message and CR+LF in status messages; address trimming; two stray login prints
removed), 8a58716 (playback position sent as numbers and read back leniently) and 6d3294d (the
optimization scrub: per-thread database connection reuse, windowed list rendering, search cache, update
check off the startup path, ping alongside libraries, concurrency 12, cover HTTP errors not cached). The
v0.11.3 changelog entry was frozen and a v0.11.4 one added (cf927ed) before cutting; the bump commit is
bc9746a.

**How it was verified:** `cargo test` (118 passed) and `cargo clippy --all-targets` (only the 5 existing
`too_many_arguments` warnings) before the changelog commit. Cut Release and Release workflows both
succeeded; all 12 assets are on the release, downloaded into a fresh directory and checked against
`SHA256SUMS.txt` (all OK). The x86_64 binary and the AppImage report 0.11.4; all three binaries contain the
new changelog text. Highest glibc requirement unchanged: 2.34 (x86_64), 2.18 (aarch64); macOS tarball is a
universal binary; `ubuntu-latest` is Ubuntu 26.04.1 and the build was unaffected. `main`, `stable` and the
tag sit on the bump commit and the four files the installer fetches from `stable` are byte-identical to the
release assets. The code itself was tested earlier today against a fake server and against Paul's real
account (see the entries above).

**Not verified:** a real `absotui --update` or fresh install from this release on any machine; the aarch64
and macOS binaries were inspected, not run; the AppImage ran with `APPIMAGE_EXTRACT_AND_RUN`, not through
FUSE; audible playback (Paul's Bluetooth headset stalls mpv's clock, see the playback entry); book-library
views on the real account.

**Open questions / handoff:** Paul's installed copy is still v0.11.3 and rewrites string-typed progress
whenever he listens until he runs `absotui --update`. The episode "They're Going to Bulldoze the Graves..."
sits at 0:46 from the tests (reset offered, not done). Still open from earlier entries: event-driven
wakeups, the first keypress swallowed by terminals that never answer the image query, a few stray prints
on rare failure paths, the release-profile (LTO + strip) decision, and Paul's own calls (`R` keeping Home,
`/` from the episode view, rustfmt, AUR, #11). This entry is the only commit after the bump, so `stable`
stays on the bump commit, which is fine (no installed file changed).

### 2026-10-22 — Claude Code (CI workflow, uncommitted)

**What changed:** Added `.github/workflows/ci.yml`: on every push to `main`, every pull request and manual
dispatch it runs `cargo build --locked`, `cargo test --locked` and
`cargo clippy --locked --all-targets -- -D warnings -A clippy::too_many_arguments` on ubuntu-latest and
macos-latest (cargo cache via Swatinem/rust-cache, 40 min timeout, older runs on the same branch cancelled,
read-only token). Nothing automated ran the tests before - `release.yml` only builds - and a unit test
caught a real deadlock in new code earlier today, which is why this was the first thing picked from the
"what next" list. `CLAUDE.md` no longer says there is no CI.

**How it was verified:** The workflow file parses as YAML (triggers, one job, a two-OS matrix) and the three
commands were run locally exactly as written: build ok, 118 tests passed, clippy clean. The suite was run 14
more times to look for flakiness (8 default, 3 single-threaded, 3 pinned to one CPU core): all passed.
Not run on GitHub yet.

**Not verified:** the workflow actually running on GitHub, and in particular the macOS job - the release
workflow already builds a macOS binary, but the tests have never been run on macOS (the mpv socket-path
limit and `Library/Preferences` paths are the likeliest places for a surprise). First run is cold (no
cargo cache), so expect several minutes. Trade-off to know about: `-D warnings` plus a moving `stable`
toolchain means a new Rust release can add a lint and turn CI red without any code change; if that gets
annoying the clippy step can be made advisory (`continue-on-error`) or the toolchain pinned.

**Open questions / handoff:** needs Paul's go-ahead to commit and push; the first push to `main` is the first
real run, so watch it and fix forward (a red macOS job is the thing to expect). Once it's green, a CI badge
in the README is a natural follow-up. The same workflow could later dry-run the LTO + strip release profile
(28 -> 16 MB) before it touches a real release.

### 2026-10-22 — Claude Code (CI: first run on GitHub, follow-up to the entry above)

**What changed:** Nothing in the workflow. This closes the "not run on GitHub yet" gap in the CI entry above.
`ci.yml` was pushed as 0d8a5cb and its first run (39857008719, cold cache) passed on both ubuntu-latest and
macos-latest: build, test and clippy all green, about 3 minutes per job. So the tests have now been run on
macOS for the first time, and the feared macOS surprises (mpv socket-path limit, `Library/Preferences`
paths) did not materialize. The one annotation is GitHub's Node 20 deprecation notice for
`actions/checkout@v4`, the same one the release workflows carry.

**Open questions / handoff:** A CI badge in the README is the natural follow-up. Still to watch: the first
time a new Rust release adds a clippy lint (CI would go red with no code change; make the clippy step
advisory or pin the toolchain if that bites). The LTO + strip release profile can now be dry-run on CI
before touching a real release.

### 2026-10-22 — Claude Code (tmux startup investigation: nothing to ship, one earlier claim corrected)

**What changed:** No code. Paul asked to fix the "slow tmux startup / lost first keypress" listed as open in the
2026-10-21 and 2026-10-22 entries. Investigating showed that claim was wrong as written: it came from a
*detached* tmux test session, which has no outer terminal to answer the image-protocol query. Corrected
picture: ratatui-image 11.0.6 detects tmux (`TERM` starts with `tmux` or `TERM_PROGRAM=tmux`) and runs
`tmux set -p allow-passthrough on` for the pane itself before querying, so with a real attached tmux over a
terminal that answers (Ghostty, Kitty, ...) startup is normal and the first key works. Measured with a real
tmux client attached to a pty that answers like Ghostty: first screen 0.3-1.4 s (noisy machine), first `j`
worked, every key moved exactly one row (checked on the actual tmux pane, not by byte matching).

**What is still true (narrow):** if the outer terminal never answers (silent), the query waits its full 2 s and
the library's leftover reader thread swallows the first keypress (reproduced: first `j` lost, 2.4-3.3 s start).
If the outer terminal answers late (3 s), the thread consumes the late replies and nothing leaks - the
installed v0.11.4 handled that cleanly.

**A fix was tried and reverted:** after a timed-out query, write `ESC [ 5 n` so tmux itself answers and the stuck
thread takes that reply instead of the key. It did stop the lost key in the silent case, but in the late-answer
case it made the thread exit early, so the late replies then reached the input handler as stray characters
(row 14 selected instead of 5 - letters like `c`, `i`, `O`, `R` are live keybindings). Reproduced twice against a
no-fix baseline, so it is a net loss and was not committed. Not worth a bigger change (our own poll()-based probe
with no helper thread, which would also have to replicate the library's tmux passthrough handling) for a
terminal that never answers, which I could not find in real use.

**How it was verified:** attached-tmux harness (tmux client on a pty that answers instantly / never / after 3 s)
against the new build and the installed v0.11.4, with the selected row read from `tmux capture-pane`. The
tree was reverted to HEAD and rebuilt; 118 tests pass.

**Open questions / handoff:** The 2026-10-21 entry's parenthetical "(e.g. tmux without passthrough)" is wrong -
ignore it. Test setups with a detached tmux session (or any pty with nothing answering) will always show the 2 s
wait and the lost first key; that is the harness, not tmux. Remaining open ideas from earlier entries are
unchanged (event-driven wakeups, central status-message channel, the LTO release profile).

### 2026-10-22 — Claude Code (event-driven main loop)

**What changed:** The main loop no longer sleeps and polls. It now waits for whichever comes first: a keypress or
resize (crossterm's `EventStream`), a wake-up from a background task, or a 250 ms tick for the things nothing
signals (title scroll, periodic refresh checks). Wake-ups come from a new `src/utils/wake.rs`
(`wake_main_loop()`); every SQLite write through `open_db` fires it (the `hooks` feature's `update_hook`), and
the places that hand results to the UI another way call it directly (update check, podcast fetch/add/remove
results, update/uninstall progress, cover cache writes, `clear_message`). Visible effect: a cover or the player
bar shows up the moment it is ready instead of at the next tick. Two things I had to get right along the way:
(1) `Terminal::clear()` asks the terminal for the cursor position, which blocks on the same reader the event
stream owns - the player bar took ~3 s to appear until I replaced both calls with `clear_screen` (clear + reset
the diff buffers; the cursor is hidden anyway). (2) `tokio::select!` picks randomly when a key and a wake are both
ready, which made a burst of queued keys about 15% slower; it is `biased` toward keys now. The `R` reload drops the
event stream around the recovery screen (that screen reads the terminal itself) and rebuilds it after.
CLAUDE.md's main-loop paragraph is updated with the rule for future code.

**Files:** `src/main.rs`, `src/utils/wake.rs` (new), `src/utils/mod.rs`, `src/db/crud.rs`, `src/app.rs`,
`src/logic/update_uninstall.rs`, `src/utils/cover_cache.rs`, `src/utils/pop_up_message.rs`, `Cargo.toml`/`Cargo.lock`
(crossterm `event-stream`, rusqlite `hooks`), `CLAUDE.md`.

**How it was verified:** `cargo test` 122 passed (three runs in a row, stable), `cargo clippy --locked
--all-targets -- -D warnings -A clippy::too_many_arguments` clean. Release build against a fake Audiobookshelf,
alternating with the installed v0.11.4 at the same moment on a quiet machine: new cover after selecting an item
264 -> 13 ms; player bar after pressing play 265 -> 123 ms; terminal resize unchanged (14 ms both); a single
keypress to first output unchanged (1 ms); 30 queued keypresses fully applied 0.74 s (old) vs 0.71 s (new),
median of 8 alternating runs; idle CPU about the same as before (home 0.5-1.3% vs 1.2-1.3%, playing 0.9-1.8% vs
1.6%, library 0.6-0.9% vs 0.7-1.0%) - so no busy loop, but also no real idle saving (it was already low). In a real
tmux client over a pty answering like Ghostty: server down, `R` -> recovery screen appears, `A` opens the address
editor and `Esc` leaves it (keys reach the recovery screen), server back, `r` -> recovers, keys work afterwards;
plain `R` with the server up reloads and keys still work; server down, `R`, `Esc` keeps the current data and keys
work; search typing (including a capital `R`, which must not trigger a reload) and `Esc`; `Q` quits at once.
Playback through VLC on the fake server: play, position advancing, pause (frozen), resume, stop - same as v0.11.4.
The earlier `d`-key screen-damage check still passes (old build damaged 3/3, this one 0/3).

**Not verified:** against Paul's real server or account (his app was not running; I did not start one against his
config for this change), in Ghostty itself, on macOS (crossterm reads the terminal differently there), and in a
long real playback session. Everything above is a fake server plus a pty, with timings from a machine that was
noisy earlier in the session - only same-moment A/B numbers are quoted.

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. No changelog entry; that belongs to the
release that ships this (it would be a user-visible "feels snappier" note, not a fix). Rule for anyone touching
the loop: while the event stream exists, `event::read`/`poll`, `cursor::position` and `Terminal::clear` block - drop
the stream first or use `clear_screen`. Remaining ideas from earlier entries: central status-message channel,
LTO/strip release profile.

### 2026-10-22 — Claude Code (event-driven main loop: committed and pushed)

**What changed:** Nothing in the code. Closes the "not committed" note in the entry above: with Paul's go-ahead the
event-driven main loop went to `main` as 4f67885 (together with the CLAUDE.md main-loop paragraph). The only change
between the last test run and the commit was one comment line above `biased;`.

**How it was verified:** Before committing: `cargo test` 122 passed and clippy clean with the CI flags. After
pushing: the CI run for 4f67885 passed on both ubuntu-latest and macos-latest (build, test, clippy).

**Open questions / handoff:** Not released - no changelog entry yet; a v0.11.5 would carry a short "covers and the
player bar appear the moment they are ready" note. Still not tried on Paul's real account, in Ghostty, or in a long
real playback session, so the first real-world look is whenever he runs a build from `main`.

### 2026-10-22 — Claude Code (v0.11.5 release)

**What changed:** Cut v0.11.5 (patch) at Paul's request. It carries one change since v0.11.4: the event-driven main
loop (4f67885) - covers, the player bar and refreshed lists appear the moment they are ready instead of at the next
tick. The v0.11.4 changelog entry was frozen to a plain string and a v0.11.5 one added (9d96e45) before cutting; the
workflow's bump commit is b171bdc. The CI badge, CI workflow and the tmux investigation entry from earlier today
were already in v0.11.4's tree or are not user-facing, so they are not in the changelog.

**How it was verified:** `cargo test` (122 passed) and clippy with the CI flags clean before the changelog commit;
CI on that push and on the earlier code commit passed on ubuntu and macOS. Cut Release and Release workflows both
succeeded (all three binary builds and the checksum job); all 12 assets are on the release, downloaded into a fresh
directory and checked against `SHA256SUMS.txt` (all OK). The x86_64 binary and the x86_64 AppImage report 0.11.5;
all three binaries contain the new changelog text and the frozen v0.11.4 entry. Highest glibc requirement, read
from the ELF table, is unchanged: 2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a universal binary. `main`,
`stable` and the tag all sit on the bump commit, and the four files the installer fetches from `stable`
(`hello_absotui.sh`, `config.example.toml`, `absotui.desktop`, `absotui.svg`) are byte-identical to the release
assets. Downloaded files were removed afterwards.

**Not verified:** a real `absotui --update` or fresh install from this release on any machine; the aarch64 and macOS
binaries were inspected, not run; the AppImage ran with `APPIMAGE_EXTRACT_AND_RUN`, not through FUSE; the new loop on
Paul's real account, in Ghostty, on macOS, or in a long real playback session (everything was a fake server plus a
pty and real tmux).

**Open questions / handoff:** Paul's installed copy is v0.11.4 until he runs `absotui --update`; the first real-world
look at the event-driven loop is whenever he does. If anything feels off (a screen that doesn't refresh, keys that lag,
CPU that doesn't settle), suspect the loop first: the rule for future code is in CLAUDE.md. This entry is the only
commit after the bump, so `stable` stays on the bump commit, which is fine (no installed file changed). Still open
from earlier entries: central status-message channel, the LTO release profile (can be dry-run on CI), and Paul's own
calls (`R` keeping Home, `/` from the episode view, rustfmt, AUR).

### 2026-10-23 — Claude Code (AUR PKGBUILD bumped to 0.11.5, uncommitted)

**What changed:** `packaging/aur-bin/PKGBUILD` and `.SRCINFO` (the draft AUR package `absotui-bin` from 2026-09-24,
unpublished) were two releases of history behind at pkgver 0.9.1; now 0.11.5 with fresh checksums (both tarballs and
`config.example.toml`; the desktop file and icon are unchanged). Dependencies were corrected against what the binary
actually runs: `vlc` stays the only hard dependency (it is the default player); `mpv`, `xdg-utils` (opens the browser
for SSO sign-in) and `kitty` + `gnu-netcat` (only used by the optional, off-by-default `cvlc_term` setting) are now
`optdepends`. `gnu-netcat` used to be a hard dependency - the 2026-09-24 note said the binary shells out to `nc`, but
that only happens inside `exec_nc`, which runs `kitty nc ...` when `cvlc_term` is on. The install script still lists
netcat as a hard dependency; left as is.

**How it was verified:** Checksums were computed from freshly downloaded v0.11.5 assets and match the release's
`SHA256SUMS.txt`. `makepkg -f --nodeps` in a scratch copy downloaded the sources, validated all four checksums
(config, desktop, icon, x86_64 tarball) and built `absotui-bin-0.11.5-1-x86_64.pkg.tar.zst`; the package holds
`/usr/bin/absotui`, the example config, the desktop file and the icon, `.PKGINFO` shows the expected depend/optdepends,
and the packaged binary reports 0.11.5 (glibc 2.34, no missing libraries). `.SRCINFO` regenerated with
`makepkg --printsrcinfo`. Scratch files removed.

**Not verified:** the aarch64 checksum (compared to the release's `SHA256SUMS.txt` and my own hash of the download, but
makepkg only builds the host architecture); an actual install into a clean Arch system; `namcap` (not installed);
publishing (still impossible: AUR registration is closed - checked 2026-10-23, the register page returns 503).

**Open questions / handoff:** Two gaps a published package would have, neither changed: (1) first run needs manual setup -
the app refuses to start without `~/.config/absotui/config.toml` and the login needs `ABSOTUI_SECRET_KEY` in
`~/.config/absotui/.env`, which the install script creates but a pacman package can't; a `.install` file with
`post_install()` instructions would cover it. (2) In-app Settings > Update/Uninstall runs the install script, which
would drop a copy in `/usr/local/bin` that shadows the pacman-managed `/usr/bin/absotui`; AUR users should update through
pacman instead. Also: `pkgver` and the `sha256sums_*` arrays need bumping on every release.

### 2026-10-23 — Claude Code (AUR package: first-run message, uncommitted)

**What changed:** Added `packaging/aur-bin/absotui-bin.install` (and `install=absotui-bin.install` in the PKGBUILD, plus the
matching line in `.SRCINFO`). It closes the first of the two gaps listed in the entry above: after `pacman -S`
the package prints the one-time per-user setup - create `~/.config/absotui`, copy the example config there, and
write an `ABSOTUI_SECRET_KEY` into `.env` (same `od ... /dev/urandom` recipe the install script uses, and guarded so
an existing config or key is never overwritten). It also says VLC is the default and how to get mpv, and to update through
pacman or the AUR helper rather than the in-app updater (the second gap is still there in the code; the message just warns
about it).

**How it was verified:** `makepkg -f --nodeps` in a scratch copy built the package with the `.INSTALL` script inside; I ran
its `post_install` to read the output and ran the three printed commands against a temporary home directory: the config
and a 64-hex-character key were created, a second run changed nothing (same key, same config, a line added to the config
survived), and the resulting `config.toml` parses with sections player/auth/downloads. Scratch files removed. (One of my
test commands was blocked by the safety check for an `rm -rf` on a `$HOME`-derived path; I did not work around it, and
redid the test with a fresh `mktemp` directory and no removal.)

**Not verified:** the message as pacman actually prints it, and a real install on Arch; fish users get the same commands
(`$(...)` and `||` work in fish 3.4+, older fish would need adjusting). Publishing is still blocked by closed AUR registration.

**Open questions / handoff:** Still open: the in-app Settings > Update/Uninstall would put a copy in `/usr/local/bin` that
shadows the pacman binary - a code change (e.g. detect a package-managed install) for whenever the AUR package is real.
`pkgver` and the `sha256sums_*` arrays need bumping on every release.

### 2026-10-23 — Claude Code (dry run of a smaller release build on CI, nothing shipped)

**What changed:** No change on `main`. Paul asked for the LTO + strip release profile to be dry-run on CI. I pushed a
throwaway branch, `lto-dryrun`, with two things: a `[profile.release]` block in `Cargo.toml` (`lto = "thin"`,
`codegen-units = 1`, `strip = true`) and `.github/workflows/lto-dryrun.yml`, which builds the same three targets on the
same runners with the same `taiki-e/upload-rust-binary-action` that `release.yml` uses, but in its `dry-run` mode (builds
and archives, uploads nothing to any release). It also ran `cargo test --release` on x86_64. The workflow only triggers on
pushes to that branch, so it is inert elsewhere. **The branch could not be deleted afterwards:** the repository ruleset
"No forced Push" (id 25515489, applies to `~ALL` branches, no bypass actors) blocks deletion, and I did not touch the ruleset.
`lto-dryrun` therefore still exists on GitHub; it is harmless and reusable for a later dry run (push to it to re-run).

**Results (CI run 40017841096 vs the shipped v0.11.5 assets):** all three builds and the 122 tests passed under the profile.
Binary size: x86_64 29.3 -> 16.8 MB (-43%), aarch64 26.7 -> 14.0 MB (-48%), macOS universal 50.6 -> 29.7 MB (-41%).
Download (tar.gz) size: 10.0 -> 7.0 MB, 9.7 -> 6.3 MB, 18.8 -> 13.2 MB (about -30% each). Highest glibc requirement
unchanged (2.34 x86_64, 2.18 aarch64); the macOS binary is still universal (x86_64 + arm64) and the x86_64 and macOS
binaries run (`--version`). Build time: Linux jobs about the same as a real release (4-5 min); the **macOS job took about 10
min instead of about 3.5** (both architectures built with one codegen unit). Locally, the CI-built x86_64 binary vs the
shipped one, alternating runs on a quiet machine: first screen 102 vs 102 ms, idle CPU 0.25-0.30% vs 0.30% (home) and 0.40%
vs 0.40% (playing), memory 19-21 vs 21-22 MB, 30 queued keys 0.64 vs 0.67 s, new cover 13 vs 13-15 ms, player bar 120 vs
120 ms, and the same play/pause/resume/stop behavior - no speed difference either way.

**Not verified:** the AppImage step (skipped in the dry run; it packages the same binary), aarch64 and macOS binaries beyond
`--version`/inspection (the aarch64 one was not run), and a real release with the profile. Costs to weigh: stripped binaries
lose function names in backtraces (a crash report with `RUST_BACKTRACE=1` would show addresses; panic messages keep
file and line); local `cargo build --release` gets slower; the macOS release job is about 6 minutes longer.

**Open questions / handoff:** Paul decides whether to put the `[profile.release]` block on `main` and ship it in the next
release - it is four lines in `Cargo.toml`. Deleting `lto-dryrun` needs a change to the ruleset (his call), or just leave it.

### 2026-10-23 — Claude Code (LTO + strip: decided not to adopt)

**What changed:** Only this file. Paul reviewed the dry-run results in the entry above and decided not to adopt the profile;
recorded under Standing decisions. Plain stripping without LTO was also measured and is not worth it either: the shipped
x86_64 binary goes 29.3 -> 23.2 MB (-21%) but the download only 10.0 -> 9.1 MB (-9%), with the same loss of backtrace names;
nearly all of the large saving comes from LTO, which is what slows the builds.

**How it was verified:** Sizes measured on the shipped v0.11.5 x86_64 binary with `strip`; the LTO figures are from CI run
40017841096. No code changed, so no build/test run was needed.

**Open questions / handoff:** The `lto-dryrun` branch still exists on GitHub (the "No forced Push" ruleset blocks deleting it).
It is inert and can be reused: pushing to it re-runs the dry-run workflow.

### 2026-11-07 — Claude Code (dependency refresh)

**What changed:** Paul asked whether the TUI stack is current. Checked every direct dependency against crates.io: the TUI core
already is (`ratatui` 0.30.2 and `crossterm` 0.29.0 are the newest releases; Rust 1.98, edition 2024). Then, at his request, a low-risk
refresh (commit f5fda50): `cargo update` within the existing requirements (tokio 1.53 -> 1.54.1, reqwest 0.13.5, ratatui-image
11.0.6 -> 11.1.0 (latest stable; 12 is only at rc.3), ratatui-textarea 0.9.4, rusqlite 0.40.2, clap, serde_json, config, log, id3,
pty-process, futures; about 197 packages in the lock), `dotenv` -> `dotenvy` (dotenv is unmaintained since 2019, RUSTSEC-2021-0141;
one call in `main.rs`), and removal of `serde_derive` (declared, never used directly). The tokio bump exposed a latent race in two
`refresh_token` tests: the mock server closed the connection without reading the request, so the OS could reset it and the client lose
the reply (the 401 case failed every run). Bisected to tokio alone (every other suspect, tested one at a time from the old lock,
passed); the mocks now read the request first. Test code only.

**How it was verified:** `cargo build --locked`, `cargo test --locked` (122 passed, five runs in a row plus one single-threaded; the
fixed test 30/30), the exact CI clippy command clean, and a release-profile build. Live against a throwaway fake Audiobookshelf with its own
config, ports and VLC (Paul's server, config and session untouched): login with no `ABSOTUI_SECRET_KEY` in the environment (proves `dotenvy`
reads `.env`; token saved encrypted), relaunch decrypts it and loads Home, Settings > Player renders, playback through VLC with a ranged
stream fetch, progress syncs as numbers (`{"currentTime":11,"timeListened":11}`), stop closes the session and VLC exits; startup in a silent
terminal is 2.1 s on both the installed v0.11.5 and the refreshed build, so the `ratatui-image` bump did not change it.

**Not verified:** macOS (CI covers it on push), Paul's real server and terminal, mpv playback, cover rendering in a terminal that answers the image
query, and `cargo audit` (not installed, so no vulnerability scan was run).

**Left alone on purpose:** the major-version bumps (rusqlite 0.41, magic-crypt 6, dirs 7, sha2 0.11, base64 0.23, getrandom 0.4) and ratatui-image 12
(release candidate). `magic-crypt` encrypts the saved login, so a major bump needs a test proving existing saved tokens still decrypt before it
ships. `vlc-rc` (last published 2022, one use) works and is only worth watching.

**Open questions / handoff:** Not released - no user-visible change, so no changelog entry; it will ride the next release. Worth installing
`cargo-audit` once for a real vulnerability scan.

### 2026-11-07 — Claude Code (cheap hardening after the vulnerability scan, uncommitted)

**What changed:** `cargo audit` (installed today, 0.22.2) found one real advisory, RUSTSEC-2024-0430 in `magic-crypt` (unauthenticated AES-CBC,
no key-derivation function, unsound memory use; the advisory lists no patched version, so the 6.0 release is not a known fix) and one
warning (`paste` unmaintained, via `image` -> exr/rav1e). Practical risk is low for a local single-user app, but two cheap gaps
sat next to it, and Paul asked for those first (the `magic-crypt` replacement is a separate, bigger decision):
1. *Secret files are owner-only.* `.env` and `db.sqlite3` were `0644`. New `src/utils/private_files.rs`: the database is created `0600`
   if missing (an empty file is a valid new SQLite database) and tightened if it already exists, in `open_db` (`src/db/crud.rs`); `.env`
   is tightened at startup if present (`src/main.rs`). Content is never touched; group/other access is removed only when present.
   The installer (`hello_absotui.sh`) now `chmod 600`s `.env` after generating or finding it, and the AUR first-run snippet creates
   it under `umask 077`.
2. *No more guessable example key.* The README manual steps, the installer's post-install hint, its "Option 3" steps and the in-app
   missing-key message all told users to write `ABSOTUI_SECRET_KEY=secret`; they now generate a random 64-hex key with the same
   `od ... /dev/urandom` recipe the installer already used. The Option 3 text also wrote the name in lowercase
   (`absotui_secret_key`), which the app never reads, so those steps could not have worked; fixed. The in-app message is two short
   command lines (5 lines total, each under 78 characters) because a single long line wrapped mid-path on an 80-column terminal.

**How it was verified:** `cargo build`/`test` (129 passed: 122 plus 7 new - tightening, leaving owner-only files alone, never
creating a missing `.env`, creating `0600`, not truncating, SQLite accepting the pre-created empty file, and the message wording/width)
and the exact CI clippy command are clean. Live with throwaway config dirs (the real `~/.config/absotui` was not touched): a fresh start
creates `db.sqlite3` as `0600` and tightens a `0644` `.env`; an existing `0666` database with a row in it becomes `0600` and keeps the
row; every printed command (README, AUR, installer hint, the two in-app lines) was executed in a scratch HOME and produced a 64-char key
in an uppercase-named `.env`; the installer's config step makes a new `.env` `0600` and tightens an existing `0644` one without changing
the key; the in-app message renders on 80x24 without wrapping, the failed login saves no user, and a login with the key it told us to
generate saves an encrypted token.

**Not verified:** macOS and CI (the permission calls are plain Unix, so CI should cover them on push); Paul's real files (they are
still `0644`, inside a `0700` home - they tighten the next time he runs a build with this change); a `.env` that is a symlink (the
permission change follows it to the target); `absotui.log` is left as is (it holds the server address and username, not tokens).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead; no changelog entry yet (invisible except the message text and
permissions; it rides the next release). Still open: replacing `magic-crypt` with an authenticated cipher plus a proper key derivation, with a
fallback that still decrypts existing saved tokens (the real fix for RUSTSEC-2024-0430), and optionally trimming the `image` crate's formats
to drop `paste`. A scheduled `cargo audit` CI job would currently fail on the `magic-crypt` advisory unless it is ignored on purpose.

### 2026-11-07 — Claude Code (magic-crypt replaced with an authenticated cipher)

**What changed:** The `cargo audit` advisory RUSTSEC-2024-0430 (`magic-crypt`: unauthenticated AES-CBC, no key-derivation function, unsound
memory use, no patched version) is closed by removing the crate. `src/utils/encrypt_token.rs` now stores saved logins as `v2:` + base64 of
`[Argon2id memory KiB u32][iterations u8][lanes u8][salt 16][nonce 12][AES-256-GCM sealed]`: a fresh random salt per value gives each its own
key (Argon2id at OWASP's minimum, 19 MiB / 2 passes / 1 lane, about 10 ms per operation in a release build), and the cost parameters and salt
are authenticated as associated data. A stored header asking for more than 256 MiB / 10 passes / 4 lanes is refused before any work, so a tampered
database cannot make startup allocate gigabytes. Anything without the prefix is the old format, which is still READ (never written):
AES-256-CBC, PKCS#7, key = SHA-256 of the secret, an all-zero IV, standard base64, reimplemented with `aes` + `cbc` + `sha2` so the vulnerable crate
can go. At startup `App::new` re-saves a login that is still in the old format in the new one (`upgrade_saved_login`, only when both values
decrypted and the access token is non-empty); the login and refresh paths use `encrypt_token`, so they now write `v2:`. `magic-crypt`, `crc-any`,
`des`, `tiger` and `md-5` left the lock; `aes-gcm`, `argon2`, `aes`, `cbc` and a handful of small RustCrypto crates came in (the crates are
the current generation: aes 0.9, cbc 0.2, aes-gcm 0.11, argon2 0.6). The README now says the saved login is encrypted and the two files are
owner-only; CLAUDE.md's encryption line is updated.

**How it was verified:** `cargo build`/`test` (138 passed: 129 plus 9 new - round trip, empty token, same token stored differently each time, wrong
secret, a flipped byte anywhere in the cost/salt/nonce/ciphertext/tag, a hostile cost header, garbage and truncated values, fixed legacy vectors,
the legacy-format test) and the exact CI clippy command are clean; `cargo audit` now reports no vulnerability (only the `paste` unmaintained warning).
Before the dependency was removed, the reimplemented old-format decryption was checked against the real `magic-crypt` on 400 random secret/token pairs
(all matched) and four fixed vectors from it were baked into the tests. Live against a throwaway fake server with its own config: the installed
v0.11.5 (old crate) logged in and stored plain-base64 values (108 and 24 chars); this build then started on that database, upgraded both to `v2:`
(171 and 87 chars), loaded Home, and a second start did no further upgrade; a fresh login with this build stores `v2:` and decrypts on relaunch; a
wrong secret shows the existing "can't be decrypted" screen and leaves the database untouched; a one-character change in a stored value is rejected.

**Not verified:** macOS and CI (pure Rust, no platform code); a login upgrade and a token refresh in the same startup (the refresh margin is ten
minutes, so a short-lived fake token had already refreshed at login; both paths use `encrypt_token`, which the unit tests cover); a database with
several users (only the default user's tokens are decrypted, so only theirs are upgraded, the others when they become the default).

**Open questions / handoff:** The upgrade is one-way: an OLDER Absotui cannot read `v2:` values (the live test showed the "can't be decrypted" screen),
so rolling back after updating means logging in again - the release notes say so. The Argon2 cost is the OWASP minimum and is stored per value, so it
can be raised later without a migration. Still open: trimming the `image` crate's formats to drop the unmaintained `paste` warning, and a scheduled
`cargo audit` CI job (it would now pass apart from that warning).

### 2026-11-07 — Claude Code (v0.11.6 release)

**What changed:** Cut v0.11.6 (patch - hardening, no new feature) at Paul's request, carrying everything since v0.11.5: the dependency refresh
(f5fda50), the owner-only secret files and random-key setup text (1478f5b), and the replacement of `magic-crypt` with AES-256-GCM under an
Argon2id-derived key plus the startup upgrade of existing logins (5d17713). The v0.11.5 changelog entry was frozen and a v0.11.6 one added (0b9c207);
the workflow's bump commit is 75256dd. The README now says the saved login is encrypted and the two files are owner-only.

**How it was verified:** `cargo test` (138 passed) and the CI clippy command clean before the changelog commit; CI on the code push passed on ubuntu and
macOS. Cut Release and Release workflows succeeded (all three binary builds and the checksum job); all 12 assets are on the release and every
downloadable file matches `SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.11.6; both Linux binaries contain the new code (AES-256-GCM, Argon2id,
the upgrade log line, the new setup text) and neither contains the old crate's name. Highest glibc requirement is unchanged: 2.34 (x86_64), 2.18 (aarch64);
the macOS tarball is a universal binary. `main`, `stable` and the tag sit on the bump commit and the four files the installer fetches from `stable` are
byte-identical to the release assets (the served installer has the `chmod 600` step). `ubuntu-latest` was Ubuntu 26.04 and the build was unaffected.
End to end with the RELEASED x86_64 binary: the previous release (v0.11.5) logged in against a throwaway fake server and stored plain-base64 values
(108 and 24 characters); v0.11.6 started on that database, loaded Home, upgraded both to `v2:` (171 and 83 characters), left `.env` and `db.sqlite3` at mode
600, and a second start worked. Earlier in the session (debug build): fresh login stores `v2:`, a wrong secret shows the existing "can't be decrypted"
screen with the database untouched, a one-character change in a stored value is rejected, and the previous release cannot read an upgraded database.

**Not verified:** a real `absotui --update` or fresh install from this release on any machine; the aarch64 and macOS binaries were inspected, not run; the
AppImage ran with `APPIMAGE_EXTRACT_AND_RUN`, not through FUSE; the upgrade on Paul's real database (his own copy is still v0.11.5 until he runs
`absotui --update`); a login upgrade and a token refresh in the same startup.

**Open questions / handoff:** The upgrade is one-way - an older Absotui cannot read the new format (the in-app changelog says so). Paul's real `.env` and
`db.sqlite3` become owner-only the first time he runs this version. Still open: trimming the `image` crate's formats to drop the unmaintained `paste` warning,
a scheduled `cargo audit` job, and the remaining major-version bumps (rusqlite 0.41, dirs 7, sha2 0.11, base64 0.23, getrandom 0.4; `magic-crypt` is gone).
This entry is the only commit after the bump, so `stable` stays on the bump commit, which is fine (no installed file changed).

### 2026-11-07 — Claude Code (the open actions after v0.11.6, uncommitted)

**What changed:** Paul asked for every open action from the v0.11.6 handoff. All of it is uncommitted, waiting on his go-ahead.
1. *The last audit warning is gone.* `paste` (unmaintained) came in through two image formats, EXR (`pulp`) and AVIF (`rav1e`), and
   `ratatui-image`'s `image-defaults` feature switches on every `image` format. It is off now, and `image` is limited to
   `jpeg, png, webp, gif, bmp`. Covers reach the app three ways (the Audiobookshelf cover endpoint, iTunes artwork URLs for podcast search,
   ID3 pictures in episode MP3s), so those five cover everything realistic; all 309 covers in Paul's cache are WebP or JPEG. A cover in a
   format that is no longer built (AVIF, EXR, TIFF, QOI...) would simply show no cover, like a missing one - `image::load_from_memory(..).ok()`
   at the three decode sites. `cargo audit` is now fully clean, and the lock went from 535 to 481 packages.
2. *The five major-version bumps:* rusqlite 0.41.1, dirs 7.0.0, sha2 0.11, base64 0.23, getrandom 0.4. Only rusqlite needed a code change
   (`update_hook` now takes `&mut Connection`, so `open_db` has `let mut conn`). dirs 7's `lib.rs`, `lin.rs` and `mac.rs` are byte-identical to 6.0.0.
3. *`.github/workflows/audit.yml`:* `cargo audit` every Monday, on pushes to `main` and PRs that touch `Cargo.lock`, and on demand, with a prebuilt
   `cargo-audit` (`taiki-e/install-action`). A known vulnerability fails it; warnings are printed only. Ignored advisories would go in
   `.cargo/audit.toml`. CLAUDE.md mentions it.
4. *AUR draft:* `PKGBUILD` and `.SRCINFO` are at 0.11.6 with the checksums from the release's `SHA256SUMS.txt` (only the two tarballs changed).
5. *Stray prints:* a failed playback start (book, episode, Home episode) used to `eprintln!` raw text onto the live screen and leave "Loading the
   media..." stuck; it now shows "Couldn't start playback - check the server connection and try again" on the status row (the error was already
   logged). Two decrypt errors in `App::new` and a database error in `select_default_usr` went from `println!` to the log. The two `eprintln!`s
   left in `main.rs` run after `ratatui::restore()`, which is fine.
6. *A test for item 1:* `covers_in_every_supported_format_decode` (in `cover_cache.rs`) decodes a tiny JPEG, PNG, lossy and lossless WebP, GIF and BMP.
   It fails if a format is dropped (checked by removing GIF).

**How it was verified:** `cargo build --locked`, `cargo test --locked` (139 passed: 138 plus the new one; five full runs and one single-threaded, all
green) and the CI clippy command are clean; `cargo audit` reports nothing. Real data: a throwaway program built with exactly the new `image`
features decoded all 309 covers in Paul's cache (147 JPEG, 162 WebP), read-only. Live against a fake Audiobookshelf with its own config, port and
mpv socket (null audio; Paul's two running instances and his real config were not touched): login through the TUI saves `v2:` tokens with `.env` and
the database at 0600; a restart goes straight to the library; with the server returning a plain-text 502, pressing play shows the new status line and
logs the error; with the server healthy, play starts mpv, the position advances, syncs go out as numbers, `X` closes the session and saves progress,
mpv exits, and the flags reset. A legacy login made by the REAL v0.11.5 release binary (downloaded, checksum-verified) is read and upgraded to `v2:`
by the new build, and a database with blanked tokens no longer prints raw text on the screen (the cause is in the log). The scheduled job's logic
was checked locally: a lock with vulnerabilities exits 1, a warning-only lock exits 0, `--deny warnings` exits 1, and `.cargo/audit.toml` ignores work.
The AUR package was built with `makepkg` in a scratch copy: all four checksums pass, the package holds the four expected files, and the packaged
binary reports 0.11.6.
Size and build time (v0.11.6 sources in a throwaway worktree vs the current tree, both built cold with `cargo build --release --locked`, same machine): 24.22 MB -> 22.79 MB (-6%), 362 -> 312 compiled libraries, and the build time did not change (47 s vs 46 s here), so the gain is the clean audit and the smaller dependency set, not speed.

**Not verified:** `audit.yml` itself running on GitHub (the install action and the cron trigger can only be exercised by pushing); macOS (CI covers
it on push); the aarch64 AUR checksum beyond matching `SHA256SUMS.txt`; a cover in an unsupported format on a real server; Paul's real server and
terminal with this build; a long real playback session; VLC (the live playback test used mpv).

**Open questions / handoff:** Nothing here is released; no changelog entry yet (the only visible change is the status message, plus the
smaller binary). Correction to the v0.11.6 release entry above: Paul's installed copy is already v0.11.6 (checked 2026-11-07 evening), so his
`.env`/database are being tightened and his login upgraded by his own use. Still open, and deliberately not touched because each is a design
decision or needs something I can't do: the status-message channel (background threads still print straight to the terminal), multi-track books
re-downloading finished tracks when a later one fails, a player that never becomes reachable can't be stopped, the in-app updater putting a copy
in `/usr/local/bin` that would shadow a pacman-installed binary (matters only once the AUR package is published; registration was closed), the
unreproduced stray `L`/`J` cells, Paul's own calls (`R` keeping Home, `/` from the episode view, rustfmt), and issue #11's real-authentik test.

### 2026-11-07 — Claude Code (the open actions after v0.11.6: committed and pushed)

**What changed:** Nothing in the code. Closes the "uncommitted" note in the entry above: with Paul's go-ahead the work went to
`main` as two commits, f6a84f8 (image formats trimmed, five major bumps, `audit.yml`, playback-start message, stray prints) and
8c3c6db (AUR draft at 0.11.6). Before committing: fetched (nothing new upstream), `cargo build`/`test` (139 passed) and the CI
clippy command clean, and `cargo audit` exits 0 with no warnings.

**How it was verified:** After pushing, CI for 8c3c6db passed on both ubuntu-latest and macos-latest (build, test, clippy), and the
new "Security audit" workflow ran for the first time on GitHub (triggered because the push changed `Cargo.lock`) and passed, so the
`taiki-e/install-action` install of `cargo-audit` works there. The weekly cron trigger has not fired yet (first run Monday 06:23 UTC).

**Open questions / handoff:** Not released - no changelog entry; a v0.11.7 would carry the playback-start message and the smaller
binary. The weekly audit will turn red if a new advisory is published against a dependency; the fix is a `cargo update` or, for a
deliberate exception, an entry in `.cargo/audit.toml`. The still-open list is unchanged from the entry above.

### 2026-11-07 — Claude Code (optimization scan after the open-actions commit, no code changes)

**What changed:** Nothing in the repo (this entry only). Paul asked for a scan before the next release. Measured the current
`main` (8c3c6db, release build) against a fake Audiobookshelf with its own config, port and mpv socket - Paul's two running
instances, his config and his database were not touched; the only real-data reads were process stats (`ps`) and the shape of
his log (line counts by tag).

**Baseline (fast 24-core desktop, loopback; same-moment comparisons only):** first screen 0.12 s (600 books), key to screen
~5 ms even when it swaps a cover image, `Q` to exit 10 ms, idle CPU 0.1-0.25% on every view, 39 MB memory. Playing a book
through mpv for 3 minutes: 0.2% CPU, memory flat at 38.9 MB, 4 redraws/s (just the tick), one sync request per ~12 s, 482
bytes of log. Paul's real instance after 2 h 24 m: 25 s of CPU in total (~0.3% average), 35.7 MB, a quiet log. Library size:
5,000 books 50 MB, 20,000 books 105 MB; j/k stay ~5 ms; search typing ~0.4 ms per character at 20,000.

**Findings, most valuable first:**
1. *Startup (and `R`, and library switch) waits for the whole library listing and the listening stats.* `App::new` joins four
   requests and the first screen waits for the slowest. Home itself is ready after ~0.2 s. With 50 ms latency on a 20 Mbit/s link
   the first screen takes 0.56 s for 600 books but 3.7 s for 5,000 (the listing is 8.7 MB in my fake, ~1.7 KB per book), and the
   same wait repeats on every `R`. On loopback it is invisible (0.12-0.21 s up to 20,000 books). The server ignores `minified=1`
   in v2.37.1 (the listing always uses `toOldJSONMinified()`, read in the server source), so nothing to gain there. Options: fetch
   the stats lazily or in the background (small), load the library listing in the background like the podcast episode lists
   (medium - the Library arrays are parallel and filled together), and enable reqwest's `gzip` feature.
2. *No compression and no User-Agent.* The client sends neither `Accept-Encoding` nor `User-Agent` (checked on the wire).
   Audiobookshelf itself does not compress, so compression only helps behind a proxy that does (Caddy `encode`, nginx `gzip`,
   Cloudflare); my fake's JSON gzips 30x but real libraries will be less repetitive, so treat that as an upper bound. A missing
   User-Agent can make some proxies/WAFs refuse the request. Both are one-line client settings.
3. *Podcast mode chats constantly.* The Home refresh runs every 8 s for as long as the app is open: one personalized request plus
   one progress request per listed episode. Measured with a 22-show fake: 13 requests per refresh, 1.6 requests/s, ~5,900 per
   hour per open instance (up to ~9,400 with 20 episodes listed; Paul has two instances open all day). CPU is negligible; the cost
   is network and server chatter. Idea: refresh promptly when playback ends or stops, otherwise every ~60 s, and not while the view
   isn't Home. Startup also fetches every show's full episode list in the background (22 requests, 15 MB for 22 shows x 300
   episodes, ~0.1 s CPU) and again on every `R`; only needed for search and opening a show, so it could wait for first use.
4. *Smaller:* after each `R` memory rises to a plateau - 5,000 books 51 -> 89 MB after ~8 reloads and flat after that (not a
   leak: with `MALLOC_ARENA_MAX=1` it plateaus at 60 MB; glibc arenas on a 24-core machine). Series-grouped Library rebuilds its
   row list every redraw: 1.4% idle CPU at 20,000 books (0.5% ungrouped, 0.5% at 5,000 grouped). The cover cache is never pruned
   (~14-55 KB per cover; 309 covers = 17 MB for Paul). Idle redraws happen 4x/s even when nothing changed (0.1-0.25% CPU here,
   would be a few % on a weak laptop CPU).

**Checked and fine:** startup request chain is 3 round trips (ping+libraries, then personalized/items/collections/stats, then
the progress lookups); no wake storms (draws stay at 4.1/s while playing); search is cheap at 20,000 books; token refresh runs every
~50 min and a failure after resume from sleep recovered through the 15 s backoff; no stray log growth.

**Not verified:** a real Audiobookshelf (response sizes and timings are from my fake; real stats/listing server time unknown),
macOS, VLC (the playback scan used mpv), weak CPUs, the 2 s wait in terminals that never answer the image query (known, not fixable
in the library). The podcast episode-list size per episode (2.3 KB) is my estimate of the real expanded shape.

**Open questions / handoff:** Nothing is committed or changed in code. If Paul wants any of the above: the smallest worthwhile
batch is stats off the startup path + reqwest `gzip` + a User-Agent + slower idle podcast refresh; the library-listing-in-background
change is the one with real risk (parallel arrays) and only pays off for big libraries on slow links. `absotui.log.old` (49 MB,
from the old 54 MB log, 2026-10-22) is still in Paul's config folder and can be deleted by him. Test-setup notes: a pty harness
must answer the image query's last request (`ESC[5n` -> `ESC[0n`) or the library waits 2 s; to attach `eu-stack` to a child the
harness must call `prctl(PR_SET_PTRACER, any)` first (ptrace_scope is 1), but `eu-stack` takes 1.7 s per sample so it is no use
for sampling.

### 2026-11-07 — Claude Code (the small network batch from the optimization scan, uncommitted)

**What changed:** Paul asked for the "small batch" from the scan above. Four changes, all about network use:
1. *Stats no longer hold up the first screen* (`src/app.rs`, `src/main.rs`, `src/ui/tui.rs`): the listening stats load in a
   background task started in `App::new` and are merged by `poll_stats`; until they arrive the Stats screen shows "Loading your
   listening stats..." instead of an all-zero page. A failed fetch is now logged (it was silent) and still gives the empty summary.
2. *gzip*: reqwest's `gzip` feature is on, so API calls send `Accept-Encoding: gzip` and decode it. It only matters behind a proxy that
   compresses (Audiobookshelf itself does not). The download client opts out (`no_gzip`, audio is not compressible and its resume uses
   Range), and the ranged ID3 read for embedded covers sends `Accept-Encoding: identity` explicitly - tower-http only adds gzip when the
   header is absent, and a compressed partial response would be useless. Three new crates in the lock: `async-compression`,
   `compression-codecs`, `compression-core`.
3. *User-Agent*: `absotui/<version>` on the API client, the download client and the two SSO clients (some proxies and firewalls refuse
   a client that sends none). The GitHub update check keeps its own existing header.
4. *Calmer podcast Home refresh* (`refresh_podcast_home_if_stale` now takes `is_playing`; the timing is the pure function
   `podcast_refresh_due`): every 8 s while something plays and for 30 s after it stops (the last progress sync can land late, and a
   finished episode has to drop out), and also when you arrive on Home from another screen; otherwise every 60 s.

**How it was verified:** `cargo build`/`test` (146 passed: 139 plus 4 for the refresh timing, 3 for the client headers), the exact
CI clippy command and `cargo audit` (exit 0) are clean. One test was mutation-checked: without the `identity` header the ranged-read
test fails (it sees `accept-encoding: gzip`). Live, release build vs the installed v0.11.6, against a fake Audiobookshelf with its
own config, ports and mpv (null audio) - Paul's instances, config and server were not touched:
- First screen with a stats endpoint that takes 3 s: 3.05 s -> 0.12 s (three alternating runs each). The Stats screen shows the
  loading line, then the same content as the old build (checked on the text: "Total: 99h39m ... Daysactive: 134"), about 3 s after launch.
- Headers on the wire: old sent no `Accept-Encoding` and no `User-Agent`; new sends `gzip` and `absotui/0.11.6` on every API call,
  the `/status` probe and `/login`; the download request carries the User-Agent and no `Accept-Encoding`. Against a server that gzips
  JSON, the startup bytes went from 1.07 MB to 35 KB and everything still decoded and drew (my fake's JSON is very repetitive, so that
  ratio is an upper bound; real libraries will compress less, and with a server that does not compress there is no change).
- Podcast cadence over 290 s, new build: refreshes at 0, 60, 120 s idle; an immediate one when returning to Home at 140 s; every ~8 s
  while playing (150-175 s); three more at ~8 s spacing after pressing stop; then the next at 259 s (60 s later). The old build refreshed
  every 8.2 s while idle. That is 12 refreshes in 290 s instead of about 36, and the idle part drops to one per minute.

**Not verified:** a real Audiobookshelf or a real proxy (gzip, the User-Agent, and the real stats timing are unknown - the 3 s stats
delay is simulated); the ID3 range fetch on a live server (the fake's episodes carry no embedded-cover id, so only the unit test
exercises it); macOS (CI covers it on push); VLC (the playback in the cadence run used mpv); the refresh cadence on a very slow link
(a refresh that takes longer than 8 s just delays the next one, as before).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead; no changelog entry yet (it would be a short "faster start on
slow connections, fewer background requests in podcast mode" note in a v0.11.7 together with the earlier uncommitted-then-pushed
hardening). Still open from the scan: the library listing still blocks the first screen on slow links (the real fix is loading it in
the background, which touches the parallel arrays), the full episode lists are still fetched at startup and on `R` for every show,
the memory plateau after repeated `R`, the series-grouped Library rebuilding its rows every redraw, and an unpruned cover cache.

### 2026-11-07 — Claude Code (small network batch: committed and pushed)

**What changed:** Nothing in the code. Closes the "not committed" notes in the two entries above: with Paul's go-ahead the batch went to
`main` as 7572c0a (stats in the background, gzip, User-Agent, calmer podcast Home refresh, header tests) and db4b4ba (the scan and batch
entries in this file).

**How it was verified:** Before committing: `cargo test` (146 passed), the CI clippy command and `cargo audit` clean. After pushing: CI
for db4b4ba passed on both ubuntu-latest and macos-latest (build, test, clippy) and the Security audit workflow passed on the new lock
(three added crates).

**Open questions / handoff:** Not released - no changelog entry yet. A v0.11.7 would carry two user-visible notes: a faster first screen
when the server is slow to answer the stats request, and far fewer background requests in podcast mode while idle (one refresh a minute
instead of one every 8 s). Still open from the scan: loading the library listing in the background, fetching show episode lists on first
use instead of at startup, the memory plateau after repeated `R`, the series-grouped Library row rebuild, and cover cache pruning.

### 2026-11-07 — Claude Code (v0.11.7 release)

**What changed:** Cut v0.11.7 (patch) at Paul's request. It carries everything on `main` since v0.11.6: the cover formats trimmed to
JPEG/PNG/WebP/GIF/BMP (drops the last audit warning, binary about 6% smaller), the five major dependency bumps, the playback-start
failure message, and the small network batch (stats in the background, gzip, `absotui/<version>` User-Agent, podcast Home refresh once a
minute when idle). The v0.11.6 changelog entry was frozen to a plain string and a v0.11.7 one added (8e0e042) before cutting; the workflow's
bump commit is 74ea319. The weekly `audit.yml`, CI changes and AUR draft are not user-facing and are not in the changelog.

**How it was verified:** `cargo test` (146 passed), the CI clippy command and `cargo audit` clean; CI on the changelog push passed on ubuntu and
macOS before the release was cut. Cut Release and Release workflows both succeeded; all 12 assets are on the release, downloaded into a fresh
directory, and every file listed in `SHA256SUMS.txt` matches. The x86_64 binary and the x86_64 AppImage (run with
`APPIMAGE_EXTRACT_AND_RUN`) report 0.11.7; all three binaries contain the new changelog text, the "Loading your listening stats" line and the
frozen v0.11.6 entry. Highest glibc requirement, read from the ELF table, is unchanged: 2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a
universal binary. `main`, `stable` and the tag all sit on the bump commit, and the four files the installer fetches from `stable`
(`hello_absotui.sh`, `config.example.toml`, `absotui.desktop`, `absotui.svg`) are byte-identical to the release assets. The released x86_64
binary, run against a throwaway fake server with its own config, reached the first screen in 0.13 s and sent `User-Agent: absotui/0.11.7` and
`Accept-Encoding: gzip` on all 11 requests.

**Not verified:** a real `absotui --update` or fresh install from this release on any machine; the aarch64 and macOS binaries were inspected,
not run; the AppImage was not run through FUSE; the release against Paul's real server, a real proxy, or a long real session; which Ubuntu
the `ubuntu-latest` jobs ran on this time (not looked at; the build succeeded).

**Open questions / handoff:** Paul's installed copy is still v0.11.6 until he runs `absotui --update`. The AUR draft in `packaging/aur-bin/`
is still at 0.11.6 (`pkgver` and the sha256 arrays need the usual bump, using the new `SHA256SUMS.txt`). This entry is the only commit after
the bump, so `stable` stays on the bump commit, which is fine (no installed file changed). Still open from the scan: loading the library
listing in the background (decided not to do it without a real report of slow startup), episode lists on first use instead of at startup,
the memory plateau after repeated `R`, the series-grouped Library row rebuild, cover cache pruning.

### 2026-11-07 — Claude Code (AUR draft bumped to 0.11.7)

**What changed:** `packaging/aur-bin/PKGBUILD` and `.SRCINFO` (the unpublished draft `absotui-bin`) moved from 0.11.6 to 0.11.7. Only the two
tarball checksums changed (x86_64 and aarch64); the example config, desktop file and icon are byte-identical to 0.11.6, so their checksums stay.
Dependencies and the first-run message are unchanged.

**How it was verified:** The five source files were downloaded fresh from the v0.11.7 release and hashed myself; all match the release's
`SHA256SUMS.txt`. `.SRCINFO` regenerated with `makepkg --printsrcinfo`. `makepkg -f --nodeps` in a scratch copy validated all four checksums for
the host architecture (config, desktop, icon, x86_64 tarball) and built `absotui-bin-0.11.7-1-x86_64.pkg.tar.zst`: it holds the binary, example
config, desktop file and icon, `.PKGINFO` shows the same depend and optdepends as before, and the packaged binary reports 0.11.7 with no missing
libraries. Scratch files were removed.

**Not verified:** the aarch64 checksum beyond matching `SHA256SUMS.txt` and my own hash of the download (makepkg only builds the host
architecture); an install into a clean Arch system; `namcap`; publishing (AUR registration was closed as of 2026-10-23, not rechecked).

**Open questions / handoff:** `pkgver` and the two tarball checksums need the same bump on every release. Still true: the in-app Settings >
Update/Uninstall would put a copy in `/usr/local/bin` that shadows a pacman-installed binary, which matters only once the package is published.

### 2026-11-11 — Claude Code (sponsoring set up; SSO sign-in address fixed, uncommitted)

**What changed:**
1. *Sponsoring (pushed as 8aa37cf with Paul's go-ahead):* `.github/FUNDING.yml` was the blank template left from Toutui, so no
   Sponsor button could show; it now says `github: pdwaldrop`. The README has a short, optional "Sponsoring" note under Notes. Paul's
   Sponsors page (github.com/sponsors/pdwaldrop) went public on 2026-11-08. The repo's Settings > General > Features > Sponsorships
   checkbox is Paul's to tick.
2. *SSO sign-in address (uncommitted):* the reporter on #11 tested v0.11.7 against authentik on 2026-11-10. Sign-in works, but
   Audiobookshelf refused to save `http://127.0.0.1:41729/callback` as an allowed address, so they set the list to `*`. Cause, read in the
   server source: its check for "Allowed Mobile Redirect URIs" is `^\w+://[\w\.-]+(/[\w\./-]*)*$`, which has no room for a port number,
   and it is the same in every release from v2.10 to v2.37.2 (v2.7 was stricter still). So the address our README and our error message
   told admins to add could never be saved, and `*` lets any address receive a sign-in (a crafted link could deliver someone's login to a
   stranger). Upstream PR advplyr/audiobookshelf#5719 (opened 2026-11-11) touches the same check but still rejects ports.
   Fix: the default address is now `http://127.0.0.1/callback` (no port), which the server accepts. Absotui listens on port 80 where the
   system allows it (`try_listen`); otherwise (most Linux systems: unprivileged ports start at 1024) the sign-in screen says the browser
   will show a "can't connect" page and asks for the address from its address bar, using the paste box that already existed. A failed
   listen is no longer an error. `sso_callback_port` is now optional; 41729 (the old default, present in most config.toml files) and 80
   count as unset; any other value is still honored for servers whose allowed list is `*`. If the server rejects an address with a port,
   the message says to remove `sso_callback_port` and allow the port-less address. `config.example.toml`'s `[auth]` block has new text and
   no key; `hello_absotui.sh` drops the five old `[auth]` lines (exact matches only) during an update, because its merge keeps any user line
   the example lacks and the old comment described the port address. README's SSO section rewritten, including a warning against `*`.

**How it was verified:** `cargo build`/`test` (151 passed: 146 plus a port-less default that passes a Rust copy of the server's check,
a port address that fails it, the paste wording, an unavailable port giving no listener, the port error message, and the legacy 41729
value) and the CI clippy command clean; `bash -n` on the installer. Installer merge, in a harness that runs the real `install_config`
with network/checksum/player steps stubbed, three updates in a row each, output parsed with `tomllib`: the v0.11.7 example as installed
(old lines removed, new text once, one `[auth]`, stable), the same with a custom port 41730 plus custom backend/count (all kept, old lines
removed), a fresh install (stable from the second run; the first merge drops the `#### SIGN-IN ####` heading, which the unchanged
installer also does), and a copy of Paul's own config.toml (read-only copy; nothing outside `[auth]` changed). Live, release build vs the
installed v0.11.7, against a fake Audiobookshelf + identity provider that copies the server's flow (allowed-list check, session cookie,
mobile redirect, PKCE verification) and a stub browser that follows the redirects with curl and records where it ends:
- Default config: Absotui sent `http://127.0.0.1/callback`, the browser ended on it, the screen asked for the address, the paste signed in
  ("Connected as ssouser", token stored as `v2:`), the server saw state, code and PKCE all match.
- Old config with `sso_callback_port = 41729`, server offering password and SSO: username prompt offers SSO, port-less address sent,
  junk and wrong-state pastes each got the hint on screen (read with a private tmux server), the real paste signed in.
- Custom port 41730 with `*`: picked up by itself, no paste.
- Address not allowed: message names `http://127.0.0.1/callback`, nothing saved. Port address not allowed: message says to remove
  `sso_callback_port`. Esc while waiting: back to the login screen, nothing saved.
- Installed v0.11.7 against a server allowing `http://127.0.0.1/callback`: sends the `:41729` address and is refused (the reported problem).
- The sign-in screen at 80x24: the three-line instruction fits.

**Not verified:** a real Audiobookshelf + real identity provider (the reporter's setup is the real test); a real browser (the stub is
curl - real browsers keep the address in the bar on a "can't connect" page, but HTTPS-only modes were not tried); listening on port 80
for real (impossible here; on macOS non-root programs can usually bind low ports, untested); macOS overall.

**Open questions / handoff:** Needs Paul's go-ahead to commit and push; a release (v0.11.8) is what gets it to users, since the binary,
`config.example.toml` and `hello_absotui.sh` all change (the stable-sync workflow handles the two files as usual). The reply on #11
(asking the reporter to replace `*` with `http://127.0.0.1/callback` once the release is out) is drafted, waiting on Paul's approval. A
comment on upstream #5719 asking for ports on loopback addresses is optional and also Paul's call.

### 2026-11-11 — Claude Code (v0.11.8 release)

**What changed:** With Paul's go-ahead the SSO address fix went to `main` as e304ade (plus 84455a1, the dialog entry), and v0.11.8 (patch)
was cut for it. The v0.11.7 changelog entry was frozen (both of its `{VERSION}` uses, the header and the User-Agent line, now read 0.11.7)
and a v0.11.8 one added (30217af); it credits hntrhfr for the authentik test. The workflow's bump commit is 3fff772.

**How it was verified:** `cargo test` (151 passed) and the CI clippy command clean; CI passed on ubuntu and macOS for both the fix and the
changelog push before cutting. The first Release run failed on a network error ("socket hang up" uploading `config.example.toml` from the
aarch64 job), which cancelled the macOS job and skipped the checksum job; nothing was half-uploaded. Re-running the failed jobs (same run,
attempt 2) succeeded for all four. All 12 assets are on the release, downloaded fresh, and every file matches `SHA256SUMS.txt`. The x86_64
binary and AppImage report 0.11.8; all three binaries contain the v0.11.8 entry, the frozen v0.11.7 entry and the new paste wording. Highest
glibc requirement unchanged: 2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a universal binary. `main`, `stable` and the tag sit on the bump
commit, and the four files the installer fetches from `stable` are byte-identical to the release assets; the served installer contains the
old-`[auth]`-line cleanup and the served example config has the new address and no `sso_callback_port`. The released x86_64 binary, against
the fake Audiobookshelf + identity provider: default config signs in through the paste with `http://127.0.0.1/callback` (state, code and PKCE
all checked, token stored as `v2:`, Home shown); a custom port with `*` signs in by itself.

**Not verified:** a real `absotui --update` or fresh install from this release; the aarch64 and macOS binaries were inspected, not run; the
AppImage ran with `APPIMAGE_EXTRACT_AND_RUN`, not through FUSE; SSO against a real Audiobookshelf, a real identity provider and a real browser.

**Open questions / handoff:** The reply on #11 (ask the reporter to replace `*` with `http://127.0.0.1/callback` on v0.11.8) is drafted and
waits on Paul's approval. The AUR draft is still at 0.11.7 (`pkgver` and the two tarball checksums). A comment on upstream
advplyr/audiobookshelf#5719 about allowing ports on loopback addresses is optional, Paul's call. If a Release run fails again on an upload
network error, re-running the failed jobs is safe: re-uploads replace assets of the same name, and the checksum job regenerates from what
is actually on the release. This entry is the only commit after the bump, so `stable` stays on the bump commit.

### 2026-11-11 — Claude Code (reply posted on #11; AUR draft bumped to 0.11.8)

**What changed:** With Paul's approval of the exact wording, the reply on #11 is posted (issuecomment-6815706538): it explains the
port problem, asks the reporter to replace `*` with `http://127.0.0.1/callback` on v0.11.8, and describes the Linux paste step.
`packaging/aur-bin/PKGBUILD` and `.SRCINFO` (unpublished draft) moved from 0.11.7 to 0.11.8. Three checksums changed this time: both tarballs
and `config.example.toml`, which changed in this release; the desktop file and icon did not.

**How it was verified:** The five source files were downloaded fresh from v0.11.8 and hashed myself; all match the release's `SHA256SUMS.txt`.
`.SRCINFO` regenerated with `makepkg --printsrcinfo`. `makepkg -f --nodeps` in a scratch copy passed all four checksums for the host
architecture and built `absotui-bin-0.11.8-1-x86_64.pkg.tar.zst`: the same four files as before, the packaged binary reports 0.11.8 with no
missing libraries, `.PKGINFO` depends/optdepends unchanged, and the packaged example config has the new sign-in address. Scratch files removed.

**Not verified:** the aarch64 checksum beyond matching `SHA256SUMS.txt` and my own hash; a clean Arch install; `namcap`; publishing (AUR
registration is still closed - Paul's screenshot on 2026-11-08 showed "temporarily closed", HTTP 503, no manual queue).

**Open questions / handoff:** Watch #11 for the reporter's result on v0.11.8 - it is the first real check of the port-less address and the
paste step. `pkgver` and the checksums need the same bump on every release.

### 2026-11-12 — Claude Code (header version and Now Playing box layout)

**What changed:** Paul asked whether the version in the header and the Now Playing content would look better centered vertically.
Header: its box has two content rows, so one line can't be centered; the version moved into the top border, right-aligned, mirroring
the library name (it takes the border-title color), with a fallback to the old first-row position when both titles don't fit (long
library name under about 50 columns). Now Playing: the box kept a blank spacer row above the title, which only looked centered with the
key-binding line hidden; Paul keeps it on, so it was bottom-heavy. The box now fits its content: 5 rows with key bindings, 4 without
(`player_box_height` in `player_tui.rs`, used by both `render_player` and `standard_layout`, so the reserved gap always matches). The list
gains a row. No status-message row was affected: row 3 from the bottom is still the box's bottom border, and row 6 is only used on the
login screen.

**How it was verified:** `cargo test` (151 passed) and the CI clippy command clean. Live against a fake book library with real mpv
playback (null audio) in a private tmux server: box drawn directly under its title border, toggling `B` shrinks and grows it with no stray
lines, nothing-playing layout fine, header at 80/60/48 columns with a long library name (both titles fit) and the fallback below that.
Before/after screenshots rendered with `vhs` in Paul's Ghostty theme (Gruvbox palette, JetBrains Mono) and shown to him.

**Not verified:** Paul's real terminal and server (the screenshots are xterm.js via vhs, not Ghostty), macOS.

**Open questions / handoff:** Committed with Paul's go-ahead; going out in v0.11.9.

### 2026-11-12 — Claude Code (v0.11.9 release)

**What changed:** Cut v0.11.9 (patch) at Paul's request, carrying the header and Now Playing layout change (7adf1d1): the version sits in
the header's top border, and the Now Playing box fits its content with no blank row. The v0.11.8 changelog entry was frozen and a v0.11.9 one
added (e12a1b4); the workflow's bump commit is c3ee098.

**How it was verified:** `cargo test` (151 passed) and the CI clippy command clean; CI passed on ubuntu and macOS for both pushes before the
cut (the macOS job queued about ten minutes this time). Cut Release and Release succeeded on the first attempt; all 12 assets are on the
release, downloaded fresh, and every file matches `SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.11.9; all three binaries carry the
new entry and the frozen v0.11.8 one. Highest glibc requirement unchanged: 2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a universal
binary. `main`, `stable` and the tag sit on the bump commit and the four files the installer fetches from `stable` are byte-identical to the
release assets. The released x86_64 binary, playing a book through mpv against the fake server in a private tmux server: version in the
header border, Now Playing box without the blank row, and one row shorter with key bindings hidden.

**Not verified:** a real `absotui --update` or fresh install; the aarch64 and macOS binaries were inspected, not run; the AppImage ran with
`APPIMAGE_EXTRACT_AND_RUN`, not through FUSE; Paul's real terminal and server.

**Open questions / handoff:** The AUR draft is at 0.11.8 (needs the usual `pkgver` and checksum bump for 0.11.9). #11 is waiting on the
reporter's result with v0.11.8's sign-in address. This entry is the only commit after the bump, so `stable` stays on the bump commit.

### 2026-11-12 — Claude Code (AUR draft bumped to 0.11.9; made part of every release)

**What changed:** `packaging/aur-bin/PKGBUILD` and `.SRCINFO` (unpublished draft) moved from 0.11.8 to 0.11.9. Only the two
tarball checksums changed; the example config, desktop file and icon are byte-identical to 0.11.8. Paul asked for this bump to
happen on every release from now on, so it is now step 5 of CLAUDE.md's release section and a standing decision above.

**How it was verified:** The five source files were downloaded fresh from v0.11.9 and hashed; all match the release's
`SHA256SUMS.txt`. `.SRCINFO` regenerated with `makepkg --printsrcinfo`. `makepkg -f --nodeps` in a scratch copy passed all four
checksums for the host architecture and built `absotui-bin-0.11.9-1-x86_64.pkg.tar.zst`: the same four files as before, the
packaged binary reports 0.11.9 with no missing libraries (glibc 2.34), and `.PKGINFO` depends/optdepends are unchanged. Scratch
files removed.

**Not verified:** the aarch64 checksum beyond matching `SHA256SUMS.txt` and my own hash; a clean Arch install; `namcap`;
publishing (AUR registration still closed as of Paul's 2026-11-08 check).

**Open questions / handoff:** none new. #11 is still waiting on the reporter's result with v0.11.8's sign-in address.

### 2026-11-21 — Claude Code (code review; progress rollback and second-instance fixes, uncommitted)

**What changed:** Paul asked for a review of `src` for bugs and optimization. It found 10 issues, ranked; he asked to fix
the top two, which share one cause: the startup "leftover session" sync assumed the saved `listening_session` row only
exists after a crash, but a normal stop leaves it behind (already synced).
1. *Progress rollback:* every launch, and every quit with nothing playing, re-sent that row's old position
   (`PATCH /api/me/progress`), undoing listening done since on another device. Now the startup recovery
   (`recover_session_left_playing`, `src/logic/sync_session/sync_session_from_database.rs`) only runs when the
   previous run really exited mid-playback (`is_vlc_running` still "1" and no other Absotui running), and an idle
   quit never syncs anything.
2. *A second Absotui stopped the first one's playback:* its startup (and an idle quit) stopped the shared player,
   closed the first instance's session, and reset the shared database flags. New `src/utils/instance_lock.rs`:
   every running Absotui holds a shared OS file lock on `instance.lock` in the config folder (released by the OS
   even on a crash), so startup and quit can tell whether another copy is alive and then leave its player, session
   and flags alone. `wait_prev_session_finished` now returns a `PlaybackTask` guard held for the length of each
   playback task, so Q knows whether this process owns the playback (instead of trusting the shared flag).
The other 8 findings (Auto Download pruning manual downloads, mpv paused in the first second, VLC seek while paused,
player left running after the last track, three per-frame/blocking costs, long comments) are not fixed yet.

**How it was verified:** `cargo build`/`test` (156 passed: 151 plus 5 new - the lock probe, a registered instance seen
until it lets go, the probe leaving no lock, and the playback-task count) and the CI clippy command are clean. Live,
against a throwaway fake Audiobookshelf with its own config folder and its own mpv socket directory (Paul was playing
an episode at the time; his player was confirmed untouched afterwards), new build vs the installed v0.11.9:
- Play, stop (X), quit; set the server's position to 3000 s as if from another device; relaunch, quit while idle:
  new build sent no progress or close (still 3000 s); v0.11.9 pushed the stale 124 s back on launch and again on quit.
- Crash: `kill -9` mid-playback, relaunch: the orphaned mpv was stopped, the session closed and the last real position
  (513 s) synced, flag reset - recovery still works.
- Two copies: second new-build copy started and quit while the first played: the first's mpv stayed up and kept
  syncing; v0.11.9 as the second copy stopped the first's player and closed its session at once.
- Q while playing: one close + one progress push, mpv gone, app exited.

**Not verified:** macOS (the lock is std's `flock`; CI runs the unit tests there on push); VLC (tests used mpv); Paul's
real server and setup; two copies started at the very same instant (each could think it's alone - harmless beyond the
old behavior).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead; a release would need a changelog entry. The two
copies still share one player port/socket, so pressing play in either copy takes over playback (as before, by design).

### 2026-11-21 — Claude Code (rollback fix pushed; Auto Download no longer prunes manual downloads, uncommitted)

**What changed:** The progress-rollback / second-instance fix from the entry above went to `main` as b003306 with Paul's
go-ahead; CI passed on ubuntu and macOS (so the new lock tests pass on macOS too). Then review finding 3: with Auto
Download on, its sync deleted every download outside its window, including ones made by hand with `d` (Home only).
Downloads now record who made them: a new `is_auto` column in `downloads` (`src/db/crud.rs`, setup moved into
`create_downloads_table`), set by `download_book`/`download_episode`'s new `is_auto` argument - true from the Auto
Download sync, false from `d`. The sync prunes only `is_auto` rows (`list_auto_downloaded_ids`). Existing rows are
migrated once: they count as automatic for a user who has Auto Download on (so pruning keeps working for them as before)
and manual for everyone else. Correction to the review finding's example: `d` only works on Home, not Library, so the
real triggers are a `d` on a Continue Listening book beyond the Auto Download count, or a downloaded podcast episode that
drops out of New & Unfinished (e.g. pushed out of the server's "Newest Episodes" shelf) before it was played.

**How it was verified:** `cargo build`/`test` (159 passed: 156 plus 3 new - the one-time migration by user setting, that
it runs only once, and that only automatic downloads of the asked kind are listed) and the CI clippy command are clean.
Live against a throwaway fake server with its own config and runtime folders, Auto Download on with a count of 1 and
two books in Continue Listening: the new build auto-downloaded the first book, a `d` on the second book downloaded it,
and the next refresh kept both; after the first book left Continue Listening, a refresh removed it (row and file) and
kept the manual one. The installed v0.11.9 with the same steps deleted the manual download at the next refresh. The new
build opening v0.11.9's database added the column and marked its existing download as automatic (user had it on).

**Not verified:** podcasts live (same code path as books, covered by the listing test); macOS (CI runs the tests on push).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. A gap this makes more visible: `d` only works on
Home, so a manual download whose book or episode leaves Home can no longer be removed from inside the app (true before
this change too whenever Auto Download was off). A small Downloads list in Settings would close it. Remaining review
findings 4-10 are untouched.

### 2026-11-21 — Claude Code (Auto Download fix pushed; Settings > Downloads, uncommitted)

**What changed:** The Auto Download fix from the entry above went to `main` as cccd194 with Paul's go-ahead (CI green on
ubuntu and macOS). Then, at Paul's request, a new **Settings > Downloads** screen (between Auto Download and Player): every
download the user has, from every library (books first, then episodes, each by title), with its size on disk and "auto"
on the ones Auto Download made; the panel below shows the kind, the author or podcast, who downloaded it, size and file
count (and how many files are missing on disk); `d` deletes the selected download's files and row. It closes the gap noted
above - `d` only works on Home, so a download whose item had left Home couldn't be removed from inside the app. Deleting
the item that is playing is refused ("Stop playback first..."). The list is loaded when the screen opens (sizes come from
the files then, never per frame) and reloads by itself when a download is added or removed while it's open - a counter
bumped by `insert_download`/`delete_download` (`downloads_version`), checked by `App::poll_downloads_list` in the main loop.
The Auto Download description now says downloads made with `d` are kept, and README's offline bullet mentions the screen.

**How it was verified:** `cargo build`/`test` (161 passed: 159 plus 2 new - listing order/kinds/tracks/users, and the
on-disk size and missing-file count) and the CI clippy command are clean. Live against a throwaway fake server with its own
config, runtime and mpv folders (mpv with null audio): the screen lists an automatic and a manual download with correct
sizes, file counts and totals; a slow manual download started on Home appeared on the open screen by itself when it
finished; `d` removed the row and files and moved the selection, and the last removal leaves "Nothing downloaded yet." with
navigation keys still safe; with a downloaded book playing, `d` refused and kept it, and after stopping it removed it; the
`?` keymap lists the screen's keys. An 80x24 terminal first squeezed the list to nothing (two fixed panels), so the
details and help share one 7-row panel; checked at 80x24 and 120x36.

**Not verified:** podcast episodes on the screen (same code path as books; the listing test includes an episode); macOS;
a library with hundreds of downloads (sizes are one `stat` per file when the screen opens).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead; it's a user-visible feature for the next release's
changelog. Remaining review findings 4-10 are untouched.

### 2026-11-21 — Claude Code (v0.12.0 release; AUR draft bumped)

**What changed:** With Paul's go-ahead the Settings > Downloads screen went to `main` as 8c52dec, then v0.12.0 was cut
(minor - a new user-facing screen, same call as v0.9.0/v0.10.0/v0.11.0). It carries everything since v0.11.9: the startup
and idle-quit progress rollback fix and the second-instance fix (b003306), Auto Download keeping downloads made with `d`
(cccd194), and Settings > Downloads (8c52dec). The v0.11.9 changelog entry was frozen and a v0.12.0 one added (3788177);
the workflow's bump commit is 21e548e. The AUR draft (`packaging/aur-bin/`) is at 0.12.0: only the two tarball checksums
changed.

**How it was verified:** `cargo test` (161 passed) and the CI clippy command clean; CI on 3788177 passed on ubuntu and
macOS before the cut. Cut Release and Release succeeded on the first attempt (all three builds and the checksum job); all
12 assets are on the release, downloaded fresh, and every file matches `SHA256SUMS.txt`. The x86_64 binary and AppImage
(run with `APPIMAGE_EXTRACT_AND_RUN`) report 0.12.0; all three binaries contain the new changelog entry, the frozen
v0.11.9 one, the Downloads screen and the instance lock. Highest glibc requirement unchanged: 2.34 (x86_64), 2.18
(aarch64); the macOS tarball is a universal binary. `main`, `stable` and the tag sit on the bump commit and the four
files the installer fetches from `stable` are byte-identical to the release assets. AUR: the five sources match
`SHA256SUMS.txt`, `makepkg -f --nodeps` in a scratch copy passed all four host checksums and the packaged binary reports
0.12.0 with no missing libraries.

**Not verified:** a real `absotui --update` or fresh install from this release; the aarch64 and macOS binaries were
inspected, not run; the AppImage was not run through FUSE; the new code on Paul's real server and setup (all live tests
were against fake servers).

**Open questions / handoff:** Paul's installed copy is v0.11.9 until he runs `absotui --update`; the first launch of
0.12.0 on his machine will not re-send old progress, and his existing downloads count as automatic only if Auto Download
is on. Remaining review findings 4-10 are untouched.

### 2026-11-21 — Claude Code (review findings 4-6: playback edge cases, uncommitted)

**What changed:** Paul asked for findings 4-6 from the 2026-11-21 review.
4. *Paused in a track's first second (or after a jump to 0:00 while paused):* the player reports no position under 1 s,
   and `PlayerSession::next_status` looped until it did, so the playback task stopped handling chapter jumps, token
   refresh and Mark Finished. It now returns a new `PlaybackStatus::Waiting` about once a second (`src/player/session.rs`;
   fast 150 ms polling only while a track is opening), every playback loop treats it as "nothing to record", and podcast
   Home's Mark Finished check moved to the top of its loop so it also works then.
5. *Seeking while paused:* VLC can only seek reliably as pause-seek-play, which leaves it playing, while the player bar
   still said paused. A seek now marks playback as resumed when the player is VLC (`Player::seek_resumes_playback`; mpv
   keeps its pause and the flag). Also, a chapter jump into another file of a multi-file book marks it playing (the new
   file always starts playing). While testing, VLC turned out to drop roughly half the seeks sent to it while paused - in
   v0.11.9 too - because the three commands went out as three writes; on Linux they now go as one write, and all 8 test
   seeks from paused and 6 while playing landed. macOS keeps its existing two-part send with the 0.5 s pause (untested).
   Seeking a paused VLC without play was tried first and rejected: seeks were lost, landed late or froze playback ~10 s.
6. *Player left running after the last track:* the final Finished branches (book online/offline, episode, episode
   offline, podcast Home) now close the player with `quit_gracefully` (no macOS `pkill VLC`).

**How it was verified:** `cargo build`/`test` (164 passed: 161 plus 3 new - next_status against a fake mpv control socket:
paused in the first second, paused at 0:00 after starting, and a real position; mutation-checked: without the Waiting
return both pause tests time out) and the CI clippy command are clean. Live against a throwaway fake server with its own
config, runtime and mpv folders and VLC on its own port (51299), new build vs v0.11.9:
- mpv: pause at ~6 s, jump to 0:00 (U), next chapter (P): new build moved to ~60 s still paused; v0.11.9 left the jump
  pending and stayed at 0:00. Paused skips keep mpv paused with the flag unchanged.
- VLC: pause, then p/u/P/U - new build ends playing with the flag and player bar saying so, at the right position each
  time; v0.11.9 showed paused while playing and lost two of four seeks.
- A 12-second book played to its end: new build closed mpv and VLC; v0.11.9 left mpv running until quit.

**Not verified:** macOS (the VLC two-part send and its 0.5 s pause are unchanged and untested); podcast Home's Mark
Finished while paused at 0:00 live (the moved check is the same code; podcast flows weren't in the fake server).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. A remaining VLC quirk, not changed: at exactly
0:00 VLC reports no position, so the saved position isn't updated and a chapter jump from there is computed from the last
known position. Remaining review findings 7-10 (per-frame costs, blocking sleep, long comments) are untouched.

### 2026-11-24 — Claude Code (review findings 7-10, and a flaky test found on the way; uncommitted)

**What changed:** Correction to the entry above first: findings 4-6 were committed and pushed with Paul's go-ahead as
eaae9f6 (CI green on ubuntu and macOS); they are not in a release yet. Then findings 7-10:
7. *Podcast episode Info panel:* it built a copy of the show's title and author for every episode on every frame just to
   read the first; both Info panels (normal and search) now share one helper that reads them directly (`render_episode_info`
   in `src/ui/tui.rs`), and the per-frame error logging there is gone.
8. *Library rows:* the display string for every row and the series regroup were rebuilt on every frame. They are now cached
   in `App::library_rows_cache` (`LibraryRowsCache`, `take_library_rows_cache`) keyed on the collection filter, the series
   grouping and the library size - the Library data is only ever replaced by a full reload, never changed in place - and the
   key handlers reuse the cache too (`library_row_count`).
9. *`wait_prev_session_finished`* is async now: it waited with `std::thread::sleep` inside a spawned task, blocking a runtime
   thread for up to 20 s; it uses `tokio::time::sleep` and the six call sites await it.
10. *Comments:* the 101 comment blocks of 6+ lines (952 lines) were condensed to 1-3 lines each, keeping the non-obvious "why"
   and dropping history, bug ids and test anecdotes (those live in git and here). One stray comment on the wrong function
   (above `refresh_token_if_needed`) was removed. 33 files, about 800 fewer lines.
Found while checking: `another_instance_holding_a_shared_lock_is_seen` and `a_registered_instance_is_seen_until_it_lets_go`
(from b003306) failed about once in 40-60 full test runs. Cause: `clear_message`'s test asks crossterm for the terminal size,
and with output that isn't a terminal crossterm runs `tput`; a process being started holds a copy of every open file until it
runs, so a lock released only by closing its file could still look held. `instance_lock` now unlocks explicitly when letting go
(`release_own_lock`, used by `others_running_at_exit`), which releases at once even then; the tests unlock the same way. The
app was only exposed at quit, where a false "another copy is running" would have skipped stopping a stray player.

**How it was verified:** `cargo build`, `cargo test` (164 passed, also single-threaded) and the CI clippy command are clean.
Comment pass: a script compared every changed file with comments and blank lines removed against a snapshot taken just before
it - identical in all 33 (the only code difference since then is the `instance_lock.rs` fix). Flaky test: bisected to the
pairing with the `pop_up_message` tests (1/60 alone with them, 0/300 with nothing else); after the fix 0/200 for that pairing
and 0/60 full runs. Live against a throwaway fake server with 5,000 books (50 series of 80 plus 1,000 standalone) and a 3-book
collection, own config, runtime and mpv folders: grouping on and off, G/g/j landing on the right rows, the collection filter
(3 books; grouped: series header with #79/#80, then the standalone) and back to Collections all correct; idle CPU on the
grouped Library, release builds, 0.3% (v0.12.0) vs 0.0-0.1% (new), twice each. Playback through the async wait: play from
Home, switch to another book mid-playback (1.3 s, one player throughout), stop and quit.

**Not verified:** the podcast episode Info panel live (the fake had no podcast library; the helper is a straight rewrite of
the two old functions minus the copies); macOS (CI runs the tests on push); very large real libraries.

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. All ten 2026-11-21 review findings are now fixed;
the next release (v0.12.1) would carry 4-9 (10 and the test fix are not user-visible).

### 2026-11-24 — Claude Code (v0.12.1 release; AUR draft bumped)

**What changed:** With Paul's go-ahead the findings 7-10 work went to `main` as two commits - 12f2159 (Library rows cached,
episode Info panel copies removed, async `wait_prev_session_finished`, the instance-lock test fix) and 7c8b50b (the
comment-only pass) - and v0.12.1 (patch) was cut. It carries everything since v0.12.0: eaae9f6 (paused in a track's first
second, paused seeks with VLC, player closed at the end), 12f2159 and 7c8b50b. The v0.12.0 changelog entry was frozen and a
v0.12.1 one added (a17a940); the workflow's bump commit is c74b189. The AUR draft is at 0.12.1 (only the two tarball checksums
changed).

**How it was verified:** `cargo test` (164 passed) and the CI clippy command clean at each commit; CI on a17a940 passed on
ubuntu and, after a re-run, macOS (the first attempt's macOS job never got a runner - GitHub capacity, same as on 11-12).
Cut Release and Release succeeded on the first attempt (all three builds and the checksum job); all 12 assets are on the
release, downloaded fresh, and every file matches `SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.12.1; all three
binaries contain the new changelog entry, the frozen v0.12.0 one and the instance lock. Highest glibc requirement unchanged:
2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a universal binary. `main`, `stable` and the tag sit on the bump commit and
the four files the installer fetches from `stable` are byte-identical to the release assets. AUR: the sources match
`SHA256SUMS.txt`, `makepkg -f --nodeps` passed all four host checksums and the packaged binary reports 0.12.1 with no missing
libraries.

**Not verified:** a real `absotui --update` or fresh install from this release; the aarch64 and macOS binaries were
inspected, not run; the AppImage was not run through FUSE; the new code on Paul's real server and setup.

**Open questions / handoff:** All ten 2026-11-21 review findings are released. Paul's installed copy is v0.12.0 until he runs
`absotui --update`. If the macOS CI job keeps failing to get a runner, moving it to its own workflow (so the README badge only
covers Linux) was offered on 11-21 and not taken up.

### 2026-11-24 — Claude Code (second code review; findings 1-3 fixed, uncommitted)

**What changed:** Paul asked for another review of `src` for bugs and optimization. It found 10 items, ranked; he
asked to fix the top three.
1. *A rejected token refresh retried forever:* when the server refused the refresh token while the app was open
   (password change, "log out all devices", a 30-day session expiry, a deactivated user), the main loop deleted the
   saved login and then retried the dead token on every iteration - and the database write it made woke the loop
   again, so it ran as fast as the server answered. Now `apply_token_refresh` (`src/app.rs`) drops the dead refresh
   token after the first rejection.
2. *Podcast Home crashed* ("index out of bounds" in `render_info_home`) when the selected episode left New &
   Unfinished (finished on another device, dropped by the server) and the list became shorter than the cursor
   position. `apply_podcast_home_data` now keeps the cursor on a real row (`clamp_selection`: past the end goes to
   the last row, a list that gets rows again selects the first), and the Home Info/Description panels ignore a stale
   podcast index.
3. *The token refresh froze the screen:* the main loop awaited the refresh request itself, so a slow server froze the
   UI for the whole request (up to 60 s), and an unreachable one for the 10 s connect timeout on every retry.
   `refresh_token_if_needed` now runs the request in a background task and applies the result when it lands, like the
   podcast Home refresh; `refresh_due` (`src/api/server/refresh_token.rs`) is the cheap check that decides when.

**How it was verified:** `cargo build`, `cargo test --locked` (168 passed: 164 plus 4 new - `refresh_due`, and three
for `clamp_selection`) and the CI clippy command are clean. Live against a throwaway fake Audiobookshelf (podcast
library, own config and runtime folders; Paul's running copy, config and server untouched), v0.12.1 code vs the fix:
- Refresh token rejected (401): before, about 500 refresh requests a second, about 50% CPU and the log growing about
  60 KB a second; after, 1 request in the following 30 s, the saved login removed with the "session expired" note
  stored for the next launch, the app still responsive at 1.9% CPU (debug build).
- Episode list shrinking from 5 to 3 under a cursor on the 5th: before, the panic above; after, the cursor moves to
  the new last row and keys work; a list that goes empty and then refills gets its first row selected; when the list
  grows back the cursor follows its episode.
- Refresh request hanging 20 s: before, a key press waited 20.6 s; after, three key presses during the hang each
  showed in 4 ms. The slow refresh's new token is applied (the next refresh comes one token lifetime later, not
  straight away). A 502 still retries every 15 s and keeps the login.

**Not verified:** a real Audiobookshelf (only the fake; the 401/502 behavior and the refresh grace period were read
from the server's `TokenManager.js`); macOS (CI covers the tests on push); a refresh landing during `R` (the old
`App` and its result are simply dropped; the new `App` reads the tokens from the database).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead; no changelog entry yet. The rest of the
review, not fixed: lists drop their scroll position every frame (each `render_list` call gets a clone of the
`ListState`, so moving up from the bottom scrolls the list with the cursor stuck on the last row - reproduced); an empty
episode list logs a warning every frame (reproduced, 4 lines a second); times under a minute show as "0:5"
(`format_time`); `d` on Home can delete the files of what's playing (Settings > Downloads refuses); podcast-search
covers aren't status-checked and cover files aren't written atomically (a bad file is never re-fetched and is re-read
and re-decoded every frame); `player_info` runs every frame even when nothing plays; `apply_player_backend`'s doc
comment sits on `reload_downloads_list`.

Found while finishing, not fixed (reproduced with a series header; the empty-Home case is from reading): pressing Enter (`l`) where there is nothing to play - a series header
in a grouped book Library, or an empty Home list - stops whatever is playing and then blocks every later play until
Absotui is restarted. The key handler quits the player and claims the playback slot (`wait_prev_session_finished`),
then `handle_l_book` (and the podcast variants' early `return`s) find no valid selection and return without giving the
slot back (`is_loop_break` stays "0"). Live: after Enter on a series header, Enter on a real book showed "Syncing your
last listening session. Please wait..." for 20 s, gave up, and no play request reached the server; the same book plays
normally without the header press. Fix idea: don't spawn the play task at all when nothing playable is selected, and
have every early return give the slot back.

### 2026-11-24 — Claude Code (review fixes 1-3 pushed; playback wedge fixed, uncommitted)

**What changed:** With Paul's go-ahead, fixes 1-3 from the entry above went to `main` as 87202f6; CI passed on ubuntu
and macOS. Then the playback wedge from that entry's last paragraph: Enter where nothing is playable stopped what was
playing and left the playback slot claimed, so every later play waited 20 s and gave up until a restart.
- `handle_key` (`src/app.rs`) no longer starts a play task when the selected row isn't playable (a series header in a
  grouped book Library, an empty Home list, an empty episode list), so nothing is stopped and no slot is claimed.
- `handle_l_book`, `handle_l_pod` and `handle_l_pod_home` give the slot back (`is_loop_break` "1") when they return
  early with nothing to play, so the slot can't leak even if a caller passes a bad selection.
- Playing from an episode list now clones only that podcast's episode ids instead of every podcast's (and the spawned
  task no longer indexes into the full list).

**How it was verified:** `cargo build`, `cargo test --locked` (168 passed) and the CI clippy command are clean. Live
against the fake Audiobookshelf (book library with a series, podcast library; own config and runtime folders, mpv with
null audio on its own socket - Paul's running copy, VLC port and mpv socket untouched): with a book playing, Enter on
the series header did nothing (same mpv process, position kept advancing, no play request, no "Syncing" message);
Enter on another book then started it 1.1 s later (before the fix: 20 s wait, then nothing). Enter on an empty podcast
Home list and on an empty episode list did nothing; once episodes appeared, two plays in a row both reached the server.

**Not verified:** VLC (mpv only), macOS, a real server. No unit test: the play functions write the real database path,
so this was checked live only.

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. Remaining review items (4-10 in the entry
above) are untouched.

### 2026-11-24 — Claude Code (wedge fix pushed; review findings 4-10 fixed, uncommitted)

**What changed:** The playback-wedge fix went to `main` as fc56d22 with Paul's go-ahead; CI passed on ubuntu and macOS.
Then findings 4-10 from the second review:
4. *Lists keep their scroll position:* `render_list` (`src/ui/tui.rs`) now takes an accessor for the list's own
   `ListState` (`|app| &mut app.list_state_x`) and renders with the real state, so the window stays put while the cursor
   moves inside it. Drawing an empty list still clears the cursor inside ratatui's logic, so `render_list` restores it
   afterwards (otherwise j/k would do nothing once rows come back). `render_windowed_list` is unchanged and still matches
   ratatui's `List` (its tests pass as before).
5. The two per-frame "No episodes found" warnings in `render_pod_ep` are gone.
6. `format_time` pads seconds under a minute ("0:05", not "0:5").
7. `d` on Home refuses to delete the files of the book or episode that's playing, like Settings > Downloads (shared
   `App::is_playing_item`).
8. Covers (`src/utils/cover_cache.rs`): every cover is written to a temporary file and renamed into place
   (`write_cover`), the podcast-search artwork fetch checks the HTTP status, and `load_cached_cover` deletes a cached file
   that won't decode, so it's fetched once more instead of re-read every frame. Both loaders in `tui.rs` skip all of this
   when the terminal has no image support.
9. `player_info` only runs while something is playing (`src/main.rs`).
10. `apply_player_backend`'s doc comment is back on `apply_player_backend`.

**How it was verified:** `cargo build`, `cargo test --locked` (171 passed: 168 plus `format_time`, the atomic cover
write and the undecodable-cover removal) and the CI clippy command are clean. Live against the fake Audiobookshelf (own
config and runtime folders, mpv with null audio; Paul's running copy untouched): Library of 30 - `G` then `k` three times
keeps the window on 22-30 with the cursor moving to 27 (before: the list scrolled under a cursor stuck on the bottom row),
and moving past the top edge scrolls by one; search results, Home and Settings lists navigate normally; 0 log lines in 10 s
on an empty episode list (before: 40); the player bar reads "0:03 / 2:00 | Session: 0:00"; with a downloaded book playing,
`d` on Home showed "Stop playback first, then remove this download" and kept the file and row, and after `X` the same key
removed both; a garbage file planted as a cached cover was read once, deleted, fetched once more, and not touched again.

**Not verified:** fix 9's CPU saving was not measured (it removes a session read, a chapter-list parse and a few settings
reads per frame while idle); the podcast-search artwork path live (unit tests only); VLC, macOS, a real server.

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. With this, all ten items from the second review
and the playback wedge are fixed; none is released yet (v0.12.2 would carry them, with a changelog entry first).

### 2026-11-24 — Claude Code (v0.12.2 release; AUR draft bumped)

**What changed:** With Paul's go-ahead the findings 4-10 work went to `main` as 8546521, then v0.12.2 (patch) was cut. It
carries everything since v0.12.1: 87202f6 (rejected refresh token no longer retried, refresh in the background, podcast
Home cursor kept in range), fc56d22 (no playback wedge on Enter with nothing to play) and 8546521 (list scroll positions,
no per-frame log spam, "0:05" times, `d` on Home refuses what's playing, atomic and checked covers, player bar data only
while playing). The v0.12.1 changelog entry was frozen and a v0.12.2 one added (d456896); the bump commit is c35e987. The
AUR draft is at 0.12.2 (only the two tarball checksums changed).

**How it was verified:** `cargo test` (171 passed) and the CI clippy command clean; CI on d456896 passed on ubuntu and macOS
(the run for 8546521 was cancelled by the newer push, which contains it). Cut Release and Release succeeded on the first
attempt; all 12 assets are on the release and every file in `SHA256SUMS.txt` matches. The x86_64 binary and AppImage
report 0.12.2; all three binaries contain the new entry and the frozen v0.12.1 one. Highest glibc requirement unchanged:
2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a universal binary. `main`, `stable` and the tag sit on the bump commit,
and the four files the installer fetches from `stable` are byte-identical to the release assets. AUR: `makepkg -f --nodeps`
passed all four host checksums and the packaged binary reports 0.12.2 with no missing libraries.

**Not verified:** a real `absotui --update` or fresh install; the aarch64 and macOS binaries were inspected, not run; the
AppImage ran with `APPIMAGE_EXTRACT_AND_RUN`, not through FUSE; the new code on Paul's real server.

**Open questions / handoff:** Paul's installed copy is v0.12.1 until he runs `absotui --update`. Both review rounds are now
fully released.

### 2026-11-27 — Claude Code (footer wraps whole shortcuts, uncommitted)

**What changed:** Paul runs Absotui in a third of his monitor (155 columns, read from his terminal's size) and the podcast
Home footer wrapped with "Quit" alone on the second row, away from its `Q/Esc` key: the footer was one line wrapped word by
word. `theme::footer_rows` (`src/ui/theme.rs`) now lays the footer out itself: a shortcut (its key chip plus its label) is
never split, and when the footer needs more than one row the rows are made as even as possible. `render_footer` and
`footer_row_count` (`src/ui/tui.rs`) use it, so the layout's footer height still matches what is drawn.

**How it was verified:** `cargo build`, `cargo test --locked` (174 passed: 171 plus 3 new - one row when it fits, no split and
even rows when it doesn't, plain text without chips) and the CI clippy command are clean. Live at 155 columns against a fake
Audiobookshelf (scratch config; Paul's running copy untouched): podcast Home (166 columns of shortcuts, the only screen that
doesn't fit) now shows two even rows ending "Q/Esc Quit"; Library (books and podcasts), the episode list, Stats, Settings,
Settings > Library, Keymap, book Home and Collections each fit on one row. At 80 columns book Home splits into two even rows.

**Not verified:** Paul's own terminal and font; macOS.

Then, at Paul's request, podcast Home's footer labels are shorter so it fits one row at 155: "Finished" -> "Finish" and "Sort by
age" -> "Sort days" (matching the F and D keys; 156 -> 152 columns). The Keymap screen keeps its longer descriptions. Re-rendered at
155 columns: one row ending "Q/Esc Quit".

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. A blank row between the Now Playing box's lines was also
tried at his request and dropped (too tall); the box is unchanged. (Correction: the podcast Home footer was 156 columns, not 166 as
said above, so it was 1 over.)

### 2026-11-27 — Claude Code (v0.12.3 release; AUR draft bumped)

**What changed:** With Paul's go-ahead the footer change went to `main` as 0691b17 (shortcuts never split from their keys,
even rows when the footer wraps, podcast Home's "Finish" and "Sort days" so it fits one row at 155 columns), then v0.12.3
(patch) was cut for it. The v0.12.2 changelog entry was frozen and a v0.12.3 one added (ca8ebe2); the bump commit is 9aa9291.
The AUR draft is at 0.12.3 (only the two tarball checksums changed). The Now Playing spacing that was tried is not in it.

**How it was verified:** `cargo test` (174 passed) and the CI clippy command clean; CI on ca8ebe2 passed on ubuntu and macOS.
Cut Release and Release succeeded on the first attempt; all 12 assets are on the release and every file in `SHA256SUMS.txt`
matches. The x86_64 binary and AppImage report 0.12.3; all three binaries contain the new entry and the frozen v0.12.2 one.
Highest glibc requirement unchanged: 2.34 (x86_64), 2.18 (aarch64); the macOS tarball is a universal binary. `main`, `stable`
and the tag sit on the bump commit, and the four files the installer fetches from `stable` are byte-identical to the release
assets. AUR: `makepkg -f --nodeps` passed all four host checksums and the packaged binary reports 0.12.3 with no missing
libraries. Paul saw the footer live in his own Ghostty window at 155 columns before the commit.

**Not verified:** a real `absotui --update` or fresh install; the aarch64 and macOS binaries were inspected, not run; the
AppImage ran with `APPIMAGE_EXTRACT_AND_RUN`, not through FUSE.

**Open questions / handoff:** Paul's installed copy is v0.12.2 until he runs `absotui --update`.

### 2026-11-27 — Claude Code (README refresh and repo topics, uncommitted)

**What changed:** Paul asked what the README needs. Fixed two of the findings: the Roadmap's "Recent work" now covers Settings >
Downloads, the two rounds of fixes, list scrolling and the footer (mpv, SSO and the AppImage moved to "Earlier"), and "Files
installed" lists `instance.lock` (created since 0.12.0). Added five GitHub topics: `self-hosted`, `terminal`, `cli`,
`audiobook-player`, `podcast-player` (repo settings, live now).

**How it was verified:** README claims checked against the code and the v0.12.x changelog; topics read back from the repo.

**Open questions / handoff:** README not committed - waiting on Paul's go-ahead. The demo GIF (2026-10-06) predates a few UI
changes, but Paul decided it is still representative and stays as is. Still open from the same review: the repo has no social
preview image; Absotui is not on crates.io or Terminal Trove. AUR registration is still closed (Paul's
screenshot 2026-11-27; aur-general says the block from the June/July attacks is still in effect, no date) - my earlier "it looks
open" came from an automated request that got a different page and was wrong.

### 2026-11-27 — Claude Code (crates.io package prepared, uncommitted)

**What changed:** Paul asked to publish Absotui on crates.io (the name was free). `Cargo.toml` now has the metadata crates.io needs
(description, `GPL-3.0-only` like the AUR draft, repository, readme, five keywords, two categories) and an `include` list, so the crate
holds only `src`, `Cargo.toml`, `Cargo.lock`, `README.md`, `LICENSE` and `config.example.toml` (101 files, 245 KB). A `cargo install`
copy has no example config and no secret key, and Absotui won't start without `config.toml`, so the README has a new "Install with
Cargo" section with the one-time setup (download the example config from `stable`, generate the key), and says to update with
`cargo install absotui` - `absotui --update` would delete the Cargo copy and install the script's own in `/usr/local/bin`
(`check_and_cleanup_binary_install` in `hello_absotui.sh`). Paul decided every release is published to crates.io too (standing
decision above; step 6 in CLAUDE.md's release section).

**How it was verified:** `cargo publish --dry-run` packaged and built the crate on its own. As a new user: `cargo install --locked
--path` from the packaged crate into a scratch folder, the README's setup commands run in a scratch config folder (config downloaded
from the real `stable`, key file 0600), then a login against a fake Audiobookshelf - Home loaded, footer on one row at 155 columns,
token saved as `v2:`. `cargo test` (174 passed) and the CI clippy command clean.

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. The first publish needs Paul's crates.io token (`cargo login`),
which agents don't handle; then `cargo publish --locked` for 0.12.3.

### 2026-11-27 — Claude Code (first crates.io publish: absotui 0.12.3)

**What changed:** Published absotui 0.12.3 to crates.io from `main` at 48dd04a, using Paul's own `cargo login` token (agents never saw it).
The first two attempts were refused because the crates.io account had no verified email; Paul verified it, then it went through.

**How it was verified:** `cargo publish --locked` packaged, built and uploaded the crate. The crates.io API reports `absotui` 0.12.3 with the
expected description. `cargo install --locked absotui` into a scratch folder downloaded it from crates.io, built it, and the binary reports 0.12.3.

**Open questions / handoff:** From now on every release is published too (step 6 in CLAUDE.md's release section). A published version can't be
deleted, only yanked.

### 2026-11-27 — Claude Code (v0.12.4 release: install links moved to raw.githubusercontent.com)

**What changed:** GitHub's `github.com/<owner>/<repo>/raw/...` links started answering 504 (repeatedly, with githubstatus.com showing
nothing), which broke the README's install/update/uninstall one-liners, `absotui --update`, Settings > Update/Uninstall and the crates.io
page's images (crates.io rewrites relative README images to that form). Every such link now points at `raw.githubusercontent.com`:
README (also the icon and demo images, 59c376c, plus a new `assets/preview.png`, a frame of the demo GIF, for listings), `hello_absotui.sh`
(`url_config_file`), `src/logic/update_uninstall.rs`, `src/utils/clap.rs` (6378529). v0.12.4 (patch) was cut for it: changelog ead77b1,
bump de443cd. Published to crates.io (0.12.4) and the AUR draft is at 0.12.4. Absotui was also submitted to Terminal Trove (Paul submitted
the form himself; it needs a curator's review).

**How it was verified:** The four files served from `stable` via the new URLs matched the v0.12.3 and then the v0.12.4 `SHA256SUMS.txt`
(the installer's checksum check is content-based, so the URL change doesn't affect it). `cargo test` (174 passed) and the CI clippy command
clean; CI passed on ubuntu and macOS. Cut Release and Release succeeded; all 12 assets present and matching `SHA256SUMS.txt`; the x86_64
binary reports 0.12.4 and carries the new link; glibc 2.34; macOS tarball universal; `main`, `stable` and the tag on the bump commit.
AUR: `makepkg -f --nodeps` passed all four host checksums and the packaged binary reports 0.12.4. crates.io shows 0.12.4 and its rendered
README now links the images at raw.githubusercontent.com.

**Not verified:** a real install or `--update` run through the new script on any machine (only the downloads and checksums); aarch64 and macOS
binaries inspected, not run. Copies already installed (0.12.3 and older) still use the old link for `--update` and Settings > Update until they
update once by another route (the README command now works); if the 504s persist, users of those versions can't self-update in-app.

**Open questions / handoff:** Note for agents: `cargo clean -p absotui` was needed once because cargo kept reporting a stale debug binary as
fresh; it also deleted ~68 GB of accumulated build cache in `target/`, which is harmless.

### 2026-11-27 — Claude Code (promotion and polish after v0.12.4; no code changes)

**What changed:**
- *Badges and links:* a crates.io version badge in the README (9e6fa07); the repo's About website now points at
  https://crates.io/crates/absotui; a README line under Installation sends Windows users to WSL 2 (552c0ef). The Sponsor button
  was already on (FUNDING.yml plus the repo setting).
- *Lists:* Absotui was on awesome-tuis (PR #900, September) but rothgar/awesome-tuis#1044 removed it on 2026-11-23 under a new
  "repo must be 6 months old" rule; the repo was created 2026-07-18, so it qualifies again on 2027-01-18. A one-time scheduled task
  (`absotui-awesome-tuis-readd`, desktop app) fires that morning to check and propose the line; it opens no PR itself. Opened
  toolleeo/awesome-cli-apps-in-a-csv#714 from Paul's fork, adding absotui to the "music" category (where Toutui, castero and
  gadacz sit). awesome-rust needs 50 stars or 2,000 crates.io downloads (29 stars today). Audiobookshelf's own site has no
  third-party apps list.
- *Social preview:* Paul uploaded a new repo social preview image (GitHub serves it as the og:image). It is a full Tokyo Night
  screenshot of v0.12.4 on the LibriVox library (Moby Dick in Now Playing, username and server mosaic-blurred) floating over an
  original generated night-mountain wallpaper, with the icon, a gradient "Absotui" and a two-line tagline in the empty part of
  Continue Listening. The image is not in the repo (Paul asked for nothing else to be replaced); `assets/preview.png` is still the
  October demo frame.
- *Reddit:* a post for r/audiobookshelf was drafted for Paul to review and post himself.

**How it was verified:** README changes are text only (no build needed); the badge URL returns an SVG; `gh repo view` shows the new
website; the og:image on the repo page changed to the new upload; the CSV entry parses with Python's `csv` module.

**Notes for next time:** the screenshot was taken with a second Absotui instance against Paul's real account, with his permission:
it switched his saved library to LibriVox and back (restored to Podcasts-SUPERHOME, then Paul changed it himself), ran the normal
startup clean-up of a session his closed copy had left open, and Paul started and fast-forwarded Moby Dick himself (its progress
synced). Paul's Hyprland uses Lua dispatch (`hyprctl dispatch` expects `hl.dsp...` dispatchers), so resizing windows from a script
didn't work; he resized it by hand. The WSL 2 audio claim (WSLg) is from documentation, not tested on Windows.

### 2026-11-27 — Claude Code (v0.12.5 release: cargo binstall)

**What changed:** Added a `[package.metadata.binstall]` section to `Cargo.toml` (0c37552) so `cargo binstall absotui` downloads the
prebuilt tarball from the GitHub release instead of compiling; both macOS targets point at the universal build. It was asked for in a
comment on Paul's earlier r/audiobookshelf post. Cut v0.12.5 (patch) for it: changelog 87e77d9 (v0.12.4 frozen), bump 373f895.
Published 0.12.5 to crates.io; AUR draft at 0.12.5 (only the two tarball checksums changed).

**How it was verified:** `cargo test` (174 passed) and the CI clippy command clean; CI green on ubuntu and macOS. Cut Release and Release
succeeded; all 12 assets present and matching `SHA256SUMS.txt`; the x86_64 binary reports 0.12.5 and carries the new changelog; glibc 2.34;
macOS tarball universal; `main`, `stable` and the tag on 373f895; the four installer files served from `stable` match the release. The
published crate's `Cargo.toml` contains the binstall section, and the three URLs it produces for v0.12.5 all resolve; each tarball holds only
the `absotui` binary at its root, as `bin-dir` expects. AUR: `makepkg -f --nodeps` passed all four host checksums and the packaged binary
reports 0.12.5.

**Not verified:** cargo-binstall itself was never run (not installed here); the aarch64 and macOS binaries were inspected, not run.

**Open questions / handoff:** A third r/audiobookshelf post (an update from v0.8.5) is drafted for Paul to post himself.

### 2026-12-06 — Claude Code (weekly security audit failing: `url` bumped to 2.5.9)

**What changed:** Paul asked why the weekly "Security audit" run was red. `cargo audit` reported RUSTSEC-2026-0592 (stack overflow in
`Url::origin()` on nested `blob:` URLs) against `url` 2.5.8, which `reqwest` and `tower-http` pull in. The advisory was published on
2026-11-20, so the 11-16 run passed and the 11-23 and 11-30 runs failed with nothing changed in the repo. `Cargo.lock` now has `url` 2.5.9
(the patched release) and `form_urlencoded` 1.2.3, which it requires. Lockfile only: no `Cargo.toml` or source changes. Practical exposure was
very low: neither Absotui, `reqwest` 0.13.5 nor `tower-http` 0.6.11 calls `origin()`.

**How it was verified:** `cargo build --locked`, `cargo test --locked` (174 passed) and the CI clippy command clean. `cargo audit` isn't installed
here, so `cargo deny check advisories` was used on the new lock: RUSTSEC-2026-0592 is gone. It still flags `chrono` as unmaintained
(RUSTSEC-2026-0543) and a yanked `pin-project-lite`; `cargo audit` only prints those as warnings and exits 0, but `cargo deny` treats unmaintained as an error.

**Not verified:** the real audit workflow after the push (its `Cargo.lock` path filter should trigger it; the result is checked below if it
has come back).

**Open questions / handoff:** Not released - a dependency patch with no user-visible change rides the next release. `chrono` has no replacement
upstream yet; if the warning ever becomes a failure, `--deny warnings` is what would do it, and the exception goes in `.cargo/audit.toml`.

### 2026-12-06 — Claude Code (control interface: `absotui ctl` and MPRIS, uncommitted)

**What changed:** Paul approved the plan and its five design answers (`ctl` seeks any number of seconds and media keys use
the in-app 10 s step; MPRIS on by default on Linux, registered only while playing; `absotui ctl <verb>`; a built-in Waybar
format; macOS left out for MPRIS). Three parts:
1. *One command path* (`src/player/control.rs`, replaces `player/integrated/handle_key_player.rs`): `PlaybackCommand`
   (toggle/play/pause, relative seek, book-wide seek, next/previous chapter, volume, speed, stop) and `execute`, used by the
   keys in `app.rs`, by `ctl` and by MPRIS. The key behavior is unchanged. `now_playing()` reads the shared listening session
   (title, author, podcast, chapter progress, paused, speed, volume) for `ctl status` and MPRIS.
2. *`absotui ctl`* (`src/utils/ctl.rs`, a clap subcommand handled before anything else starts): `play-pause`, `play`,
   `pause`, `stop`, `next-chapter`, `prev-chapter`, `seek <seconds>` (negative goes back), `volume-up/down`,
   `speed-up/down`, `status [--format text|json|waybar]`. It runs in its own process: it builds the player from
   `config.toml` and the user from the database, talks to the running player directly, and writes the same database rows
   the keys do (the TUI picks those up on its 250 ms tick, since another process's writes don't fire the wake hook).
   Nothing playing: commands print "Nothing is playing." and exit 1; `status` exits 0 (Waybar format with empty text, which
   hides the module).
3. *MPRIS* (`src/player/mpris.rs`, Linux only, `zbus` 6 with only its `tokio` and `service` features, so no second async
   runtime): a task spawned at startup checks every 500 ms; while this process owns playback (`owns_playback`, so a second
   Absotui never registers) it holds `org.mpris.MediaPlayer2.absotui.instance<pid>` with the root and Player interfaces, and
   drops the bus connection (the name goes away) when playback ends. Next/Previous are chapters, Seek/SetPosition seek
   (SetPosition book-wide through `pending_seek`), metadata has title, author, album (podcast or book title), length,
   track id and the cached cover as `mpris:artUrl`. PlaybackStatus, Metadata, Rate, Volume and CanGoNext/Previous emit
   PropertiesChanged; a position jump beyond what playback explains emits Seeked. No config switch to turn it off.
README: a feature bullet and a "Controlling playback from outside Absotui" section with a Waybar example.

**How it was verified:** `cargo build`/`test` (184 passed: 174 plus 10 new - chapter-jump targets, `ctl` text/JSON/Waybar
output and markup escaping, signed seek parsing, MPRIS track ids, seek detection, cover URL escaping, metadata keys) and the
CI clippy command clean; `cargo deny check advisories` shows only the known `chrono` unmaintained notice. Live, debug build,
against a throwaway fake Audiobookshelf (book with three 100 s chapters) with its own config dir, `XDG_RUNTIME_DIR` (own mpv
socket), VLC port 51299, mpv/VLC set to null audio, and a private `dbus-daemon` for the session bus - Paul's config, player,
session bus and server were not touched (no Absotui of his was running). On mpv and on VLC: MPRIS PlayPause/Play
(PlaybackStatus follows, PropertiesChanged seen with `busctl monitor`), Seek +30 / -5 (Seeked signal), Next/Previous
chapter, SetPosition (and ignored with the wrong track id), Stop (session closed, progress saved, bus name gone); `ctl`
pause (twice is a no-op), play, seek ±, chapters, speed and volume (the player bar and MPRIS Rate/Volume follow), stop,
status in all three formats, and "Nothing is playing." when idle. In-app keys (space, p, P, O, o, X) still work on mpv. A
second Absotui started during playback did not register on the bus; Q in the playing one stopped VLC, closed the session and
removed the name. On VLC, pausing then seeking leaves it playing and the player bar says so (existing VLC behavior).

**Not verified:** a real Audiobookshelf, a podcast episode (the fake has books only; metadata for episodes is unit-tested),
real media keys / a headset / `playerctl` (not installed) / a real Waybar (only the JSON shape), a desktop shell's media
widget, macOS (`ctl` should work there; MPRIS isn't built), and a machine without a session bus (the task logs a warning and
retries once a minute while playing). Test-setup note: VLC fails to start an HTTP stream with `--start-time` on a silent
22 kHz mono MP3 ("buffer deadlock prevented"); a quiet 44.1 kHz tone works - a fixture problem, not an app one. Also: with
two tmux sessions, `-t a` picked the wrong one; use `-t '=a:'`.

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead; a v0.13.0 (minor, new feature) would need a
changelog entry. If `ctl status` is called after the TUI crashed mid-playback, it can still report the stale session until the
next launch resets the flag. Steps 2 and 3 of the plan (status-message channel, multi-track re-downloads, cover cache cap;
then bookmarks) are next.

### 2026-12-06 — Claude Code (control interface: committed and pushed)

**What changed:** Closes the "uncommitted" note above: with Paul's go-ahead the work went to `main` as 532cd7e (code) and
0ee6989 (the entry). The macOS CI job then failed clippy: `PlaybackCommand::SeekTo` and `NowPlaying::cover_path` are only
used by the Linux-only MPRIS module, so they were dead code there. 2d959db allows that on non-Linux targets.

**How it was verified:** Before the fix commit, clippy with the CI flags was run with the three `target_os = "linux"` gates
temporarily renamed to another OS (simulating the macOS build), clean; restored and re-run normally, clean, 184 tests
passed. CI for 2d959db passed on ubuntu and macOS; the Security audit passed on the new lock.

**Open questions / handoff:** Not released. v0.13.0 is planned after step 2 of the plan (status-message channel,
multi-track books not re-downloading finished tracks, cover cache cap). Note for future Linux-only code: CI's macOS job is
the only thing that compiles the non-Linux side.

### 2026-12-06 — Claude Code (step 2 cleanups: status messages, book download resume, cover cache limit; uncommitted)

**What changed:** Paul asked for step 2 of the plan.
1. *Status messages no longer write to the terminal directly* (`src/utils/pop_up_message.rs`): `pop_message` (shown 5 s),
   `pop_progress` (until `clear_message`) and `clear_message` only store the message and wake the loop; the main loop draws
   it last in each frame (`render_status`), and the login screen draws its error inside its own frame
   (`render_message_at`). `NEEDS_TERMINAL_CLEAR` and the forced full repaints it triggered are gone. The `R` reload draws
   one frame with "Refreshing..." before it blocks. Before this, messages from background tasks could interleave with a
   redraw and lingered until something repainted their row; one-off notices (e.g. "Stop playback first...") now go away
   after 5 s. A side effect: a database error inside `absotui ctl` no longer prints over the caller's output.
2. *A multi-file book download that fails part-way no longer starts over* (`src/utils/download_cache.rs`): each finished
   track is recorded in `downloads/<id>.progress` (URL, path, size); a retry reuses tracks whose file is still there with
   the same size and resumes the cut-off one from its `.part`. The file is removed once the download completes; one left
   for 3 days is removed with the tracks it lists (same rule as `.part`).
3. *Cover cache limit* (`src/utils/cover_cache.rs`): at startup a thread trims `covers/` to 150 MB, oldest-written first,
   once it is over 200 MB, and removes leftover temporary files over a day old. (Paul's cache was 2.4 MB, 113 covers.)
CLAUDE.md's main-loop paragraph describes the message API.

**How it was verified:** `cargo build`, `cargo test --locked` (187 passed: the old repaint test replaced by three for
drawing/expiry, plus one for pruning) and the CI clippy command clean. Live, debug build, fake Audiobookshelf with a
3-track book whose 2nd track is cut off on demand, scratch config, VLC on its own port (Paul's config and player
untouched): `d` showed "Downloading for offline playback..." on its row and cleared it; with track 2 failing, track 1 was
kept and recorded; the retry fetched only track 2 (Range from the cut-off byte) and track 3, all three files
byte-identical to the source, `.progress` gone, the row saved with three tracks. Playing it showed "Loading the media..."
then the player box intact; `d` while playing showed "Stop playback first..." and it was gone after 5 s; `R` showed
"Refreshing..."; stop and quit clean. A 210 MB seeded cover cache was trimmed to 150 MB at launch with the 60 oldest files
removed. The login screen's missing-key error renders as its five lines at the bottom.

**Not verified:** podcasts (episodes are single files, unchanged), mpv, macOS, Paul's real setup, the quit message
(the app exited before a capture caught it).

**Open questions / handoff:** Not committed - waiting on Paul's go-ahead. With this, v0.13.0 can be cut (needs a
changelog entry first).

### 2026-12-07 — Claude Code (v0.13.0 release; AUR draft bumped; crates.io)

**What changed:** Cut v0.13.0 (minor - a new user-facing feature) at Paul's request. It carries everything since v0.12.5: `absotui
ctl` and MPRIS (532cd7e, 2d959db), the `url` 2.5.9 bump (2778b64), and the step 2 cleanups (af41750: status messages drawn in the
frame, resumable multi-file book downloads, cover cache limit). The v0.12.5 changelog entry was frozen and a v0.13.0 one added
(4d7a73d); the workflow's bump commit is cea8222. AUR draft at 0.13.0 (only the two tarball checksums changed); published to
crates.io.

**How it was verified:** `cargo test` (187 passed) and the CI clippy command clean; CI on 4d7a73d passed on ubuntu and macOS. Cut
Release and Release succeeded on the first attempt; all 12 assets are on the release, downloaded fresh, and every file matches
`SHA256SUMS.txt`. The x86_64 binary reports 0.13.0 and carries the new entry and the frozen v0.12.5 one; highest glibc 2.34.
`main`, `stable` and the tag sit on cea8222, and the four installer files served from `stable` are byte-identical to the release
assets. AUR: `makepkg -f --nodeps` passed all four host checksums and the packaged binary reports 0.13.0.

**Not verified:** a real `absotui --update` or fresh install; the aarch64 and macOS binaries were not run; MPRIS with real media
keys or a desktop widget, and `ctl` on macOS.

**Open questions / handoff:** Paul's installed copy is v0.12.5 until he runs `absotui --update`. Step 3 of the plan (bookmarks
synced with Audiobookshelf) is next if he wants it.

### 2026-12-07 — Claude Code (1.0 readiness review; 0.14.0 must-fixes, committed locally, not pushed)

**What changed:** Paul asked whether Absotui is ready for 1.0. The review said it's close: the app is stable, but the parts 1.0
would freeze needed cleanup first. He asked for all of it in a 0.14.0 and made two key decisions on cards: `R` keeps the current
screen, and `/` in an episode list searches that show's episodes. The file-locations card was answered with the recommended option
(move downloads and covers) on his "proceed please" without a tap - he can still override it.
1. *Config:* `cvlc`/`cvlc_term` are booleans and `port` a number; every key in every section is optional (`optional_section`
   in `src/config.rs`: a missing section is all defaults, a bad value is still an error). The old strings still read (the `config`
   crate converts them), and the installer's merge (`modernize_player_lines` in `hello_absotui.sh`) rewrites them to the new form and
   drops the old comments.
2. *First run* (`src/utils/first_run.rs`): `config.toml` (the embedded example) and a random `ABSOTUI_SECRET_KEY` in `.env` (0600)
   are created when missing; existing files and keys are never touched. README's Cargo and source steps lost their manual setup, and
   the AUR first-run message is shorter.
3. *File locations* (`src/utils/paths.rs`, the one place paths are built now): downloads in the data dir (`~/.local/share/absotui`,
   macOS `~/Library/Application Support/absotui`), covers in the cache dir (`~/.cache/absotui`, macOS `~/Library/Caches/absotui`);
   config, `.env`, database, log and lock stay in the config dir. `src/utils/migrate_dirs.rs` moves both folders at startup (copy if
   rename crosses file systems) and rewrites the download paths in the database (`rewrite_download_paths`). The uninstall script
   now removes the two new folders. Empty XDG variables count as unset.
4. *`--update` / `--uninstall` / Settings > Update* (`src/utils/install_method.rs`) only run for copies the script manages:
   `/usr/local/bin/absotui` or a `cargo install --git` copy (read from `~/.cargo/.crates2.json`). A crates.io copy, the AppImage, a
   package-manager path and anything else get a message saying how to update instead.
5. *`absotui ctl`* treats the saved session as stale when no Absotui is running (new `instance_lock::any_running`).
6. *`R`* keeps the screen (Home, Library, Collections, Stats, Settings; sub-screens fall back to their parent), the selected row
   (podcast Home matches the same episode), series grouping and an open collection (`App::keep_place_of`). Library switches still start fresh.
7. *`/` in an episode list* filters that show's episodes by title or subtitle (`episode_filter`, `selected_episode` maps the
   visible row to the real index for playback and the info panels); Esc clears it before it would quit; leaving the list clears it.
8. *Docs:* README "What stays stable" section (what 1.0 promises), new file locations, Roadmap mentions `ctl`/MPRIS; SECURITY.md
   no longer says beta; CLAUDE.md's paths paragraph rewritten.

**How it was verified:** `cargo test --locked` 200 passed (187 plus 13 new: config old/new/empty/bad, first-run files, folder
moves, the database path rewrite, install-method detection) and the CI clippy command clean. Installer merge in a harness (real
`install_config`, downloads stubbed), three runs each, parsed with `tomllib`: the v0.13 example becomes byte-identical to the new
example's `[player]`; custom values (mpv, port 5555, an extra key) survive as `false`/`5555`; a fresh example stays unchanged. Live
against a **real Audiobookshelf 2.38.0** (official Docker image in this container, generated tone files: 3 books, 2 podcasts x 6
episodes; scratch XDG config/data/cache dirs; Paul's server and files not involved): v0.13.0 (built from `main`) logged in and
downloaded a book; this build then started on that state with the old string config, moved the download (same checksum) and a
planted cover file, rewrote both database paths, removed the old folders, and showed the book as downloaded. `R` kept Library
row 3, Stats, Settings row 3 and the podcast Home episode. `/rust` in Tech Talk showed 3 of 6, and Enter on the 2nd match started a
server session for "Episode 4: Rust"; Esc cleared the filter, a second Esc quit. Settings > Update and `--update` refused the
`target/debug` copy with the message; `APPIMAGE` set gives the AppImage message. With the playing flag left set and no Absotui
running, v0.13's `ctl status` reported the stale episode, this build says "Nothing is playing." (and `ctl pause` exits 1). Fresh
empty folders: config created identical to the example, a 64-hex key in a 0600 `.env`, login saved a `v2:` token.

**Not verified:** playback itself (no VLC or mpv in this container - sessions started and the player launch failed as expected);
macOS (paths there are by reading; CI compiles it); a real crates.io, AUR or AppImage install hitting the refusal; moving downloads
across file systems (the copy fallback); a running 0.13 copy at the moment 0.14 moves its files.

**Open questions / handoff:** Committed on `claude/project-thread-pg428u`, not pushed - waiting on Paul's go-ahead. No changelog
entry or version bump (release work). Downgrading after an update: 0.13 reads `cvlc = true` as not "1" and would open VLC's window,
and it looks for downloads in the old folder. Still open from the review: one real macOS run, or calling macOS best-effort.

### 2026-12-07 — Claude Code (macOS labelled best-effort)

**What changed:** Paul has no Mac hardware, so macOS is now labelled best-effort in the README (platform badge, Installation
intro, "What stays stable"). Recorded as a standing decision. Committed locally on `claude/project-thread-pg428u` with the
0.14.0 work, still not pushed.

**How it was verified:** README text only. The new badge URL could not be fetched from the cloud container (proxy), so its rendering is unchecked; it uses the same shields.io static-badge format as before.

**Open questions / handoff:** none new.

### 2026-12-07 — Claude Code (v0.14.0 release; AUR draft bumped; crates.io left to Paul)

**What changed:** Cut v0.14.0 (minor) at Paul's request. It carries the 1.0 must-fixes (c2bb7f5: typed optional config, first-run
setup, downloads and covers moved to the data and cache folders, `--update` only for script installs, stale `ctl status`, `R` keeps
your place, `/` searches a show's episodes, the README "What stays stable" section) and the macOS best-effort label (9d64cbd). The
v0.13.0 changelog entry was frozen and a v0.14.0 one added (54f7129); the workflow's bump commit is 3b3a5e0. Paul asked for no pull
requests from now on (solo project): work goes straight to `main` after his go-ahead. The AUR draft is at 0.14.0; three checksums changed
(both tarballs and `config.example.toml`).

**How it was verified:** `cargo test --locked` (200 passed) and the CI clippy command clean; CI on 54f7129 passed on ubuntu and macOS
before the cut. Cut Release and Release succeeded on the first attempt; all 12 assets are on the release, downloaded fresh, and every
file matches `SHA256SUMS.txt`. The x86_64 binary reports 0.14.0, contains the new entry and the frozen v0.13.0 one, highest glibc 2.34.
`main`, `stable` and the tag sit on 3b3a5e0, and `hello_absotui.sh` and `config.example.toml` served from `stable` match the release.
The AUR checksums were taken from that `SHA256SUMS.txt` (verified against the downloads) and `.SRCINFO` edited to match.
`cargo publish --dry-run --locked` packaged and built 0.14.0.

**Not verified:** `makepkg` for the AUR draft (this session ran in a cloud container; an Arch container couldn't reach Arch's package
mirrors, so `.SRCINFO` was edited by hand, not regenerated); a real `absotui --update` or fresh install; the aarch64 and macOS binaries
were not run; real audio playback with this release.

**Open questions / handoff:** Not on crates.io yet: the cloud container has no crates.io token, and agents never handle it. Paul runs
`cargo publish --locked` on `main` at 3b3a5e0 (or later) from his own machine. Downgrading to 0.13 after updating loses track of downloads
and may open VLC's window (the changelog says so). 1.0.0 is next once 0.14.0 has been in use for a while.

### 2026-12-07 — Claude Code (security issues #14, #16, #17; committed locally, not pushed)

**What changed:** Four hardening issues (#14-#17) came in overnight from one reporter. Paul chose to fix #14, #16 and a
warning for #17 now; #15 (installer trust, sudo relay) is held for after 1.0.
- #14: the playing title went raw into crossterm's `SetTitle` (an OSC sequence), and episode titles come from third-party
  feeds, so a BEL/ESC could end the sequence and inject terminal output. `strip_control_chars` (`player_info.rs`) drops
  Unicode control characters there and in `absotui ctl status` text output. Everything ratatui draws was already safe
  (its buffer skips control characters); JSON output is escaped by serde.
- #16: new `src/utils/server_address.rs`. Entering an `http://` address for anything but a loopback host shows an
  "Unencrypted connection" box on the login screen and on the recovery screen's address editor; Y continues, any other
  key goes back to the address. Existing saved http logins are not nagged.
- #17: `Player::exposure_warning` warns (status message for 5 s at startup and on switching to VLC, plus a log line) when
  VLC's control `address` resolves to anything but loopback. No behavior change, no new config key.

**How it was verified:** `cargo test --locked` 204 passed (3 new: title filtering incl. C1 and `ctl status`, loopback
detection and the http warning, the VLC warning) and the CI clippy command clean. Live in tmux with a scratch config: the
http warning appears for `http://192.168.1.50:13378`, `n` returns to the prefilled address, Y moves on to Username, and
`http://localhost:13378` goes straight through.

**Not verified:** a run against a server (Docker Hub rate-limited the Audiobookshelf image pull), so the VLC startup warning
and the window title were only unit-tested; the recovery-screen warning was not driven live; macOS.

**Open questions / handoff:** Waiting on Paul's go-ahead to push and on his approval of the replies to #14-#17. #15 stays open.

### 2026-12-07 — Claude Code (v0.14.1 release: security fixes; AUR draft bumped)

**What changed:** Cut v0.14.1 (patch) at Paul's request for the security fixes already on `main` as 29c19e1: control characters
filtered from the window title and `ctl status` text (#14), a warning before signing in over plain `http://` to another machine
(#16), and a warning when VLC's control address is reachable from other machines (#17's warning; the owner-only socket is deferred
until after 1.0, like #15). The v0.14.0 changelog entry was frozen and a v0.14.1 one added (0a2d834, credits the reporter); the bump
commit is 14000b8. The AUR draft is at 0.14.1 (only the two tarball checksums changed).

**How it was verified:** `cargo build`, `cargo test --locked` (204 passed) and the CI clippy command clean; CI on 0a2d834 passed on
ubuntu and macOS. Cut Release and Release succeeded on the first attempt; all 12 assets are on the release, downloaded fresh, and
every file matches `SHA256SUMS.txt`. The x86_64 binary reports 0.14.1, contains the new entry and the frozen v0.14.0 one, highest
glibc 2.34. `main`, `stable` and the tag sit on 14000b8, and the four files the installer fetches from `stable` are byte-identical to
the release assets. The AUR checksums were taken from that `SHA256SUMS.txt` (verified against the downloads); `.SRCINFO` was edited
by hand (no `makepkg` in the cloud container).

**Not verified:** `makepkg` for the AUR draft; a real `absotui --update` or fresh install; the aarch64 and macOS binaries were not run;
the VLC warning and window title against a real server (unit-tested only, see the 29c19e1 entry).

**Open questions / handoff:** Not on crates.io yet (0.14.0 isn't either): Paul runs `cargo publish --locked` on `main` at 14000b8 or
later from his own machine; publishing 0.14.1 is enough, 0.14.0 can be skipped. #14 and #16 closed with a note; #15 and #17 stay open.

### 2026-12-07 — Claude Code (bug and optimization scan; two fixes, committed locally, not pushed)

**What changed:** Paul asked for a scan; nothing serious turned up (the 0.13/0.14 code read clean). He approved fixing the findings:
1. *Folder move (0.14 upgrade):* if moving `downloads/` failed partway, the database kept the old paths for files that had
   already moved. `rewrite_download_paths` now runs after a partial move too, and only rewrites a path whose file is in the new
   folder (`moved_path` in `src/db/crud.rs`). A cross-file-system copy that fails (e.g. disk full) no longer leaves a
   `.moving` file behind. A half-finished multi-file book's `.progress` file finds its finished tracks by file name in today's
   downloads folder, so it doesn't re-download them after the move (`FinishedTrack::local_path`).
2. *Episode lists load when a show is opened* (`open_podcast`, `poll_pod_ep_fetch` in `src/app.rs`): startup and `R` used to
   fetch every show's full episode list (one request per show, about 15 MB for Paul's 22 shows). Now a show's list is fetched the
   first time it's opened (from Library or search) and kept for that App's life; `R` starts afresh. "Loading episodes..." shows
   while it loads, the show opens if it's still selected when the list arrives, and a failed fetch says so and can be retried. The
   `all_*_pod_ep` and `all_*_pod_ep_search` parallel arrays are gone.
3. The episode list no longer clones every title on each frame.

**How it was verified:** `cargo test --locked` 205 passed (new: partial-move path rewrite, finished-track lookup), CI clippy command
clean. Partial move reproduced live with a 1 MB tmpfs as the data folder: v0.14.1's logic left the moved file's row pointing at the old
folder; the fix rewrote only that row and left no `.moving` file. Episode loading live against a real Audiobookshelf (Docker, 3
podcast shows, a counting proxy; scratch config): v0.14.1 made 3 episode-list requests at startup and 3 more on `R`; the new build made
0 at startup and on `R`, 1 when a show was first opened, 0 when reopened, and 1 for a show opened from search. Episode `/` filter, Esc,
and back-navigation work as before; with the server down, opening a show shows the error and a retry after it's back opens it.

**Not verified:** moving the cursor away while a slow list is loading (the show then doesn't open; logic only); playback (no player
in the container); macOS.

**Open questions / handoff:** waiting on Paul's go-ahead to push. No changelog entry yet.

### 2026-12-07 — Claude Code (`R` and new episodes: no bug; undated episodes no longer show "56Years")

**What changed:** Paul asked to investigate why `R` didn't show an episode the server had just added to New & Unfinished. It was
a test-harness artifact, not an app bug: in a detached tmux session the first keypress is swallowed (the image-query reader
thread, see the 2026-10-22 tmux entry), so that `R` never ran. Repeated with a real Audiobookshelf: `R` requests
`/personalized` again and shows the new episode at the top, even when pressed right after the scan starts. While looking, the
age column showed "56Years" for episodes with no publish date (files added to the server by hand come through as 0);
`format_age` (`src/utils/convert_seconds.rs`) now leaves it blank.

**How it was verified:** `cargo test --locked` 205 passed, CI clippy command clean. Live against the Docker Audiobookshelf with a
logging proxy (scratch config): three episodes added one by one, each appeared after `R`; the age column is blank for them.

**Open questions / handoff:** Waiting on Paul's go-ahead to push, together with the two earlier commits from this session.

### 2026-12-07 — Claude Code (v0.15.0 release; AUR draft bumped; crates.io 0.14.1 and 0.15.0)

**What changed:** First, a correction: 0.13.0 was never actually published to crates.io (the 2026-12-07 v0.13.0 entry says it was);
crates.io went from 0.12.5 straight to 0.14.1. The saved crates.io token had disappeared from Paul's laptop; he ran `cargo login`
again, and 0.14.1 was published from there through a Remote Control session. Then Paul asked for the next minor release: v0.15.0 carries
1cb8106 (download paths right after a partial folder move, finished book tracks found in the new folder, episode lists drawn without
copies), a25aa79 (a show's episodes load when it's opened, not every show's at startup and on `R`) and fa0fbf4 (blank age for undated
episodes). The v0.14.1 changelog entry was frozen and a v0.15.0 one added (e3d9e42); the bump commit is 05e6fba. AUR draft at 0.15.0
(only the two tarball checksums changed).

**How it was verified:** `cargo build`, `cargo test --locked` (205 passed) and the CI clippy command clean; CI on e3d9e42 passed on ubuntu
and macOS. Cut Release and Release succeeded on the first attempt; all 12 assets are on the release, downloaded fresh, and every file
matches `SHA256SUMS.txt`. The x86_64 binary reports 0.15.0, contains the frozen v0.14.1 entry, highest glibc 2.34. `main`, `stable` and the
tag sit on 05e6fba, and the four files the installer fetches from `stable` are byte-identical to the release assets. AUR checksums taken
from that `SHA256SUMS.txt`; `.SRCINFO` edited by hand (no `makepkg` in the cloud container).

**Not verified:** `makepkg`; a real `absotui --update` or fresh install; the aarch64 and macOS binaries were not run.

**Open questions / handoff:** crates.io publishing goes through a Remote Control session on Paul's laptop (`~/Projects/absotui`, `cargo
publish --locked`); his token is stored there again.

### 2026-12-07 — Claude Code (weekly audit failing: serde_json; v0.15.1 release)

**What changed:** The scheduled Security audit failed on two new advisories against `serde_json` 1.0.154, RUSTSEC-2026-0649
(deserializing `RawValue` from a map skips validation) and RUSTSEC-2026-0650 (stack overflow parsing deeply nested input). 147e0f8
updates it to 1.0.157 and the yanked `pin-project-lite` 0.2.17 to 0.2.19 (lockfile only). At Paul's request this went out as v0.15.1
(patch): changelog 0cdb4cf (v0.15.0 frozen), bump bda3987. AUR draft at 0.15.1 (only the two tarball checksums changed).

**How it was verified:** `cargo audit` (0.23.0) exits 0 locally, with only the known `chrono` unmaintained warning; `cargo build`, `cargo
test --locked` (205 passed) and the CI clippy command clean. On GitHub the audit and CI passed for 0cdb4cf on ubuntu and macOS. Cut Release
and Release succeeded; all 12 assets present and matching `SHA256SUMS.txt`; the x86_64 binary reports 0.15.1, contains the frozen v0.15.0
entry, glibc 2.34; `main`, `stable` and the tag on bda3987; the four installer files served from `stable` match the release.

**Not verified:** `makepkg` (hand-edited `.SRCINFO`); aarch64 and macOS binaries not run.

**Open questions / handoff:** crates.io publish runs from Paul's laptop through a Remote Control session, as for 0.15.0.

### 2026-12-07 — Claude Code (README rewrite for a more professional look, committed locally)

**What changed:** Paul asked for README updates that make it look more professional. Only `README.md` (and this entry) changed.
Title and tagline come first, with one centered row of seven badges (the Release-workflow and plain Rust badges were dropped).
Headings have no emoji, so anchors are plain (`#features`, `#installation`, ...). Features are grouped (Listening, Library and
podcasts, Integration). New: Requirements, an install-method table, Getting started with a short key table (from the in-app keymap),
a per-platform Files and configuration table, Platform support. The install script's update/uninstall commands are in a collapsible
block and its "option 1 / option 2" is explained. The Roadmap's changelog paragraph became a link to the releases. The branching-workflow
gist link was removed (the From source section explains `main` vs `stable`). No fact from the old README was dropped.

**How it was verified:** Claims and keys checked against the code (`keymap_entries`, `PLAYER_KEYS`, the install script's options,
`SECURITY.md`); every in-page link resolves (pandoc GFM anchors); rendered locally. Not seen on GitHub itself yet.

**Open questions / handoff:** Waiting on Paul's go-ahead to push to `main`. `CONTRIBUTING.md` still links the branching-workflow gist.

### 2026-12-07 — Claude Code (v0.15.2 release: README only; AUR draft bumped; crates.io)

**What changed:** Paul asked for crates.io to show the new README, which only refreshes on a new publish, so v0.15.2 (patch) was cut with
no app changes: changelog dedae81 (v0.15.1 frozen), bump 203675e. AUR draft at 0.15.2 (only the two tarball checksums changed).
Published 0.15.2 to crates.io from Paul's laptop through a Remote Control session.

**How it was verified:** `cargo build`, `cargo test --locked` (205 passed) and the CI clippy command clean before the changelog push. Cut
Release succeeded; `main`, `stable` and the tag sit on 203675e. The Linux builds succeeded; the downloaded x86_64 binary reports 0.15.2. AUR
checksums are my own hashes of the downloaded release assets (desktop, icon and example config unchanged); `.SRCINFO` edited by hand.
`cargo publish --dry-run --locked` then `cargo publish --locked` succeeded and `cargo search` lists 0.15.2.

**Not verified:** At the time of writing the macOS release job was still queued waiting for a GitHub runner, so the macOS tarball and
`SHA256SUMS.txt` were not yet on the release and the AUR checksums could not be compared with it. `makepkg` not run.

**Open questions / handoff:** If the macOS job stays queued, re-run it (`rerun-failed-jobs` once it fails, or cancel and re-run); the
checksum job runs after it.

### 2026-12-09 — Claude Code (#17: VLC control address needs an opt-in, committed locally, not pushed)

**What changed:** Paul asked to finish #17 (an owner-only VLC control socket). Tested first with a real VLC 3.0.20: the
interface Absotui uses (`--extraintf rc`, which is VLC 3's Lua `cli`) listens only on TCP or the console. VLC 3's only
Unix-socket control is the old C module (`--extraintf oldrc --rc-fake-tty --rc-unix <path>`); it works, but it has no
`rate` command (so no live speed change), no `shutdown` (it's `quit`), no relative seeks, and `play` doesn't resume a pause, so
the tuned pause/seek handling would have to be redone. Paul chose (card) the smaller fix instead:
- New optional `[player] allow_remote_control` (default false, in `config.example.toml`). A VLC `address` that resolves to
  anything but loopback is now refused unless it's set: the startup message (and on switching to VLC) says so, pressing play
  shows the same message and starts nothing (`App::handle_key`), and `PlayerSession::start_track` / `Player::start` refuse it
  as a backstop (`Vlc::check_control_address`). With the opt-in there is no warning.
- README (Files and configuration): on a shared computer use mpv, whose socket is owner-only; VLC's localhost port has no
  password, so other local users could control playback.

**How it was verified:** `cargo test --locked` (205 passed; the old warning test became one that also covers the opt-in) and
the CI clippy command clean. Installer merge harness (real `install_config`, downloads stubbed), three runs each, parsed with
`tomllib`: the v0.15.2 example and a customised one (mpv, `0.0.0.0`, port 5555, an extra key) gain `allow_remote_control =
false` once and keep their values; stable from the second run. Live against a real Audiobookshelf 2.38.0 (Docker, throwaway
server and library) with real VLC 3.0.20 (as a non-root user, scratch XDG dirs): default `localhost` plays, seeks and changes
speed as before; `address = "0.0.0.0"` shows the message at startup and on play, and no VLC or playback session starts; with
`allow_remote_control = true` VLC starts on `0.0.0.0:1234` and plays, with no warning.

**Not verified:** macOS; mpv (unchanged); the AppImage/AUR/crates.io installs (no installer changes needed: the merge adds the key).

**Open questions / handoff:** Waiting on Paul's go-ahead to push. Release would be 0.16.0 (new config key) with a changelog entry.
A true owner-only VLC channel would mean either VLC's D-Bus MPRIS interface on Linux or the `oldrc` socket with live speed lost;
both were offered and not chosen.

### 2026-12-10 — Claude Code (v0.16.0 release: #17; AUR draft bumped)

**What changed:** With Paul's go-ahead the #17 fix went to `main` as 4bbf6c8 (a VLC control address other machines can reach is
refused unless `[player] allow_remote_control = true`; README points shared-computer users to mpv), and v0.16.0 (minor - a new
config key and a behavior change) was cut for it. The v0.15.2 changelog entry was frozen and a v0.16.0 one added (b30387e, credits
the reporter); the bump commit is d079bab. The AUR draft is at 0.16.0: three checksums changed (both tarballs and
`config.example.toml`, which gained the new key).

**How it was verified:** `cargo build`, `cargo test --locked` (205 passed) and the CI clippy command clean; CI on b30387e passed. Cut
Release and Release succeeded on the first attempt (all three builds and the checksum job); all 12 assets are on the release,
downloaded fresh, and every file matches `SHA256SUMS.txt`. The x86_64 binary reports 0.16.0, contains the new key and the frozen
v0.15.2 entry, highest glibc 2.34; the macOS tarball holds the single `absotui` binary. `main`, `stable` and the tag sit on d079bab,
and the four files the installer fetches from `stable` are byte-identical to the release assets. AUR checksums taken from that
`SHA256SUMS.txt`; `.SRCINFO` edited by hand (no `makepkg` in the cloud container).

**Not verified:** `makepkg`; a real `absotui --update` or fresh install; the aarch64 and macOS binaries were not run.

**Open questions / handoff:** crates.io 0.16.0 is published from Paul's laptop through a Remote Control session. The reply on #17 waits on
Paul's approval of the wording. #15 stays open (after 1.0).

### 2026-12-22 — Claude Code (AppImage PNG icon, serde update; not on `main` yet)

**What changed:** Paul asked for a check of the open issues and the GitHub Actions logs (only #15 is open; every run since v0.16.0
passed), then for fixes to two warnings found there (3770b3b). The release log said the AppImage has no valid `.DirIcon` and that a
future `appimagetool` will refuse to build without one; since we download its latest build every time, a release could have started
failing. New `linux/absotui.png` (256x256, rendered from `absotui.svg`), copied into the AppDir by `release.yml`. It is not a release
asset and the installer doesn't use it. `serde`, `serde_core` and `serde_derive` went from the yanked 1.0.229 to 1.0.230 (lockfile only).

**How it was verified:** `cargo build`, `cargo test --locked` (205 passed) and the CI clippy command clean; `cargo audit` exits 0
with only the known `chrono` warning. The workflow's own "Build AppImage" script, run locally with the x86_64 release binary: the icon
error is gone, `.DirIcon` in the image is the PNG, and the AppImage reports 0.16.0.

**Not verified:** the aarch64 AppImage (same script lines) and the workflow on GitHub, which only runs at the next release.

**Open questions / handoff:** Waiting on Paul's go-ahead to push to `main`. If `linux/absotui.svg` changes, re-render the PNG. Left
alone: the missing AppStream metadata warning, `chrono` (no replacement) and the Node 20 notice on `actions/checkout@v4` and
`softprops/action-gh-release@v1`.

### 2026-12-22 — Claude Code (dependencies and tooling brought up to date; committed locally, not pushed)

**What changed:** Paul asked for everything we use to be current. Every direct crate is now at its latest stable release, with one exception.
- `rusqlite` 0.41 -> 0.44 (bundled SQLite now 3.55), and `cargo update` for the rest (tokio 1.55, rustls, zbus, clap, ...).
- `chrono` (unmaintained, RUSTSEC-2026-0543) is replaced by `jiff` 1.1, one of the two crates the advisory recommends. It was used in the Stats
  dates, the server clock check and log timestamps. This corrects my earlier notes that chrono had no replacement.
- GitHub Actions: `actions/checkout` v4 -> v7, `softprops/action-gh-release` v1 -> v3 (both run on Node 24, so the Node 20 notice goes).
- `release.yml` pins `appimagetool` 1.9.1 and the AppImage runtime 20251108 with checksums, instead of whatever is newest that day.
- **Held back on purpose:** `ratatui-image` stays at 11.1.0. 12.0.0 drops to blocky text covers when a terminal supports images but doesn't
  report its cell size; 11.1.0 still shows real images there. 12 does fix the lost first keypress in terminals that never answer the image query.

**How it was verified:** Rust 1.100.1: `cargo build`, `cargo test --locked` (206 passed, one new for week start and day labels) and the CI clippy
command clean; `cargo audit` reports nothing, warnings included. Live against a real Audiobookshelf 3.0.0 (Docker, throwaway): the released v0.16.0
logged in, then this build opened that database; play, pause, seek, speed, next chapter and stop on VLC; play and seek on mpv; Stats days, heatmap and local-time
log lines correct. `ratatui-image` 11.1.0 and 12.0.0 were compared on a pty imitating four kinds of terminal. The workflow's "Build AppImage" script
ran locally for x86_64 and aarch64 (on the v0.16.0 binaries); the x86_64 AppImage starts.

**Not verified:** macOS (CI compiles and tests it on push); the new action versions on GitHub - `action-gh-release` v3 and the pinned AppImage step
first run at the next release. Podcasts were not tried live.

**Open questions / handoff:** Waiting on Paul's go-ahead to push to `main`. Revisit `ratatui-image` 12 if it regains the cell-size fallback.

### 2026-12-23 — Claude Code (v0.16.1 release: dependency updates; AUR draft bumped; crates.io)

**What changed:** With Paul's go-ahead, v0.16.1 (patch) was cut for the two entries above: the AppImage PNG icon and `serde` (3770b3b) and the
dependency and tooling updates (b4a2f36). The v0.16.0 changelog entry was frozen and a v0.16.1 one added (82e8705); the bump commit is 9c0b69e.
AUR draft at 0.16.1 (only the two tarball checksums changed). Published 0.16.1 to crates.io from Paul's computer.

**How it was verified:** `cargo build`, `cargo test --locked` (206 passed) and the CI clippy command clean. Cut Release and Release succeeded on
the first attempt, so `action-gh-release` v3 and the pinned AppImage tools work on GitHub. All 12 assets are on the release and match
`SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.16.1. Both AppImages were unpacked: `.DirIcon` is the new PNG and the program inside is
identical to the one in the matching tarball. Highest glibc unchanged (2.34 x86_64, 2.18 aarch64); the macOS binary is universal. `main`,
`stable` and the tag were on 9c0b69e, and the four installer files served from `stable` match the release. crates.io's index lists 0.16.1.

**Not verified:** CI on macOS for 82e8705: GitHub cancelled the job without running it and the re-run was still queued. b4a2f36 passed there and
only changelog text changed after it, so the release didn't wait. `makepkg` (hand-edited `.SRCINFO`); a real `absotui --update` or fresh install;
the aarch64 and macOS binaries were not run.

**Open questions / handoff:** 1.0.0 is not approved yet; v0.16.1 is meant to be used for a while first.

### 2026-12-26 — Claude Code (issue #18: progress syncing and seeking reworked; not on `main` yet)

**What changed:** Issue #18 asked for more frequent syncing or an interval setting. v0.16.1 already synced about every 11 s while
playing, but testing found real ways to lose the position, and Paul asked to fix syncing and seeking thoroughly. No setting was added.
The five separate playback loops are now one (`src/logic/playback/`: `run.rs` plays, `progress.rs` syncs), used by books, episodes,
podcast Home and downloads.
- Fixed in syncing: a pause wasn't synced; quitting while paused overwrote newer progress from another device; after a server restart
  every sync failed silently until quit; a stream cut off by an outage counted as "finished"; a position the server couldn't take was lost.
- Now: sync every 10 s and 2 s after a pause or jump; a lost server session or stream is reopened; resuming after a pause goes on where
  another device left off (with a message); undelivered positions are kept in a new `saved_progress` table and sent at the next start or play,
  unless another device moved on since.
- Seeking: keys, chapters, `ctl` and MPRIS all go through one request that the playback loop carries out. Quick presses add up, 10 s
  jumps cross file borders in split books, a jump the player drops is sent once more, and MPRIS position jumps work for podcasts.
- The database gets three `listening_session` columns and the `saved_progress` table (added at startup).

**How it was verified:** `cargo test --locked` (217 passed) and the CI clippy command clean. Live, release build, real Audiobookshelf 3.0.1
(Docker, throwaway data), scripted in tmux with the server's position read back through its API. mpv: a book, a 3-file book, podcast Home and
episode list with autoplay, `F` while playing, "phone" changes made through the API, server restart, 20 s and 40 s outages, quitting with the
server away, `kill -9`, downloaded book and episode with the server away and coming back, half speed. VLC 3.0.20: the 3-file book with jumps, file
change, pause, phone change, jump while paused, stop and end. v0.16.1 was run through the main cases first to confirm the bugs.

**Not verified:** macOS; Paul's own server, audio and terminal; a real phone app (API calls stood in for it); server outages and podcasts with VLC;
hours-long sessions; MPRIS live; starting a download with no known position (unit test only).

**Open questions / handoff:** Waiting on Paul's go-ahead to push to `main`; no changelog entry or release yet, no reply on #18. Continue Listening's
progress on book Home still only refreshes with `R`.

### 2026-12-26 — Claude Code (v0.16.2 release: syncing and seeking fixes; AUR draft bumped)

**What changed:** Paul chose to push and release the #18 work from the entry above. It went to `main` as c04bb97, the v0.16.1 changelog entry was
frozen and a v0.16.2 one added (16ae8b9, credits Brozi); the bump commit is dac1307. The AUR draft is at 0.16.2 (only the two tarball checksums
changed).

**How it was verified:** `cargo build`, `cargo test --locked` (217 passed) and the CI clippy command clean; CI on 16ae8b9 passed on ubuntu and, on a
re-run, macOS (GitHub cancelled the first macOS job before it started). Cut Release and Release succeeded on the first attempt; all 12 assets are on
the release and match `SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.16.2; all three binaries contain the new entry and the frozen
v0.16.1 one. Highest glibc unchanged (2.34 x86_64, 2.18 aarch64); the macOS binary is universal. `main`, `stable` and the tag were on dac1307, and the
four installer files served from `stable` match the release.

**Not verified:** `makepkg` (hand-edited `.SRCINFO`); a real `absotui --update` or fresh install; the aarch64 and macOS binaries were not run; the
playback gaps listed in the entry above still stand.

**Open questions / handoff:** crates.io 0.16.2 is published from Paul's computer through a Remote Control session. No reply on #18 yet, Paul's call.

### 2026-12-29 — Claude Code (health check; `zbus` 6.9.0 for a new advisory; not on `main` yet)

**What changed:** Paul asked for a health check of GitHub and crates.io. The scheduled Security audit of 2026-12-28 failed on
RUSTSEC-2026-0724 (medium): one malformed D-Bus message can cut a program using `zbus` 6.8.0 off from D-Bus. In Absotui that would only stop
the Linux media keys/MPRIS. `zbus` and `zbus_macros` go to 6.9.0 (lockfile only). Everything else was healthy: v0.16.2's assets match
`SHA256SUMS.txt`, the installer files on `stable` match the release, and crates.io has 0.16.2.

**How it was verified:** `cargo build`, `cargo test --locked` (217 passed) and the CI clippy command clean; `cargo audit` exits 0 with no
warnings.

**Not verified:** MPRIS live with the new `zbus`; macOS.

**Open questions / handoff:** Waiting on Paul's go-ahead to push to `main`. The macOS CI job for d67a6c9 (docs and AUR only) never got a GitHub
runner; it was re-run on 2026-12-29.

### 2026-12-31 — Claude Code (v0.16.3 release: `zbus` security update; AUR draft bumped)

**What changed:** With Paul's go-ahead, v0.16.3 (patch) was cut for the `zbus` 6.9.0 update in the entry above (c036d3d, RUSTSEC-2026-0724), the
only app change since v0.16.2. The v0.16.2 changelog entry was frozen and a v0.16.3 one added (e18970c); the bump commit is 4d08fcd. The AUR
draft is at 0.16.3 (only the two tarball checksums changed).

**How it was verified:** `cargo build`, `cargo test --locked` (217 passed) and the CI clippy command clean; CI on e18970c passed on ubuntu and
macOS (it waited about 90 minutes for a runner because of a GitHub Actions incident). Cut Release and Release succeeded on the first attempt; all
12 assets are on the release and match `SHA256SUMS.txt`. The x86_64 binary and AppImage report 0.16.3; the x86_64 and macOS binaries contain the new
entry and the frozen v0.16.2 one. Highest glibc on x86_64 is unchanged (2.34); the macOS binary is universal. `main`, `stable` and the tag were on
4d08fcd, and the four installer files served from `stable` match the release. `cargo publish --dry-run --locked` succeeded.

**Not verified:** `makepkg` (hand-edited `.SRCINFO`); a real `absotui --update` or fresh install; MPRIS live with the new `zbus`; the aarch64 and
macOS binaries were not run.

**Open questions / handoff:** crates.io 0.16.3 is published from Paul's computer through a Remote Control session.
