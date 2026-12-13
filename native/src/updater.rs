use serde::Deserialize;
use std::fs;
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

/// Update this if you rename your GitHub repo!
pub const GITHUB_REPO: &str = "ulkdome-bit/HajimeNoIppo";
pub const CURRENT_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

const CREATE_NO_WINDOW: u32 = 0x08000000;

#[derive(Debug, Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub download_url: String,
    pub is_zip: bool,
}

#[derive(Debug, Clone)]
pub enum UpdateState {
    Checking,
    UpToDate,
    Available(UpdateInfo),
    Downloading,
    Failed(String),
}

#[derive(Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

#[derive(Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

pub struct AutoUpdater {
    state: Arc<Mutex<UpdateState>>,
    pub dismissed: bool,
}

impl AutoUpdater {
    /// Spawns a non-blocking background thread to check GitHub Releases on launch.
    pub fn check_on_launch() -> Self {
        let state = Arc::new(Mutex::new(UpdateState::Checking));
        let st_clone = Arc::clone(&state);

        thread::spawn(move || {
            let api_url = format!("https://api.github.com/repos/{GITHUB_REPO}/releases/latest");
            let out = Command::new("curl.exe")
                .args([
                    "-fsSL",
                    "--max-time",
                    "5",
                    "-H",
                    "User-Agent: HajimeNoIppo-Updater",
                    "-H",
                    "Accept: application/vnd.github+json",
                    &api_url,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();

            let next_state = match out {
                Ok(res) if res.status.success() => {
                    match serde_json::from_slice::<GhRelease>(&res.stdout) {
                        Ok(rel) => {
                            let latest = rel.tag_name.trim().to_string();
                            if is_newer_version(&latest, CURRENT_VERSION) {
                                // Prefer .zip release asset, fall back to direct .exe asset
                                let zip_asset = rel
                                    .assets
                                    .iter()
                                    .find(|a| a.name.to_lowercase().ends_with(".zip"));
                                let exe_asset = rel
                                    .assets
                                    .iter()
                                    .find(|a| a.name.to_lowercase().ends_with(".exe"));

                                if let Some(a) = zip_asset {
                                    UpdateState::Available(UpdateInfo {
                                        version: latest,
                                        notes: rel.body.lines().next().unwrap_or("New update available!").to_string(),
                                        download_url: a.browser_download_url.clone(),
                                        is_zip: true,
                                    })
                                } else if let Some(a) = exe_asset {
                                    UpdateState::Available(UpdateInfo {
                                        version: latest,
                                        notes: rel.body.lines().next().unwrap_or("New update available!").to_string(),
                                        download_url: a.browser_download_url.clone(),
                                        is_zip: false,
                                    })
                                } else {
                                    UpdateState::UpToDate
                                }
                            } else {
                                UpdateState::UpToDate
                            }
                        }
                        Err(_) => UpdateState::UpToDate,
                    }
                }
                _ => UpdateState::UpToDate, // Offline or repo not yet published — fail silently
            };

            if let Ok(mut guard) = st_clone.lock() {
                *guard = next_state;
            }
        });

        Self {
            state,
            dismissed: false,
        }
    }

    pub fn get_state(&self) -> UpdateState {
        self.state
            .lock()
            .map(|g| g.clone())
            .unwrap_or(UpdateState::UpToDate)
    }

    /// Downloads the update in the background, spawns a detached Windows updater script
    /// that swaps the exe/assets once this process exits, and relaunches the game!
    pub fn start_download_and_apply(&self, info: UpdateInfo) {
        if let Ok(mut g) = self.state.lock() {
            *g = UpdateState::Downloading;
        }
        let st_clone = Arc::clone(&self.state);

        thread::spawn(move || {
            let Ok(exe_path) = std::env::current_exe() else {
                if let Ok(mut g) = st_clone.lock() {
                    *g = UpdateState::Failed("Could not locate executable path.".into());
                }
                return;
            };
            let Some(exe_dir) = exe_path.parent() else {
                return;
            };

            let dl_file = if info.is_zip {
                exe_dir.join("_update_pkg.zip")
            } else {
                exe_dir.join("_update_new.exe")
            };

            let dl = Command::new("curl.exe")
                .args([
                    "-fsSL",
                    "--max-time",
                    "60",
                    "-H",
                    "User-Agent: HajimeNoIppo-Updater",
                    "-o",
                    &dl_file.to_string_lossy(),
                    &info.download_url,
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .status();

            if !matches!(dl, Ok(s) if s.success()) {
                if let Ok(mut g) = st_clone.lock() {
                    *g = UpdateState::Failed("Download failed. Check internet connection.".into());
                }
                return;
            }

            let script_path = exe_dir.join("_apply_update.ps1");
            let exe_str = exe_path.to_string_lossy();
            let dir_str = exe_dir.to_string_lossy();
            let dl_str = dl_file.to_string_lossy();

            let script = if info.is_zip {
                format!(
                    r#"Start-Sleep -Milliseconds 900
$tmp = Join-Path "{dir_str}" "_update_extract"
if (Test-Path $tmp) {{ Remove-Item $tmp -Recurse -Force }}
Expand-Archive -Path "{dl_str}" -DestinationPath $tmp -Force
$foundExe = Get-ChildItem -Path $tmp -Filter "HajimeNoIppo.exe" -Recurse | Select-Object -First 1
if ($foundExe) {{
    $srcRoot = $foundExe.DirectoryName
    Copy-Item (Join-Path $srcRoot "HajimeNoIppo.exe") "{exe_str}" -Force
    $srcAssets = Join-Path $srcRoot "assets"
    if (Test-Path $srcAssets) {{
        Copy-Item $srcAssets "{dir_str}" -Recurse -Force
    }}
}}
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item "{dl_str}" -Force -ErrorAction SilentlyContinue
Start-Process "{exe_str}"
Remove-Item $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#
                )
            } else {
                format!(
                    r#"Start-Sleep -Milliseconds 900
Move-Item "{dl_str}" "{exe_str}" -Force
Start-Process "{exe_str}"
Remove-Item $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue
"#
                )
            };

            if fs::write(&script_path, script).is_err() {
                if let Ok(mut g) = st_clone.lock() {
                    *g = UpdateState::Failed("Failed to write update script.".into());
                }
                return;
            }

            let spawn = Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-WindowStyle",
                    "Hidden",
                    "-File",
                    &script_path.to_string_lossy(),
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .spawn();

            if spawn.is_ok() {
                // Exit cleanly so the detached PowerShell script can overwrite HajimeNoIppo.exe and relaunch!
                std::process::exit(0);
            } else if let Ok(mut g) = st_clone.lock() {
                *g = UpdateState::Failed("Failed to launch updater script.".into());
            }
        });
    }
}

fn parse_semver(s: &str) -> (u32, u32, u32) {
    let clean = s.trim().trim_start_matches('v').trim_start_matches('V');
    let mut parts = clean.split('.');
    let maj = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let min = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let pat = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (maj, min, pat)
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}
