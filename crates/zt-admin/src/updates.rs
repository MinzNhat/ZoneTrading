//! Automatic updates for ZoneTrading Admin from the latest GitHub Release.
//!
//! Release builds carry `ZT_BUILD_ID` at compile time and poll the public latest-release
//! endpoint on startup and every six hours without any token or user data. Development builds
//! without `ZT_BUILD_ID` never contact GitHub unless `ZT_ADMIN_UPDATE_FEED` points to a local
//! JSON file for manual testing.
use makepad_widgets::makepad_platform::makepad_network::{HttpRequest, NetworkResponse};
use makepad_widgets::*;
use std::path::{Path, PathBuf};

/// Public GitHub latest release endpoint for ZoneTrading.
const RELEASE_URL: &str = "https://api.github.com/repos/MinzNhat/ZoneTrading/releases/latest";
/// Generic User-Agent used by the Windows installer downloader, without personal or machine info.
#[cfg(any(target_os = "windows", test))]
const USER_AGENT: &str = "ZoneTrading-Admin";
/// Poll interval: every 6 hours.
const ASK_EVERY: f64 = 21_600.0;
/// How often the downloader's progress file is read.
#[cfg(target_os = "windows")]
const READ_EVERY: f64 = 0.25;
/// Maximum response size accepted from the GitHub releases API.
const MAX_RELEASE_BYTES: u64 = 512 * 1024;
/// Compile-time build identifier; absent in local development builds.
const OWN_BUILD: Option<&str> = option_env!("ZT_BUILD_ID");
/// Current Admin crate version.
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// Dev-only override pointing to a local fake release JSON file.
const FEED_ENV: &str = "ZT_ADMIN_UPDATE_FEED";
/// Distinct request id for the GitHub release check.
const UPDATE_REQUEST_ID: LiveId = LiveId(0x5a54_4144_4d49_4e01);

/// Validated release metadata selected for self-update.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Normalized semantic version without a leading `v`.
    pub version: String,
    /// Verified HTTPS download URL on an allowed GitHub host.
    pub download_url: String,
    /// Expected installer size in bytes reported by the release asset.
    pub size: u64,
    /// Optional lowercase 64-hex SHA-256 digest reported by GitHub (`asset.digest`).
    pub sha256: Option<String>,
}

/// Progress of an in-flight Admin update.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// Bytes downloaded so far and expected total bytes.
    Downloading(u64, u64),
    /// Download verified; managed server stopped and installer running.
    Installing,
    /// Download, size verification, or installer launch failed with a reason.
    Failed(String),
}

/// Parses a `major.minor.patch` version string, stripping an optional leading `v`/`V`.
/// Rejects prerelease suffixes, build metadata, and malformed numbers.
pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let mut parts = stripped.split('.');
    let major = parse_part(parts.next()?)?;
    let minor = parse_part(parts.next()?)?;
    let patch = parse_part(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn parse_part(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// Returns true only when `remote` is strictly newer than `current` by semver.
pub fn is_newer_version(remote: &str, current: &str) -> bool {
    match (parse_semver(remote), parse_semver(current)) {
        (Some(remote_ver), Some(current_ver)) => remote_ver > current_ver,
        _ => false,
    }
}

/// Returns the expected Windows Admin installer filename for a normalized version.
pub fn expected_asset_name(version: &str) -> String {
    format!("ZoneTradingAdmin-Setup-{version}.exe")
}

/// Accepts only this project's own release downloads: `https://github.com/MinzNhat/ZoneTrading/releases/download/...`.
/// GitHub then redirects to its asset storage; anything else (another repo on github.com too) is refused.
pub fn is_allowed_download_url(url: &str) -> bool {
    if url
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let Some((authority, path)) = rest.split_once('/') else {
        return false;
    };
    if path.is_empty() || authority.is_empty() {
        return false;
    }
    // Reject embedded credentials or explicit ports.
    if authority.contains('@') || authority.contains(':') {
        return false;
    }
    authority.eq_ignore_ascii_case("github.com")
        && path
            .to_ascii_lowercase()
            .starts_with("minznhat/zonetrading/releases/download/")
}

/// Parses a GitHub release JSON payload and returns an update if it is a non-draft,
/// non-prerelease version strictly newer than `current_version` with a valid installer asset.
pub fn select_release(json_bytes: &[u8], current_version: &str) -> Option<ReleaseInfo> {
    let value: serde_json::Value = serde_json::from_slice(json_bytes).ok()?;
    if value
        .get("draft")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    if value
        .get("prerelease")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    let tag = value.get("tag_name")?.as_str()?;
    if !is_newer_version(tag, current_version) {
        return None;
    }
    let (major, minor, patch) = parse_semver(tag)?;
    let version = format!("{major}.{minor}.{patch}");
    let target_name = expected_asset_name(&version);
    let assets = value.get("assets")?.as_array()?;
    for asset in assets {
        let name = asset.get("name").and_then(serde_json::Value::as_str)?;
        if name != target_name {
            continue;
        }
        let size = asset.get("size").and_then(serde_json::Value::as_u64)?;
        if size == 0 {
            return None;
        }
        let download_url = asset
            .get("browser_download_url")
            .and_then(serde_json::Value::as_str)?;
        if !is_allowed_download_url(download_url) {
            return None;
        }
        let sha256 = asset
            .get("digest")
            .and_then(serde_json::Value::as_str)
            .and_then(|raw| raw.strip_prefix("sha256:"))
            .map(str::to_ascii_lowercase)
            .filter(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
        return Some(ReleaseInfo {
            version,
            download_url: download_url.to_string(),
            size,
            sha256,
        });
    }
    None
}

#[derive(Default)]
pub struct Updates {
    timer: Timer,
    asking: bool,
    release: Option<ReleaseInfo>,
    installing: bool,
    ready_installer: Option<PathBuf>,
    progress: Option<Progress>,
    reading: Timer,
    progress_path: Option<PathBuf>,
    installer_path: Option<PathBuf>,
}

impl Updates {
    /// Initializes update polling for release builds, or loads a local dev feed if configured.
    pub fn start(&mut self, cx: &mut Cx) {
        #[cfg(target_os = "windows")]
        {
            let dir = std::env::temp_dir()
                .join(format!("ZoneTradingAdmin-Update-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            self.progress_path = Some(dir.join("progress.txt"));
            self.installer_path = Some(dir.join("ZoneTradingAdmin-Setup.exe"));
        }

        // The fake feed is for builds made by hand only: an installed build never reads it.
        let dev_build = OWN_BUILD.is_none_or(str::is_empty);
        if let Some(feed_path) = std::env::var_os(FEED_ENV).filter(|v| dev_build && !v.is_empty()) {
            if let Ok(bytes) = std::fs::read(feed_path) {
                self.release = select_release(&bytes, CURRENT_VERSION);
            }
            return;
        }

        if OWN_BUILD.is_none_or(str::is_empty) {
            return;
        }
        self.ask(cx);
        self.timer = cx.start_interval(ASK_EVERY);
    }

    pub fn available(&self) -> bool {
        self.release.is_some()
    }

    pub fn available_version(&self) -> Option<&str> {
        self.release.as_ref().map(|r| r.version.as_str())
    }

    pub fn installing(&self) -> bool {
        self.installing
    }

    pub fn progress(&self) -> Option<&Progress> {
        self.progress.as_ref()
    }

    /// Takes the verified installer path once the download phase completes.
    pub fn take_ready_installer(&mut self) -> Option<PathBuf> {
        self.ready_installer.take()
    }

    fn ask(&mut self, cx: &mut Cx) {
        if self.asking {
            return;
        }
        // `blocking_http` rejects `User-Agent` as a reserved header and supplies its own.
        let mut request = HttpRequest::new(RELEASE_URL.to_string(), HttpMethod::GET);
        request.set_header(
            "Accept".to_string(),
            "application/vnd.github+json".to_string(),
        );
        request.set_max_response_body_bytes(MAX_RELEASE_BYTES);
        self.asking = true;
        cx.http_request(UPDATE_REQUEST_ID, request);
    }

    /// Processes timers, release HTTP responses, and downloader progress updates.
    /// Returns true when the visible update state changed.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        if self.timer.is_event(event).is_some() {
            self.ask(cx);
        }
        let mut changed = false;
        if self.reading.is_event(event).is_some() {
            changed = self.read_progress();
            if !self.installing || self.ready_installer.is_some() {
                cx.stop_timer(self.reading);
            }
        }
        if let Event::NetworkResponses(responses) = event {
            for response in responses {
                match response {
                    NetworkResponse::HttpResponse {
                        request_id,
                        response,
                    } if *request_id == UPDATE_REQUEST_ID => {
                        self.asking = false;
                        if response.status_code != 200 {
                            continue;
                        }
                        let body = response.body.as_deref().unwrap_or_default();
                        let found = select_release(body, CURRENT_VERSION);
                        if found != self.release {
                            self.release = found;
                            changed = true;
                        }
                    }
                    NetworkResponse::HttpError { request_id, .. }
                        if *request_id == UPDATE_REQUEST_ID =>
                    {
                        // Network errors, 404 (private repo), and rate limits stay silent.
                        self.asking = false;
                    }
                    _ => {}
                }
            }
        }
        changed
    }

    /// Starts downloading the validated installer asset in the background.
    pub fn begin_install(&mut self, cx: &mut Cx) {
        if self.installing {
            return;
        }
        let Some(release) = self.release.clone() else {
            return;
        };
        if !is_allowed_download_url(&release.download_url) {
            self.progress = Some(Progress::Failed("Disallowed download URL".to_string()));
            return;
        }
        #[cfg(target_os = "windows")]
        {
            let (Some(progress_path), Some(installer_path)) =
                (self.progress_path.clone(), self.installer_path.clone())
            else {
                return;
            };
            let _ = std::fs::remove_file(&progress_path);
            let _ = std::fs::remove_file(&installer_path);
            match windows_download(
                &release.download_url,
                release.size,
                release.sha256.as_deref(),
                &progress_path,
                &installer_path,
            ) {
                Ok(()) => {
                    self.installing = true;
                    self.progress = Some(Progress::Downloading(0, release.size));
                    self.reading = cx.start_interval(READ_EVERY);
                }
                Err(error) => {
                    self.installing = false;
                    self.progress = Some(Progress::Failed(error.to_string()));
                }
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = (cx, release);
        }
    }

    /// Launches the downloaded and size-verified installer silently.
    /// Callers must stop the managed server before invoking this.
    pub fn launch_installer(&mut self, installer: &Path) -> Result<(), String> {
        let Some(release) = self.release.as_ref() else {
            return Err("No pending release".to_string());
        };
        let actual_size = std::fs::metadata(installer)
            .map_err(|e| e.to_string())?
            .len();
        if actual_size != release.size {
            let msg = format!(
                "Downloaded size mismatch: got {actual_size}, expected {}",
                release.size
            );
            self.installing = false;
            self.progress = Some(Progress::Failed(msg.clone()));
            return Err(msg);
        }
        match std::process::Command::new(installer)
            .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"])
            .spawn()
        {
            Ok(_) => {
                self.progress = Some(Progress::Installing);
                Ok(())
            }
            Err(error) => {
                let msg = error.to_string();
                self.installing = false;
                self.progress = Some(Progress::Failed(msg.clone()));
                Err(msg)
            }
        }
    }

    fn read_progress(&mut self) -> bool {
        let Some(path) = self.progress_path.as_ref() else {
            return false;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return false;
        };
        let words: Vec<&str> = text.split_whitespace().collect();
        let found = match words.as_slice() {
            ["ready", ..] => {
                self.ready_installer = self.installer_path.clone();
                Progress::Installing
            }
            ["installing", ..] => Progress::Installing,
            ["error", ..] => Progress::Failed(text.trim()["error".len()..].trim().to_string()),
            [done, total, ..] => {
                Progress::Downloading(done.parse().unwrap_or(0), total.parse().unwrap_or(0))
            }
            _ => return false,
        };
        if Some(&found) == self.progress.as_ref() {
            return false;
        }
        if matches!(found, Progress::Failed(_)) {
            self.installing = false;
        }
        self.progress = Some(found);
        true
    }
}

#[cfg(target_os = "windows")]
fn windows_download(
    url: &str,
    expected_size: u64,
    expected_sha256: Option<&str>,
    progress_path: &Path,
    installer_path: &Path,
) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    let sha_check = expected_sha256.map_or_else(String::new, |hex| {
        format!(
            "$actual=(Get-FileHash -Algorithm SHA256 -Path $f).Hash.ToLowerInvariant(); \
             if ($actual -ne {sha}) {{ \
               Remove-Item -Force -ErrorAction SilentlyContinue $f; \
               throw ('SHA-256 mismatch: got '+$actual) }}; ",
            sha = quote(hex),
        )
    });
    let script = format!(
        "$ErrorActionPreference='Stop'; $p={progress}; $f={installer}; $expected={expected}; \
         try {{ \
           [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; \
           $q=[Net.HttpWebRequest]::Create({url}); \
           $q.UserAgent={ua}; $q.Timeout=60000; $q.ReadWriteTimeout=60000; \
           $r=$q.GetResponse(); $total=$r.ContentLength; \
           if ($total -le 0) {{ $total=$expected }}; \
           $in=$r.GetResponseStream(); \
           $out=[IO.File]::Create($f); $buf=New-Object byte[] 262144; $done=0; \
           $last=[DateTime]::Now; [IO.File]::WriteAllText($p,'0 '+$total); \
           while (($n=$in.Read($buf,0,$buf.Length)) -gt 0) {{ \
             $out.Write($buf,0,$n); $done+=$n; \
             if (([DateTime]::Now-$last).TotalMilliseconds -gt 200) {{ \
               [IO.File]::WriteAllText($p,[string]$done+' '+$total); $last=[DateTime]::Now }} }}; \
           $out.Close(); $in.Close(); $r.Close(); \
           if ($done -ne $expected) {{ \
             Remove-Item -Force -ErrorAction SilentlyContinue $f; \
             throw ('Size mismatch: got '+$done+', expected '+$expected) }}; \
           {sha_check}\
           [IO.File]::WriteAllText($p,'ready') \
         }} catch {{ \
           Remove-Item -Force -ErrorAction SilentlyContinue $f; \
           [IO.File]::WriteAllText($p,'error '+$_.Exception.Message) }}",
        progress = quote(&progress_path.to_string_lossy()),
        installer = quote(&installer_path.to_string_lossy()),
        expected = expected_size,
        sha_check = sha_check,
        url = quote(url),
        ua = quote(USER_AGENT),
    );
    std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-WindowStyle",
            "Hidden",
        ])
        .args(["-Command", &script])
        .creation_flags(NO_WINDOW)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn semver_parsing_handles_v_prefix_and_rejects_invalid() {
        assert_eq!(parse_semver("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("V0.10.2"), Some((0, 10, 2)));
        assert_eq!(parse_semver("1.2"), None);
        assert_eq!(parse_semver("1.2.3.4"), None);
        assert_eq!(parse_semver("v1.2.3-rc1"), None);
        assert_eq!(parse_semver("v1.2.3+meta"), None);
        assert_eq!(parse_semver(""), None);
    }

    #[test]
    fn version_comparison_checks_strictly_newer() {
        assert!(is_newer_version("v0.2.0", "0.1.0"));
        assert!(is_newer_version("0.1.1", "0.1.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("v0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("v0.0.9", "0.1.0"));
        assert!(!is_newer_version("v0.2.0-beta.1", "0.1.0"));
    }

    #[test]
    fn url_validation_allows_only_https_github_hosts() {
        assert!(is_allowed_download_url(
            "https://github.com/MinzNhat/ZoneTrading/releases/download/v0.2.0/ZoneTradingAdmin-Setup-0.2.0.exe"
        ));
        assert!(!is_allowed_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset/setup.exe"
        ));
        assert!(!is_allowed_download_url(
            "http://github.com/MinzNhat/ZoneTrading/releases/download/v0.2.0/ZoneTradingAdmin-Setup-0.2.0.exe"
        ));
        assert!(!is_allowed_download_url(
            "https://evil.example.com/ZoneTradingAdmin-Setup-0.2.0.exe"
        ));
        assert!(!is_allowed_download_url(
            "https://github.com.evil.com/ZoneTradingAdmin-Setup-0.2.0.exe"
        ));
        assert!(!is_allowed_download_url(
            "https://user@github.com/MinzNhat/ZoneTrading/setup.exe"
        ));
        assert!(!is_allowed_download_url(
            "https://github.com:443/MinzNhat/ZoneTrading/setup.exe"
        ));
        assert!(!is_allowed_download_url("https://github.com/"));
        assert!(!is_allowed_download_url(
            "https://github.com/someone/else/releases/download/v9.9.9/ZoneTradingAdmin-Setup-9.9.9.exe"
        ));
    }

    #[test]
    fn select_release_picks_matching_asset_from_valid_json() {
        let payload = json!({
            "tag_name": "v0.2.0",
            "draft": false,
            "prerelease": false,
            "assets": [
                {
                    "name": "ZoneTrading-Setup-0.2.0.exe",
                    "size": 1234567,
                    "browser_download_url": "https://github.com/MinzNhat/ZoneTrading/releases/download/v0.2.0/ZoneTrading-Setup-0.2.0.exe"
                },
                {
                    "name": "ZoneTradingAdmin-Setup-0.2.0.exe",
                    "size": 45678901,
                    "digest": "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
                    "browser_download_url": "https://github.com/MinzNhat/ZoneTrading/releases/download/v0.2.0/ZoneTradingAdmin-Setup-0.2.0.exe"
                }
            ]
        });
        let found = select_release(payload.to_string().as_bytes(), "0.1.0");
        assert_eq!(
            found,
            Some(ReleaseInfo {
                version: "0.2.0".to_string(),
                download_url: "https://github.com/MinzNhat/ZoneTrading/releases/download/v0.2.0/ZoneTradingAdmin-Setup-0.2.0.exe".to_string(),
                size: 45678901,
                sha256: Some(
                    "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string()
                ),
            })
        );
    }

    #[test]
    fn select_release_ignores_draft_prerelease_equal_older_missing_and_bad_host() {
        let base = |tag: &str, draft: bool, pre: bool, asset_name: &str, url: &str, size: u64| {
            json!({
                "tag_name": tag,
                "draft": draft,
                "prerelease": pre,
                "assets": [{
                    "name": asset_name,
                    "size": size,
                    "browser_download_url": url
                }]
            })
            .to_string()
            .into_bytes()
        };
        let ok_url = "https://github.com/MinzNhat/ZoneTrading/releases/download/v0.2.0/ZoneTradingAdmin-Setup-0.2.0.exe";

        assert!(select_release(
            &base(
                "v0.2.0",
                true,
                false,
                "ZoneTradingAdmin-Setup-0.2.0.exe",
                ok_url,
                100
            ),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(
            &base(
                "v0.2.0",
                false,
                true,
                "ZoneTradingAdmin-Setup-0.2.0.exe",
                ok_url,
                100
            ),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(
            &base(
                "v0.1.0",
                false,
                false,
                "ZoneTradingAdmin-Setup-0.1.0.exe",
                ok_url,
                100
            ),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(
            &base(
                "v0.0.9",
                false,
                false,
                "ZoneTradingAdmin-Setup-0.0.9.exe",
                ok_url,
                100
            ),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(
            &base("v0.2.0", false, false, "Other-0.2.0.exe", ok_url, 100),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(
            &base(
                "v0.2.0",
                false,
                false,
                "ZoneTradingAdmin-Setup-0.2.0.exe",
                "https://evil.example.com/a.exe",
                100
            ),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(
            &base(
                "v0.2.0",
                false,
                false,
                "ZoneTradingAdmin-Setup-0.2.0.exe",
                ok_url,
                0
            ),
            "0.1.0"
        )
        .is_none());
        assert!(select_release(b"{not json", "0.1.0").is_none());
    }
}
