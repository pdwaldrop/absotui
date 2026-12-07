use std::io;
use std::path::PathBuf;
use crate::api::libraries::get_library_perso_view_pod::Chapter;
use crate::config::load_config;
use crate::db::crud::{get_listening_session, update_is_playback, update_speed_rate, get_speed_rate, update_volume_up, update_volume_down, get_is_per_item_speed, get_item_speed_rate, set_item_speed_rate, update_item_speed_rate, update_pending_seek, get_is_vlc_running, select_default_usr};
use crate::player::backend::Player;
use crate::player::integrated::player_info::{effective_speed_rate, find_current_chapter, playing_item_name};
use crate::utils::cover_cache::cover_cache_path;

/// Seconds the in-app jump keys (and media-key seeks without an amount) move.
pub const JUMP_SECONDS: i32 = 10;

/// Everything that can be done to the current playback, whether it comes from a key, `absotui ctl` or MPRIS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackCommand {
    TogglePause,
    Play,
    Pause,
    Seek(i32),
    /// A position in the whole book or episode, in seconds.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    SeekTo(u32),
    NextChapter,
    PreviousChapter,
    VolumeUp,
    VolumeDown,
    SpeedUp,
    SpeedDown,
    /// Shuts down the player, not the app; the playback task then closes the session.
    Stop,
}

// Index of the chapter containing book-wide `time` (seconds), same rule as find_current_chapter.
fn current_chapter_idx(chapters: &[Chapter], time: f64) -> Option<usize> {
    chapters.iter().position(|c| {
        let start = c.start.unwrap_or(0.0);
        let end = c.end.unwrap_or(f64::MAX);
        time >= start && time < end
    })
}

fn next_chapter_start(chapters: &[Chapter], time: f64) -> Option<f64> {
    let idx = current_chapter_idx(chapters, time)?;
    chapters.get(idx + 1).and_then(|c| c.start)
}

fn previous_chapter_start(chapters: &[Chapter], time: f64) -> Option<f64> {
    let idx = current_chapter_idx(chapters, time)?;
    let target = if idx == 0 { chapters.first() } else { chapters.get(idx - 1) };
    target.and_then(|c| c.start)
}

// A seek can leave the player playing (see Player::seek_resumes_playback); the player bar has to say so.
fn note_seek_resumed_playback(player: &Player) {
    if player.seek_resumes_playback()
        && let Ok(Some(session)) = get_listening_session() {
            let _ = update_is_playback("1", session.id_session.as_str());
    }
}

fn set_paused(player: &Player, paused: bool) -> io::Result<()> {
    if let Ok(Some(session)) = get_listening_session() {
        if session.is_playback != paused {
            return Ok(());
        }
        let _ = update_is_playback(if paused { "0" } else { "1" }, session.id_session.as_str());
    }
    player.toggle_pause()
}

pub fn execute(command: PlaybackCommand, player: &Player, username: &str) -> io::Result<()> {
    if !player.is_reachable() {
        return Err(io::Error::new(io::ErrorKind::NotConnected, "the player is not running"));
    }

    match command {
        PlaybackCommand::TogglePause => {
            if let Ok(Some(session)) = get_listening_session() {
                let _ = update_is_playback(if session.is_playback { "0" } else { "1" }, session.id_session.as_str());
            }
            player.toggle_pause()?;
        }
        PlaybackCommand::Play => set_paused(player, false)?,
        PlaybackCommand::Pause => set_paused(player, true)?,
        PlaybackCommand::Seek(seconds) => {
            player.seek_relative(seconds)?;
            note_seek_resumed_playback(player);
        }
        // Book-wide positions go through pending_seek: in a book split across files, a player-native seek is
        // relative to the current file.
        PlaybackCommand::SeekTo(seconds) => {
            if let Ok(Some(session)) = get_listening_session() {
                let _ = update_pending_seek(&seconds.to_string(), &session.id_session);
            }
        }
        PlaybackCommand::NextChapter | PlaybackCommand::PreviousChapter => {
            if let Ok(Some(session)) = get_listening_session() {
                let chapters: Vec<Chapter> = serde_json::from_str(&session.chapters).unwrap_or_default();
                let time = f64::from(session.current_time);
                let start = if command == PlaybackCommand::NextChapter {
                    next_chapter_start(&chapters, time)
                } else {
                    previous_chapter_start(&chapters, time)
                };
                if let Some(start) = start {
                    let _ = update_pending_seek(&(start.ceil() as u32).to_string(), &session.id_session);
                }
            }
        }
        PlaybackCommand::VolumeUp | PlaybackCommand::VolumeDown => {
            let is_up = command == PlaybackCommand::VolumeUp;
            if let Ok(Some(session)) = get_listening_session() {
                let _ = if is_up { update_volume_up(&session.id_session) } else { update_volume_down(&session.id_session) };
            }
            player.change_volume(is_up)?;
        }
        PlaybackCommand::SpeedUp | PlaybackCommand::SpeedDown => {
            let speed_rate = adjust_speed_rate(username, command == PlaybackCommand::SpeedUp);
            player.set_speed(&speed_rate)?;
        }
        PlaybackCommand::Stop => player.quit_gracefully()?,
    }

    Ok(())
}

// Adjusts the speed in effect (per-item if that setting is on, seeded at 1.0x on first touch) and returns it.
fn adjust_speed_rate(username: &str, is_up: bool) -> String {
    if get_is_per_item_speed(username) == "1"
        && let Ok(Some(session)) = get_listening_session() {
            if get_item_speed_rate(username, &session.id_item).is_none() {
                let _ = set_item_speed_rate(username, &session.id_item, 1.0);
            }
            let _ = update_item_speed_rate(username, &session.id_item, is_up);
            if let Some(rate) = get_item_speed_rate(username, &session.id_item) {
                return format!("{rate:.1}");
            }
    }
    let _ = update_speed_rate(username, is_up);
    get_speed_rate(username)
}

/// The player as `config.toml` describes it now (Settings > Player rewrites it), for callers outside the TUI.
pub fn configured_player() -> Option<Player> {
    load_config().ok().map(|config| Player::from_config(&config.player))
}

pub fn default_username() -> Option<String> {
    select_default_usr().ok()?.into_iter().next()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChapterProgress {
    pub title: String,
    pub position: u32,
    pub duration: u32,
}

/// What is playing, read from the listening session the playback task keeps up to date.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    /// The book, or the episode.
    pub title: String,
    pub author: String,
    /// The podcast an episode belongs to.
    pub show: Option<String>,
    pub is_paused: bool,
    /// Whole book or episode, in seconds.
    pub position: u32,
    pub duration: u32,
    pub chapter: Option<ChapterProgress>,
    pub has_next_chapter: bool,
    pub has_previous_chapter: bool,
    pub speed: f32,
    pub volume: i32,
    /// The library item (book or podcast).
    pub id_item: String,
    /// The episode, empty for a book.
    pub id_episode: String,
}

impl NowPlaying {
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn cover_path(&self) -> Option<PathBuf> {
        [&self.id_episode, &self.id_item]
            .into_iter()
            .filter(|id| !id.is_empty())
            .map(|id| cover_cache_path(id))
            .find(|path| path.is_file())
    }
}

/// `None` when nothing is playing.
pub fn now_playing(username: &str) -> Option<NowPlaying> {
    if get_is_vlc_running(username) != "1" {
        return None;
    }
    let session = get_listening_session().ok()??;
    let chapters: Vec<Chapter> = serde_json::from_str(&session.chapters).unwrap_or_default();
    let time = f64::from(session.current_time);
    let duration = session.duration.parse::<f64>().map(|d| d.max(0.0) as u32).unwrap_or(0);
    let is_episode = !session.id_pod.is_empty();

    let (title, show) = match session.title.split_once(" | ") {
        Some((episode, _)) if is_episode => (episode.to_string(), Some(playing_item_name(&session.title).to_string())),
        _ => (session.title.clone(), None),
    };

    let chapter = (!is_episode)
        .then(|| find_current_chapter(&chapters, time))
        .flatten()
        .map(|c| {
            let start = c.start.unwrap_or(0.0);
            let end = c.end.unwrap_or(f64::from(duration));
            ChapterProgress {
                title: c.title.clone().filter(|t| !t.is_empty()).unwrap_or_else(|| format!("Chapter {}", c.id.unwrap_or(0) + 1)),
                position: (time - start).max(0.0) as u32,
                duration: (end - start).max(0.0) as u32,
            }
        });

    Some(NowPlaying {
        title,
        author: session.author.clone(),
        show,
        is_paused: !session.is_playback,
        position: session.current_time,
        duration,
        chapter,
        has_next_chapter: next_chapter_start(&chapters, time).is_some(),
        has_previous_chapter: previous_chapter_start(&chapters, time).is_some(),
        speed: effective_speed_rate(username, &session.id_item),
        volume: session.volume,
        id_item: session.id_item,
        id_episode: session.id_pod,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chapter(id: u32, start: f64, end: f64) -> Chapter {
        serde_json::from_value(serde_json::json!({"id": id, "start": start, "end": end, "title": format!("Ch {id}")})).unwrap()
    }

    #[test]
    fn chapter_jumps_find_the_neighbouring_starts() {
        let chapters = vec![chapter(0, 0.0, 100.0), chapter(1, 100.0, 250.0), chapter(2, 250.0, 400.0)];
        assert_eq!(next_chapter_start(&chapters, 50.0), Some(100.0));
        assert_eq!(next_chapter_start(&chapters, 300.0), None);
        assert_eq!(previous_chapter_start(&chapters, 120.0), Some(0.0));
        assert_eq!(previous_chapter_start(&chapters, 10.0), Some(0.0));
        assert_eq!(previous_chapter_start(&chapters, 260.0), Some(100.0));
    }

    #[test]
    fn no_chapters_means_no_chapter_jumps() {
        assert_eq!(next_chapter_start(&[], 10.0), None);
        assert_eq!(previous_chapter_start(&[], 10.0), None);
    }
}
