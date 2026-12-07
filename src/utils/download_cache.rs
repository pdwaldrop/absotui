use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use color_eyre::eyre::{bail, Result};
use log::{info, error};
use reqwest::header::{AUTHORIZATION, CONTENT_RANGE, CONTENT_TYPE, RANGE};
use reqwest::{Client, Response, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;
use crate::api::library_items::play_lib_item_or_pod::{post_start_playback_session_book, post_start_playback_session_pod, AudioTrack};
use crate::api::sessions::close_open_session::close_session_without_send_prg_data;
use crate::db::crud::{insert_download, delete_download, get_download, list_auto_downloaded_ids, list_downloads};
use crate::db::database_struct::DownloadRow;
use crate::db::database_struct::DownloadedTrack;
use crate::utils::http_client::download_client;

fn downloads_dir() -> PathBuf {
    crate::utils::paths::downloads_dir()
}

/// Same path-traversal reasoning as `cover_cache::cover_cache_path` - `item_id` comes
/// straight from the configured server, unvalidated, so both it and `ext` (also
/// server-derived, via the response's `Content-Type`) are stripped down to characters
/// that can never form `/`, `\`, or `..` before being used to build a path.
pub fn download_audio_path(item_id: &str, ext: &str) -> PathBuf {
    let safe_id: String = item_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    let safe_ext: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    downloads_dir().join(format!("{safe_id}.{safe_ext}"))
}

/// Real Audiobookshelf audio files are one of a handful of known containers - anything
/// else (or a missing/malformed header) falls back to `m4b`, the most common audiobook
/// format, rather than leaving the file extensionless (VLC's local-file demuxer
/// selection leans on the extension more than it does for network streams).
fn extension_from_content_type(content_type: Option<&str>) -> &'static str {
    match content_type.unwrap_or_default() {
        "audio/mp4" | "audio/x-m4b" | "audio/x-m4a" => "m4b",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        "audio/flac" | "audio/x-flac" => "flac",
        "audio/aac" => "aac",
        "audio/wav" | "audio/x-wav" => "wav",
        _ => "m4b",
    }
}

pub fn is_downloaded(username: &str, item_id: &str) -> bool {
    get_download(username, item_id)
        .is_some_and(|d| !d.tracks.is_empty() && d.tracks.iter().all(|t| std::path::Path::new(&t.local_path).exists()))
}

const DOWNLOAD_MEDIA_PLAYER: &str = "Absotui download";

// A failed auto-download isn't retried for this long, so a broken file doesn't get
// re-requested on every podcast refresh.
const RETRY_AFTER: Duration = Duration::from_secs(120);
const STALE_PARTIAL_AGE: Duration = Duration::from_secs(3 * 24 * 60 * 60);

static IN_FLIGHT: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static FAILED: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Default::default);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

fn item_key(username: &str, item_id: &str) -> String {
    format!("{username}\0{item_id}")
}

// Held for the duration of one item's download so two callers (auto sync and the `d`
// key, or overlapping syncs) never fetch the same item at once.
struct InFlight(String);

impl InFlight {
    fn acquire(username: &str, item_id: &str) -> Option<Self> {
        let key = item_key(username, item_id);
        let newly_added = lock(&IN_FLIGHT).insert(key.clone());
        newly_added.then(|| Self(key))
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        lock(&IN_FLIGHT).remove(&self.0);
    }
}

fn recently_failed(username: &str, item_id: &str) -> bool {
    lock(&FAILED).get(&item_key(username, item_id)).is_some_and(|at| at.elapsed() < RETRY_AFTER)
}

async fn run_auto(label: &str, username: &str, item_id: &str, download: impl Future<Output = Result<()>>) {
    let key = item_key(username, item_id);
    match download.await {
        Ok(()) => {
            lock(&FAILED).remove(&key);
        }
        Err(e) => {
            error!("[{label}] {item_id}: {e}");
            lock(&FAILED).insert(key, Instant::now());
        }
    }
}

fn parse_content_range_start(value: &str) -> Option<u64> {
    value.strip_prefix("bytes ")?.split('-').next()?.trim().parse().ok()
}

async fn send_ranged(client: &Client, url: &str, token: &str, offset: u64) -> Result<Response> {
    let mut request = client.get(url).header(AUTHORIZATION, format!("Bearer {token}"));
    if offset > 0 {
        request = request.header(RANGE, format!("bytes={offset}-"));
    }
    Ok(request.send().await?)
}

/// Streams `url` into `{stem}.part` and renames it into place once complete, so memory
/// stays flat and a half-written file never looks downloaded. A `.part` left by an
/// earlier failed attempt is resumed with a Range request when the server honors it.
async fn fetch_audio(client: &Client, url: &str, token: &str, stem: &str) -> Result<(PathBuf, u64)> {
    std::fs::create_dir_all(downloads_dir())?;
    let part = download_audio_path(stem, "part");
    let mut offset = std::fs::metadata(&part).map_or(0, |m| m.len());
    let mut response = send_ranged(client, url, token, offset).await?;

    if offset > 0 {
        let usable = match response.status() {
            StatusCode::OK => {
                offset = 0;
                true
            }
            StatusCode::PARTIAL_CONTENT => response
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(parse_content_range_start)
                == Some(offset),
            StatusCode::RANGE_NOT_SATISFIABLE => false,
            _ => true,
        };
        if !usable {
            let _ = std::fs::remove_file(&part);
            offset = 0;
            response = send_ranged(client, url, token, 0).await?;
        }
    }
    let mut response = response.error_for_status()?;

    let ext = extension_from_content_type(response.headers().get(CONTENT_TYPE).and_then(|v| v.to_str().ok()));
    let expected = response.content_length().map(|remaining| remaining + offset);
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(offset > 0)
        .truncate(offset == 0)
        .open(&part)
        .await?;

    let mut written = offset;
    while let Some(chunk) = response.chunk().await? {
        file.write_all(&chunk).await?;
        written += chunk.len() as u64;
    }
    file.flush().await?;
    drop(file);

    if let Some(expected) = expected
        && expected != written {
        bail!("incomplete download: got {written} of {expected} bytes");
    }

    let path = download_audio_path(stem, ext);
    std::fs::rename(&part, &path)?;
    Ok((path, written))
}

fn remove_stale_partials() {
    let Ok(entries) = std::fs::read_dir(downloads_dir()) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or_default();
        let is_stale = (ext == "part" || ext == "progress")
            && entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > STALE_PARTIAL_AGE);
        if is_stale {
            if ext == "progress" {
                for track in PartialBook::read(&path).tracks {
                    if let Some(local) = track.local_path() {
                        let _ = std::fs::remove_file(local);
                    }
                }
            }
            let _ = std::fs::remove_file(path);
        }
    }
}

/// The tracks an unfinished book download already has on disk, so a retry fetches only the rest.
#[derive(Debug, Default, Serialize, Deserialize)]
struct PartialBook {
    tracks: Vec<FinishedTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct FinishedTrack {
    content_url: String,
    path: PathBuf,
    bytes: u64,
}

impl FinishedTrack {
    // Found by name in today's downloads folder: before 0.14 it was inside the config folder.
    fn local_path(&self) -> Option<PathBuf> {
        Some(downloads_dir().join(self.path.file_name()?))
    }
}

impl PartialBook {
    fn path(item_id: &str) -> PathBuf {
        download_audio_path(item_id, "progress")
    }

    fn read(path: &Path) -> Self {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    fn write(&self, path: &Path) {
        if let Ok(json) = serde_json::to_vec(self) {
            let _ = std::fs::write(path, json);
        }
    }

    /// A track finished earlier, if its file is still in the downloads folder with the size it had then.
    fn finished(&self, content_url: &str) -> Option<(PathBuf, u64)> {
        let track = self.tracks.iter().find(|t| t.content_url == content_url)?;
        let path = track.local_path()?;
        let intact = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() == track.bytes);
        intact.then_some((path, track.bytes))
    }
}

/// Downloads every audio file of a book for offline playback (one file per server track). The only way
/// to get the play URLs is to start a session, so this opens one and closes it straight away.
pub async fn download_book(token: String, item_id: String, title: String, author: String, username: String, server_address: String, is_auto: bool) -> Result<()> {
    if is_downloaded(&username, &item_id) {
        return Ok(());
    }
    let Some(_in_flight) = InFlight::acquire(&username, &item_id) else {
        return Ok(());
    };

    let info_item = post_start_playback_session_book(DOWNLOAD_MEDIA_PLAYER, Some(&token), &item_id, server_address.clone()).await?;
    // info_item: [current_time, content_url, duration, id_session, title, subtitle, author, chapters_json, tracks_json]
    let duration = &info_item[2];
    let id_session = &info_item[3];
    let chapters_json = &info_item[7];
    let tracks: Vec<AudioTrack> = serde_json::from_str(&info_item[8]).unwrap_or_default();

    if let Err(e) = close_session_without_send_prg_data(Some(&token), id_session, server_address.clone()).await {
        error!("[download_book] failed to close transient session for {item_id}: {e}");
    }

    let client = download_client();

    // One at a time, same as every other download in this file - a multi-hundred-MB
    // audiobook already saturates the connection without also parallelizing per-file.
    let partial_path = PartialBook::path(&item_id);
    let mut partial = PartialBook::read(&partial_path);
    let mut downloaded_tracks = Vec::with_capacity(tracks.len());
    let mut total_bytes: u64 = 0;
    for (idx, track) in tracks.iter().enumerate() {
        let (path, bytes) = match partial.finished(&track.content_url) {
            Some(done) => done,
            None => {
                // Per-track filename (item_id_index) - a single-file book still gets exactly one file, "{item_id}_0".
                let (path, bytes) = fetch_audio(&client, &format!("{server_address}{}", track.content_url), &token, &format!("{item_id}_{idx}")).await?;
                if tracks.len() > 1 {
                    partial.tracks.retain(|t| t.content_url != track.content_url);
                    partial.tracks.push(FinishedTrack { content_url: track.content_url.clone(), path: path.clone(), bytes });
                    partial.write(&partial_path);
                }
                (path, bytes)
            }
        };
        total_bytes += bytes;

        downloaded_tracks.push(DownloadedTrack {
            local_path: path.to_string_lossy().into_owned(),
            duration: track.duration,
            start_offset: track.start_offset,
        });
    }

    // Legacy `file_path` column - kept pointing at track 0's local file so any other
    // code still reading it directly degrades gracefully; `tracks` is authoritative.
    let file_path = downloaded_tracks.first().map(|t| t.local_path.clone()).unwrap_or_default();
    let tracks_json = serde_json::to_string(&downloaded_tracks).unwrap_or_default();

    insert_download(&username, &item_id, &file_path, duration, &title, &author, "book", &tracks_json, chapters_json, is_auto)?;
    let _ = std::fs::remove_file(&partial_path);
    info!("[download_book] downloaded {item_id} ({} file(s), {total_bytes} bytes)", downloaded_tracks.len());

    Ok(())
}

/// Downloads a podcast episode's audio file for offline playback, if not already
/// downloaded - same approach as `download_book`, but a podcast episode's play-session
/// endpoint needs both the parent podcast's id and the episode's own id (see
/// `post_start_playback_session_pod`), and it's the episode id that's used as the
/// dedupe/storage key (`item_id` below) - it's the one that's actually unique per row.
pub async fn download_episode(token: String, podcast_id: String, episode_id: String, title: String, podcast_title: String, username: String, server_address: String, is_auto: bool) -> Result<()> {
    if is_downloaded(&username, &episode_id) {
        return Ok(());
    }
    let Some(_in_flight) = InFlight::acquire(&username, &episode_id) else {
        return Ok(());
    };

    let info_item = post_start_playback_session_pod(DOWNLOAD_MEDIA_PLAYER, Some(&token), &podcast_id, &episode_id, server_address.clone()).await?;
    // info_item: [current_time, content_url, duration, id_session, podcast_title, episode_title, author]
    let content_url = &info_item[1];
    let duration = &info_item[2];
    let id_session = &info_item[3];

    if let Err(e) = close_session_without_send_prg_data(Some(&token), id_session, server_address.clone()).await {
        error!("[download_episode] failed to close transient session for {episode_id}: {e}");
    }

    let client = download_client();
    let (path, bytes) = fetch_audio(&client, &format!("{server_address}{content_url}"), &token, &episode_id).await?;

    insert_download(&username, &episode_id, &path.to_string_lossy(), duration, &title, &podcast_title, "podcast", "", "", is_auto)?;
    info!("[download_episode] downloaded {episode_id} ({bytes} bytes) to {path:?}");

    Ok(())
}

/// Removes a book's or episode's local download and its db row, if any.
pub fn remove_download(username: &str, item_id: &str) -> Result<()> {
    if let Some(downloaded) = get_download(username, item_id) {
        // Remove every track's file; `file_path` too, which is all a podcast episode has.
        let _ = std::fs::remove_file(&downloaded.file_path);
        for track in &downloaded.tracks {
            let _ = std::fs::remove_file(&track.local_path);
        }
    }
    delete_download(username, item_id)?;
    Ok(())
}

/// One row of Settings > Downloads.
#[derive(Debug, Clone, PartialEq)]
pub struct DownloadEntry {
    pub id_item: String,
    pub title: String,
    // A book's author, or an episode's podcast.
    pub by: String,
    pub is_book: bool,
    pub is_auto: bool,
    pub bytes: u64,
    pub files: usize,
    pub missing_files: usize,
}

fn entry_on_disk(row: DownloadRow) -> DownloadEntry {
    let mut paths: Vec<String> = row.item.tracks.into_iter().map(|t| t.local_path).collect();
    if !row.item.file_path.is_empty() && !paths.contains(&row.item.file_path) {
        paths.push(row.item.file_path);
    }
    let sizes: Vec<Option<u64>> = paths.iter().map(|p| std::fs::metadata(p).ok().map(|m| m.len())).collect();
    DownloadEntry {
        id_item: row.id_item,
        title: row.item.title,
        by: row.item.author,
        is_book: row.kind != "podcast",
        is_auto: row.is_auto,
        bytes: sizes.iter().flatten().sum(),
        files: paths.len(),
        missing_files: sizes.iter().filter(|s| s.is_none()).count(),
    }
}

/// Every download a user has, with its size on disk - for Settings > Downloads.
pub fn list_downloads_on_disk(username: &str) -> Vec<DownloadEntry> {
    match list_downloads(username) {
        Ok(rows) => rows.into_iter().map(entry_on_disk).collect(),
        Err(e) => {
            error!("[list_downloads_on_disk] {e}");
            Vec::new()
        }
    }
}

/// Auto Download for books: downloads the `count` most recent Continue Listening books (already in
/// order), one at a time, and prunes its own downloads that fell out of that window.
pub fn sync_auto_downloads(username: String, token: String, server_address: String, ids: Vec<String>, titles: Vec<String>, authors: Vec<String>, count: usize) {
    submit(&BOOK_SYNC, BookSync { username, token, server_address, ids, titles, authors, count }, sync_books);
}

async fn sync_books(request: BookSync) {
    let BookSync { username, token, server_address, ids, titles, authors, count } = request;
    remove_stale_partials();
    let ids: Vec<String> = ids.into_iter().take(count).collect();

    if let Ok(existing) = list_auto_downloaded_ids(&username, "book") {
        for stale_id in existing.into_iter().filter(|id| !ids.contains(id)) {
            if let Err(e) = remove_download(&username, &stale_id) {
                error!("[sync_auto_downloads] failed to prune {stale_id}: {e}");
            }
        }
    }

    for (i, id) in ids.iter().enumerate() {
        if is_downloaded(&username, id) || recently_failed(&username, id) {
            continue;
        }
        let title = titles.get(i).cloned().unwrap_or_default();
        let author = authors.get(i).cloned().unwrap_or_default();
        run_auto("sync_auto_downloads", &username, id, download_book(token.clone(), id.clone(), title, author, username.clone(), server_address.clone(), true)).await;
    }
}

/// Auto Download for podcasts: every episode in New & Unfinished (already bounded), pruning its own
/// downloads of episodes that left it. The arrays are parallel (same index = same episode).
pub fn sync_auto_downloads_podcasts(username: String, token: String, server_address: String, podcast_ids: Vec<String>, episode_ids: Vec<String>, titles: Vec<String>, podcast_titles: Vec<String>) {
    submit(&PODCAST_SYNC, PodcastSync { username, token, server_address, podcast_ids, episode_ids, titles, podcast_titles }, sync_podcasts);
}

async fn sync_podcasts(request: PodcastSync) {
    let PodcastSync { username, token, server_address, podcast_ids, episode_ids, titles, podcast_titles } = request;
    remove_stale_partials();

    if let Ok(existing) = list_auto_downloaded_ids(&username, "podcast") {
        for stale_id in existing.into_iter().filter(|id| !episode_ids.contains(id)) {
            if let Err(e) = remove_download(&username, &stale_id) {
                error!("[sync_auto_downloads_podcasts] failed to prune {stale_id}: {e}");
            }
        }
    }

    for (i, episode_id) in episode_ids.iter().enumerate() {
        if is_downloaded(&username, episode_id) || recently_failed(&username, episode_id) {
            continue;
        }
        let Some(podcast_id) = podcast_ids.get(i).cloned() else { continue };
        let title = titles.get(i).cloned().unwrap_or_default();
        let podcast_title = podcast_titles.get(i).cloned().unwrap_or_default();
        run_auto("sync_auto_downloads_podcasts", &username, episode_id, download_episode(token.clone(), podcast_id, episode_id.clone(), title, podcast_title, username.clone(), server_address.clone(), true)).await;
    }
}

struct BookSync {
    username: String,
    token: String,
    server_address: String,
    ids: Vec<String>,
    titles: Vec<String>,
    authors: Vec<String>,
    count: usize,
}

struct PodcastSync {
    username: String,
    token: String,
    server_address: String,
    podcast_ids: Vec<String>,
    episode_ids: Vec<String>,
    titles: Vec<String>,
    podcast_titles: Vec<String>,
}

struct SyncSlot<T> {
    pending: Option<T>,
    running: bool,
}

static BOOK_SYNC: Mutex<SyncSlot<BookSync>> = Mutex::new(SyncSlot { pending: None, running: false });
static PODCAST_SYNC: Mutex<SyncSlot<PodcastSync>> = Mutex::new(SyncSlot { pending: None, running: false });

// Frees the slot if the worker dies mid-pass, so a panic can't stop auto-download for good.
struct Worker<T: 'static> {
    slot: &'static Mutex<SyncSlot<T>>,
    finished: bool,
}

impl<T> Drop for Worker<T> {
    fn drop(&mut self) {
        if !self.finished {
            lock(self.slot).running = false;
        }
    }
}

// One worker per slot, always working off the newest request: a request that arrives
// mid-pass replaces any older waiting one and runs once the pass ends, instead of
// starting a second overlapping pass that downloads the same files again.
fn submit<T, F, Fut>(slot: &'static Mutex<SyncSlot<T>>, request: T, pass: F)
where
    T: Send + 'static,
    F: Fn(T) -> Fut + Send + 'static,
    Fut: Future<Output = ()> + Send,
{
    {
        let mut state = lock(slot);
        state.pending = Some(request);
        if state.running {
            return;
        }
        state.running = true;
    }
    tokio::spawn(async move {
        let mut worker = Worker { slot, finished: false };
        loop {
            let next = {
                let mut state = lock(slot);
                let next = state.pending.take();
                if next.is_none() {
                    state.running = false;
                    worker.finished = true;
                }
                next
            };
            let Some(request) = next else { return };
            pass(request).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(file_path: &str, tracks: Vec<&str>) -> DownloadRow {
        DownloadRow {
            id_item: "id".into(),
            kind: "book".into(),
            is_auto: false,
            item: crate::db::database_struct::DownloadedItem {
                file_path: file_path.into(),
                duration: "1".into(),
                title: "T".into(),
                author: "A".into(),
                tracks: tracks.into_iter().map(|p| DownloadedTrack { local_path: p.into(), duration: 1.0, start_offset: 0.0 }).collect(),
                chapters: String::new(),
            },
        }
    }

    #[test]
    fn a_download_entry_adds_up_its_files_and_counts_missing_ones() {
        let dir = std::env::temp_dir().join(format!("absotui-dl-entry-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("a.mp3");
        let b = dir.join("b.mp3");
        std::fs::write(&a, vec![0u8; 300]).unwrap();
        std::fs::write(&b, vec![0u8; 200]).unwrap();
        let (a, b) = (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned());
        let missing = dir.join("gone.mp3").to_string_lossy().into_owned();

        let entry = entry_on_disk(row(&a, vec![&a, &b, &missing]));
        assert_eq!((entry.bytes, entry.files, entry.missing_files), (500, 3, 1));

        let legacy = entry_on_disk(row(&a, vec![]));
        assert_eq!((legacy.bytes, legacy.files, legacy.missing_files), (300, 1, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_finished_track_recorded_before_the_move_is_found_in_todays_folder() {
        let track = |path: &str| FinishedTrack { content_url: String::new(), path: PathBuf::from(path), bytes: 1 };
        let old = track("/home/u/.config/absotui/downloads/li_1_0.mp3");
        assert_eq!(old.local_path(), Some(downloads_dir().join("li_1_0.mp3")));
        assert_eq!(track("../../../etc/passwd").local_path(), Some(downloads_dir().join("passwd")));
        assert_eq!(track("/").local_path(), None);
    }

    #[test]
    fn legitimate_uuid_style_id_is_unchanged() {
        let id = "a1b2c3d4-e5f6-4789-a0bc-def012345678";
        assert_eq!(download_audio_path(id, "m4b").file_name().unwrap().to_str().unwrap(), format!("{id}.m4b"));
    }

    #[test]
    fn path_traversal_id_cannot_escape_downloads_dir() {
        let malicious = "../../../../home/user/.ssh/authorized_keys";
        let path = download_audio_path(malicious, "m4b");
        assert!(path.starts_with(downloads_dir()));
        assert_eq!(path.parent().unwrap(), downloads_dir());
    }

    #[test]
    fn absolute_path_id_cannot_escape_downloads_dir() {
        let malicious = "/home/user/.ssh/authorized_keys";
        let path = download_audio_path(malicious, "m4b");
        assert!(path.starts_with(downloads_dir()));
        assert_eq!(path.parent().unwrap(), downloads_dir());
    }

    #[test]
    fn malicious_ext_cannot_introduce_a_path_separator() {
        let path = download_audio_path("real-id", "../../../etc/passwd");
        assert!(path.starts_with(downloads_dir()));
        assert_eq!(path.parent().unwrap(), downloads_dir());
    }

    #[test]
    fn content_range_start_reads_the_first_byte_offset() {
        assert_eq!(parse_content_range_start("bytes 100-199/1000"), Some(100));
        assert_eq!(parse_content_range_start("bytes */1000"), None);
        assert_eq!(parse_content_range_start("items 1-2/3"), None);
    }

    #[test]
    fn same_item_cannot_be_downloaded_twice_at_once() {
        let first = InFlight::acquire("test-inflight-user", "item-a").expect("first acquire");
        assert!(InFlight::acquire("test-inflight-user", "item-a").is_none());
        assert!(InFlight::acquire("test-inflight-user", "item-b").is_some());
        drop(first);
        assert!(InFlight::acquire("test-inflight-user", "item-a").is_some());
    }

    #[test]
    fn failed_item_is_skipped_until_the_cooldown_passes() {
        lock(&FAILED).insert(item_key("test-failed-user", "fresh"), Instant::now());
        lock(&FAILED).insert(item_key("test-failed-user", "old"), Instant::now() - RETRY_AFTER - Duration::from_secs(1));
        assert!(recently_failed("test-failed-user", "fresh"));
        assert!(!recently_failed("test-failed-user", "old"));
        assert!(!recently_failed("test-failed-user", "never-tried"));
    }

    static TEST_SYNC: Mutex<SyncSlot<u32>> = Mutex::new(SyncSlot { pending: None, running: false });

    #[tokio::test]
    async fn requests_during_a_pass_collapse_into_one_follow_up() {
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        let pass = move |n: u32| {
            let log = log.clone();
            async move {
                tokio::time::sleep(Duration::from_millis(80)).await;
                lock(&log).push(n);
            }
        };

        submit(&TEST_SYNC, 1, pass.clone());
        tokio::time::sleep(Duration::from_millis(20)).await;
        submit(&TEST_SYNC, 2, pass.clone());
        submit(&TEST_SYNC, 3, pass);
        tokio::time::sleep(Duration::from_millis(400)).await;

        assert_eq!(*lock(&seen), vec![1, 3]);
        assert!(!lock(&TEST_SYNC).running);
    }
}
