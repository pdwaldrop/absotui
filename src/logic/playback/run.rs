use crate::api::library_items::play_lib_item_or_pod::AudioTrack;
use crate::api::me::get_media_progress::known_position;
use crate::api::server::refresh_token::{maybe_refresh_token, server_now_ms, RefreshOutcome};
use crate::db::crud::{delete_user, get_listening_session, insert_listening_session, list_saved_progress, take_pending_seek, update_is_finished, update_is_playback, update_is_vlc_running, update_login_err, update_only_if_ahead, update_synced_position, PendingSeek};
use crate::db::database_struct::DownloadedItem;
use crate::logic::playback::progress::{Connection, ProgressTracker};
use crate::player::backend::Player;
use crate::player::session::{PlaybackStatus, PlayerSession, Track, TrackSource};
use crate::player::integrated::player_info::format_time;
use crate::utils::pop_up_message::{clear_message, pop_message, pop_progress, PLAYBACK_START_FAILED};
use log::{info, warn};
use std::time::Duration;
use tokio::time::{sleep, Instant};

// A stream that stops with more than this left didn't reach the end, it broke off.
const END_TOLERANCE: u32 = 15;
const RECONNECT_WAITS: [u64; 7] = [0, 2, 4, 8, 15, 15, 15];
// How long a jump may take to show in the player's position before it's sent once more.
const JUMP_TIMEOUT: Duration = Duration::from_secs(3);
// The position stands still between polls at slow speeds too, so without the paused flag it takes a few.
const STILL_POLLS_WHEN_PAUSED: u32 = 5;
// A turn of the playback loop takes about a second; much longer and the computer was asleep.
const SLEEP_GAP_MS: i64 = 30_000;

pub struct PlayTrack {
    pub start_offset: f64,
    pub duration: f64,
    /// Index in the server session's track list, for the stream address.
    pub stream_index: i64,
    pub local_path: Option<String>,
}

pub struct PlaybackItem {
    pub id_item: String,
    /// Empty for a book.
    pub id_episode: String,
    /// 0 if unknown.
    pub duration: u32,
    pub tracks: Vec<PlayTrack>,
    pub chapters: String,
    /// On the player bar.
    pub title: String,
    pub author: String,
    /// Passed to the player.
    pub media_title: String,
    pub media_subtitle: String,
    pub media_author: String,
}

pub struct Start {
    pub position: u32,
    /// `None` when the server can't be reached.
    pub session_id: Option<String>,
    /// What the server had, if known.
    pub server_position: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// Reached the end.
    Finished,
    /// Marked finished with the F key while playing.
    MarkedFinished,
    Stopped,
}

impl PlaybackItem {
    /// `info` is what the play endpoints return for a book (`post_start_playback_session_book`).
    pub fn online_book(id: &str, info: &[String], downloaded: Option<&DownloadedItem>) -> Self {
        let tracks: Vec<AudioTrack> = serde_json::from_str(&info[8]).unwrap_or_default();
        let duration = info[2].parse().unwrap_or(0);
        let local_path = |i: usize| downloaded.and_then(|d| d.tracks.get(i)).map(|t| t.local_path.clone());
        let mut tracks: Vec<PlayTrack> = tracks.iter().enumerate().map(|(i, t)| PlayTrack {
            start_offset: t.start_offset,
            duration: t.duration,
            stream_index: t.index,
            local_path: local_path(i),
        }).collect();
        if tracks.is_empty() {
            tracks.push(PlayTrack { start_offset: 0.0, duration: f64::from(duration), stream_index: 0, local_path: local_path(0) });
        }
        Self {
            id_item: id.to_string(),
            id_episode: String::new(),
            duration,
            tracks,
            chapters: info[7].clone(),
            title: info[4].clone(),
            author: info[6].clone(),
            media_title: info[4].clone(),
            media_subtitle: info[5].clone(),
            media_author: info[6].clone(),
        }
    }

    pub fn online_episode(id_podcast: &str, id_episode: &str, info: &[String], downloaded: Option<&DownloadedItem>) -> Self {
        let duration = info[2].parse().unwrap_or(0);
        Self {
            id_item: id_podcast.to_string(),
            id_episode: id_episode.to_string(),
            duration,
            tracks: vec![PlayTrack {
                start_offset: 0.0,
                duration: f64::from(duration),
                stream_index: info[7].parse().unwrap_or(0),
                local_path: downloaded.map(|d| d.file_path.clone()),
            }],
            chapters: String::new(),
            // "Episode | Podcast": info[5] is the episode's title, info[4] the podcast's.
            title: format!("{} | {}", info[5], info[4]),
            author: String::new(),
            media_title: info[4].clone(),
            media_subtitle: info[5].clone(),
            media_author: info[6].clone(),
        }
    }

    /// A download played without the server. `id_episode` is empty for a book.
    pub fn offline(id_item: &str, id_episode: &str, downloaded: &DownloadedItem) -> Self {
        let duration = downloaded.duration.parse::<f64>().unwrap_or(0.0) as u32;
        let mut tracks: Vec<PlayTrack> = downloaded.tracks.iter().enumerate().map(|(i, t)| PlayTrack {
            start_offset: t.start_offset,
            duration: t.duration,
            stream_index: i as i64,
            local_path: Some(t.local_path.clone()),
        }).collect();
        if tracks.is_empty() || !id_episode.is_empty() {
            tracks = vec![PlayTrack { start_offset: 0.0, duration: f64::from(duration), stream_index: 0, local_path: Some(downloaded.file_path.clone()) }];
        }
        Self {
            id_item: id_item.to_string(),
            id_episode: id_episode.to_string(),
            duration,
            tracks,
            chapters: if id_episode.is_empty() { downloaded.chapters.clone() } else { String::new() },
            title: downloaded.title.clone(),
            author: if id_episode.is_empty() { downloaded.author.clone() } else { String::new() },
            media_title: downloaded.title.clone(),
            media_subtitle: downloaded.title.clone(),
            media_author: if id_episode.is_empty() { downloaded.author.clone() } else { String::new() },
        }
    }

    // The track `position` falls in, or the last one.
    fn track_at(&self, position: u32) -> usize {
        self.tracks.iter()
            .position(|t| f64::from(position) < t.start_offset + t.duration)
            .unwrap_or(self.tracks.len() - 1)
    }

    fn track_start(&self, index: usize) -> u32 {
        self.tracks[index].start_offset.round() as u32
    }

    fn track_end(&self, index: usize) -> u32 {
        (self.tracks[index].start_offset + self.tracks[index].duration) as u32
    }

    fn clamp(&self, position: u32) -> u32 {
        if self.duration > 0 { position.min(self.duration) } else { position }
    }
}

/// Where a download starts when the server can't say: the last position saved or seen on this computer.
pub fn offline_start(username: &str, id_item: &str, id_episode: &str) -> Start {
    let id = if id_episode.is_empty() { id_item } else { id_episode };
    if let Some(saved) = list_saved_progress(username).into_iter().find(|s| s.id_item == id_item && s.id_episode == id_episode) {
        return Start {
            position: if saved.is_finished { 0 } else { saved.position },
            session_id: None,
            server_position: if saved.only_if_ahead { None } else { saved.synced_position.or(Some(f64::from(saved.position))) },
        };
    }
    if let Some(position) = known_position(id) {
        return Start { position: position as u32, session_id: None, server_position: Some(position) };
    }
    let last = get_listening_session().ok().flatten()
        .filter(|s| s.id_item == id_item && s.id_pod == id_episode && !s.is_finished);
    Start { position: last.map_or(0, |s| s.current_time), session_id: None, server_position: None }
}

// A jump the player hasn't shown yet. Its reports until then are the old position, and a jump it dropped
// (VLC does) is sent once more.
struct Jump {
    from: u32,
    to: u32,
    at: Instant,
    is_retried: bool,
}

impl Jump {
    fn is_done(&self, position: u32) -> bool {
        // Both ends of a short jump look alike; the old end is only recognizable by what's behind it.
        let moved = self.from.abs_diff(self.to);
        moved <= 3 || position.abs_diff(self.to) < position.abs_diff(self.from)
    }
}

// Another device moved on while this one is paused. The player only goes there on resuming: VLC can't
// seek without starting to play.
struct Held {
    player_at: u32,
    target: u32,
}

struct Playback<'a> {
    item: &'a PlaybackItem,
    session: PlayerSession,
    tracker: ProgressTracker,
    track_index: usize,
    jump: Option<Jump>,
    held: Option<Held>,
    // The server session the player is streaming from.
    stream_session: Option<String>,
}

impl Playback<'_> {
    fn track(item: &PlaybackItem, index: usize, position: u32, session_id: &str, server_address: &str) -> Track {
        Track {
            source: match &item.tracks[index].local_path {
                Some(path) => TrackSource::Local(path.clone()),
                None => TrackSource::Stream {
                    server_address: server_address.to_string(),
                    id_session: session_id.to_string(),
                    track_index: item.tracks[index].stream_index,
                },
            },
            start: position.saturating_sub(item.track_start(index)),
            title: item.media_title.clone(),
            subtitle: item.media_subtitle.clone(),
            author: item.media_author.clone(),
            id_item: item.id_item.clone(),
        }
    }

    fn is_streaming(&self) -> bool {
        self.item.tracks[self.track_index].local_path.is_none()
    }

    async fn load(&mut self, track_index: usize, position: u32, connection: &Connection) {
        self.track_index = track_index;
        self.jump = None;
        self.held = None;
        let session_id = self.tracker.session_id.clone().unwrap_or_default();
        let track = Self::track(self.item, self.track_index, position, &session_id, &connection.server_address);
        self.session.switch_track(track).await;
        self.stream_session.clone_from(&self.tracker.session_id);
        let _ = update_is_playback("1", &self.tracker.row_id);
    }

    async fn jump_to(&mut self, target: u32, connection: &Connection) {
        let target = self.item.clamp(target);
        let from = self.held.take().map(|held| held.player_at).or(self.tracker.position()).unwrap_or(target);
        self.tracker.set_position(target);
        self.tracker.sync_soon();
        let track_index = self.item.track_at(target);
        if track_index != self.track_index {
            self.load(track_index, target, connection).await;
            return;
        }
        let _ = self.session.seek_to(target.saturating_sub(self.item.track_start(self.track_index)));
        if self.session.seek_resumes_playback() {
            let _ = update_is_playback("1", &self.tracker.row_id);
        }
        self.jump = Some(Jump { from, to: target, at: Instant::now(), is_retried: false });
    }

    fn requested_position(&self, seek: PendingSeek, start: u32) -> u32 {
        // A jump still on its way counts from its target; otherwise from the player's exact position.
        let now = match (&self.jump, &self.held) {
            (Some(jump), _) => jump.to,
            (None, Some(held)) => held.target,
            (None, None) => self.session.position_now()
                .map(|p| self.item.track_start(self.track_index) + p)
                .or(self.tracker.position())
                .unwrap_or(start),
        };
        self.item.clamp(seek.target(now))
    }

    async fn continue_at(&mut self, position: u32, connection: &Connection) {
        info!("[playback] Another device moved on to {position}s, continuing there");
        pop_message(3, &format!("Continuing at {}, where another device left off", format_time(position)));
        self.jump_to(position, connection).await;
    }

    // Takes the player's report. `None` while it still shows where it was before a jump.
    fn settled(&mut self, position: u32) -> Option<u32> {
        let Some(jump) = &mut self.jump else { return Some(position) };
        if jump.is_done(position) || (jump.is_retried && jump.at.elapsed() >= JUMP_TIMEOUT) {
            self.jump = None;
            return Some(position);
        }
        if jump.at.elapsed() >= JUMP_TIMEOUT {
            warn!("[playback] The player ignored the jump to {}s, sending it again", jump.to);
            jump.is_retried = true;
            jump.at = Instant::now();
            let _ = self.session.seek_to(jump.to.saturating_sub(self.item.track_start(self.track_index)));
        }
        None
    }

    // The server lost the session (a restart) and with it the address being streamed: what the player has
    // buffered still plays, then it can hang without ever reporting an end.
    fn is_stream_stale(&self) -> bool {
        self.is_streaming() && self.tracker.is_in_touch() && self.stream_session != self.tracker.session_id
    }

    // After the stream broke off: waits for the server and picks up at `position`. `false` if it stays
    // away or the player is closed meanwhile.
    async fn reconnect(&mut self, position: u32, connection: &Connection) -> bool {
        for (attempt, wait) in RECONNECT_WAITS.into_iter().enumerate() {
            let until = Instant::now() + Duration::from_secs(wait);
            while Instant::now() < until {
                if !self.session.is_reachable() {
                    return false;
                }
                sleep(Duration::from_millis(250)).await;
            }
            if let Some(position) = self.tracker.sync_now(connection, position).await {
                info!("[playback] Reopening the stream at {position}s");
                self.tracker.set_position(position);
                self.load(self.item.track_at(position), position, connection).await;
                clear_message(3);
                return true;
            }
            if attempt == 0 {
                pop_progress(3, "Lost the connection to the server. Reconnecting...");
            }
        }
        false
    }
}

/// Plays `item` until it ends or is stopped, and settles its progress with the server.
pub async fn play(item: &PlaybackItem, start: Start, player: Player, connection: &mut Connection) -> Ended {
    let username = connection.username.clone();
    let id = if item.id_episode.is_empty() { &item.id_item } else { &item.id_episode };
    let row_id = start.session_id.clone().unwrap_or_else(|| format!("offline-{id}"));
    info!("[playback] {id} starts at {}s", start.position);

    let _ = insert_listening_session(
        row_id.clone(),
        item.id_item.clone(),
        start.position,
        item.duration.to_string(),
        item.id_episode.clone(),
        0,
        item.title.clone(),
        item.author.clone(),
        true,
        String::new(),
        item.chapters.clone(),
    );
    let _ = update_synced_position(start.server_position, &row_id);
    let _ = update_only_if_ahead(start.server_position.is_none(), &row_id);

    let track_index = item.track_at(start.position);
    let track = Playback::track(item, track_index, start.position, start.session_id.as_deref().unwrap_or_default(), &connection.server_address);
    let media_player = player.media_player_label().await;
    let mut playback = Playback {
        item,
        stream_session: start.session_id.clone(),
        session: PlayerSession::launch(player, username.clone(), track).await,
        tracker: ProgressTracker::new(&item.id_item, &item.id_episode, f64::from(item.duration), media_player, row_id, start.session_id, start.server_position),
        track_index,
        jump: None,
        held: None,
    };
    clear_message(3);
    let _ = update_is_vlc_running("1", &username);

    let ended = run(&mut playback, start.position, connection).await;

    let finished_at = match ended {
        // Full duration rather than where playback stopped: the server's "New & Unfinished" recomputes
        // finished from the progress.
        Ended::Finished | Ended::MarkedFinished if item.duration > 0 => Some(item.duration),
        Ended::Finished | Ended::MarkedFinished => Some(playback.tracker.position().unwrap_or(start.position)),
        Ended::Stopped => None,
    };
    if finished_at.is_some() {
        let _ = update_is_finished("1", &playback.tracker.row_id);
    }
    if ended == Ended::Stopped {
        let _ = update_is_vlc_running("0", &username);
    }
    playback.tracker.finish(connection, finished_at).await;
    let _ = update_is_vlc_running("0", &username);
    info!("[playback] {id} ended ({ended:?}) at {:?}s", playback.tracker.position());
    ended
}

async fn run(playback: &mut Playback<'_>, start: u32, connection: &mut Connection) -> Ended {
    let mut last_report: Option<u32> = None;
    let mut last_report_at = Instant::now();
    let mut still_polls = 0;
    let mut is_paused = false;
    let mut reopened_at: Option<u32> = None;
    let mut moved_during_sleep: Option<u32> = None;
    // The next report may still differ from the last one although playback is paused.
    let mut is_settling = false;

    loop {
        let turn_started = server_now_ms();
        // This task's own copy of the token: a book can play for hours, longer than a token lasts.
        if maybe_refresh_token(&mut connection.token, &mut connection.refresh_token, &connection.username, &connection.server_address).await == RefreshOutcome::Failed {
            let _ = delete_user(&connection.username);
            let _ = update_login_err("Your session expired - restart Absotui to log in again");
            let _ = playback.session.quit();
            return Ended::Stopped;
        }

        let moved_to = playback.tracker.moved_elsewhere(connection, is_paused).await;
        if let Some(target) = moved_during_sleep.take().or(moved_to) {
            // Paused so recently that the player's reports don't show it yet.
            let is_just_paused = !is_paused && get_listening_session().ok().flatten().is_some_and(|r| !r.is_playback);
            if (is_paused || is_just_paused) && let Some(player_at) = playback.held.as_ref().map(|h| h.player_at).or(last_report) {
                info!("[playback] Another device moved on to {target}s while paused");
                if is_just_paused {
                    is_paused = true;
                    is_settling = true;
                }
                playback.tracker.set_position(target);
                playback.held = Some(Held { player_at, target });
            } else {
                playback.continue_at(target, connection).await;
                last_report = None;
                still_polls = 0;
            }
        }
        playback.tracker.tick(connection).await;

        let row = get_listening_session().ok().flatten();
        if row.as_ref().is_some_and(|r| r.is_finished) {
            info!("[playback] Marked finished while playing, stopping");
            let _ = playback.session.quit();
            return Ended::MarkedFinished;
        }
        if row.as_ref().is_some_and(|r| !r.pending_seek.is_empty())
            && let Some(seek) = take_pending_seek() {
                let target = playback.requested_position(seek, start);
                playback.tracker.forget_break();
                playback.jump_to(target, connection).await;
                // A jump while paused is the user's choice of where to go on, whatever another device did.
                is_paused = false;
                still_polls = 0;
                last_report = None;
        }

        let has_request = || get_listening_session().ok().flatten().is_some_and(|r| !r.pending_seek.is_empty() || r.is_finished);
        let status = playback.session.next_status(has_request).await;
        // Before the player's report is taken in: it would pass for the newest position.
        if server_now_ms() - turn_started > SLEEP_GAP_MS {
            info!("[playback] The computer was asleep, checking for progress made on another device");
            moved_during_sleep = playback.tracker.resumed(connection).await;
            continue;
        }
        match status {
            PlaybackStatus::Playing(position) => {
                let position = playback.item.track_start(playback.track_index) + position;
                let Some(position) = playback.settled(position) else { continue };

                if last_report == Some(position) || std::mem::take(&mut is_settling) {
                    still_polls += 1;
                    let is_flagged = row.as_ref().is_some_and(|r| !r.is_playback);
                    if !is_flagged && still_polls >= STILL_POLLS_WHEN_PAUSED && playback.is_stream_stale() {
                        info!("[playback] Reopening the stream at {position}s after the server lost the session");
                        let position = playback.held.as_ref().map_or(position, |held| held.target);
                        playback.load(playback.item.track_at(position), position, connection).await;
                        last_report = None;
                        still_polls = 0;
                        is_paused = false;
                        continue;
                    }
                    if !is_paused && (is_flagged || still_polls >= STILL_POLLS_WHEN_PAUSED) {
                        is_paused = true;
                        playback.tracker.sync_soon();
                    }
                } else {
                    if is_paused {
                        is_paused = false;
                        let held = playback.held.as_ref().map(|held| held.target);
                        if let Some(target) = playback.tracker.resumed(connection).await.or(held) {
                            playback.continue_at(target, connection).await;
                            last_report = None;
                            still_polls = 0;
                            continue;
                        }
                    } else if last_report.is_some() {
                        playback.tracker.add_listened(last_report_at.elapsed().as_secs_f64().min(2.0 + f64::from(still_polls)));
                    }
                    still_polls = 0;
                    last_report_at = Instant::now();
                }
                last_report = Some(position);
                if playback.held.is_none() {
                    playback.tracker.set_position(position);
                }
            }
            PlaybackStatus::Waiting => {}
            // The stream broke off during the pause.
            PlaybackStatus::Finished if playback.held.is_some() => {
                if let Some(Held { target, .. }) = playback.held {
                    playback.load(playback.item.track_at(target), target, connection).await;
                }
                last_report = None;
                is_paused = false;
            }
            PlaybackStatus::Finished => {
                let position = playback.tracker.position().unwrap_or(start);
                let end = playback.item.track_end(playback.track_index);
                let broke_off = playback.is_streaming() && (!playback.session.has_track_started() || position + END_TOLERANCE < end);
                last_report = None;
                if broke_off {
                    let is_same_place = reopened_at.is_some_and(|at| at.abs_diff(position) <= 5);
                    if !is_same_place {
                        warn!("[playback] The stream stopped at {position}s of {end}s");
                        if playback.reconnect(position, connection).await {
                            reopened_at = Some(position);
                            continue;
                        }
                        clear_message(3);
                        if !playback.session.is_reachable() {
                            return Ended::Stopped;
                        }
                        let _ = playback.session.quit_gracefully();
                        pop_message(3, "Lost the connection to the server. Your position is saved.");
                        return Ended::Stopped;
                    }
                    if !playback.session.has_track_started() {
                        let _ = playback.session.quit_gracefully();
                        pop_message(3, PLAYBACK_START_FAILED);
                        return Ended::Stopped;
                    }
                    // Stopped at the same place with the server there: the file is shorter than its stated length.
                } else if !playback.session.has_track_started() {
                    let _ = playback.session.quit_gracefully();
                    pop_message(3, PLAYBACK_START_FAILED);
                    return Ended::Stopped;
                }

                if playback.track_index + 1 < playback.item.tracks.len() {
                    let next = playback.track_index + 1;
                    info!("[playback] File {} finished, going on to the next", playback.track_index);
                    let next_start = playback.item.track_start(next);
                    playback.tracker.set_position(next_start);
                    playback.load(next, next_start, connection).await;
                    continue;
                }
                let _ = playback.session.quit_gracefully();
                return Ended::Finished;
            }
            PlaybackStatus::Closed => {
                // Stopped right after a jump the loop hasn't got to yet.
                if let Some(seek) = take_pending_seek() && let Some(position) = playback.tracker.position() {
                    playback.tracker.set_position(playback.item.clamp(seek.target(position)));
                }
                return Ended::Stopped;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(tracks: &[(f64, f64)]) -> PlaybackItem {
        PlaybackItem {
            id_item: "b".into(), id_episode: String::new(),
            duration: tracks.last().map_or(0.0, |t| t.0 + t.1) as u32,
            tracks: tracks.iter().map(|&(start_offset, duration)| PlayTrack { start_offset, duration, stream_index: 0, local_path: None }).collect(),
            chapters: String::new(), title: String::new(), author: String::new(),
            media_title: String::new(), media_subtitle: String::new(), media_author: String::new(),
        }
    }

    #[test]
    fn a_position_finds_its_file_and_stays_inside_the_book() {
        let item = book(&[(0.0, 100.4), (100.4, 50.0)]);
        assert_eq!((item.track_at(0), item.track_at(100), item.track_at(101), item.track_at(999)), (0, 0, 1, 1));
        assert_eq!(item.clamp(999), 150);
        assert_eq!(book(&[(0.0, 0.0)]).clamp(999), 999);
    }

    #[test]
    fn a_report_from_before_a_jump_is_told_from_one_after_it() {
        let jump = Jump { from: 100, to: 110, at: Instant::now(), is_retried: false };
        assert!(!jump.is_done(100) && !jump.is_done(102));
        assert!(jump.is_done(110) && jump.is_done(112));
        let back = Jump { from: 100, to: 90, at: Instant::now(), is_retried: false };
        assert!(!back.is_done(101));
        assert!(back.is_done(91));
        assert!(Jump { from: 0, to: 0, at: Instant::now(), is_retried: false }.is_done(0));
    }
}
