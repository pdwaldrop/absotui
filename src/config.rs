use config::{Config as ConfigLib, File};
use serde::Deserialize;
use color_eyre::eyre::{Result, Report};
use std::path::PathBuf;
use crate::player::backend::Backend;

#[derive(Debug, Deserialize)]
pub struct ConfigFile {
    pub player: Player,
    pub downloads: Downloads,
    pub auth: Auth,
}

#[derive(Debug, Default, Deserialize)]
pub struct Auth {
    #[serde(default)]
    pub sso_callback_port: Option<u16>,
}

impl Auth {
    /// The port the SSO redirect comes back on, or `None` for the default port-less address.
    /// The old default (41729) is still in most config.toml files and was never accepted by
    /// Audiobookshelf, so it counts as unset, and so does 80, which is the default anyway.
    pub fn callback_port(&self) -> Option<u16> {
        use crate::api::server::oidc_login::LEGACY_SSO_PORT;
        self.sso_callback_port.filter(|&port| port != LEGACY_SSO_PORT && port != 80)
    }
}

/// Every key is optional. `cvlc`, `cvlc_term` and `port` were strings ("1", "0", "1234") before
/// 0.14; the `config` crate still converts those, so old files keep working.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Player {
    pub backend: Backend,
    pub cvlc: bool,
    pub cvlc_term: bool,
    pub address: String,
    pub port: u16,
    /// VLC's control port has no password, so an address other machines can reach is refused
    /// unless this is set.
    pub allow_remote_control: bool,
}

impl Default for Player {
    fn default() -> Self {
        Player { backend: Backend::Vlc, cvlc: true, cvlc_term: false, address: "localhost".to_string(), port: 1234, allow_remote_control: false }
    }
}

#[derive(Debug, Deserialize)]
pub struct Downloads {
    #[serde(default = "default_auto_download_count")]
    pub auto_download_count: usize,
}

impl Default for Downloads {
    fn default() -> Self {
        Downloads { auto_download_count: default_auto_download_count() }
    }
}

// Existing config.toml files predate Auto Download entirely, so the whole
// `[downloads]` section is typically missing rather than just this field -
// `load_config` falls back to this same default when the section itself is absent.
fn default_auto_download_count() -> usize {
    5
}

fn config_path() -> PathBuf {
    crate::utils::paths::config_dir().join("config.toml")
}

/// Rewrites the `backend` line under `[player]` (adding it if the file predates it),
/// leaving every other line and comment untouched.
fn with_backend(toml: &str, backend: Backend) -> String {
    let new_line = format!("backend = \"{}\"", backend.as_str());
    let mut lines: Vec<String> = toml.lines().map(str::to_string).collect();
    let mut in_player = false;
    let mut player_header = None;
    let mut backend_line = None;

    for (i, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_player = trimmed.starts_with("[player]");
            if in_player {
                player_header = Some(i);
            }
        } else if in_player
            && trimmed.strip_prefix("backend").is_some_and(|rest| rest.trim_start().starts_with('='))
        {
            backend_line = Some(i);
        }
    }

    match (backend_line, player_header) {
        (Some(i), _) => lines[i] = new_line,
        (None, Some(i)) => lines.insert(i + 1, new_line),
        (None, None) => {
            lines.push("[player]".to_string());
            lines.push(new_line);
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Saves the player choice into `config.toml`. Written to a temp file and renamed,
/// so a crash can't leave a half-written config behind.
pub fn set_backend(backend: Backend) -> Result<()> {
    // Resolved first so a symlinked config (dotfile managers) keeps its link.
    let path = std::fs::canonicalize(config_path())?;
    let current = std::fs::read_to_string(&path)?;
    let tmp_path = path.with_extension("toml.tmp");
    std::fs::write(&tmp_path, with_backend(&current, backend))?;
    std::fs::rename(&tmp_path, &path)?;
    Ok(())
}

/// A missing section means all defaults; a section with a bad value is still an error.
fn optional_section<T: serde::de::DeserializeOwned + Default>(config: &ConfigLib, key: &str) -> Result<T> {
    match config.get(key) {
        Ok(value) => Ok(value),
        Err(config::ConfigError::NotFound(_)) => Ok(T::default()),
        Err(e) => Err(Report::new(e)),
    }
}

/// load config from `config.toml` file
pub fn load_config() -> Result<ConfigFile> {
    let config_path = config_path();
    let config_path_str = config_path.to_str().unwrap().to_string();

    let config = ConfigLib::builder()
        .add_source(File::with_name(&config_path_str))
        .build()
        .map_err(|e| Report::new(e))?;

    let player: Player = optional_section(&config, "player")?;
    let downloads: Downloads = optional_section(&config, "downloads")?;
    let auth: Auth = optional_section(&config, "auth")?;

    Ok(ConfigFile { player, downloads, auth })
}


#[cfg(test)]
mod tests {
    use super::*;
    use config::FileFormat;

    fn parse(toml: &str) -> ConfigLib {
        ConfigLib::builder()
            .add_source(File::from_str(toml, FileFormat::Toml))
            .build()
            .unwrap()
    }

    #[test]
    fn example_config_parses_and_uses_the_default_sso_address() {
        let config = parse(include_str!("../config.example.toml"));
        let auth: Auth = config.get("auth").unwrap_or_default();
        assert_eq!(auth.callback_port(), None);
        config.get::<Player>("player").unwrap();
    }

    #[test]
    fn the_old_default_sso_port_counts_as_unset() {
        let auth: Auth = parse("[auth]\nsso_callback_port = 41729\n").get("auth").unwrap();
        assert_eq!(auth.callback_port(), None);
        let auth: Auth = parse("[auth]\nsso_callback_port = 80\n").get("auth").unwrap();
        assert_eq!(auth.callback_port(), None);
    }

    #[test]
    fn config_without_an_auth_section_falls_back_to_the_default_port() {
        let config = parse("[player]\ncvlc = \"1\"\ncvlc_term = \"0\"\naddress = \"localhost\"\nport = \"1234\"\n");
        let auth: Auth = config.get("auth").unwrap_or_default();
        assert_eq!(auth.callback_port(), None);
    }

    #[test]
    fn example_config_defaults_to_vlc() {
        let config = parse(include_str!("../config.example.toml"));
        let player: Player = config.get("player").unwrap();
        assert_eq!(player.backend, Backend::Vlc);
    }

    #[test]
    fn with_backend_replaces_the_existing_line_and_keeps_everything_else() {
        let before = "#### PLAYER OPTIONS ####\n[player]\n# Which player\nbackend = \"vlc\"\ncvlc = \"1\"\n\n[auth]\nsso_callback_port = 41729\n";
        let after = with_backend(before, Backend::Mpv);
        assert_eq!(after, before.replace("backend = \"vlc\"", "backend = \"mpv\""));
        assert_eq!(with_backend(&after, Backend::Vlc), before);
    }

    #[test]
    fn with_backend_adds_the_line_when_the_config_predates_it() {
        let before = "[player]\ncvlc = \"1\"\n\n[downloads]\nbackend = \"not ours\"\n";
        let after = with_backend(before, Backend::Mpv);
        assert_eq!(after, "[player]\nbackend = \"mpv\"\ncvlc = \"1\"\n\n[downloads]\nbackend = \"not ours\"\n");
        assert_eq!(parse(&after).get::<String>("player.backend").unwrap(), "mpv");
    }

    #[test]
    fn with_backend_ignores_a_commented_out_line() {
        let after = with_backend("[player]\n# backend = \"vlc\"\ncvlc = \"1\"\n", Backend::Mpv);
        assert_eq!(after, "[player]\nbackend = \"mpv\"\n# backend = \"vlc\"\ncvlc = \"1\"\n");
    }

    #[test]
    fn pre_014_string_values_still_read() {
        let player: Player = parse("[player]\ncvlc = \"0\"\ncvlc_term = \"1\"\naddress = \"localhost\"\nport = \"4321\"\n").get("player").unwrap();
        assert!(!player.cvlc && player.cvlc_term);
        assert_eq!(player.port, 4321);
    }

    #[test]
    fn booleans_and_numbers_read() {
        let player: Player = parse("[player]\ncvlc = false\ncvlc_term = true\nport = 4321\n").get("player").unwrap();
        assert!(!player.cvlc && player.cvlc_term);
        assert_eq!((player.port, player.address.as_str()), (4321, "localhost"));
    }

    #[test]
    fn an_empty_config_is_all_defaults() {
        let config = parse("");
        let player: Player = optional_section(&config, "player").unwrap();
        let downloads: Downloads = optional_section(&config, "downloads").unwrap();
        assert_eq!(player.backend, Backend::Vlc);
        assert!(player.cvlc && !player.cvlc_term);
        assert_eq!((player.address.as_str(), player.port), ("localhost", 1234));
        assert!(!player.allow_remote_control);
        assert_eq!(downloads.auto_download_count, 5);
    }

    #[test]
    fn a_bad_value_is_still_an_error() {
        let config = parse("[player]\nbackend = \"winamp\"\n");
        assert!(optional_section::<Player>(&config, "player").is_err());
        let config = parse("[player]\nport = \"not a port\"\n");
        assert!(optional_section::<Player>(&config, "player").is_err());
    }

    #[test]
    fn a_custom_sso_port_is_honored() {
        let config = parse("[auth]\nsso_callback_port = 50000\n");
        let auth: Auth = config.get("auth").unwrap();
        assert_eq!(auth.callback_port(), Some(50000));
    }
}
