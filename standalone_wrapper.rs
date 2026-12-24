#![windows_subsystem = "windows"]

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const LAUNCHER_EXE: &[u8] = include_bytes!("target/i686-pc-windows-gnu/release/arizona-custom-launcher.exe");
const WEBVIEW2_DLL: &[u8] = include_bytes!("WebView2Loader.dll");

fn ensure_file(path: &Path, data: &[u8]) -> Result<(), String> {
    if let Ok(meta) = fs::metadata(path) {
        if meta.len() == data.len() as u64 {
            return Ok(());
        }
    }
    fs::write(path, data).map_err(|e| format!("Failed to write {}: {}", path.display(), e))
}

fn get_runtime_dir() -> PathBuf {
    let base = env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir);
    base.join("ArizonaCustomLauncher").join("runtime")
}

fn main() {
    let runtime_dir = get_runtime_dir();
    let _ = fs::create_dir_all(&runtime_dir);

    let dll_path = runtime_dir.join("WebView2Loader.dll");
    let exe_path = runtime_dir.join("arizona-custom-launcher.exe");

    let _ = ensure_file(&dll_path, WEBVIEW2_DLL);
    // If the exe is already running, fs::write might fail with Access Denied — ignore and just launch/focus
    let _ = ensure_file(&exe_path, LAUNCHER_EXE);

    let wrapper_exe = env::current_exe().ok();
    let wrapper_dir = wrapper_exe
        .as_ref()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| runtime_dir.clone());

    let args: Vec<String> = env::args().skip(1).collect();

    let mut cmd = Command::new(&exe_path);
    cmd.current_dir(&runtime_dir)
        .env("ARIZONA_LAUNCHER_APP_DIR", &wrapper_dir)
        .args(&args);
    if let Some(ref wexe) = wrapper_exe {
        cmd.env("ARIZONA_LAUNCHER_WRAPPER_EXE", wexe);
    }

    let _ = cmd.spawn();
}
