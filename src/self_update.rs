use crate::servers::CREATE_NO_WINDOW;
use serde::Serialize;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/mentaletion666/Arizona-Launcher-Rust/releases/latest";

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize, Clone, Debug)]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub download_url: String,
    pub release_url: String,
    pub notes: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches(['v', 'V']);
    let mut parts = clean.split('.');
    let major = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let minor = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let patch = parts
        .next()
        .and_then(|s| s.split('-').next())
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    (major, minor, patch)
}

pub fn check_launcher_update() -> Result<LauncherUpdateInfo, String> {
    let output = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-s",
            "-L",
            "--max-time",
            "10",
            "-H",
            "Accept: application/vnd.github+json",
            "-A",
            "ArizonaLauncherRust",
            GITHUB_LATEST_RELEASE_API,
        ])
        .output()
        .map_err(|e| format!("Не удалось запустить curl.exe: {}", e))?;

    if !output.status.success() || output.stdout.is_empty() {
        return Err("Не удалось проверить обновления на GitHub".to_string());
    }

    let json: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("Неверный ответ GitHub API: {}", e))?;

    let tag = json
        .get("tag_name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if tag.is_empty() {
        return Err("Релизы на GitHub не найдены".to_string());
    }

    let latest_clean = tag.trim().trim_start_matches(['v', 'V']).to_string();
    let release_url = json
        .get("html_url")
        .and_then(|v| v.as_str())
        .unwrap_or("https://github.com/mentaletion666/Arizona-Launcher-Rust/releases/latest")
        .to_string();
    let notes = json
        .get("body")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let mut download_url = String::new();
    if let Some(assets) = json.get("assets").and_then(|v| v.as_array()) {
        // Предпочитаем ArizonaLauncher_Standalone.exe, иначе любой .exe
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.eq_ignore_ascii_case("ArizonaLauncher_Standalone.exe") && !url.is_empty() {
                download_url = url.to_string();
                break;
            }
            if download_url.is_empty() && name.to_ascii_lowercase().ends_with(".exe") && !url.is_empty() {
                download_url = url.to_string();
            }
        }
    }

    let update_available =
        parse_semver(&latest_clean) > parse_semver(CURRENT_VERSION) && !download_url.is_empty();

    Ok(LauncherUpdateInfo {
        current_version: CURRENT_VERSION.to_string(),
        latest_version: latest_clean,
        update_available,
        download_url,
        release_url,
        notes,
    })
}

fn resolve_self_target_exe() -> Result<PathBuf, String> {
    if let Ok(wrapper) = std::env::var("ARIZONA_LAUNCHER_WRAPPER_EXE") {
        let p = PathBuf::from(wrapper);
        if p.exists() {
            return Ok(p);
        }
    }
    std::env::current_exe().map_err(|e| format!("Не удалось определить путь exe: {}", e))
}

/// Скачивает новый exe из GitHub Release, подменяет текущий файл и перезапускает лаунчер
pub fn download_and_apply_launcher_update(download_url: &str) -> Result<String, String> {
    if download_url.trim().is_empty() {
        return Err("Ссылка на скачивание обновления пуста".to_string());
    }

    let target_exe = resolve_self_target_exe()?;
    let new_exe = PathBuf::from(format!("{}.new.exe", target_exe.to_string_lossy()));

    let out = Command::new("curl.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args([
            "-s",
            "-S",
            "-L",
            "-f",
            "--connect-timeout",
            "15",
            "--max-time",
            "300",
            "-A",
            "ArizonaLauncherRust",
            "-o",
            &new_exe.to_string_lossy(),
            download_url,
        ])
        .output()
        .map_err(|e| format!("Ошибка запуска curl.exe: {}", e))?;

    if !out.status.success() {
        let _ = fs::remove_file(&new_exe);
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Не удалось скачать обновление лаунчера".to_string()
        } else {
            stderr
        });
    }

    // Проверяем что скачался валидный PE-файл (начинается с "MZ" и больше 1 МБ)
    let meta = fs::metadata(&new_exe).map_err(|e| e.to_string())?;
    let header = fs::read(&new_exe).map_err(|e| e.to_string())?;
    if meta.len() < 1_000_000 || header.len() < 2 || &header[..2] != b"MZ" {
        let _ = fs::remove_file(&new_exe);
        return Err("Скачанный файл повреждён (не является .exe)".to_string());
    }

    let bat_path = std::env::temp_dir().join("arz_launcher_self_update.cmd");
    let target_str = target_exe.to_string_lossy().to_string();
    let new_str = new_exe.to_string_lossy().to_string();
    let script = format!(
        "@echo off\r\n\
         ping 127.0.0.1 -n 2 >nul\r\n\
         taskkill /F /IM arizona-custom-launcher.exe >nul 2>&1\r\n\
         taskkill /F /IM ArizonaLauncher_Rust.exe >nul 2>&1\r\n\
         ping 127.0.0.1 -n 2 >nul\r\n\
         move /Y \"{new}\" \"{target}\" >nul\r\n\
         start \"\" \"{target}\"\r\n\
         del \"%~f0\" >nul 2>&1\r\n",
        new = new_str,
        target = target_str
    );

    fs::write(&bat_path, script).map_err(|e| format!("Не удалось создать скрипт обновления: {}", e))?;

    Command::new("cmd.exe")
        .creation_flags(CREATE_NO_WINDOW)
        .args(["/C", &bat_path.to_string_lossy()])
        .spawn()
        .map_err(|e| format!("Не удалось запустить скрипт обновления: {}", e))?;

    Ok("Обновление скачано, лаунчер перезапускается...".to_string())
}
