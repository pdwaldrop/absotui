use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const EXAMPLE_CONFIG: &str = include_str!("../../config.example.toml");
const SECRET_KEY_VAR: &str = "ABSOTUI_SECRET_KEY";

/// Creates what the install script would have: `config.toml` from the example, and a random
/// `ABSOTUI_SECRET_KEY` in `.env`. Existing files and keys are never changed.
pub fn ensure_config_files(dir: &Path) {
    if let Err(e) = fs::create_dir_all(dir) {
        log::error!("[first_run] Couldn't create {}: {e}", dir.display());
        return;
    }
    if let Err(e) = write_config_if_missing(&dir.join("config.toml")) {
        log::error!("[first_run] Couldn't create config.toml: {e}");
    }
    if std::env::var_os(SECRET_KEY_VAR).is_some() {
        return;
    }
    if let Err(e) = add_secret_key_if_missing(&dir.join(".env")) {
        log::error!("[first_run] Couldn't create the secret key in .env: {e}");
    }
}

fn write_config_if_missing(path: &Path) -> io::Result<()> {
    match OpenOptions::new().write(true).create_new(true).open(path) {
        Ok(mut file) => {
            log::info!("[first_run] Created {}", path.display());
            file.write_all(EXAMPLE_CONFIG.as_bytes())
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
        Err(e) => Err(e),
    }
}

fn has_secret_key(env_file: &str) -> bool {
    env_file.lines().any(|line| {
        let line = line.trim_start();
        let line = line.strip_prefix("export ").unwrap_or(line).trim_start();
        line.strip_prefix(SECRET_KEY_VAR).is_some_and(|rest| rest.trim_start().starts_with('='))
    })
}

fn add_secret_key_if_missing(path: &Path) -> io::Result<()> {
    let existing = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e),
    };
    if has_secret_key(&existing) {
        return Ok(());
    }
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(io::Error::other)?;
    let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let separator = if existing.is_empty() || existing.ends_with('\n') { "" } else { "\n" };
    let mut file = OpenOptions::new().append(true).create(true).mode(0o600).open(path)?;
    file.write_all(format!("{separator}{SECRET_KEY_VAR}={key}\n").as_bytes())?;
    log::info!("[first_run] Added a new secret key to {}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("absotui-first-run-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_fresh_folder_gets_the_example_config_and_a_private_key() {
        let dir = scratch_dir("fresh");
        write_config_if_missing(&dir.join("config.toml")).unwrap();
        add_secret_key_if_missing(&dir.join(".env")).unwrap();
        assert_eq!(fs::read_to_string(dir.join("config.toml")).unwrap(), EXAMPLE_CONFIG);
        let env = fs::read_to_string(dir.join(".env")).unwrap();
        let key = env.trim().strip_prefix("ABSOTUI_SECRET_KEY=").unwrap();
        assert_eq!(key.len(), 64);
        assert!(key.chars().all(|c| c.is_ascii_hexdigit()));
        assert_eq!(fs::metadata(dir.join(".env")).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn existing_files_and_keys_are_left_alone() {
        let dir = scratch_dir("existing");
        fs::write(dir.join("config.toml"), "[player]\nbackend = \"mpv\"\n").unwrap();
        fs::write(dir.join(".env"), "ABSOTUI_SECRET_KEY=mine\n").unwrap();
        write_config_if_missing(&dir.join("config.toml")).unwrap();
        add_secret_key_if_missing(&dir.join(".env")).unwrap();
        assert_eq!(fs::read_to_string(dir.join("config.toml")).unwrap(), "[player]\nbackend = \"mpv\"\n");
        assert_eq!(fs::read_to_string(dir.join(".env")).unwrap(), "ABSOTUI_SECRET_KEY=mine\n");
    }

    #[test]
    fn a_key_is_appended_to_an_env_file_without_one() {
        let dir = scratch_dir("append");
        fs::write(dir.join(".env"), "OTHER=1").unwrap();
        add_secret_key_if_missing(&dir.join(".env")).unwrap();
        let env = fs::read_to_string(dir.join(".env")).unwrap();
        assert!(env.starts_with("OTHER=1\nABSOTUI_SECRET_KEY="));
        assert!(has_secret_key(&env));
    }

    #[test]
    fn secret_key_detection() {
        assert!(has_secret_key("ABSOTUI_SECRET_KEY=abc"));
        assert!(has_secret_key("export ABSOTUI_SECRET_KEY = abc"));
        assert!(!has_secret_key("# ABSOTUI_SECRET_KEY=abc"));
        assert!(!has_secret_key("ABSOTUI_SECRET_KEY_OLD=abc"));
    }
}
