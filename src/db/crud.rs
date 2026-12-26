use rusqlite::{params, Connection, OptionalExtension, Result};
use crate::db::database_struct::User;
use crate::db::database_struct::ListeningSession;
use crate::db::database_struct::Others;
use crate::db::database_struct::DownloadedItem;
use crate::db::database_struct::DownloadedTrack;
use crate::db::database_struct::DownloadRow;
use crate::utils::pop_up_message::pop_message;
use log::{info, error};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

struct CachedConnection {
    path: PathBuf,
    conn: Rc<Connection>,
    file_checked_at: Instant,
}

// How often a reused connection re-checks that its database file still exists.
#[cfg(not(test))]
const FILE_CHECK_EVERY: Duration = Duration::from_secs(2);
#[cfg(test)]
const FILE_CHECK_EVERY: Duration = Duration::from_millis(50);

thread_local! {
    static CONNECTION: RefCell<Option<CachedConnection>> = const { RefCell::new(None) };
}

// One connection per thread, reused across calls: the render loop alone makes dozens of
// these a second (player state, settings, a per-row "downloaded" check), and opening a
// fresh connection and re-parsing the SQL for each was most of the idle CPU. Per thread
// rather than shared so nested calls never block each other. Reopened if the file is
// gone, so a deleted database is never written to through a stale handle.
fn open_db(db_path: PathBuf) -> Result<Rc<Connection>> {
    CONNECTION.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some(cached) = slot.as_mut()
            && cached.path == db_path
            && (cached.file_checked_at.elapsed() < FILE_CHECK_EVERY || db_path.exists()) {
            if cached.file_checked_at.elapsed() >= FILE_CHECK_EVERY {
                cached.file_checked_at = Instant::now();
            }
            return Ok(cached.conn.clone());
        }
        crate::utils::private_files::create_private_or_restrict(&db_path);
        let mut conn = Connection::open(&db_path)?;
        let _ = conn.busy_timeout(Duration::from_millis(500));
        conn.set_prepared_statement_cache_capacity(48);
        // The playback task and the UI share state only through this database, so any write
        // (a new position, a started session, a finished download) is a reason to redraw.
        let _ = conn.update_hook(Some(|_, _: &str, _: &str, _| crate::utils::wake::wake_main_loop()));
        let conn = Rc::new(conn);
        *slot = Some(CachedConnection { path: db_path, conn: conn.clone(), file_checked_at: Instant::now() });
        Ok(conn)
    })
}

fn default_db_path() -> PathBuf {
    crate::utils::paths::config_dir().join("db.sqlite3")
}

// Shared bodies for the get/update pairs below - identical apart from which `users`
// column they touch. `column` is always a hardcoded literal passed by a caller in
// this file, never external input, so interpolating it into the SQL string is safe.
fn update_user_text_column(value: &str, username: &str, column: &str, log_tag: &str) -> Result<()> {
    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        conn.execute(
            &format!("UPDATE users SET {column} = ?1 WHERE username = ?2"),
            params![value, username],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[{log_tag}] {err_message}");
    }

    Ok(())
}

fn get_user_text_column(username: &str, column: &str) -> String {
    let db_path = default_db_path();

    let conn = match open_db(db_path) {
        Ok(c) => c,
        Err(_) => return String::from("Error: unable open database"),
    };

    let mut stmt = match conn.prepare_cached(&format!("SELECT {column} FROM users WHERE username = ?1")) {
        Ok(s) => s,
        Err(_) => return String::from("Error to prepare reqwest"),
    };

    match stmt.query_row(params![username], |row| row.get::<_, String>(0)) {
        Ok(id) => id.clone(),
        Err(_) => String::from("No db found"),
    }
}

pub fn update_is_show_key_bindings(value: &str, username: &str) -> Result<()> {
    update_user_text_column(value, username, "is_show_key_bindings", "update_is_show_key_bindings")
}

pub fn get_is_show_key_bindings(username: &str) -> String {
    get_user_text_column(username, "is_show_key_bindings")
}

pub fn update_is_speed_adjusted_time(value: &str, username: &str) -> Result<()> {
    update_user_text_column(value, username, "is_speed_adjusted_time", "update_is_speed_adjusted_time")
}

pub fn get_is_speed_adjusted_time(username: &str) -> String {
    get_user_text_column(username, "is_speed_adjusted_time")
}

pub fn update_is_podcast_autoplay(value: &str, username: &str) -> Result<()> {
    update_user_text_column(value, username, "is_podcast_autoplay", "update_is_podcast_autoplay")
}

pub fn get_is_podcast_autoplay(username: &str) -> String {
    get_user_text_column(username, "is_podcast_autoplay")
}

pub fn update_is_auto_download(value: &str, username: &str) -> Result<()> {
    update_user_text_column(value, username, "is_auto_download", "update_is_auto_download")
}

pub fn get_is_auto_download(username: &str) -> String {
    get_user_text_column(username, "is_auto_download")
}

pub fn update_is_vlc_running(value: &str, username: &str) -> Result<()> {
    update_user_text_column(value, username, "is_vlc_running", "update_is_vlc_running")
}

pub fn get_is_vlc_running(username: &str) -> String {
    get_user_text_column(username, "is_vlc_running")
}

pub fn update_speed_rate(username: &str, is_speed_rate_up: bool) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        // Rounded to 1 decimal on every update - repeated float addition/subtraction of
        // 0.10 drifts (1.3 becomes 1.3000001, etc.), which otherwise shows up raw in the
        // player bar and grows with every press. Rounding here every time keeps the
        // stored value clean instead of just masking the drift at display time.
        if is_speed_rate_up {
        conn.execute(
            "UPDATE users SET speed_rate = ROUND(speed_rate + 0.10, 1) WHERE username = ?1",
            params![username],
        )?;
        } else {
        conn.execute(
            "UPDATE users SET speed_rate = ROUND(speed_rate - 0.10, 1) WHERE username = ?1",
            params![username],
        )?;
        }
    } else {
        pop_message(3, err_message);
        error!("[update_speed_rate] {err_message}");
    }

    Ok(())
}


pub fn get_speed_rate(username: &str) -> String {
    let db_path = default_db_path();

    let conn = match open_db(db_path) {
        Ok(c) => c,
        Err(_) => return String::from("Error: unable open database"),
    };

    let mut stmt = match conn.prepare_cached("SELECT speed_rate FROM users WHERE username = ?1") {
        Ok(s) => s,
        Err(_) => return String::from("Error to prepare reqwest"),
    };

    match stmt.query_row(params![username], |row| row.get::<_, f32>(0)) {
        // Formatted to 1 decimal rather than a bare to_string() - values from before the
        // update_speed_rate rounding fix may still be sitting in the db as e.g.
        // 1.3000001, and this way they display clean immediately rather than needing
        // one more O/I press to get rounded back on write.
        Ok(id) => format!("{id:.1}"),
        Err(_) => String::from("No db found"),
    }
}

pub fn update_is_per_item_speed(value: &str, username: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE users SET is_per_item_speed = ?1 WHERE username = ?2",
            params![value, username],
        )?;

        // Turning this on resets every book/show to a clean 1.0x baseline rather than
        // inheriting whatever the shared speed happened to be - see Settings >
        // Per-Item Speed's description. Clearing existing rows (rather than just
        // changing what a brand-new item seeds from) means re-enabling after a
        // previous on/off cycle also starts fresh, not just items never touched before.
        if value == "1" {
            conn.execute(
                "DELETE FROM item_speed_rate WHERE username = ?1",
                params![username],
            )?;
        }
    } else {
        pop_message(3, err_message);
        error!("[update_is_per_item_speed] {err_message}");
    }

    Ok(())
}

pub fn get_is_per_item_speed(username: &str) -> String {
    let db_path = default_db_path();

    let conn = match open_db(db_path) {
        Ok(c) => c,
        Err(_) => return String::from("0"),
    };

    let mut stmt = match conn.prepare_cached("SELECT is_per_item_speed FROM users WHERE username = ?1") {
        Ok(s) => s,
        Err(_) => return String::from("0"),
    };

    stmt.query_row(params![username], |row| row.get::<_, String>(0)).unwrap_or_else(|_| "0".to_string())
}

// Per (user, item) speed rate - see item_speed_rate table, used when Settings >
// Per-Item Speed is on. `id_item` is a book's id, or a podcast show's own id (shared
// across its episodes).
pub fn get_item_speed_rate(username: &str, id_item: &str) -> Option<f32> {
    let db_path = default_db_path();

    let conn = open_db(db_path).ok()?;

    let mut stmt = conn.prepare_cached("SELECT speed_rate FROM item_speed_rate WHERE username = ?1 AND id_item = ?2").ok()?;

    stmt.query_row(params![username, id_item], |row| row.get::<_, f32>(0)).ok()
}

// Seeds (or overwrites) the per-item speed rate for (username, id_item) - used the
// first time an item is played with Settings > Per-Item Speed on, starting it from
// whatever the global speed_rate currently is rather than always resetting to 1.0x.
pub fn set_item_speed_rate(username: &str, id_item: &str, value: f32) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "INSERT OR REPLACE INTO item_speed_rate (username, id_item, speed_rate) VALUES (?1, ?2, ?3)",
            params![username, id_item, value],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[set_item_speed_rate] {err_message}");
    }

    Ok(())
}

// Adjusts the per-item speed rate up/down by the same step as the global speed_rate -
// see update_speed_rate. Assumes a row already exists (seeded via set_item_speed_rate
// when playback started); a no-op otherwise.
pub fn update_item_speed_rate(username: &str, id_item: &str, is_speed_rate_up: bool) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        // Rounded to 1 decimal on every update - see update_speed_rate's comment.
        if is_speed_rate_up {
            conn.execute(
                "UPDATE item_speed_rate SET speed_rate = ROUND(speed_rate + 0.10, 1) WHERE username = ?1 AND id_item = ?2",
                params![username, id_item],
            )?;
        } else {
            conn.execute(
                "UPDATE item_speed_rate SET speed_rate = ROUND(speed_rate - 0.10, 1) WHERE username = ?1 AND id_item = ?2",
                params![username, id_item],
            )?;
        }
    } else {
        pop_message(3, err_message);
        error!("[update_item_speed_rate] {err_message}");
    }

    Ok(())
}

// Insert or overwrite a download's local file(s) and offline metadata. `kind` is "book" or "podcast";
// an empty `tracks_json` means one file at `file_path` (see `get_download`).
#[allow(clippy::too_many_arguments)]
pub fn insert_download(username: &str, id_item: &str, file_path: &str, duration: &str, title: &str, author: &str, kind: &str, tracks_json: &str, chapters_json: &str, is_auto: bool) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        conn.execute(
            "INSERT OR REPLACE INTO downloads (username, id_item, file_path, duration, title, author, kind, tracks, chapters, is_auto) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![username, id_item, file_path, duration, title, author, kind, tracks_json, chapters_json, is_auto],
        )?;
        mark_downloads_changed();
    } else {
        pop_message(3, err_message);
        error!("[insert_download] {err_message}");
    }

    Ok(())
}

// get a downloaded book's local file location(s) and offline-playback metadata, if it's
// been downloaded for (username, id_item)
pub fn get_download(username: &str, id_item: &str) -> Option<DownloadedItem> {

    let db_path = default_db_path();

    let conn = open_db(db_path).ok()?;

    let mut stmt = conn.prepare_cached("SELECT file_path, duration, title, author, tracks, chapters FROM downloads WHERE username = ?1 AND id_item = ?2").ok()?;

    stmt.query_row(params![username, id_item], |row| downloaded_item(row, 0)).ok()
}

// Reads file_path, duration, title, author, tracks, chapters from `row`, starting at column `first`.
fn downloaded_item(row: &rusqlite::Row, first: usize) -> rusqlite::Result<DownloadedItem> {
    let file_path: String = row.get(first)?;
    let duration: String = row.get(first + 1)?;
    let tracks_json: String = row.get(first + 4)?;

    // Rows written before `tracks` existed (or a podcast episode, which never
    // gets one) have it empty - synthesize the single-file case from the legacy
    // file_path/duration columns rather than requiring a re-download.
    let tracks: Vec<DownloadedTrack> = if tracks_json.is_empty() {
        vec![DownloadedTrack {
            local_path: file_path.clone(),
            duration: duration.parse::<f64>().unwrap_or(0.0),
            start_offset: 0.0,
        }]
    } else {
        serde_json::from_str(&tracks_json).unwrap_or_default()
    };

    Ok(DownloadedItem {
        file_path,
        duration,
        title: row.get(first + 2)?,
        author: row.get(first + 3)?,
        tracks,
        chapters: row.get(first + 5)?,
    })
}

// Every download a user has, books first, each kind by title.
pub fn list_downloads(username: &str) -> Result<Vec<DownloadRow>> {
    downloads_of(&*open_db(default_db_path())?, username)
}

fn downloads_of(conn: &Connection, username: &str) -> Result<Vec<DownloadRow>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id_item, kind, is_auto, file_path, duration, title, author, tracks, chapters FROM downloads
         WHERE username = ?1 ORDER BY kind = 'podcast', title COLLATE NOCASE",
    )?;
    let rows = stmt.query_map(params![username], |row| {
        Ok(DownloadRow { id_item: row.get(0)?, kind: row.get(1)?, is_auto: row.get(2)?, item: downloaded_item(row, 3)? })
    })?;
    rows.collect()
}

/// Points every saved download path under `from` at the same file under `to` (used once,
/// when downloads moved out of the config folder).
pub fn rewrite_download_paths(from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    let db_path = default_db_path();
    if !db_path.exists() {
        return Ok(());
    }
    let conn = open_db(db_path)?;
    let has_table: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'downloads')", [], |row| row.get(0),
    )?;
    if !has_table {
        return Ok(());
    }
    rewrite_download_paths_in(&conn, from, to)?;
    mark_downloads_changed();
    Ok(())
}

// Only files already at their new place: after a partial move the rest still live in `from`.
fn moved_path(path: &str, from: &std::path::Path, to: &std::path::Path) -> Option<String> {
    let moved = to.join(std::path::Path::new(path).strip_prefix(from).ok()?);
    moved.is_file().then(|| moved.to_string_lossy().into_owned())
}

fn rewrite_download_paths_in(conn: &Connection, from: &std::path::Path, to: &std::path::Path) -> Result<()> {
    let rows: Vec<(String, String, String, String)> = {
        let mut stmt = conn.prepare("SELECT username, id_item, file_path, tracks FROM downloads")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (username, id_item, file_path, tracks) in rows {
        let new_file_path = moved_path(&file_path, from, to).unwrap_or(file_path);
        let new_tracks = match serde_json::from_str::<serde_json::Value>(&tracks) {
            Ok(serde_json::Value::Array(mut items)) => {
                for item in &mut items {
                    if let Some(serde_json::Value::String(path)) = item.get_mut("local_path")
                        && let Some(moved) = moved_path(path, from, to)
                    {
                        *path = moved;
                    }
                }
                serde_json::Value::Array(items).to_string()
            }
            _ => tracks,
        };
        conn.execute(
            "UPDATE downloads SET file_path = ?1, tracks = ?2 WHERE username = ?3 AND id_item = ?4",
            params![new_file_path, new_tracks, username, id_item],
        )?;
    }
    Ok(())
}

static DOWNLOADS_CHANGED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Bumped on every download added or removed, so an open Downloads screen knows to reload.
pub fn downloads_version() -> u64 {
    DOWNLOADS_CHANGED.load(std::sync::atomic::Ordering::Relaxed)
}

fn mark_downloads_changed() {
    DOWNLOADS_CHANGED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

// remove a book's download row (the local file itself is removed by the caller -
// src/utils/download_cache.rs)
pub fn delete_download(username: &str, id_item: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        conn.execute(
            "DELETE FROM downloads WHERE username = ?1 AND id_item = ?2",
            params![username, id_item],
        )?;
        mark_downloads_changed();
    } else {
        pop_message(3, err_message);
        error!("[delete_download] {err_message}");
    }

    Ok(())
}

// Auto Download's own downloads of a kind ("book" or "podcast") for a user - the ones its
// sync prunes once they fall out of Continue Listening / New & Unfinished. Downloads made
// with `d` are never pruned by it.
pub fn list_auto_downloaded_ids(username: &str, kind: &str) -> Result<Vec<String>> {
    auto_downloaded_ids(&*open_db(default_db_path())?, username, kind)
}

fn auto_downloaded_ids(conn: &Connection, username: &str, kind: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare_cached("SELECT id_item FROM downloads WHERE username = ?1 AND kind = ?2 AND is_auto = 1")?;
    let rows = stmt.query_map(params![username, kind], |row| row.get::<_, String>(0))?;
    rows.collect()
}

pub fn get_listening_session() -> Result<Option<ListeningSession>> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        // Called ~5x/sec from the render loop (via player_info -> render_player) while
        // the detached playback task writes to this same row roughly every second from
        // its own connection - without a busy_timeout, a collision surfaces as an
        // immediate SQLITE_BUSY Err instead of a short, self-resolving wait, which
        // player_tui.rs then has no valid session data to render.
        let _ = conn.busy_timeout(std::time::Duration::from_millis(500));
        let mut stmt = conn.prepare_cached(
            "SELECT id_session, id_item, current_time_playback, duration, is_finished, id_pod, elapsed_time, title, author, is_playback, chapter, chapters, volume, pending_seek, changed_at, synced_position, only_if_ahead
             FROM listening_session
             LIMIT 1",
        )?;

        let mut rows = stmt.query(params![])?;

        if let Some(row) = rows.next()? {
            let session = ListeningSession {
                id_session: row.get(0)?,
                id_item: row.get(1)?,
                current_time: row.get(2)?,
                duration: row.get(3)?,
                is_finished: row.get(4)?,
                id_pod: row.get(5)?,
                elapsed_time: row.get(6)?,
                title: row.get(7)?,
                author: row.get(8)?,
                is_playback: row.get(9)?,
                chapter: row.get(10)?,
                chapters: row.get(11)?,
                volume: row.get(12)?,
                pending_seek: row.get(13)?,
                changed_at: row.get(14)?,
                synced_position: row.get(15)?,
                only_if_ahead: row.get(16)?,
            };
            return Ok(Some(session));
        }
    } else {
        pop_message(3, err_message);
        error!("[get_listening_session] {err_message}");
    }

    Ok(None)
}

pub fn insert_listening_session(
    id_session: String,
    id_item: String,
    current_time: u32,
    duration: String,
    id_pod: String,
    elapsed_time: u32,
    title: String,
    author: String,
    is_playback: bool,
    chapter: String,
    chapters: String,

) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        conn.execute("DELETE FROM listening_session", params![])?;
        conn.execute(
            "INSERT INTO listening_session (id_session, id_item, current_time_playback, duration, is_finished, id_pod, elapsed_time, title, author, is_playback, chapter, chapters)
             VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![id_session, id_item, current_time, duration, id_pod, elapsed_time, title, author, is_playback, chapter, chapters],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[insert_listening_session] {err_message}");
    }

    Ok(())
}

/// A jump asked for by a key, `absotui ctl` or MPRIS and carried out by the playback task, the only
/// one that knows which file of a book is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingSeek {
    /// A position in the whole book or episode, in seconds.
    To(u32),
    By(i32),
}

impl PendingSeek {
    pub fn parse(value: &str) -> Option<Self> {
        if value.starts_with(['+', '-']) {
            value.parse().ok().map(Self::By)
        } else {
            value.parse().ok().map(Self::To)
        }
    }

    pub fn target(self, position: u32) -> u32 {
        match self {
            Self::To(seconds) => seconds,
            Self::By(seconds) => position.saturating_add_signed(seconds),
        }
    }

    // Jumps pressed faster than the task handles them add up instead of replacing each other.
    fn after(self, earlier: Option<Self>) -> Self {
        match (self, earlier) {
            (Self::By(_), Some(Self::To(start))) => Self::To(self.target(start)),
            (Self::By(seconds), Some(Self::By(before))) => Self::By(before.saturating_add(seconds)),
            _ => self,
        }
    }

    fn as_text(self) -> String {
        match self {
            Self::To(seconds) => seconds.to_string(),
            Self::By(seconds) => format!("{seconds:+}"),
        }
    }
}

// Swaps pending_seek in one transaction, so a jump requested while the task takes the last one is never
// lost or applied twice. Returns the previous value.
fn swap_pending_seek(conn: &Connection, new_value: impl FnOnce(Option<PendingSeek>) -> String) -> Result<Option<PendingSeek>> {
    let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
    let earlier = tx.query_row("SELECT pending_seek FROM listening_session LIMIT 1", [], |row| row.get::<_, String>(0))
        .optional()?
        .and_then(|value| PendingSeek::parse(&value));
    tx.execute("UPDATE listening_session SET pending_seek = ?1", params![new_value(earlier)])?;
    tx.commit()?;
    Ok(earlier)
}

pub fn request_seek(seek: PendingSeek) -> Result<()> {
    swap_pending_seek(&*open_db(default_db_path())?, |earlier| seek.after(earlier).as_text()).map(drop)
}

pub fn take_pending_seek() -> Option<PendingSeek> {
    let conn = open_db(default_db_path()).ok()?;
    swap_pending_seek(&conn, |_| String::new()).ok().flatten()
}

/// Records that the server has `position` for the current session.
pub fn update_synced_position(position: Option<f64>, id_session: &str) -> Result<()> {
    open_db(default_db_path())?.execute(
        "UPDATE listening_session SET synced_position = ?1 WHERE id_session = ?2",
        params![position, id_session],
    ).map(drop)
}

pub fn update_only_if_ahead(only_if_ahead: bool, id_session: &str) -> Result<()> {
    open_db(default_db_path())?.execute(
        "UPDATE listening_session SET only_if_ahead = ?1 WHERE id_session = ?2",
        params![only_if_ahead, id_session],
    ).map(drop)
}

pub fn update_session_id(old: &str, new: &str) -> Result<()> {
    open_db(default_db_path())?.execute(
        "UPDATE listening_session SET id_session = ?1 WHERE id_session = ?2",
        params![new, old],
    ).map(drop)
}

/// A position the server doesn't have yet, kept until it does.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedProgress {
    pub id_item: String,
    /// Empty for a book.
    pub id_episode: String,
    pub position: u32,
    pub duration: f64,
    pub is_finished: bool,
    /// When the position last changed, in milliseconds on the server's clock.
    pub changed_at: i64,
    /// What the server had when it was last in touch.
    pub synced_position: Option<f64>,
    /// Playback started without knowing the server's position, so it may only move forward.
    pub only_if_ahead: bool,
}

fn create_saved_progress_table(conn: &Connection) -> Result<()> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS saved_progress (
            username TEXT NOT NULL,
            id_item TEXT NOT NULL,
            id_episode TEXT NOT NULL,
            position INTEGER NOT NULL,
            duration REAL NOT NULL,
            is_finished INTEGER NOT NULL,
            changed_at INTEGER NOT NULL,
            synced_position REAL,
            only_if_ahead INTEGER NOT NULL,
            PRIMARY KEY (username, id_item, id_episode)
            )",
        [],
    ).map(drop)
}

fn write_saved_progress(conn: &Connection, username: &str, saved: &SavedProgress) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO saved_progress (username, id_item, id_episode, position, duration, is_finished, changed_at, synced_position, only_if_ahead)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![username, saved.id_item, saved.id_episode, saved.position, saved.duration, saved.is_finished, saved.changed_at, saved.synced_position, saved.only_if_ahead],
    ).map(drop)
}

fn read_saved_progress(conn: &Connection, username: &str) -> Result<Vec<SavedProgress>> {
    let mut stmt = conn.prepare_cached(
        "SELECT id_item, id_episode, position, duration, is_finished, changed_at, synced_position, only_if_ahead
         FROM saved_progress WHERE username = ?1 ORDER BY changed_at",
    )?;
    let rows = stmt.query_map(params![username], |row| Ok(SavedProgress {
        id_item: row.get(0)?,
        id_episode: row.get(1)?,
        position: row.get(2)?,
        duration: row.get(3)?,
        is_finished: row.get(4)?,
        changed_at: row.get(5)?,
        synced_position: row.get(6)?,
        only_if_ahead: row.get(7)?,
    }))?;
    rows.collect()
}

pub fn save_progress(username: &str, saved: &SavedProgress) -> Result<()> {
    write_saved_progress(&*open_db(default_db_path())?, username, saved)
}

pub fn list_saved_progress(username: &str) -> Vec<SavedProgress> {
    open_db(default_db_path()).and_then(|conn| read_saved_progress(&conn, username)).unwrap_or_default()
}

// Only this exact entry: a newer one written meanwhile stays.
pub fn delete_saved_progress(username: &str, saved: &SavedProgress) -> Result<()> {
    open_db(default_db_path())?.execute(
        "DELETE FROM saved_progress WHERE username = ?1 AND id_item = ?2 AND id_episode = ?3 AND changed_at = ?4",
        params![username, saved.id_item, saved.id_episode, saved.changed_at],
    ).map(drop)
}

// VLC's own volume is only ever adjusted relatively (volup/voldown - see
// player/control.rs), never queried, so this is absotui's own tracked value for the
// volume indicator - clamped to 0-200 (VLC's typical amplification ceiling, with 100
// being VLC's own unamplified normal level) rather than VLC's real internal number.
pub fn update_volume_up(id_session: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE listening_session SET volume = MIN(200, volume + 5) WHERE id_session = ?1",
            params![id_session],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_volume_up] {err_message}");
    }

    Ok(())
}

pub fn update_volume_down(id_session: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE listening_session SET volume = MAX(0, volume - 5) WHERE id_session = ?1",
            params![id_session],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_volume_down] {err_message}");
    }

    Ok(())
}
pub fn update_is_playback(value: &str, id_session: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE listening_session SET is_playback = ?1 WHERE id_session = ?2",
            params![value, id_session],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_is_playback] {err_message}");
    }

    Ok(())
}
pub fn update_current_time(value: u32, changed_at: i64, id_session: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE listening_session SET current_time_playback = ?1, changed_at = ?2 WHERE id_session = ?3",
            params![value, changed_at, id_session],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_current_time] {err_message}");
    }

    Ok(())
}

pub fn update_elapsed_time(value: u32, id_session: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE listening_session SET elapsed_time = elapsed_time + ?1 WHERE id_session = ?2",
            params![value, id_session],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_elapsed_time] {err_message}");
    }

    Ok(())
}

pub fn update_is_finished(value: &str, id_session: &str) -> Result<()> {
    
    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE listening_session SET is_finished = ?1 WHERE id_session = ?2",
            params![value, id_session],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_is_finished] {err_message}");
    }

    Ok(())
}

pub fn delete_user(username: &str) -> Result<()> {
    
    let db_path = default_db_path();

    let message = format!("User '{username}' deleted. Please restart the app to apply the changes.");
    let err_message = "Error connecting to the database.";
    if let Ok(conn) = open_db(db_path) {

        let rows_deleted = conn.execute(
            "DELETE FROM users WHERE username = ?1",
            params![username],
        )?;

        if rows_deleted > 0 {
            pop_message(3, message.as_str());
            info!("[delete_user] User deleted.");
        }
    } else {
        pop_message(3, err_message);
        error!("[delete user] {err_message}");
    }

    Ok(())
}

pub fn update_is_loop_break(value: &str, username: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE users SET is_loop_break = ?1 WHERE username = ?2",
            params![value, username],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_is_loop_break] {err_message}");
    }

    Ok(())
}

// Atomically claims the playback slot (is_loop_break "1" -> "0" in one UPDATE); true if this call took
// it, so two quick play presses can't both start a session.
pub fn try_claim_playback_slot(username: &str) -> bool {
    let db_path = default_db_path();

    let Ok(conn) = open_db(db_path) else {
        return false;
    };
    let _ = conn.busy_timeout(std::time::Duration::from_millis(500));

    conn.execute(
        "UPDATE users SET is_loop_break = '0' WHERE username = ?1 AND is_loop_break = '1'",
        params![username],
    ).map(|rows_affected| rows_affected == 1).unwrap_or(false)
}


pub fn get_is_loop_break(username: &str) -> String {
    let db_path = default_db_path();

    let conn = match open_db(db_path) {
        Ok(c) => c,
        Err(_) => return String::from("Error: unable open database"),
    };

    let mut stmt = match conn.prepare_cached("SELECT is_loop_break FROM users WHERE username = ?1") {
        Ok(s) => s,
        Err(_) => return String::from("Error to prepare reqwest"),
    };

    match stmt.query_row(params![username], |row| row.get::<_, String>(0)) {
        Ok(id) => id,
        Err(_) => String::from("No db found"),
    }
}

pub fn update_is_vlc_launched_first_time(value: &str, username: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE users SET is_vlc_launched_first_time = ?1 WHERE username = ?2",
            params![value, username],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[is_vlc_launched_first_time] {err_message}");
    }

    Ok(())
}
pub fn get_is_vlc_launched_first_time(username: &str) -> String {
    let db_path = default_db_path();

    let conn = match open_db(db_path) {
        Ok(c) => c,
        Err(_) => return String::from("Error: unable open database"),
    };

    let mut stmt = match conn.prepare_cached("SELECT is_vlc_launched_first_time FROM users WHERE username = ?1") {
        Ok(s) => s,
        Err(_) => return String::from("Error to prepare reqwest"),
    };

    match stmt.query_row(params![username], |row| row.get::<_, String>(0)) {
        Ok(id) => id,
        Err(_) => String::from("No db found"),
    }
}
pub fn update_id_selected_lib(id_selected_lib: &str, username: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";
    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE users SET id_selected_lib = ?1 WHERE username = ?2",
            params![id_selected_lib, username],
        )?;
        info!("[update_id_selected_lib] The library has been updated");

    } else {
        pop_message(3, err_message);
        error!("[update_id_selected_lib] {err_message}");
    }

    Ok(())
}

pub fn update_server_address(server_address: &str, username: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";
    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE users SET server_address = ?1 WHERE username = ?2",
            params![server_address, username],
        )?;
        info!("[update_server_address] The server address has been updated");

    } else {
        pop_message(3, err_message);
        error!("[update_server_address] {err_message}");
    }

    Ok(())
}

// Persists a freshly-refreshed (access token, refresh token) pair - see
// src/api/server/refresh_token.rs. Both are already encrypted by the caller, same as
// the pair `auth_process` stores at login.
pub fn update_user_tokens(username: &str, encrypted_access_token: &str, encrypted_refresh_token: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";
    if let Ok(conn) = open_db(db_path) {

        conn.execute(
            "UPDATE users SET token = ?1, refresh_token = ?2 WHERE username = ?3",
            params![encrypted_access_token, encrypted_refresh_token, username],
        )?;
        info!("[update_user_tokens] Refreshed token stored for {username}");

    } else {
        error!("[update_user_tokens] {err_message}");
    }

    Ok(())
}

pub fn db_insert_usr(users : &Vec<User>)  -> Result<()> {   
    let db_path = default_db_path();

    let conn = open_db(db_path)?;
    for user in users {
        conn.execute(
            "INSERT OR REPLACE INTO users (username, server_address, token, is_default_usr, name_selected_lib, id_selected_lib, is_loop_break, is_vlc_launched_first_time, speed_rate, is_vlc_running, is_show_key_bindings, is_speed_adjusted_time, is_podcast_autoplay, is_per_item_speed, is_auto_download, refresh_token)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
            user.username,
            user.server_address,
            user.token,
            i32::from(user.is_default_usr),
            user.name_selected_lib,
            user.id_selected_lib,
            user.is_loop_break,
            user.is_vlc_launched_first_time,
            user.speed_rate,
            user.is_vlc_running,
            user.is_show_key_bindings,
            user.is_speed_adjusted_time,
            user.is_podcast_autoplay,
            user.is_per_item_speed,
            user.is_auto_download,
            user.refresh_token,
            ],
        )?;
    }
    Ok(())
}

pub fn get_others() -> Result<Option<Others>> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        let mut stmt = conn.prepare_cached(
            "SELECT login_err
             FROM others
             LIMIT 1",
        )?;

        let mut rows = stmt.query(params![])?;

        if let Some(row) = rows.next()? {
            let others = Others {
                login_err: row.get(0)?,
            };
            return Ok(Some(others));
        }
    } else {
        pop_message(3, err_message);
        error!("[get_others] {err_message}");
    }

    Ok(None)
}
pub fn update_login_err(value: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        conn.execute(
            "INSERT INTO others (login_err) SELECT '' WHERE NOT EXISTS (SELECT 1 FROM others LIMIT 1)",
            [],
        )?;
        conn.execute(
            "UPDATE others SET login_err = ?1 WHERE rowid = 1",
            params![value],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_login_err] {err_message}");
    }

    Ok(())
}

// Update auth_in_progress (for `others` table) - set to "1" right before spawning
// the async auth_process call in auth_input.rs, and back to "0" once that spawned
// task actually completes (success or failure). Lets main.rs's login loop wait for
// the real result instead of guessing a fixed delay before re-checking the database -
// see wait_for_auth_to_finish in main.rs.
pub fn update_auth_in_progress(value: &str) -> Result<()> {

    let db_path = default_db_path();

    let err_message = "Error connecting to the database.";

    if let Ok(conn) = open_db(db_path) {
        conn.execute(
            "INSERT INTO others (login_err) SELECT '' WHERE NOT EXISTS (SELECT 1 FROM others LIMIT 1)",
            [],
        )?;
        conn.execute(
            "UPDATE others SET auth_in_progress = ?1 WHERE rowid = 1",
            params![value],
        )?;
    } else {
        pop_message(3, err_message);
        error!("[update_auth_in_progress] {err_message}");
    }

    Ok(())
}

// get auth_in_progress (for `others` table) - defaults to "0" (not in progress) if
// the table/row doesn't exist yet, same as a fresh `others` row's own column default.
pub fn get_auth_in_progress() -> String {

    let db_path = default_db_path();

    let conn = match open_db(db_path) {
        Ok(c) => c,
        Err(_) => return String::from("0"),
    };

    let mut stmt = match conn.prepare_cached("SELECT auth_in_progress FROM others LIMIT 1") {
        Ok(s) => s,
        Err(_) => return String::from("0"),
    };

    match stmt.query_row(params![], |row| row.get::<_, String>(0)) {
        Ok(value) => value,
        Err(_) => String::from("0"),
    }
}

pub fn select_default_usr() -> Result<Vec<String>> {
    let db_path = default_db_path();

    let conn = open_db(db_path)?;

    let mut stmt = conn.prepare_cached(
        "SELECT username, server_address, token, is_default_usr, name_selected_lib, id_selected_lib, is_loop_break, is_vlc_launched_first_time, speed_rate, is_vlc_running, is_show_key_bindings, is_speed_adjusted_time, is_podcast_autoplay, is_per_item_speed, is_auto_download, refresh_token
         FROM users WHERE is_default_usr = 1 LIMIT 1"
    )?;


    let user_iter = stmt.query_map([], |row| {
        Ok(User {
            username: row.get(0)?,
            server_address: row.get(1)?,
            token: row.get(2)?,
            is_default_usr: row.get::<_, i32>(3)? != 0,
            name_selected_lib: row.get(4)?,
            id_selected_lib: row.get(5)?,
            is_loop_break: row.get(6)?,
            is_vlc_launched_first_time: row.get(7)?,
            speed_rate: row.get(8)?,
            is_vlc_running: row.get(9)?,
            is_show_key_bindings: row.get(10)?,
            is_speed_adjusted_time: row.get(11)?,
            is_podcast_autoplay: row.get(12)?,
            is_per_item_speed: row.get(13)?,
            is_auto_download: row.get(14)?,
            refresh_token: row.get(15)?,
        })
    })?;

    let mut result = Vec::new();

    for user in user_iter {
        match user {
            Ok(user) => {
                result.push(user.username);
                result.push(user.server_address);
                result.push(user.token);
                result.push(user.is_default_usr.to_string());
                result.push(user.name_selected_lib);
                result.push(user.id_selected_lib);
                result.push(user.is_loop_break);
                result.push(user.is_vlc_launched_first_time);
                result.push(user.speed_rate.to_string());
                result.push(user.is_vlc_running);
                result.push(user.is_show_key_bindings);
                result.push(user.is_speed_adjusted_time);
                result.push(user.is_podcast_autoplay);
                result.push(user.is_per_item_speed);
                result.push(user.is_auto_download);
                result.push(user.refresh_token);
            }
            Err(e) => {
                error!("[select_default_usr] {e}");
            }
        }
    }

    Ok(result)  
}

pub fn init_db() -> Result<()> {
    let db_path = default_db_path();

    let conn = open_db(db_path)?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS users (
                username TEXT PRIMARY KEY,
                server_address TEXT NOT NULL,
                token TEXT NOT NULL,
                is_default_usr INTEGER NOT NULL DEFAULT 0,
                name_selected_lib TEXT NOT NULL,
                id_selected_lib TEXT NOT NULL,
                is_loop_break TEXT NOT NULL,
                is_vlc_launched_first_time TEXT NOT NULL,
                speed_rate FLOAT NOT NULL,
                is_vlc_running TEXT NOT NULL,
                is_show_key_bindings TEXT NOT NULL,
                is_speed_adjusted_time TEXT NOT NULL DEFAULT '1',
                is_podcast_autoplay TEXT NOT NULL DEFAULT '0',
                is_per_item_speed TEXT NOT NULL DEFAULT '0',
                is_auto_download TEXT NOT NULL DEFAULT '0',
                refresh_token TEXT NOT NULL DEFAULT ''
            )",
        [],
    )?;

    // Migration for databases created before `is_speed_adjusted_time` existed.
    // SQLite has no "ADD COLUMN IF NOT EXISTS", so we just ignore the error
    // when the column is already there.
    let _ = conn.execute(
        "ALTER TABLE users ADD COLUMN is_speed_adjusted_time TEXT NOT NULL DEFAULT '1'",
        [],
    );

    // Migration for databases created before `is_podcast_autoplay` existed. Defaults
    // to off, since existing users didn't opt into podcasts auto-advancing.
    let _ = conn.execute(
        "ALTER TABLE users ADD COLUMN is_podcast_autoplay TEXT NOT NULL DEFAULT '0'",
        [],
    );

    // Migration for databases created before `is_per_item_speed` existed. Defaults to
    // off - existing users keep the single global speed_rate behavior unless they
    // opt into per book/podcast speeds via Settings.
    let _ = conn.execute(
        "ALTER TABLE users ADD COLUMN is_per_item_speed TEXT NOT NULL DEFAULT '0'",
        [],
    );

    // Migration for databases created before `is_auto_download` existed. Defaults to
    // off - existing users keep the current manual-download-only behavior unless they
    // opt into automatically downloading Continue Listening books via Settings.
    let _ = conn.execute(
        "ALTER TABLE users ADD COLUMN is_auto_download TEXT NOT NULL DEFAULT '0'",
        [],
    );

    // Migration for databases created before `refresh_token` existed. Defaults to
    // empty - an existing logged-in user has no refresh token until they log in again,
    // and the refresh flow (see src/api/server/refresh_token.rs) treats an empty value
    // as "nothing to refresh with," so these users just keep working exactly as before
    // until their current access token naturally expires and they re-authenticate.
    let _ = conn.execute(
        "ALTER TABLE users ADD COLUMN refresh_token TEXT NOT NULL DEFAULT ''",
        [],
    );

    // Create table `item_speed_rate` if there is none - one row per (user, book or
    // podcast show) when Settings > Per-Item Speed is on. Keyed by id_item, which for
    // podcasts is the show's own id (shared across all its episodes, see
    // insert_listening_session's callers) - so this is "per book" for books and "per
    // show" for podcasts, not per individual episode.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS item_speed_rate (
            username TEXT NOT NULL,
            id_item TEXT NOT NULL,
            speed_rate REAL NOT NULL,
            PRIMARY KEY (username, id_item)
            )",
        [],
    )?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS listening_session (
            id_session TEXT PRIMARY KEY,
            id_item TEXT NOT NULL,
            current_time_playback INTEGER NOT NULL,
            duration TEXT NOT NULL,
            is_finished INTEGER NOT NULL DEFAULT 0,
            id_pod TEXT NOT NULL,
            elapsed_time INTEGER NOT NULL,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            is_playback INTEGER NOT NULL DEFAULT 1,
            chapter TEXT NOT NULL,
            chapters TEXT NOT NULL DEFAULT '',
            volume INTEGER NOT NULL DEFAULT 100,
            pending_seek TEXT NOT NULL DEFAULT '',
            changed_at INTEGER NOT NULL DEFAULT 0,
            synced_position REAL,
            only_if_ahead INTEGER NOT NULL DEFAULT 0
            )",
        [],
    )?;

    // Migration for databases created before `chapters` existed.
    // SQLite has no "ADD COLUMN IF NOT EXISTS", so we just ignore the error
    // when the column is already there.
    let _ = conn.execute(
        "ALTER TABLE listening_session ADD COLUMN chapters TEXT NOT NULL DEFAULT ''",
        [],
    );

    // Migration for databases created before `volume` existed. VLC's own volume is only
    // ever adjusted relatively (volup/voldown - see player/control.rs), so absotui
    // tracks this itself for the volume indicator rather than querying VLC, resetting to
    // the default (100%, i.e. VLC's own unamplified normal level) each time a new
    // playback session starts.
    let _ = conn.execute(
        "ALTER TABLE listening_session ADD COLUMN volume INTEGER NOT NULL DEFAULT 100",
        [],
    );

    // Migration for databases created before `pending_seek` existed.
    let _ = conn.execute(
        "ALTER TABLE listening_session ADD COLUMN pending_seek TEXT NOT NULL DEFAULT ''",
        [],
    );

    // Migrations for databases created before these columns existed.
    for column in ["changed_at INTEGER NOT NULL DEFAULT 0", "synced_position REAL", "only_if_ahead INTEGER NOT NULL DEFAULT 0"] {
        let _ = conn.execute(&format!("ALTER TABLE listening_session ADD COLUMN {column}"), []);
    }

    create_saved_progress_table(&conn)?;
    create_downloads_table(&conn)?;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS others (
            login_err TEXT NOT NULL DEFAULT '',
            auth_in_progress TEXT NOT NULL DEFAULT '0'
        )",
        [],
    )?;

    // Migration for databases created before `auth_in_progress` existed.
    // SQLite has no "ADD COLUMN IF NOT EXISTS", so we just ignore the error
    // when the column is already there.
    let _ = conn.execute(
        "ALTER TABLE others ADD COLUMN auth_in_progress TEXT NOT NULL DEFAULT '0'",
        [],
    );

    Ok(())
}

// `is_auto` marks downloads made by Settings > Auto Download, the only ones its sync may prune.
fn create_downloads_table(conn: &Connection) -> Result<()> {
    // One row per downloaded book or episode, with metadata snapshotted for offline playback. `kind` keeps
    // each media type's Auto Download from pruning the other's downloads.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS downloads (
            username TEXT NOT NULL,
            id_item TEXT NOT NULL,
            file_path TEXT NOT NULL,
            duration TEXT NOT NULL,
            title TEXT NOT NULL,
            author TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'book',
            tracks TEXT NOT NULL DEFAULT '',
            chapters TEXT NOT NULL DEFAULT '',
            is_auto INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (username, id_item)
            )",
        [],
    )?;

    // Migration for databases created before podcast Auto Download (and `kind`)
    // existed. Every download made before this existed was a book.
    let _ = conn.execute(
        "ALTER TABLE downloads ADD COLUMN kind TEXT NOT NULL DEFAULT 'book'",
        [],
    );

    // Migration for databases created before multi-file book downloads existed - see
    // DownloadedTrack. Existing rows keep working via get_download's fallback that
    // synthesizes a single track from the legacy file_path/duration columns.
    let _ = conn.execute(
        "ALTER TABLE downloads ADD COLUMN tracks TEXT NOT NULL DEFAULT ''",
        [],
    );
    let _ = conn.execute(
        "ALTER TABLE downloads ADD COLUMN chapters TEXT NOT NULL DEFAULT ''",
        [],
    );

    // Rows from before `is_auto` existed: a user with Auto Download on got theirs from it.
    if conn.execute("ALTER TABLE downloads ADD COLUMN is_auto INTEGER NOT NULL DEFAULT 0", []).is_ok() {
        conn.execute(
            "UPDATE downloads SET is_auto = 1 WHERE username IN (SELECT username FROM users WHERE is_auto_download = '1')",
            [],
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_db(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("absotui-crud-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("db.sqlite3")
    }

    fn db_with_old_downloads_table(name: &str) -> Connection {
        let conn = Connection::open(scratch_db(name)).unwrap();
        conn.execute_batch(
            "CREATE TABLE users (username TEXT NOT NULL, is_auto_download TEXT NOT NULL DEFAULT '0');
             INSERT INTO users VALUES ('auto_on', '1'), ('auto_off', '0');
             CREATE TABLE downloads (username TEXT NOT NULL, id_item TEXT NOT NULL, file_path TEXT NOT NULL,
                 duration TEXT NOT NULL, title TEXT NOT NULL, author TEXT NOT NULL, kind TEXT NOT NULL DEFAULT 'book',
                 tracks TEXT NOT NULL DEFAULT '', chapters TEXT NOT NULL DEFAULT '', PRIMARY KEY (username, id_item));
             INSERT INTO downloads (username, id_item, file_path, duration, title, author) VALUES
                 ('auto_on', 'b1', '', '', '', ''), ('auto_off', 'b2', '', '', '', '');",
        ).unwrap();
        conn
    }

    #[test]
    fn repeated_jumps_add_up_and_absolute_ones_replace() {
        use PendingSeek::{By, To};
        assert_eq!(By(10).after(None), By(10));
        assert_eq!(By(10).after(Some(By(10))), By(20));
        assert_eq!(By(-10).after(Some(To(300))), To(290));
        assert_eq!(To(50).after(Some(By(10))), To(50));
        for seek in [By(10), By(-10), By(0), To(0), To(300)] {
            assert_eq!(PendingSeek::parse(&seek.as_text()), Some(seek));
        }
        assert_eq!(PendingSeek::parse(""), None);
        assert_eq!(By(-10).target(4), 0);
    }

    #[test]
    fn a_pending_seek_is_taken_once() {
        let conn = Connection::open(scratch_db("pending-seek")).unwrap();
        conn.execute_batch("CREATE TABLE listening_session (pending_seek TEXT NOT NULL DEFAULT ''); INSERT INTO listening_session VALUES ('');").unwrap();
        for _ in 0..2 {
            swap_pending_seek(&conn, |earlier| PendingSeek::By(10).after(earlier).as_text()).unwrap();
        }
        assert_eq!(swap_pending_seek(&conn, |_| String::new()).unwrap(), Some(PendingSeek::By(20)));
        assert_eq!(swap_pending_seek(&conn, |_| String::new()).unwrap(), None);
    }

    #[test]
    fn saved_progress_keeps_one_entry_per_item() {
        let conn = Connection::open(scratch_db("saved-progress")).unwrap();
        create_saved_progress_table(&conn).unwrap();
        let mut saved = SavedProgress {
            id_item: "b".into(), id_episode: String::new(), position: 10, duration: 100.5, is_finished: false,
            changed_at: 1, synced_position: None, only_if_ahead: true,
        };
        write_saved_progress(&conn, "u", &saved).unwrap();
        saved.position = 20;
        saved.synced_position = Some(5.0);
        write_saved_progress(&conn, "u", &saved).unwrap();
        assert_eq!(read_saved_progress(&conn, "u").unwrap(), vec![saved]);
        assert!(read_saved_progress(&conn, "other").unwrap().is_empty());
    }

    #[test]
    fn existing_downloads_count_as_auto_only_for_users_with_auto_download_on() {
        let conn = db_with_old_downloads_table("migrate");
        create_downloads_table(&conn).unwrap();
        assert_eq!(auto_downloaded_ids(&conn, "auto_on", "book").unwrap(), vec!["b1"]);
        assert!(auto_downloaded_ids(&conn, "auto_off", "book").unwrap().is_empty());
    }

    #[test]
    fn the_migration_runs_once() {
        let conn = db_with_old_downloads_table("migrate-once");
        create_downloads_table(&conn).unwrap();
        conn.execute("UPDATE users SET is_auto_download = '1' WHERE username = 'auto_off'", []).unwrap();
        create_downloads_table(&conn).unwrap();
        assert!(auto_downloaded_ids(&conn, "auto_off", "book").unwrap().is_empty());
    }

    #[test]
    fn only_auto_downloads_of_the_asked_kind_are_listed() {
        let conn = Connection::open(scratch_db("listing")).unwrap();
        conn.execute("CREATE TABLE users (username TEXT NOT NULL, is_auto_download TEXT NOT NULL DEFAULT '0')", []).unwrap();
        create_downloads_table(&conn).unwrap();
        for (id, kind, is_auto) in [("auto-book", "book", true), ("manual-book", "book", false), ("auto-ep", "podcast", true)] {
            conn.execute(
                "INSERT INTO downloads (username, id_item, file_path, duration, title, author, kind, is_auto) VALUES ('u', ?1, '', '', '', '', ?2, ?3)",
                params![id, kind, is_auto],
            ).unwrap();
        }
        assert_eq!(auto_downloaded_ids(&conn, "u", "book").unwrap(), vec!["auto-book"]);
        assert_eq!(auto_downloaded_ids(&conn, "u", "podcast").unwrap(), vec!["auto-ep"]);
    }

    #[test]
    fn download_paths_move_with_their_folder() {
        let conn = Connection::open(scratch_db("rewrite")).unwrap();
        conn.execute("CREATE TABLE users (username TEXT NOT NULL, is_auto_download TEXT NOT NULL DEFAULT '0')", []).unwrap();
        create_downloads_table(&conn).unwrap();
        let dir = std::env::temp_dir().join(format!("absotui-rewrite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (from, to) = (dir.join("old"), dir.join("new"));
        std::fs::create_dir_all(&to).unwrap();
        for name in ["b_0.mp3", "e.mp3"] {
            std::fs::write(to.join(name), "").unwrap();
        }
        let old = |name: &str| from.join(name).to_string_lossy().into_owned();
        let new = |name: &str| to.join(name).to_string_lossy().into_owned();
        // b_2.mp3 failed to move, so it stays where it was.
        let tracks = serde_json::json!([
            {"local_path": old("b_0.mp3"), "duration": 1.0, "start_offset": 0.0},
            {"local_path": "/elsewhere/b_1.mp3", "duration": 1.0, "start_offset": 1.0},
            {"local_path": old("b_2.mp3"), "duration": 1.0, "start_offset": 2.0},
        ]).to_string();
        conn.execute(
            "INSERT INTO downloads (username, id_item, file_path, duration, title, author, kind, tracks) VALUES ('u', 'b', ?1, '3', 'B', '', 'book', ?2), ('u', 'e', ?3, '1', 'E', '', 'podcast', '')",
            params![old("b_0.mp3"), tracks, old("e.mp3")],
        ).unwrap();
        rewrite_download_paths_in(&conn, &from, &to).unwrap();
        let rows = downloads_of(&conn, "u").unwrap();
        assert_eq!(rows[0].item.file_path, new("b_0.mp3"));
        assert_eq!(rows[0].item.tracks[0].local_path, new("b_0.mp3"));
        assert_eq!(rows[0].item.tracks[1].local_path, "/elsewhere/b_1.mp3");
        assert_eq!(rows[0].item.tracks[2].local_path, old("b_2.mp3"));
        assert_eq!(rows[1].item.tracks[0].local_path, new("e.mp3"));
    }

    #[test]
    fn downloads_list_books_first_then_episodes_each_by_title() {
        let conn = Connection::open(scratch_db("list-all")).unwrap();
        conn.execute("CREATE TABLE users (username TEXT NOT NULL, is_auto_download TEXT NOT NULL DEFAULT '0')", []).unwrap();
        create_downloads_table(&conn).unwrap();
        for (user, id, title, kind, tracks, is_auto) in [
            ("u", "ep", "a podcast episode", "podcast", "", true),
            ("u", "b2", "Zebra", "book", r#"[{"local_path":"/x/b2_0.mp3","duration":1.0,"start_offset":0.0},{"local_path":"/x/b2_1.mp3","duration":1.0,"start_offset":1.0}]"#, false),
            ("u", "b1", "apple", "book", "", false),
            ("someone else", "b3", "Other", "book", "", false),
        ] {
            conn.execute(
                "INSERT INTO downloads (username, id_item, file_path, duration, title, author, kind, tracks, is_auto) VALUES (?1, ?2, '/x/' || ?2, '1', ?3, '', ?4, ?5, ?6)",
                params![user, id, title, kind, tracks, is_auto],
            ).unwrap();
        }
        let rows = downloads_of(&conn, "u").unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r.id_item.as_str()).collect();
        assert_eq!(ids, vec!["b1", "b2", "ep"]);
        assert_eq!(rows[1].item.tracks.len(), 2);
        assert_eq!(rows[0].item.tracks[0].local_path, "/x/b1");
        assert!(rows[2].is_auto && !rows[0].is_auto);
    }

    #[test]
    fn the_same_path_reuses_one_connection_per_thread() {
        let path = scratch_db("reuse");
        let first = open_db(path.clone()).unwrap();
        let second = open_db(path.clone()).unwrap();
        assert!(Rc::ptr_eq(&first, &second));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn a_different_path_gets_its_own_connection() {
        let a = scratch_db("path-a");
        let b = scratch_db("path-b");
        let first = open_db(a.clone()).unwrap();
        let second = open_db(b.clone()).unwrap();
        assert!(!Rc::ptr_eq(&first, &second));
        let _ = std::fs::remove_dir_all(a.parent().unwrap());
        let _ = std::fs::remove_dir_all(b.parent().unwrap());
    }

    #[test]
    fn a_deleted_database_file_is_never_written_through_a_stale_handle() {
        let path = scratch_db("deleted");
        let first = open_db(path.clone()).unwrap();
        first.execute("CREATE TABLE t (x INTEGER)", []).unwrap();
        std::fs::remove_file(&path).unwrap();
        std::thread::sleep(FILE_CHECK_EVERY + Duration::from_millis(60));
        let second = open_db(path.clone()).unwrap();
        assert!(!Rc::ptr_eq(&first, &second));
        assert!(path.exists(), "a fresh database file should have been created");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    // The wake signal is process-wide and other tests write to databases too, so this only
    // checks the positive direction: after the pending signal is drained, a write on a
    // connection from `open_db` has to produce one.
    #[tokio::test]
    async fn a_database_write_wakes_the_main_loop() {
        let path = scratch_db("wake");
        let conn = open_db(path.clone()).unwrap();
        conn.execute("CREATE TABLE t (x INTEGER)", []).unwrap();
        let _ = tokio::time::timeout(Duration::from_millis(50), crate::utils::wake::woken()).await;
        conn.execute("INSERT INTO t VALUES (1)", []).unwrap();
        tokio::time::timeout(Duration::from_millis(500), crate::utils::wake::woken()).await.expect("a write should wake the loop");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn repeated_queries_on_the_reused_connection_see_each_others_writes() {
        let path = scratch_db("writes");
        let conn = open_db(path.clone()).unwrap();
        conn.execute("CREATE TABLE t (x INTEGER)", []).unwrap();
        conn.execute("INSERT INTO t VALUES (7)", []).unwrap();
        let again = open_db(path.clone()).unwrap();
        let got: i64 = again.prepare_cached("SELECT x FROM t").unwrap().query_row([], |r| r.get(0)).unwrap();
        assert_eq!(got, 7);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
