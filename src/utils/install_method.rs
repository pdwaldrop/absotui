use std::path::{Path, PathBuf};

/// How the running binary was installed, as far as `--update` / `--uninstall` care: only
/// copies the install script manages can be updated or removed by it.
#[derive(Debug, PartialEq, Eq)]
pub enum InstallMethod {
    Script,
    CratesIo,
    AppImage,
    PackageManager,
    Other(PathBuf),
}

impl InstallMethod {
    /// Why the install script must not touch this copy, with what to use instead.
    pub fn refusal(&self, uninstall: bool) -> Option<String> {
        let what = if uninstall { "uninstall" } else { "update" };
        match self {
            Self::Script => None,
            Self::CratesIo => Some(if uninstall {
                "This copy was installed with `cargo install absotui`. Remove it with `cargo uninstall absotui`.".to_string()
            } else {
                "This copy was installed with `cargo install absotui`. Update it with `cargo install absotui` (or `cargo binstall absotui`).".to_string()
            }),
            Self::AppImage => Some(format!(
                "This is the AppImage. To {what}, {}.",
                if uninstall { "delete the .AppImage file" } else { "download the new AppImage or use AppImageUpdate" }
            )),
            Self::PackageManager => Some(format!("This copy was installed by a package manager. Use it to {what} Absotui.")),
            Self::Other(path) => Some(format!(
                "Only copies installed by the install script can {what} themselves, and this one ({}) wasn't. {} it the way you installed it, or run the install script from the README.",
                path.display(),
                if uninstall { "Remove" } else { "Update" }
            )),
        }
    }
}

pub fn detect() -> InstallMethod {
    if std::env::var_os("APPIMAGE").is_some() {
        return InstallMethod::AppImage;
    }
    let Ok(exe) = std::env::current_exe().and_then(|p| p.canonicalize()) else {
        return InstallMethod::Other(PathBuf::from("absotui"));
    };
    let cargo_home = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|h| h.join(".cargo")));
    let crates2 = cargo_home.as_ref().and_then(|c| std::fs::read_to_string(c.join(".crates2.json")).ok());
    classify(&exe, cargo_home.as_deref(), crates2.as_deref())
}

fn classify(exe: &Path, cargo_home: Option<&Path>, crates2: Option<&str>) -> InstallMethod {
    if exe == Path::new("/usr/local/bin/absotui") {
        return InstallMethod::Script;
    }
    if let Some(cargo_home) = cargo_home
        && exe == cargo_home.join("bin/absotui")
    {
        // The script installs with `cargo install --git`; crates.io copies are cargo's to manage.
        return match crates2.and_then(installed_from) {
            Some(source) if source.starts_with("git+") => InstallMethod::Script,
            Some(source) if source.starts_with("registry+") || source.starts_with("sparse+") => InstallMethod::CratesIo,
            _ => InstallMethod::Other(exe.to_path_buf()),
        };
    }
    if ["/usr/bin/", "/bin/", "/opt/", "/nix/", "/home/linuxbrew/", "/usr/local/Cellar/"].iter().any(|p| exe.starts_with(p)) {
        return InstallMethod::PackageManager;
    }
    InstallMethod::Other(exe.to_path_buf())
}

// `.crates2.json` keys look like "absotui 0.13.0 (registry+https://...)".
fn installed_from(crates2: &str) -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(crates2).ok()?;
    json.get("installs")?.as_object()?.keys().find_map(|key| {
        let rest = key.strip_prefix("absotui ")?;
        let start = rest.find('(')?;
        Some(rest[start + 1..].trim_end_matches(')').to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CARGO: &str = "/home/u/.cargo";

    fn crates2(source: &str) -> String {
        format!(r#"{{"installs":{{"ripgrep 14.0.0 (registry+https://github.com/rust-lang/crates.io-index)":{{}},"absotui 0.13.0 ({source})":{{}}}}}}"#)
    }

    fn at(path: &str, crates: Option<&str>) -> InstallMethod {
        classify(Path::new(path), Some(Path::new(CARGO)), crates)
    }

    #[test]
    fn script_installs_are_recognized() {
        assert_eq!(at("/usr/local/bin/absotui", None), InstallMethod::Script);
        let git = crates2("git+https://github.com/pdwaldrop/absotui?branch=stable#abc");
        assert_eq!(at("/home/u/.cargo/bin/absotui", Some(&git)), InstallMethod::Script);
    }

    #[test]
    fn other_installs_are_refused() {
        let registry = crates2("registry+https://github.com/rust-lang/crates.io-index");
        assert_eq!(at("/home/u/.cargo/bin/absotui", Some(&registry)), InstallMethod::CratesIo);
        assert_eq!(at("/usr/bin/absotui", None), InstallMethod::PackageManager);
        assert_eq!(at("/opt/homebrew/bin/absotui", None), InstallMethod::PackageManager);
        assert!(matches!(at("/home/u/src/absotui/target/release/absotui", None), InstallMethod::Other(_)));
        assert!(matches!(at("/home/u/.cargo/bin/absotui", None), InstallMethod::Other(_)));
        for method in [InstallMethod::CratesIo, InstallMethod::AppImage, InstallMethod::PackageManager] {
            assert!(method.refusal(false).is_some() && method.refusal(true).is_some());
        }
        assert!(InstallMethod::Script.refusal(false).is_none());
    }
}
