//! A newer build on the server: noticed, then installed from inside the app.
//!
//! Each build of the installer carries one identity (`ZT_BUILD_ID`, set by
//! `scripts/build_admin.py`), and the server lists the identity of the apps it hands out at
//! `/api/apps/build`. A different one there means an update. Builds without an identity (made
//! by hand while developing) never ask.
use crate::adapters::{core::CoreClient, transport::CallId};
use makepad_widgets::*;

const ASK_EVERY: f64 = 600.0;
/// This build's identity.
const OWN: Option<&str> = option_env!("ZT_BUILD_ID");

fn platform() -> &'static str {
    if cfg!(target_arch = "wasm32") {
        "web"
    } else if cfg!(target_os = "android") {
        "android"
    } else {
        "windows"
    }
}

/// How far the Windows update has come, read from the file its downloader writes.
#[derive(Clone, Debug, PartialEq)]
pub enum Progress {
    /// Bytes so far and in all (0 while the server has not said).
    Downloading(u64, u64),
    /// Downloaded; the installer runs and closes this app.
    Installing,
    /// The download or the installer failed, with the reason it gave.
    Failed(String),
}

/// How often the downloader's progress is read.
const READ_EVERY: f64 = 0.25;

#[derive(Default)]
pub struct Updates {
    core: CoreClient,
    timer: Timer,
    asking: Option<CallId>,
    available: bool,
    installing: bool,
    progress: Option<Progress>,
    reading: Timer,
    /// Where the downloader writes how far it is: Windows' temporary folder, or the cache
    /// directory the Android installer writes to.
    progress_path: Option<std::path::PathBuf>,
    /// Optional 64-hex SHA-256 digest of the remote installer reported by `/api/apps/build`.
    expected_sha256: Option<String>,
}

impl Updates {
    pub fn start(&mut self, cx: &mut Cx) {
        self.progress_path = match platform() {
            "android" => cx
                .os_type()
                .get_cache_dir()
                .map(|dir| std::path::Path::new(&dir).join("makepad-update.progress")),
            #[cfg(target_os = "windows")]
            "windows" => Some(update_dir().join("progress.txt")),
            _ => None,
        };
        // The web page is always the newest build the server has: nothing to install.
        if OWN.is_none_or(str::is_empty) || platform() == "web" {
            return;
        }
        self.ask(cx);
        self.timer = cx.start_interval(ASK_EVERY);
    }

    pub fn available(&self) -> bool {
        self.available
    }

    pub fn installing(&self) -> bool {
        self.installing
    }

    /// The Windows update's progress while it runs, or how it failed.
    pub fn progress(&self) -> Option<&Progress> {
        self.progress.as_ref()
    }

    /// Reads the downloader's file; a failure lets the update be tried again.
    fn read_progress(&mut self) -> bool {
        let Some(path) = self.progress_path.as_ref() else {
            return false;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            return false;
        };
        let words: Vec<&str> = text.split_whitespace().collect();
        let found = match words.as_slice() {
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

    fn ask(&mut self, cx: &mut Cx) {
        if self.asking.is_none() {
            self.asking = Some(self.core.get(cx, "/api/apps/build", None));
        }
    }

    /// Whether the offer changed.
    pub fn handle_event(&mut self, cx: &mut Cx, event: &Event) -> bool {
        if self.timer.is_event(event).is_some() {
            self.ask(cx);
        }
        let mut changed = false;
        if self.reading.is_event(event).is_some() {
            changed = self.read_progress();
            if !self.installing {
                cx.stop_timer(self.reading);
            }
        }
        for (call, answer) in self.core.poll(event) {
            if Some(call) != self.asking {
                continue;
            }
            self.asking = None;
            let Some(answer) = answer.ok().filter(|one| one.status == 200) else {
                continue;
            };
            let parsed = serde_json::from_slice::<serde_json::Value>(&answer.body).ok();
            let remote = parsed
                .as_ref()
                .and_then(|all| all.get(platform())?.as_str().map(str::to_string))
                .unwrap_or_default();
            self.expected_sha256 = parsed
                .as_ref()
                .and_then(|all| all.get("sha256")?.get(platform())?.as_str())
                .map(str::to_ascii_lowercase)
                .filter(|hex| hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()));
            let newer = !remote.is_empty() && Some(remote.as_str()) != OWN;
            if newer != self.available {
                self.available = newer;
                changed = true;
            }
        }
        changed
    }

    /// Fetches and installs the newer build. Windows: a hidden PowerShell downloads the
    /// installer from the server, runs it quietly (it closes this app) and opens the app again.
    /// Android: the phone downloads the APK and asks to install it. Web: the page loads again.
    pub fn install(&mut self, cx: &mut Cx) {
        let base = self.core.base().trim_end_matches('/').to_string();
        match platform() {
            "web" => cx.open_url("/", OpenUrlInPlace::Yes),
            // Downloaded and installed by the app itself (the SDK's self-update path), which
            // writes how far it is to the progress file; the app opens again once updated.
            "android" => {
                if self.installing {
                    return;
                }
                if let Some(path) = &self.progress_path {
                    let _ = std::fs::remove_file(path);
                }
                cx.open_url(
                    &format!("makepad-install:{base}/api/apps/android"),
                    OpenUrlInPlace::No,
                );
                self.installing = true;
                self.progress = Some(Progress::Downloading(0, 0));
                self.reading = cx.start_interval(READ_EVERY);
            }
            _ => {
                #[cfg(target_os = "windows")]
                {
                    if self.installing {
                        return;
                    }
                    if let Some(path) = &self.progress_path {
                        let _ = std::fs::remove_file(path);
                    }
                    self.installing =
                        windows_install(&base, self.expected_sha256.as_deref()).is_ok();
                    self.progress = self.installing.then_some(Progress::Downloading(0, 0));
                    if self.installing {
                        self.reading = cx.start_interval(READ_EVERY);
                    } else {
                        self.progress = Some(Progress::Failed(String::new()));
                    }
                }
            }
        }
    }
}

/// Per-process update directory so the downloaded installer never uses a predictable path in `%TEMP%`.
#[cfg(target_os = "windows")]
fn update_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ZoneTrading-Update-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Where the Windows downloader writes `done total`, then `installing` or `error why`.
#[cfg(target_os = "windows")]
fn progress_file() -> std::path::PathBuf {
    update_dir().join("progress.txt")
}

#[cfg(target_os = "windows")]
fn windows_install(base: &str, expected_sha256: Option<&str>) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let quote = |text: &str| format!("'{}'", text.replace('\'', "''"));
    let url = format!("{base}/api/apps/windows");
    let program = std::env::current_exe()?;
    let installer_path = update_dir().join("ZoneTrading-Setup.exe");
    let sha_check = expected_sha256.map_or_else(String::new, |hex| {
        format!(
            "$actual=(Get-FileHash -Algorithm SHA256 -Path $f).Hash.ToLowerInvariant(); \
             if ($actual -ne {sha}) {{ \
               Remove-Item -Force -ErrorAction SilentlyContinue $f; \
               throw ('SHA-256 mismatch: got '+$actual) }}; ",
            sha = quote(hex),
        )
    });
    // The download goes in pieces so the app can show how far it is: the file holds
    // "bytes total" while it runs, "installing" once the installer starts, "error why" if not.
    let script = format!(
        "$ErrorActionPreference='Stop'; $p={progress}; $f={installer}; \
         try {{ \
           [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; \
           $q=[Net.HttpWebRequest]::Create({url}); $q.Timeout=60000; $q.ReadWriteTimeout=60000; \
           $r=$q.GetResponse(); $total=$r.ContentLength; $in=$r.GetResponseStream(); \
           $out=[IO.File]::Create($f); $buf=New-Object byte[] 262144; $done=0; \
           $last=[DateTime]::Now; [IO.File]::WriteAllText($p,'0 '+$total); \
           while (($n=$in.Read($buf,0,$buf.Length)) -gt 0) {{ \
             $out.Write($buf,0,$n); $done+=$n; \
             if (([DateTime]::Now-$last).TotalMilliseconds -gt 200) {{ \
               [IO.File]::WriteAllText($p,[string]$done+' '+$total); $last=[DateTime]::Now }} }}; \
           $out.Close(); $in.Close(); $r.Close(); \
           if ($total -gt 0 -and $done -ne $total) {{ \
             Remove-Item -Force -ErrorAction SilentlyContinue $f; \
             throw 'The download stopped early' }}; \
           {sha_check}\
           [IO.File]::WriteAllText($p,'installing'); \
           $s=Start-Process -FilePath $f -ArgumentList '/SILENT','/SP-','/SUPPRESSMSGBOXES','/NOCANCEL' -Wait -PassThru; \
           if ($s.ExitCode -ne 0) {{ throw ('The installer stopped (code '+$s.ExitCode+')') }}; \
           Start-Process -FilePath {program} \
         }} catch {{ Remove-Item -Force -ErrorAction SilentlyContinue $f; [IO.File]::WriteAllText($p,'error '+$_.Exception.Message) }}",
        progress = quote(&progress_file().to_string_lossy()),
        installer = quote(&installer_path.to_string_lossy()),
        sha_check = sha_check,
        url = quote(&url),
        program = quote(&program.to_string_lossy()),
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
