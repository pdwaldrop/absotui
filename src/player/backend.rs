use std::io::{self, Write};
use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use log::error;
use serde::Deserialize;
use serde_json::{json, Value};
use crate::config;
use crate::player::mpv::{self, MpvIpc};
use crate::player::vlc::fetch_vlc_data::{get_vlc_version, poll_vlc};
use crate::player::vlc::quit_vlc::{pkill_vlc, quit_vlc};

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    #[default]
    Vlc,
    Mpv,
}

impl Backend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Vlc => "vlc",
            Self::Mpv => "mpv",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Vlc => "VLC",
            Self::Mpv => "mpv",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Vlc {
    pub program: String,
    pub is_headless: bool,
    pub opens_control_terminal: bool,
    pub address: String,
    pub port: String,
    pub allows_remote_control: bool,
}

impl Vlc {
    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.address, self.port)
    }

    /// VLC's control port has no password, so one that other machines can reach is refused
    /// unless `allow_remote_control` is set. Unresolvable addresses are left to fail on launch.
    pub fn is_reachable_elsewhere(&self) -> bool {
        use std::net::ToSocketAddrs;
        if crate::utils::server_address::is_loopback_host(&self.address) {
            return false;
        }
        let Ok(port) = self.port.parse::<u16>() else { return false };
        (self.address.trim_start_matches('[').trim_end_matches(']'), port)
            .to_socket_addrs()
            .is_ok_and(|mut addrs| addrs.any(|a| !a.ip().is_loopback()))
    }

    pub fn exposure_warning(&self) -> Option<String> {
        (self.is_reachable_elsewhere() && !self.allows_remote_control).then(|| format!(
            "VLC's control port {} has no password and other machines\n\
             could reach it, so Absotui won't use it. Set address = \"localhost\"\n\
             under [player] in config.toml, or allow_remote_control = true.",
            self.endpoint()
        ))
    }

    pub fn check_control_address(&self) -> io::Result<()> {
        match self.exposure_warning() {
            Some(warning) => Err(io::Error::other(warning.replace('\n', " "))),
            None => Ok(()),
        }
    }
}

/// What a running player reports in one poll. `position` is `None` until it has a
/// real one (above 0 s).
#[derive(Debug, Default)]
pub struct Snapshot {
    pub position: Option<u32>,
    pub is_at_end: bool,
}

#[derive(Debug, Clone)]
pub enum Player {
    Vlc(Vlc),
    Mpv { socket: PathBuf },
}

impl Player {
    pub fn from_config(config: &config::Player) -> Self {
        Self::new(config.backend, config)
    }

    pub fn new(backend: Backend, config: &config::Player) -> Self {
        match backend {
            Backend::Mpv => Self::Mpv { socket: mpv::socket_path() },
            Backend::Vlc => Self::Vlc(Vlc {
                program: vlc_program(config.cvlc),
                is_headless: config.cvlc,
                opens_control_terminal: config.cvlc_term,
                address: config.address.clone(),
                port: config.port.to_string(),
                allows_remote_control: config.allow_remote_control,
            }),
        }
    }

    pub fn exposure_warning(&self) -> Option<String> {
        match self {
            Self::Vlc(vlc) => vlc.exposure_warning(),
            Self::Mpv { .. } => None,
        }
    }

    /// Whether the player's program can be found on this machine.
    pub fn is_installed(&self) -> bool {
        match self {
            Self::Vlc(vlc) => is_program_installed(&vlc.program),
            Self::Mpv { .. } => is_program_installed("mpv"),
        }
    }

    pub fn is_reachable(&self) -> bool {
        match self {
            Self::Vlc(vlc) => TcpStream::connect(vlc.endpoint()).is_ok(),
            Self::Mpv { socket } => UnixStream::connect(socket).is_ok(),
        }
    }

    // VLC's RC "shutdown" can silently fail to land, hence the pkill fallback.
    pub fn quit(&self) -> io::Result<()> {
        let result = self.quit_gracefully();
        if matches!(self, Self::Vlc(_)) {
            pkill_vlc();
        }
        result
    }

    /// `quit` without the pkill fallback, which on macOS would also take down a VLC the
    /// user has open on their own.
    pub fn quit_gracefully(&self) -> io::Result<()> {
        match self {
            Self::Vlc(vlc) => quit_vlc(&vlc.address, &vlc.port),
            Self::Mpv { socket } => mpv::quit_mpv(socket),
        }
    }

    /// `None` when the player isn't running.
    pub fn poll(&self) -> Option<Snapshot> {
        match self {
            Self::Vlc(vlc) => poll_vlc(&vlc.address, &vlc.port),
            Self::Mpv { socket } => mpv::poll_mpv(socket),
        }
    }

    pub async fn media_player_label(&self) -> String {
        let (name, version) = match self {
            Self::Vlc(vlc) => ("VLC", get_vlc_version(&vlc.program).await),
            Self::Mpv { .. } => ("mpv", mpv::get_mpv_version()),
        };
        let version = version.unwrap_or_else(|e| {
            error!("[media_player_label] {e}");
            String::new()
        });
        format!("{name} v{version}")
    }

    pub fn toggle_pause(&self) -> io::Result<()> {
        self.control(|stream| writeln!(stream, "pause"), json!(["cycle", "pause"]))
    }

    pub fn seek_relative(&self, seconds: i32) -> io::Result<()> {
        self.control(|stream| vlc_seek(stream, &format!("{seconds:+}")), json!(["seek", seconds, "relative"]))
    }

    pub fn seek_absolute(&self, seconds: u32) -> io::Result<()> {
        self.control(|stream| vlc_seek(stream, &seconds.to_string()), json!(["seek", seconds, "absolute"]))
    }

    /// VLC only seeks reliably as pause, seek, play (see vlc_seek), so a seek leaves it
    /// playing even if it was paused; mpv keeps its pause state.
    pub fn seek_resumes_playback(&self) -> bool {
        matches!(self, Self::Vlc(_))
    }

    pub fn set_speed(&self, speed_rate: &str) -> io::Result<()> {
        self.control(|stream| writeln!(stream, "rate {speed_rate}"), json!(["set", "speed", speed_rate]))
    }

    pub fn change_volume(&self, is_up: bool) -> io::Result<()> {
        self.control(
            |stream| writeln!(stream, "{}", if is_up { "volup" } else { "voldown" }),
            json!(["add", "volume", if is_up { 5 } else { -5 }]),
        )
    }

    fn control(&self, vlc_commands: impl FnOnce(&mut TcpStream) -> io::Result<()>, mpv_command: Value) -> io::Result<()> {
        match self {
            Self::Vlc(vlc) => vlc_commands(&mut TcpStream::connect(vlc.endpoint())?),
            Self::Mpv { socket } => MpvIpc::connect(socket)?.command(mpv_command).map(drop),
        }
    }
}

fn is_program_installed(program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(program).is_file()))
}

// On Linux, `cvlc = "1"` selects the actual `cvlc` binary. macOS has no separate cvlc
// binary (VLC.app is the only one), so whether it runs headless is decided purely by
// `is_headless` in vlc_command (see bug_id fe4116).
fn vlc_program(cvlc: bool) -> String {
    if cfg!(target_os = "macos") {
        "/Applications/VLC.app/Contents/MacOS/VLC".to_string()
    } else if cvlc {
        "cvlc".to_string()
    } else {
        "vlc".to_string()
    }
}

// Without pause => seek => play, VLC's buffer can freeze the player (seeking a paused VLC
// without it lost seeks or froze playback for seconds). Sent as one write: as separate
// writes, a seek on a paused VLC was often dropped.
fn vlc_seek(stream: &mut TcpStream, target: &str) -> io::Result<()> {
    if cfg!(target_os = "macos") {
        writeln!(stream, "pause\nseek {target}")?;
        thread::sleep(Duration::from_millis(500));
        return writeln!(stream, "play");
    }
    stream.write_all(format!("pause\nseek {target}\nplay\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vlc(address: &str, allow_remote_control: bool) -> Player {
        let config = config::Player { address: address.to_string(), allow_remote_control, ..config::Player::default() };
        Player::new(Backend::Vlc, &config)
    }

    #[test]
    fn vlc_control_reachable_elsewhere_needs_opting_in() {
        for address in ["localhost", "127.0.0.1", "::1", "[::1]"] {
            let Player::Vlc(v) = vlc(address, false) else { unreachable!() };
            assert!(v.exposure_warning().is_none() && v.check_control_address().is_ok(), "{address}");
        }
        for address in ["0.0.0.0", "192.168.1.20", "::"] {
            let Player::Vlc(v) = vlc(address, false) else { unreachable!() };
            let warning = v.exposure_warning().expect(address);
            assert!(warning.contains(address) && warning.lines().all(|l| l.chars().count() <= 80), "{warning}");
            assert!(v.check_control_address().is_err(), "{address}");
            let Player::Vlc(v) = vlc(address, true) else { unreachable!() };
            assert!(v.exposure_warning().is_none() && v.check_control_address().is_ok(), "{address}");
        }
        assert!(Player::new(Backend::Mpv, &config::Player { address: "0.0.0.0".into(), ..config::Player::default() })
            .exposure_warning().is_none());
    }
}
