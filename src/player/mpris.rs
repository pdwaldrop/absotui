//! MPRIS on the session bus, so media keys, headset buttons, `playerctl` and status bars can drive
//! playback. Registered only while this process is playing something.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use log::{info, warn};
use zbus::object_server::SignalEmitter;
use zbus::{fdo, interface, Connection, ObjectPath, OwnedObjectPath, OwnedVariant, Variant};
use crate::logic::sync_session::wait_prev_session_finished::owns_playback;
use crate::player::control::{configured_player, execute, now_playing, NowPlaying, PlaybackCommand};

const PATH: &str = "/org/mpris/MediaPlayer2";
const MICROS: i64 = 1_000_000;

struct Root;

#[interface(name = "org.mpris.MediaPlayer2")]
impl Root {
    fn raise(&self) {}

    fn quit(&self) {}

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_quit(&self) -> bool {
        false
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_raise(&self) -> bool {
        false
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn has_track_list(&self) -> bool {
        false
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn identity(&self) -> String {
        "Absotui".to_string()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn desktop_entry(&self) -> String {
        "absotui".to_string()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_uri_schemes(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_mime_types(&self) -> Vec<String> {
        Vec::new()
    }
}

struct MediaPlayer {
    username: String,
}

impl MediaPlayer {
    fn run(&self, command: PlaybackCommand) -> fdo::Result<()> {
        let player = configured_player().ok_or_else(|| fdo::Error::Failed("couldn't read config.toml".into()))?;
        execute(command, &player, &self.username).map_err(|e| fdo::Error::Failed(e.to_string()))
    }

    fn now(&self) -> Option<NowPlaying> {
        now_playing(&self.username)
    }
}

#[interface(name = "org.mpris.MediaPlayer2.Player")]
impl MediaPlayer {
    fn next(&self) -> fdo::Result<()> {
        self.run(PlaybackCommand::NextChapter)
    }

    fn previous(&self) -> fdo::Result<()> {
        self.run(PlaybackCommand::PreviousChapter)
    }

    fn pause(&self) -> fdo::Result<()> {
        self.run(PlaybackCommand::Pause)
    }

    fn play_pause(&self) -> fdo::Result<()> {
        self.run(PlaybackCommand::TogglePause)
    }

    fn stop(&self) -> fdo::Result<()> {
        self.run(PlaybackCommand::Stop)
    }

    fn play(&self) -> fdo::Result<()> {
        self.run(PlaybackCommand::Play)
    }

    fn seek(&self, offset: i64) -> fdo::Result<()> {
        let seconds = i32::try_from((offset as f64 / MICROS as f64).round() as i64).unwrap_or(0);
        if seconds == 0 {
            return Ok(());
        }
        self.run(PlaybackCommand::Seek(seconds))
    }

    fn set_position(&self, track_id: ObjectPath<'_>, position: i64) -> fdo::Result<()> {
        let Some(now) = self.now() else { return Ok(()) };
        if track_id.as_str() != track_path(&now).as_str() || position < 0 || position / MICROS > i64::from(now.duration) {
            return Ok(());
        }
        self.run(PlaybackCommand::SeekTo((position / MICROS) as u32))
    }

    fn open_uri(&self, _uri: &str) -> fdo::Result<()> {
        Err(fdo::Error::NotSupported("Absotui plays from its own library".into()))
    }

    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> String {
        match self.now() {
            Some(now) if now.is_paused => "Paused",
            Some(_) => "Playing",
            None => "Stopped",
        }
        .to_string()
    }

    #[zbus(property)]
    fn rate(&self) -> f64 {
        self.now().map_or(1.0, |now| f64::from(now.speed))
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn minimum_rate(&self) -> f64 {
        0.5
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn maximum_rate(&self) -> f64 {
        3.0
    }

    #[zbus(property)]
    fn metadata(&self) -> HashMap<String, OwnedVariant> {
        self.now().map(|now| metadata(&now)).unwrap_or_default()
    }

    #[zbus(property)]
    fn volume(&self) -> f64 {
        self.now().map_or(1.0, |now| f64::from(now.volume) / 100.0)
    }

    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 {
        self.now().map_or(0, |now| i64::from(now.position) * MICROS)
    }

    #[zbus(property)]
    fn can_go_next(&self) -> bool {
        self.now().is_some_and(|now| now.has_next_chapter)
    }

    #[zbus(property)]
    fn can_go_previous(&self) -> bool {
        self.now().is_some_and(|now| now.has_previous_chapter)
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_play(&self) -> bool {
        true
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_pause(&self) -> bool {
        true
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_seek(&self) -> bool {
        true
    }

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool {
        true
    }
}

// Object paths allow only [A-Za-z0-9_].
fn track_path(now: &NowPlaying) -> OwnedObjectPath {
    let id = if now.id_episode.is_empty() { &now.id_item } else { &now.id_episode };
    let safe: String = id.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    OwnedObjectPath::try_from(format!("/org/absotui/track/i{safe}"))
        .unwrap_or_else(|_| OwnedObjectPath::try_from("/org/absotui/track/unknown").expect("valid path"))
}

fn file_url(path: &std::path::Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

fn metadata(now: &NowPlaying) -> HashMap<String, OwnedVariant> {
    let mut entries: Vec<(&str, Variant<'_>)> = vec![
        ("mpris:trackid", Variant::from(ObjectPath::from(track_path(now)))),
        ("mpris:length", Variant::from(i64::from(now.duration) * MICROS)),
        ("xesam:title", Variant::from(now.title.clone())),
        ("xesam:album", Variant::from(now.show.clone().unwrap_or_else(|| now.title.clone()))),
    ];
    if !now.author.is_empty() {
        entries.push(("xesam:artist", Variant::from(vec![now.author.clone()])));
    }
    if let Some(cover) = now.cover_path() {
        entries.push(("mpris:artUrl", Variant::from(file_url(&cover))));
    }
    entries
        .into_iter()
        .filter_map(|(key, value)| OwnedVariant::try_from(value).ok().map(|value| (key.to_string(), value)))
        .collect()
}

async fn connect(username: &str) -> zbus::Result<Connection> {
    zbus::connection::Builder::session()
        .name(format!("org.mpris.MediaPlayer2.absotui.instance{}", std::process::id()))
        .serve_at(PATH, Root)
        .serve_at(PATH, MediaPlayer { username: username.to_string() })
        .build()
        .await
}

// How far the position moved on its own beyond what playback explains, to tell a seek from playing.
fn is_jump(before: &NowPlaying, after: &NowPlaying, elapsed: Duration) -> bool {
    let expected = if before.is_paused { 0.0 } else { elapsed.as_secs_f64() * f64::from(before.speed) };
    (f64::from(after.position) - f64::from(before.position) - expected).abs() > 3.0
}

async fn announce(connection: &Connection, before: &NowPlaying, after: &NowPlaying, elapsed: Duration) -> zbus::Result<()> {
    let iface = connection.object_server().interface::<_, MediaPlayer>(PATH).await?;
    let emitter = iface.signal_emitter();
    let player = iface.get().await;
    if before.is_paused != after.is_paused {
        player.playback_status_changed(emitter).await?;
    }
    if (&before.title, &before.author, &before.show, before.duration, &before.id_item, &before.id_episode)
        != (&after.title, &after.author, &after.show, after.duration, &after.id_item, &after.id_episode)
        || before.cover_path() != after.cover_path()
    {
        player.metadata_changed(emitter).await?;
    }
    if before.has_next_chapter != after.has_next_chapter {
        player.can_go_next_changed(emitter).await?;
    }
    if before.has_previous_chapter != after.has_previous_chapter {
        player.can_go_previous_changed(emitter).await?;
    }
    if before.speed != after.speed {
        player.rate_changed(emitter).await?;
    }
    if before.volume != after.volume {
        player.volume_changed(emitter).await?;
    }
    if before.id_item == after.id_item && before.id_episode == after.id_episode && is_jump(before, after, elapsed) {
        MediaPlayer::seeked(emitter, i64::from(after.position) * MICROS).await?;
    }
    Ok(())
}

pub fn spawn(username: String) {
    tokio::spawn(async move {
        let mut connection: Option<Connection> = None;
        let mut last: Option<(NowPlaying, Instant)> = None;
        let mut retry_at = Instant::now();
        loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let now = if owns_playback() { now_playing(&username) } else { None };
            let Some(now) = now else {
                if connection.take().is_some() {
                    info!("[mpris] Playback ended - leaving the session bus");
                }
                last = None;
                continue;
            };

            if connection.is_none() {
                if Instant::now() < retry_at {
                    continue;
                }
                match connect(&username).await {
                    Ok(c) => {
                        info!("[mpris] Registered on the session bus");
                        connection = Some(c);
                    }
                    Err(e) => {
                        warn!("[mpris] Couldn't register on the session bus: {e}");
                        retry_at = Instant::now() + Duration::from_secs(60);
                        continue;
                    }
                }
            }

            if let (Some(c), Some((before, at))) = (&connection, &last)
                && let Err(e) = announce(c, before, &now, at.elapsed()).await {
                    warn!("[mpris] {e}");
            }
            last = Some((now, Instant::now()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::control::ChapterProgress;

    fn playing(position: u32) -> NowPlaying {
        NowPlaying {
            title: "Moby Dick".into(),
            author: "Herman Melville".into(),
            show: None,
            is_paused: false,
            position,
            duration: 80000,
            chapter: Some(ChapterProgress { title: "Loomings".into(), position: 0, duration: 600 }),
            has_next_chapter: true,
            has_previous_chapter: true,
            speed: 1.5,
            volume: 100,
            id_item: "li_8f-2a".into(),
            id_episode: String::new(),
        }
    }

    #[test]
    fn track_ids_are_valid_object_paths() {
        assert_eq!(track_path(&playing(0)).as_str(), "/org/absotui/track/ili_8f_2a");
        let episode = NowPlaying { id_episode: "ep-1".into(), ..playing(0) };
        assert_eq!(track_path(&episode).as_str(), "/org/absotui/track/iep_1");
    }

    #[test]
    fn a_seek_is_told_apart_from_normal_playback() {
        let elapsed = Duration::from_secs(2);
        assert!(!is_jump(&playing(100), &playing(103), elapsed));
        assert!(is_jump(&playing(100), &playing(130), elapsed));
        assert!(is_jump(&playing(100), &playing(90), elapsed));
        let paused = NowPlaying { is_paused: true, ..playing(100) };
        assert!(!is_jump(&paused, &playing(100), elapsed));
    }

    #[test]
    fn cover_urls_are_escaped() {
        assert_eq!(file_url(std::path::Path::new("/home/a b/covers/li_1")), "file:///home/a%20b/covers/li_1");
    }

    #[test]
    fn metadata_carries_the_mpris_keys() {
        let meta = metadata(&playing(0));
        for key in ["mpris:trackid", "mpris:length", "xesam:title", "xesam:album", "xesam:artist"] {
            assert!(meta.contains_key(key), "{key}");
        }
    }
}
