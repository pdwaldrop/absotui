use std::env;
use std::path::PathBuf;

fn home() -> PathBuf {
    dirs::home_dir().expect("Unable to find the user's home directory")
}

// An empty XDG variable counts as unset, as the spec says.
fn xdg(var: &str, linux: &str, macos: &str) -> PathBuf {
    match env::var(var) {
        Ok(path) if !path.is_empty() => PathBuf::from(path),
        _ => home().join(if cfg!(target_os = "macos") { macos } else { linux }),
    }
}

/// `config.toml`, `.env`, `db.sqlite3`, the log and `instance.lock`.
/// `$XDG_CONFIG_HOME/absotui`, else `~/.config/absotui` (`~/Library/Preferences/absotui` on macOS).
pub fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config", "Library/Preferences").join("absotui")
}

/// Downloaded audio. `$XDG_DATA_HOME/absotui`, else `~/.local/share/absotui`
/// (`~/Library/Application Support/absotui` on macOS).
pub fn data_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", ".local/share", "Library/Application Support").join("absotui")
}

/// Cover art, safe to delete. `$XDG_CACHE_HOME/absotui`, else `~/.cache/absotui`
/// (`~/Library/Caches/absotui` on macOS).
pub fn cache_dir() -> PathBuf {
    xdg("XDG_CACHE_HOME", ".cache", "Library/Caches").join("absotui")
}

pub fn downloads_dir() -> PathBuf {
    data_dir().join("downloads")
}

pub fn covers_dir() -> PathBuf {
    cache_dir().join("covers")
}
