//! Looking for a newer version on GitHub (https://github.com/villataf/Mandelbrot_Studio).
//!
//! The page is fetched with the system's own `curl` (present on Windows 10 and later, macOS
//! and Linux), or PowerShell on Windows when curl is missing, so the program carries no
//! network or encryption library of its own. Nothing is downloaded or installed without the
//! person saying so: when there is a newer version the window asks, and "Scarica" opens the
//! download in the web browser.

use std::process::Stdio;
use std::time::Duration;

use serde::Deserialize;

use crate::video::quiet_command;

pub const REPO: &str = "villataf/Mandelbrot_Studio";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// A newer version found online.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    /// The page describing the version (release notes).
    pub page: String,
    /// Direct link to the archive for this computer, when the release has one.
    pub download: Option<String>,
    pub notes: String,
}

#[derive(Deserialize)]
struct ReleaseJson {
    tag_name: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<AssetJson>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

#[derive(Deserialize)]
struct AssetJson {
    name: String,
    browser_download_url: String,
}

#[derive(Deserialize)]
struct TagJson {
    name: String,
}

/// "v0.8.0", "0.8", "Mandelbrot Studio 1.2.3" → (major, minor, patch).
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let core: String = s[start..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
    let mut parts = core.split('.').filter(|p| !p.is_empty()).map(|p| p.parse::<u64>());
    let major = parts.next()?.ok()?;
    let minor = parts.next().unwrap_or(Ok(0)).ok()?;
    let patch = parts.next().unwrap_or(Ok(0)).ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    match (parse_version(candidate), parse_version(current)) {
        (Some(a), Some(b)) => a > b,
        _ => false,
    }
}

/// A short name of this computer's system, as shown to the person.
pub fn platform_target() -> String {
    platform_names()[0].to_string()
}

/// The names a release archive for this computer may carry, e.g.
/// `mandelbrot-studio-windows-amd64.zip` or `mandelbrot-studio-x86_64-pc-windows-msvc.zip`.
pub fn platform_names() -> &'static [&'static str] {
    use std::env::consts::{ARCH, OS};
    match (OS, ARCH) {
        ("windows", "aarch64") => &["windows-arm64", "windows-aarch64", "aarch64-pc-windows-msvc"],
        ("windows", _) => &["windows-amd64", "windows-x86_64", "windows-x64", "x86_64-pc-windows-msvc"],
        ("macos", "aarch64") => &["macos-apple-silicon", "macos-arm64", "macos-aarch64", "aarch64-apple-darwin"],
        ("macos", _) => &["macos-intel", "macos-x86_64", "macos-amd64", "x86_64-apple-darwin"],
        (_, "aarch64") => &["linux-arm64", "linux-aarch64", "aarch64-unknown-linux-gnu"],
        _ => &["linux-amd64", "linux-x86_64", "x86_64-unknown-linux-gnu"],
    }
}

/// The archive for this computer among a release's files.
fn pick_asset(names: &[(String, String)]) -> Option<String> {
    platform_names().iter().find_map(|want| {
        names
            .iter()
            .find(|(name, _)| name.to_ascii_lowercase().contains(want))
            .map(|(_, url)| url.clone())
    })
}

/// Fetch a GitHub API address as text.
fn fetch(url: &str) -> Result<String, String> {
    let curl = if cfg!(windows) { "curl.exe" } else { "curl" };
    let out = quiet_command(std::path::Path::new(curl))
        .args([
            "-sSL",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            &format!("User-Agent: mandelbrot-studio/{CURRENT}"),
            url,
        ])
        .stdin(Stdio::null())
        .output();
    match out {
        Ok(o) if o.status.success() => return Ok(String::from_utf8_lossy(&o.stdout).into_owned()),
        Ok(o) => {
            if !cfg!(windows) {
                return Err(format!("connessione non riuscita: {}", String::from_utf8_lossy(&o.stderr).trim()));
            }
        }
        Err(e) => {
            if !cfg!(windows) {
                return Err(format!("curl non disponibile: {e}"));
            }
        }
    }
    // Windows without a working curl: PowerShell.
    let script = format!(
        "[Net.ServicePointManager]::SecurityProtocol='Tls12'; \
         (Invoke-WebRequest -UseBasicParsing -TimeoutSec 15 -Headers @{{'User-Agent'='mandelbrot-studio/{CURRENT}'}} '{url}').Content"
    );
    let o = quiet_command(std::path::Path::new("powershell"))
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("connessione non disponibile: {e}"))?;
    if o.status.success() {
        Ok(String::from_utf8_lossy(&o.stdout).into_owned())
    } else {
        Err("connessione non riuscita".into())
    }
}

/// Read the answer about the latest release; `None` when the repository has no release.
fn from_release(text: &str) -> Option<Update> {
    let r: ReleaseJson = serde_json::from_str(text).ok()?;
    if r.draft || r.prerelease {
        return None;
    }
    let tag = r.tag_name?;
    let files: Vec<(String, String)> =
        r.assets.into_iter().map(|a| (a.name, a.browser_download_url)).collect();
    let download = pick_asset(&files);
    Some(Update {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        page: r.html_url.unwrap_or_else(|| format!("https://github.com/{REPO}/releases/tag/{tag}")),
        download,
        notes: r.body.unwrap_or_default(),
    })
}

/// The highest version among the repository's tags (for repositories without releases).
fn from_tags(text: &str) -> Option<Update> {
    let tags: Vec<TagJson> = serde_json::from_str(text).ok()?;
    let best = tags
        .into_iter()
        .filter_map(|t| parse_version(&t.name).map(|v| (v, t.name)))
        .max_by_key(|(v, _)| *v)?;
    Some(Update {
        version: best.1.trim_start_matches(['v', 'V']).to_string(),
        page: format!("https://github.com/{REPO}/releases"),
        download: None,
        notes: String::new(),
    })
}

/// The version in use. MANDELBROT_VERSIONE_PROVA pretends to be another one (to try the
/// update window out).
pub fn current_version() -> String {
    std::env::var("MANDELBROT_VERSIONE_PROVA").unwrap_or_else(|_| CURRENT.to_string())
}

/// Ask GitHub for the latest version. `Ok(Some)` when it is newer than this one.
pub fn check() -> Result<Option<Update>, String> {
    let latest = fetch(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    let found = match from_release(&latest) {
        Some(u) => Some(u),
        None => from_tags(&fetch(&format!("https://api.github.com/repos/{REPO}/tags"))?),
    };
    Ok(found.filter(|u| is_newer(&u.version, &current_version())))
}

/// Run [`check`] in the background; `done` receives the result.
pub fn check_in_background(done: impl FnOnce(Result<Option<Update>, String>) + Send + 'static) {
    std::thread::Builder::new()
        .name("update-check".into())
        .spawn(move || {
            // Let the window open first.
            std::thread::sleep(Duration::from_millis(1500));
            done(check());
        })
        .expect("thread");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert_eq!(parse_version("v0.8.0"), Some((0, 8, 0)));
        assert_eq!(parse_version("1.2"), Some((1, 2, 0)));
        assert_eq!(parse_version("Mandelbrot Studio 2.10.3-beta"), Some((2, 10, 3)));
        assert!(is_newer("v0.10.0", "0.9.9"));
        assert!(!is_newer("0.8.0", "0.8.0"));
        assert!(!is_newer("nonsense", "0.8.0"));
    }

    #[test]
    fn reads_a_release() {
        // The names the project's releases use (release 0.7.0 on GitHub).
        let mine = platform_names()[0];
        let json = format!(
            r#"{{"tag_name":"9.1.0","html_url":"https://github.com/x/y/releases/tag/9.1.0","body":"Novità",
               "assets":[{{"name":"mandelbrot-studio-other-thing.zip","browser_download_url":"https://a/other"}},
                         {{"name":"mandelbrot-studio-{mine}.tar.gz","browser_download_url":"https://a/mine"}}]}}"#
        );
        let u = from_release(&json).unwrap();
        assert_eq!(u.version, "9.1.0");
        assert_eq!(u.download.as_deref(), Some("https://a/mine"));
        assert!(is_newer(&u.version, CURRENT));
        assert!(from_release(r#"{"message":"Not Found"}"#).is_none());
        let t = from_tags(r#"[{"name":"v0.2.0"},{"name":"v0.10.1"},{"name":"prova"}]"#).unwrap();
        assert_eq!(t.version, "0.10.1");
    }
}
