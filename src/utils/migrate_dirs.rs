use std::fs;
use std::io;
use std::path::Path;
use crate::utils::paths;

/// Before 0.14 downloads and covers lived in the config folder. Moves them to the data and
/// cache folders and rewrites the download paths saved in the database. Runs at every start
/// and does nothing once the old folders are gone.
pub fn move_legacy_dirs() {
    let config = paths::config_dir();
    let old_downloads = config.join("downloads");
    if old_downloads.is_dir() {
        let new_downloads = paths::downloads_dir();
        match move_dir_contents(&old_downloads, &new_downloads, false) {
            Ok(moved) => log::info!("[migrate_dirs] Moved {moved} downloaded files to {}", new_downloads.display()),
            Err(e) => log::error!("[migrate_dirs] Couldn't move every download to {}: {e}", new_downloads.display()),
        }
        // Also after a partial move: only paths whose file now sits in the new folder change.
        if let Err(e) = crate::db::crud::rewrite_download_paths(&old_downloads, &new_downloads) {
            log::error!("[migrate_dirs] Couldn't update download paths in the database: {e}");
        }
    }
    let old_covers = config.join("covers");
    if old_covers.is_dir() {
        let new_covers = paths::covers_dir();
        if let Err(e) = move_dir_contents(&old_covers, &new_covers, true) {
            log::error!("[migrate_dirs] Couldn't move covers to {}: {e}", new_covers.display());
        }
    }
}

/// Moves every file in `from` into `to`, then removes `from` if it ended up empty. A file
/// that already exists in `to` is kept there and the old copy dropped. With
/// `drop_on_failure` (a cache) a file that can't be moved is deleted instead of kept.
fn move_dir_contents(from: &Path, to: &Path, drop_on_failure: bool) -> io::Result<usize> {
    fs::create_dir_all(to)?;
    let mut moved = 0;
    for entry in fs::read_dir(from)?.flatten() {
        let source = entry.path();
        if !source.is_file() {
            continue;
        }
        let target = to.join(entry.file_name());
        if target.exists() {
            let _ = fs::remove_file(&source);
            continue;
        }
        match move_file(&source, &target) {
            Ok(()) => moved += 1,
            Err(e) if drop_on_failure => {
                log::warn!("[migrate_dirs] Dropping {}: {e}", source.display());
                let _ = fs::remove_file(&source);
            }
            Err(e) => return Err(e),
        }
    }
    let _ = fs::remove_dir(from);
    Ok(moved)
}

// A rename can't cross file systems (a separate /home/.cache, say), so fall back to copying.
fn move_file(source: &Path, target: &Path) -> io::Result<()> {
    if fs::rename(source, target).is_ok() {
        return Ok(());
    }
    let partial = target.with_extension("moving");
    if let Err(e) = fs::copy(source, &partial).and_then(|_| fs::rename(&partial, target)) {
        let _ = fs::remove_file(&partial);
        return Err(e);
    }
    fs::remove_file(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("absotui-migrate-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn files_move_and_the_old_folder_goes_away() {
        let dir = scratch_dir("move");
        let (from, to) = (dir.join("old"), dir.join("new/downloads"));
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("a.mp3"), "a").unwrap();
        fs::write(from.join("b.m4b"), "b").unwrap();
        assert_eq!(move_dir_contents(&from, &to, false).unwrap(), 2);
        assert!(!from.exists());
        assert_eq!(fs::read_to_string(to.join("a.mp3")).unwrap(), "a");
        assert_eq!(fs::read_to_string(to.join("b.m4b")).unwrap(), "b");
    }

    #[test]
    fn a_file_already_at_the_target_wins() {
        let dir = scratch_dir("existing");
        let (from, to) = (dir.join("old"), dir.join("new"));
        fs::create_dir_all(&from).unwrap();
        fs::create_dir_all(&to).unwrap();
        fs::write(from.join("a"), "old").unwrap();
        fs::write(to.join("a"), "new").unwrap();
        assert_eq!(move_dir_contents(&from, &to, true).unwrap(), 0);
        assert_eq!(fs::read_to_string(to.join("a")).unwrap(), "new");
        assert!(!from.exists());
    }
}
