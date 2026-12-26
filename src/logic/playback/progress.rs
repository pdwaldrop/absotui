use crate::api::library_items::play_lib_item_or_pod::{post_start_playback_session_book, post_start_playback_session_pod};
use crate::api::me::get_media_progress::{get_progress, remember_position, Root as ServerProgress};
use crate::api::me::update_media_progress::send_progress;
use crate::api::server::refresh_token::server_now_ms;
use crate::api::sessions::close_open_session::close_session;
use crate::api::sessions::sync_open_session::{sync_session, SendError};
use crate::db::crud::{delete_saved_progress, list_saved_progress, save_progress, update_current_time, update_elapsed_time, update_session_id, update_synced_position, SavedProgress};
use crate::utils::pop_up_message::pop_message;
use log::{info, warn};
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::{timeout, Instant};

const SYNC_EVERY: Duration = Duration::from_secs(10);
// After a pause or a jump. Not at once, so a run of jumps sends one position.
const SYNC_SOON: Duration = Duration::from_secs(2);
const MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
const SYNC_TIMEOUT: Duration = Duration::from_secs(25);
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(5);
const LAST_SYNC_WAIT: Duration = Duration::from_secs(4);
const FAILURES_BEFORE_MESSAGE: u32 = 2;

// Positions closer than this are the same place (they're sent as whole seconds).
const SAME_POSITION: f64 = 1.5;
// The clock offset to the server is only known to the second.
const CLOCK_TOLERANCE_MS: i64 = 5000;

/// The account playback runs under. The playback task keeps its own token fresh.
pub struct Connection {
    pub token: String,
    pub refresh_token: String,
    pub server_address: String,
    pub username: String,
}

fn is_same(a: f64, b: f64) -> bool {
    (a - b).abs() <= SAME_POSITION
}

/// Whether another device has moved this item since `saved` was current.
fn has_moved_elsewhere(saved: &SavedProgress, server: &ServerProgress) -> bool {
    if is_same(server.current_time, f64::from(saved.position)) && !server.is_finished {
        return false;
    }
    if !server.is_finished && saved.synced_position.is_some_and(|p| is_same(p, server.current_time)) {
        return false;
    }
    // The server had this very position, so whoever changed it since came later.
    if saved.synced_position.is_some_and(|p| is_same(p, f64::from(saved.position))) {
        return true;
    }
    server.last_update.unwrap_or(0) > saved.changed_at + CLOCK_TOLERANCE_MS
}

fn should_send(saved: &SavedProgress, server: Option<&ServerProgress>) -> bool {
    let Some(server) = server else { return true };
    if saved.only_if_ahead && !saved.is_finished && (server.is_finished || server.current_time > f64::from(saved.position)) {
        return false;
    }
    !has_moved_elsewhere(saved, server)
}

/// Sends one saved position unless another device has moved on since, then forgets it. It's kept if the
/// server can't be reached.
async fn send_saved(saved: &SavedProgress, token: &str, username: &str, server_address: &str) -> Result<(), String> {
    let id = if saved.id_episode.is_empty() { &saved.id_item } else { &saved.id_episode };
    let server = timeout(LOOKUP_TIMEOUT, get_progress(token, &saved.id_item, &saved.id_episode, server_address)).await
        .map_err(|_| "no answer from the server".to_string())?
        .map_err(|e| e.to_string())?;
    if should_send(saved, server.as_ref()) {
        match send_progress(token, saved, server.is_none(), server_address).await {
            Ok(()) => {
                info!("[progress] Sent the saved position of {id}: {}s", saved.position);
                remember_position(id, if saved.is_finished { 0.0 } else { f64::from(saved.position) });
            }
            Err(SendError::NotFound) => warn!("[progress] {id} is no longer on the server, dropping its saved position"),
            Err(e) => return Err(e.to_string()),
        }
    } else {
        info!("[progress] The server has a newer position for {id}, dropping the saved {}s", saved.position);
    }
    let _ = delete_saved_progress(username, saved);
    Ok(())
}

/// Sends every position saved while the server was away (or by a run that crashed).
pub async fn send_all_saved(token: &str, username: &str, server_address: &str) {
    for saved in list_saved_progress(username) {
        if let Err(e) = send_saved(&saved, token, username, server_address).await {
            warn!("[progress] Couldn't send the saved position of {}: {e}", saved.id_item);
            return;
        }
    }
}

struct SyncJob {
    token: String,
    server_address: String,
    id_item: String,
    id_episode: String,
    media_player: String,
    session_id: Option<String>,
    position: u32,
    listened: u32,
    only_if_ahead: bool,
}

struct SyncResult {
    position: u32,
    listened: u32,
    // The session in use afterwards: a new one if the server had lost the old one.
    session_id: Option<String>,
    error: Option<String>,
}

impl SyncJob {
    async fn run(self) -> SyncResult {
        let (position, listened) = (self.position, self.listened);
        let session_before = self.session_id.clone();
        timeout(SYNC_TIMEOUT, self.sync()).await.unwrap_or_else(|_| SyncResult {
            position, listened, session_id: session_before, error: Some("no answer from the server".to_string()),
        })
    }

    async fn sync(self) -> SyncResult {
        let result = |session_id, error| SyncResult { position: self.position, listened: self.listened, session_id, error };
        if let Some(id) = &self.session_id {
            match self.send(id).await {
                Ok(()) => return result(Some(id.clone()), None),
                Err(SendError::NotFound) => info!("[progress] The server no longer has session {id}, starting a new one"),
                Err(e) => return result(Some(id.clone()), Some(e.to_string())),
            }
        }
        if self.only_if_ahead {
            match get_progress(&self.token, &self.id_item, &self.id_episode, &self.server_address).await {
                Ok(Some(server)) if server.is_finished || server.current_time > f64::from(self.position) => {
                    return result(None, Some(format!("it's already further along there ({}s)", server.current_time)));
                }
                Ok(_) => {}
                Err(e) => return result(None, Some(e.to_string())),
            }
        }
        let started = if self.id_episode.is_empty() {
            post_start_playback_session_book(&self.media_player, Some(&self.token), &self.id_item, self.server_address.clone()).await
        } else {
            post_start_playback_session_pod(&self.media_player, Some(&self.token), &self.id_item, &self.id_episode, self.server_address.clone()).await
        };
        match started {
            Ok(info) if !info[3].is_empty() => {
                let error = self.send(&info[3]).await.err().map(|e| e.to_string());
                result(Some(info[3].clone()), error)
            }
            Ok(_) => result(None, Some("the server didn't start a session".to_string())),
            Err(e) => result(None, Some(e.to_string())),
        }
    }

    async fn send(&self, session_id: &str) -> Result<(), SendError> {
        sync_session(&self.token, session_id, self.position, self.listened, &self.server_address).await
    }
}

/// Where playback is and how much of it the server knows. Syncs run in the background, so a slow
/// server never holds up a jump or the player bar.
pub struct ProgressTracker {
    id_item: String,
    id_episode: String,
    duration: f64,
    media_player: String,
    pub session_id: Option<String>,
    // Key of the `listening_session` row; the server's session id once there is one.
    pub row_id: String,
    position: Option<u32>,
    changed_at: i64,
    synced_position: Option<f64>,
    only_if_ahead: bool,
    // Real seconds listened: not yet on the server, and not yet on the player bar.
    listened_unsent: f64,
    listened_unshown: f64,
    in_flight: Option<JoinHandle<SyncResult>>,
    last_attempt: Instant,
    is_urgent: bool,
    failures: u32,
}

impl ProgressTracker {
    pub fn new(id_item: &str, id_episode: &str, duration: f64, media_player: String, row_id: String, session_id: Option<String>, synced_position: Option<f64>) -> Self {
        Self {
            id_item: id_item.to_string(),
            id_episode: id_episode.to_string(),
            duration,
            media_player,
            only_if_ahead: synced_position.is_none(),
            session_id,
            row_id,
            position: None,
            changed_at: 0,
            synced_position,
            listened_unsent: 0.0,
            listened_unshown: 0.0,
            in_flight: None,
            last_attempt: Instant::now(),
            is_urgent: false,
            failures: 0,
        }
    }

    /// `None` until the player reports one (or a jump sets it), so a player that never got going
    /// doesn't send a position.
    pub fn position(&self) -> Option<u32> {
        self.position
    }

    pub fn set_position(&mut self, position: u32) {
        if self.position == Some(position) {
            return;
        }
        self.position = Some(position);
        self.changed_at = server_now_ms();
        let _ = update_current_time(position, self.changed_at, &self.row_id);
    }

    pub fn add_listened(&mut self, seconds: f64) {
        self.listened_unsent += seconds;
        self.listened_unshown += seconds;
    }

    pub fn sync_soon(&mut self) {
        self.is_urgent = true;
    }

    pub fn is_in_touch(&self) -> bool {
        self.failures == 0 && self.session_id.is_some()
    }

    // Nothing to send while the position is the one the server was given last: sending it again would
    // undo progress made on another device in the meantime.
    fn has_unsent(&self) -> bool {
        self.position.is_some_and(|p| self.synced_position != Some(f64::from(p)))
    }

    fn retry_delay(&self) -> Duration {
        (SYNC_EVERY * self.failures.saturating_add(1)).min(MAX_RETRY_DELAY)
    }

    fn is_sync_due(&self) -> bool {
        if self.in_flight.is_some() || !self.has_unsent() {
            return false;
        }
        let wait = if self.is_urgent && self.failures == 0 { SYNC_SOON } else { self.retry_delay() };
        self.last_attempt.elapsed() >= wait
    }

    fn job(&self, connection: &Connection, position: u32) -> SyncJob {
        SyncJob {
            token: connection.token.clone(),
            server_address: connection.server_address.clone(),
            id_item: self.id_item.clone(),
            id_episode: self.id_episode.clone(),
            media_player: self.media_player.clone(),
            session_id: self.session_id.clone(),
            position,
            listened: self.listened_unsent as u32,
            only_if_ahead: self.only_if_ahead,
        }
    }

    /// Called on every turn of the playback loop: takes in a finished sync and starts the next one when due.
    pub async fn tick(&mut self, connection: &Connection) {
        if self.in_flight.as_ref().is_some_and(JoinHandle::is_finished)
            && let Some(handle) = self.in_flight.take() {
                self.take_in(handle.await.ok());
        }
        if self.is_sync_due() && let Some(position) = self.position {
            self.show_listened();
            self.last_attempt = Instant::now();
            self.is_urgent = false;
            self.in_flight = Some(tokio::spawn(self.job(connection, position).run()));
        }
    }

    /// Syncs and waits for the answer; `true` if the server has the position (and a live session) now.
    pub async fn sync_now(&mut self, connection: &Connection, position: u32) -> bool {
        if let Some(handle) = self.in_flight.take() {
            self.take_in(handle.await.ok());
        }
        self.last_attempt = Instant::now();
        let result = self.job(connection, position).run().await;
        self.take_in(Some(result));
        self.is_in_touch()
    }

    fn show_listened(&mut self) {
        let seconds = self.listened_unshown as u32;
        self.listened_unshown -= f64::from(seconds);
        let _ = update_elapsed_time(seconds, &self.row_id);
    }

    fn take_in(&mut self, result: Option<SyncResult>) {
        let Some(result) = result else {
            self.failures += 1;
            return;
        };
        if let Some(new_id) = &result.session_id && self.row_id != *new_id {
            let _ = update_session_id(&self.row_id, new_id);
            self.row_id.clone_from(new_id);
        }
        self.session_id = result.session_id;
        match result.error {
            None => {
                if self.failures > 0 {
                    info!("[progress] Position sent to the server again after {} failed tries", self.failures);
                }
                self.failures = 0;
                self.only_if_ahead = false;
                self.listened_unsent -= f64::from(result.listened);
                self.set_synced(f64::from(result.position));
            }
            Some(e) => {
                self.failures += 1;
                warn!("[progress] Couldn't send the position to the server: {e}");
                if self.failures == FAILURES_BEFORE_MESSAGE && !self.only_if_ahead {
                    pop_message(3, "Can't reach the server. Your position is kept and sent later.");
                }
            }
        }
    }

    fn set_synced(&mut self, position: f64) {
        self.synced_position = Some(position);
        let _ = update_synced_position(self.synced_position, &self.row_id);
        remember_position(if self.id_episode.is_empty() { &self.id_item } else { &self.id_episode }, position);
    }

    fn saved(&self, position: u32, is_finished: bool) -> SavedProgress {
        SavedProgress {
            id_item: self.id_item.clone(),
            id_episode: self.id_episode.clone(),
            position,
            duration: self.duration,
            is_finished,
            changed_at: if is_finished { server_now_ms() } else { self.changed_at },
            synced_position: self.synced_position,
            only_if_ahead: self.only_if_ahead,
        }
    }

    /// Where another device has moved this item to since the last sync, if it has.
    pub async fn position_elsewhere(&mut self, connection: &Connection) -> Option<u32> {
        let saved = self.saved(self.position?, false);
        let server = timeout(LOOKUP_TIMEOUT, get_progress(&connection.token, &self.id_item, &self.id_episode, &connection.server_address))
            .await.ok()?.ok()??;
        if server.is_finished || !has_moved_elsewhere(&saved, &server) {
            return None;
        }
        self.set_synced(server.current_time);
        Some(server.current_time.round() as u32)
    }

    /// Ends the item: closes the session with what's left to send. The position is written down first and
    /// only forgotten once the server has it, so quitting or losing the connection now loses nothing.
    pub async fn finish(&mut self, connection: &Connection, finished_at: Option<u32>) {
        let final_state = match (finished_at, self.position) {
            (Some(end), _) => Some(self.saved(end, true)),
            (None, Some(position)) if self.has_unsent() => Some(self.saved(position, false)),
            _ => None,
        };
        if let Some(saved) = &final_state {
            let _ = save_progress(&connection.username, saved);
        }

        if let Some(mut handle) = self.in_flight.take() {
            match timeout(LAST_SYNC_WAIT, &mut handle).await {
                Ok(result) => self.take_in(result.ok()),
                Err(_) => {
                    handle.abort();
                    self.failures += 1;
                }
            }
        }

        // Out of touch for a while, another device may have moved on: only send_saved checks for that.
        let last_sync = (self.failures == 0)
            .then_some(self.position)
            .flatten()
            .filter(|_| self.has_unsent())
            .map(|position| (position, self.listened_unsent as u32));
        let mut is_sent = !self.has_unsent();
        if let Some(id) = &self.session_id {
            match close_session(&connection.token, id, last_sync, &connection.server_address).await {
                Ok(()) => if let Some((position, _)) = last_sync {
                    self.set_synced(f64::from(position));
                    is_sent = true;
                },
                Err(e) => warn!("[progress] Couldn't close the listening session: {e}"),
            }
        }
        if let Some(mut saved) = final_state {
            if is_sent && !saved.is_finished {
                let _ = delete_saved_progress(&connection.username, &saved);
                return;
            }
            saved.synced_position = self.synced_position;
            if let Err(e) = send_saved(&saved, &connection.token, &connection.username, &connection.server_address).await {
                warn!("[progress] Kept the position of {} for later: {e}", self.id_item);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(position: u32, changed_at: i64, synced_position: Option<f64>) -> SavedProgress {
        SavedProgress {
            id_item: "b".into(), id_episode: String::new(), position, duration: 3600.0, is_finished: false,
            changed_at, synced_position, only_if_ahead: false,
        }
    }

    fn server(current_time: f64, last_update: i64, is_finished: bool) -> ServerProgress {
        ServerProgress { current_time, last_update: Some(last_update), is_finished, ..ServerProgress::default() }
    }

    #[test]
    fn a_position_the_server_never_had_is_sent() {
        assert!(should_send(&saved(100, 0, None), None));
        assert!(should_send(&saved(400, 1000, Some(300.0)), Some(&server(300.0, 900_000, false))));
    }

    #[test]
    fn the_device_listened_to_last_wins() {
        let ours = saved(350, 100_000, Some(343.0));
        assert!(!should_send(&ours, Some(&server(1500.0, 200_000, false))));
        assert!(should_send(&ours, Some(&server(1500.0, 50_000, false))));
    }

    #[test]
    fn a_change_after_our_last_sync_counts_however_recent() {
        assert!(has_moved_elsewhere(&saved(350, 100_000, Some(350.0)), &server(1500.0, 101_000, false)));
        assert!(!has_moved_elsewhere(&saved(350, 100_000, Some(350.0)), &server(350.0, 101_000, false)));
    }

    #[test]
    fn a_book_finished_elsewhere_stays_finished() {
        assert!(!should_send(&saved(350, 100_000, Some(350.0)), Some(&server(350.0, 200_000, true))));
    }

    #[test]
    fn starting_blind_never_moves_the_server_back() {
        let mut ours = saved(30, 900_000, None);
        ours.only_if_ahead = true;
        assert!(!should_send(&ours, Some(&server(1500.0, 100_000, false))));
        assert!(should_send(&ours, Some(&server(10.0, 100_000, false))));
        assert!(should_send(&ours, None));
    }

    fn tracker() -> ProgressTracker {
        ProgressTracker::new("b", "", 3600.0, String::new(), String::new(), Some("s".into()), Some(300.0))
    }

    #[test]
    fn a_synced_position_is_not_sent_again() {
        let mut t = tracker();
        assert!(!t.has_unsent());
        t.position = Some(300);
        assert!(!t.has_unsent());
        t.position = Some(301);
        assert!(t.has_unsent());
    }

    #[test]
    fn a_pause_or_jump_syncs_early_and_failures_back_off() {
        let mut t = tracker();
        t.position = Some(310);
        t.last_attempt = Instant::now() - Duration::from_secs(3);
        assert!(!t.is_sync_due());
        t.sync_soon();
        assert!(t.is_sync_due());
        t.failures = 2;
        assert!(!t.is_sync_due());
        t.last_attempt = Instant::now() - Duration::from_secs(31);
        assert!(t.is_sync_due());
        t.failures = 100;
        assert_eq!(t.retry_delay(), MAX_RETRY_DELAY);
    }
}
